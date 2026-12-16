#![cfg_attr(windows, windows_subsystem = "windows")]

mod startup;

#[cfg(windows)]
mod overlay;
#[cfg(windows)]
mod windows_app;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod portable;

fn main() {
    #[cfg(windows)]
    windows_app::main();
    #[cfg(target_os = "linux")]
    if let Err(error) = linux::run() {
        eprintln!("Matr: {error:#}");
        std::process::exit(1);
    }
    #[cfg(target_os = "macos")]
    if let Err(error) = macos::run() {
        eprintln!("Matr: {error:#}");
        std::process::exit(1);
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    eprintln!("Matr supports Windows, macOS and Linux.");
}
