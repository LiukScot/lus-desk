import type { Area, Block, Group, Page, Placed } from './api';

export type Layout = 'desktop' | 'phone';
export const COLUMNS: Record<Layout, number> = { desktop: 12, phone: 4 };
/** What the forms accept: two lines of the title on a phone. */
export const LONGEST_NAME = 60;
/** A group's height is in quarters of a block; its title takes two. */
const TITLE = 2;
const ROW = 4;

export type Shape = 'bookmark' | 'service' | 'chart';

export function shape({ widget, container }: Block): Shape {
  if (widget?.type === 'temperature' || widget?.type === 'network') return 'chart';
  return widget || container ? 'service' : 'bookmark';
}

/** The smallest size of a block, which a new one also gets. */
export const SMALLEST: Record<Shape, [w: number, h: number]> = {
  bookmark: [1, 1],
  service: [2, 1],
  chart: [1, 1]
};

const overlap = (a: Area, b: Area) =>
  a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

export function firstFree(taken: Area[], columns: number, w: number, h: number): Area {
  const area = { x: 0, y: 0, w: Math.min(w, columns), h };
  for (; ; area.y++) {
    for (area.x = 0; area.x + area.w <= columns; area.x++) {
      if (!taken.some((other) => overlap(area, other))) return area;
    }
  }
}

/** When a group changes width, its blocks stay where they are. Those that no
 * longer fit take the first free places. */
export function refit(blocks: Area[], columns: number) {
  const fits = ({ x, w }: Area) => x + w <= columns;
  const taken = blocks.filter(fits);
  for (const block of blocks.filter((block) => !fits(block)).sort((a, b) => a.y - b.y || a.x - b.x)) {
    Object.assign(block, firstFree(taken, columns, block.w, block.h));
    taken.push(block);
  }
}

/** The smallest height that shows every block of a group. */
export function groupHeight(blocks: Area[]): number {
  return TITLE + ROW * Math.max(1, ...blocks.map(({ y, h }) => y + h));
}

/** Moves groups down until none covers another. On a phone, where they are in
 * one column, it closes the gaps too. */
function settle(groups: Group[], layout: Layout) {
  const placed: Area[] = [];
  for (const { [layout]: area } of inOrder(groups, layout)) {
    if (layout === 'phone') area.y = 0;
    for (let hit; (hit = placed.find((other) => overlap(area, other))); ) area.y = hit.y + hit.h;
    placed.push(area);
  }
}

function inOrder<T extends Placed>(list: T[], layout: Layout): T[] {
  return list.toSorted((a, b) => a[layout].y - b[layout].y || a[layout].x - b[layout].x);
}

/** Runs `change` in a layout, then gives each group the room it needs plus
 * what it had to spare. */
function keepRoom(page: Page, layout: Layout, change: () => void) {
  const areas = (group: Group) => group.blocks.map((block) => block[layout]);
  const spare = new Map(page.groups.map((g) => [g.id, Math.max(0, g[layout].h - groupHeight(areas(g)))]));
  change();
  for (const group of page.groups) group[layout].h = groupHeight(areas(group)) + (spare.get(group.id) ?? 0);
  settle(page.groups, layout);
}

const LAYOUTS: Layout[] = ['desktop', 'phone'];

/** Puts a block in the group's first free place. A hidden block keeps its
 * size, as far as the group is wide; a new one gets the smallest. */
export function addBlock(page: Page, group: Group, block: Block | Omit<Block, Layout>) {
  const place = (layout: Layout) => {
    const size = (block as Partial<Block>)[layout];
    const [w, h] = size ? [size.w, size.h] : SMALLEST[shape(block as Block)];
    return firstFree(group.blocks.map((b) => b[layout]), group[layout].w, w, h);
  };
  const placed: Block = { ...block, desktop: place('desktop'), phone: place('phone') };
  keepRoom(page, 'desktop', () => keepRoom(page, 'phone', () => group.blocks.push(placed)));
}

export function removeBlock(page: Page, id: string) {
  const remove = () => {
    for (const group of page.groups) group.blocks = group.blocks.filter((block) => block.id !== id);
  };
  keepRoom(page, 'desktop', () => keepRoom(page, 'phone', remove));
}

export function moveBlock(page: Page, id: string, to: Group, layouts = LAYOUTS) {
  const from = page.groups.find((group) => group.blocks.some((block) => block.id === id));
  const block = from?.blocks.find((block) => block.id === id);
  if (!from || !block || from === to) return;
  const move = () => {
    from.blocks = from.blocks.filter((other) => other !== block);
    for (const layout of layouts) {
      const { w, h } = block[layout];
      Object.assign(block[layout], firstFree(to.blocks.map((b) => b[layout]), to[layout].w, w, h));
    }
    to.blocks.push(block);
  };
  layouts.reduceRight((change, layout) => () => keepRoom(page, layout, change), move)();
}

export function addGroup(page: Page, id: string, name: string) {
  const area = (layout: Layout) => ({
    x: 0,
    y: Math.max(0, ...page.groups.map(({ [layout]: { y, h } }) => y + h)),
    w: COLUMNS[layout],
    h: groupHeight([])
  });
  page.groups.push({ id, name, desktop: area('desktop'), phone: area('phone'), blocks: [] });
}

export function removeGroup(page: Page, id: string) {
  page.groups = page.groups.filter((group) => group.id !== id);
  settle(page.groups, 'phone');
}

export interface Seen {
  id: string;
  area: Area;
  blocks: { id: string; area: Area }[];
}

/** Takes the places seen on the screen. A block that changed group finds a
 * free place in the layout that is not shown. The numbers go into the areas
 * that are there, so that what did not move stays the same as text. */
export function take(page: Page, layout: Layout, seen: Seen[]) {
  const hidden = LAYOUTS.filter((other) => other !== layout);
  for (const { id, area, blocks } of seen) {
    const group = page.groups.find((group) => group.id === id);
    if (!group) continue;
    for (const block of blocks) moveBlock(page, block.id, group, hidden);
    Object.assign(group[layout], area);
    for (const { id, area } of blocks) Object.assign(group.blocks.find((block) => block.id === id)![layout], area);
  }
}

/** The order of the file is the one of the keyboard and of screen readers. */
export function sorted(pages: Page[]): Page[] {
  return pages.map((page) => ({
    ...page,
    groups: inOrder(page.groups, 'desktop').map((group) => ({ ...group, blocks: inOrder(group.blocks, 'desktop') }))
  }));
}

/** An id made from a name: a page's is in its address. `pages` and `hidden`
 * hold also the saved ones: the server would give the widget of a hidden block
 * to a new one with the same id. */
export function newId(name: string, pages: Page[], hidden: Block[]): string {
  const ids = new Set([
    ...pages.flatMap((p) => [p.id, ...p.groups.flatMap((g) => [g.id, ...g.blocks.map((b) => b.id)])]),
    ...hidden.map((b) => b.id)
  ]);
  const plain = name.normalize('NFD').toLowerCase().replace(/\p{M}/gu, '');
  const base = plain.replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'x';
  let id = base;
  for (let n = 2; ids.has(id); n++) id = `${base}-${n}`;
  return id;
}
