# 0006. Keys written in the page are saved by the program

Date: 2026-12-21. Status: accepted.

A service widget needs an address and often a key. Until now both were written
by hand: the address in `desk.json`, the key in `.env`, followed by a restart.
The owner wants every widget added from the page, as in the widget gallery of
iOS.

The form of a service sends its address, settings and keys to `PUT /api/widget`,
which checks the admin session and the page's origin like every write. The
server keeps each key in `data/keys.json`, written with permissions 600 through
a temporary file and a rename, and `desk.json` holds only its name,
`<block id>-<setting>`. A key is read from the environment first, then from
`keys.json`. A changed key gets the block's own name, so a key of the same name
in `.env` cannot hide it. No answer contains a key; the form of a block shows
"Saved on the server" and keeps the key when left empty, as long as the
address stays on the same server (scheme, host and port): an address moved
elsewhere needs its keys again, so a stolen session cannot send them to its own
server. The address of a
service reaches the browser only in that form, for the admin.

With `LUS_DESK_DOCKER`, the server reads the image and the networks of each
container from the list it already reads for their states, and writes in the
address of a service it shares a network with.

Rejected:

- **Keys only in `.env`, the form says which line to add.** No secret written
  by the program, but every service needs a restart and a step outside the page.
- **The Docker socket proxy in the README's compose.** Every installation would
  find its services at once, but every user would give Lu's Desk the reading of
  Docker, even who does not want it.

The cost:

- The keys are in the backups of the `data` folder.
- Whoever reads the files of the `data` folder on the server reads the keys, as
  whoever reads `.env` does today.
