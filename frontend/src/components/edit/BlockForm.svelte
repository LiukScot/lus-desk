<script lang="ts">
  import { propose, type Area, type Block, type Group } from '../../lib/api';
  import { t } from '../../lib/i18n';
  import Icon from '../Icon.svelte';
  import Logo from '../Logo.svelte';
  import Sheet from '../Sheet.svelte';
  import { LONGEST_NAME, shape } from '../../lib/layout';
  import Sizes from './Sizes.svelte';

  export interface Change {
    name: string;
    link?: string;
    icon?: string;
    group: string;
    size?: [w: number, h: number];
  }
  interface Props {
    /** None for a new bookmark. */
    block?: Block;
    area?: Area;
    group: Group;
    groups: Group[];
    /** The columns of a group in the layout shown. */
    columns: (group: Group) => number;
    beside?: DOMRect;
    onclose: () => void;
    onapply: (change: Change) => void;
    onremove?: () => void;
  }
  let { block, area, group, groups, columns, beside, onclose, onapply, onremove }: Props = $props();

  // The form is made again for each block, so the first values are the right ones.
  /* svelte-ignore state_referenced_locally */
  let name = $state(block?.name ?? '');
  /* svelte-ignore state_referenced_locally */
  let link = $state(block?.link ?? '');
  /* svelte-ignore state_referenced_locally */
  let icon = $state(block?.icon ?? '');
  /* svelte-ignore state_referenced_locally */
  let chosen = $state(group.id);
  /* svelte-ignore state_referenced_locally */
  let size = $state(area);
  let wrong = $state(false);
  let wrongLogo = $state(false);
  let search = $state<'running' | 'empty'>();
  let asked = '';
  /** What the last link proposed: another link may replace it. */
  let proposed = { name: '', icon: '' };

  const bookmark = $derived(!block || shape(block) === 'bookmark');
  const target = $derived(groups.find(({ id }) => id === chosen) ?? group);

  function address(text: string): string | undefined {
    const full = /^[a-z][a-z0-9+.-]*:\/\//i.test(text) ? text : `http://${text}`;
    if (!/^https?:/i.test(full) || !URL.canParse(full)) return undefined;
    const url = new URL(full);
    // Chrome takes a space in the name of the host, and the server does not.
    return url.hostname.includes('%') ? undefined : url.href;
  }

  /** Fills in only what nobody wrote. */
  async function lookUp() {
    const url = address(link.trim());
    wrong = link.trim() !== '' && !url;
    const written = name && name !== proposed.name && icon && icon !== proposed.icon;
    if (!url || url === asked || written) return;
    asked = url;
    search = 'running';
    const found = await propose(url);
    // The length of the field stops only who writes in it. The server refuses
    // the half of an emoji that the cut may leave.
    const title = found.name?.slice(0, LONGEST_NAME).replace(/[\uD800-\uDBFF]$/, '').trim() ?? '';
    if (asked !== url) return;
    search = found.name || found.icon ? undefined : 'empty';
    // It may answer the next time.
    if (search === 'empty') asked = '';
    if (!name || name === proposed.name) name = title;
    if (!icon || icon === proposed.icon) icon = found.icon ?? '';
    proposed = { name: title, icon: found.icon ?? '' };
  }

  function apply(event: SubmitEvent) {
    event.preventDefault();
    const url = link.trim() ? address(link.trim()) : undefined;
    wrong = link.trim() !== '' && !url;
    const logo = icon.trim() ? address(icon.trim()) : undefined;
    wrongLogo = icon.trim() !== '' && !logo;
    if (wrong || wrongLogo) return;
    const resized = size && area && (size.w !== area.w || size.h !== area.h);
    onapply({ name: name.trim(), link: url, icon: logo, group: chosen, size: resized ? [size!.w, size!.h] : undefined });
  }
</script>

<Sheet title={block?.name ?? t('new-bookmark')} {beside} {onclose}>
  <form class="form" onsubmit={apply}>
    <label>
      {t('link')}
      <!-- svelte-ignore a11y_autofocus -->
      <input
        class="field"
        name="link"
        inputmode="url"
        autocapitalize="none"
        autocomplete="off"
        spellcheck="false"
        placeholder="http://192.168.1.1"
        required={bookmark}
        autofocus={!block}
        bind:value={link}
        aria-invalid={wrong}
        aria-describedby="link-note"
        onchange={lookUp}
        onpaste={() => setTimeout(lookUp)}
      />
    </label>
    <p id="link-note" class={wrong ? 'error' : 'hint'} role="status">
      {#if wrong}{t('wrong-link')}{:else if search === 'running'}{t('proposing')}{:else if search === 'empty'}{t(
          'nothing-proposed'
        )}{/if}
    </p>
    <label>
      {t('name')}
      <input class="field" name="name" autocomplete="off" required maxlength={LONGEST_NAME} pattern=".*\S.*" bind:value={name} />
    </label>
    <label>
      {t('logo-address')}
      <span class="with-logo">
        <Logo block={{ name: name || '?', icon: address(icon.trim()) }} />
        <input
          class="field"
          name="logo"
          inputmode="url"
          autocapitalize="none"
          autocomplete="off"
          spellcheck="false"
          bind:value={icon}
          aria-invalid={wrongLogo}
          aria-describedby="logo-note"
          onchange={() => (wrongLogo = false)}
        />
      </span>
    </label>
    <p id="logo-note" class={wrongLogo ? 'error' : 'hint'} role="status">{t(wrongLogo ? 'wrong-link' : 'logo-hint')}</p>
    {#if block && size}
      <div>
        <span class="label">{t('size')}</span>
        <Sizes {block} area={size} columns={columns(target)} onchoose={(w, h) => (size = { ...size!, w, h })} />
      </div>
    {/if}
    {#if groups.length > 1}
      <label>
        {t('group')}
        <select class="field" name="group" bind:value={chosen}>
          {#each groups as { id, name } (id)}<option value={id}>{name}</option>{/each}
        </select>
      </label>
    {/if}
    <button class="button">{block ? t('apply') : t('add')}</button>
    {#if onremove}
      <button type="button" class="button danger" onclick={onremove}><Icon name="trash" />{t('remove-block')}</button>
    {/if}
  </form>
</Sheet>
