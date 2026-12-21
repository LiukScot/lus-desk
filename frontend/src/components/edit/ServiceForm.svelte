<script lang="ts">
  import type { Service } from '../../lib/api';
  import { setting, t } from '../../lib/i18n';
  import Logo from '../Logo.svelte';
  import Sheet from '../Sheet.svelte';

  export interface Values {
    url: string;
    settings: Record<string, string>;
    secrets: Record<string, string>;
  }
  interface Props {
    service: Pick<Service, 'name' | 'icon' | 'settings' | 'secrets' | 'container' | 'network'> & { url?: string };
    /** A block on the desk: its keys are on the server and stay when left empty. */
    saved?: boolean;
    beside?: DOMRect;
    onclose: () => void;
    /** Answers what went wrong, or nothing. */
    onsubmit: (values: Values) => Promise<string | undefined>;
  }
  let { service, saved = false, beside, onclose, onsubmit }: Props = $props();

  // The form is made again for each service, so the first values are the right ones.
  /* svelte-ignore state_referenced_locally */
  let url = $state(service.url ?? '');
  /* svelte-ignore state_referenced_locally */
  const settings = $state({ ...service.settings });
  /* svelte-ignore state_referenced_locally */
  const secrets = $state(Object.fromEntries(service.secrets.map((name) => [name, ''])));
  let problem = $state<string>();
  let sending = $state(false);

  function origin(address = '') {
    // An address still being written is compared as it is.
    return URL.canParse(address) ? new URL(address).origin : address;
  }
  /** The server keeps a key only for the server it was sent to. */
  const kept = $derived(saved && origin(url.trim()) === origin(service.url));

  const note = $derived(
    service.url && service.container
      ? t('service-found', service.container)
      : service.network
        ? t('service-unreachable', service.network)
        : service.container
          ? t('service-host', service.container)
          : ''
  );

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    sending = true;
    problem = await onsubmit({ url: url.trim(), settings, secrets });
    sending = false;
  }
</script>

<Sheet title={service.name} {beside} {onclose}>
  <form class="form" onsubmit={submit}>
    <div class="hidden-row">
      <Logo block={{ name: service.name, icon: service.icon }} />
      <p class="hint">{note || t('service-hint')}</p>
    </div>
    <label>
      {t('service-address')}
      <!-- svelte-ignore a11y_autofocus -->
      <input
        class="field"
        name="url"
        type="url"
        inputmode="url"
        autocapitalize="none"
        autocomplete="off"
        spellcheck="false"
        placeholder="http://192.168.1.2:8080"
        required
        autofocus={!url}
        bind:value={url}
      />
    </label>
    {#each Object.keys(settings) as name (name)}
      <label>
        {setting(name)}
        <input class="field" {name} autocomplete="off" autocapitalize="none" spellcheck="false" required bind:value={settings[name]} />
      </label>
    {/each}
    {#each service.secrets as name (name)}
      <label>
        {setting(name)}
        <input
          class="field"
          {name}
          type="password"
          autocomplete="off"
          required={!kept}
          placeholder={kept ? t('secret-kept') : ''}
          bind:value={secrets[name]}
        />
      </label>
    {/each}
    {#if service.secrets.length}<p class="hint">{t('secret-hint')}</p>{/if}
    <p class="error" role="status">{problem ? t('save-failed', problem) : ''}</p>
    <button class="button" disabled={sending}>{t(saved ? 'service-save' : 'service-add')}</button>
  </form>
</Sheet>
