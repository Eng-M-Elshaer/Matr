use crate::overlay::Overlay;
use anyhow::{Context, Result};
use image::ImageReader;
use std::{
    env,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};
use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu},
    TrayIconBuilder,
};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{HMODULE, HWND},
        Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_FLAGS, SND_LOOP, SND_NODEFAULT},
        UI::WindowsAndMessaging::{
            DispatchMessageW, MessageBoxW, PeekMessageW, TranslateMessage, MB_ICONERROR, MB_OK,
            MSG, PM_REMOVE,
        },
    },
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn show_error(message: &str) {
    let body = wide(message);
    unsafe {
        let _ = MessageBoxW(
            HWND::default(),
            PCWSTR(body.as_ptr()),
            windows::core::w!("Matr"),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn asset(base: &Path, name: &str) -> Result<PathBuf> {
    let path = base.join("assets").join(name);
    if !path.is_file() {
        anyhow::bail!("ملف مفقود: {}", path.display());
    }
    Ok(path)
}

fn stop_sound() {
    unsafe {
        let _ = PlaySoundW(PCWSTR::null(), HMODULE::default(), SND_FLAGS(0));
    }
}

fn play_sound(path: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let success = unsafe {
        PlaySoundW(
            PCWSTR(name.as_ptr()),
            HMODULE::default(),
            SND_FILENAME | SND_ASYNC | SND_LOOP | SND_NODEFAULT,
        )
    };
    if !success.as_bool() {
        anyhow::bail!("تعذر تشغيل الصوت: {}", path.display());
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sound {
    Off,
    Rain,
    Storm,
}

fn run() -> Result<()> {
    let exe = env::current_exe().context("Couldn't locate Matr.exe")?;
    let base = exe.parent().context("Couldn't locate Matr directory")?;
    let rain_mask = asset(base, "rain-mask.matr")?;
    let realistic_mask = asset(base, "realistic-mask.matr")?;
    let rain_sound = asset(base, "rain.wav")?;
    let storm_sound = asset(base, "storm-natural.wav")?;
    let icon = ImageReader::open(asset(base, "matr.png")?)?
        .decode()?
        .into_rgba8();
    let (iw, ih) = icon.dimensions();
    let icon = tray_icon::Icon::from_rgba(icon.into_raw(), iw, ih)?;
    let start_realistic = env::args().any(|arg| arg == "--realistic");

    let menu = Menu::new();
    let styles = Submenu::new("نمط المطر", true);
    let cartoon = CheckMenuItem::new("مطر كارتوني", true, !start_realistic, None);
    let realistic = CheckMenuItem::new("مطر واقعي", true, start_realistic, None);
    styles.append(&cartoon)?;
    styles.append(&realistic)?;
    let settings = Submenu::new("خيارات الصوت", true);
    let off = CheckMenuItem::new("بدون صوت", true, true, None);
    let rain = CheckMenuItem::new("صوت مطر", true, false, None);
    let storm = CheckMenuItem::new("صوت مطر ورعد", true, false, None);
    settings.append(&off)?;
    settings.append(&rain)?;
    settings.append(&storm)?;
    let rain_visible = CheckMenuItem::new("تشغيل المطر", true, true, None);
    let mut startup_enabled = crate::startup::enabled().unwrap_or(false);
    let startup = CheckMenuItem::new("التشغيل عند بدء النظام", true, startup_enabled, None);
    let pause = MenuItem::new("إيقاف مؤقت", true, None);
    let exit = MenuItem::new("إغلاق Matr نهائيًا", true, None);
    menu.append(&styles)?;
    menu.append(&settings)?;
    menu.append(&rain_visible)?;
    menu.append(&startup)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&pause)?;
    menu.append(&exit)?;
    let _tray = TrayIconBuilder::new()
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .with_tooltip("Matr")
        .with_menu_on_left_click(true)
        .build()
        .context("Couldn't create the Matr tray icon")?;

    let mut overlay = Overlay::new(if start_realistic {
        &realistic_mask
    } else {
        &rain_mask
    })?;
    let mut interval = Duration::from_secs_f64(1.0 / overlay.fps as f64);
    let mut next_frame = Instant::now() + interval;
    let mut paused = false;
    let mut show_rain = true;
    let mut is_realistic = start_realistic;
    let mut sound = if env::args().any(|arg| arg == "--storm") {
        play_sound(&storm_sound)?;
        off.set_checked(false);
        storm.set_checked(true);
        Sound::Storm
    } else {
        Sound::Off
    };
    let events = MenuEvent::receiver();
    loop {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        for event in events.try_iter() {
            if event.id == *exit.id() {
                stop_sound();
                return Ok(());
            }
            if event.id == *startup.id() {
                match crate::startup::set_enabled(!startup_enabled) {
                    Ok(()) => startup_enabled = !startup_enabled,
                    Err(error) => show_error(&format!("{error:#}")),
                }
                startup.set_checked(startup_enabled);
            } else if event.id == *pause.id() {
                paused = !paused;
                pause.set_text(if paused {
                    "استئناف التشغيل"
                } else {
                    "إيقاف مؤقت"
                });
                overlay.show(!paused && show_rain);
                if paused {
                    stop_sound();
                } else {
                    next_frame = Instant::now();
                    let result = match sound {
                        Sound::Off => Ok(()),
                        Sound::Rain => play_sound(&rain_sound),
                        Sound::Storm => play_sound(&storm_sound),
                    };
                    if let Err(error) = result {
                        show_error(&format!("{error:#}"));
                    }
                }
            } else if event.id == *cartoon.id() || event.id == *realistic.id() {
                let next_realistic = event.id == *realistic.id();
                if next_realistic != is_realistic {
                    overlay.change_animation(if next_realistic {
                        &realistic_mask
                    } else {
                        &rain_mask
                    })?;
                    is_realistic = next_realistic;
                    cartoon.set_checked(!is_realistic);
                    realistic.set_checked(is_realistic);
                    interval = Duration::from_secs_f64(1.0 / overlay.fps as f64);
                    next_frame = Instant::now();
                }
            } else if event.id == *rain_visible.id() {
                show_rain = !show_rain;
                rain_visible.set_checked(show_rain);
                overlay.show(!paused && show_rain);
                next_frame = Instant::now();
            } else {
                let selected = if event.id == *off.id() {
                    Some(Sound::Off)
                } else if event.id == *rain.id() {
                    Some(Sound::Rain)
                } else if event.id == *storm.id() {
                    Some(Sound::Storm)
                } else {
                    None
                };
                if let Some(selected) = selected {
                    stop_sound();
                    sound = selected;
                    off.set_checked(sound == Sound::Off);
                    rain.set_checked(sound == Sound::Rain);
                    storm.set_checked(sound == Sound::Storm);
                    if !paused {
                        let result = match sound {
                            Sound::Off => Ok(()),
                            Sound::Rain => play_sound(&rain_sound),
                            Sound::Storm => play_sound(&storm_sound),
                        };
                        if let Err(error) = result {
                            sound = Sound::Off;
                            off.set_checked(true);
                            rain.set_checked(false);
                            storm.set_checked(false);
                            show_error(&format!("{error:#}"));
                        }
                    }
                }
            }
        }
        let now = Instant::now();
        if !paused && show_rain && now >= next_frame {
            overlay.draw()?;
            next_frame = now + interval;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

pub fn main() {
    if let Err(error) = run() {
        show_error(&format!("{error:#}"));
    }
}
