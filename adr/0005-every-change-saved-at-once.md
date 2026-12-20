# 0005. Every change is saved at once, without versions

Date: 2026-12-20. Status: accepted.

The edit mode kept the changes in the page until Save. Cancel threw them away,
and each save kept the desk it replaced in `data/versions/`, 20 at most, to
restore from the page. A change was lost when the page closed before Save.

Now each change is saved when it is complete: a move or a resize when the
finger or the mouse lets go, a choice in a form at once, a name or a link
0.8 seconds after the last key. One save goes at a time, and what changed while
it was sent goes in the next one. The server answers with the new revision,
which the next save carries, so another device that saved in between is still
noticed. The bottom bar shows "Saved", "Saving…" or "Not saved" with a way to
try again, and Done. Save, Cancel and the versions are gone, at the owner's
request.

The server keeps the desk before the last save in `desk.previous.json`, written
the same way as `desk.json`. It is not shown in the page: it is there to put
back by hand after a mistake.

The cost:

- A mistake is saved at once. A removed block is not lost: it goes, whole, to
  the hidden blocks, from which the page puts it back. Other mistakes, such as a
  wrong name or a moved group, are undone by hand or from `desk.previous.json`,
  and only before the next change.
- A page open on another screen shows each step of a rearrangement.
- One request per change instead of one per session.

Rejected:

- Autosave with a version at the start of each edit session, restorable from
  the page: the owner wanted no versions.
- Keeping Save next to the automatic saving: two ways to do the same thing.
- A save at each step of a drag: tens of requests per gesture, and as many
  pages redrawn elsewhere.
