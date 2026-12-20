<script lang="ts">
  import type { Block } from '../lib/api';

  let { block }: { block: Pick<Block, 'name' | 'icon' | 'icon_light'> } = $props();
  /** The address that did not load: a new one is tried. */
  let broken = $state<string>();
</script>

<span class="logo" aria-hidden="true">
  {#if block.icon && block.icon !== broken}
    <picture>
      {#if block.icon_light}<source media="(prefers-color-scheme: light)" srcset={block.icon_light} />{/if}
      <img src={block.icon} alt="" onerror={() => (broken = block.icon)} />
    </picture>
  {:else}
    {block.name.slice(0, 2)}
  {/if}
</span>
