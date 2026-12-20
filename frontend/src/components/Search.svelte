<script lang="ts">
  import type { Desk } from '../lib/api';
  import { t } from '../lib/i18n';
  import { closeOutside } from '../lib/outside';
  import Logo from './Logo.svelte';

  let { desk }: { desk: Desk } = $props();

  let dialog: HTMLDialogElement;
  let text = $state('');
  let active = $state(0);

  const links = $derived(
    desk.pages.flatMap((page) => page.groups.flatMap((group) => group.blocks)).filter((block) => block.link)
  );
  const found = $derived.by(() => {
    const query = text.trim().toLowerCase();
    if (!query) return [];
    const matches = links.filter((block) => block.name.toLowerCase().includes(query));
    const starts = (name: string) => Number(name.toLowerCase().startsWith(query));
    return matches.sort((a, b) => starts(b.name) - starts(a.name)).slice(0, 6);
  });

  /** Typing anywhere on the page opens the search with that letter. */
  function type(event: KeyboardEvent) {
    const shortcut = event.ctrlKey || event.metaKey || event.altKey || event.isComposing;
    const control = (event.target as Element | null)?.closest?.('input, textarea, select');
    if (dialog.open || shortcut || control || event.key.length !== 1 || event.key === ' ') return;
    event.preventDefault();
    text = event.key;
    active = 0;
    dialog.showModal();
  }

  function move(event: KeyboardEvent) {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step && found.length > 0) {
      event.preventDefault();
      active = (active + step + found.length) % found.length;
    }
  }

  function open(event: SubmitEvent) {
    event.preventDefault();
    const link = found[active]?.link;
    if (!link) return;
    window.open(link, '_blank', 'noreferrer');
    dialog.close();
  }
</script>

<svelte:window onkeydown={type} />

<dialog bind:this={dialog} class="search" aria-label={t('search')} {@attach closeOutside}>
  <form onsubmit={open}>
    <!-- svelte-ignore a11y_autofocus -->
    <input
      type="text"
      autofocus
      autocomplete="off"
      bind:value={text}
      oninput={() => (active = 0)}
      onkeydown={move}
      aria-label={t('search')}
      placeholder={t('search')}
    />
    {#if text.trim()}
      <ul>
        {#each found as block, i (block.id)}
          <li class:active={i === active}>
            <a href={block.link} target="_blank" rel="noreferrer" onclick={() => dialog.close()}>
              <Logo {block} /><span>{block.name}</span>
            </a>
          </li>
        {:else}
          <li class="none">{t('no-results')}</li>
        {/each}
      </ul>
    {/if}
  </form>
</dialog>
