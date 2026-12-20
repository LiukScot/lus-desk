const HANDLE = '.ui-resizable-handle';

/** Lets a finger resize as soon as it moves. The library waits for a still
 * finger on the corners too, as it does on the blocks, and meanwhile a movement
 * scrolls the page. The corners also need `touch-action: none`. */
export function resizeAtOnce(canvas: HTMLElement): () => void {
  let held: { handle: Element; finger: number } | undefined;

  const send = (type: string, { clientX, clientY, screenX, screenY }: Touch) =>
    held?.handle.dispatchEvent(
      new MouseEvent(type, { bubbles: true, cancelable: true, clientX, clientY, screenX, screenY })
    );
  const mine = (event: TouchEvent) => [...event.changedTouches].find((touch) => touch.identifier === held?.finger);

  function start(event: TouchEvent) {
    const handle = (event.target as Element).closest(HANDLE);
    if (!handle && !held) return;
    // The library does not see the touch, so it neither waits nor starts a
    // second drag.
    event.stopPropagation();
    if (!handle || event.touches.length > 1) return;
    const touch = event.changedTouches[0]!;
    held = { handle, finger: touch.identifier };
    send('mousedown', touch);
  }
  function move(event: TouchEvent) {
    const touch = mine(event);
    if (touch) send('mousemove', touch);
  }
  function end(event: TouchEvent) {
    const touch = mine(event);
    if (!touch) return;
    send('mouseup', touch);
    held = undefined;
  }

  /** A long press would open a menu, and the browser would take the touch. */
  const hush = (event: Event) => held && event.preventDefault();

  const listeners = { touchstart: start, touchmove: move, touchend: end, touchcancel: end };
  const options = { capture: true, passive: true };
  for (const [type, listener] of Object.entries(listeners)) {
    canvas.addEventListener(type, listener as EventListener, options);
  }
  canvas.addEventListener('contextmenu', hush);
  return () => {
    for (const [type, listener] of Object.entries(listeners)) {
      canvas.removeEventListener(type, listener as EventListener, options);
    }
    canvas.removeEventListener('contextmenu', hush);
  };
}
