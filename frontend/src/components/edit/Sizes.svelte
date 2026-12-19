<script lang="ts">
  import type { Area, Block } from '../../lib/api';
  import { t } from '../../lib/i18n';
  import { shape, SIZES } from '../../lib/layout';

  interface Props {
    block: Block;
    area: Area;
    /** The width of its group. */
    columns: number;
    onchoose: (w: number, h: number) => void;
  }
  let { block, area, columns, onchoose }: Props = $props();

  const sizes = $derived(SIZES[shape(block)].filter(([w]) => w <= columns));
</script>

<div class="segments" role="group" aria-label={t('size')}>
  {#each sizes as [w, h] (`${w}x${h}`)}
    <button type="button" aria-pressed={area.w === w && area.h === h} onclick={() => onchoose(w, h)}>{w}×{h}</button>
  {/each}
</div>
