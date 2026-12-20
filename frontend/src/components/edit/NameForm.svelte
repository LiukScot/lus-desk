<script lang="ts">
  import { t } from '../../lib/i18n';
  import { LONGEST_NAME } from '../../lib/layout';
  import Icon from '../Icon.svelte';
  import Sheet from '../Sheet.svelte';

  interface Props {
    title: string;
    name?: string;
    remove?: { text: string; run: () => void };
    beside?: DOMRect;
    onclose: () => void;
    onapply: (name: string) => void;
  }
  let { title, name = '', remove, beside, onclose, onapply }: Props = $props();

  // svelte-ignore state_referenced_locally
  let text = $state(name);

  function apply(event: SubmitEvent) {
    event.preventDefault();
    onapply(text.trim());
  }
</script>

<Sheet {title} {beside} {onclose}>
  <form class="form" onsubmit={apply}>
    <label>
      {t('name')}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" name="name" autocomplete="off" required maxlength={LONGEST_NAME} pattern=".*\S.*" autofocus bind:value={text} />
    </label>
    <button class="button">{name ? t('apply') : t('add')}</button>
    {#if remove}
      <button type="button" class="button danger" onclick={remove.run}><Icon name="trash" />{remove.text}</button>
    {/if}
  </form>
</Sheet>
