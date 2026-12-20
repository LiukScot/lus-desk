import { expect, it } from 'vitest';
import type { Area, Block, Group, Page } from './api';
import { addBlock, addGroup, moveBlock, newId, refit, removeBlock, removeGroup, shape, sorted, take } from './layout';

const at = (x: number, y: number, w: number, h: number): Area => ({ x, y, w, h });
const block = (id: string, desktop: Area, phone = { ...desktop }, rest: Partial<Block> = {}): Block => ({
  id,
  name: id,
  container: false,
  desktop,
  phone,
  ...rest
});
const group = (id: string, desktop: Area, phone: Area, blocks: Block[]): Group => ({
  id,
  name: id,
  desktop,
  phone,
  blocks
});
/** Two groups side by side on a computer, one under the other on a phone. */
const page = (): Page => ({
  id: 'casa',
  name: 'Casa',
  groups: [
    group('rete', at(0, 0, 4, 6), at(0, 0, 4, 6), [block('router', at(0, 0, 1, 1)), block('dns', at(1, 0, 3, 3))]),
    group('media', at(4, 0, 2, 6), at(0, 6, 4, 6), [block('film', at(0, 0, 1, 1))])
  ]
});

const places = (p: Page, layout: 'desktop' | 'phone') =>
  Object.fromEntries(
    p.groups.map((g) => [g.id, [g[layout].y, g[layout].h, ...g.blocks.map((b) => `${b.id} ${Object.values(b[layout])}`)]])
  );

it('tells the kinds of block apart', () => {
  const area = at(0, 0, 1, 1);
  expect(shape(block('a', area))).toBe('bookmark');
  expect(shape(block('a', area, area, { container: true }))).toBe('service');
  expect(shape(block('a', area, area, { widget: { type: 'service' } }))).toBe('service');
  expect(shape(block('a', area, area, { widget: { type: 'temperature', sensors: [] } }))).toBe('chart');
});

it('adds a block in the first free place and makes room for it', () => {
  const p = page();
  const media = p.groups[1]!;
  addBlock(p, media, { id: 'a', name: 'A', container: false });
  expect(media.blocks[1]!.desktop).toEqual(at(1, 0, 1, 1));
  addBlock(p, media, { id: 'b', name: 'B', container: false });
  // Two columns on a computer: the third goes below and the group grows.
  expect(media.blocks[2]!.desktop).toEqual(at(0, 1, 1, 1));
  expect(media.blocks[2]!.phone).toEqual(at(2, 0, 1, 1));
  expect([media.desktop.h, media.phone.h]).toEqual([10, 6]);
});

it('moves the groups below when one grows, and keeps its spare room', () => {
  const p = page();
  p.groups[0]!.phone.h = 18;
  p.groups[1]!.phone.y = 18;
  removeBlock(p, 'dns');
  // It had 4 more than its blocks needed: now it needs 6.
  expect(places(p, 'phone')).toEqual({ rete: [0, 10, 'router 0,0,1,1'], media: [10, 6, 'film 0,0,1,1'] });
});

it('makes a block fit the width of the group it moves to', () => {
  const p = page();
  moveBlock(p, 'dns', p.groups[1]!);
  expect(p.groups[0]!.blocks.map(({ id }) => id)).toEqual(['router']);
  expect(p.groups[1]!.blocks[1]!.desktop).toEqual(at(0, 1, 2, 3));
  expect(p.groups[1]!.blocks[1]!.phone).toEqual(at(1, 0, 3, 3));
});

it('moves only the blocks that no longer fit in a narrower group', () => {
  const blocks = [at(7, 0, 1, 1), at(2, 1, 2, 1), at(3, 0, 3, 1), at(0, 0, 1, 1)];
  refit(blocks, 4);
  expect(blocks).toEqual([at(0, 1, 1, 1), at(2, 1, 2, 1), at(1, 0, 3, 1), at(0, 0, 1, 1)]);
});

it('takes the places from the screen and finds one in the other layout', () => {
  const p = page();
  take(p, 'desktop', [
    { id: 'rete', area: at(0, 0, 4, 14), blocks: [{ id: 'dns', area: at(1, 0, 3, 3) }] },
    {
      id: 'media',
      area: at(4, 0, 2, 10),
      blocks: [
        { id: 'film', area: at(0, 0, 1, 1) },
        { id: 'router', area: at(1, 1, 1, 1) }
      ]
    }
  ]);
  expect(places(p, 'desktop')).toEqual({
    rete: [0, 14, 'dns 1,0,3,3'],
    media: [0, 10, 'film 0,0,1,1', 'router 1,1,1,1']
  });
  expect(places(p, 'phone').media!.slice(2)).toEqual(['film 0,0,1,1', 'router 1,0,1,1']);
});

it('adds a group at the bottom and closes the gap of a removed one on a phone', () => {
  const p = page();
  addGroup(p, 'nuovo', 'Nuovo');
  expect(p.groups[2]).toMatchObject({ desktop: at(0, 6, 12, 6), phone: at(0, 12, 4, 6) });
  removeGroup(p, 'rete');
  expect(p.groups.map(({ id, phone }) => [id, phone.y])).toEqual([
    ['media', 0],
    ['nuovo', 6]
  ]);
});

it('saves in reading order', () => {
  const p = page();
  p.groups[0]!.desktop.y = 20;
  p.groups[0]!.blocks[0]!.desktop.y = 5;
  const [saved] = sorted([p]);
  expect(saved!.groups.map(({ id }) => id)).toEqual(['media', 'rete']);
  expect(saved!.groups[1]!.blocks.map(({ id }) => id)).toEqual(['dns', 'router']);
});

it('makes ids that are plain and not taken', () => {
  expect(newId('Città & Più', [], [])).toBe('citta-piu');
  expect(newId('Router', [page()], [])).toBe('router-2');
  expect(newId('日本', [], [])).toBe('x');
  // A hidden block keeps its id, and its widget on the server.
  expect(newId('Immich', [], [block('immich', at(0, 0, 2, 1))])).toBe('immich-2');
});

it('puts a hidden block back with its size, as far as the group is wide', () => {
  const p = page();
  const media = p.groups[1]!;
  addBlock(p, media, block('immich', at(5, 7, 3, 2)));
  const immich = media.blocks.at(-1)!;
  expect(immich.desktop).toEqual(at(0, 1, 2, 2));
  expect(immich.phone).toEqual(at(1, 0, 3, 2));
});
