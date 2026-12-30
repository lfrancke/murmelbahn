<!-- Takes the visitor's list out of this browser and back in: as a link, a QR code or a file. -->
<script lang="ts">
  import { page } from '$app/state';
  import { saveBlob } from '$lib/download';
  import { t } from '$lib/i18n/messages';
  import { parseInventory, type Inventory } from '$lib/inventory';
  import { inventoryHash } from '$lib/share-inventory';

  let {
    inv,
    empty,
    open = $bindable(),
    changed,
    onsave,
    onload,
    ondismiss
  }: {
    inv: Inventory;
    empty: boolean;
    open: boolean;
    /** The list is no longer the one that was saved last. */
    changed: boolean;
    onsave: () => void;
    onload: (inv: Inventory) => void;
    ondismiss: () => void;
  } = $props();
  const m = $derived(t(page.data.lang).build);

  let qr = $state('');
  let copied = $state(false);
  let error = $state('');
  let address = $state<HTMLInputElement>();
  // The bare address: another device shows its own language.
  const link = $derived(
    open && !empty ? `${window.location.origin}/build${inventoryHash($state.snapshot(inv))}` : ''
  );

  $effect(() => {
    if (!link) return;
    const url = link;
    import('uqr').then(({ renderSVG }) => {
      if (url === link) qr = renderSVG(url, { ecc: 'L', border: 3 });
    });
  });

  async function copy() {
    try {
      await navigator.clipboard.writeText(link);
    } catch {
      // Blocked: the marked address can still be copied by hand.
      address?.select();
      return;
    }
    copied = true;
    onsave();
    setTimeout(() => (copied = false), 2000);
  }

  async function send() {
    try {
      await navigator.share({ title: m.title, url: link });
      onsave();
    } catch {
      // The visitor closed the system's share sheet.
    }
  }

  function saveFile() {
    const blob = new Blob([JSON.stringify(inv, null, 2)], { type: 'application/json' });
    saveBlob(blob, 'gravitrax-inventory.json');
    onsave();
  }

  async function loadFile(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    error = '';
    try {
      const found = parseInventory(JSON.parse(await file.text()));
      if (Object.keys(found.sets).length + Object.keys(found.corrections).length === 0) throw null;
      onload(found);
    } catch {
      error = m.importError;
    }
    // Lets the visitor choose the same file again.
    input.value = '';
  }
</script>

{#snippet load()}
  <label class="pill load">
    {m.loadFile}
    <input type="file" accept="application/json,.json" onchange={loadFile} />
  </label>
{/snippet}

{#if changed}
  <div class="changed">
    <p>{m.saveChanged}</p>
    <button type="button" class="pill" onclick={() => (open = true)}>{m.saveAgain}</button>
    <button type="button" class="pill" onclick={ondismiss}>{m.saveDismiss}</button>
  </div>
{/if}
{#if open}
  <section class="save" id="save-list" aria-label={empty ? m.loadTitle : m.saveTitle}>
    <p>{empty ? m.loadText : m.saveText}</p>
    {#if empty}
      {@render load()}
    {:else}
      <div class="ways">
        <div class="qr" role="img" aria-label={m.shareQr}>
          <!-- eslint-disable-next-line svelte/no-at-html-tags -- drawn by the QR library from our own address -->
          {@html qr}
        </div>
        <div>
          <h3>{m.saveLink}</h3>
          <p>{m.saveLinkText}</p>
          <input
            class="address"
            type="text"
            readonly
            aria-label={m.saveLink}
            value={link}
            bind:this={address}
            onfocus={(e) => e.currentTarget.select()}
            oncopy={onsave}
          />
          <div class="actions">
            <button type="button" class="pill primary" onclick={copy}>
              {copied ? m.saveCopied : m.saveCopy}
            </button>
            {#if 'share' in navigator}
              <button type="button" class="pill" onclick={send}>{m.shareSend}</button>
            {/if}
          </div>
          <p class="fine-print">{m.sharePrivacy}</p>
          <h3>{m.saveFileTitle}</h3>
          <div class="actions">
            <button type="button" class="pill" onclick={saveFile}>{m.saveFile}</button>
            {@render load()}
          </div>
        </div>
      </div>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </section>
{/if}

<style>
  .save {
    margin-top: 0.75rem;
    padding: 1.1rem 1.2rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-card);
    background: var(--color-card);
  }
  p {
    max-width: 44rem;
    margin: 0 0 0.75rem;
  }
  h3 {
    margin: 0 0 0.3rem;
    font-size: 1.05rem;
  }
  .ways {
    display: grid;
    grid-template-columns: minmax(9rem, 14rem) minmax(0, 34rem);
    align-items: start;
    gap: 1.5rem;
    margin-top: 1rem;
  }
  .qr {
    aspect-ratio: 1;
    overflow: hidden;
    border-radius: var(--radius-control);
    background: #fff;
  }
  .qr :global(svg) {
    display: block;
    width: 100%;
    height: auto;
  }
  .address {
    width: 100%;
    min-height: 44px;
    margin-bottom: 0.6rem;
    padding: 0 0.7rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font-size: 1rem;
    text-overflow: ellipsis;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .fine-print {
    margin: 0.75rem 0 1.25rem;
    color: var(--color-ink-soft);
    font-size: 0.95rem;
  }
  .load {
    position: relative;
  }
  .load input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }
  .load:focus-within {
    outline: 3px solid var(--color-accent);
    outline-offset: 2px;
  }
  .changed {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    margin-top: 0.75rem;
  }
  .changed p {
    margin: 0 0.5rem 0 0;
  }
  .error {
    margin: 0.75rem 0 0;
    color: #8a1f17;
  }
  @media (max-width: 760px) {
    .ways {
      grid-template-columns: minmax(0, 1fr);
    }
    /* The other device is more likely the one with the camera, so the link comes first. */
    .qr {
      order: 1;
      width: min(100%, 15rem);
    }
  }
</style>
