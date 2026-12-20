<script lang="ts">
  import type { Block } from '../lib/api';
  import { t } from '../lib/i18n';
  import { shape as shapeOf } from '../lib/layout';
  import type { Live } from '../lib/live.svelte';
  import { place } from '../lib/place';
  import Figures, { type Turn } from './Figures.svelte';
  import Logo from './Logo.svelte';
  import Network from './Network.svelte';
  import Temperature from './Temperature.svelte';

  /** The list that holds the blocks wants `li`; the edit mode has its own. */
  let { block, live, as = 'li' }: { block: Block; live: Live; as?: 'li' | 'div' } = $props();

  const widget = $derived(block.widget);
  const shape = $derived(shapeOf(block));
  const container = $derived(live.state.containers[block.id]);
  let turn = $state<Turn>();
</script>

<svelte:element
  this={as}
  class="box block {shape}"
  style={place(block)}
  style:--figure-pages={turn?.pages}
  title={shape === 'bookmark' ? block.name : undefined}
>
  {#if shape !== 'chart'}<Logo {block} />{/if}
  <div class="text">
    <div class="name">
      {#if block.link}
        <a href={block.link} target="_blank" rel="noreferrer">{block.name}</a>
      {:else}
        <span>{block.name}</span>
      {/if}
      {#if container}
        <span class="dot {container}" title={t(`container-${container}`)}>
          <span class="hidden">{t(`container-${container}`)}</span>
        </span>
      {/if}
    </div>
    {#if widget?.type === 'temperature'}
      <Temperature sensors={widget.sensors} history={live.history} />
    {:else if widget?.type === 'network'}
      <Network id={block.id} interface={widget.interface} unit={widget.unit} history={live.history} />
    {:else if widget}
      <Figures reading={live.state.readings[block.id]} id={block.id} chosen={block.figures} bind:turn />
    {/if}
  </div>
  {#if turn}
    <button class="figure-pages" aria-label={t('more-figures', `${turn.at + 1}/${turn.pages}`)} onclick={turn.next}>
      {#each { length: turn.pages }, index (index)}<span class:on={index === turn.at}></span>{/each}
    </button>
  {/if}
</svelte:element>
