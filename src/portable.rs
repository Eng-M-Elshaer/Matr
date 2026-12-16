#![cfg_attr(target_os = "macos", allow(deprecated, unexpected_cfgs))]

use anyhow::{bail, Context, Result};
use flate2::read::ZlibDecoder;
use image::ImageReader;
#[cfg(target_os = "linux")]
use rodio::{Decoder, OutputStream, Sink};
use std::{
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
#[cfg(target_os = "linux")]
use std::{fs::File, io::BufReader};
use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu},
    TrayIcon, TrayIconBuilder,
};

fn assets_dir() -> Result<PathBuf> {
    let exe = env::current_exe()?;
    let dir = exe.parent().context("Cannot locate executable directory")?;
    let mut paths = vec![
        dir.join("assets"),
        dir.join("../Resources/assets"),
        dir.join("../share/matr/assets"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets"),
    ];
    if let Some(path) = env::var_os("MATR_ASSETS") {
        paths.insert(0, path.into());
    }
    paths
        .into_iter()
        .find(|path| path.join("rain-mask.matr").is_file())
        .context("Matr assets were not found next to the application")
}

struct Animation {
    width: usize,
    height: usize,
    fps: u64,
    frames: Vec<Vec<u8>>,
    mask: Vec<u8>,
    pixels: Vec<u8>,
    index: usize,
}

impl Animation {
    fn load(path: &Path) -> Result<Self> {
        let bytes = fs::read(path)?;
        if bytes.len() < 20 || &bytes[..4] != b"MATR" {
            bail!("Invalid rain animation");
        }
        let number = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
        let (width, height, count, fps) = (number(4), number(8), number(12), number(16));
        if width == 0
            || height == 0
            || width > 4096
            || height > 4096
            || count == 0
            || count > 1000
            || fps == 0
            || fps > 60
        {
            bail!("Invalid rain animation dimensions");
        }
        let mut frames = Vec::with_capacity(count);
        let mut pos = 20;
        for _ in 0..count {
            if pos + 4 > bytes.len() {
                bail!("Incomplete rain animation");
            }
            let size = number(pos);
            pos += 4;
            if size > bytes.len() - pos {
                bail!("Incomplete rain frame");
            }
            frames.push(bytes[pos..pos + size].to_vec());
            pos += size;
        }
        let mut animation = Self {
            width,
            height,
            fps: fps as u64,
            frames,
            mask: vec![0; width * height],
            pixels: vec![0; width * height * 4],
            index: 0,
        };
        animation.advance()?;
        Ok(animation)
    }

    fn advance(&mut self) -> Result<()> {
        ZlibDecoder::new(self.frames[self.index].as_slice()).read_exact(&mut self.mask)?;
        self.index = (self.index + 1) % self.frames.len();
        for (pixel, &a) in self.pixels.chunks_exact_mut(4).zip(&self.mask) {
            let a32 = a as u32;
            pixel.copy_from_slice(&[
                (245 * a32 / 255) as u8,
                (232 * a32 / 255) as u8,
                (215 * a32 / 255) as u8,
                a,
            ]);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sound {
    Off,
    Rain,
    Storm,
}

#[cfg(target_os = "linux")]
struct Audio {
    playing: Option<(OutputStream, Sink)>,
    path: Option<PathBuf>,
}

#[cfg(target_os = "linux")]
impl Audio {
    fn new() -> Self {
        Self {
            playing: None,
            path: None,
        }
    }
    fn set(&mut self, mode: Sound, base: &Path) -> Result<()> {
        self.playing = None;
        self.path = None;
        if mode == Sound::Off {
            return Ok(());
        }
        let path = base.join(if mode == Sound::Rain {
            "rain.wav"
        } else {
            "storm-natural.wav"
        });
        let (stream, handle) = OutputStream::try_default().context("No audio output available")?;
        let sink = Sink::try_new(&handle).context("Cannot start audio")?;
        for _ in 0..2 {
            sink.append(
                Decoder::new(BufReader::new(File::open(&path)?)).context("Cannot decode sound")?,
            );
        }
        self.playing = Some((stream, sink));
        self.path = Some(path);
        Ok(())
    }

    fn refill(&self) -> Result<()> {
        if let (Some((_, sink)), Some(path)) = (&self.playing, &self.path) {
            if sink.len() < 2 {
                sink.append(
                    Decoder::new(BufReader::new(File::open(path)?))
                        .context("Cannot decode sound")?,
                );
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
struct Audio {
    player: cocoa::base::id,
}

#[cfg(target_os = "macos")]
impl Audio {
    fn new() -> Self {
        Self {
            player: cocoa::base::nil,
        }
    }

    fn set(&mut self, mode: Sound, base: &Path) -> Result<()> {
        use cocoa::base::{id, nil};
        use objc::{class, msg_send, sel, sel_impl};
        use std::{ffi::CString, os::unix::ffi::OsStrExt, ptr};
        unsafe {
            if self.player != nil {
                let _: () = msg_send![self.player, stop];
                let _: () = msg_send![self.player, release];
                self.player = nil;
            }
            if mode == Sound::Off {
                return Ok(());
            }
            let path = base.join(if mode == Sound::Rain {
                "rain.wav"
            } else {
                "storm-natural.wav"
            });
            let path = CString::new(path.as_os_str().as_bytes())?;
            let string: id = msg_send![class!(NSString), stringWithUTF8String: path.as_ptr()];
            let url: id = msg_send![class!(NSURL), fileURLWithPath: string];
            let player: id = msg_send![class!(AVAudioPlayer), alloc];
            let player: id =
                msg_send![player, initWithContentsOfURL: url error: ptr::null_mut::<id>()];
            if player == nil {
                bail!("Cannot open sound");
            }
            let _: () = msg_send![player, setNumberOfLoops: -1isize];
            let started: bool = msg_send![player, play];
            if !started {
                let _: () = msg_send![player, release];
                bail!("Cannot start audio");
            }
            self.player = player;
        }
        Ok(())
    }

    fn refill(&self) -> Result<()> {
        Ok(())
    }
}

#[cfg(target_os = "macos")]
impl Drop for Audio {
    fn drop(&mut self) {
        let _ = self.set(Sound::Off, Path::new(""));
    }
}

#[cfg(target_os = "macos")]
#[link(name = "AVFoundation", kind = "framework")]
extern "C" {}

pub enum Tick {
    Idle,
    Redraw,
    Quit,
}

pub struct App {
    _tray: TrayIcon,
    base: PathBuf,
    animation: Animation,
    audio: Audio,
    realistic: bool,
    sound: Sound,
    paused: bool,
    visible: bool,
    next: Instant,
    cartoon_item: CheckMenuItem,
    realistic_item: CheckMenuItem,
    off_item: CheckMenuItem,
    rain_item: CheckMenuItem,
    storm_item: CheckMenuItem,
    visible_item: CheckMenuItem,
    startup_item: CheckMenuItem,
    startup_enabled: bool,
    pause_item: MenuItem,
    exit_item: MenuItem,
}

impl App {
    pub fn new() -> Result<Self> {
        let base = assets_dir()?;
        let image = ImageReader::open(base.join("matr.png"))?
            .decode()?
            .into_rgba8();
        let (w, h) = image.dimensions();
        let icon = tray_icon::Icon::from_rgba(image.into_raw(), w, h)?;
        let menu = Menu::new();
        let styles = Submenu::new("نمط المطر", true);
        let cartoon_item = CheckMenuItem::new("مطر كارتوني", true, true, None);
        let realistic_item = CheckMenuItem::new("مطر واقعي", true, false, None);
        styles.append(&cartoon_item)?;
        styles.append(&realistic_item)?;
        let sounds = Submenu::new("خيارات الصوت", true);
        let off_item = CheckMenuItem::new("بدون صوت", true, true, None);
        let rain_item = CheckMenuItem::new("صوت مطر", true, false, None);
        let storm_item = CheckMenuItem::new("صوت مطر ورعد", true, false, None);
        sounds.append(&off_item)?;
        sounds.append(&rain_item)?;
        sounds.append(&storm_item)?;
        let visible_item = CheckMenuItem::new("تشغيل المطر", true, true, None);
        let startup_enabled = crate::startup::enabled().unwrap_or_else(|error| {
            eprintln!("Matr startup: {error:#}");
            false
        });
        let startup_item =
            CheckMenuItem::new("التشغيل عند بدء النظام", true, startup_enabled, None);
        let pause_item = MenuItem::new("إيقاف مؤقت", true, None);
        let exit_item = MenuItem::new("إغلاق Matr نهائيًا", true, None);
        menu.append(&styles)?;
        menu.append(&sounds)?;
        menu.append(&visible_item)?;
        menu.append(&startup_item)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&pause_item)?;
        menu.append(&exit_item)?;
        let tray = TrayIconBuilder::new()
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .with_tooltip("Matr")
            .build()
            .context("Cannot create the tray icon")?;
        let animation = Animation::load(&base.join("rain-mask.matr"))?;
        let next = Instant::now() + Duration::from_secs_f64(1.0 / animation.fps as f64);
        Ok(Self {
            _tray: tray,
            base,
            animation,
            audio: Audio::new(),
            realistic: false,
            sound: Sound::Off,
            paused: false,
            visible: true,
            next,
            cartoon_item,
            realistic_item,
            off_item,
            rain_item,
            storm_item,
            visible_item,
            startup_item,
            startup_enabled,
            pause_item,
            exit_item,
        })
    }

    pub fn shown(&self) -> bool {
        !self.paused && self.visible
    }
    pub fn image(&self) -> (usize, usize, &[u8]) {
        (
            self.animation.width,
            self.animation.height,
            &self.animation.pixels,
        )
    }

    pub fn tick(&mut self) -> Result<Tick> {
        if let Err(error) = self.audio.refill() {
            eprintln!("Matr audio: {error:#}");
        }
        let mut redraw = false;
        for event in MenuEvent::receiver().try_iter() {
            let id = event.id;
            if id == *self.exit_item.id() {
                let _ = self.audio.set(Sound::Off, &self.base);
                return Ok(Tick::Quit);
            }
            if id == *self.cartoon_item.id() || id == *self.realistic_item.id() {
                let realistic = id == *self.realistic_item.id();
                if realistic != self.realistic {
                    self.animation = Animation::load(&self.base.join(if realistic {
                        "realistic-mask.matr"
                    } else {
                        "rain-mask.matr"
                    }))?;
                    self.realistic = realistic;
                    self.cartoon_item.set_checked(!realistic);
                    self.realistic_item.set_checked(realistic);
                    redraw = true;
                }
            } else if id == *self.startup_item.id() {
                let enabled = !self.startup_enabled;
                match crate::startup::set_enabled(enabled) {
                    Ok(()) => {
                        self.startup_enabled = enabled;
                        self.startup_item.set_text("التشغيل عند بدء النظام");
                    }
                    Err(error) => {
                        eprintln!("Matr startup: {error:#}");
                        self.startup_item.set_text("تعذر حفظ خيار بدء النظام");
                    }
                }
                self.startup_item.set_checked(self.startup_enabled);
            } else if id == *self.visible_item.id() {
                self.visible = !self.visible;
                self.visible_item.set_checked(self.visible);
                redraw = true;
            } else if id == *self.pause_item.id() {
                self.paused = !self.paused;
                self.pause_item.set_text(if self.paused {
                    "استئناف التشغيل"
                } else {
                    "إيقاف مؤقت"
                });
                if let Err(error) = self.audio.set(
                    if self.paused { Sound::Off } else { self.sound },
                    &self.base,
                ) {
                    eprintln!("Matr audio: {error:#}");
                }
                redraw = true;
            } else {
                let selection = if id == *self.off_item.id() {
                    Some(Sound::Off)
                } else if id == *self.rain_item.id() {
                    Some(Sound::Rain)
                } else if id == *self.storm_item.id() {
                    Some(Sound::Storm)
                } else {
                    None
                };
                if let Some(sound) = selection {
                    if !self.paused {
                        if let Err(error) = self.audio.set(sound, &self.base) {
                            eprintln!("Matr audio: {error:#}");
                            self.sound = Sound::Off;
                        } else {
                            self.sound = sound;
                        }
                    } else {
                        self.sound = sound;
                    }
                    self.off_item.set_checked(self.sound == Sound::Off);
                    self.rain_item.set_checked(self.sound == Sound::Rain);
                    self.storm_item.set_checked(self.sound == Sound::Storm);
                }
            }
        }
        let now = Instant::now();
        if self.shown() && now >= self.next {
            self.animation.advance()?;
            self.next = now + Duration::from_secs_f64(1.0 / self.animation.fps as f64);
            redraw = true;
        }
        Ok(if redraw { Tick::Redraw } else { Tick::Idle })
    }
}
