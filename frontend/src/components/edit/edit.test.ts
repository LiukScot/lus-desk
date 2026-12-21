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
  hidden: object[];
  services: object[];
  /** What the last request for the desk carried. */
  session: string | null;
  answers: Record<string, () => Response | Promise<Response>>;
  asked: { path: string; body: any; session: string | null }[];
  /** The desk reads, in order. */
  read: string[];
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
/** Enter in a form: it adds, or closes the form of what exists. */
function enter() {
  find('.sheet form').dispatchEvent(new SubmitEvent('submit', { bubbles: true, cancelable: true }));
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
const saves = () => server.asked.filter(({ path }) => path === '/api/desk');
const saved = () => saves().at(-1)?.body;
/** Waits for the last save to hold what `check` expects. */
const until_saved = (check: (body: any) => void) => until(() => check(saved()));
const silence = () => {
  throw new TypeError('no connection');
};
const entered = () => Response.json({ session: 's1' });
const refuse = (status: number, body: object) => () => Response.json(body, { status });

async function open(editing = 'open', pages = start(), services: object[] = []) {
  server = { editing, session: null, revision: 'r1', pages, hidden: [], services, answers: { '/api/login': entered }, asked: [], read: [] };
  vi.stubGlobal('fetch', async (path: string, init?: RequestInit) => {
    const session = new Headers(init?.headers).get('X-Lus-Desk-Session');
    if (path.startsWith('/api/desk') && !init?.method) {
      server.read.push(path);
      const { editing, revision, pages, hidden, services } = server;
      server.session = session;
      return Response.json({ editing, revision, pages, hidden, services });
    }
    server.asked.push({ path, session, body: init?.body ? JSON.parse(init.body as string) : undefined });
    const answer = server.answers[path];
    if (answer) return answer();
    if (path !== '/api/desk') return new Response(null, { status: 204 });
    server.revision = `r${saves().length + 1}`;
    return Response.json({ revision: server.revision });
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
  await until(() => expect(saves().at(-1)).toMatchObject({ session: 's1' }));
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
  await until_saved((body) => expect(body.pages[0].groups[0].blocks).toHaveLength(2));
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
  enter();
  expect(find('#logo-note').textContent).toContain('address');
  // The pause is the contract: a wrong address is not sent after it either.
  await new Promise((done) => setTimeout(done, 1000));
  expect(saved()).toBeUndefined();
  type('logo', '');
  enter();
  expect(find('.sheet')).toBeNull();
  // Nothing changed.
  await new Promise((done) => setTimeout(done));
  expect(saved()).toBeUndefined();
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
  await until_saved((body) => expect(body.pages[0].groups[0].blocks).toMatchObject([{ id: 'router-2', name: 'Router' }]));
});

it('asks the widgets the server found only to edit, not to show the page', async () => {
  await open();
  await editing();
  expect(server.read).toEqual(['/api/desk', '/api/desk?gallery']);
});

it('hides a removed block and puts it back whole in the group chosen', async () => {
  await open();
  await editing();
  find('.edit-block').click();
  await press('Remove Router');
  await until_saved((body) => expect(body.hidden).toMatchObject([{ id: 'router', link: 'http://router/' }]));
  expect(saved().pages[0].groups[0].blocks).toEqual([]);
  // One group: it goes there at once.
  await press('Widgets (1)');
  await press('Add');
  await until_saved((body) => expect(body.pages[0].groups[0].blocks).toMatchObject([{ id: 'router' }]));
  await press('Widgets (0)');
  expect(find('.sheet').textContent).toContain('wait here');
  await press('Close');
  // A block put back is the selected one.
  await press('Remove Router');
  await press('New group');
  type('name', 'Altro');
  enter();
  await press('Widgets (1)');
  await press('Add');
  // Two groups: it asks which one.
  await press('In Altro');
  await until_saved((body) => expect(body.hidden).toEqual([]));
  const [, altro] = saved().pages[0].groups;
  expect(altro.blocks).toMatchObject([{ id: 'router', link: 'http://router/' }]);
  expect(button('Widgets (0)')).toBeTruthy();
});

it('connects a service the server offers and puts it in the group', async () => {
  const pihole = { kind: 'pi-hole', name: 'Pi-hole', icon: 'http://icons/pi-hole.svg', url: 'http://pihole/', container: 'pihole' };
  await open('open', start(), [{ ...pihole, settings: {}, secrets: ['password'] }]);
  await editing();
  const widget = (body: any) => ({ revision: 'r9', block: { ...body, id: body.id, name: 'Pi-hole', container: false, desktop: area, phone: area, widget: { type: 'pi-hole' } } });
  server.answers['/api/widget'] = () => {
    const body = server.asked.at(-1)!.body;
    if (!body.secrets.password) return Response.json({ detail: 'Pi-hole needs its password' }, { status: 422 });
    return Response.json(widget({ id: body.id }));
  };
  await press('Widgets (1)');
  await press('Add');
  expect(find('.sheet').textContent).toContain('Found in Docker: pihole');
  expect(find<HTMLInputElement>('.sheet [name=url]').value).toBe('http://pihole/');
  enter();
  await until(() => expect(find('.sheet [role=status].error').textContent).toContain('needs its password'));
  type('password', 'the-password');
  enter();
  await until_saved((body) => expect(body.pages[0].groups[0].blocks).toMatchObject([{ id: 'router' }, { id: 'pi-hole' }]));
  const sent = server.asked.find(({ path, body }) => path === '/api/widget' && body.secrets.password)!.body;
  expect(sent).toEqual({ revision: 'r1', id: 'pi-hole', kind: 'pi-hole', url: 'http://pihole/', settings: {}, secrets: { password: 'the-password' } });
  // The desk saved after it is the one the service's save made.
  expect(saves().at(-1)!.body.revision).toBe('r9');
  expect(button('Widgets (0)')).toBeTruthy();
});

it('changes the address of a block and keeps the key left empty', async () => {
  const pages = start();
  pages[0]!.groups[0]!.blocks.push({ id: 'photos', name: 'Photos', widget: { type: 'immich' }, container: false, desktop: { ...area, x: 1 }, phone: { ...area, x: 1 } } as never);
  await open('open', pages);
  await editing();
  server.answers['/api/widget?id=photos'] = () =>
    Response.json({ kind: 'beszel', url: 'http://old:2283/', settings: { system: 'server' }, secrets: ['user', 'password'] });
  server.answers['/api/widget?id=router'] = () => new Response(null, { status: 404 });
  server.answers['/api/widget'] = () => Response.json({ revision: 'r5', block: {} });
  find('.edit-block').click();
  await press('Edit Router');
  expect(button('Address and keys')).toBeUndefined();
  await press('Close');
  document.querySelectorAll<HTMLElement>('.edit-block')[1]!.click();
  await press('Edit Photos');
  await press('Address and keys');
  await until(() => expect(find<HTMLInputElement>('.sheet [name=url]').value).toBe('http://old:2283/'));
  expect(find<HTMLInputElement>('.sheet [name=password]').required).toBe(false);
  expect(find('.sheet').textContent).toContain('Name in Beszel');
  type('url', 'https://elsewhere.example/');
  await until(() => expect(find<HTMLInputElement>('.sheet [name=password]').required).toBe(true));
  type('url', 'http://old:2283/beszel/');
  await until(() => expect(find<HTMLInputElement>('.sheet [name=password]').required).toBe(false));
  type('system', 'nas');
  enter();
  await until(() => expect(document.querySelector('.sheet')).toBeNull());
  expect(server.asked.at(-1)!.body).toEqual({
    revision: 'r1',
    id: 'photos',
    kind: 'beszel',
    url: 'http://old:2283/beszel/',
    settings: { system: 'nas' },
    secrets: { user: '', password: '' }
  });
});

it('says why a service was not saved and asks the password again when the session ended', async () => {
  const pages = start();
  pages[0]!.groups[0]!.blocks.push({ id: 'photos', name: 'Photos', widget: { type: 'immich' }, container: false, desktop: { ...area, x: 1 }, phone: { ...area, x: 1 } } as never);
  await open('open', pages);
  await editing();
  const form = () => find('.sheet [role=status].error').textContent;
  server.answers['/api/widget?id=photos'] = () => Response.json({ kind: 'immich', url: 'http://old:2283/', settings: {}, secrets: ['key'] });
  document.querySelectorAll<HTMLElement>('.edit-block')[1]!.click();
  await press('Edit Photos');
  await press('Address and keys');
  await until(() => expect(find('.sheet [name=url]')).toBeTruthy());
  server.answers['/api/widget'] = refuse(422, { detail: 'the address starts with http:// or https://' });
  enter();
  await until(() => expect(form()).toBe('Not saved: the address starts with http:// or https://'));
  server.answers['/api/widget'] = silence;
  enter();
  await until(() => expect(form()).toContain('did not answer'));
  server.answers['/api/widget'] = refuse(409, {});
  enter();
  await until(() => expect(form()).toContain('Another device'));
  expect(find('.edit-problem').textContent).toContain('Another device');
  server.answers['/api/widget'] = refuse(401, {});
  enter();
  await until(() => expect(find('.sheet').textContent).toContain('Unlock editing'));
});

it('asks the password again when the session ended before a service form opens', async () => {
  const pages = start();
  pages[0]!.groups[0]!.blocks.push({ id: 'photos', name: 'Photos', widget: { type: 'immich' }, container: false, desktop: { ...area, x: 1 }, phone: { ...area, x: 1 } } as never);
  await open('open', pages);
  await editing();
  document.querySelectorAll<HTMLElement>('.edit-block')[1]!.click();
  await press('Edit Photos');
  server.answers['/api/widget?id=photos'] = refuse(500, {});
  await press('Address and keys');
  await until(() => expect(find('.sheet [role=status].error').textContent).toContain('did not answer'));
  server.answers['/api/widget?id=photos'] = refuse(404, {});
  await press('Address and keys');
  await until(() => expect(find('.sheet [role=status].error').textContent).toContain('no address to change'));
  server.answers['/api/widget?id=photos'] = refuse(401, {});
  await press('Address and keys');
  await until(() => expect(find('.sheet').textContent).toContain('Unlock editing'));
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

it('saves each move and leaves at once', async () => {
  await open();
  await editing();
  key('ArrowRight');
  await until_saved((body) => expect(body.pages[0].groups[0].blocks[0].desktop.x).toBe(1));
  await until(() => expect(find('.edit-state').textContent).toContain('Saved'));
  key('ArrowLeft');
  await until_saved((body) => expect(body.pages[0].groups[0].blocks[0].desktop.x).toBe(0));
  // Each save carries the revision of the one before.
  expect(saves().map(({ body }) => body.revision)).toEqual(['r1', 'r2']);
  await press('Done');
  await until(() => expect(find('.edit-bar')).toBeNull());
});

it('sends what changed during a save after it, once', async () => {
  await open();
  await editing();
  let answer = (_: Response) => {};
  server.answers['/api/desk'] = () => new Promise((done) => (answer = done));
  key('ArrowRight');
  await until(() => expect(saves()).toHaveLength(1));
  expect(find('.edit-state').textContent).toContain('Saving');
  key('ArrowRight');
  key('ArrowRight');
  await new Promise((done) => setTimeout(done));
  expect(saves()).toHaveLength(1);
  delete server.answers['/api/desk'];
  answer(Response.json({ revision: 'r5' }));
  await until_saved((body) => expect(body).toMatchObject({ revision: 'r5' }));
  expect(saved().pages[0].groups[0].blocks[0].desktop.x).toBe(3);
  expect(saves()).toHaveLength(2);
});

it('saves a name after a pause in the typing, once', async () => {
  await open();
  await editing();
  await press('Edit Casa');
  for (const text of ['V', 'Vi', 'Villa']) type('name', text);
  // The pause is the contract: nothing is sent before it ends.
  await new Promise((done) => setTimeout(done, 400));
  expect(saved()).toBeUndefined();
  await vi.waitFor(() => expect(saved()?.pages[0].name).toBe('Villa'), { timeout: 2000 });
  expect(saves()).toHaveLength(1);
  expect(find('.sheet')).toBeTruthy();
});

it('sends the last typing to the item it was typed for', async () => {
  await open();
  await editing();
  await press('New page');
  type('name', 'Città');
  await press('Add');
  await press('Edit Città');
  type('name', 'Paese');
  await press('Remove the page and hide its blocks');
  find('.edit-block').click();
  await press('Edit Router');
  type('name', 'Modem');
  await press('Remove the block');
  await press('Edit Rete');
  type('name', 'Cavi');
  await press('Remove the group and hide its blocks');
  await until(() => expect(find('.edit-state').textContent).toContain('Saved'));
  expect(saved().pages).toEqual([{ id: 'casa', name: 'Casa', groups: [] }]);
  expect(saved().hidden).toMatchObject([{ id: 'router', name: 'Modem' }]);
});

it('saves the last typing before leaving, after the save on its way', async () => {
  await open();
  await editing();
  let answer = () => {};
  server.answers['/api/desk'] = () => new Promise((done) => (answer = () => done(Response.json({ revision: 'r2' }))));
  await press('New group');
  type('name', 'Altro');
  await press('Add');
  await until(() => expect(saves()).toHaveLength(1));
  delete server.answers['/api/desk'];
  await press('Edit Rete');
  type('name', 'Cavi');
  await press('Done');
  answer();
  await until(() => expect(find('.edit-bar')).toBeNull());
  expect(saved().pages[0].groups[0].name).toBe('Cavi');
});

it('keeps the changes when a save fails and says why', async () => {
  await open();
  await editing();
  server.answers['/api/desk'] = silence;
  key('ArrowRight');
  await until(() => expect(find('.edit-problem').textContent).toContain('did not answer'));
  expect(find('.edit-state').textContent).toContain('Not saved');
  for (const [answer, text] of [
    [refuse(500, { detail: 'the disk is full' }), 'the disk is full'],
    [refuse(409, {}), 'Another device']
  ] as const) {
    server.answers['/api/desk'] = answer;
    await press('Try again');
    await until(() => expect(find('.edit-problem').textContent).toContain(text));
    expect(find('.edit-block').getAttribute('gs-x')).toBe('1');
  }
  await press('Load the new version');
  await until(() => expect(find('.edit-bar')).toBeNull());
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
  // A bookmark can be wide: it does not become a square.
  key('ArrowRight', true);
  key('ArrowRight', true);
  await until(() => expect(find('.edit-block').getAttribute('gs-w')).toBe('3'));
  expect(find('.edit-block').getAttribute('gs-h') ?? '1').toBe('1');
  key('ArrowLeft', true);
  key('ArrowDown', true);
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
  enter();
  await press('Edit Rete');
  await press('Remove the group and hide its blocks');
  await until_saved((body) =>
    expect(body.pages[0].groups).toMatchObject([
      { id: 'altro', blocks: [{ id: 'router', name: 'Modem', desktop: { x: 0, y: 0, w: 2, h: 2 } }] }
    ])
  );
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
  await until_saved((body) => expect(body.pages[0].groups[0].blocks[0].desktop).toEqual({ x: 2, y: 0, w: 2, h: 2 }));
});

it('adds, renames and removes pages', async () => {
  await open();
  await editing();
  await press('New page');
  type('name', 'Città');
  await press('Add');
  await press('Edit Città');
  type('name', 'Paese');
  enter();
  await press('Casa');
  await press('Edit Casa');
  await press('Remove the page and hide its blocks');
  await press('Edit Paese');
  // The last page cannot be removed.
  expect(button('Remove the page and hide its blocks')).toBeUndefined();
  await press('Close');
  await until_saved((body) => expect(body.pages).toEqual([{ id: 'citta', name: 'Paese', groups: [] }]));
});

it('shows a new name at once', async () => {
  await open();
  await editing();
  await press('Edit Casa');
  type('name', 'Villa');
  enter();
  expect(find('h1').textContent).toBe('Villa');
  expect(find('.page-bar [aria-current]').textContent).toBe('Villa');

  await press('Edit Rete');
  type('name', 'Cavi');
  enter();
  expect(find('.edit-group h2').textContent).toBe('Cavi');

  find('.edit-block').click();
  await press('Edit Router');
  type('name', 'Modem');
  enter();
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
  await press('Done');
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
  await press('Done');
  await until(() => expect(find('h1').textContent).toBe('Casa r2'));
  tell('r3');
  await until(() => expect(find('h1').textContent).toBe('Casa r3'));
});

it('keeps the changes when the save is refused', async () => {
  await open();
  await editing();
  server.answers['/api/desk'] = refuse(500, { detail: 'disk full' });
  await press('New group');
  type('name', 'Altro');
  await press('Add');
  await until(() => expect(find('.edit-problem').textContent).toContain('disk full'));
  server.answers['/api/desk'] = () => new Response(null, { status: 401 });
  await press('Try again');
  await until(() => expect(find('.sheet [name=password]')).toBeTruthy());
  // Closed, it stays closed until asked for.
  await press('Close');
  await until(() => expect(find('.edit-problem').textContent).toContain('session ended'));
  expect(find('.sheet')).toBeNull();
  await press('Unlock editing');
  await until(() => expect(find('.sheet [name=password]')).toBeTruthy());
  delete server.answers['/api/desk'];
  type('password', 'right');
  await press('Unlock editing');
  await until_saved((body) => expect(body.pages[0].groups).toHaveLength(2));
  await until(() => expect(find('.edit-state').textContent).toContain('Saved'));
});

it('asks before losing a change the server did not save', async () => {
  await open();
  await editing();
  server.answers['/api/desk'] = silence;
  await press('New group');
  type('name', 'Altro');
  await press('Add');
  await until(() => expect(find('.edit-problem')).toBeTruthy());
  const leave = new Event('beforeunload', { cancelable: true });
  window.dispatchEvent(leave);
  expect(leave.defaultPrevented).toBe(true);
  await press('Done');
  await press('Keep editing');
  expect(document.querySelectorAll('.edit-group')).toHaveLength(2);
  await press('Done');
  await press('Leave without saving');
  await until(() => expect(find('.edit-bar')).toBeNull());
});

it('chooses and orders the figures of every service, also one without others', async () => {
  const desk = start();
  const at = { h: 1, w: 2, x: 1, y: 0 };
  desk[0]!.groups[0]!.blocks.push({ id: 'nas', name: 'NAS', container: false, widget: { type: 'beszel' }, desktop: at, phone: at } as never);
  await open('open', desk);
  await editing();
  const tell = (figures: object[]) => {
    const data = JSON.stringify({ revision: 'r1', readings: { nas: { figures } }, containers: {} });
    source.dispatchEvent(new MessageEvent('state', { data }));
    flushSync();
  };
  const usual = [
    { label: 'cpu', value: 2, format: 'percent' },
    { label: 'memory', value: 30, format: 'percent' }
  ];
  tell(usual);
  document.querySelectorAll<HTMLElement>('.edit-block')[1]!.click();
  await press('Edit NAS');
  // A service with no other figures can still hide or move its own.
  await until(() => expect(find('.figure-list')).toBeTruthy());
  expect([...document.querySelectorAll<HTMLElement>('.figure-list > li')].map((row) => row.dataset.name)).toEqual(['cpu', 'memory']);
  tell([...usual, { label: 'load', value: 0.2, format: 'number', extra: true }, { label: 'uptime', value: 90000, format: 'seconds', extra: true }]);
  await until(() => expect(find('.figure-list > li:nth-child(4)')).toBeTruthy());
  const box = (name: string) => find<HTMLInputElement>(`.figure-list [value=${name}]`);
  const rows = () => [...document.querySelectorAll<HTMLElement>('.figure-list > li')].map((row) => row.dataset.name);
  const figures = () => saved().pages[0].groups[0].blocks[1].figures;
  expect(rows()).toEqual(['cpu', 'memory', 'load', 'uptime']);
  expect(find('.figure-list').textContent).toContain('1d 1h');

  box('memory').click();
  await until_saved(() => expect(figures()).toEqual(['cpu']));
  // The last one shown stays.
  expect(box('cpu').disabled).toBe(true);
  box('uptime').click();
  await until_saved(() => expect(figures()).toEqual(['cpu', 'uptime']));
  button('Move Uptime').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', bubbles: true }));
  await until_saved(() => expect(figures()).toEqual(['cpu', 'uptime']));
  button('Move Uptime').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', bubbles: true }));
  button('Move Uptime').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', bubbles: true }));
  await until_saved(() => expect(figures()).toEqual(['uptime', 'cpu']));
  // The handle keeps the focus, also when its row goes down.
  button('Move Uptime').focus();
  button('Move Uptime').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
  await until(() => expect(document.activeElement).toBe(button('Move Uptime')));
  await until_saved(() => expect(figures()).toEqual(['cpu', 'uptime']));
  button('Move Uptime').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', bubbles: true }));
  await until_saved(() => expect(figures()).toEqual(['uptime', 'cpu']));

  // With a finger: the rows are 40 px high, and the grip goes over the first.
  document.querySelectorAll<HTMLElement>('.figure-list > li').forEach((row, index) => {
    row.getBoundingClientRect = () => ({ top: index * 40, height: 40 }) as DOMRect;
  });
  const grip = button('Move CPU');
  grip.setPointerCapture = () => {};
  const point = (type: string, clientY: number) =>
    grip.dispatchEvent(new PointerEvent(type, { clientY, pointerId: 1, bubbles: true }));
  point('pointerdown', 70);
  point('pointermove', 10);
  flushSync();
  expect(rows()[0]).toBe('cpu');
  const before = saves().length;
  point('pointerup', 10);
  await until_saved(() => expect(figures()).toEqual(['cpu', 'uptime']));
  expect(saves()).toHaveLength(before + 1);
  // Without a press, at the end of the list or with another key nothing moves.
  point('pointermove', 100);
  point('pointerup', 100);
  button('Move Load').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
  grip.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  await new Promise((done) => setTimeout(done));
  expect(rows()).toEqual(['cpu', 'uptime', 'memory', 'load']);
  expect(saves()).toHaveLength(before + 1);
});
