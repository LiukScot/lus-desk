<script lang="ts">
  import { t } from '../../lib/i18n';
  import { LONGEST_NAME } from '../../lib/layout';
  import { later, TYPING } from '../../lib/later';
  import Icon from '../Icon.svelte';
  import Sheet from '../Sheet.svelte';

  interface Props {
    title: string;
    name?: string;
    remove?: { text: string; run: () => void };
    beside?: DOMRect;
    onclose: () => void;
    /** With a `name`, after each pause in the typing. */
    onapply: (name: string) => void;
  }
  let { title, name = '', remove, beside, onclose, onapply }: Props = $props();

  // svelte-ignore state_referenced_locally
  let text = $state(name);
  // The form is made again for each item. It keeps the callback it was made
  // with: the last typing is sent as it closes, when the item may be gone.
  // svelte-ignore state_referenced_locally
  const send = onapply;

  const typing = later(() => text.trim() && text.trim() !== name && send(text.trim()), TYPING);
  $effect(() => typing.flush);

  function apply(event: SubmitEvent) {
    event.preventDefault();
    if (!name) return send(text.trim());
    typing.flush();
    onclose();
  }
</script>

<Sheet {title} {beside} {onclose}>
  <form class="form" onsubmit={apply}>
    <label>
      {t('name')}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" name="name" autocomplete="off" required maxlength={LONGEST_NAME} pattern=".*\S.*" autofocus bind:value={text} oninput={() => name && typing.schedule()} />
    </label>
    {#if !name}<button class="button">{t('add')}</button>{/if}
    {#if remove}
      <button type="button" class="button danger" onclick={remove.run}><Icon name="trash" />{remove.text}</button>
    {/if}
  </form>
</Sheet>
