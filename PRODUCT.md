# Product

State on 2026-12-19. "Built" works in the code; nothing under "To build" exists
yet.

## Purpose

Lu's Desk is the entry page of the owner's home server. It will replace Homepage
(gethomepage.dev). It shares no code with it
([ADR 0001](adr/0001-independent-rust-and-svelte.md)). The page will be arranged
from the browser instead of by editing files.

## Users and context

- The owner, and whoever is on the same Tailscale tailnet.
- Opened from a phone and from a computer.
- Reachable only from the tailnet, like the Homepage it replaces. Viewing needs
  no login today.

## Requirements from the owner

1. Look taken from GoonCave and one-dl.
2. Everything customizable from the interface, only by admins and only after a
   password.
3. Add and remove widgets.
4. Resize widgets freely by dragging.
5. New system widgets for temperatures and network. The network widget offers
   bits or bytes per second and keeps its chart in both.
6. Better bookmark widgets: each bookmark is a square tile on the grid, with
   its logo always visible in the centre. It can be enlarged and assigned to a
   group (an area).
7. Areas with a name inside a page.
8. More than one page.

## Look

Source: GoonCave (`docs/styles.md`, `frontend/src/index.css`,
`frontend/src/lib/appearanceTheme.ts`) and the reduced copy in one-dl
(`frontend/src/styles/index.css`, its ADR 0006). Commits read: GoonCave
`ef9f532c`, one-dl `8b76bf4`.

| Element                                | Value                                                                                                                                                 |
| -------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| Style                                  | Material 3: near-black page, neutral grey surfaces, one accent colour                                                                                 |
| Page, dark / light                     | `0 0% 0%` / `0 0% 96%`                                                                                                                                |
| Panel (`--section`), dark / light      | `0 0% 10%` / `0 0% 100%`                                                                                                                              |
| Control fill (`--muted`), dark / light | `0 0% 18%` / `0 0% 91%`                                                                                                                               |
| Accent, dark / light                   | Pastel orange `#ffc87c` / `#835600`                                                                                                                   |
| Font                                   | `system-ui`, with tabular figures for numbers                                                                                                         |
| Corners                                | Panels 1.75rem, tiles 1.25rem, buttons 1.5rem, list rows 0.5rem inside and 1.5rem at the ends                                                         |
| Motion                                 | Spring `cubic-bezier(0.34, 1.56, 0.64, 1)` on shapes; none under reduced motion                                                                       |
| Components                             | `.btn`, `.btn-group`, `.list-group-segmented`, `.form-control`, switch 52x32, bottom-left page bar, bottom-right corner button, sheet from the bottom |

The accent colours only selected or emphasised elements, never a surface.

## Built

The page is read-only. `README.md` explains the settings and `desk.json`.

- **Server** (`server/`): one program that contains the page. It checks
  `desk.json` at the start and refuses a wrong one, saying where the mistake is.
- **Keys**: `desk.json` holds the names of the variables, never their values. The
  browser receives neither the names nor the addresses the server calls.
- **Updates**: one connection per open page. Services are read every 30 seconds
  and containers every 10, only while somebody has the page in front. A slow
  service does not hold back the others.
- **Samples**: Glances is read every 5 seconds, always, and one hour stays in
  memory, so a chart is full when the page opens. A restart empties it.
- **Widgets**: Beszel, Arcane, Uptime Kuma, Scrutiny, Pi-hole, Speedtest Tracker,
  Immich, Nextcloud, Home Assistant, a generic JSON one, temperatures, network.
- **Network**: bytes or bits, switched on the block and remembered by that
  browser. The chart is the same in both.
- **Charts**: pointing at one shows the values and the time of that moment.
- **Container dot**: green on, orange starting, red with problems, a red ring
  stopped or not found, a grey ring when Docker does not answer. Its text says
  which.
- **Problems**: a block that can't be read says what is wrong and what to do. A
  lost connection shows a notice and keeps trying.
- **Pages**: the address ends with the page's id (`/#network`). The bar at the
  bottom shows only when there is more than one.
- **Search**: typing anywhere finds a link by name.
- **Languages**: Italian and English, from the browser. The theme follows the
  system.
- **Widths**: the phone layout is used below 1024 pixels
  ([ADR 0002](adr/0002-one-phone-layout-below-1024.md)).

## To build

1. The password and the edit mode: dragging and resizing groups and blocks, new
   pages, saved from the interface.
2. Forms for the settings of a widget, with the list of the sensors and network
   interfaces found.
3. Installation beside Homepage on another port, then in its place.

Left out: more than one account, access from the internet, a phone app, alerts.

## Decisions taken

2026-12-19, by the owner:

- Repository and folder `lus-desk`, shown name "Lu's Desk".
- Independent of Homepage, in Rust and Svelte
  ([ADR 0001](adr/0001-independent-rust-and-svelte.md)).
- Bookmarks are square tiles and stay square when enlarged (1x1, 2x2, 3x3). The
  name shows under the logo when the tile is large enough; on the smallest one it
  shows on mouse hover and in edit mode. There is no list or icons-only format.
  Pasting a link proposes title and logo, and the logo can be changed by hand.
- Viewing needs no password. One admin password unlocks editing for 12 hours;
  five wrong attempts block the login for 15 minutes.
- The configuration is one file, `desk.json`, with the last 20 versions
  restorable from the interface. There is no importer: the first one is prepared
  by hand from the Homepage files, which stay untouched.
- The grid has 12 columns on a computer and 4 on a phone, arranged separately.
- The main page is a free canvas of groups, as in Figma. A group moves and
  resizes as a whole, also beside another group, and its blocks rearrange to its
  width. Blocks move inside a group and from one group to another, and a group
  grows when its content needs more room. The two other layouts shown,
  side-by-side panels and a fixed system column, were discarded.
- The server reads Glances every 5 seconds and keeps one hour in memory.
- The network widget shows bytes by default, bits by choice.
- The accent is the fixed pastel orange of one-dl.

## Limits

- Licence: GPL-3.0, the same as GoonCave.
- Glances 5 has no history at the addresses tried on 2026-12-19
  (`/api/5/network/history/3`, `/api/5/sensors/history/3`: 404), so a chart that
  is full on open needs its own samples.
- Some sensors report thresholds that are not real: "Sensor (mean)" says 65261
  degrees. The charts show no thresholds.
- Cookies are shared by every service on the same host name, whatever
  its port. A write must check the full `Origin`, port included.

## Open decisions

- The screens: three mockups each before building them.
- How the image is published and when it replaces Homepage on the server.
- The logos come from jsdelivr.net, as in Homepage: without internet the first two
  letters show. They could be kept on the server.
