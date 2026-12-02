//! Command-line arguments.

/// What this run of `menyou.exe` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Start MenYou.
    Run,
    /// Bring Explorer's taskbar back and exit, for a user who got stuck without one.
    RestoreTaskbar,
    /// Ask a running MenYou to quit.
    Quit,
    /// Internal: wait for MenYou with this process id to end, then restore the taskbar if needed.
    Watchdog(u32),
    Help,
    Version,
}

pub const USAGE: &str = "\
Usage: menyou [option]

  (no option)         start MenYou
  --quit              ask a running MenYou to quit
  --restore-taskbar   bring the Windows taskbar back and exit
  --version           print the version
  --help              print this help";

/// Parses the arguments after the program name.
pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Command, String> {
    let mut args = args.into_iter();
    let command = match args.next().as_deref() {
        None => Command::Run,
        Some("--restore-taskbar") => Command::RestoreTaskbar,
        Some("--quit") => Command::Quit,
        Some("--help" | "-h" | "/?") => Command::Help,
        Some("--version" | "-V") => Command::Version,
        Some("--watchdog") => {
            let pid = args
                .next()
                .and_then(|p| p.parse().ok())
                .ok_or("--watchdog needs a process id")?;
            Command::Watchdog(pid)
        }
        Some(other) => return Err(format!("unknown option {other}\n\n{USAGE}")),
    };
    match args.next() {
        None => Ok(command),
        Some(extra) => Err(format!("unexpected argument {extra}\n\n{USAGE}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Command, String> {
        parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn no_arguments_runs() {
        assert_eq!(p(&[]), Ok(Command::Run));
    }

    #[test]
    fn options() {
        assert_eq!(p(&["--restore-taskbar"]), Ok(Command::RestoreTaskbar));
        assert_eq!(p(&["--quit"]), Ok(Command::Quit));
        assert_eq!(p(&["--watchdog", "1234"]), Ok(Command::Watchdog(1234)));
    }

    #[test]
    fn bad_input_is_an_error() {
        assert!(p(&["--watchdog"]).is_err());
        assert!(p(&["--watchdog", "x"]).is_err());
        assert!(p(&["--nope"]).is_err());
        assert!(p(&["--quit", "extra"]).is_err());
    }
}
