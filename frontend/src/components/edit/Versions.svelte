<script lang="ts">
  import { getVersions, SignedOut } from '../../lib/api';
  import { locale, t } from '../../lib/i18n';
  import Sheet from '../Sheet.svelte';

  interface Props {
    unsaved: boolean;
    onclose: () => void;
    onrestore: (time: number) => void;
    onsignedout: () => void;
  }
  let { unsaved, onclose, onrestore, onsignedout }: Props = $props();

  const versions = getVersions();
  versions.catch((error) => error instanceof SignedOut && onsignedout());
  const day = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' });
</script>

<Sheet title={t('versions')} {onclose}>
  {#await versions}
    <p role="status">{t('loading')}</p>
  {:then times}
    <p class="hint">
      {#if times.length === 0}{t('no-versions')}{:else}{t('versions-text')} {unsaved ? t('versions-unsaved') : ''}{/if}
    </p>
    <ul class="rows">
      {#each times as time (time)}
        <li>
          <span>{day.format(time)}</span>
          <button type="button" class="button tonal" onclick={() => onrestore(time)}>{t('restore')}</button>
        </li>
      {/each}
    </ul>
  {:catch}
    <p class="error" role="alert">{t('server-failed')}</p>
  {/await}
</Sheet>
