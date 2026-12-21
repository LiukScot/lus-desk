# Lu's Desk

The entry page of a home server: links, figures from its services, container
states, temperatures and network traffic. One small program, no database.

Arrange it from the page: press the pencil, enter the password, then drag blocks
and groups. "Widgets" in the edit mode lists what the server finds by itself
(temperatures, network interfaces, the parts of the [host reader](host/README.md))
and every service a widget reads: Add asks its address and key. With
`LUS_DESK_DOCKER`, the address of a service in a container is filled in.

## Start

You need Docker with Compose 2.24 or later.

```bash
git clone https://github.com/LiukScot/lus-desk.git
cd lus-desk
mkdir -p data && cp examples/desk.json data/
docker compose up -d --build
```

To use the image published on GitHub instead of building it, replace `build: .`
with `image: ghcr.io/liukscot/lus-desk:main` in `docker-compose.yml`, then run
`docker compose pull && docker compose up -d`. Each merge publishes a new one.

Open <http://localhost:8080>. The example shows one link and two charts. The
charts stay empty until you connect [Glances](#settings).

To edit from the page, set `LUS_DESK_PASSWORD` in [Settings](#settings).

The program saves in `data` as user `1000:1000`. If `id -u` and `id -g` print
other numbers, put yours in `.env`, for example `LUS_DESK_USER=1001:1001`.

Edit `data/desk.json`, then run `docker compose restart`. If the file has a
mistake the program does not start, and `docker compose logs` says where it is.

## Settings

Put them in a file named `.env`, next to `docker-compose.yml`, then run
`docker compose up -d`.

| Name               | What it is                                                                                           | Default |
| ------------------ | ---------------------------------------------------------------------------------------------------- | ------- |
| `LUS_DESK_HOSTS`   | Addresses the page is opened from, separated by commas, port included: `server.lan:8080`. `localhost` always works | none    |
| `LUS_DESK_GLANCES` | Address of [Glances](https://nicolargo.github.io/glances/) 5, for temperatures and network           | none    |
| `LUS_DESK_DOCKER`  | Address of a read-only Docker socket proxy, for the container states and the addresses of the services | none    |
| `LUS_DESK_PASSWORD` | Password that unlocks editing. Without it editing is off | none |
| `LUS_DESK_USER` | User and group that own `data`, read by `docker-compose.yml` | `1000:1000` |
| `LUS_DESK_PORT`    | Port inside the container                                                                            | `8080`  |
| `LUS_DESK_DATA`    | Folder of `desk.json` inside the container                                                           | `/data` |
| `LUS_DESK_HOST` | File written by the host reader, inside the container | `/host/facts.json` |

If the password contains `$`, write it between single quotes:
`LUS_DESK_PASSWORD='casa$sole'`.

Keys written in the page are kept in `data/keys.json`, readable only by the user
Lu's Desk runs as. You can also add them to this file, with any name you like.
`desk.json` holds that name, never the key:

```bash
IMMICH_KEY=...
```

Viewing needs no password. Anyone who can reach the port can see the page: keep
it on your own network or VPN.

## desk.json

Pages contain groups, groups contain blocks. Start from
[examples/desk.json](examples/desk.json).

- **Ids** use lowercase letters, digits and hyphens, and are unique.
- **Positions** (`x`, `y`, `w`, `h`) count cells from 0. `desktop` has 12
  columns, `phone` has 4 and is used below 1024 pixels.
- **Blocks** are placed inside their group. A cell is a square.
- **Groups** are placed on the page, with `y` and `h` in quarters of a cell. The
  title takes 2, so a group with 3 rows of blocks is `2 + 4 × 3 = 14` high.

A block has:

| Field        | What it is                                                                             |
| ------------ | -------------------------------------------------------------------------------------- |
| `link`       | Address opened by a click                                                              |
| `icon`       | Address of the logo, for example from [Dashboard Icons](https://dashboardicons.com). Without it the first two letters show |
| `icon_light` | Logo for the light theme, when the other is too pale                                   |
| `container`  | Name of the Docker container whose state shows as a dot                                |
| `widget`     | What fills it, from the table below                                                    |

A block with neither `container` nor `widget` is a bookmark: its logo, centred.

| `type`           | Fields                                                                        |
| ---------------- | ----------------------------------------------------------------------------- |
| `temperature`    | `sensors`: names as Glances writes them                                       |
| `network`        | `interface`, `unit` (`bytes` or `bits`)                                       |
| `beszel`         | `url`, `user`, `password`, `system`: the name shown in Beszel                 |
| `arcane`         | `url`, `key`, `environment`: usually `"0"`                                    |
| `uptime-kuma`    | `url`, `status_page`: the last part of its address; `monitor`, optional: the number of one site, to show only that one |
| `scrutiny`       | `url`                                                                         |
| `pi-hole`        | `url`, `password`. Pi-hole 6                                                  |
| `speedtest`      | `url`, `key`. Speedtest Tracker                                               |
| `immich`         | `url`, `key`, created by an administrator                                     |
| `nextcloud`      | `url`, `key`: the Server Info token                                           |
| `home-assistant` | `url`, `key`: a long-lived token                                              |
| `next-dns`       | `url`: `https://api.nextdns.io`, `key`: an API key of the account, `profile`: the profile ID |
| `cloudflare`     | `url`: `https://api.cloudflare.com/client/v4`, `key`: a token that reads zones and tunnels, `account`: the account ID |
| `host`           | `part`: `backup`, `raid`, `updates`, `fail2ban`, `clamav` or `tailscale`. Needs the host reader, see `host/README.md` |
| `json`           | `url`, `fields`: for any service that answers with JSON                       |

`key`, `user` and `password` are names from `.env`. For example:

```json
"widget": { "type": "immich", "url": "http://immich:2283", "key": "IMMICH_KEY" }
```

Each field of `json` has a `label`, a `pointer` to the value (`/queue/active`)
and a `format`: `number`, `percent`, `bytes`, `byte-rate`, `bit-rate`,
`milliseconds` or `text`.

## Development

You need Rust (the version in `rust-toolchain.toml` installs itself) and
Node.js 24.

```bash
cd frontend && npm ci && npm run build && cd ..
mkdir -p data && cp -n examples/desk.json data/
LUS_DESK_DATA=data cargo run
```

Then `npm run dev` in `frontend/` shows page changes at once, on
<http://localhost:5173>.

Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test`, and in `frontend/` `npm run check` and `npm test`.

## Licence

[GPL-3.0](LICENSE).
