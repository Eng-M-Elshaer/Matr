use anyhow::Result;

pub fn enabled() -> Result<bool> {
    platform::enabled()
}

pub fn set_enabled(enabled: bool) -> Result<()> {
    platform::set_enabled(enabled)
}

#[cfg(windows)]
mod platform {
    use anyhow::{Context, Result};
    use windows::{
        core::{w, PCWSTR},
        Win32::{Foundation::ERROR_FILE_NOT_FOUND, System::Registry::*},
    };

    const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const VALUE: PCWSTR = w!("Matr");

    struct Key(HKEY);
    impl Drop for Key {
        fn drop(&mut self) {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }

    fn open() -> Result<Key> {
        let mut key = HKEY::default();
        unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_QUERY_VALUE | KEY_SET_VALUE,
                None,
                &mut key,
                None,
            )
            .ok()
            .context("Cannot open Windows startup settings")?;
        }
        Ok(Key(key))
    }

    pub fn enabled() -> Result<bool> {
        let key = open()?;
        let status = unsafe { RegQueryValueExW(key.0, VALUE, None, None, None, None) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        status
            .ok()
            .context("Cannot read Windows startup settings")?;
        Ok(true)
    }

    pub fn set_enabled(enabled: bool) -> Result<()> {
        let key = open()?;
        unsafe {
            if enabled {
                use std::os::windows::ffi::OsStrExt;
                let exe = std::env::current_exe()?;
                let mut value: Vec<u16> = "\"".encode_utf16().collect();
                value.extend(exe.as_os_str().encode_wide());
                value.extend([b'"' as u16, 0]);
                let bytes: Vec<u8> = value.iter().flat_map(|n| n.to_le_bytes()).collect();
                RegSetValueExW(key.0, VALUE, 0, REG_SZ, Some(&bytes))
                    .ok()
                    .context("Cannot enable Windows startup")?;
            } else {
                let status = RegDeleteValueW(key.0, VALUE);
                if status != ERROR_FILE_NOT_FOUND {
                    status.ok().context("Cannot disable Windows startup")?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod platform {
    use anyhow::{Context, Result};
    use std::{env, fs, path::PathBuf};

    fn config_file() -> Result<PathBuf> {
        #[cfg(target_os = "macos")]
        let dir = PathBuf::from(env::var_os("HOME").context("HOME is not set")?)
            .join("Library/LaunchAgents");
        #[cfg(target_os = "linux")]
        let dir = match env::var_os("XDG_CONFIG_HOME").map(PathBuf::from) {
            Some(path) if path.is_absolute() => path.join("autostart"),
            _ => PathBuf::from(env::var_os("HOME").context("HOME is not set")?)
                .join(".config/autostart"),
        };
        #[cfg(target_os = "macos")]
        let name = "com.matr.desktop.plist";
        #[cfg(target_os = "linux")]
        let name = "matr.desktop";
        Ok(dir.join(name))
    }

    #[cfg(target_os = "macos")]
    fn contents(exe: &str) -> String {
        let exe = exe
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;");
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>com.matr.desktop</string>
<key>ProgramArguments</key><array><string>{exe}</string></array>
<key>RunAtLoad</key><true/>
</dict></plist>
"#
        )
    }

    #[cfg(target_os = "linux")]
    fn contents(exe: &str) -> String {
        // Desktop Entry Exec has both string escaping and argument quoting.
        let quoted = exe
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('`', "\\`")
            .replace('$', "\\$")
            .replace('%', "%%")
            .replace('\\', "\\\\");
        format!("[Desktop Entry]\nType=Application\nName=Matr\nExec=\"{quoted}\"\nTerminal=false\n")
    }

    pub fn enabled() -> Result<bool> {
        Ok(config_file()?.is_file())
    }

    pub fn set_enabled(enabled: bool) -> Result<()> {
        let path = config_file()?;
        if enabled {
            let exe = env::current_exe()?;
            let exe = exe.to_str().context("Executable path is not valid UTF-8")?;
            fs::create_dir_all(path.parent().context("Invalid startup path")?)?;
            fs::write(&path, contents(exe)).context("Cannot write startup settings")?;
        } else {
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error).context("Cannot remove startup settings"),
            }
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn escapes_executable_path() {
            let entry = contents("/Applications/A & B/Matr");
            #[cfg(target_os = "macos")]
            assert!(entry.contains("A &amp; B"));
            #[cfg(target_os = "linux")]
            assert!(entry.contains("Exec=\"/Applications/A & B/Matr\""));
        }
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod platform {
    use anyhow::{bail, Result};
    pub fn enabled() -> Result<bool> {
        Ok(false)
    }
    pub fn set_enabled(_: bool) -> Result<()> {
        bail!("Unsupported platform")
    }
}
