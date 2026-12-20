<script lang="ts">
  import type { Group } from '../lib/api';
  import type { Live } from '../lib/live.svelte';
  import { place } from '../lib/place';
  import Block from './Block.svelte';

  let { group, live }: { group: Group; live: Live } = $props();
</script>

<section class="box group" style={place(group)} aria-labelledby="{group.id}-title">
  <h2 id="{group.id}-title"><span>{group.name}</span></h2>
  <ul>
    {#each group.blocks as block (block.id)}
      <Block {block} {live} />
    {/each}
  </ul>
</section>
