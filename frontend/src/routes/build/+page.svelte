<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { goto, replaceState } from '$app/navigation';
  import { asset } from '$app/paths';
  import { page } from '$app/state';
  import BoxEditor from '$lib/components/BoxEditor.svelte';
  import BuildableCourses, { type View } from '$lib/components/BuildableCourses.svelte';
  import GeneratorForm from '$lib/components/GeneratorForm.svelte';
  import SaveList from '$lib/components/SaveList.svelte';
  import { ALMOST } from '$lib/courses';
  import { decodeParams, encodeParams, type GenerateParams } from '$lib/generator';
  import type { Lang } from '$lib/i18n/lang';
  import { localPath } from '$lib/i18n/links';
  import { t } from '$lib/i18n/messages';
  import {
    checkAll,
    emptyInventory,
    loadInventory,
    saveInventory,
    totalParts,
    type CourseIndex,
    type Inventory
  } from '$lib/inventory';
  import { loadSaved, outdated, savedList, storeSaved, type SavedList } from '$lib/saved-list';
  import { addInventories, inventoryFromHash, sameInventory } from '$lib/share-inventory';

  let { data } = $props();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));

  let inv = $state<Inventory>(emptyInventory());
  let loaded = $state(false);
  let index = $state<CourseIndex | null>(null);
  let indexError = $state(false);
  let editing = $state(true);
  let view = $state<View>('buildable');

  const contents = $derived(Object.fromEntries(data.sets.map((s) => [s.id, s.content])));
  const names = $derived(Object.fromEntries(data.sets.map((s) => [s.id, s.name])));
  const have = $derived(totalParts(inv, contents));
  const ownedPieces = $derived(Object.values(have).reduce((a, b) => a + b, 0));
  const ownedBoxes = $derived(Object.values(inv.sets).reduce((a, b) => a + b, 0));
  const empty = $derived(ownedBoxes === 0 && Object.keys(inv.corrections).length === 0);
  const result = $derived(index ? checkAll(have, index, ALMOST) : null);
  const ownedNames = $derived(
    Object.entries(inv.sets)
      .map(([id, n]) => (n > 1 ? `${n}× ` : '') + (names[id] ?? id))
      .join(', ')
  );

  // The generated course on show, named by the address.
  const raw = $derived(page.url.searchParams.get('p'));
  const params = $derived(raw ? decodeParams(raw) : null);
  const generator = $derived(page.data.generatorEnabled !== false);
  let busy = $state(false);
  /** The visitor came for this course, so it stands above everything else. */
  let linked = $state(untrack(() => params !== null));
  let resultsTitle = $state<HTMLElement>();
  let making = $state<HTMLElement>();
  let boxesTitle: HTMLElement;

  $effect(() => {
    if (!params) linked = false;
  });

  onMount(() => {
    inv = loadInventory();
    saved = loadSaved();
    loaded = true;
    editing = empty;
    readHash();
    window.addEventListener('hashchange', readHash);
    fetch('/api/courses/index')
      .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
      .then(async (j: CourseIndex) => {
        index = j;
        // The part an address points to is only there now.
        await tick();
        if (window.location.hash === '#next') resultsTitle?.scrollIntoView();
        if (window.location.hash === '#new') making?.scrollIntoView();
      })
      .catch(() => (indexError = true));
    return () => window.removeEventListener('hashchange', readHash);
  });

  $effect(() => {
    if (loaded) saveInventory($state.snapshot(inv));
  });

  let saving = $state(false);
  let saved = $state.raw<SavedList | null>(null);
  const changed = $derived(!editing && !empty && outdated(saved, inv));

  function keepSaved(next: SavedList) {
    saved = next;
    storeSaved(next);
  }

  /** An inventory from an address or a file, until the visitor decides. */
  let shared = $state<Inventory | null>(null);
  let sharedNote = $state('');
  const sharedBoxes = $derived(
    shared ? Object.values(shared.sets).reduce((a, b) => a + b, 0) : 0
  );
  const sharedCorrections = $derived(shared ? Object.keys(shared.corrections).length : 0);

  function readHash() {
    if (window.location.hash === '#next') view = 'next';
    const found = inventoryFromHash(window.location.hash);
    if (found) offer(found);
  }

  function offer(found: Inventory) {
    saving = false;
    sharedNote = '';
    if (sameInventory(found, inv)) {
      sharedNote = m.build.shareSame;
      keepSaved(savedList(found));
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
    const taken = $state.snapshot(shared) as Inventory;
    inv = add ? addInventories($state.snapshot(inv) as Inventory, taken) : taken;
    if (!add) keepSaved(savedList(taken));
    sharedNote = m.build.shareTaken;
    editing = false;
    dropHash();
  }

  /** Folds the boxes and leads to what they can build. */
  async function showCourses() {
    editing = false;
    view = 'buildable';
    await tick();
    boxesTitle.scrollIntoView({ block: 'start' });
    resultsTitle?.focus({ preventScroll: true });
  }

  async function generate(wanted: GenerateParams) {
    linked = false;
    await goto(localPath(`/build?p=${encodeParams(wanted)}`, lang), {
      noScroll: true,
      keepFocus: true
    });
  }
</script>

<svelte:head>
  <!-- Runs before the page is drawn, so a returning visitor's folded boxes do not flash open. -->
  <script src={asset('/known-boxes.js')}></script>
</svelte:head>

{#snippet generated()}
  {#if params && raw}
    {#await import('$lib/components/GeneratedCourses.svelte')}
      <p class="notice" role="status">{m.generate.working}</p>
    {:then { default: GeneratedCourses }}
      <GeneratedCourses
        {raw}
        {params}
        kinds={data.placeable.map((p) => p.kind)}
        lead={!linked}
        bind:busy
      />
    {/await}
  {/if}
{/snippet}

{#if linked}
  <header>
    <h1 class="page-title">{m.generate.generated}</h1>
    <p class="page-lead">{m.generate.linkLead}</p>
  </header>
  {@render generated()}
  <h2 class="own-title">{m.generate.ownTitle}</h2>
{:else}
  <header class:known={loaded && !editing}>
    <h1 class="page-title">{m.build.title}</h1>
    <p class="page-lead">{m.build.lead}</p>
  </header>
{/if}
{#if raw && !params}
  <p class="error" role="alert">{m.generate.badLink}</p>
{/if}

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

<section class="boxes" class:waiting={!loaded} aria-labelledby="boxes-title">
  <div class="boxes-head" class:line={!editing}>
    <div>
      <h2 id="boxes-title" bind:this={boxesTitle}>
        {editing && empty ? m.build.first : m.build.boxes}
      </h2>
      {#if empty}
        <p>{m.build.firstText}</p>
      {:else}
        <p>{m.build.summary(ownedBoxes, ownedPieces)}</p>
        {#if !editing}<p class="names">{ownedNames}</p>{/if}
      {/if}
    </div>
    <div class="boxes-actions">
      <button
        type="button"
        class="pill save-toggle"
        disabled={!loaded}
        aria-expanded={saving}
        aria-controls="save-list"
        onclick={() => (saving = !saving)}
      >
        {empty ? m.build.loadTitle : m.build.saveTitle}
      </button>
      {#if !editing}
        <button type="button" class="pill change" onclick={() => (editing = true)}>
          {m.build.editBoxes}
        </button>
      {/if}
    </div>
  </div>
  <noscript>
    <p>
      {m.build.noscript}
      <a href={localPath('/courses', lang)}>{m.nav.courses}</a>,
      <a href={localPath('/sets', lang)}>{m.nav.sets}</a>
    </p>
  </noscript>
  {#if loaded}
    <SaveList
      {inv}
      {empty}
      bind:open={saving}
      {changed}
      onsave={() => keepSaved(savedList($state.snapshot(inv) as Inventory))}
      onload={offer}
      ondismiss={() => saved && keepSaved({ ...saved, quiet: true })}
    />
  {/if}
  {#if editing}
    <div class="editor">
      {#key loaded}<BoxEditor bind:inv sets={data.sets} />{/key}
      {#if !empty}
        <div class="done">
          <button type="button" class="pill primary" onclick={showCourses}>
            {result ? m.build.showCourses(result.buildable.length) : m.build.show}
          </button>
        </div>
      {/if}
    </div>
  {/if}
</section>

{#if loaded && !empty}
  <section class="results">
    {#if indexError}
      <p class="notice">{m.build.indexError}</p>
    {:else if !index || !result}
      <p class="notice">{m.build.loading}</p>
    {:else}
      <BuildableCourses {index} {result} {inv} sets={data.sets} bind:view bind:title={resultsTitle}>
        {#snippet action()}
          {#if generator}<a class="pill" href="#new">{m.build.makeNew}</a>{/if}
        {/snippet}
      </BuildableCourses>
    {/if}
  </section>

  {#if generator}
    <section class="new" id="new" aria-labelledby="new-title" bind:this={making}>
      <h2 id="new-title">{m.generate.title}</h2>
      <p class="new-lead">{m.generate.lead}</p>
      <GeneratorForm
        {inv}
        {have}
        placeable={data.placeable}
        start={params}
        {busy}
        again={!linked && params !== null}
        ongenerate={generate}
      />
    </section>
  {/if}
{/if}
{#if !linked}{@render generated()}{/if}

<style>
  h2 {
    margin: 0;
    font-size: clamp(1.35rem, 2.6vw, 1.7rem);
  }
  .own-title {
    margin-top: clamp(3rem, 6vw, 4.5rem);
    padding-top: 1.25rem;
    border-top: 1px solid var(--color-line);
    font-size: clamp(1.7rem, 4vw, 2.6rem);
  }
  .boxes {
    margin-top: 1.75rem;
    scroll-margin-top: 1rem;
  }
  :global(html.has-boxes) .waiting .editor {
    display: none;
  }
  .boxes-head p {
    margin: 0.2rem 0 0;
    color: var(--color-ink-soft);
  }
  .boxes-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem 1rem;
  }
  .boxes-head > div:first-child {
    flex: 1 1 18rem;
  }
  .line {
    padding: 0.9rem 1.1rem;
    border-radius: var(--radius-card);
    background: var(--color-brass-soft);
  }
  .line > div:first-child {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 0.9rem;
    min-width: 0;
  }
  .line h2 {
    font-size: 1.15rem;
  }
  .line p {
    color: var(--color-ink);
  }
  .line .names {
    display: -webkit-box;
    flex-basis: 100%;
    overflow: hidden;
    font-size: 0.95rem;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }
  .boxes-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .editor {
    margin-top: 1rem;
  }
  /* Always in reach while counting, above the tab bar on phones. */
  .done {
    position: sticky;
    z-index: 2;
    bottom: var(--tab-bar);
    margin-top: 1rem;
    padding: 0.7rem 0;
    border-top: 1px solid var(--color-line);
    background: var(--color-paper);
  }
  .results {
    margin-top: 2rem;
  }
  .new {
    margin-top: clamp(2.5rem, 5vw, 3.75rem);
    padding: clamp(1.1rem, 2.5vw, 1.75rem);
    border-radius: 18px;
    background: #e3eff0;
    scroll-margin-top: 1rem;
  }
  .new-lead {
    max-width: 44rem;
    margin: 0.4rem 0 0;
    color: var(--color-ink-soft);
  }
  .notice {
    margin: 1.25rem 0 0;
    color: var(--color-ink-soft);
  }
  .error {
    color: #8a1f17;
  }
  .incoming {
    margin-top: 1.5rem;
    padding: 1.1rem 1.2rem;
    border: 2px solid var(--color-ink);
    border-radius: var(--radius-card);
    background: var(--color-card);
  }
  .incoming h2 {
    font-size: 1.25rem;
  }
  .incoming p {
    margin: 0.35rem 0 0.9rem;
  }
  .incoming-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
  }
  .share-note:empty {
    display: none;
  }
  .share-note {
    margin: 1rem 0 0;
    font-weight: 650;
  }
  @media (max-width: 760px) {
    .known .page-lead {
      display: none;
    }
    .boxes {
      margin-top: 1rem;
    }
    .line {
      padding: 0.6rem 0.8rem;
    }
    .results {
      margin-top: 1.1rem;
    }
    .done .pill {
      width: 100%;
    }
    .boxes-actions .pill {
      padding: 0 0.8rem;
    }
  }
</style>
