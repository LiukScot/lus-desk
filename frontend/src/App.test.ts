import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

import App from './App.svelte';

const area = { x: 0, y: 0, w: 2, h: 1 };
const box = (id: string, name: string) => ({ id, name, desktop: { ...area, x: 3 }, phone: area });
const page = (id: string, name: string, blocks: object[]) => ({
  id,
  name,
  groups: [{ ...box(`g-${id}`, `Gruppo ${name}`), blocks }]
});
const router = { ...box('router', 'Router'), link: 'http://router/', container: false };
const immich = {
  ...box('immich', 'Immich'),
  link: 'http://immich/',
  icon: 'http://icons/immich.svg',
  container: true,
  widget: { type: 'immich' }
};
const network = {
  ...box('net', 'Traffico'),
  container: false,
  widget: { type: 'network', interface: 'eth0', unit: 'bytes' }
};

const temperature = {
  ...box('temp', 'Temperature'),
  container: false,
  widget: { type: 'temperature', sensors: ['Tctl', 'Missing'] }
};

class FakeSource extends EventTarget {
  static CLOSED = 2;
  static all: FakeSource[] = [];
  readyState = 1;
  onopen?: () => void;
  onerror?: () => void;
  constructor() {
    super();
    FakeSource.all.push(this);
  }
  close() {
    this.readyState = FakeSource.CLOSED;
  }
  send(type: string, data: unknown) {
    this.dispatchEvent(new MessageEvent(type, { data: JSON.stringify(data) }));
    flushSync();
  }
}

let app: object | undefined;

async function show(pages: object[] | null, server: string | null = null) {
  vi.stubGlobal('fetch', async (path: string) => {
    if (path === '/api/desk') return pages ? Response.json({ pages, server }) : new Response('', { status: 502 });
    return Response.json({ times: [1], series: { 'received:eth0': [1500], 'sent:eth0': [0] } });
  });
  app = mount(App, { target: document.body });
  await vi.waitFor(() => {
    flushSync();
    expect(document.querySelector('.canvas, .notice')).toBeTruthy();
  });
}

const find = (selector: string) => document.querySelector<HTMLElement>(selector)!;

beforeEach(() => {
  FakeSource.all = [];
  vi.stubGlobal('EventSource', FakeSource);
  location.hash = '';
  localStorage.clear();
});

afterEach(async () => {
  if (app) await unmount(app);
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

it('shows each block in its place and its figures when they arrive', async () => {
  await show([page('casa', 'Casa', [router, immich])]);
  expect(find('h1').textContent).toBe('Casa');
  expect(find('.page-bar')).toBeNull();
  expect(find('.bookmark').getAttribute('style')).toMatch(/--dx: ?3;/);
  expect(find('.bookmark .logo').textContent?.trim()).toBe('Ro');
  expect(find('.service .waiting')).toBeTruthy();

  const live = FakeSource.all[0]!;
  const figures = [{ label: 'photos', value: 5490, format: 'number' }];
  live.send('state', { readings: { immich: { figures } }, containers: { immich: 'stopped' } });
  expect(find('.service dl').textContent).toContain('5,490');
  expect(find('.dot.stopped').title).toBe('Stopped');

  const readings = { immich: { problem: 'missing-key', detail: 'IMMICH_KEY' } };
  live.send('state', { readings, containers: {} });
  expect(find('.problem').textContent).toContain('IMMICH_KEY');
  expect(find('.dot')).toBeNull();
});

it('keeps the chart when the unit changes and remembers the choice', async () => {
  await show([page('casa', 'Casa', [network])]);
  FakeSource.all[0]!.onopen?.();
  await vi.waitFor(() => expect(find('.legend').textContent).toContain('1.5 kB/s'));
  const line = find('path.line').getAttribute('d');

  find('.units button:last-child').click();
  flushSync();
  expect(find('.legend').textContent).toContain('12 kbit/s');
  expect(find('path.line').getAttribute('d')).toBe(line);
  expect(localStorage.getItem('unit:net')).toBe('bits');
});

it('changes page with the address', async () => {
  await show([page('casa', 'Casa', [router]), page('rete', 'Rete', [immich])]);
  expect(find('[aria-current]').textContent).toBe('Casa');
  location.hash = '#rete';
  window.dispatchEvent(new HashChangeEvent('hashchange'));
  flushSync();
  expect(find('h1').textContent).toBe('Rete');
  expect(find('.bookmark')).toBeNull();
});

it('is titled with the name of the server on every page', async () => {
  await show([page('a', 'Casa', [router]), page('b', 'Rete', [network])], 'home');
  expect(document.title).toBe('home');
  location.hash = '#b';
  window.dispatchEvent(new Event('hashchange'));
  flushSync();
  expect(document.title).toBe('home');
});

it('is titled Lu\'s Desk when the name is not known', async () => {
  await show([page('a', 'Casa', [router])]);
  expect(document.title).toBe("Lu's Desk");
});

it('tries again when a desk saved elsewhere does not arrive', async () => {
  await show([page('casa', 'Casa', [router])]);
  const state = { revision: 'r2', readings: {}, containers: {} };
  const answer = vi.fn(async () => new Response('', { status: 502 }));
  vi.stubGlobal('fetch', answer);
  FakeSource.all[0]!.send('state', state);
  await vi.waitFor(() => expect(answer).toHaveBeenCalledOnce());
  await new Promise((done) => setTimeout(done));
  answer.mockImplementation(async () => Response.json({ pages: [page('casa', 'Villa', [])], revision: 'r2' }));
  FakeSource.all[0]!.send('state', state);
  await vi.waitFor(() => {
    flushSync();
    expect(find('h1').textContent).toBe('Villa');
  });
});

it('draws two sensors that have the same name', async () => {
  const both = { ...temperature, widget: { type: 'temperature', sensors: ['Tctl', 'CPU'] } };
  await show([page('casa', 'Casa', [both])]);
  const values = { 'temperature:Tctl': 48, 'temperature:CPU': 51 };
  FakeSource.all[0]!.send('sample', { time: Date.UTC(2026, 0, 1), values });
  expect(find('.legend').textContent).toMatch(/CPU\s*48 °C\s*CPU\s*51 °C/);
});

it('says when the connection is lost and opens it again', async () => {
  await show([page('casa', 'Casa', [router])]);
  vi.useFakeTimers();
  const first = FakeSource.all[0]!;
  first.readyState = FakeSource.CLOSED;
  first.onerror?.();
  flushSync();
  expect(find('.toast').textContent).toContain('No connection');
  vi.advanceTimersByTime(5000);
  expect(FakeSource.all).toHaveLength(2);
  FakeSource.all[1]!.onopen?.();
  flushSync();
  expect(find('.toast')).toBeNull();
});

it('explains an empty desk and a server that does not answer', async () => {
  await show([]);
  expect(find('.notice').textContent).toContain('pencil');
  await unmount(app!);
  await show(null);
  expect(find('[role=alert] button').textContent).toBe('Try again');
});

it('finds a service by typing anywhere', async () => {
  await show([page('casa', 'Casa', [router, immich, network])]);
  const open = vi.fn();
  vi.stubGlobal('open', open);
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'i', cancelable: true }));
  flushSync();
  expect(find('dialog').hasAttribute('open')).toBe(true);
  expect(find('.search li').textContent).toContain('Immich');
  find('.search form').dispatchEvent(new Event('submit', { cancelable: true }));
  expect(open).toHaveBeenCalledWith('http://immich/', '_blank', 'noreferrer');
});

it('shows the value and the time under the pointer', async () => {
  await show([page('casa', 'Casa', [temperature])]);
  expect(find('.no-samples')).toBeTruthy();
  const live = FakeSource.all[0]!;
  live.send('sample', { time: Date.UTC(2026, 0, 1), values: { 'temperature:Tctl': 48 } });
  live.send('sample', { time: Date.UTC(2026, 0, 1) + 5000, values: { 'temperature:Tctl': 61 } });
  expect(find('.legend').textContent).toMatch(/CPU\s*61 °C\s*Missing\s*–/);

  const plot = find('.plot');
  plot.getBoundingClientRect = () => new DOMRect(0, 0, 719, 100);
  plot.dispatchEvent(new PointerEvent('pointermove', { clientX: 718, bubbles: true }));
  flushSync();
  expect(find('.legend').textContent).toContain('48 °C');
  expect(find('.moment')).toBeTruthy();

  plot.dispatchEvent(new PointerEvent('pointermove', { clientX: 100, bubbles: true }));
  flushSync();
  expect(find('.legend').textContent).not.toContain('°C');

  plot.dispatchEvent(new PointerEvent('pointerleave'));
  flushSync();
  expect(find('.legend').textContent).toContain('61 °C');
  expect(find('.moment')).toBeNull();
});

it('chooses another result with the arrows', async () => {
  await show([page('casa', 'Casa', [router, { ...immich, name: 'Media router' }])]);
  const open = vi.fn();
  vi.stubGlobal('open', open);
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'r', cancelable: true }));
  flushSync();
  expect(find('.search li.active').textContent).toContain('Router');
  find('.search input').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', bubbles: true, cancelable: true }));
  flushSync();
  find('.search form').dispatchEvent(new Event('submit', { cancelable: true }));
  expect(open).toHaveBeenCalledWith('http://immich/', '_blank', 'noreferrer');
});

it('leaves shortcuts and the space bar to the browser', async () => {
  await show([page('casa', 'Casa', [router])]);
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'r', ctrlKey: true }));
  window.dispatchEvent(new KeyboardEvent('keydown', { key: ' ' }));
  expect(find('dialog').hasAttribute('open')).toBe(false);
});

it('shows the first letters when a logo does not load', async () => {
  await show([page('casa', 'Casa', [immich])]);
  find('.logo img').dispatchEvent(new Event('error'));
  flushSync();
  expect(find('.logo').textContent?.trim()).toBe('Im');

  const icon = 'http://icons/right.svg';
  const pages = [page('casa', 'Casa', [{ ...immich, icon }])];
  vi.stubGlobal('fetch', async () => Response.json({ pages, revision: 'r2' }));
  FakeSource.all[0]!.send('state', { revision: 'r2', readings: {}, containers: {} });
  await vi.waitFor(() => {
    flushSync();
    expect(find('.logo img')?.getAttribute('src')).toBe(icon);
  });
});

it('stops the updates while the page is in the background', async () => {
  await show([page('casa', 'Casa', [router])]);
  const hidden = vi.spyOn(document, 'hidden', 'get').mockReturnValue(true);
  document.dispatchEvent(new Event('visibilitychange'));
  expect(FakeSource.all.map((source) => source.readyState)).toEqual([FakeSource.CLOSED]);
  hidden.mockReturnValue(false);
  document.dispatchEvent(new Event('visibilitychange'));
  expect(FakeSource.all).toHaveLength(2);
  hidden.mockRestore();
});
