import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Block as Shown, Figure } from '../lib/api';
import type { Live } from '../lib/live.svelte';
import Block from './Block.svelte';

const item = (label: string): Figure => ({ label, value: 1, format: 'number' });
const reading = { figures: ['cpu', 'memory', 'disk', 'load', 'uptime'].map(item) };
let shown: object;
const area = { x: 0, y: 0, w: 2, h: 1 };
function show(figures?: string[], read: { figures: Figure[] } = reading) {
  const block: Shown = { id: 'nas', name: 'NAS', container: false, widget: { type: 'service' }, desktop: area, phone: area, figures };
  const live = { state: { revision: '', readings: { nas: read }, containers: {} }, history: undefined } as unknown as Live;
  shown = mount(Block, { target: document.body, props: { block, live } });
  flushSync();
}

beforeEach(() => {
  localStorage.clear();
  // Three pages of lines: the browser of the tests lays nothing out.
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(40);
  vi.spyOn(HTMLElement.prototype, 'scrollHeight', 'get').mockReturnValue(100);
});
afterEach(async () => {
  await unmount(shown);
  vi.restoreAllMocks();
});

const dots = () => document.querySelector<HTMLButtonElement>('.block > .figure-pages');

it('turns the pages of figures that do not fit and remembers the open one', async () => {
  show();
  expect(dots()!.getAttribute('aria-label')).toBe('Other figures, 1/3');
  dots()!.click();
  flushSync();
  expect(dots()!.getAttribute('aria-label')).toBe('Other figures, 2/3');
  expect(document.querySelector('dl')!.scrollTop).toBe(40);
  await unmount(shown);
  show();
  expect(dots()!.getAttribute('aria-label')).toBe('Other figures, 2/3');
  dots()!.click();
  dots()!.click();
  flushSync();
  expect(dots()!.getAttribute('aria-label')).toBe('Other figures, 1/3');
});

it('has no dots when everything fits', () => {
  vi.spyOn(HTMLElement.prototype, 'scrollHeight', 'get').mockReturnValue(40);
  show(['disk', 'cpu']);
  expect(dots()).toBeNull();
  expect([...document.querySelectorAll('dt')].map((term) => term.textContent)).toEqual(['Disk', 'CPU']);
});

it('marks a figure to look at with an icon and names the backup state', () => {
  show(undefined, {
    figures: [
      { label: 'backup', value: 'failed', format: 'text', alert: true },
      { label: 'check', value: 'running', format: 'text' },
    ],
  });
  const [first, second] = document.querySelectorAll('dd');
  expect([first!.textContent, second!.textContent]).toEqual(['failed', 'running']);
  expect(first!.classList.contains('alert')).toBe(true);
  expect(first!.querySelector('.icon')).not.toBeNull();
  expect(second!.querySelector('.icon')).toBeNull();
});
