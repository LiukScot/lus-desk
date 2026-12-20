<script lang="ts">
  import type { Block, Group } from '../../lib/api';
  import { t } from '../../lib/i18n';
  import Logo from '../Logo.svelte';
  import Sheet from '../Sheet.svelte';

  interface Props {
    hidden: Block[];
    /** The groups of the page in front. */
    groups: Group[];
    onclose: () => void;
    onputback: (block: Block, group: Group) => void;
  }
  let { hidden, groups, onclose, onputback }: Props = $props();

  /** The block whose groups are shown. */
  let choosing = $state<string>();

  function putBack(block: Block) {
    if (groups.length === 1) onputback(block, groups[0]!);
    else choosing = choosing === block.id ? undefined : block.id;
  }
</script>

<Sheet title={t('hidden-title')} {onclose}>
  <div class="form">
    {#if hidden.length}
      <p class="hint">{t(groups.length ? 'hidden-hint' : 'no-group')}</p>
      <ul class="hidden-list">
        {#each hidden as block (block.id)}
          <li>
            <div class="hidden-row">
              <Logo {block} />
              <span class="hidden-name">{block.name}</span>
              {#if groups.length}
                <button
                  class="button tonal"
                  aria-expanded={groups.length > 1 ? choosing === block.id : undefined}
                  onclick={() => putBack(block)}>{t('put-back')}</button
                >
              {/if}
            </div>
            {#if choosing === block.id}
              <div class="hidden-groups">
                {#each groups as group (group.id)}
                  <button class="button tonal" onclick={() => onputback(block, group)}>{t('put-in', group.name)}</button>
                {/each}
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {:else}
      <p class="hint">{t('hidden-empty')}</p>
    {/if}
  </div>
</Sheet>
