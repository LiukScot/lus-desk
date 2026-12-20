import type { GridHTMLElement } from 'gridstack';
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import App from '../../App.svelte';

// In the order the server writes them.
const area = { h: 1, w: 1, x: 0, y: 0 };
const start = () => [
  {
    id: 'casa',
    name: 'Casa',
    groups: [
      {
        id: 'rete',
        name: 'Rete',
        desktop: { h: 6, w: 12, x: 0, y: 0 },
        phone: { h: 6, w: 4, x: 0, y: 0 },
        blocks: [{ id: 'router', name: 'Router', link: 'http://router/', container: false, desktop: area, phone: area }]
      }
    ]
  }
];

/** The server, as far as the page can tell. */
let server: {
  editing: string;
  revision: string;
  pages: object[];
  /** What the last request for the desk carried. */
  session: string | null;
  answers: Record<string, () => Response>;
  asked: { path: string; body: any; session: string | null }[];
};
let app: object;
let source: EventTarget;

const find = <T extends HTMLElement>(selector: string) => document.querySelector<T>(selector)!;
const button = (name: string) =>
  [...document.querySelectorAll('button')].findLast((b) => (b.getAttribute('aria-label') ?? b.textContent.trim()) === name)!;
const until = (check: () => void) =>
  vi.waitFor(() => {
    flushSync();
    check();
  });
async function press(name: string) {
  await until(() => expect(button(name), name).toBeTruthy());
  button(name).click();
  flushSync();
}
function type(field: string, value: string) {
  const input = find<HTMLInputElement>(`.sheet [name=${field}]`);
  input.value = value;
  input.dispatchEvent(new Event('input', { bubbles: true }));
  input.dispatchEvent(new Event('change', { bubbles: true }));
  flushSync();
}
const key = (name: string, shiftKey = false) =>
  find('.edit-block').dispatchEvent(new KeyboardEvent('keydown', { key: name, shiftKey, bubbles: true }));
const saved = () => server.asked.findLast(({ path }) => path === '/api/desk')?.body;
const silence = () => {
  throw new TypeError('no connection');
};
const entered = () => Response.json({ session: 's1' });
const refuse = (status: number, body: object) => () => Response.json(body, { status });

async function open(editing = 'open') {
  server = { editing, session: null, revision: 'r1', pages: start(), answers: { '/api/login': entered }, asked: [] };
  vi.stubGlobal('fetch', async (path: string, init?: RequestInit) => {
    const session = new Headers(init?.headers).get('X-Lus-Desk-Session');
    if (path === '/api/desk' && !init?.method) {
      const { editing, revision, pages } = server;
      server.session = session;
      return Response.json({ editing, revision, pages });
    }
    server.asked.push({ path, session, body: init?.body ? JSON.parse(init.body as string) : undefined });
    return server.answers[path]?.() ?? new Response(null, { status: 204 });
  });
  app = mount(App, { target: document.body });
  await press('Edit the page');
}
const editing = () => until(() => expect(find('.edit-bar')).toBeTruthy());

beforeEach(() => {
  vi.stubGlobal(
    'EventSource',
    class extends EventTarget {
      constructor() {
        super();
        source = this;
      }
      close() {}
    }
  );
  location.hash = '';
  localStorage.clear();
});
afterEach(async () => {
  await unmount(app);
  vi.unstubAllGlobals();
});

it('asks for the password and counts the attempts', async () => {
  await open('locked');
  await until(() => expect(find('.sheet')).toBeTruthy());
  server.answers['/api/login'] = refuse(401, { left: 3 });
  type('password', 'wrong');
  await press('Unlock editing');
  await until(() => expect(find('[role=alert]').textContent).toContain('3'));
  server.answers['/api/login'] = refuse(429, { minutes: 15 });
  await press('Unlock editing');
  await until(() => expect(find('[role=alert]').textContent).toContain('15'));
  server.answers['/api/login'] = silence;
  await press('Unlock editing');
  await until(() => expect(find('[role=alert]').textContent).toContain('did not answer'));
  server.answers['/api/login'] = refuse(403, { detail: 'the Host header' });
  await press('Unlock editing');
  await until(() => expect(find('[role=alert]').textContent).toContain('Host header'));
  expect(server.session).toBeNull();
  server.answers['/api/login'] = entered;
  server.editing = 'open';
  await press('Unlock editing');
  await editing();
  expect(server.session).toBe('s1');
});

it('shows the desk and signs in when the browser blocks the storage', async () => {
  const blocked = () => {
    throw new DOMException('blocked', 'SecurityError');
  };
  vi.stubGlobal('localStorage', { getItem: blocked, setItem: blocked });
  await open('locked');
  await until(() => expect(find('.sheet')).toBeTruthy());
  server.editing = 'open';
  type('password', 'right');
  await press('Unlock editing');
  await editing();
  expect(server.session).toBe('s1');
  key('ArrowRight');
  await new Promise((done) => setTimeout(done));
  await press('Save');
  await until(() => expect(server.asked.at(-1)).toMatchObject({ path: '/api/desk', session: 's1' }));
});

it('shortens the long title of a proposed bookmark, never in the middle of an emoji', async () => {
  await open();
  await editing();
  server.answers['/api/bookmark'] = () => Response.json({ name: 'a'.repeat(59) + '🏠 home', icon: null });
  await press('Add to Rete');
  type('link', 'nas.local');
  await until(() => expect(find<HTMLInputElement>('[name=name]').value).toBe('a'.repeat(59)));
});

it('explains how to turn editing on', async () => {
  await open('off');
  await until(() => expect(find('.sheet').textContent).toContain('LUS_DESK_PASSWORD'));
  expect(find('.sheet input')).toBeNull();
});

it('adds a bookmark from its link and saves it', async () => {
  await open();
  await editing();
  server.answers['/api/bookmark'] = () => Response.json({ name: 'NAS', icon: 'http://nas/icon.svg' });
  await press('Add to Rete');
  type('link', 'nas.local');
  await until(() => expect(find<HTMLInputElement>('[name=name]').value).toBe('NAS'));
  await press('Add');
  await press('Save');
  await until(() => expect(find('.edit-bar')).toBeNull());
  expect(saved().revision).toBe('r1');
  expect(saved().pages[0].groups[0].blocks[1]).toMatchObject({
    id: 'nas',
    link: 'http://nas.local/',
    icon: 'http://nas/icon.svg',
    desktop: { x: 1, y: 0, w: 1, h: 1 }
  });
});

it('refuses a link that a browser would run', async () => {
  await open();
  await editing();
  await press('Add to Rete');
  type('link', 'javascript://x');
  type('name', 'X');
  await press('Add');
  expect(find('#link-note').textContent).toContain('address');
  expect(document.querySelectorAll('.edit-block')).toHaveLength(1);
});

it('says when the address of the logo is wrong', async () => {
  await open();
  await editing();
  find('.edit-block').click();
  await press('Edit Router');
  type('logo', 'http://nas local/logo.svg');
  await press('Apply');
  expect(find('#logo-note').textContent).toContain('address');
  type('logo', '');
  await press('Apply');
  expect(find('.sheet')).toBeNull();
});

it('proposes again for a corrected link and keeps what was written', async () => {
  await open();
  await editing();
  const names: Record<string, string | null> = { 'http://router/': 'Router', 'http://nas/': 'NAS', 'http://off/': null };
  server.answers['/api/bookmark'] = () => {
    const name = names[server.asked.at(-1)!.body.link];
    return Response.json({ name, icon: name && `http://icons/${name}.svg` });
  };
  const field = (name: string) => find<HTMLInputElement>(`.sheet [name=${name}]`).value;
  await press('Add to Rete');
  type('link', 'off');
  await until(() => expect(find('#link-note').textContent).toContain('did not say'));
  type('link', 'off');
  await until(() => expect(server.asked.filter(({ path }) => path === '/api/bookmark')).toHaveLength(2));
  type('link', 'router');
  await until(() => expect(field('name')).toBe('Router'));
  type('link', 'nas');
  await until(() => expect(field('name')).toBe('NAS'));
  expect(field('logo')).toBe('http://icons/NAS.svg');
  type('name', 'Archivio');
  type('link', 'router');
  await until(() => expect(field('logo')).toBe('http://icons/Router.svg'));
  expect(field('name')).toBe('Archivio');
});

it('gives a new block no id of a removed one', async () => {
  await open();
  await editing();
  find('.edit-block').click();
  await press('Remove Router');
  await press('Add to Rete');
  type('link', 'http://new/');
  type('name', 'Router');
  await press('Add');
  await press('Save');
  await until(() => expect(saved()).toBeTruthy());
  expect(saved().pages[0].groups[0].blocks).toMatchObject([{ id: 'router-2', name: 'Router' }]);
});

it('closes a form with a press outside, not with a selection that ends there', async () => {
  await open();
  await editing();
  await press('Add to Rete');
  const point = (type: string, target: Element) => target.dispatchEvent(new Event(type, { bubbles: true }));
  point('pointerdown', find('.sheet [name=link]'));
  point('click', find('.sheet'));
  flushSync();
  expect(find('.sheet')).toBeTruthy();
  point('pointerdown', find('.sheet'));
  point('click', find('.sheet'));
  await until(() => expect(find('.sheet')).toBeNull());
});

it('asks for the password again before the previous versions', async () => {
  await open();
  await editing();
  server.answers['/api/versions'] = () => new Response(null, { status: 401 });
  await press('Previous versions');
  await until(() => expect(find('.sheet [name=password]')).toBeTruthy());
  await press('Close');
  await until(() => expect(find('.sheet')).toBeNull());
  await press('Previous versions');
  await until(() => expect(find('.sheet [name=password]')).toBeTruthy());
  server.answers['/api/versions'] = () => Response.json([Date.UTC(2026, 0, 1)]);
  type('password', 'right');
  await press('Unlock editing');
  await until(() => expect(button('Restore')).toBeTruthy());
});

it('leaves without asking when everything is back in its place', async () => {
  await open();
  await editing();
  const x = () => find('.edit-block').getAttribute('gs-x') ?? '0';
  key('ArrowRight');
  expect(x()).toBe('1');
  await new Promise((done) => setTimeout(done));
  await press('Cancel');
  expect(find('.sheet')).toBeTruthy();
  await press('Keep editing');
  key('ArrowLeft');
  expect(x()).toBe('0');
  await new Promise((done) => setTimeout(done));
  await press('Cancel');
  await until(() => expect(find('.edit-bar')).toBeNull());
});

it('keeps the changes when a save fails and says why', async () => {
  await open();
  await editing();
  key('ArrowRight');
  await new Promise((done) => setTimeout(done));
  for (const [answer, text] of [
    [silence, 'did not answer'],
    [refuse(500, { detail: 'the disk is full' }), 'the disk is full'],
    [refuse(409, {}), 'Another device']
  ] as const) {
    server.answers['/api/desk'] = answer;
    await press('Save');
    await until(() => expect(find('.edit-problem').textContent).toContain(text));
    expect(find('.edit-block').getAttribute('gs-x')).toBe('1');
  }
  await press('Load the new version');
  await until(() => expect(find('.edit-bar')).toBeNull());
});

it('restores a previous version', async () => {
  await open();
  await editing();
  const time = Date.UTC(2026, 0, 1);
  server.answers['/api/versions'] = () => Response.json([time]);
  await press('Previous versions');
  await press('Restore');
  await until(() => expect(find('.edit-bar')).toBeNull());
  expect(server.asked.at(-1)).toMatchObject({ path: `/api/versions/${time}/restore`, body: { revision: 'r1' } });
});

it('keeps the gaps of a group that changes width', async () => {
  await open();
  await editing();
  key('ArrowRight');
  key('ArrowRight');
  const canvas = find('.edit-canvas') as GridHTMLElement;
  const width = async (w: number) => {
    canvas.gridstack!.update(find('.edit-group'), { w });
    key('ArrowUp');
    await new Promise((done) => setTimeout(done));
    expect((find('.edit-blocks') as GridHTMLElement).gridstack!.getColumn()).toBe(w);
    return find('.edit-block').getAttribute('gs-x');
  };
  expect(await width(6)).toBe('2');
  expect(await width(8)).toBe('2');
  // Here it no longer fits.
  expect(await width(2)).toBe('0');
});

it('enlarges, renames, moves and removes', async () => {
  await open();
  await editing();
  find('.edit-block').click();
  await press('Size of Router');
  // A bookmark can be wide: it does not become a square.
  await press('3×1');
  await new Promise((done) => setTimeout(done));
  flushSync();
  expect(find('.edit-block').getAttribute('gs-w')).toBe('3');
  expect(find('.edit-block').getAttribute('gs-h') ?? '1').toBe('1');
  await press('Size of Router');
  await press('2×2');
  await until(() => expect(find('.edit-block').getAttribute('gs-h')).toBe('2'));
  // The group grows with it.
  await until(() => expect(find('.edit-group').getAttribute('gs-h')).toBe('10'));

  await press('New group');
  type('name', 'Altro');
  await press('Add');
  await press('Edit Router');
  type('name', 'Modem');
  const select = find<HTMLSelectElement>('.sheet select');
  select.value = 'altro';
  // happy-dom does not know option:checked, which Svelte asks for.
  select.querySelector = () => select.options[1];
  select.dispatchEvent(new Event('change', { bubbles: true }));
  await press('Apply');
  await press('Edit Rete');
  await press('Remove the group and its blocks');
  await press('Save');
  await until(() => expect(saved()).toBeTruthy());
  expect(saved().pages[0].groups).toMatchObject([
    { id: 'altro', blocks: [{ id: 'router', name: 'Modem', desktop: { x: 0, y: 0, w: 2, h: 2 } }] }
  ]);
});

it('moves a block with the keyboard and never out of its group', async () => {
  await open();
  await editing();
  key('ArrowLeft');
  key('ArrowRight');
  key('ArrowRight');
  key('ArrowRight', true);
  expect(find('.edit-block').getAttribute('gs-w')).toBe('2');
  key('ArrowDown', true);
  // The group follows: then the new places are taken.
  await until(() => expect(find('.edit-group').getAttribute('gs-h')).toBe('10'));
  await press('Save');
  await until(() => expect(saved()).toBeTruthy());
  expect(saved().pages[0].groups[0].blocks[0].desktop).toEqual({ x: 2, y: 0, w: 2, h: 2 });
});

it('adds, renames and removes pages', async () => {
  await open();
  await editing();
  await press('New page');
  type('name', 'Città');
  await press('Add');
  await press('Edit Città');
  type('name', 'Paese');
  await press('Apply');
  await press('Casa');
  await press('Edit Casa');
  await press('Remove the page and its groups');
  await press('Edit Paese');
  // The last page cannot be removed.
  expect(button('Remove the page and its groups')).toBeUndefined();
  await press('Close');
  await press('Save');
  await until(() => expect(saved()).toBeTruthy());
  expect(saved().pages).toEqual([{ id: 'citta', name: 'Paese', groups: [] }]);
});

it('shows a new name at once', async () => {
  await open();
  await editing();
  await press('Edit Casa');
  type('name', 'Villa');
  await press('Apply');
  expect(find('h1').textContent).toBe('Villa');
  expect(find('.page-bar [aria-current]').textContent).toBe('Villa');

  await press('Edit Rete');
  type('name', 'Cavi');
  await press('Apply');
  expect(find('.edit-group h2').textContent).toBe('Cavi');

  find('.edit-block').click();
  await press('Edit Router');
  type('name', 'Modem');
  await press('Apply');
  expect(find('.edit-block .name').textContent.trim()).toBe('Modem');
  expect(button('Edit Modem')).toBeTruthy();
});

it('goes to the page that was edited', async () => {
  await open();
  await editing();
  await press('New page');
  type('name', 'Orto');
  await press('Add');
  server.pages = [...start(), { id: 'orto', name: 'Orto', groups: [] }];
  await press('Save');
  await until(() => expect(location.hash).toBe('#orto'));
});

it('shows what another device saved, but not while editing', async () => {
  await open();
  await editing();
  const tell = (revision: string) => {
    server.revision = revision;
    server.pages = [{ id: 'casa', name: `Casa ${revision}`, groups: [] }];
    const data = JSON.stringify({ revision, readings: {}, containers: {} });
    source.dispatchEvent(new MessageEvent('state', { data }));
    flushSync();
  };
  tell('r2');
  await new Promise((done) => setTimeout(done));
  flushSync();
  expect(find('h1').textContent).toBe('Casa');
  await press('Cancel');
  await until(() => expect(find('h1').textContent).toBe('Casa r2'));
  tell('r3');
  await until(() => expect(find('h1').textContent).toBe('Casa r3'));
});

it('keeps the changes when the save is refused', async () => {
  await open();
  await editing();
  await press('New group');
  type('name', 'Altro');
  await press('Add');
  server.answers['/api/desk'] = refuse(500, { detail: 'disk full' });
  await press('Save');
  await until(() => expect(find('.edit-problem').textContent).toContain('disk full'));
  server.answers['/api/desk'] = () => new Response(null, { status: 409 });
  await press('Save');
  await until(() => expect(button('Load the new version')).toBeTruthy());

  server.answers['/api/desk'] = () => new Response(null, { status: 401 });
  await press('Save');
  await until(() => expect(find('.sheet [name=password]')).toBeTruthy());
  delete server.answers['/api/desk'];
  type('password', 'right');
  await press('Unlock editing');
  await until(() => expect(find('.edit-bar')).toBeNull());
  expect(saved().pages[0].groups).toHaveLength(2);
});

it('asks before losing the changes', async () => {
  await open();
  await editing();
  await press('New group');
  type('name', 'Altro');
  await press('Add');
  await press('Cancel');
  await press('Keep editing');
  expect(document.querySelectorAll('.edit-group')).toHaveLength(2);
  await press('Cancel');
  await press('Leave without saving');
  await until(() => expect(find('.edit-bar')).toBeNull());
  expect(saved()).toBeUndefined();
});

it('restores an earlier version', async () => {
  await open();
  await editing();
  server.answers['/api/versions'] = () => Response.json([1_700_000_000_000]);
  await press('Previous versions');
  await press('Restore');
  await until(() => expect(find('.edit-bar')).toBeNull());
  expect(server.asked.at(-1)).toMatchObject({ path: '/api/versions/1700000000000/restore', body: { revision: 'r1' } });
});
