/** A row of pages that may not fit: shows the open one, and turns with the
 * wheel, since a mouse has no other way to move it. */
export function bar(element: HTMLElement) {
  function show() {
    const open = element.querySelector('[aria-current]')?.getBoundingClientRect();
    if (!open) return;
    const whole = element.getBoundingClientRect();
    element.scrollLeft += open.x + open.width / 2 - (whole.x + whole.width / 2);
  }
  function turn(event: WheelEvent) {
    // With Ctrl it zooms the page.
    if (event.ctrlKey) return;
    if (element.scrollWidth <= element.clientWidth || Math.abs(event.deltaX) > Math.abs(event.deltaY)) return;
    event.preventDefault();
    element.scrollLeft += event.deltaY;
  }
  show();
  const changes = new MutationObserver(show);
  changes.observe(element, { subtree: true, childList: true, attributeFilter: ['aria-current'] });
  element.addEventListener('wheel', turn, { passive: false });
  return () => {
    changes.disconnect();
    element.removeEventListener('wheel', turn);
  };
}
