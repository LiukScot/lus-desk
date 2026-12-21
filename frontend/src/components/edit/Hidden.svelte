<script lang="ts">
  import type { Block, Group, Service } from '../../lib/api';
  import { t } from '../../lib/i18n';
  import Logo from '../Logo.svelte';
  import Sheet from '../Sheet.svelte';

  interface Props {
    hidden: Block[];
    /** The services the desk has none of: each opens its form. */
    services: Service[];
    /** The groups of the page in front. */
    groups: Group[];
    onclose: () => void;
    onputback: (block: Block, group: Group) => void;
    onconnect: (service: Service, group: Group) => void;
  }
  let { hidden, services, groups, onclose, onputback, onconnect }: Props = $props();

  interface Row {
    id: string;
    name: string;
    block: Pick<Block, 'name' | 'icon' | 'icon_light'>;
    add: (group: Group) => void;
  }
  const rows: Row[] = $derived([
    ...hidden.map((block) => ({ id: block.id, name: block.name, block, add: (group: Group) => onputback(block, group) })),
    ...services.map((service) => ({
      id: `service:${service.kind}`,
      name: service.name,
      block: { name: service.name, icon: service.icon },
      add: (group: Group) => onconnect(service, group)
    }))
  ]);

  /** The row whose groups are shown. */
  let choosing = $state<string>();

  function add(row: Row) {
    if (groups.length === 1) row.add(groups[0]!);
    else choosing = choosing === row.id ? undefined : row.id;
  }
</script>

<Sheet title={t('hidden-title')} {onclose}>
  <div class="form">
    {#if rows.length}
      <p class="hint">{t(groups.length ? 'hidden-hint' : 'no-group')}</p>
      <ul class="hidden-list">
        {#each rows as row (row.id)}
          <li>
            <div class="hidden-row">
              <Logo block={row.block} />
              <span class="hidden-name">{row.name}</span>
              {#if groups.length}
                <button
                  class="button tonal"
                  aria-expanded={groups.length > 1 ? choosing === row.id : undefined}
                  onclick={() => add(row)}>{t('put-back')}</button
                >
              {/if}
            </div>
            {#if choosing === row.id}
              <div class="hidden-groups">
                {#each groups as group (group.id)}
                  <button class="button tonal" onclick={() => row.add(group)}>{t('put-in', group.name)}</button>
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
