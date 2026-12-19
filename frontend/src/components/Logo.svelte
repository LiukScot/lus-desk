<script lang="ts">
  import type { Block } from '../lib/api';

  let { block }: { block: Block } = $props();
  let broken = $state(false);
</script>

<span class="logo" aria-hidden="true">
  {#if block.icon && !broken}
    <picture>
      {#if block.icon_light}<source media="(prefers-color-scheme: light)" srcset={block.icon_light} />{/if}
      <img src={block.icon} alt="" onerror={() => (broken = true)} />
    </picture>
  {:else}
    {block.name.slice(0, 2)}
  {/if}
</span>
