# Host reader

Backups, RAID, updates, fail2ban, ClamAV and Tailscale answer only to root on the
computer itself, so Lu's Desk cannot ask them from its container. This reader
runs as root every 10 minutes, writes what it finds to
`/var/lib/lus-desk-host/facts.json`, and the container reads that file, mounted
read-only. The container gets no new permission.

It needs Python 3 and reads, when they are there: `borgmatic.service`, the
backup list of Nextcloud AIO, `/proc/mdstat`, `raid-check.service` (Fedora) or
`mdcheck_start.service` (Debian, Ubuntu), `dnf5` or `apt`, `fwupdmgr`, `fail2ban-client`, `sigtool`
and `tailscale`. A missing tool leaves its part out of the file, and the reason
in `journalctl -u lus-desk-host`.

## Install

```bash
sudo install -m 755 lus-desk-host.py /usr/local/bin/ && sudo install -m 644 lus-desk-host.service lus-desk-host.timer /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now lus-desk-host.timer
```

Then mount the folder in the container, in `docker-compose.yml`:

```yaml
    volumes:
      - /var/lib/lus-desk-host:/host:ro
```

## Widgets

| `widget`                                      | Figures                                          |
| --------------------------------------------- | ------------------------------------------------ |
| `{"type": "host", "part": "backup"}`          | borgmatic: state of the last backup and its age  |
| `{"type": "host", "part": "raid"}`            | Arrays, degraded arrays, last weekly check       |
| `{"type": "host", "part": "updates"}`         | Packages waiting; firmware too, with fwupd       |
| `{"type": "host", "part": "fail2ban"}`        | IPs banned now; jails, as another figure         |
| `{"type": "host", "part": "clamav"}`          | Age of the ClamAV signatures                     |
| `{"type": "host", "part": "tailscale"}`       | Devices online, all devices, days left on the key |

A `nextcloud` block also shows its last backup, from the same file.

Logos that fit, in `icon` (dark theme) and `icon_light`, from
[Dashboard Icons](https://dashboardicons.com) and [selfh.st](https://selfh.st/icons):
`borgmatic-light.svg` and `borgmatic.svg`, `cockpit-light.svg` and `cockpit.svg`,
`tailscale-light.svg` and `tailscale.svg`, `png/fail2ban.png`, and selfh.st's
`clamav.svg`. RAID has no logo of its own: a disk such as
`https://api.iconify.design/lucide/hard-drive.svg?color=%23ffffff` works, with
`%23000000` for the light theme.

A figure turns red with a warning sign when a backup failed or is older than
26 hours, when an array is degraded or `raid-check` failed or is older than 8
days, when the ClamAV signatures are older than 2 days, or when the
Tailscale key expires in less than 14 days. A block says so when the file is
older than 30 minutes.

## Remove

```bash
sudo systemctl disable --now lus-desk-host.timer && sudo rm /usr/local/bin/lus-desk-host.py /etc/systemd/system/lus-desk-host.* && sudo rm -r /var/lib/lus-desk-host
```
