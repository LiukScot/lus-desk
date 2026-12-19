# 0001. Independent project in Rust and Svelte

Date: 2026-12-19. Status: accepted by the owner.

## Context

Lu's Desk started the same day as a fork of Homepage (gethomepage.dev), which is
Next.js on Node. On the owner's server Homepage takes 109 MB of memory and its
image 396 MB. Lu's Desk uses about ten of its 160 service widgets, replaces its
layout, configuration and look, and would still need merging at each release.

## Decision

Write it from scratch, with none of Homepage's code:

- one Rust program (axum) that reads the services and contains the page;
- the page in Svelte 5, built with Vite;
- one file, `desk.json`, and no database;
- updates through one open connection (server-sent events), not a request per
  block.

Measured on 2026-12-19 with ten services, Docker and Glances connected and the
page open: 3 MB of memory, a 17.5 MB image.

## Alternatives rejected

- **Stay a fork.** 160 widgets ready, but the cost above, and upstream changes to
  merge forever.
- **Go.** Comparable in size and simpler to read. GoonCave and one-dl, the
  owner's other projects, are already in Rust.
- **React.** Known from those projects, but it sends more code to the phone for a
  page with little interaction.

## Consequences

- A service not in the list needs a widget written here, or the generic `json`
  one.
- The licence is GPL-3.0 by choice, the same as GoonCave, whose look this project
  reuses. It is no longer inherited from Homepage.
