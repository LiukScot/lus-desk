<script lang="ts">
  import { restoreVersion, saveDesk, type Block, type Desk, type Group, type SaveProblem } from '../../lib/api';
  import { bar } from '../../lib/bar';
  import { t } from '../../lib/i18n';
  import {
    addBlock,
    addGroup,
    COLUMNS,
    moveBlock,
    newId,
    removeBlock,
    removeGroup,
    sorted,
    take,
    type Layout,
    type Seen
  } from '../../lib/layout';
  import type { Live } from '../../lib/live.svelte';
  import Icon from '../Icon.svelte';
  import Login from '../Login.svelte';
  import Sheet from '../Sheet.svelte';
  import BlockForm, { type Change } from './BlockForm.svelte';
  import Canvas from './Canvas.svelte';
  import NameForm from './NameForm.svelte';
  import Sizes from './Sizes.svelte';
  import Versions from './Versions.svelte';

  interface Props {
    desk: Desk;
    /** The id of the page in front. */
    start: string | undefined;
    live: Live;
    onclose: (page: string | undefined) => void;
  }
  let { desk, start, live, onclose }: Props = $props();

  type Open =
    | { form: 'block' | 'group' | 'new-block'; id: string; beside?: DOMRect }
    | { form: 'page' | 'new-page' | 'new-group' | 'versions' | 'discard' };

  // The dragging library moves the elements itself. The pages are plain data
  // it writes to, and the canvas is drawn again only when `drawn` grows.
  /* svelte-ignore state_referenced_locally */
  const pages = structuredClone(desk.pages);
  const before = JSON.stringify(sorted(pages));
  let drawn = $state(0);
  let placed = $state(0);

  /* svelte-ignore state_referenced_locally */
  let current = $state(start);
  let layout = $state<Layout>(matchMedia('(max-width: 1023px)').matches ? 'phone' : 'desktop');
  let selected = $state<string>();
  let sizing = $state(false);
  let dragging = $state(false);
  let open = $state<Open>();
  let problem = $state<SaveProblem>();
  let saving = $state(false);
  let stage = $state<HTMLElement>();
  let canvas = $state<Canvas>();
  /** What to do again after a new login. */
  let retry = () => {};

  const view = $derived.by(() => {
    void [drawn, placed];
    const page = pages.find(({ id }) => id === current) ?? pages[0];
    const group = page?.groups.find(({ blocks }) => blocks.some(({ id }) => id === selected));
    const block = group?.blocks.find(({ id }) => id === selected);
    // Names apart: Svelte takes a page that is the same object as not changed.
    const tabs = pages.map(({ id, name }) => ({ id, name }));
    return { tabs, page, name: page?.name, group, block, changed: JSON.stringify(sorted(pages)) !== before };
  });
  const page = $derived(view.page);

  function draw(change: () => void) {
    change();
    open = undefined;
    drawn++;
  }

  function place(seen: Seen[]) {
    take(page!, layout, seen);
    placed++;
  }

  const find = (id: string) => stage?.querySelector(`[gs-id="${id}"]`);
  const onScreen = (id: string) => find(id)?.getBoundingClientRect();

  /** Above the block, counted in columns from the corner of the canvas. */
  const tools = $derived.by(() => {
    const { group, block } = view;
    if (dragging || !group || !block) return undefined;
    const [outer, inner] = [group[layout], block[layout]];
    const x = outer.x + inner.x;
    const right = x + inner.w / 2 > COLUMNS[layout] / 2;
    return { right, x: right ? x + inner.w : x, y: outer.y / 4 + 0.5 + inner.y };
  });

  const idFor = (name: string) => newId(name, [...pages, ...desk.pages]);

  function choose(id: string) {
    selected = selected === id ? undefined : id;
    sizing = false;
  }

  function applyBlock(block: Block, group: Group, { name, link, icon, group: to, size }: Change) {
    draw(() => {
      if (icon !== block.icon) delete block.icon_light;
      Object.assign(block, { name, link, icon });
      const target = page!.groups.find(({ id }) => id === to);
      if (target && target !== group) moveBlock(page!, block.id, target);
    });
    // After the new canvas is on the screen: it moves the neighbours away.
    if (size) setTimeout(() => canvas?.setSize(block.id, ...size));
  }

  function addBookmark({ name, link, icon, group: to }: Change) {
    const group = page!.groups.find(({ id }) => id === to)!;
    const id = idFor(name);
    draw(() => addBlock(page!, group, { id, name, link, icon, container: false }));
    selected = id;
    setTimeout(() => find(id)?.scrollIntoView({ block: 'center' }));
  }

  function addPage(name: string) {
    const id = idFor(name);
    draw(() => pages.push({ id, name, groups: [] }));
    current = id;
  }

  function removePage() {
    draw(() => pages.splice(pages.indexOf(page!), 1));
    current = pages[0]?.id;
  }

  async function finish(request: () => Promise<SaveProblem | undefined>) {
    open = undefined;
    saving = true;
    problem = await request();
    saving = false;
    retry = () => finish(request);
    if (!problem) onclose(current);
  }

  /** The list needs the session too. */
  function askAgain() {
    open = undefined;
    problem = 'signed-out';
    retry = () => {
      problem = undefined;
      open = { form: 'versions' };
    };
  }

  const save = () =>
    view.changed ? finish(() => saveDesk(desk.revision, sorted(pages))) : onclose(desk.pages.length ? current : undefined);
  const cancel = () => (view.changed ? (open = { form: 'discard' }) : onclose(start));
</script>

<svelte:window
  onbeforeunload={(event) => view.changed && !saving && event.preventDefault()}
  onkeydown={(event) => event.key === 'Escape' && !open && (selected = undefined)}
/>

<header class="edit-title">
  <h1>{view.name ?? t('edit')}</h1>
  {#if page}
    <button class="round" aria-label={t('edit-item', view.name)} onclick={() => (open = { form: 'page' })}>
      <Icon name="pencil" />
    </button>
  {/if}
  <button class="button tonal" onclick={() => (open = { form: 'versions' })}>
    <Icon name="history" />{t('versions')}
  </button>
</header>

<nav class="page-bar" aria-label={t('pages')} {@attach bar}>
  {#each view.tabs as { id, name } (id)}
    <button
      aria-current={id === page?.id ? 'page' : undefined}
      onclick={() => {
        current = id;
        selected = undefined;
      }}><span>{name}</span></button
    >
  {/each}
  <button onclick={() => (open = { form: 'new-page' })}><Icon name="plus" />{t('new-page')}</button>
</nav>

<main>
  {#if page}
    <div class="stage {layout}" bind:this={stage}>
      {#key `${drawn} ${page.id} ${layout}`}
        <Canvas
          bind:this={canvas}
          {page}
          {layout}
          {live}
          {selected}
          onplaced={place}
          ondragging={(on) => (dragging = on)}
          onselect={choose}
          onedit={(id) => (open = { form: 'group', id, beside: onScreen(id) })}
          onadd={(id) => (open = { form: 'new-block', id, beside: onScreen(id) })}
        />
      {/key}
      {#if tools && view.block && view.group}
        {@const id = view.block.id}
        <div class="tools" class:right={tools.right} style:--x={tools.x} style:--y={tools.y}>
          {#if sizing}
            <Sizes
              block={view.block}
              area={view.block[layout]}
              columns={view.group[layout].w}
              onchoose={(w, h) => {
                sizing = false;
                canvas?.setSize(id, w, h);
              }}
            />
          {:else}
            <button
              class="round"
              aria-label={t('edit-item', view.block.name)}
              onclick={() => (open = { form: 'block', id, beside: onScreen(id) })}
            >
              <Icon name="pencil" />
            </button>
            <button class="round" aria-label={t('size-item', view.block.name)} onclick={() => (sizing = true)}>
              <Icon name="size" />
            </button>
            <button
              class="round danger"
              aria-label={t('remove-item', view.block.name)}
              onclick={() => draw(() => removeBlock(page!, id))}
            >
              <Icon name="trash" />
            </button>
          {/if}
        </div>
      {/if}
    </div>
    <button class="new-group" onclick={() => (open = { form: 'new-group' })}><Icon name="plus" />{t('new-group')}</button>
  {/if}
</main>

<div class="edit-bar">
  {#if problem && problem !== 'signed-out'}
    <div class="edit-problem" role="alert">
      {#if problem === 'conflict'}
        <p>{t('conflict')}</p>
        <button class="button" onclick={() => onclose(start)}>{t('load-new')}</button>
      {:else}
        <p>{problem === 'failed' ? t('server-failed') : t('save-failed', problem.detail)}</p>
      {/if}
    </div>
  {/if}
  <button class="button tonal" onclick={cancel}>{t('cancel')}</button>
  <button
    class="button tonal"
    onclick={() => {
      layout = layout === 'phone' ? 'desktop' : 'phone';
      selected = undefined;
    }}>{t(layout === 'phone' ? 'show-desktop' : 'show-phone')}</button
  >
  <button class="button" disabled={saving} onclick={save}>{t(saving ? 'saving' : 'save')}</button>
</div>

{#if problem === 'signed-out'}
  <Login off={false} onclose={() => (problem = undefined)} onlogin={() => retry()} />
{:else if open?.form === 'block' && view.block && view.group}
  {@const { block, group } = view}
  <BlockForm
    {block}
    area={block[layout]}
    {group}
    groups={page!.groups}
    columns={(group) => group[layout].w}
    beside={open.beside}
    onclose={() => (open = undefined)}
    onapply={(change) => applyBlock(block, group, change)}
    onremove={() => draw(() => removeBlock(page!, block.id))}
  />
{:else if open?.form === 'new-block'}
  {@const id = open.id}
  <BlockForm
    group={page!.groups.find((group) => group.id === id)!}
    groups={page!.groups}
    columns={(group) => group[layout].w}
    beside={open.beside}
    onclose={() => (open = undefined)}
    onapply={addBookmark}
  />
{:else if open?.form === 'group'}
  {@const group = page!.groups.find(({ id }) => open?.form === 'group' && id === open.id)!}
  <NameForm
    title={group.name}
    name={group.name}
    beside={open.beside}
    remove={{ text: t('remove-group'), run: () => draw(() => removeGroup(page!, group.id)) }}
    onclose={() => (open = undefined)}
    onapply={(name) => draw(() => (group.name = name))}
  />
{:else if open?.form === 'new-group'}
  <NameForm
    title={t('new-group')}
    onclose={() => (open = undefined)}
    onapply={(name) => draw(() => addGroup(page!, idFor(name), name))}
  />
{:else if open?.form === 'page'}
  <NameForm
    title={page!.name}
    name={page!.name}
    remove={pages.length > 1 ? { text: t('remove-page'), run: removePage } : undefined}
    onclose={() => (open = undefined)}
    onapply={(name) => draw(() => (page!.name = name))}
  />
{:else if open?.form === 'new-page'}
  <NameForm title={t('new-page')} onclose={() => (open = undefined)} onapply={addPage} />
{:else if open?.form === 'versions'}
  <Versions
    unsaved={view.changed}
    onclose={() => (open = undefined)}
    onsignedout={askAgain}
    onrestore={(time) => finish(() => restoreVersion(desk.revision, time))}
  />
{:else if open?.form === 'discard'}
  <Sheet title={t('discard-title')} onclose={() => (open = undefined)}>
    <div class="form">
      <p>{t('discard-text')}</p>
      <button class="button" onclick={() => (open = undefined)}>{t('keep-editing')}</button>
      <button class="button danger" onclick={() => onclose(start)}>{t('discard')}</button>
    </div>
  </Sheet>
{/if}
