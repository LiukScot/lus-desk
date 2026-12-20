import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { resizeAtOnce } from './handle';

let seen: string[];
let waits: ReturnType<typeof vi.fn<() => void>>;
let stop: () => void;

let down: Set<number>;

function touch(selector: string, type: string, finger: number, y = 0) {
  if (type === 'touchstart') down.add(finger);
  if (type === 'touchend' || type === 'touchcancel') down.delete(finger);
  const event = new Event(type, { bubbles: true });
  const changed = { identifier: finger, clientX: 0, clientY: y, screenX: 0, screenY: y };
  Object.assign(event, { changedTouches: [changed], touches: [...down] });
  document.querySelector(selector)!.dispatchEvent(event);
}

beforeEach(() => {
  document.body.innerHTML = '<main><div class="block"><i class="ui-resizable-handle"></i></div></main>';
  seen = [];
  down = new Set();
  waits = vi.fn();
  stop = resizeAtOnce(document.querySelector('main')!);
  // As the library listens.
  for (const element of document.querySelectorAll('.block, i')) element.addEventListener('touchstart', waits);
  for (const type of ['mousedown', 'mousemove', 'mouseup']) document.addEventListener(type, record);
});
const record = (event: Event) => seen.push(`${event.type} ${(event as MouseEvent).clientY}`);
afterEach(() => {
  stop();
  for (const type of ['mousedown', 'mousemove', 'mouseup']) document.removeEventListener(type, record);
});

it('resizes from the first movement of the finger, and ignores a second one', () => {
  touch('i', 'touchstart', 1, 10);
  touch('i', 'touchmove', 1, 40);
  touch('i', 'touchstart', 2, 90);
  touch('i', 'touchmove', 2, 95);
  touch('i', 'touchend', 2, 95);
  touch('i', 'touchmove', 1, 60);
  touch('i', 'touchend', 1, 60);
  expect(seen).toEqual(['mousedown 10', 'mousemove 40', 'mousemove 60', 'mouseup 60']);
  expect(waits).not.toHaveBeenCalled();
});

it('keeps one drag at a time, whichever finger comes first', () => {
  touch('i', 'touchstart', 1, 10);
  touch('.block', 'touchstart', 2);
  expect(waits).not.toHaveBeenCalled();
  touch('.block', 'touchend', 2);
  touch('i', 'touchend', 1, 10);
  seen = [];
  touch('.block', 'touchstart', 1);
  touch('i', 'touchstart', 2, 20);
  expect(seen).toEqual([]);
  expect(waits).toHaveBeenCalledOnce();
});

it('keeps the menu of a long press closed only while a corner is held', () => {
  const opens = () =>
    document.querySelector('i')!.dispatchEvent(new Event('contextmenu', { bubbles: true, cancelable: true }));
  touch('i', 'touchstart', 1);
  expect(opens()).toBe(false);
  touch('i', 'touchend', 1);
  expect(opens()).toBe(true);
});

it('lets go when the browser takes the touch, and can start again', () => {
  touch('i', 'touchstart', 1, 10);
  touch('i', 'touchcancel', 1, 10);
  touch('i', 'touchstart', 2, 20);
  expect(seen).toEqual(['mousedown 10', 'mouseup 10', 'mousedown 20']);
});

it('leaves a touch on the block to the library, which lets a swipe scroll', () => {
  touch('.block', 'touchstart', 1);
  touch('.block', 'touchmove', 1, 30);
  expect(seen).toEqual([]);
  expect(waits).toHaveBeenCalledOnce();
});
