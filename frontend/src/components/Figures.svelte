<script lang="ts" module>
  /** The pages of figures, when they do not fit in one. */
  export interface Turn {
    at: number;
    pages: number;
    next: () => void;
  }
</script>

<script lang="ts">
  import type { Reading } from '../lib/api';
  import { figure, shown } from '../lib/format';
  import { label, t } from '../lib/i18n';
  import Icon from './Icon.svelte';
  import { recall, remember } from '../lib/storage';

  interface Props {
    reading: Reading | undefined;
    /** The block's, to remember its page on this device. */
    id: string;
    chosen?: string[];
    /** For the block, which shows the dots beside its name. */
    turn?: Turn;
  }
  let { reading, id, chosen, turn = $bindable() }: Props = $props();

  const items = $derived(reading && 'figures' in reading ? shown(reading.figures, chosen) : []);
  const saved = $derived(`figures-page-${id}`);
  // svelte-ignore state_referenced_locally
  let page = $state(Number(recall(saved)) || 0);
  let pages = $state(1);
  let list = $state<HTMLElement>();
  const at = $derived(Math.min(page, pages - 1));

  // The list shows whole lines: a page is as high as the list.
  $effect(() => {
    if (!list) return;
    const element = list;
    void items.map(figure).join();
    const measure = () => {
      const height = element.clientHeight;
      pages = height ? Math.max(1, Math.ceil((element.scrollHeight - 1) / height)) : 1;
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  });

  $effect(() => {
    if (list) list.scrollTop = at * list.clientHeight;
  });

  function next() {
    page = (at + 1) % pages;
    remember(saved, String(page));
  }

  $effect(() => {
    turn = pages > 1 && items.length ? { at, pages, next } : undefined;
  });
</script>

{#if !reading}
  <p class="waiting"><span class="hidden">{t('loading')}</span></p>
{:else if 'problem' in reading}
  <p class="problem" title={t(reading.problem, reading.detail)}>{t(reading.problem, reading.detail)}</p>
{:else}
  <dl bind:this={list}>
    {#each items as item (item.label)}
      <div>
        <dt>{label(item.label)}</dt>
        <dd class:alert={item.alert}>{#if item.alert}<Icon name="alert" />{/if}{figure(item)}</dd>
      </div>
    {/each}
  </dl>
{/if}
