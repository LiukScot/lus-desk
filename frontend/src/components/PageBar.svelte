<script lang="ts">
  import type { Page } from '../lib/api';
  import { t } from '../lib/i18n';

  let { pages, current }: { pages: Page[]; current: Page } = $props();
</script>

<nav class="page-bar" aria-label={t('pages')}>
  {#each pages as page (page.id)}
    <a href="#{page.id}" aria-current={page === current ? 'page' : undefined}>{page.name}</a>
  {/each}
</nav>
