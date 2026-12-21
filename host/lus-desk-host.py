#!/usr/bin/python3 -I
"""Writes what Lu's Desk shows about the computer itself: backups, RAID,
updates, fail2ban, ClamAV and Tailscale. It runs as root from a systemd timer, because
these tools answer only to root; the container only reads the file.

Each part that fails is left out and logged; the others are still written.
Usage: lus-desk-host.py [file], by default /var/lib/lus-desk-host/facts.json.
"""

import json
import os
import shutil
import subprocess
import sys
import time
from datetime import datetime, timezone

FILE = sys.argv[1] if len(sys.argv) > 1 else "/var/lib/lus-desk-host/facts.json"
NEXTCLOUD_ARCHIVES = (
    "/var/lib/docker/volumes/nextcloud_aio_mastercontainer/_data/data/backup_archives.list"
)
CLAMAV = "/var/lib/clamav"


def run(*command: str, fine: tuple[int, ...] = (0,)) -> str:
    done = subprocess.run(command, capture_output=True, text=True, timeout=120)
    if done.returncode not in fine:
        raise RuntimeError(f"{command[0]} ended with {done.returncode}: {done.stderr.strip()[:200]}")
    return done.stdout


def unit(name: str) -> dict:
    """How the last run of a systemd service ended."""
    shown = run(
        "systemctl", "show", name, "--timestamp=unix",
        "-p", "ActiveState", "-p", "Result", "-p", "ExecMainStatus", "-p", "ExecMainExitTimestamp",
    )
    values = dict(line.split("=", 1) for line in shown.splitlines() if "=" in line)
    finished = values.get("ExecMainExitTimestamp", "").lstrip("@")
    return {
        "running": values.get("ActiveState") in ("activating", "active"),
        "ok": values.get("Result") == "success" and values.get("ExecMainStatus") == "0",
        "finished": int(finished) if finished.isdigit() else None,
    }


def loaded(name: str) -> bool:
    shown = run("systemctl", "show", name, "-p", "LoadState")
    return shown.strip() == "LoadState=loaded"


def borgmatic() -> dict:
    return unit("borgmatic.service")


def raid() -> dict:
    with open("/proc/mdstat") as mdstat:
        found = arrays(mdstat.read())
    # Fedora has raid-check, Debian and Ubuntu mdcheck.
    checks = [name for name in ("raid-check.service", "mdcheck_start.service") if loaded(name)]
    return {**found, "check": unit(checks[0]) if checks else None}


def arrays(mdstat: str) -> dict:
    """The arrays of /proc/mdstat: "md0 : active raid1 sdb1[1] sda1[0]", then a line
    ending in "[2/2] [UU]", where "_" is a missing disk."""
    lines = mdstat.splitlines()
    disks = [line.rsplit("[", 1)[-1] for line in lines if line.rstrip().endswith("]") and "/" in line]
    return {
        "arrays": sum(1 for line in lines if line.startswith("md")),
        "degraded": sum(1 for state in disks if "_" in state),
    }


def nextcloud() -> dict:
    with open(NEXTCLOUD_ARCHIVES) as archives:
        lines = [line.strip() for line in archives if line.strip()]
    # "20261220_000147-nextcloud-aio,2026-12-20 00:01:49", in UTC.
    last = lines[-1].split(",")[1] if lines else None
    started = (
        int(datetime.strptime(last, "%Y-%m-%d %H:%M:%S").replace(tzinfo=timezone.utc).timestamp())
        if last
        else None
    )
    state = subprocess.run(
        ["docker", "inspect", "-f", "{{.State.Running}}", "nextcloud-aio-borgbackup"],
        capture_output=True, text=True, timeout=30,
    )
    return {"last_archive": started, "running": state.stdout.strip() == "true"}


def updates() -> dict:
    # Both read the lists the system already downloaded: nothing is fetched here.
    if shutil.which("dnf5"):
        names = run(
            "dnf5", "repoquery", "--upgrades", "--cacheonly", "--latest-limit=1", "--qf", "%{name}\n"
        )
        packages = len(set(names.split()))
    elif shutil.which("apt"):
        packages = upgradable(run("apt", "list", "--upgradable"))
    else:
        raise RuntimeError("neither dnf5 nor apt is installed")
    firmware = None
    if shutil.which("fwupdmgr"):
        # fwupdmgr ends with 2 when there is nothing to update.
        found = run("fwupdmgr", "get-updates", "--json", "--no-unreported-check", fine=(0, 2))
        devices = json.loads(found) if found.strip().startswith("{") else {}
        firmware = sum(1 for device in devices.get("Devices", []) if device.get("Releases"))
    return {"packages": packages, "firmware": firmware}


def upgradable(listed: str) -> int:
    """The packages in `apt list --upgradable`: "bash/stable 5.2-3 amd64 [upgradable from: 5.2-2]"."""
    return sum(1 for line in listed.splitlines() if "[upgradable from:" in line)


def fail2ban() -> dict:
    status = run("fail2ban-client", "status")
    jails = status.split("Jail list:", 1)[1].replace(",", " ").split() if "Jail list:" in status else []
    banned = 0
    for jail in jails:
        for line in run("fail2ban-client", "status", jail).splitlines():
            if "Currently banned:" in line:
                banned += int(line.split(":", 1)[1])
    return {"jails": len(jails), "banned": banned}


def clamav() -> dict:
    daily = next(
        os.path.join(CLAMAV, name) for name in ("daily.cld", "daily.cvd")
        if os.path.exists(os.path.join(CLAMAV, name))
    )
    for line in run("sigtool", "--info", daily).splitlines():
        if line.startswith("Build time:"):
            built = datetime.strptime(line.split(":", 1)[1].strip(), "%d %b %Y %H:%M %z")
            return {"signatures": int(built.timestamp())}
    raise RuntimeError("sigtool gave no build time")


def tailscale() -> dict:
    status = json.loads(run("tailscale", "status", "--json"))
    peers = (status.get("Peer") or {}).values()
    expiry = status.get("Self", {}).get("KeyExpiry")
    return {
        "devices": len(peers),
        "online": sum(1 for peer in peers if peer.get("Online")),
        "key_expiry": int(datetime.fromisoformat(expiry).timestamp()) if expiry else None,
    }


def main() -> None:
    facts: dict = {"written": int(time.time())}
    for part in (borgmatic, raid, nextcloud, updates, fail2ban, clamav, tailscale):
        try:
            facts[part.__name__] = part()
        except Exception as error:  # noqa: BLE001 - one part failing must not stop the others
            print(f"[developer] {part.__name__} could not be read: {error}", file=sys.stderr)
    os.makedirs(os.path.dirname(FILE), exist_ok=True)
    temporary = FILE + ".new"
    with open(temporary, "w") as file:
        json.dump(facts, file)
    os.chmod(temporary, 0o644)
    os.replace(temporary, FILE)


if __name__ == "__main__":
    main()
