<script lang="ts">
  import { GridStack, type ColumnOptions, type GridStackMode, type GridStackNode } from 'gridstack';
  import 'gridstack/dist/gridstack.css';
  import './edit.css';
  import { onMount } from 'svelte';
  import type { Area, Page } from '../../lib/api';
  import { resizeAtOnce } from '../../lib/handle';
  import { t } from '../../lib/i18n';
  import { COLUMNS, groupHeight, refit, shape, SIZES, type Layout, type Seen } from '../../lib/layout';
  import type { Live } from '../../lib/live.svelte';
  import Block from '../Block.svelte';
  import Icon from '../Icon.svelte';

  interface Props {
    page: Page;
    layout: Layout;
    live: Live;
    selected: string | undefined;
    /** Something was moved or resized. */
    onplaced: (seen: Seen[]) => void;
    ondragging: (dragging: boolean) => void;
    onselect: (id: string) => void;
    onedit: (id: string) => void;
    onadd: (id: string) => void;
  }
  let { page, layout, live, selected, onplaced, ondragging, onselect, onedit, onadd }: Props = $props();

  let element: HTMLElement;
  let root: GridStack;
  let dragging = false;
  let due: ReturnType<typeof setTimeout> | undefined;

  const items = (grid: GridStack) => grid.engine.nodes as (GridStackNode & { id: string; subGrid?: GridStack })[];
  const areaOf = ({ x = 0, y = 0, w = 1, h = 1 }: GridStackNode): Area => ({ x, y, w, h });

  /** `placed` are the blocks the library puts back where they were. */
  const keepPlaces: ColumnOptions = (columns, _, placed, others) => {
    placed.push(...others);
    refit(placed as Area[], columns);
  };

  /** Puts right what the dragging library leaves: blocks as wide as their
   * group allows, groups high enough for their blocks. */
  function tidy() {
    due = undefined;
    if (dragging) return;
    for (const group of items(root)) {
      const grid = group.subGrid!;
      if (grid.getColumn() !== group.w) grid.column(group.w!, keepPlaces);
      const least = groupHeight(items(grid).map(areaOf));
      const widest = Math.max(2, ...items(grid).map((block) => block.minW ?? 1));
      root.update(group.el!, { minH: least, minW: Math.min(widest, root.getColumn()), h: Math.max(group.h!, least) });
    }
    onplaced(
      items(root).map((group) => ({
        id: group.id,
        area: areaOf(group),
        blocks: items(group.subGrid!).map((block) => ({ id: block.id, area: areaOf(block) }))
      }))
    );
  }

  function tidySoon() {
    due ??= setTimeout(tidy);
  }

  function drag(on: boolean) {
    dragging = on;
    ondragging(on);
    if (!on) tidySoon();
  }

  onMount(() => {
    const unit = () => element.clientWidth / COLUMNS[layout];
    // On a phone everything is in one column, with no gaps to keep.
    const mode: GridStackMode = layout === 'desktop' ? 'float' : 'top';
    const common = { margin: 0, mode, animate: false, resizable: { handles: 'se' }, alwaysShowResizeHandle: true };
    root = GridStack.init(
      {
        ...common,
        column: COLUMNS[layout],
        cellHeight: unit() / 4,
        handle: '.edit-head',
        acceptWidgets: false
      },
      element
    )!;
    const grids = [...element.querySelectorAll<HTMLElement>('.edit-blocks')].map((blocks) =>
      GridStack.init(
        {
          ...common,
          column: Number(blocks.dataset.columns),
          cellHeight: unit(),
          minRow: 1,
          // Its content is inert, so the pointer finds the block itself.
          handle: '.edit-block',
          acceptWidgets: (dragged: Element) => dragged.classList.contains('edit-block')
        },
        blocks
      )!
    );
    root.on('dragstart resizestart', () => drag(true));
    root.on('dragstop resizestop', () => drag(false));
    for (const grid of grids) {
      grid.on('added removed change', tidySoon);
      // A block that changes group ends its trip here, with no dragstop.
      grid.on('dropped', () => drag(false));
    }

    const resize = new ResizeObserver(() => {
      element.parentElement!.style.setProperty('--unit', `${unit()}px`);
      root.cellHeight(unit() / 4);
      for (const grid of grids) grid.cellHeight(unit());
      // Only from here on: the first places are not a move to show.
      void element.offsetWidth;
      root.setAnimation(true);
    });
    resize.observe(element);
    return () => {
      clearTimeout(due);
      resize.disconnect();
      for (const grid of grids) grid.destroy(false);
      root.destroy(false);
    };
  });

  function find(id: string) {
    for (const group of items(root)) {
      const block = items(group.subGrid!).find((node) => node.id === id);
      if (block) return { grid: group.subGrid!, block };
    }
    return undefined;
  }

  export function setSize(id: string, w: number, h: number) {
    const found = find(id);
    if (!found) return;
    found.grid.update(found.block.el!, { w, h });
    tidySoon();
  }

  const ARROWS: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1]
  };

  function press(event: KeyboardEvent, id: string) {
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      return onselect(id);
    }
    const step = ARROWS[event.key];
    const found = step && find(id);
    if (!found) return;
    event.preventDefault();
    const { x, y, w, h } = areaOf(found.block);
    const [dx, dy] = step;
    const most = found.grid.getColumn();
    if (event.shiftKey) {
      const { minW = 1, minH = 1 } = found.block;
      const [nw, nh] = [w + dx, h + dy];
      if (nw < minW || nh < minH || x + nw > most) return;
      setSize(id, nw, nh);
    } else {
      found.grid.update(found.block.el!, { x: Math.min(Math.max(0, x + dx), most - w), y: Math.max(0, y + dy) });
      tidySoon();
    }
  }
</script>

<div class="edit-canvas grid-stack" bind:this={element} {@attach resizeAtOnce}>
  {#each page.groups as group (group.id)}
    {@const area = group[layout]}
    <section
      class="grid-stack-item edit-group"
      gs-id={group.id}
      gs-x={area.x}
      gs-y={area.y}
      gs-w={area.w}
      gs-h={area.h}
      aria-label={group.name}
    >
      <div class="grid-stack-item-content">
        <div class="edit-head">
          <Icon name="grip" />
          <h2>{group.name}</h2>
          <button class="round" aria-label={t('edit-item', group.name)} onclick={() => onedit(group.id)}>
            <Icon name="pencil" />
          </button>
          <button class="round" aria-label={t('add-to', group.name)} onclick={() => onadd(group.id)}>
            <Icon name="plus" />
          </button>
        </div>
        <div class="edit-blocks grid-stack" data-columns={area.w}>
          {#each group.blocks as block (block.id)}
            {@const place = block[layout]}
            {@const [minW, minH] = SIZES[shape(block)][0]!}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              class="grid-stack-item edit-block"
              class:selected={selected === block.id}
              gs-id={block.id}
              gs-x={place.x}
              gs-y={place.y}
              gs-w={place.w}
              gs-h={place.h}
              gs-min-w={Math.min(minW, place.w)}
              gs-min-h={Math.min(minH, place.h)}
              role="button"
              tabindex="0"
              aria-pressed={selected === block.id}
              aria-label={block.name}
              aria-describedby="block-hint"
              onclick={() => onselect(block.id)}
              onkeydown={(event) => event.target === event.currentTarget && press(event, block.id)}
            >
              <div class="grid-stack-item-content" inert><Block {block} {live} as="div" /></div>
            </div>
          {/each}
        </div>
      </div>
    </section>
  {/each}
</div>
<p id="block-hint" class="hidden">{t('block-hint')}</p>
