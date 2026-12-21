//! The figures about the computer itself, from the file the host reader
//! (`host/lus-desk-host.py`) writes every 10 minutes. The container only reads it.

use serde::Deserialize;

use crate::desk::{Format, HostPart};
use crate::services::{Figure, Problem};

/// Where the container finds the file, unless `LUS_DESK_HOST` says otherwise.
pub const FILE: &str = "/host/facts.json";
/// Three missed runs of the 10-minute timer.
const STALE: u64 = 30 * 60;
/// Borg's own limit for a daily backup that has gone missing.
const BACKUP_LATE: u64 = 26 * 3600;
/// freshclam looks for new signatures every few hours.
const SIGNATURES_LATE: u64 = 2 * 86400;
/// `raid-check` runs every week.
const CHECK_LATE: u64 = 8 * 86400;
/// Time to renew the key before Tailscale logs the server out.
const KEY_SOON: u64 = 14 * 86400;

#[derive(Debug, Default, Deserialize)]
pub struct Facts {
    written: u64,
    borgmatic: Option<Run>,
    raid: Option<Raid>,
    nextcloud: Option<Nextcloud>,
    updates: Option<Updates>,
    fail2ban: Option<Fail2ban>,
    clamav: Option<Clamav>,
    tailscale: Option<Tailscale>,
}

/// The last run of a systemd service.
#[derive(Debug, Deserialize)]
struct Run {
    running: bool,
    ok: bool,
    finished: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct Raid {
    arrays: u64,
    degraded: u64,
    /// `None` without `raid-check`.
    check: Option<Run>,
}

#[derive(Debug, Deserialize)]
struct Nextcloud {
    last_archive: Option<u64>,
    running: bool,
}

#[derive(Debug, Deserialize)]
struct Updates {
    packages: u64,
    /// `None` without fwupd.
    firmware: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct Fail2ban {
    jails: u64,
    banned: u64,
}

#[derive(Debug, Deserialize)]
struct Clamav {
    signatures: u64,
}

#[derive(Debug, Deserialize)]
struct Tailscale {
    devices: u64,
    online: u64,
    key_expiry: Option<u64>,
}

fn figure(label: &str, value: impl Into<serde_json::Value>, format: Format, alert: bool) -> Figure {
    Figure {
        label: label.into(),
        value: value.into(),
        format,
        extra: false,
        alert,
    }
}

impl Facts {
    /// The parts the reader could read, which the gallery offers.
    pub fn parts(&self) -> Vec<HostPart> {
        let has = [
            (HostPart::Backup, self.borgmatic.is_some()),
            (HostPart::Raid, self.raid.is_some()),
            (HostPart::Updates, self.updates.is_some()),
            (HostPart::Fail2ban, self.fail2ban.is_some()),
            (HostPart::Clamav, self.clamav.is_some()),
            (HostPart::Tailscale, self.tailscale.is_some()),
        ];
        has.into_iter()
            .filter_map(|(part, has)| has.then_some(part))
            .collect()
    }
}

/// The facts in `text`, the content of the file, when it is there and recent.
pub fn read(text: Option<&str>, now: u64) -> Result<Facts, Problem> {
    let text = text.ok_or(Problem::NoHost)?;
    let facts: Facts = serde_json::from_str(text)
        .map_err(|error| Problem::Unexpected(format!("the host file: {error}")))?;
    let age = now.saturating_sub(facts.written);
    if age > STALE {
        return Err(Problem::HostLate(age / 60));
    }
    Ok(facts)
}

/// "backup" and "backup-age" for a daily backup, which alert when it failed or
/// is older than a day and two hours.
fn backup(running: bool, ok: bool, last: Option<u64>, now: u64) -> Vec<Figure> {
    let age = last.map(|last| now.saturating_sub(last));
    let late = age.is_none_or(|age| age > BACKUP_LATE);
    let state = match () {
        () if running => "running",
        () if !ok => "failed",
        () if late => "late",
        () => "ok",
    };
    let mut figures = vec![figure(
        "backup",
        state,
        Format::Text,
        !running && (late || !ok),
    )];
    if let Some(age) = age {
        figures.push(figure("backup-age", age, Format::Seconds, !running && late));
    }
    figures
}

/// The figures of one part; a part the reader could not read is a problem.
pub fn figures(facts: &Facts, part: HostPart, now: u64) -> Result<Vec<Figure>, Problem> {
    let missing = || Problem::Unexpected("the host reader could not read it: see its log".into());
    Ok(match part {
        HostPart::Backup => {
            let borg = facts.borgmatic.as_ref().ok_or_else(missing)?;
            backup(borg.running, borg.ok, borg.finished, now)
        }
        HostPart::Raid => {
            let raid = facts.raid.as_ref().ok_or_else(missing)?;
            let mut figures = vec![
                figure("arrays", raid.arrays, Format::Number, false),
                figure("degraded", raid.degraded, Format::Number, raid.degraded > 0),
            ];
            if let Some(check) = &raid.check {
                let age = check.finished.map(|last| now.saturating_sub(last));
                let late = age.is_none_or(|age| age > CHECK_LATE);
                let state = match () {
                    () if check.running => "running",
                    () if !check.ok => "failed",
                    () => "ok",
                };
                figures.push(figure("check", state, Format::Text, state == "failed"));
                if let Some(age) = age {
                    figures.push(figure(
                        "check-age",
                        age,
                        Format::Seconds,
                        !check.running && late,
                    ));
                }
            }
            figures
        }
        HostPart::Updates => {
            let updates = facts.updates.as_ref().ok_or_else(missing)?;
            let mut figures = vec![figure("packages", updates.packages, Format::Number, false)];
            if let Some(firmware) = updates.firmware {
                figures.push(figure("firmware", firmware, Format::Number, false));
            }
            figures
        }
        HostPart::Fail2ban => {
            let ban = facts.fail2ban.as_ref().ok_or_else(missing)?;
            vec![
                figure("banned", ban.banned, Format::Number, false),
                // No jail means fail2ban protects nothing.
                Figure {
                    extra: true,
                    ..figure("jails", ban.jails, Format::Number, ban.jails == 0)
                },
            ]
        }
        HostPart::Clamav => {
            let clam = facts.clamav.as_ref().ok_or_else(missing)?;
            let age = now.saturating_sub(clam.signatures);
            vec![figure(
                "signatures-age",
                age,
                Format::Seconds,
                age > SIGNATURES_LATE,
            )]
        }
        HostPart::Tailscale => {
            let tailscale = facts.tailscale.as_ref().ok_or_else(missing)?;
            let mut figures = vec![
                figure("online", tailscale.online, Format::Number, false),
                figure("devices", tailscale.devices, Format::Number, false),
            ];
            if let Some(expiry) = tailscale.key_expiry {
                let left = expiry.saturating_sub(now);
                figures.push(figure("key-expiry", left, Format::Seconds, left < KEY_SOON));
            }
            figures
        }
    })
}

/// The backup figures of the Nextcloud block, when the reader wrote them.
pub fn nextcloud_backup(facts: &Facts, now: u64) -> Vec<Figure> {
    let Some(nextcloud) = &facts.nextcloud else {
        return Vec::new();
    };
    // A list without a new archive is a backup that did not finish.
    backup(nextcloud.running, true, nextcloud.last_archive, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_797_808_780;

    /// What the reader wrote on the server, root parts included.
    fn written() -> String {
        format!(
            r#"{{"written": {NOW}, "borgmatic": {{"running": false, "ok": true, "finished": 1797726964}},
            "raid": {{"arrays": 0, "degraded": 0, "check": {{"running": false, "ok": true, "finished": 1797724818}}}},
            "nextcloud": {{"last_archive": 1797724909, "running": false}},
            "updates": {{"packages": 105, "firmware": 2}},
            "fail2ban": {{"jails": 1, "banned": 3}},
            "clamav": {{"signatures": 1797748020}},
            "tailscale": {{"devices": 6, "online": 3, "key_expiry": null}}}}"#
        )
    }

    fn values(figures: &[Figure]) -> Vec<(String, serde_json::Value, bool)> {
        figures
            .iter()
            .map(|f| (f.label.clone(), f.value.clone(), f.alert))
            .collect()
    }

    #[test]
    fn reads_each_part_of_the_file() {
        let facts = read(Some(&written()), NOW).expect("facts");
        let backup = figures(&facts, HostPart::Backup, NOW).expect("backup");
        assert_eq!(
            values(&backup),
            [
                ("backup".into(), "ok".into(), false),
                ("backup-age".into(), 81816.into(), false)
            ]
        );
        let raid = figures(&facts, HostPart::Raid, NOW).expect("raid");
        let labels: Vec<_> = raid.iter().map(|f| f.label.as_str()).collect();
        assert_eq!(labels, ["arrays", "degraded", "check", "check-age"]);
        assert!(raid.iter().all(|f| !f.alert));
        let updates = figures(&facts, HostPart::Updates, NOW).expect("updates");
        assert_eq!(updates[0].value, 105);
        let ban = figures(&facts, HostPart::Fail2ban, NOW).expect("fail2ban");
        assert_eq!(
            values(&ban),
            [
                ("banned".into(), 3.into(), false),
                ("jails".into(), 1.into(), false)
            ]
        );
        assert!(ban[1].extra);
        let clam = figures(&facts, HostPart::Clamav, NOW).expect("clamav");
        assert_eq!(clam[0].label, "signatures-age");
        // A key that never expires has no figure.
        let tailscale = figures(&facts, HostPart::Tailscale, NOW).expect("tailscale");
        assert_eq!(tailscale.len(), 2);
        assert_eq!(nextcloud_backup(&facts, NOW)[0].value, "ok");
    }

    #[test]
    fn alerts_on_a_failed_or_late_backup_but_not_on_one_running() {
        let day = 86400;
        let failed = backup(false, false, Some(NOW - 3600), NOW);
        assert_eq!(values(&failed)[0], ("backup".into(), "failed".into(), true));
        let late = backup(false, true, Some(NOW - 2 * day), NOW);
        assert_eq!(values(&late)[0], ("backup".into(), "late".into(), true));
        assert!(late[1].alert);
        let never = backup(false, true, None, NOW);
        assert_eq!(values(&never), [("backup".into(), "late".into(), true)]);
        let running = backup(true, true, Some(NOW - 2 * day), NOW);
        assert_eq!(
            values(&running)[0],
            ("backup".into(), "running".into(), false)
        );
        assert!(!running[1].alert);
    }

    #[test]
    fn alerts_on_old_signatures_and_a_key_about_to_expire() {
        let text = format!(
            r#"{{"written": {NOW}, "clamav": {{"signatures": {}}},
            "tailscale": {{"devices": 1, "online": 1, "key_expiry": {}}}}}"#,
            NOW - 3 * 86400,
            NOW + 86400
        );
        let facts = read(Some(&text), NOW).expect("facts");
        // The other part of the file is missing: that block says so.
        assert!(figures(&facts, HostPart::Fail2ban, NOW).is_err());
        let clam = figures(&facts, HostPart::Clamav, NOW).expect("clamav");
        assert_eq!(
            values(&clam),
            [("signatures-age".into(), (3 * 86400).into(), true)]
        );
        let tailscale = figures(&facts, HostPart::Tailscale, NOW).expect("tailscale");
        assert_eq!(
            values(&tailscale)[2],
            ("key-expiry".into(), 86400.into(), true)
        );
        assert!(figures(&facts, HostPart::Backup, NOW).is_err());
        assert!(nextcloud_backup(&facts, NOW).is_empty());
    }

    #[test]
    fn alerts_on_a_missing_disk_a_failed_check_or_an_old_one() {
        let text = format!(
            r#"{{"written": {NOW}, "raid": {{"arrays": 1, "degraded": 1,
            "check": {{"running": false, "ok": false, "finished": {}}}}}}}"#,
            NOW - 9 * 86400
        );
        let facts = read(Some(&text), NOW).expect("facts");
        let raid = figures(&facts, HostPart::Raid, NOW).expect("raid");
        let alerts: Vec<_> = raid.iter().map(|f| (f.label.as_str(), f.alert)).collect();
        assert_eq!(
            alerts,
            [
                ("arrays", false),
                ("degraded", true),
                ("check", true),
                ("check-age", true)
            ]
        );
        // Without raid-check only the arrays.
        let text = format!(
            r#"{{"written": {NOW}, "raid": {{"arrays": 0, "degraded": 0, "check": null}}}}"#
        );
        let facts = read(Some(&text), NOW).expect("facts");
        assert_eq!(figures(&facts, HostPart::Raid, NOW).expect("raid").len(), 2);
    }

    #[test]
    fn shows_only_the_packages_without_fwupd() {
        let text =
            format!(r#"{{"written": {NOW}, "updates": {{"packages": 4, "firmware": null}}}}"#);
        let facts = read(Some(&text), NOW).expect("facts");
        let updates = figures(&facts, HostPart::Updates, NOW).expect("updates");
        assert_eq!(values(&updates), [("packages".into(), 4.into(), false)]);
    }

    #[test]
    fn says_when_the_reader_is_missing_or_stopped() {
        assert_eq!(read(None, NOW).err(), Some(Problem::NoHost));
        let late = read(Some(&written()), NOW + 31 * 60).err();
        assert_eq!(late, Some(Problem::HostLate(31)));
        assert!(matches!(read(Some("{"), NOW), Err(Problem::Unexpected(_))));
    }
}
