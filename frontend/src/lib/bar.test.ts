import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { bar } from './bar';

let element: HTMLElement;
let stop: () => void;
/** Ten pages of 100 pixels in a bar of 300. */
beforeEach(() => {
  document.body.innerHTML = `<nav>${'<a></a>'.repeat(10)}</nav>`;
  element = document.querySelector('nav')!;
  Object.defineProperties(element, { scrollWidth: { value: 1000 }, clientWidth: { value: 300 } });
  element.getBoundingClientRect = () => new DOMRect(0, 0, 300, 50);
  [...element.children].forEach((page, n) => {
    page.getBoundingClientRect = () => new DOMRect(n * 100 - element.scrollLeft, 0, 100, 50);
  });
  element.children[7]!.setAttribute('aria-current', 'page');
  stop = bar(element);
});
afterEach(() => stop());

it('puts the open page in the middle, also when another one opens', async () => {
  expect(element.scrollLeft).toBe(600);
  element.children[7]!.removeAttribute('aria-current');
  element.children[4]!.setAttribute('aria-current', 'page');
  await vi.waitFor(() => expect(element.scrollLeft).toBe(300));
});

it('turns with the wheel of a mouse and leaves a sideways gesture and the zoom to the browser', () => {
  const wheel = (deltaX: number, deltaY: number, ctrlKey = false) => {
    const event = new WheelEvent('wheel', { deltaX, deltaY, cancelable: true });
    // happy-dom leaves the keys out of this event.
    Object.defineProperty(event, 'ctrlKey', { value: ctrlKey });
    element.dispatchEvent(event);
    return event.defaultPrevented;
  };
  expect(wheel(0, -100)).toBe(true);
  expect(element.scrollLeft).toBe(500);
  expect(wheel(50, 10)).toBe(false);
  expect(wheel(0, -100, true)).toBe(false);
  expect(element.scrollLeft).toBe(500);
});
