<script lang="ts">
  import type { Page } from '../lib/api';
  import { bar } from '../lib/bar';
  import { t } from '../lib/i18n';

  let { pages, current }: { pages: Page[]; current: Page } = $props();
</script>

<nav class="page-bar" aria-label={t('pages')} {@attach bar}>
  {#each pages as page (page.id)}
    <a href="#{page.id}" aria-current={page === current ? 'page' : undefined}><span>{page.name}</span></a>
  {/each}
</nav>
