<script lang="ts">
  import { tick } from 'svelte';
  import { saveDesk, type Block, type Desk, type SaveProblem } from '../../lib/api';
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
    | { form: 'page' | 'new-page' | 'new-group' | 'discard' };

  // The dragging library moves the elements itself. The pages are plain data
  // it writes to, and the canvas is drawn again only when `drawn` grows.
  /* svelte-ignore state_referenced_locally */
  const pages = structuredClone(desk.pages);
  /** What the server has. */
  // svelte-ignore state_referenced_locally
  let saved = $state(JSON.stringify(sorted(pages)));
  // svelte-ignore state_referenced_locally
  let revision = desk.revision;
  let drawn = $state(0);
  let placed = $state(0);

  /* svelte-ignore state_referenced_locally */
  let current = $state(start);
  let layout = $state<Layout>(matchMedia('(max-width: 1023px)').matches ? 'phone' : 'desktop');
  let selected = $state<string>();
  let dragging = $state(false);
  let open = $state<Open>();
  let problem = $state<SaveProblem>();
  /** The password sheet, which can be closed while the session is still over. */
  let asking = $state(false);
  let saving = $state<Promise<void>>();
  let stage = $state<HTMLElement>();
  let canvas = $state<Canvas>();

  const view = $derived.by(() => {
    void [drawn, placed];
    const page = pages.find(({ id }) => id === current) ?? pages[0];
    const group = page?.groups.find(({ blocks }) => blocks.some(({ id }) => id === selected));
    const block = group?.blocks.find(({ id }) => id === selected);
    // Names apart: Svelte takes a page that is the same object as not changed.
    const tabs = pages.map(({ id, name }) => ({ id, name }));
    return { tabs, page, name: page?.name, group, block, changed: JSON.stringify(sorted(pages)) !== saved };
  });
  const page = $derived(view.page);

  /** Changes the pages and keeps the form open. */
  function update(change: () => void) {
    change();
    drawn++;
  }

  function draw(change: () => void) {
    update(change);
    open = undefined;
  }

  /** Sends what changed, one save at a time; a failed one waits for `problem`
   * to be cleared. */
  async function store() {
    if (saving || problem) return;
    const now = sorted(pages);
    const text = JSON.stringify(now);
    if (text === saved) return;
    let done = () => {};
    saving = new Promise((resolve) => (done = resolve));
    const answer = await saveDesk(revision, now);
    if (typeof answer === 'object' && 'revision' in answer) {
      revision = answer.revision;
      saved = text;
    } else {
      problem = answer;
      asking = answer === 'signed-out';
    }
    saving = undefined;
    done();
    // What changed while it was being sent.
    if (!problem) await store();
  }

  $effect(() => {
    void [drawn, placed];
    void store();
  });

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
  }

  // A form sends its last typing as it closes, when the selection or the page
  // may have changed: each form keeps the item it was opened for.
  const rename = (item: { name: string }) => (name: string) => update(() => (item.name = name));
  const changeOf = (block: Block) => (change: Change) => applyBlock(block, change);

  function applyBlock(block: Block, { name, link, icon, group: to, size, figures }: Change) {
    const home = pages.find(({ groups }) => groups.some(({ blocks }) => blocks.includes(block)));
    // Removed while its form waited for the end of the typing.
    if (!home) return;
    update(() => {
      if (icon !== block.icon) delete block.icon_light;
      Object.assign(block, { name, link, icon, figures });
      const target = home.groups.find(({ id }) => id === to);
      if (target) moveBlock(home, block.id, target);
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

  async function finish() {
    // A form that is still waiting for the end of typing sends it as it closes.
    open = undefined;
    await tick();
    // Until nothing is left to send, or a save failed.
    do await (saving ?? store());
    while (saving);
    if (view.changed) open = { form: 'discard' };
    else onclose(pages.length ? current : undefined);
  }
</script>

<svelte:window
  onbeforeunload={(event) => view.changed && event.preventDefault()}
  onkeydown={(event) => event.key === 'Escape' && !open && (selected = undefined)}
/>

<header class="edit-title">
  <h1>{view.name ?? t('edit')}</h1>
  {#if page}
    <button class="round" aria-label={t('edit-item', view.name)} onclick={() => (open = { form: 'page' })}>
      <Icon name="pencil" />
    </button>
  {/if}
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
          <button
            class="round"
            aria-label={t('edit-item', view.block.name)}
            onclick={() => (open = { form: 'block', id, beside: onScreen(id) })}
          >
            <Icon name="pencil" />
          </button>
          <button
            class="round danger"
            aria-label={t('remove-item', view.block.name)}
            onclick={() => draw(() => removeBlock(page!, id))}
          >
            <Icon name="trash" />
          </button>
        </div>
      {/if}
    </div>
    <button class="new-group" onclick={() => (open = { form: 'new-group' })}><Icon name="plus" />{t('new-group')}</button>
  {/if}
</main>

<div class="edit-bar">
  {#if problem && !asking}
    <div class="edit-problem" role="alert">
      {#if problem === 'signed-out'}
        <p>{t('signed-out')}</p>
        <button class="button" onclick={() => (asking = true)}>{t('unlock')}</button>
      {:else if problem === 'conflict'}
        <p>{t('conflict')}</p>
        <button class="button" onclick={() => onclose(start)}>{t('load-new')}</button>
      {:else}
        <p>{problem === 'failed' ? t('server-failed') : t('save-failed', problem.detail)}</p>
        <button class="button" onclick={() => (problem = undefined)}>{t('retry')}</button>
      {/if}
    </div>
  {/if}
  <p class="edit-state" role="status">
    {#if problem}<Icon name="alert" />{t('not-saved')}{:else if saving}{t('saving')}{:else}<Icon name="check" />{t('saved')}{/if}
  </p>
  <button
    class="button tonal"
    onclick={() => {
      layout = layout === 'phone' ? 'desktop' : 'phone';
      selected = undefined;
    }}>{t(layout === 'phone' ? 'show-desktop' : 'show-phone')}</button
  >
  <button class="button" onclick={finish}>{t('done')}</button>
</div>

{#if asking}
  <Login
    off={false}
    onclose={() => (asking = false)}
    onlogin={() => {
      asking = false;
      problem = undefined;
    }}
  />
{:else if open?.form === 'block' && view.block && view.group}
  {@const { block, group } = view}
  <BlockForm
    {block}
    area={block[layout]}
    reading={live.state.readings[block.id]}
    {group}
    groups={page!.groups}
    columns={(group) => group[layout].w}
    beside={open.beside}
    onclose={() => (open = undefined)}
    onapply={changeOf(block)}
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
    onapply={rename(group)}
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
    onapply={rename(page!)}
  />
{:else if open?.form === 'new-page'}
  <NameForm title={t('new-page')} onclose={() => (open = undefined)} onapply={addPage} />
{:else if open?.form === 'discard'}
  <Sheet title={t('discard-title')} onclose={() => (open = undefined)}>
    <div class="form">
      <p>{t('discard-text')}</p>
      <button class="button" onclick={() => (open = undefined)}>{t('keep-editing')}</button>
      <button class="button danger" onclick={() => onclose(start)}>{t('discard')}</button>
    </div>
  </Sheet>
{/if}
