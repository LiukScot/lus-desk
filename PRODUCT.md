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
  no login; editing needs the password.

## Requirements from the owner

1. Look taken from GoonCave and one-dl.
2. Everything customizable from the interface, only by admins and only after a
   password.
3. Add and remove widgets.
4. Resize widgets freely by dragging.
5. New system widgets for temperatures and network. The network widget offers
   bits or bytes per second and keeps its chart in both.
6. Better bookmark widgets: each bookmark is a tile on the grid, with its
   logo always visible. It can be enlarged and assigned to a group (an area).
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

`README.md` explains the settings and `desk.json`.

- **Server** (`server/`): one program that contains the page. It checks
  `desk.json` at the start and refuses a wrong one, saying where the mistake is.
- **Keys**: `desk.json` holds the names of the keys, never their values. A key
  comes from the environment or, when written in the page, from `keys.json`
  beside `desk.json`, readable by its owner only; the environment wins for the
  same name. The browser receives neither keys, names nor the addresses the
  server calls, except the address in the form of a service, for the admin
  ([ADR 0006](adr/0006-keys-written-from-the-page.md)).
- **Services from the page**: "Widgets (n)" lists, after the blocks found,
  every service a widget reads that the desk has none of, shown or hidden:
  Immich, Nextcloud, Pi-hole, Arcane, Beszel, Uptime Kuma, Scrutiny, Speedtest
  Tracker, Home Assistant, NextDNS and Cloudflare, each with its logo. Add opens
  a form: address, the service's own settings (Arcane's environment, Beszel's
  system, Kuma's status page, NextDNS's profile, Cloudflare's account) and its
  keys. With `LUS_DESK_DOCKER`, the server knows a service by its container's
  image; when Lu's Desk shares a Docker network with it, the address is written
  in (`http://container:port/`), otherwise the form names the network to add to
  Lu's Desk's compose, or says the container uses the computer's network. Saving
  checks the session and the page's origin like any write, keeps each key under
  a name of its own (`block-key`), so an older one in the environment does not
  hide it, and puts the block in the group chosen. The form of a block that
  reads a service has "Address and keys": its address and settings, and its keys
  as "Saved on the server", kept when left empty, but only while the address
  stays on the same server: a key is never sent where it was not sent before.
  A changed address or key is read again at once. The generic JSON widget, the temperatures, the network
  and the host reader's parts have no such form.
- **Updates**: one connection per open page. Services are read every 30 seconds
  and containers every 10, only while somebody has the page in front. A slow
  service does not hold back the others.
- **Samples**: Glances is read every 5 seconds, always, and one hour stays in
  memory, so a chart is full when the page opens. A restart empties it.
- **Browser title**: the name of the server, which Glances gives once after each
  start. Without Glances it is "Lu's Desk". It used to be the name of the open
  page, which says nothing among other tabs.
- **Widgets**: Beszel, Arcane, Uptime Kuma, Scrutiny, Pi-hole, Speedtest Tracker,
  Immich, Nextcloud, Home Assistant, NextDNS, Cloudflare, a generic JSON one,
  temperatures, network, and six about the computer itself.
- **One site of Uptime Kuma**: with `monitor`, the number in the address of a
  site in Kuma, the block shows that site's state, ping and uptime of the last
  24 hours instead of the counts of the whole page. It is for the devices that
  have no service to read, such as the modem and the access point.
- **The computer itself**: the host reader (`host/`) runs as root every 10
  minutes and writes a file that the container reads, mounted read-only. It gives
  six widgets: the borgmatic backup (state and age), the RAID arrays (how many,
  how many degraded, the weekly check: `raid-check` on Fedora, `mdcheck` on
  Debian and Ubuntu), the packages waiting (`dnf5` or `apt`) and the firmware
  (with fwupd), fail2ban (IPs banned, jails), the age of the ClamAV signatures, Tailscale (devices online, all,
  days left on the key). A Nextcloud block adds the state and age of the Nextcloud
  AIO backup, from the backup list of AIO, when the file has it. Without the file
  the host blocks say how to install the reader, and the Nextcloud block shows
  only what Nextcloud says. A file older than 30 minutes is reported, so a reader
  that stopped is not mistaken for a server that is fine.
- **Cloudflare**: the active zones of an account, the tunnels that serve and
  the ones down or degraded. A tunnel never started is not counted as down. It
  needs an API token that reads zones and tunnels.
- **NextDNS**: the queries of the last 24 hours and the blocked ones, with the
  blocked share as another figure. It needs an API key of the account.
- **Figures to look at**: a figure turns red with a warning sign when a backup
  failed or is older than 26 hours (Borg's limit, also used by `health-check`), when
  a RAID array is degraded or `raid-check` failed or is older than 8 days (it
  runs weekly), when a Cloudflare tunnel is down, when
  the ClamAV signatures are older than 2 days, when the Tailscale key expires in
  less than 14 days, or when a single Kuma site is down. A backup still running
  is not marked. Nothing is sent: it is seen only on the page.
- **Network**: bytes or bits, switched on the block and remembered by that
  browser. The chart is the same in both.
- **Small system widgets**: temperatures and network go down to 1x1. With one row
  or one column there is no chart, only the figures. In one column arrows stand
  for download and upload. The bytes or bits switch needs three columns, or four
  on a narrow phone; in a narrower block the unit stays the last one chosen.
- **Small service widgets**: a block shows as many whole lines of figures as it
  has room for. When some do not fit, dots in its top right corner show how
  many pages there are; a click shows the next one, and that browser remembers
  it. A larger block needs fewer pages.
- **Figures**: in edit mode the form of every service widget lists all its
  figures with their current values: each one is shown or hidden with its box,
  and dragged by its handle, or moved with the arrow keys, to change the order.
  A block shows at least one. Without a choice the first ones show. Some services
  give figures that are hidden until chosen, such as the fail2ban jails. The list
  appears once the service has answered, and is made again when the service
  starts or stops giving a figure.
- **Sensor names**: `Tctl` (AMD processors) shows as CPU and `Composite` (NVMe
  drives) as SSD. The others show the name Glances gives. `desk.json` keeps the
  names of Glances.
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

### Editing

- **Password**: the pencil at the bottom right asks for `LUS_DESK_PASSWORD`.
  Without that setting it says how to turn editing on. The session lasts
  12 hours or until the server restarts. The browser keeps it for this address
  only, so the services on the other ports do not receive it
  ([ADR 0004](adr/0004-session-in-a-header.md)). Five wrong attempts block every
  login for 15 minutes.
- **Moving and resizing**: a block is dragged from anywhere, a group from its
  title, both resized from the corner. On a touch screen a block is held
  for 0.3 seconds before it moves, so a swipe still scrolls; the corner resizes at
  once. With the keyboard, arrows move the selected block and Shift with the
  arrows resizes it. A group grows with its blocks
  ([ADR 0003](adr/0003-gridstack-only-while-editing.md)). When a group gets
  narrower, only the blocks that no longer fit move.
- **Toolbar**: a click on a block shows edit and remove. Its size changes only
  from its corner, or with Shift and the arrows.
- **Widgets**: no block is ever deleted. A removed block, and the blocks of
  a removed group or page, go to the widgets, whole: widget, figures, logo
  and size. The list also holds every widget the server finds by itself and the
  desk has not: each part of the host reader's file, each sensor and network
  interface Glances gave in the last hour. Sensors are named by what they measure (CPU, GPU,
  NVMe, Wi-Fi, Ethernet 1 and 2) when their driver is known, and show a
  thermometer; interfaces show a network icon. The backup widget is
  called borgmatic. "Widgets (n)" in the bottom bar lists them in a sheet;
  Add asks for a group of the page in front when it has more than one, and the
  block takes the first free place there with its size. The server keeps the
  removed blocks in the `hidden` list of `desk.json` and reads no service for
  them. It looks for the widgets only when the edit mode opens, and
  remembers each one until it restarts, so a widget that Glances stops giving
  for a while can still be added from an open page. Only one put
  on a page is saved; one removed again stays among the hidden blocks. A block added is read at once. The bottom bar
  holds the saving state, "Widgets (n)", "PC view"
  or "Mobile view", and Done as a check icon; on a phone the saving state is an
  icon only, shown while saving or when a save failed, and the buttons keep
  their own width.
- **Two layouts**: a button switches between the computer's and the phone's,
  which is drawn as wide as the page shows it on that screen, and on a computer
  as wide as an iPhone 15 (393 pixels). A new block, or one that
  changes group, gets the first free place in the layout not shown. The phone's
  has no empty rows.
- **Bookmarks**: the `+` of a group adds one. The server reads the page at the
  link and proposes its title and logo; both can be changed. Another link
  replaces what was proposed, not what was written by hand.
- **Groups and pages**: added, renamed and removed; their blocks go to the
  hidden ones. The last page stays.
- **Long names and many pages**: the forms accept 60 characters, two lines of the
  page's title on a phone. A longer name, as `desk.json` may hold, is shortened on
  the screen. The bar of the pages scrolls, also with the mouse wheel, and shows
  the open one.
- **Saving**: each change is saved when it is complete: a move or a resize
  when it is let go, a choice at once, a name or a link 0.8 seconds after the
  last key. Forms have no Apply: Enter or a press outside closes them. Add
  stays, to create a block, a group or a page. The bottom bar says "Saved",
  "Saving…" or "Not saved"; then the problem shows with Try again, and the
  changes stay in the page. Done leaves the edit mode, and asks first when the
  last change is not saved. If another device saved in the meantime the save is
  refused, and the new version has to be loaded. An expired session asks for
  the password, then saves; closed without it, the bar offers to unlock again. Open pages show a save by themselves
  ([ADR 0005](adr/0005-every-change-saved-at-once.md)).
- **The desk before**: each save keeps the one it replaces in
  `data/desk.previous.json`, to put back by hand after a mistake. The page has
  no versions and no Cancel.
- **What the browser can change**: names, links, logos, places and the figures
  shown. The settings of a widget stay as they are in `desk.json`, because the
  browser never gets them.

## To build

1. Installation in Homepage's place.

Left out: more than one account, access from the internet, a phone app, alerts.

## Decisions taken

2026-12-19, by the owner:

- Repository and folder `lus-desk`, shown name "Lu's Desk".
- Independent of Homepage, in Rust and Svelte
  ([ADR 0001](adr/0001-independent-rust-and-svelte.md)).
- Bookmarks are tiles of any shape, square when added. The name shows under the
  logo, or beside it when the tile is one row high and at least two columns wide.
  On the smallest one it shows on mouse hover and in edit mode. Tiles that stayed
  square when enlarged were tried and discarded: they could not fill a wide gap.
  Pasting a link proposes title and logo, and the logo can be changed by hand.
- Viewing needs no password. One admin password unlocks editing for 12 hours;
  five wrong attempts block the login for 15 minutes.
- The configuration is one file, `desk.json`. There is no importer: the first one is prepared
  by hand from the Homepage files, which stay untouched.
- The grid has 12 columns on a computer and 4 on a phone, arranged separately.
- The main page is a free canvas of groups, as in Figma. A group moves and
  resizes as a whole, also beside another group, and its blocks rearrange to its
  width. Blocks move inside a group and from one group to another, and a group
  grows when its content needs more room. The two other layouts shown,
  side-by-side panels and a fixed system column, were discarded.
- Editing happens directly on the page, with a small toolbar over the selected
  block. The two other drafts were discarded.
- The server reads Glances every 5 seconds and keeps one hour in memory.
- The network widget shows bytes by default, bits by choice.
- The accent is the fixed pastel orange of one-dl.

2026-12-20, by the owner:

- Every change is saved at once; Save, Cancel and the previous versions are gone
  ([ADR 0005](adr/0005-every-change-saved-at-once.md)).
- The figures of a service widget are chosen and ordered in its form. Offering
  the choice only when the service gave more than the first ones was changed on
  2026-12-21: hiding or moving a figure is wanted on every block. The figures that do not fit are on
  pages, shown by dots in the block's top right corner, which take no line.
- On a computer, the phone layout in edit mode is as wide as an iPhone 15.
- Removing a block hides it: every block stays available to be put back, as in
  the widget gallery of iOS, and cannot be deleted from the page. The list opens
  from a button in the bottom bar. An area always shown at the bottom of the
  edit page, and the list inside the `+` of a group, were discarded.

2026-12-21, by the owner:

- What runs only for root on the server (backups, updates, fail2ban, ClamAV,
  Tailscale) reaches the page through a file written by a timer on the host. A
  small web service on the host, and giving the container access to the host's
  tools, were discarded: the first is one more open port, the second gives the
  container root on the host.
- The Nextcloud backup is read from the AIO backup list, not from the
  `nextcloud-aio-borgbackup` container: that container is removed after each run.
- fail2ban and ClamAV are two widgets, not one block about security.
- The widget list holds every widget the server can show without settings, as
  the widget gallery of iOS, beside the removed blocks: not only the removed
  ones. It is computed, not saved, so `desk.json` keeps its format. A widget
  already on the desk is not offered again, under its own id or another.
- The image is published on GitHub, as one-dl's: `ghcr.io/liukscot/lus-desk:main`
  after each merge, `pr-<number>` for each pull request. The CI checks that it
  starts and answers. The server uses `main`, and Arcane installs it once it is
  24 hours old. Building it on a computer and copying it by hand was discarded:
  every update needed that computer.
- The modem and the access point show their state from Uptime Kuma, not from a
  ping of Lu's Desk.
- Cloudflare and RAID widgets exist even if the server has no tunnel and no
  array today: a RAID is planned, and the Cloudflare account stays. There is no
  battery widget: the server has none.
- The widget list does not offer each site of an Uptime Kuma page: most have the
  name of an app already on the desk and looked like duplicates. A block that
  shows one site (`monitor`) stays.
- Services that need an address and a key are added from the page: their keys
  are saved by the program in `keys.json`, and the server finds their address
  in Docker when it can
  ([ADR 0006](adr/0006-keys-written-from-the-page.md)). The Docker socket proxy
  stays optional in the README's compose. A service already on the desk is not
  offered again: a second Immich is added in `desk.json`.

## Limits

- Licence: GPL-3.0, the same as GoonCave.
- Glances 5 has no history at the addresses tried on 2026-12-19
  (`/api/5/network/history/3`, `/api/5/sensors/history/3`: 404), so a chart that
  is full on open needs its own samples.
- Some sensors report thresholds that are not real: "Sensor (mean)" says 65261
  degrees. The charts show no thresholds.
- Cookies are shared by every service on the same host name, whatever
  its port, so no session goes in one. A write also checks the full `Origin`,
  port included.

## Open decisions

- The screens still to build: three mockups each before building them.
- When it replaces Homepage on the server.
- The logos come from jsdelivr.net, as in Homepage: without internet the first two
  letters show. They could be kept on the server.
