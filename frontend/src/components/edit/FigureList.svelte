<script lang="ts">
  import { tick } from 'svelte';
  import type { Figure } from '../../lib/api';
  import { figure, ordered, shown } from '../../lib/format';
  import { label, t } from '../../lib/i18n';
  import Icon from '../Icon.svelte';

  interface Props {
    figures: Figure[];
    /** None while the usual ones are shown. */
    chosen?: string[];
    /** After each check, and at the end of each move. */
    onchange: (chosen: string[]) => void;
  }
  let { figures, chosen, onchange }: Props = $props();

  // The list is made again for each block, so the first values are the right ones.
  /* svelte-ignore state_referenced_locally */
  let order = $state(ordered(figures, chosen).map((item) => item.label));
  /* svelte-ignore state_referenced_locally */
  let on = $state(shown(figures, chosen).map((item) => item.label));
  let dragged = $state<string>();
  let list = $state<HTMLOListElement>();
  const byLabel = $derived(new Map(figures.map((item) => [item.label, item])));

  const send = () => onchange(order.filter((name) => on.includes(name)));

  function toggle(name: string) {
    on = on.includes(name) ? on.filter((other) => other !== name) : [...on, name];
    send();
  }

  function move(name: string, to: number): boolean {
    const from = order.indexOf(name);
    if (to < 0 || to >= order.length || to === from) return false;
    order.splice(from, 1);
    order.splice(to, 0, name);
    return true;
  }

  function grab(event: PointerEvent, name: string) {
    // A mouse would select the text of the rows it passes.
    event.preventDefault();
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    dragged = name;
  }

  /** The row goes after the others whose middle is above the finger. */
  function drag(event: PointerEvent) {
    if (!dragged || !list) return;
    const rows = [...list.children] as HTMLElement[];
    const above = rows.filter((row) => {
      const box = row.getBoundingClientRect();
      return row.dataset.name !== dragged && box.top + box.height / 2 < event.clientY;
    });
    move(dragged, above.length);
  }

  function drop() {
    if (!dragged) return;
    dragged = undefined;
    send();
  }

  async function key(event: KeyboardEvent, name: string) {
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (!step) return;
    event.preventDefault();
    if (!move(name, order.indexOf(name) + step)) return;
    send();
    // A row moved down is taken out and put back, which drops its focus.
    await tick();
    const row = [...(list?.children ?? [])].find((row) => (row as HTMLElement).dataset.name === name);
    row?.querySelector<HTMLElement>('.grip')?.focus();
  }
</script>

<div>
  <span class="label" id="figures-label">{t('figures')}</span>
  <ol class="figure-list" aria-labelledby="figures-label" bind:this={list}>
    {#each order as name (name)}
      {@const item = byLabel.get(name)}
      <li data-name={name} class:dragged={dragged === name}>
        <label>
          <input
            type="checkbox"
            name="figure"
            value={name}
            checked={on.includes(name)}
            disabled={on.length === 1 && on.includes(name)}
            onchange={() => toggle(name)}
          />
          <span>{label(name)}</span>
          <span class="value">{item ? figure(item) : '–'}</span>
        </label>
        <button
          type="button"
          class="grip"
          aria-label={t('move-item', label(name))}
          onpointerdown={(event) => grab(event, name)}
          onpointermove={drag}
          onpointerup={drop}
          onpointercancel={drop}
          onkeydown={(event) => key(event, name)}
        >
          <Icon name="grip" />
        </button>
      </li>
    {/each}
  </ol>
  <p class="hint">{t('figures-hint')}</p>
</div>
