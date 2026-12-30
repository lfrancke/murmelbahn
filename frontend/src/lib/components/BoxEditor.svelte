<!-- Counts the visitor's boxes: starter sets first, everything else folded by family. -->
<script lang="ts" module>
  export interface Box {
    id: string;
    name: string;
    english: string;
    german: string | null;
    pieces: number;
    pictures: string[];
    content: Record<string, number>;
  }
</script>

<script lang="ts">
  import { page } from '$app/state';
  import SetPicture from '$lib/components/SetPicture.svelte';
  import { saveBlob } from '$lib/download';
  import type { Lang } from '$lib/i18n/lang';
  import { t } from '$lib/i18n/messages';
  import { emptyInventory, parseInventory, partLabel, type Inventory } from '$lib/inventory';
  import { fold } from '$lib/fold';
  import { inventoryHash } from '$lib/share-inventory';
  import { groupSets, startersFirst } from '$lib/sets';

  let { inv = $bindable(), sets }: { inv: Inventory; sets: Box[] } = $props();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));
  const label = (part: string) => partLabel(part, lang);
  const empty = $derived(
    Object.keys(inv.sets).length === 0 && Object.keys(inv.corrections).length === 0
  );

  let filter = $state('');
  let importError = $state('');
  // Boxes owned when the editor opens come first. The grouping stays, so rows
  // do not jump while counting.
  const ownedAtOpen = Object.keys(inv.sets);
  const owned = $derived(sets.filter((s) => ownedAtOpen.includes(s.id)));
  const groups = $derived(groupSets(sets.filter((s) => !ownedAtOpen.includes(s.id))));
  const starters = $derived(
    startersFirst(groups.find((g) => g.category === 'Starter sets')?.sets ?? [])
  );
  const others = $derived(groups.filter((g) => g.category !== 'Starter sets'));
  const matching = $derived.by(() => {
    const q = fold(filter);
    if (!q) return null;
    return sets.filter((s) => fold(`${s.name} ${s.english} ${s.german ?? ''}`).includes(q));
  });
  const counted = (list: Box[]) => list.reduce((n, s) => n + (inv.sets[s.id] ?? 0), 0);

  function setCount(id: string, n: number) {
    const next = { ...inv.sets };
    if (n > 0) next[id] = n;
    else delete next[id];
    inv = { ...inv, sets: next };
  }

  let newPart = $state('');
  // Pieces whose row stays in sight at 0, on the way from extra to lost.
  let touched = $state<string[]>([]);
  const byLabel = (a: string, b: string) => label(a).localeCompare(label(b));
  const correctionRows = $derived(
    [...new Set([...Object.keys(inv.corrections), ...touched])].sort(byLabel)
  );
  const allParts = $derived(
    [...new Set(sets.flatMap((s) => Object.keys(s.content)))].sort(byLabel)
  );

  function correct(part: string, n: number) {
    if (!touched.includes(part)) touched = [...touched, part];
    const corrections = { ...inv.corrections };
    if (n !== 0) corrections[part] = n;
    else delete corrections[part];
    inv = { ...inv, corrections };
  }

  function addCorrection(n: number) {
    correct(newPart, n);
    newPart = '';
  }

  let sharing = $state(false);
  let qr = $state('');
  let copied = $state(false);
  // The bare address: the other device shows its own language.
  const shareUrl = $derived(
    sharing ? `${window.location.origin}/build${inventoryHash($state.snapshot(inv))}` : ''
  );
  $effect(() => {
    if (!shareUrl) return;
    const url = shareUrl;
    import('uqr').then(({ renderSVG }) => {
      if (url === shareUrl) qr = renderSVG(url, { ecc: 'L', border: 3 });
    });
  });

  async function copyShare() {
    await navigator.clipboard.writeText(shareUrl);
    copied = true;
    setTimeout(() => (copied = false), 2000);
  }

  async function sendShare() {
    // Rejects when the visitor closes the system's share sheet.
    await navigator.share({ title: m.build.title, url: shareUrl }).catch(() => {});
  }

  function clearAll() {
    inv = emptyInventory();
    touched = [];
  }

  function exportFile() {
    const blob = new Blob([JSON.stringify(inv, null, 2)], { type: 'application/json' });
    saveBlob(blob, 'gravitrax-inventory.json');
  }

  async function importFile(e: Event) {
    const file = (e.target as HTMLInputElement).files?.[0];
    if (!file) return;
    try {
      inv = parseInventory(JSON.parse(await file.text()));
      importError = '';
    } catch {
      importError = m.build.importError;
    }
  }
</script>

{#snippet boxes(list: Box[])}
  <ul class="set-list">
    {#each list as s (s.id)}
      {@const n = inv.sets[s.id] ?? 0}
      <li class:owned={n > 0}>
        <SetPicture id={s.id} kinds={s.pictures} />
        <div class="set-name">
          <span>{s.name}</span>
          <small>{m.common.pieces(s.pieces)}</small>
        </div>
        <div class="stepper" role="group" aria-label={m.build.howMany(s.name)}>
          <button
            type="button"
            aria-label={m.build.oneLess(s.name)}
            disabled={n === 0}
            onclick={() => setCount(s.id, n - 1)}
          >
            −
          </button>
          <output aria-live="polite">{n}</output>
          <button
            type="button"
            aria-label={m.build.oneMore(s.name)}
            onclick={() => setCount(s.id, n + 1)}
          >
            +
          </button>
        </div>
      </li>
    {/each}
  </ul>
{/snippet}

<label class="search">
  <span class="sr-only">{m.build.find}</span>
  <input type="search" placeholder={m.build.find} autocomplete="off" bind:value={filter} />
</label>

{#if matching}
  {#if matching.length}
    {@render boxes(matching)}
  {:else}
    <p class="empty">{m.build.noMatch(filter)}</p>
  {/if}
{:else}
  {#if owned.length}
    <h3>{m.sets.yourBoxes}</h3>
    {@render boxes(owned)}
  {/if}
  {#if starters.length}
    <h3>{m.sets.categories['Starter sets']}</h3>
    {@render boxes(starters)}
  {/if}
  <div class="families">
    {#each others as g (g.category)}
      <details class="family">
        <summary>
          <span>{m.sets.categories[g.category] ?? g.category}</span>
          <small>{counted(g.sets) ? m.common.boxes(counted(g.sets)) : g.sets.length}</small>
        </summary>
        {@render boxes(g.sets)}
      </details>
    {/each}
    <details class="family extras">
      <summary><span>{m.build.extras}</span></summary>
      <div class="corrections">
        <h3>{m.build.corrections}</h3>
        <p>{m.build.correctionsText}</p>
        {#each correctionRows as part (part)}
          {@const n = inv.corrections[part] ?? 0}
          <div class="correction">
            <span>{label(part)}</span>
            <div class="stepper" role="group" aria-label={m.build.correctionFor(label(part))}>
              <button
                type="button"
                aria-label={m.build.oneLess(label(part))}
                onclick={() => correct(part, n - 1)}
              >
                −
              </button>
              <output aria-live="polite" class="change">{m.build.change(n)}</output>
              <button
                type="button"
                aria-label={m.build.oneMore(label(part))}
                onclick={() => correct(part, n + 1)}
              >
                +
              </button>
            </div>
          </div>
        {/each}
        <div class="add-part">
          <label>
            <span class="sr-only">{m.build.piece}</span>
            <select bind:value={newPart}>
              <option value="">{m.build.choose}</option>
              {#each allParts.filter((p) => !correctionRows.includes(p)) as p (p)}
                <option value={p}>{label(p)}</option>
              {/each}
            </select>
          </label>
          <button type="button" class="pill" disabled={!newPart} onclick={() => addCorrection(-1)}>
            {m.build.addLost}
          </button>
          <button type="button" class="pill" disabled={!newPart} onclick={() => addCorrection(1)}>
            {m.build.addExtra}
          </button>
        </div>
      </div>

      <div class="share">
        <button
          type="button"
          class="pill"
          disabled={empty}
          aria-expanded={sharing}
          onclick={() => (sharing = !sharing)}
        >
          {m.build.share}
        </button>
        {#if sharing && !empty}
          <div class="share-panel">
            <div class="qr" role="img" aria-label={m.build.shareQr}>
              <!-- eslint-disable-next-line svelte/no-at-html-tags -- drawn by the QR library from our own address -->
              {@html qr}
            </div>
            <div>
              <p>{m.build.shareText}</p>
              <button type="button" class="pill" onclick={copyShare}>
                {copied ? m.generate.copied : m.generate.copy}
              </button>
              {#if 'share' in navigator}
                <button type="button" class="pill" onclick={sendShare}>{m.build.shareSend}</button>
              {/if}
              <p class="fine-print">{m.build.sharePrivacy}</p>
            </div>
          </div>
        {/if}
      </div>

      <div class="file-actions">
        <button type="button" class="pill" onclick={exportFile}>{m.build.export}</button>
        <label class="pill import">
          {m.build.import}
          <input type="file" accept="application/json,.json" onchange={importFile} />
        </label>
        {#if !empty}
          <button type="button" class="pill" onclick={clearAll}>{m.build.clear}</button>
        {/if}
      </div>
      {#if importError}<p class="error" role="alert">{importError}</p>{/if}
    </details>
  </div>
{/if}

<style>
  .search input,
  .add-part select {
    width: 100%;
    max-width: 32rem;
    min-height: 44px;
    padding: 0.6rem 0.8rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font-size: 1rem;
  }
  h3 {
    margin: 1.25rem 0 0.6rem;
    font-size: 1.1rem;
  }
  .set-list {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(12.5rem, 1fr));
    gap: 0.9rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .search + .set-list {
    margin-top: 1rem;
  }
  .set-list li {
    --set-picture: 100%;
    display: grid;
    align-content: space-between;
    gap: 0.6rem;
    padding: 0.7rem;
    border: 1.5px solid transparent;
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-card);
  }
  .set-list li.owned {
    border-color: var(--color-brass);
    background: var(--color-brass-soft);
  }
  .set-name {
    display: grid;
    min-width: 0;
  }
  .set-name span {
    font-weight: 700;
    line-height: 1.25;
    overflow-wrap: anywhere;
  }
  .set-name small,
  summary small {
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .stepper {
    display: flex;
    flex-shrink: 0;
    align-items: center;
    gap: 0.25rem;
  }
  .stepper button {
    width: 44px;
    height: 44px;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font-size: 1.3rem;
    cursor: pointer;
  }
  .stepper button:disabled {
    opacity: 0.3;
    cursor: default;
  }
  .stepper output {
    min-width: 2.4ch;
    font-weight: 700;
    text-align: center;
  }
  .families {
    margin-top: 1.5rem;
    border-top: 1px solid var(--color-line);
  }
  .family {
    border-bottom: 1px solid var(--color-line);
  }
  .family[open] {
    padding-bottom: 1.25rem;
  }
  summary {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    min-height: 52px;
    font-size: 1.05rem;
    font-weight: 700;
    cursor: pointer;
    list-style: none;
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary::before {
    content: '+';
    width: 1rem;
    color: var(--color-accent-strong);
    font-weight: 800;
  }
  [open] > summary::before {
    content: '−';
  }
  summary small {
    margin-left: auto;
    font-weight: 500;
  }
  .corrections {
    max-width: 40rem;
  }
  .corrections h3 {
    margin-top: 0.25rem;
  }
  .corrections p,
  .fine-print {
    color: var(--color-ink-soft);
    font-size: 0.95rem;
  }
  .correction {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0.2rem 0;
  }
  .correction .change {
    min-width: 6.5rem;
  }
  .add-part,
  .file-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    margin-top: 0.75rem;
  }
  .add-part label {
    flex: 1 1 14rem;
  }
  .share {
    margin-top: 1.5rem;
  }
  .share-panel {
    display: grid;
    grid-template-columns: minmax(9rem, 14rem) minmax(0, 26rem);
    gap: 1.25rem;
    margin-top: 1rem;
  }
  .share-panel p {
    margin: 0 0 0.75rem;
  }
  .share-panel .fine-print {
    margin: 0.75rem 0 0;
  }
  .qr {
    overflow: hidden;
    border-radius: var(--radius-control);
    background: #fff;
  }
  .qr :global(svg) {
    display: block;
    width: 100%;
    height: auto;
  }
  .import input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }
  .import:focus-within {
    outline: 3px solid var(--color-accent);
  }
  .empty {
    color: var(--color-ink-soft);
  }
  .error {
    color: #b3261e;
  }
  @media (max-width: 760px) {
    /* Cards would make the list of starter sets several screens long. */
    .set-list {
      grid-template-columns: minmax(0, 1fr);
      gap: 0.4rem;
    }
    .set-list li {
      --set-picture: clamp(3.4rem, 21vw, 5.6rem);
      display: flex;
      align-items: center;
      gap: 0.7rem;
      padding: 0.4rem 0.5rem;
    }
    .set-name {
      flex: 1;
    }
    .share-panel {
      grid-template-columns: minmax(0, 1fr);
    }
    .qr {
      max-width: 15rem;
    }
  }
</style>
