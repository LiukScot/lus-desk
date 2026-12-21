<script lang="ts">
  import { tick } from 'svelte';
  import {
    connect,
    getConnection,
    saveDesk,
    SignedOut,
    type Block,
    type Connect,
    type Connection,
    type Desk,
    type Group,
    type SaveProblem,
    type Service
  } from '../../lib/api';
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
  import Hidden from './Hidden.svelte';
  import NameForm from './NameForm.svelte';
  import ServiceForm, { type Values } from './ServiceForm.svelte';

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
    | { form: 'page' | 'new-page' | 'new-group' | 'discard' | 'hidden' }
    | { form: 'service'; service: Service; group: string }
    | { form: 'connection'; block: Block; connection: Connection; beside?: DOMRect };

  // The dragging library moves the elements itself. The pages are plain data
  // it writes to, and the canvas is drawn again only when `drawn` grows.
  /* svelte-ignore state_referenced_locally */
  const pages = structuredClone(desk.pages);
  /* svelte-ignore state_referenced_locally */
  const hidden = structuredClone(desk.hidden);
  /** The services the desk has none of. */
  /* svelte-ignore state_referenced_locally */
  const services = $state(desk.services ?? []);
  const snapshot = () => JSON.stringify({ pages: sorted(pages), hidden });
  /** What the server has. */
  // svelte-ignore state_referenced_locally
  let saved = $state(snapshot());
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

  const view = $derived.by(() => {
    void [drawn, placed];
    const page = pages.find(({ id }) => id === current) ?? pages[0];
    const group = page?.groups.find(({ blocks }) => blocks.some(({ id }) => id === selected));
    const block = group?.blocks.find(({ id }) => id === selected);
    // Names apart: Svelte takes a page that is the same object as not changed.
    const tabs = pages.map(({ id, name }) => ({ id, name }));
    return { tabs, page, name: page?.name, group, block, hidden: hidden.length, changed: snapshot() !== saved };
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
    const text = snapshot();
    if (text === saved) return;
    let done = () => {};
    saving = new Promise((resolve) => (done = resolve));
    const answer = await saveDesk(revision, sorted(pages), hidden);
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

  const idFor = (name: string) => newId(name, [...pages, ...desk.pages], [...hidden, ...desk.hidden]);

  /** Nothing is deleted: what leaves the pages waits among the hidden blocks. */
  function hide(blocks: Block[], remove: () => void) {
    draw(() => {
      hidden.unshift(...blocks);
      remove();
    });
  }

  function putBack(block: Block, group: Group) {
    draw(() => {
      hidden.splice(hidden.indexOf(block), 1);
      addBlock(page!, group, block);
    });
    selected = block.id;
    setTimeout(() => find(block.id)?.scrollIntoView({ block: 'center' }));
  }

  function choose(id: string) {
    selected = selected === id ? undefined : id;
  }

  // A form sends its last typing as it closes, when the selection or the page
  // may have changed: each form keeps the item it was opened for.
  const rename = (item: { name: string }) => (name: string) => update(() => (item.name = name));
  const changeOf = (block: Block) => (change: Change) => applyBlock(block, change);

  function applyBlock(block: Block, { name, link, icon, group: to, figures }: Change) {
    // Hidden while its form waited for the end of the typing: it has no home.
    const home = pages.find(({ groups }) => groups.some(({ blocks }) => blocks.includes(block)));
    update(() => {
      if (icon !== block.icon) delete block.icon_light;
      Object.assign(block, { name, link, icon, figures });
      const target = home?.groups.find(({ id }) => id === to);
      if (home && target) moveBlock(home, block.id, target);
    });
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
    const gone = page!;
    hide(
      gone.groups.flatMap(({ blocks }) => blocks),
      () => pages.splice(pages.indexOf(gone), 1)
    );
    current = pages[0]?.id;
  }

  /** Sends a service's settings once the saves in flight are done, since they
   * change the revision. Answers the problem to show in its form. */
  async function linked(body: Omit<Connect, 'revision'>): Promise<Block | string> {
    while (saving) await saving;
    const answer = await connect({ revision, ...body });
    if (typeof answer === 'object' && 'revision' in answer) {
      revision = answer.revision;
      return answer.block;
    }
    if (answer === 'signed-out') asking = true;
    if (answer === 'conflict') problem = answer;
    return typeof answer === 'object' ? t('save-failed', answer.detail) : t(answer === 'failed' ? 'server-failed' : answer);
  }

  async function addService(service: Service, to: string, values: Values) {
    const block = await linked({ id: idFor(service.name), kind: service.kind, ...values });
    if (typeof block === 'string') return block;
    services.splice(services.indexOf(service), 1);
    hidden.push(block);
    putBack(block, page!.groups.find(({ id }) => id === to)!);
  }

  async function changeService(block: Block, kind: string, values: Values) {
    const changed = await linked({ id: block.id, kind, ...values });
    if (typeof changed === 'string') return changed;
    open = undefined;
  }

  /** Bookmarks and the widgets with nothing private have no such form. */
  const connected = (block: Block) =>
    block.widget && !['temperature', 'network', 'host', 'json'].includes(block.widget.type);

  /** Answers the problem to show in the block's form. */
  async function openConnection(block: Block, beside?: DOMRect): Promise<string | undefined> {
    try {
      const connection = await getConnection(block.id);
      if (!connection) return t('connection-none');
      open = { form: 'connection', block, connection, beside };
    } catch (error) {
      if (error instanceof SignedOut) asking = true;
      else return t('server-failed');
    }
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
            onclick={() => hide([view.block!], () => removeBlock(page!, id))}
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
    {#if problem || saving}<Icon name={problem ? 'alert' : 'dots'} />{/if}<span
      >{t(problem ? 'not-saved' : saving ? 'saving' : 'saved')}</span
    >
  </p>
  <button class="button tonal" onclick={() => (open = { form: 'hidden' })}
    >{t('hidden', String(view.hidden + services.length))}</button
  >
  <button
    class="button tonal"
    onclick={() => {
      layout = layout === 'phone' ? 'desktop' : 'phone';
      selected = undefined;
    }}>{t(layout === 'phone' ? 'show-desktop' : 'show-phone')}</button
  >
  <button class="button done" aria-label={t('done')} onclick={finish}><Icon name="check" /></button>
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
    reading={live.state.readings[block.id]}
    {group}
    groups={page!.groups}
    beside={open.beside}
    onclose={() => (open = undefined)}
    onapply={changeOf(block)}
    onremove={() => hide([block], () => removeBlock(page!, block.id))}
    onconnection={connected(block) ? () => openConnection(block, open?.form === 'block' ? open.beside : undefined) : undefined}
  />
{:else if open?.form === 'new-block'}
  {@const id = open.id}
  <BlockForm
    group={page!.groups.find((group) => group.id === id)!}
    groups={page!.groups}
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
    remove={{ text: t('remove-group'), run: () => hide(group.blocks, () => removeGroup(page!, group.id)) }}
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
{:else if open?.form === 'hidden'}
  <Hidden
    {hidden}
    {services}
    groups={page?.groups ?? []}
    onclose={() => (open = undefined)}
    onputback={putBack}
    onconnect={(service, group) => (open = { form: 'service', service, group: group.id })}
  />
{:else if open?.form === 'service'}
  {@const { service, group } = open}
  <ServiceForm {service} onclose={() => (open = undefined)} onsubmit={(values) => addService(service, group, values)} />
{:else if open?.form === 'connection'}
  {@const { block, connection, beside } = open}
  <ServiceForm
    service={{ ...connection, name: block.name, icon: block.icon ?? '' }}
    saved
    {beside}
    onclose={() => (open = undefined)}
    onsubmit={(values) => changeService(block, connection.kind, values)}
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
