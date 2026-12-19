<script lang="ts">
  import type { Block } from '../lib/api';
  import { t } from '../lib/i18n';
  import type { Live } from '../lib/live.svelte';
  import { place } from '../lib/place';
  import Figures from './Figures.svelte';
  import Logo from './Logo.svelte';
  import Network from './Network.svelte';
  import Temperature from './Temperature.svelte';

  let { block, live }: { block: Block; live: Live } = $props();

  const widget = $derived(block.widget);
  const system = $derived(widget?.type === 'temperature' || widget?.type === 'network');
  const shape = $derived(system ? 'chart' : widget || block.container ? 'service' : 'bookmark');
  const container = $derived(live.state.containers[block.id]);
</script>

<li class="box block {shape}" style={place(block)} title={shape === 'bookmark' ? block.name : undefined}>
  {#if !system}<Logo {block} />{/if}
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
      <Figures reading={live.state.readings[block.id]} />
    {/if}
  </div>
</li>
