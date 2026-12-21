<script lang="ts">
  import { propose, type Block, type Group, type Reading } from '../../lib/api';
  import { t } from '../../lib/i18n';
  import Icon from '../Icon.svelte';
  import Logo from '../Logo.svelte';
  import Sheet from '../Sheet.svelte';
  import { LONGEST_NAME, shape } from '../../lib/layout';
  import { later, TYPING } from '../../lib/later';
  import FigureList from './FigureList.svelte';

  export interface Change {
    name: string;
    link?: string;
    icon?: string;
    group: string;
    figures?: string[];
  }
  interface Props {
    /** None for a new bookmark. */
    block?: Block;
    /** What the block's service last answered. */
    reading?: Reading;
    group: Group;
    groups: Group[];
    beside?: DOMRect;
    onclose: () => void;
    /** For a block, after each change, and after each pause in the typing. */
    onapply: (change: Change) => void;
    onremove?: () => void;
    /** Opens the form of the service's address and keys, or answers why not. */
    onconnection?: () => Promise<string | undefined>;
  }
  let { block, reading, group, groups, beside, onclose, onapply, onremove, onconnection }: Props = $props();
  /** Why the form of the address and keys did not open. */
  let unreachable = $state<string>();

  // The form is made again for each block, so the first values are the right ones.
  // It keeps the block and the callback it was made with: the last typing is
  // sent as it closes, when the block may be gone.
  /* svelte-ignore state_referenced_locally */
  const [mine, send] = [block, onapply];
  /* svelte-ignore state_referenced_locally */
  let name = $state(block?.name ?? '');
  /* svelte-ignore state_referenced_locally */
  let link = $state(block?.link ?? '');
  /* svelte-ignore state_referenced_locally */
  let icon = $state(block?.icon ?? '');
  /* svelte-ignore state_referenced_locally */
  let chosen = $state(group.id);
  /* svelte-ignore state_referenced_locally */
  let figures = $state(block?.figures);
  const offered = $derived(reading && 'figures' in reading ? reading.figures : []);
  let wrong = $state(false);
  let wrongLogo = $state(false);
  let search = $state<'running' | 'empty'>();
  let asked = '';
  /** What the last link proposed: another link may replace it. */
  let proposed = { name: '', icon: '' };

  const bookmark = !mine || shape(mine) === 'bookmark';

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
    soon();
  }

  /** None while a field is wrong or empty. */
  function change(): Change | undefined {
    const url = link.trim() ? address(link.trim()) : undefined;
    wrong = link.trim() !== '' && !url;
    const logo = icon.trim() ? address(icon.trim()) : undefined;
    wrongLogo = icon.trim() !== '' && !logo;
    if (wrong || wrongLogo || !name.trim() || (bookmark && !url)) return undefined;
    return { name: name.trim(), link: url, icon: logo, group: chosen, figures };
  }

  const typing = later(() => {
    const next = change();
    if (!next) return;
    const home = mine && groups.find(({ blocks }) => blocks.includes(mine));
    const same =
      mine &&
      next.name === mine.name &&
      next.link === mine.link &&
      next.icon === mine.icon &&
      String(next.figures) === String(mine.figures) &&
      next.group === home?.id;
    if (!same) send(next);
  }, TYPING);
  $effect(() => typing.flush);
  const soon = () => mine && typing.schedule();
  function now() {
    soon();
    typing.flush();
  }

  function apply(event: SubmitEvent) {
    event.preventDefault();
    if (mine) {
      if (!change()) return;
      typing.flush();
      return onclose();
    }
    const next = change();
    if (next) send(next);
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
        oninput={soon}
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
      <input class="field" name="name" autocomplete="off" required maxlength={LONGEST_NAME} pattern=".*\S.*" bind:value={name} oninput={soon} />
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
          oninput={soon}
          aria-invalid={wrongLogo}
          aria-describedby="logo-note"
          onchange={() => (wrongLogo = false)}
        />
      </span>
    </label>
    <p id="logo-note" class={wrongLogo ? 'error' : 'hint'} role="status">{t(wrongLogo ? 'wrong-link' : 'logo-hint')}</p>
    {#if offered.length}
      <!-- The list orders its rows once: made again when the service gives other figures. -->
      {#key offered.map(({ label }) => label).join()}
        <FigureList
          figures={offered}
          chosen={figures}
          onchange={(list) => {
            figures = list;
            now();
          }}
        />
      {/key}
    {/if}
    {#if groups.length > 1}
      <label>
        {t('group')}
        <select class="field" name="group" bind:value={chosen} onchange={now}>
          {#each groups as { id, name } (id)}<option value={id}>{name}</option>{/each}
        </select>
      </label>
    {/if}
    {#if !block}<button class="button">{t('add')}</button>{/if}
    {#if onconnection}
      <button type="button" class="button tonal" onclick={async () => (unreachable = await onconnection())}
        ><Icon name="key" />{t('connection')}</button
      >
      {#if unreachable}<p class="error" role="status">{unreachable}</p>{/if}
    {/if}
    {#if onremove}
      <button type="button" class="button danger" onclick={onremove}><Icon name="trash" />{t('remove-block')}</button>
    {/if}
  </form>
</Sheet>
