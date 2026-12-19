<script lang="ts">
  import type { Snippet } from 'svelte';
  import { t } from '../lib/i18n';
  import { closeOutside } from '../lib/outside';
  import Icon from './Icon.svelte';

  interface Props {
    title: string;
    onclose: () => void;
    children: Snippet;
    /** What it is about: on a wide screen it opens beside it. */
    beside?: DOMRect;
  }
  let { title, onclose, children, beside }: Props = $props();

  const MARGIN = 16;
  let dialog: HTMLDialogElement;
  let left = $state<number>();
  let top = $state<number>();

  $effect(() => {
    dialog.showModal();
    if (beside) {
      const { width, height } = dialog.getBoundingClientRect();
      const right = beside.right + MARGIN;
      const fits = right + width + MARGIN <= innerWidth;
      left = Math.max(MARGIN, fits ? right : beside.left - width - MARGIN);
      top = Math.max(MARGIN, Math.min(beside.top, innerHeight - height - MARGIN));
    }
  });
</script>

<dialog
  bind:this={dialog}
  class="sheet"
  class:beside={left !== undefined}
  style:--left="{left}px"
  style:--top="{top}px"
  aria-labelledby="sheet-title"
  {onclose}
  {@attach closeOutside}
>
  <div class="sheet-body">
    <div class="sheet-head">
      <h2 id="sheet-title">{title}</h2>
      <button type="button" class="round" aria-label={t('close')} onclick={() => dialog.close()}>
        <Icon name="close" />
      </button>
    </div>
    {@render children()}
  </div>
</dialog>
