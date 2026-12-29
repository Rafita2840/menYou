//! Command-line arguments.

use std::path::PathBuf;

/// What this run of `menyou.exe` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Start MenYou.
    Run,
    /// Bring Explorer's taskbar back and exit, for a user who got stuck without one.
    RestoreTaskbar,
    /// Ask a running MenYou to quit.
    Quit,
    /// Print the config file's JSON Schema.
    PrintSchema,
    /// Internal: wait for MenYou with this process id to end, then restore the taskbar if needed.
    Watchdog(u32),
    /// Internal, run once by Windows at sign-in: give the taskbar back if the last
    /// session ended before MenYou could, unless MenYou is about to start anyway.
    LogonRestore,
    Help,
    Version,
}

/// Everything parsed from the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub command: Command,
    /// `--config <path>`: use this config file instead of the default.
    pub config: Option<PathBuf>,
}

pub const USAGE: &str = "\
Usage: menyou [--config <file>] [option]

  (no option)         start MenYou
  --config <file>     use this config file (default: %USERPROFILE%\\.config\\menyou\\config.yaml,
                      or MENYOU_CONFIG when set)
  --quit              ask a running MenYou to quit
  --restore-taskbar   bring the Windows taskbar back and exit
  --print-schema      print the config file's JSON Schema
  --version           print the version
  --help              print this help";

/// Parses the arguments after the program name.
pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Args, String> {
    let mut args = args.into_iter();
    let mut command = None;
    let mut config = None;
    while let Some(arg) = args.next() {
        let next = match arg.as_str() {
            "--config" => {
                let path = args.next().ok_or("--config needs a file")?;
                config = Some(PathBuf::from(path));
                continue;
            }
            "--restore-taskbar" => Command::RestoreTaskbar,
            "--quit" => Command::Quit,
            "--print-schema" => Command::PrintSchema,
            "--logon-restore" => Command::LogonRestore,
            "--help" | "-h" | "/?" => Command::Help,
            "--version" | "-V" => Command::Version,
            "--watchdog" => {
                let pid = args
                    .next()
                    .and_then(|p| p.parse().ok())
                    .ok_or("--watchdog needs a process id")?;
                Command::Watchdog(pid)
            }
            other => return Err(format!("unknown option {other}\n\n{USAGE}")),
        };
        if command.replace(next).is_some() {
            return Err(format!("give one option at a time\n\n{USAGE}"));
        }
    }
    Ok(Args {
        command: command.unwrap_or(Command::Run),
        config,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Args, String> {
        parse(args.iter().map(|s| s.to_string()))
    }

    fn command(args: &[&str]) -> Result<Command, String> {
        p(args).map(|a| a.command)
    }

    #[test]
    fn no_arguments_runs() {
        assert_eq!(command(&[]), Ok(Command::Run));
    }

    #[test]
    fn options() {
        assert_eq!(command(&["--restore-taskbar"]), Ok(Command::RestoreTaskbar));
        assert_eq!(command(&["--quit"]), Ok(Command::Quit));
        assert_eq!(command(&["--print-schema"]), Ok(Command::PrintSchema));
        assert_eq!(command(&["--logon-restore"]), Ok(Command::LogonRestore));
        assert_eq!(
            command(&["--watchdog", "1234"]),
            Ok(Command::Watchdog(1234))
        );
    }

    #[test]
    fn config_path_goes_with_any_command() {
        let args = p(&["--config", "my.yaml"]).unwrap();
        assert_eq!(args.command, Command::Run);
        assert_eq!(args.config, Some(PathBuf::from("my.yaml")));
        let args = p(&["--quit", "--config", "x.yaml"]).unwrap();
        assert_eq!(args.command, Command::Quit);
    }

    #[test]
    fn bad_input_is_an_error() {
        assert!(p(&["--watchdog"]).is_err());
        assert!(p(&["--watchdog", "x"]).is_err());
        assert!(p(&["--config"]).is_err());
        assert!(p(&["--nope"]).is_err());
        assert!(p(&["--quit", "--restore-taskbar"]).is_err());
    }
}
