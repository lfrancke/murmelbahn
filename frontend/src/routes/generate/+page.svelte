<script lang="ts">
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { onMount } from 'svelte';
  import CourseView from '$lib/components/CourseView.svelte';
  import BuildSteps from '$lib/components/BuildSteps.svelte';
  import { loadInventory, partLabel, type Inventory } from '$lib/inventory';
  import { pieceLabel } from '$lib/scene/names';
  import {
    encodeParams,
    paramsFromInventory,
    randomSeed,
    requestCourses,
    type GenerateFailure,
    type GenerateResult,
    type Size
  } from '$lib/generator';
  import type { SceneResponse } from '$lib/scene/types';

  let { data } = $props();

  let inv = $state<Inventory | null>(null);
  let size = $state<Size>('medium');
  let required = $state<string[]>([]);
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
      ? { code: current.code, title: current.code, scene: current.scene, marbles: current.marbles }
      : null
  );
  const parts = $derived(
    current
      ? Object.entries(current.parts)
          .filter(([, n]) => n > 0)
          .map(([part, n]) => ({ part, label: partLabel(part), n }))
          .sort((a, b) => b.n - a.n || a.label.localeCompare(b.label))
      : []
  );
  const placeable = $derived(
    [...data.placeable].sort((a, b) => pieceLabel(a).localeCompare(pieceLabel(b)))
  );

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
        chosen = 0;
      } else {
        result = null;
        failure = outcome.failure;
      }
    });
  });

  function failureText(f: GenerateFailure): string {
    const piece = f.piece ? pieceLabel(f.piece) : '';
    switch (f.error) {
      case 'cannot_place':
        return `The generator cannot place a ${piece} yet.`;
      case 'not_in_stock':
        return `Your boxes have no ${piece} to spare.`;
      case 'no_course':
        return 'No course passed the checks with these boxes and pieces. Try a smaller size, fewer required pieces, or add a box.';
      case 'timed_out':
        return 'Generating took too long. Try a smaller course.';
      case 'busy':
      case 'rate_limited':
        return 'The generator is busy. Try again in a few seconds.';
      case 'unreachable':
        return 'The generator could not be reached. Try again in a moment.';
      default:
        return f.message || 'Something went wrong while generating.';
    }
  }

  async function generate(event: SubmitEvent) {
    event.preventDefault();
    if (!inv) return;
    const p = encodeParams(paramsFromInventory(inv, required, size, randomSeed()));
    await goto(`/generate?p=${p}`, { noScroll: true });
  }

  function toggle(kind: string) {
    required = required.includes(kind) ? required.filter((k) => k !== kind) : [...required, kind];
  }

  async function copyLink() {
    await navigator.clipboard.writeText(page.url.href);
    copied = true;
    setTimeout(() => (copied = false), 2000);
  }

  function download() {
    if (!current?.app_file) return;
    const bytes = Uint8Array.from(atob(current.app_file), (c) => c.charCodeAt(0));
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([bytes], { type: 'application/octet-stream' }));
    a.download = `${current.code}.course`;
    a.click();
    URL.revokeObjectURL(a.href);
  }
</script>

<header class="head">
  <p class="kicker">Generate</p>
  <h1>A new course from your boxes</h1>
  <p class="lead">
    Pick a size and the pieces you want in it. Every suggestion is checked in our simulation: the
    parts are in your boxes, no rail runs through a piece, and every marble reaches the finish.
  </p>
</header>

<form class="sheet form" method="get" onsubmit={generate}>
  <noscript>
    <p class="notice">
      Generating uses the boxes you counted on <a href="/build">What can I build?</a>, which this
      browser keeps for you. That needs JavaScript.
    </p>
  </noscript>
  {#if inv && !hasInventory}
    <p class="notice">
      You have not counted any boxes yet. <a href="/build">Add your boxes</a> first, then come back.
    </p>
  {/if}

  <fieldset>
    <legend>Size</legend>
    <div class="sizes">
      {#each [['small', 'Small', 'about 8 pieces'], ['medium', 'Medium', 'about 12 pieces'], ['large', 'Large', 'about 18 pieces']] as [value, label, hint] (value)}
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
      <legend>Must include <small>(optional)</small></legend>
      <div class="chips">
        {#each placeable as kind (kind)}
          <button
            type="button"
            class="chip"
            aria-pressed={required.includes(kind)}
            onclick={() => toggle(kind)}>{pieceLabel(kind)}</button
          >
        {/each}
      </div>
    </fieldset>
  {/if}

  <div class="actions">
    <button class="pill primary" type="submit" disabled={!hasInventory || busy}>
      {busy ? 'Generating…' : result ? 'Generate new ones' : 'Generate'}
    </button>
    {#if hasInventory}
      <small>Using {boxes} {boxes === 1 ? 'box' : 'boxes'} from What can I build?</small>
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
{#if busy && data.params}
  <p class="sheet notice" role="status">Generating courses from your boxes…</p>
{/if}
{#if result?.requested_version}
  <p class="sheet notice">
    This link was made with an older version of the generator, so it now shows different courses.
  </p>
{/if}

{#if result}
  <section class="results" aria-live="polite">
    {#if result.courses.length === 0}
      <p class="sheet notice">
        No course passed the checks with these boxes and pieces. Try a smaller size, fewer required
        pieces, or add a box.
      </p>
    {:else}
      <div class="tab-row" role="tablist" aria-label="Suggestions">
        {#each result.courses as c, i (c.code)}
          <button
            role="tab"
            class="pill"
            class:primary={i === chosen}
            aria-selected={i === chosen}
            onclick={() => (chosen = i)}>Suggestion {i + 1}</button
          >
        {/each}
      </div>

      {#if current && view}
        <div class="course-head">
          <div>
            <p class="kicker">Generated course <span class="code">{current.code}</span></p>
            <p class="meta">
              The label is for telling suggestions apart. To come back to this course, keep the
              link: "Copy link" brings back exactly this course.
            </p>
          </div>
          <div class="course-actions">
            <button type="button" class="pill" onclick={copyLink}
              >{copied ? 'Link copied' : 'Copy link'}</button
            >
            {#if current.app_file}
              <button type="button" class="pill" onclick={download}
                >Download for the GraviTrax app</button
              >
            {/if}
          </div>
        </div>

        {#key current.code}
          <div class="bleed"><CourseView data={view} /></div>

          <section class="block">
            <h2>Build it step by step</h2>
            <BuildSteps data={view} />
          </section>
        {/key}

        <section class="block">
          <h2>Parts</h2>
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
  .head {
    max-width: 46rem;
  }
  h1 {
    margin: 0.2rem 0 0.5rem;
    font-size: clamp(2.2rem, 5vw, 3.6rem);
    line-height: 1;
  }
  .lead {
    color: var(--color-ink-soft);
    margin: 0;
  }
  .form {
    margin-top: 1.5rem;
    padding: 1.2rem 1.4rem;
    display: grid;
    gap: 1.2rem;
  }
  fieldset {
    border: 0;
    padding: 0;
    margin: 0;
  }
  legend {
    font: 700 1.15rem var(--font-display);
    margin-bottom: 0.5rem;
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
    min-width: 9rem;
    padding: 0.6rem 0.9rem;
    border: 1px solid var(--color-line);
    border-radius: 0.8rem;
    cursor: pointer;
  }
  .size.on {
    border-color: var(--color-accent-strong);
    box-shadow: inset 0 0 0 1px var(--color-accent-strong);
  }
  .size input {
    position: absolute;
    opacity: 0;
    width: 1px;
    height: 1px;
  }
  .size:focus-within {
    outline: 3px solid var(--color-accent-strong);
    outline-offset: 2px;
  }
  .size small {
    color: var(--color-ink-soft);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }
  .chip {
    min-height: 44px;
    padding: 0 0.9rem;
    border-radius: 999px;
    border: 1px solid var(--color-line);
    background: var(--color-card);
    color: var(--color-ink);
    cursor: pointer;
  }
  .chip[aria-pressed='true'] {
    background: var(--color-ink);
    border-color: var(--color-ink);
    color: var(--color-paper);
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
    margin-top: 1rem;
    padding: 0.9rem 1.1rem;
    border-color: #e3b4ae;
    color: #8a1f17;
  }
  .results {
    margin-top: 2rem;
  }
  .results > .notice {
    padding: 0.9rem 1.1rem;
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
  .code {
    letter-spacing: 0.16em;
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
    margin-top: 2rem;
  }
  .block h2 {
    font-size: 1.6rem;
    margin: 0 0 0.75rem;
  }
  .parts {
    list-style: none;
    margin: 0;
    padding: 1rem 1.2rem;
    columns: 16rem;
  }
  .parts li {
    break-inside: avoid;
    padding: 0.15rem 0;
  }
  .n {
    display: inline-block;
    min-width: 2.4rem;
    font-weight: 600;
    color: var(--color-accent-strong);
  }
</style>
