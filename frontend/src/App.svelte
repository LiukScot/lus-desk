<script lang="ts">
  import { getDesk, type Desk } from './lib/api';
  import { t } from './lib/i18n';
  import { Live } from './lib/live.svelte';
  import Clock from './components/Clock.svelte';
  import Group from './components/Group.svelte';
  import Icon from './components/Icon.svelte';
  import Login from './components/Login.svelte';
  import PageBar from './components/PageBar.svelte';
  import Search from './components/Search.svelte';

  const live = new Live();
  let desk = $state.raw<Desk>();
  let failed = $state(false);
  let hash = $state(location.hash);
  let mode = $state<'view' | 'login' | 'edit'>('view');
  let loading = false;

  const page = $derived(desk?.pages.find(({ id }) => `#${id}` === hash) ?? desk?.pages[0]);

  async function load(gallery = false) {
    failed = false;
    loading = true;
    try {
      desk = await getDesk(gallery);
    } catch {
      failed = !desk;
    }
    loading = false;
  }

  /** Only who edits downloads this part. */
  const editor = () => import('./components/edit/Editor.svelte');

  async function edit() {
    // The session may have ended since the page was opened.
    await load(true);
    mode = desk?.editing === 'open' ? 'edit' : 'login';
  }

  async function leave(id: string | undefined) {
    await load();
    if (id && id !== page?.id) location.hash = id;
    mode = 'view';
  }

  void load();
  $effect(() => live.start());
  $effect(() => {
    const { revision } = live.state;
    // After a failed try, the next update tries again.
    if (mode !== 'view' || !desk || !revision || revision === desk.revision || loading) return;
    void load();
  });
</script>

<svelte:window onhashchange={() => (hash = location.hash)} />
<svelte:head><title>{desk?.server || "Lu's Desk"}</title></svelte:head>

{#if mode === 'edit' && desk}
  {#await editor()}
    <p role="status">{t('loading')}</p>
  {:then { default: Editor }}
    <Editor {desk} start={page?.id} {live} onclose={leave} />
  {:catch}
    <div class="notice" role="alert">
      <p>{t('server-failed')}</p>
      <button class="button" onclick={() => location.reload()}>{t('retry')}</button>
    </div>
  {/await}
{:else}
  <header>
    <h1>{page?.name ?? "Lu's Desk"}</h1>
    <Clock />
  </header>

  <main>
    {#if failed}
      <div class="notice" role="alert">
        <p>{t('desk-failed')}</p>
        <button class="button" onclick={() => load()}>{t('retry')}</button>
      </div>
    {:else if desk && !page}
      <div class="notice"><p>{t('empty')}</p></div>
    {:else if page}
      {#key page.id}
        <div class="canvas">
          {#each page.groups as group (group.id)}
            <Group {group} {live} />
          {/each}
        </div>
      {/key}
    {:else}
      <p class="hidden" role="status">{t('loading')}</p>
    {/if}
  </main>

  {#if desk}
    {#if page}<Search {desk} />{/if}
    {#if page && desk.pages.length > 1}<PageBar pages={desk.pages} current={page} />{/if}
    <button class="corner" aria-label={t('edit')} title={t('edit')} onclick={edit}><Icon name="pencil" /></button>
  {/if}
  {#if mode === 'login' && desk}
    <Login off={desk.editing === 'off'} onclose={() => mode === 'login' && (mode = 'view')} onlogin={edit} />
  {/if}
{/if}
<div class="toast-area" role="status">
  {#if live.offline && !failed}<p class="toast">{t('offline')}</p>{/if}
</div>
