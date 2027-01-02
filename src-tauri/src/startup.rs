//! Per-user startup registration. Enabled on install and toggleable in Settings; no admin access or script is needed.
use std::ffi::OsStr;

const BACKGROUND_ARG: &str = "--autostart";

pub fn is_background_launch<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    args.into_iter().any(|arg| arg.as_ref() == OsStr::new(BACKGROUND_ARG))
}

#[cfg(target_os = "windows")]
mod platform {
    use super::BACKGROUND_ARG;
    use std::ffi::{OsStr, OsString};
    use std::io::{self, ErrorKind};
    use std::os::windows::ffi::OsStrExt;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE_NAME: &str = "Cattos Paper";

    /// Quoting the full executable path protects spaces and Unicode in install paths.
    fn command_line(exe: &OsStr) -> OsString {
        let mut command = OsString::from("\"");
        command.push(exe);
        command.push("\" ");
        command.push(BACKGROUND_ARG);
        command
    }

    fn expected_command() -> io::Result<OsString> {
        Ok(command_line(std::env::current_exe()?.as_os_str()))
    }

    pub fn is_enabled() -> Result<bool, String> {
        let result = (|| -> io::Result<bool> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let key = match hkcu.open_subkey(RUN_KEY) {
                Ok(key) => key,
                Err(err) if err.kind() == ErrorKind::NotFound => return Ok(false),
                Err(err) => return Err(err),
            };
            match key.get_value::<OsString, _>(VALUE_NAME) {
                Ok(value) => Ok(value == expected_command()?),
                Err(err) if err.kind() == ErrorKind::NotFound => Ok(false),
                Err(err) => Err(err),
            }
        })();
        result.map_err(|err| format!("Couldn't read Windows startup registration: {err}"))
    }

    pub fn set_enabled(enabled: bool) -> Result<(), String> {
        let result = (|| -> io::Result<()> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            if enabled {
                let command = expected_command()?;
                // Windows documents a 260-character limit for Run entries.
                if command.encode_wide().count() >= 260 {
                    return Err(io::Error::new(ErrorKind::InvalidInput, "Installation path is too long."));
                }
                let (key, _) = hkcu.create_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)?;
                key.set_value(VALUE_NAME, &command)?;
            } else {
                let key = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE) {
                    Ok(key) => key,
                    Err(err) if err.kind() == ErrorKind::NotFound => return Ok(()),
                    Err(err) => return Err(err),
                };
                match key.delete_value(VALUE_NAME) {
                    Ok(()) => {},
                    Err(err) if err.kind() == ErrorKind::NotFound => {},
                    Err(err) => return Err(err),
                }
            }
            Ok(())
        })();
        result.map_err(|err| format!("Couldn't change Windows startup registration: {err}"))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn startup_command_quotes_installation_path() {
            let path = OsStr::new(r"C:\Users\Test\App Data\Cattos Paper\cattos-paper.exe");
            assert_eq!(
                command_line(path),
                OsString::from(r#""C:\Users\Test\App Data\Cattos Paper\cattos-paper.exe" --autostart"#)
            );
        }
    }
}

#[cfg(target_os = "windows")]
pub use platform::{is_enabled, set_enabled};

#[cfg(not(target_os = "windows"))]
pub fn is_enabled() -> Result<bool, String> {
    Ok(false)
}

#[cfg(not(target_os = "windows"))]
pub fn set_enabled(_enabled: bool) -> Result<(), String> {
    Err("Windows startup registration is only available on Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_background_launch_skips_settings() {
        assert!(!is_background_launch(["cattos-paper.exe"]));
        assert!(is_background_launch(["cattos-paper.exe", "--autostart"]));
        assert!(!is_background_launch(["cattos-paper.exe", "--autostart-extra"]));
        assert!(is_background_launch(vec![String::from("--autostart")]));
    }
}
