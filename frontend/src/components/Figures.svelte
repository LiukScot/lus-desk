<script lang="ts">
  import type { Reading } from '../lib/api';
  import { figure } from '../lib/format';
  import { label, t } from '../lib/i18n';

  let { reading }: { reading: Reading | undefined } = $props();
</script>

{#if !reading}
  <p class="waiting"><span class="hidden">{t('loading')}</span></p>
{:else if 'problem' in reading}
  <p class="problem" title={t(reading.problem, reading.detail)}>{t(reading.problem, reading.detail)}</p>
{:else}
  <dl>
    {#each reading.figures as item (item.label)}
      <div>
        <dt>{label(item.label)}</dt>
        <dd>{figure(item)}</dd>
      </div>
    {/each}
  </dl>
{/if}
