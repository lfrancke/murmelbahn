<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { replaceState } from '$app/navigation';
  import SetPicture from '$lib/components/SetPicture.svelte';
  import { saveBlob } from '$lib/download';
  import {
    bestNextSets,
    checkAll,
    emptyInventory,
    loadInventory,
    parseInventory,
    partLabel,
    saveInventory,
    totalParts,
    type CourseIndex,
    type IndexedCourse,
    type Inventory
  } from '$lib/inventory';
  import {
    addInventories,
    inventoryFromHash,
    inventoryHash,
    sameInventory
  } from '$lib/share-inventory';
  import { simulationLabel } from '$lib/courses';
  import { groupSets } from '$lib/sets';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  import type { Lang } from '$lib/i18n/lang';

  let { data } = $props();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));
  const label = (part: string) => partLabel(part, lang);

  const MAX_MISSING = 3;
  let inv = $state<Inventory>(emptyInventory());
  let loaded = $state(false);
  let index = $state<CourseIndex | null>(null);
  let indexError = $state(false);
  let filter = $state('');
  let tab = $state<'buildable' | 'almost' | 'next'>('buildable');
  let importError = $state('');
  let onlyRunning = $state(false);
  // On phones the box list folds away once there are boxes, so the courses
  // come first. Wider screens show both side by side.
  let editing = $state(true);
  const STEP = 60;
  let shown = $state(STEP);

  const contents = $derived(Object.fromEntries(data.sets.map((s) => [s.id, s.content])));
  const names = $derived(Object.fromEntries(data.sets.map((s) => [s.id, s.name])));
  const have = $derived(totalParts(inv, contents));
  const ownedPieces = $derived(Object.values(have).reduce((a, b) => a + b, 0));
  const ownedBoxes = $derived(Object.values(inv.sets).reduce((a, b) => a + b, 0));
  const result = $derived(index ? checkAll(have, index, MAX_MISSING) : null);
  /** The buildable or almost buildable courses on show. */
  const listed = $derived.by(() => {
    if (!result || tab === 'next') return [];
    const all = tab === 'buildable' ? result.buildable : result.almost;
    return onlyRunning ? all.filter((c) => c.course.complete) : all;
  });
  const ownedNames = $derived(
    Object.entries(inv.sets)
      .map(([id, n]) => (n > 1 ? `${n}× ` : '') + (names[id] ?? id))
      .join(', ')
  );
  const next = $derived(index && ownedBoxes > 0 ? bestNextSets(inv, contents, index, 6) : []);
  const allParts = $derived(
    [...new Set(data.sets.flatMap((s) => Object.keys(s.content)))].sort((a, b) =>
      label(a).localeCompare(label(b))
    )
  );
  // Boxes owned when the page loads come first. The grouping is fixed at
  // load so rows do not jump while counting.
  let ownedAtLoad = $state<string[]>([]);
  const groups = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    const match = (s: (typeof data.sets)[number]) =>
      !q ||
      s.name.toLowerCase().includes(q) ||
      s.english.toLowerCase().includes(q) ||
      s.german?.toLowerCase().includes(q);
    const owned = data.sets.filter((s) => ownedAtLoad.includes(s.id) && match(s));
    const rest = data.sets.filter((s) => !ownedAtLoad.includes(s.id) && match(s));
    return [
      ...(owned.length ? [{ category: m.sets.yourBoxes, sets: owned }] : []),
      ...groupSets(rest)
    ];
  });
  let newPart = $state('');

  onMount(() => {
    inv = loadInventory();
    loaded = true;
    ownedAtLoad = Object.keys(inv.sets);
    editing = empty;
    readShared();
    window.addEventListener('hashchange', readShared);
    fetch('/api/courses/index')
      .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
      .then((j: CourseIndex) => (index = j))
      .catch(() => (indexError = true));
    return () => window.removeEventListener('hashchange', readShared);
  });

  $effect(() => {
    if (loaded) saveInventory($state.snapshot(inv));
  });

  /** An inventory someone shared through the address, until the visitor decides. */
  let shared = $state<Inventory | null>(null);
  let sharedNote = $state('');
  const sharedBoxes = $derived(
    shared ? Object.values(shared.sets).reduce((a, b) => a + b, 0) : 0
  );
  const sharedCorrections = $derived(shared ? Object.keys(shared.corrections).length : 0);
  const empty = $derived(ownedBoxes === 0 && Object.keys(inv.corrections).length === 0);

  function readShared() {
    const found = inventoryFromHash(window.location.hash);
    if (!found) return;
    sharedNote = '';
    if (sameInventory(found, inv)) {
      sharedNote = m.build.shareSame;
      dropHash();
    } else shared = found;
  }

  function dropHash() {
    shared = null;
    // The router has to be up before it can change the address.
    tick().then(() => replaceState(window.location.pathname + window.location.search, page.state));
  }

  function takeShared(add: boolean) {
    if (!shared) return;
    const incoming = $state.snapshot(shared);
    inv = add ? addInventories($state.snapshot(inv), incoming) : incoming;
    ownedAtLoad = Object.keys(inv.sets);
    sharedNote = m.build.shareTaken;
    dropHash();
  }

  let resultsTitle: HTMLElement;
  /** Folds the box list and goes to the courses. */
  async function showCourses() {
    editing = false;
    await tick();
    window.scrollTo({ top: 0 });
    resultsTitle.focus({ preventScroll: true });
  }

  function show(which: typeof tab) {
    tab = which;
    shown = STEP;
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

  function setCount(id: string, n: number) {
    const sets = { ...inv.sets };
    if (n > 0) sets[id] = n;
    else delete sets[id];
    inv = { ...inv, sets };
  }

  // Pieces whose row stays in sight at 0, on the way from extra to lost.
  let touched = $state<string[]>([]);
  const correctionRows = $derived([
    ...new Set([...Object.keys(inv.corrections), ...touched])
  ].sort((a, b) => label(a).localeCompare(label(b))));

  function correct(part: string, n: number) {
    if (!touched.includes(part)) touched = [...touched, part];
    const corrections = { ...inv.corrections };
    if (n !== 0) corrections[part] = n;
    else delete corrections[part];
    inv = { ...inv, corrections };
  }

  function clearAll() {
    inv = emptyInventory();
    touched = [];
  }

  function addCorrection(n: number) {
    correct(newPart, n);
    newPart = '';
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

{#snippet outcome(course: IndexedCourse)}
  {@const sim = simulationLabel(course, lang)}
  {#if sim}
    <span class="sim">
      <span class="dot" class:ok={sim.result === 'all'} class:some={sim.result === 'some'}></span>
      {sim.text}
    </span>
  {/if}
{/snippet}

<header class="intro" class:known={!editing}>
  <h1 class="page-title">{m.build.title}</h1>
  <p class="page-lead">{m.build.lead}</p>
</header>

{#if shared}
  <section class="incoming" aria-labelledby="incoming-title">
    <h2 id="incoming-title">{m.build.shareIncoming}</h2>
    <p>
      {m.build.shareContains(sharedBoxes, sharedCorrections)}
      {empty ? '' : m.build.shareHave(ownedBoxes)}
    </p>
    <div class="incoming-actions">
      <button type="button" class="pill primary" onclick={() => takeShared(false)}>
        {empty ? m.build.shareTake : m.build.shareReplace}
      </button>
      {#if !empty}
        <button type="button" class="pill" onclick={() => takeShared(true)}>
          {m.build.shareAdd}
        </button>
      {/if}
      <button type="button" class="pill" onclick={dropHash}>{m.build.shareIgnore}</button>
    </div>
  </section>
{/if}
<p class="share-note" role="status">{sharedNote}</p>

<div class="layout">
  <section class="boxes" aria-labelledby="boxes-title">
    <div class="boxes-head">
      <h2 id="boxes-title">{m.build.boxes}</h2>
      <p class="summary">{m.build.summary(ownedBoxes, ownedPieces)}</p>
    </div>
    <div class="folded" class:on={!editing}>
      <p>{ownedNames}</p>
      <button type="button" class="pill" onclick={() => (editing = true)}>{m.build.editBoxes}</button>
    </div>
    <div class="editor" class:on={editing}>
    <label class="search">
      <span class="sr-only">{m.build.find}</span>
      <input type="search" placeholder={m.build.find} bind:value={filter} />
    </label>
    <ul class="set-list">
      {#each groups as g (g.category)}
        <li class="group" aria-hidden="true">{m.sets.categories[g.category] ?? g.category}</li>
        {#each g.sets as s (s.id)}
        {@const n = inv.sets[s.id] ?? 0}
        <li class:owned={n > 0}>
          <SetPicture id={s.id} kinds={s.pictures} />
          <div class="set-name">
            <a href={localPath(`/sets/${s.id}`, lang)}>{s.name}</a>
            <small>{m.common.pieces(s.pieces)}</small>
          </div>
          <div class="stepper" role="group" aria-label={m.build.howMany(s.name)}>
            <button
              type="button"
              aria-label={m.build.oneLess(s.name)}
              disabled={n === 0}
              onclick={() => setCount(s.id, n - 1)}>−</button
            >
            <output aria-live="polite">{n}</output>
            <button type="button" aria-label={m.build.oneMore(s.name)} onclick={() => setCount(s.id, n + 1)}
              >+</button
            >
          </div>
        </li>
        {/each}
      {:else}
        <li class="empty">{m.build.noMatch(filter)}</li>
      {/each}
    </ul>

    <details class="corrections">
      <summary>{m.build.corrections}</summary>
      <p>{m.build.correctionsText}</p>
      {#each correctionRows as part (part)}
        {@const n = inv.corrections[part] ?? 0}
        <div class="correction">
          <span>{label(part)}</span>
          <div class="stepper" role="group" aria-label={m.build.correctionFor(label(part))}>
            <button
              type="button"
              aria-label={m.build.oneLess(label(part))}
              onclick={() => correct(part, n - 1)}>−</button
            >
            <output aria-live="polite" class="change">{m.build.change(n)}</output>
            <button
              type="button"
              aria-label={m.build.oneMore(label(part))}
              onclick={() => correct(part, n + 1)}>+</button
            >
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
        <button type="button" disabled={!newPart} onclick={() => addCorrection(-1)}>
          {m.build.addLost}
        </button>
        <button type="button" disabled={!newPart} onclick={() => addCorrection(1)}>
          {m.build.addExtra}
        </button>
      </div>
    </details>

    <div class="share">
      <button
        type="button"
        class="pill"
        disabled={empty}
        aria-expanded={sharing}
        onclick={() => (sharing = !sharing)}>{m.build.share}</button
      >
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
      <button type="button" onclick={exportFile}>{m.build.export}</button>
      <label class="import">
        {m.build.import}
        <input type="file" accept="application/json,.json" onchange={importFile} />
      </label>
      {#if !empty}
        <button type="button" class="quiet" onclick={clearAll}>{m.build.clear}</button
        >
      {/if}
    </div>
    {#if importError}<p class="error" role="alert">{importError}</p>{/if}
    {#if !empty && result}
      <div class="done">
        <button type="button" class="pill primary" onclick={showCourses}>
          {m.build.showCourses(result.buildable.length)}
        </button>
      </div>
    {/if}
    </div>
  </section>

  <section class="results" aria-labelledby="results-title" aria-live="polite">
    <h2 id="results-title" class="sr-only" tabindex="-1" bind:this={resultsTitle}>{m.build.courses}</h2>
    {#if indexError}
      <p class="notice">{m.build.indexError}</p>
    {:else if !index || !result}
      <p class="notice">{m.build.loading}</p>
    {:else if ownedBoxes === 0 && Object.keys(inv.corrections).length === 0}
      <div class="big-number">
        <strong>{index.courses.length}</strong>
        <span>{m.build.toCheck}</span>
      </div>
    {:else}
      <div class="big-number">
        <strong class="circled">{result.buildable.length}</strong>
        <span>{m.build.canBuild(index.courses.length)}</span>
      </div>
      <div class="tab-row" role="tablist" aria-label={m.build.lists}>
        <button role="tab" aria-selected={tab === 'buildable'} onclick={() => show('buildable')}
          >{m.build.buildable} <span>{result.buildable.length}</span></button
        >
        <button role="tab" aria-selected={tab === 'almost'} onclick={() => show('almost')}
          >{m.build.almost} <span>{result.almost.length}</span></button
        >
        <button role="tab" aria-selected={tab === 'next'} onclick={() => show('next')}
          >{m.build.nextBox}</button
        >
      </div>

      {#if listed.length > 0}
        <p class="pictures">
          <a href={localPath(`/courses?mine=${tab}`, page.data.lang)}>{m.build.withPictures}</a>
        </p>
      {/if}
      {#if tab !== 'next' && (tab === 'buildable' ? result.buildable : result.almost).length > 0}
        <label class="running">
          <input type="checkbox" bind:checked={onlyRunning} />
          {m.build.onlyRunning}
        </label>
        {#if listed.length === 0}
          <p class="notice">{m.build.noneRunning}</p>
        {/if}
      {/if}
      {#if tab === 'buildable'}
        {#if result.buildable.length === 0}
          <p class="notice">{m.build.nothingYet}</p>
        {:else}
          <ul class="courses">
            {#each listed.slice(0, shown) as c (c.course.code)}
              <li>
                <a href={localPath(`/course/${c.course.code}`, page.data.lang)}>{c.course.title || c.course.code}</a>
                <small>{c.course.code} · {m.common.pieces(c.course.pieces)}</small>
                {@render outcome(c.course)}
                {#if c.swaps.length}
                  <span class="swap-note">
                    {c.swaps
                      .map(
                        ([p, sub, n]) =>
                          m.build.uses(
                            n * (sub.includes('Small') && !p.includes('Small') ? 2 : 1),
                            label(sub),
                            n,
                            label(p)
                          )
                      )
                      .join(', ')}
                  </span>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
      {:else if tab === 'almost'}
        {#if result.almost.length === 0}
          <p class="notice">{m.build.noneShort(MAX_MISSING)}</p>
        {:else}
          <ul class="courses">
            {#each listed.slice(0, shown) as c (c.course.code)}
              <li>
                <a href={localPath(`/course/${c.course.code}`, page.data.lang)}>{c.course.title || c.course.code}</a>
                <small>{c.course.code} · {m.common.pieces(c.course.pieces)}</small>
                {@render outcome(c.course)}
                <span class="missing">
                  {m.build.missing}
                  {c.missing.map(([p, n]) => `${n}× ${label(p)}`).join(', ')}
                </span>
              </li>
            {/each}
          </ul>
        {/if}
      {:else if next.length === 0}
        <p class="notice">{m.build.noNextBox}</p>
      {:else}
        <ol class="courses">
          {#each next as n (n.id)}
            <li>
              <a href={localPath(`/sets/${n.id}`, lang)}>{names[n.id]}</a>
              <small
                >{m.build.gained(n.gained)}{inv.sets[n.id] ? m.build.extraCopy : ''}</small
              >
            </li>
          {/each}
        </ol>
      {/if}
      {#if listed.length > 0}
        <div class="after">
          {#if shown < listed.length}
            <button type="button" class="pill" onclick={() => (shown += STEP)}>
              {m.build.more}
            </button>
          {/if}
        </div>
      {/if}
    {/if}
  </section>
</div>

<style>
  .running {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-height: 44px;
    font-size: 0.95rem;
  }
  .running input {
    flex: none;
    width: 1.15rem;
    height: 1.15rem;
  }
  .sim {
    display: block;
    font-size: 0.85rem;
    color: var(--color-ink-soft);
  }
  .dot {
    display: inline-block;
    width: 0.55rem;
    height: 0.55rem;
    margin-right: 0.35rem;
    border-radius: 50%;
    background: var(--color-line);
  }
  .dot.some {
    border: 2px solid #3f9a55;
    background: none;
  }
  .dot.ok {
    background: #3f9a55;
  }
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr);
    gap: clamp(1.5rem, 4vw, 4rem);
    margin-top: 2.5rem;
    align-items: start;
  }
  h2 {
    font-size: 1.4rem;
    margin: 0;
  }
  .boxes,
  .results {
    padding-top: 0.7rem;
    border-top: 1px solid var(--color-line);
  }
  .results {
    position: sticky;
    top: 1rem;
  }
  .boxes-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 1rem;
  }
  .summary {
    margin: 0;
    color: var(--color-ink-soft);
  }
  .search input,
  .add-part select {
    width: 100%;
    margin-top: 0.75rem;
    padding: 0.6rem 0.75rem;
    border-radius: var(--radius-control);
    border: 1.5px solid var(--color-line);
    background: var(--color-card);
    color: var(--color-ink);
    min-height: 44px;
  }
  .set-list {
    list-style: none;
    margin: 0.75rem 0 0;
    padding: 0;
    max-height: 60vh;
    overflow-y: auto;
  }
  .set-list li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.45rem 0.5rem;
    border-bottom: 1px solid var(--color-line);
  }
  .set-list {
    --set-picture: 5.6rem;
  }
  .set-list li.group {
    display: block;
    border-bottom: 1px solid var(--color-control);
    padding: 1.2rem 0 0.3rem;
    font: 750 1rem var(--font-display);
  }
  .set-list li.owned {
    background: var(--color-brass-soft);
  }
  .set-name a {
    color: var(--color-ink);
  }
  .set-list li.owned .set-name a {
    font-weight: 700;
  }
  .set-name {
    flex: 1;
    min-width: 0;
    display: grid;
  }
  .set-name small,
  .courses small {
    color: var(--color-ink-soft);
  }
  .stepper {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    flex-shrink: 0;
  }
  .stepper button {
    width: 44px;
    height: 44px;
    border-radius: var(--radius-control);
    border: 1.5px solid var(--color-control);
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
    min-width: 2ch;
    text-align: center;
    font-weight: 600;
  }
  .corrections {
    margin-top: 1rem;
  }
  .corrections summary {
    cursor: pointer;
    font-weight: 600;
  }
  .corrections p {
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .correction {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .correction .change {
    min-width: 7.5rem;
  }
  .add-part {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 0.5rem;
  }
  .add-part label {
    flex: 1 0 100%;
  }
  .incoming {
    margin: 1.25rem 0 1.5rem;
    padding: 1rem 1.25rem 1.25rem;
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-card);
  }
  .incoming h2,
  .incoming p {
    margin: 0 0 0.6rem;
  }
  .incoming-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .share-note:empty {
    display: none;
  }
  .share-note {
    margin: 0 0 1.25rem;
    font-weight: 650;
  }
  .share {
    margin-top: 1.25rem;
  }
  .share-panel {
    display: grid;
    grid-template-columns: minmax(0, 15rem) minmax(12rem, 1fr);
    gap: 1.25rem;
    margin-top: 0.75rem;
    padding: 1rem;
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-card);
  }
  .share-panel p {
    margin: 0 0 0.75rem;
  }
  .share-panel .fine-print {
    margin: 0.75rem 0 0;
    font-size: 0.875rem;
    color: var(--color-ink-soft, inherit);
  }
  .qr :global(svg) {
    display: block;
    width: 100%;
    height: auto;
  }
  @media (max-width: 480px) {
    .share-panel {
      grid-template-columns: 1fr;
    }
  }
  .file-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 1rem;
  }
  .file-actions button,
  .import,
  .add-part button,
  .tab-row button {
    font: 650 0.95rem var(--font-sans);
    min-height: 44px;
    padding: 0 1rem;
    border-radius: var(--radius-control);
    border: 1.5px solid var(--color-control);
    background: transparent;
    color: var(--color-ink);
    cursor: pointer;
    display: inline-flex;
    align-items: center;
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
  .quiet {
    border-color: transparent !important;
    color: var(--color-ink-soft) !important;
  }
  .error {
    color: #b3261e;
  }
  .big-number {
    margin: 0.3rem 0 0;
    font: 800 clamp(1.6rem, 3vw, 2.3rem) / 1.2 var(--font-display);
    letter-spacing: -0.015em;
  }
  .big-number strong {
    font-weight: 900;
  }
  .big-number .circled {
    margin-right: 0.15em;
  }
  .tab-row {
    display: flex;
    flex-wrap: wrap;
    gap: 0 0.4rem;
    margin: 1.25rem 0 0.25rem;
    border-bottom: 1px solid var(--color-line);
  }
  .tab-row button {
    border: 0;
    border-radius: var(--radius-control) var(--radius-control) 0 0;
    padding: 0 0.8rem;
  }
  .tab-row button[aria-selected='true'] {
    background: var(--color-brass);
    font-weight: 750;
  }
  .tab-row button span {
    margin-left: 0.4rem;
  }
  .courses {
    list-style: none;
    padding: 0;
    margin: 0;
    max-height: 62vh;
    overflow-y: auto;
  }
  .courses li {
    display: grid;
    padding: 0.55rem 0.2rem;
    border-bottom: 1px solid var(--color-line);
  }
  .courses a {
    color: var(--color-ink);
    font-weight: 600;
  }
  .swap-note {
    text-align: left;
    color: var(--color-ink-soft);
    font-size: 0.85rem;
  }
  .missing {
    color: var(--color-ink);
    font-size: 0.9rem;
  }
  .notice {
    color: var(--color-ink-soft);
  }
  .folded {
    display: none;
  }
  .done {
    display: none;
  }
  .pictures {
    margin: 0;
  }
  .pictures a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    color: var(--color-ink);
  }
  .after:not(:empty) {
    margin-top: 0.75rem;
  }
  @media (max-width: 860px) {
    .layout {
      grid-template-columns: minmax(0, 1fr);
    }
    .results {
      position: static;
    }
  }
  @media (max-width: 760px) {
    .known .page-lead {
      display: none;
    }
    .layout {
      gap: 1rem;
      margin-top: 1rem;
    }
    .boxes-head h2 {
      font-size: 1.15rem;
    }
    .folded.on {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 0.75rem;
      margin-top: 0.25rem;
    }
    .folded p {
      display: -webkit-box;
      margin: 0;
      overflow: hidden;
      font-size: 0.95rem;
      -webkit-box-orient: vertical;
      -webkit-line-clamp: 2;
      line-clamp: 2;
    }
    .folded .pill {
      flex: none;
    }
    .editor:not(.on) {
      display: none;
    }
    .set-list {
      --set-picture: clamp(3.4rem, 21vw, 5.6rem);
      max-height: 55vh;
      overscroll-behavior: contain;
    }
    .corrections summary {
      padding-block: 0.7rem;
    }
    /* Always in reach while counting, above the tab bar. */
    .done {
      position: sticky;
      bottom: var(--tab-bar);
      display: block;
      margin: 1rem -1rem 0;
      padding: 0.6rem 1rem;
      border-top: 1px solid var(--color-line);
      background: var(--color-paper);
    }
    .done .pill {
      width: 100%;
    }
    .tab-row {
      gap: 0 0.2rem;
      margin-top: 0.75rem;
    }
    .tab-row button {
      padding: 0 0.6rem;
      font-size: 0.88rem;
    }
    .courses {
      max-height: none;
      overflow: visible;
    }
    .courses a {
      display: flex;
      align-items: center;
      min-height: 44px;
    }
  }
</style>
