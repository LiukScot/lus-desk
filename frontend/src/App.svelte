<script lang="ts">
  import { getDesk, type Desk } from './lib/api';
  import { t } from './lib/i18n';
  import { Live } from './lib/live.svelte';
  import Clock from './components/Clock.svelte';
  import Group from './components/Group.svelte';
  import PageBar from './components/PageBar.svelte';
  import Search from './components/Search.svelte';

  const live = new Live();
  let desk = $state.raw<Desk>();
  let failed = $state(false);
  let hash = $state(location.hash);

  const page = $derived(desk?.pages.find(({ id }) => `#${id}` === hash) ?? desk?.pages[0]);

  async function load() {
    failed = false;
    try {
      desk = await getDesk();
    } catch {
      failed = true;
    }
  }

  void load();
  $effect(() => live.start());
</script>

<svelte:window onhashchange={() => (hash = location.hash)} />
<svelte:head><title>{page?.name ?? "Lu's Desk"}</title></svelte:head>

<header>
  <h1>{page?.name ?? "Lu's Desk"}</h1>
  <Clock />
</header>

<main>
  {#if failed}
    <div class="notice" role="alert">
      <p>{t('desk-failed')}</p>
      <button class="button" onclick={load}>{t('retry')}</button>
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

{#if desk && page}
  <Search {desk} />
  {#if desk.pages.length > 1}<PageBar pages={desk.pages} current={page} />{/if}
{/if}
<div class="toast-area" role="status">
  {#if live.offline && !failed}<p class="toast">{t('offline')}</p>{/if}
</div>
