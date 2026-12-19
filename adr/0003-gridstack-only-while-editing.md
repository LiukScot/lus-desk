# 0003. The edit mode uses gridstack, loaded only there

Date: 2026-12-19. Status: accepted.

Groups and blocks are dragged, resized and moved from one group to another, with
the mouse and with a finger, and the neighbours make room. Gridstack does all of
this, has no dependencies and works inside Svelte's elements.

- The page that is only looked at does not load it: it places the blocks with
  CSS. The editor is a separate file, about 35 kB compressed.
- The library moves the elements itself. After each move `Canvas.svelte` reads
  the places and writes them to the pages being edited; `layout.ts` holds the
  rules the library does not know: groups high enough for their blocks, a free
  place in the layout that is not shown.

Rejected:

- Dragging written here: collisions between two nested grids and touch are most
  of the work, and the place where bugs would stay.
- A list that can only be reordered: the owner asked for free places, as in
  Figma.
