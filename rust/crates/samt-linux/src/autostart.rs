//! "Start with my session" (Phase 1, task E): whether `samt.service` starts
//! with the user's session. Only the enablement changes; the running app is
//! never started or stopped.

use std::io;
use std::process::{Command, Stdio};

pub(crate) const UNIT: &str = "samt.service";

/// What one `systemctl --user` call answered.
pub(crate) struct Reply {
    pub(crate) success: bool,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

/// Runs `systemctl --user <args>`. Tests use a fake: the real service is the
/// user's running SAMT.
pub(crate) trait Systemctl {
    fn run(&self, args: &[&str]) -> io::Result<Reply>;
}

pub(crate) struct UserSystemd;

impl Systemctl for UserSystemd {
    fn run(&self, args: &[&str]) -> io::Result<Reply> {
        let output = Command::new("systemctl")
            .arg("--user")
            .args(args)
            // Keeps error messages in English, so they can be recognised.
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .output()?;
        Ok(Reply {
            success: output.status.success(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum UnitStatus {
    /// Nothing was asked: snapshots and tests.
    #[default]
    NotChecked,
    Enabled,
    Disabled,
    NotInstalled,
    Masked,
    /// The unit cannot be enabled or disabled (static, generated, alias...).
    Fixed,
    /// systemd could not be asked.
    Unknown,
}

/// Whether the user service starts with the session.
#[derive(Default)]
pub(crate) struct AutostartState {
    pub(crate) status: UnitStatus,
    /// A change is running.
    pub(crate) busy: bool,
    /// The last change did not take effect.
    pub(crate) failed: bool,
}

impl AutostartState {
    /// Asks the system. Only called by a live app.
    pub(crate) fn probe() -> Self {
        Self {
            status: read_status(&UserSystemd),
            ..Self::default()
        }
    }

    pub(crate) fn is_on(&self) -> bool {
        self.status == UnitStatus::Enabled
    }

    pub(crate) fn can_toggle(&self) -> bool {
        !self.busy && matches!(self.status, UnitStatus::Enabled | UnitStatus::Disabled)
    }

    /// String key explaining why the switch is off limits or did not move.
    pub(crate) fn hint_key(&self) -> Option<&'static str> {
        match self.status {
            UnitStatus::NotInstalled => Some("about.autostart_not_installed"),
            UnitStatus::Masked => Some("about.autostart_masked"),
            UnitStatus::Fixed => Some("about.autostart_fixed"),
            UnitStatus::Unknown => Some("about.autostart_unknown"),
            _ if self.failed => Some("about.autostart_failed"),
            _ => None,
        }
    }
}

pub(crate) fn read_status(systemctl: &dyn Systemctl) -> UnitStatus {
    let reply = match systemctl.run(&["is-enabled", UNIT]) {
        Ok(reply) => reply,
        Err(err) => {
            eprintln!("samt-linux: could not run systemctl ({err})");
            return UnitStatus::Unknown;
        }
    };
    // The exit code is not enough: the state word says what can be done.
    match reply.stdout.lines().next().unwrap_or("").trim() {
        "enabled" => UnitStatus::Enabled,
        // `enabled-runtime` is gone after a reboot; `enable` makes it last.
        "disabled" | "enabled-runtime" | "linked" | "linked-runtime" | "indirect" => {
            UnitStatus::Disabled
        }
        "not-found" => UnitStatus::NotInstalled,
        "masked" | "masked-runtime" => UnitStatus::Masked,
        "static" | "generated" | "transient" | "alias" => UnitStatus::Fixed,
        // Older systemd reports a missing unit as an error only.
        "" if reply.stderr.contains("unit file state")
            && reply.stderr.contains("No such file or directory") =>
        {
            UnitStatus::NotInstalled
        }
        word => {
            eprintln!(
                "samt-linux: systemctl is-enabled: {word} {}",
                reply.stderr.trim()
            );
            UnitStatus::Unknown
        }
    }
}

/// Enables or disables the unit (never `--now`) and reads back the result.
pub(crate) fn set_enabled(systemctl: &dyn Systemctl, on: bool) -> AutostartState {
    let verb = if on { "enable" } else { "disable" };
    let ran = match systemctl.run(&[verb, UNIT]) {
        Ok(reply) => {
            if !reply.success {
                eprintln!(
                    "samt-linux: systemctl {verb} failed: {}",
                    reply.stderr.trim()
                );
            }
            reply.success
        }
        Err(err) => {
            eprintln!("samt-linux: could not run systemctl ({err})");
            false
        }
    };
    let status = read_status(systemctl);
    // Disabling a linked unit removes the link too, so it then reads as missing.
    let reached = match status {
        UnitStatus::Enabled => on,
        UnitStatus::Disabled | UnitStatus::NotInstalled => !on,
        _ => false,
    };
    AutostartState {
        status,
        busy: false,
        failed: !(ran && reached),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::*;

    /// Answers from a script and records what was asked.
    struct Fake {
        replies: RefCell<VecDeque<io::Result<Reply>>>,
        calls: RefCell<Vec<String>>,
    }

    impl Fake {
        fn new(replies: impl IntoIterator<Item = io::Result<Reply>>) -> Self {
            Self {
                replies: RefCell::new(replies.into_iter().collect()),
                calls: RefCell::default(),
            }
        }
    }

    impl Systemctl for Fake {
        fn run(&self, args: &[&str]) -> io::Result<Reply> {
            self.calls.borrow_mut().push(args.join(" "));
            self.replies
                .borrow_mut()
                .pop_front()
                .expect("unexpected systemctl call")
        }
    }

    fn reply(success: bool, stdout: &str, stderr: &str) -> io::Result<Reply> {
        Ok(Reply {
            success,
            stdout: stdout.into(),
            stderr: stderr.into(),
        })
    }

    fn status_of(answer: io::Result<Reply>) -> UnitStatus {
        let fake = Fake::new([answer]);
        let status = read_status(&fake);
        assert_eq!(*fake.calls.borrow(), ["is-enabled samt.service"]);
        status
    }

    #[test]
    fn reads_enabled_and_disabled() {
        assert_eq!(status_of(reply(true, "enabled\n", "")), UnitStatus::Enabled);
        assert_eq!(
            status_of(reply(false, "disabled\n", "")),
            UnitStatus::Disabled
        );
    }

    #[test]
    fn a_missing_unit_is_not_installed() {
        assert_eq!(
            status_of(reply(false, "not-found\n", "")),
            UnitStatus::NotInstalled
        );
        let old = "Failed to get unit file state for samt.service: No such file or directory\n";
        assert_eq!(status_of(reply(false, "", old)), UnitStatus::NotInstalled);
    }

    #[test]
    fn a_command_failure_is_unknown() {
        let missing = io::Error::from(io::ErrorKind::NotFound);
        assert_eq!(status_of(Err(missing)), UnitStatus::Unknown);
        let no_bus = "Failed to connect to bus: No such file or directory\n";
        assert_eq!(status_of(reply(false, "", no_bus)), UnitStatus::Unknown);
    }

    #[test]
    fn other_unit_states() {
        for (word, expected) in [
            ("enabled-runtime", UnitStatus::Disabled),
            ("linked", UnitStatus::Disabled),
            ("linked-runtime", UnitStatus::Disabled),
            ("indirect", UnitStatus::Disabled),
            ("masked", UnitStatus::Masked),
            ("masked-runtime", UnitStatus::Masked),
            ("static", UnitStatus::Fixed),
            ("generated", UnitStatus::Fixed),
            ("transient", UnitStatus::Fixed),
            ("alias", UnitStatus::Fixed),
            ("bad", UnitStatus::Unknown),
        ] {
            assert_eq!(status_of(reply(false, word, "")), expected, "{word}");
        }
    }

    #[test]
    fn switching_enables_or_disables_without_touching_the_running_app() {
        for (on, verb, word) in [(true, "enable", "enabled"), (false, "disable", "disabled")] {
            let fake = Fake::new([reply(true, "", ""), reply(on, word, "")]);
            let next = set_enabled(&fake, on);
            assert_eq!(
                *fake.calls.borrow(),
                [
                    format!("{verb} samt.service"),
                    "is-enabled samt.service".to_string()
                ]
            );
            assert_eq!(next.is_on(), on);
            assert!(!next.failed && !next.busy);
            assert_eq!(next.hint_key(), None);
        }
    }

    #[test]
    fn a_failed_change_keeps_what_systemd_says() {
        let fake = Fake::new([
            reply(false, "", "Access denied"),
            reply(false, "disabled", ""),
        ]);
        let next = set_enabled(&fake, true);
        assert_eq!(next.status, UnitStatus::Disabled);
        assert_eq!(next.hint_key(), Some("about.autostart_failed"));
        assert!(next.can_toggle(), "the user can try again");
    }

    #[test]
    fn a_change_without_effect_is_a_failure() {
        // Enabled for all users: `--user disable` succeeds but nothing moves.
        let fake = Fake::new([reply(true, "", ""), reply(true, "enabled", "")]);
        let next = set_enabled(&fake, false);
        assert!(next.failed && next.is_on());
    }

    #[test]
    fn the_switch_is_off_limits_unless_enabled_or_disabled() {
        for status in [
            UnitStatus::NotChecked,
            UnitStatus::NotInstalled,
            UnitStatus::Masked,
            UnitStatus::Fixed,
            UnitStatus::Unknown,
        ] {
            let state = AutostartState {
                status,
                ..Default::default()
            };
            assert!(!state.can_toggle() && !state.is_on(), "{status:?}");
            // Every state that was asked explains itself.
            assert_eq!(
                state.hint_key().is_none(),
                status == UnitStatus::NotChecked,
                "{status:?}"
            );
        }
    }
}
