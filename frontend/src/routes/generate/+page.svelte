<script lang="ts">
  import { goto, replaceState } from '$app/navigation';
  import { saveBlob } from '$lib/download';
  import { page } from '$app/state';
  import { onMount } from 'svelte';
  import CourseView from '$lib/components/CourseView.svelte';
  import BuildMode from '$lib/components/BuildMode.svelte';
  import { generatedKey } from '$lib/build-progress';
  import PiecePicker from '$lib/components/PiecePicker.svelte';
  import BuildSteps from '$lib/components/BuildSteps.svelte';
  import { loadInventory, partLabel, totalParts, type Inventory } from '$lib/inventory';
  import { tileChoices } from '$lib/pieces';
  import { piecePicture } from '$lib/pictures';
  import { pieceLabel } from '$lib/scene/names';
  import {
    SIZES,
    encodeParams,
    ownedCount,
    paramsFromInventory,
    randomSeed,
    requestCourses,
    type GenerateFailure,
    type GenerateResult,
    type Size
  } from '$lib/generator';
  import type { SceneResponse } from '$lib/scene/types';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  import type { Lang } from '$lib/i18n/lang';

  let { data } = $props();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));

  let inv = $state<Inventory | null>(null);
  let size = $state<Size>('medium');
  let required = $state<string[]>([]);
  let onlyMine = $state(true);
  let chosen = $state(0);
  let copied = $state(false);
  let busy = $state(false);
  let result = $state<GenerateResult | null>(null);
  let failure = $state<GenerateFailure | null>(null);
  let runFor = '';

  const boxes = $derived(inv ? Object.values(inv.sets).reduce((a, b) => a + b, 0) : 0);
  const hasInventory = $derived(!!inv && (boxes > 0 || Object.keys(inv.corrections).length > 0));
  const current = $derived(result?.courses[chosen] ?? null);
  const view = $derived<SceneResponse | null>(
    current
      ? {
          code: current.code,
          title: m.generate.suggestion(chosen + 1),
          scene: current.scene,
          marbles: current.marbles
        }
      : null
  );
  const parts = $derived(
    current
      ? Object.entries(current.parts)
          .filter(([, n]) => n > 0)
          .map(([part, n]) => ({ part, label: partLabel(part, lang), n }))
          .sort((a, b) => b.n - a.n || a.label.localeCompare(b.label))
      : []
  );
  const have = $derived(inv ? totalParts(inv, data.setContents) : {});
  const partsOf = $derived(new Map(data.placeable.map((p) => [p.kind, p.parts])));
  const placeable = $derived(
    tileChoices([...partsOf.keys()], lang).map((p) => {
      const owned = ownedCount(have, partsOf.get(p.slug) ?? []);
      const off = hasInventory && owned === 0;
      return {
        ...p,
        owned,
        off,
        note: off ? m.generate.notOwnedShort : hasInventory ? `×${owned}` : undefined
      };
    })
  );
  const ownedKinds = $derived(placeable.filter((p) => p.owned > 0).length);
  // Without counted boxes nothing is owned, so the list shows everything.
  const offered = $derived(
    onlyMine && hasInventory
      ? placeable.filter((p) => p.owned > 0 || required.includes(p.slug))
      : placeable
  );
  const chosenPieces = $derived(placeable.filter((p) => required.includes(p.slug)));
  const requiredMissing = $derived(chosenPieces.filter((p) => p.off));

  onMount(() => {
    inv = loadInventory();
    if (data.params) {
      size = data.params.size ?? 'medium';
      required = [...data.params.required];
    }
  });

  // Generating runs here in the browser whenever the address holds new
  // parameters, never during the server render.
  $effect(() => {
    const params = data.params;
    const key = params ? JSON.stringify(params) : '';
    if (!params || key === runFor) return;
    runFor = key;
    busy = true;
    failure = null;
    requestCourses(params).then((outcome) => {
      if (runFor !== key) return;
      busy = false;
      if ('result' in outcome) {
        result = outcome.result;
        // The address names the suggestion a shared link is about.
        const n = Math.trunc(Number(page.url.searchParams.get('s')));
        chosen = n >= 1 && n <= outcome.result.courses.length ? n - 1 : 0;
        replaceState(suggestionUrl(), page.state);
      } else {
        result = null;
        failure = outcome.failure;
      }
    });
  });

  function failureText(f: GenerateFailure): string {
    const piece = f.piece
      ? (placeable.find((p) => p.slug === f.piece)?.label ?? pieceLabel(f.piece, lang))
      : '';
    const g = m.generate;
    switch (f.error) {
      case 'cannot_place':
        return g.cannotPlace(piece);
      case 'not_in_stock':
        return g.notInStock(piece);
      case 'no_course':
        return g.noCourse;
      case 'busy':
      case 'rate_limited':
        return g.busy;
      case 'unreachable':
        return g.unreachable;
      default:
        return lang === 'en' && f.message ? f.message : g.failed;
    }
  }

  async function generate(event: SubmitEvent) {
    event.preventDefault();
    if (!inv) return;
    const p = encodeParams(paramsFromInventory(inv, required, size, randomSeed()));
    await goto(localPath(`/generate?p=${p}`, page.data.lang), { noScroll: true });
  }

  /**
   * Address of the suggestion on show. It names the generator version, so a
   * later version can say that it shows other courses. A link from an older
   * version stays as it is. The first suggestion needs no number.
   */
  function suggestionUrl(): URL {
    const url = new URL(window.location.href);
    if (result && !result.requested_version) url.searchParams.set('p', result.params);
    if (chosen > 0) url.searchParams.set('s', String(chosen + 1));
    else url.searchParams.delete('s');
    return url;
  }

  function choose(i: number) {
    chosen = i;
    replaceState(suggestionUrl(), page.state);
  }

  async function copyLink() {
    await navigator.clipboard.writeText(suggestionUrl().href);
    copied = true;
    setTimeout(() => (copied = false), 2000);
  }

  function download() {
    if (!current?.app_file) return;
    const bytes = Uint8Array.from(atob(current.app_file), (c) => c.charCodeAt(0));
    saveBlob(new Blob([bytes], { type: 'application/octet-stream' }), `${current.code}.course`);
  }
</script>

<header class="head">
  <h1 class="page-title">{m.generate.title}</h1>
  <p class="page-lead">{m.generate.lead}</p>
</header>

<form class="sheet form" method="get" onsubmit={generate}>
  <noscript>
    <p class="notice">
      {m.generate.noscript} <a href={localPath('/build', page.data.lang)}>{m.nav.build}</a>
    </p>
  </noscript>
  {#if inv && !hasInventory}
    <p class="notice">
      {m.generate.noBoxes} <a href={localPath('/build', page.data.lang)}>{m.generate.addBoxes}</a>
      {m.generate.thenBack}
    </p>
  {/if}

  <fieldset>
    <legend>{m.generate.size}</legend>
    <div class="sizes">
      {#each SIZES.map((v) => [v, ...m.generate.sizes[v]]) as [value, label, hint] (value)}
        <label class="size" class:on={size === value}>
          <input type="radio" name="size" {value} bind:group={size} />
          <strong>{label}</strong>
          <small>{hint}</small>
        </label>
      {/each}
    </div>
  </fieldset>

  {#if placeable.length}
    <fieldset>
      <legend>{m.generate.mustInclude} <small>{m.generate.optional}</small></legend>
      <div class="must">
        {#each chosenPieces as p (p.slug)}
          <button
            type="button"
            class="chosen"
            class:missing={p.off}
            aria-label={m.courses.dropPiece(p.label)}
            onclick={() => (required = required.filter((k) => k !== p.slug))}
          >
            {#if p.kind}
              <img src={piecePicture(p.kind)} alt="" width="480" height="360" />
            {/if}
            <span>{p.label}</span>
            <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
              <path d="M5 5l14 14M19 5L5 19" />
            </svg>
          </button>
        {/each}
        <PiecePicker
          pieces={offered}
          chosen={required}
          title={m.generate.mustInclude}
          text={m.generate.pickText}
          submit={() => m.generate.pickDone}
          onchoose={(kinds) => (required = kinds)}
        >
          {#snippet trigger()}{m.courses.choosePieces}{/snippet}
          {#snippet options()}
            {#if hasInventory}
              <label class="only-mine">
                <input type="checkbox" bind:checked={onlyMine} />
                {m.generate.onlyMine(ownedKinds, placeable.length)}
              </label>
            {/if}
          {/snippet}
        </PiecePicker>
      </div>
      {#if requiredMissing.length}
        <p class="missing-note">
          {m.generate.requiredMissing(requiredMissing.map((p) => p.label).join(', '))}
        </p>
      {/if}
    </fieldset>
  {/if}

  <div class="actions">
    <button class="pill primary" type="submit" disabled={!hasInventory || busy}>
      {busy ? m.generate.generating : result ? m.generate.again : m.generate.go}
    </button>
    {#if hasInventory}
      <small>{m.generate.using(boxes)}</small>
    {/if}
  </div>
</form>

<svelte:head>
  {#if data.params}<meta name="robots" content="noindex" />{/if}
</svelte:head>

{#if data.error}
  <p class="sheet error" role="alert">{data.error}</p>
{/if}
{#if failure}
  <p class="sheet error" role="alert">{failureText(failure)}</p>
{/if}
<div role="status">
  {#if busy && data.params}
    <p class="sheet notice">
      {data.params.size === 'xl' || data.params.size === 'xxl'
        ? m.generate.workingBig
        : m.generate.working}
    </p>
  {:else if result?.courses.length}
    <span class="sr-only">{m.generate.suggestions}: {result.courses.length}</span>
  {/if}
</div>
{#if result?.truncated}
  <p class="sheet notice">{m.generate.truncated}</p>
{/if}
{#if result?.requested_version}
  <p class="sheet notice">{m.generate.olderVersion}</p>
{/if}

{#if result}
  <section class="results">
    {#if result.courses.length === 0}
      <p class="sheet notice">{m.generate.noCourse}</p>
    {:else}
      <div class="tab-row" role="tablist" aria-label={m.generate.suggestions}>
        {#each result.courses as c, i (c.code)}
          <button role="tab" class="pill" aria-selected={i === chosen} onclick={() => choose(i)}>
            {m.generate.suggestion(i + 1)}
          </button>
        {/each}
      </div>

      {#if current && view}
        <div class="course-head">
          <div>
            <p class="generated">
              {m.generate.generated} · {m.generate.suggestion(chosen + 1)}
            </p>
            <p class="meta">{m.generate.labelNote}</p>
          </div>
          <div class="course-actions">
            {#key current.code}
              <BuildMode
                data={view}
                course={generatedKey(result.params, chosen + 1)}
                title={m.generate.suggestion(chosen + 1)}
                primary
              />
            {/key}
            <button type="button" class="pill" onclick={copyLink}>
              {copied ? m.generate.copied : m.generate.copy}
            </button>
            {#if current.app_file}
              <button type="button" class="pill" onclick={download}>{m.generate.download}</button>
            {/if}
          </div>
        </div>

        {#key current.code}
          <div class="bleed"><CourseView data={view} /></div>

          <section class="block">
            <h2>{m.generate.buildTitle}</h2>
            <BuildSteps data={view} />
          </section>
        {/key}

        <section class="block">
          <h2>{m.generate.parts}</h2>
          <ul class="parts sheet">
            {#each parts as p (p.part)}
              <li><span class="n">{p.n}</span> {p.label}</li>
            {/each}
          </ul>
        </section>
      {/if}
    {/if}
  </section>
{/if}

<style>
  .form {
    margin-top: 2.5rem;
    display: grid;
    gap: 1.75rem;
  }
  fieldset {
    border: 0;
    padding: 0;
    margin: 0;
  }
  legend {
    font: 750 1.2rem var(--font-display);
    margin-bottom: 0.6rem;
  }
  legend small {
    font: 400 0.9rem var(--font-sans);
    color: var(--color-ink-soft);
  }
  .sizes {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
  }
  .size {
    display: grid;
    min-width: 10rem;
    padding: 0.7rem 0.95rem;
    border: 1.5px solid var(--color-line);
    border-radius: var(--radius-control);
    background: var(--color-card);
    cursor: pointer;
  }
  .size:hover {
    border-color: var(--color-ink);
  }
  .size.on {
    border-color: var(--color-ink);
    background: var(--color-brass);
  }
  .size input {
    position: absolute;
    opacity: 0;
    width: 1px;
    height: 1px;
  }
  .size:focus-within {
    outline: 3px solid var(--color-accent);
    outline-offset: 2px;
  }
  .size small {
    color: var(--color-ink-soft);
  }
  .size.on small {
    color: inherit;
  }
  .must {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
  }
  .must :global(.pick),
  .chosen {
    display: inline-flex;
    align-items: center;
    gap: 0.6rem;
    min-height: 3.5rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font: 650 0.98rem var(--font-sans);
    text-align: left;
    cursor: pointer;
  }
  .must :global(.pick) {
    padding: 0 1.1rem;
  }
  .must :global(.pick:hover) {
    background: #e3eff0;
  }
  .chosen {
    padding: 4px 0.8rem 4px 4px;
    border-color: var(--color-ink);
    background: var(--color-brass);
  }
  .chosen img {
    width: 3.6rem;
    height: auto;
    aspect-ratio: 4 / 3;
    border-radius: 7px;
    background: var(--color-table);
  }
  .chosen svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.4;
  }
  .chosen.missing {
    border: 1.5px dashed #b3261e;
    background: var(--color-card);
    color: #8a1f17;
  }
  .missing-note {
    margin: 0.6rem 0 0;
    color: #8a1f17;
  }
  .only-mine {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    min-height: 44px;
    grid-column: 1 / -1;
    cursor: pointer;
  }
  .only-mine input {
    width: 1.1rem;
    height: 1.1rem;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.8rem;
  }
  .actions small {
    color: var(--color-ink-soft);
  }
  .notice,
  .error {
    margin: 0;
  }
  .error {
    margin-top: 1.5rem;
    border-top-color: #b3261e;
    color: #8a1f17;
  }
  .sheet.notice {
    margin-top: 1.5rem;
  }
  .results {
    margin-top: 2.5rem;
  }
  .tab-row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .course-head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: end;
    gap: 1rem;
    margin: 1.2rem 0 0.8rem;
  }
  .generated {
    margin: 0;
    font: 750 1.3rem var(--font-display);
  }
  .meta {
    margin: 0.2rem 0 0;
    color: var(--color-ink-soft);
  }
  .course-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .block {
    margin-top: clamp(2.5rem, 5vw, 4rem);
  }
  .block h2 {
    font-size: clamp(1.6rem, 3vw, 2.2rem);
    margin: 0 0 1rem;
    padding-top: 0.8rem;
    border-top: 1px solid var(--color-line);
  }
  .parts {
    list-style: none;
    margin: 0;
    columns: 16rem;
    column-gap: 2rem;
  }
  .parts li {
    break-inside: avoid;
    padding: 0.3rem 0;
    border-bottom: 1px solid var(--color-line);
  }
  .n {
    display: inline-block;
    min-width: 2.6rem;
    font-weight: 750;
  }
</style>
