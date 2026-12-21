<p align="center">
  <img src="docs/images/hero.png" alt="Lu's Desk on a computer and on a phone">
</p>

# Lu's Desk

[![CI](https://github.com/LiukScot/lus-desk/actions/workflows/ci.yml/badge.svg)](https://github.com/LiukScot/lus-desk/actions/workflows/ci.yml)
[![Licence: GPL-3.0](https://img.shields.io/github/license/LiukScot/lus-desk)](LICENSE)
[![Image](https://img.shields.io/badge/image-ghcr.io%2Fliukscot%2Flus--desk-blue?logo=docker&logoColor=white)](https://github.com/LiukScot/lus-desk/pkgs/container/lus-desk)
[![Last commit](https://img.shields.io/github/last-commit/LiukScot/lus-desk)](https://github.com/LiukScot/lus-desk/commits/main)

The start page of your home server: your links, the figures of your services,
the state of your containers, temperatures and network traffic. You arrange it
from the browser, on the computer and on the phone.

## What you get

- **Arranged from the page.** Drag blocks and groups, resize them from the
  corner, add pages. Each change is saved at once. A password keeps editing to
  you; anyone on your network can look.
- **Widgets for your services.** Immich, Nextcloud, Pi-hole, Arcane, Beszel,
  Uptime Kuma, Scrutiny, Speedtest Tracker, Home Assistant, NextDNS and
  Cloudflare, and one for any service that answers with JSON. Pick one from the
  widget list and type its address and key. When it runs in Docker, the address
  is already filled in.
- **The computer itself.** Temperatures and network traffic with the last hour
  of history, from Glances. Backups, system updates, RAID, fail2ban, ClamAV and
  Tailscale, from a small reader on the host.
- **Container state.** A dot on each block says whether its container runs.
- **A layout for the phone.** Small screens get their own arrangement, which
  you edit apart from the computer's. Light and dark theme follow the device.
- **Small.** One program of 17 MB with the page inside, about 10 MB of memory,
  no database. Keys stay on the server and never reach the browser.

## Screenshots

<p align="center">
  <img src="docs/images/edit.png" alt="Edit mode: a selected block with its buttons and size handle, the widget list and the saved status">
</p>
<p align="center">
  <img src="docs/images/widgets.png" alt="A wall of widgets for containers, backups, photos, DNS and the house, in dark and light theme">
</p>

## Try it

You need Docker with Compose 2.24 or later.

```bash
git clone https://github.com/LiukScot/lus-desk.git && cd lus-desk
mkdir -p data && cp examples/desk.json data/
echo "LUS_DESK_PASSWORD='choose-a-password'" > .env
docker compose up -d --build
```

Open <http://localhost:8080>, press the pencil and enter the password.

## Learn more

- [Setup](docs/setup.md): settings, Glances, Docker, keys, and `desk.json` by
  hand.
- [Host reader](host/README.md): backups, updates and the other parts of the
  computer.
- [Development](docs/development.md): building, running and the checks.
- [Product](PRODUCT.md): what is built and why.

## Licence

[GPL-3.0](LICENSE).
