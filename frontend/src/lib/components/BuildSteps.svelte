<script lang="ts">
  import { loadModels } from '$lib/scene/models';
  import { onMount, untrack } from 'svelte';
  import type { SceneResponse } from '$lib/scene/types';
  import type { CourseView } from '$lib/scene/render';
  import { buildSteps } from '$lib/scene/steps';
  import { buildMode } from '$lib/build-mode.svelte';
  import FullScreenIcon from '$lib/components/FullScreenIcon.svelte';
  import SmallPiece from '$lib/components/SmallPiece.svelte';
  import { localPath } from '$lib/i18n/links';
  import { piecePath } from '$lib/pieces';
  import { pieceLabel } from '$lib/scene/names';
  import SliceSlider from '$lib/components/SliceSlider.svelte';
  import CoursePlan from '$lib/components/CoursePlan.svelte';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import type { Lang } from '$lib/i18n/lang';

  let {
    data,
    print
  }: {
    data: SceneResponse;
    /** Address of the page to print, where there is one. */
    print?: string;
  } = $props();

  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));
  const steps = $derived(buildSteps(data.scene, lang));
  let step = $state(0);
  let host: HTMLDivElement;
  let view = $state<CourseView | null>(null);
  let level = $state(0);
  let showList = $state(false);
  const current = $derived(steps[step]);
  // Everything placed up to and including the current step, for the plan.
  const builtTiles = $derived(new Set(steps.slice(0, step + 1).flatMap((s) => s.tiles)));
  const builtRails = $derived(new Set(steps.slice(0, step + 1).flatMap((s) => s.rails)));
  const markedTiles = $derived(new Set(current?.tiles ?? []));

  function go(to: number) {
    step = Math.max(0, Math.min(steps.length - 1, to));
    view?.setStep(step);
    // Keep the step in the address so a build can be resumed later.
    const url = new URL(window.location.href);
    url.searchParams.set('step', String(step + 1));
    history.replaceState(history.state, '', url);
  }

  onMount(() => {
    const fromUrl = Number(new URL(window.location.href).searchParams.get('step'));
    if (fromUrl >= 1) step = Math.min(steps.length - 1, fromUrl - 1);
    else step = buildMode.step ?? 0;
  });

  // Goes on where the full-screen build stopped.
  $effect(() => {
    if (!buildMode.open) return;
    return () => {
      step = buildMode.step ?? untrack(() => step);
    };
  });

  // Gives the WebGL context back while the build mode covers the page.
  $effect(() => {
    if (!buildMode.open) return untrack(watch);
  });

  function watch() {
    let disposed = false;
    let created: CourseView | null = null;
    // The 3D view starts when the section scrolls into sight, so the page
    // does not pay for two WebGL scenes up front.
    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((e) => e.isIntersecting)) return;
        observer.disconnect();
        loadModels(data.scene).catch(() => {});
        import('$lib/scene/render').then((render) => {
          if (disposed || !render.webglAvailable()) return;
          created = render.createCourseView(host, data, {
            autoplay: false,
            steps,
            slice: true,
            onSlice: (shown) => (level = shown)
          });
          level = created.levels;
          created.setStep(step);
          view = created;
        });
      },
      // Start a little before the view scrolls in, so it is never caught empty.
      { rootMargin: '400px 0px' }
    );
    observer.observe(host);
    return () => {
      disposed = true;
      observer.disconnect();
      created?.dispose();
      view = null;
    };
  }
</script>

<div class="start">
  <p>{m.steps.card(steps.length)}</p>
  {#if buildMode.start}
    <button type="button" class="pill primary" onclick={() => buildMode.start?.()}>
      <FullScreenIcon />
      {buildMode.step === null ? m.mode.open : m.mode.resume(buildMode.step + 1)}
    </button>
  {/if}
  {#if print}<a class="pill" href={print}>{m.print.link}</a>{/if}
</div>

<div class="build">
  <div class="stage-wrap">
    <div class="picture">
      <div class="stage" bind:this={host} role="img" aria-label={m.steps.stageAria(step + 1)}></div>
      {#if view?.levels}<SliceSlider {view} {level} />{/if}
      {#if buildMode.start}
        <button type="button" class="full" onclick={() => buildMode.start?.(step)}>
          <FullScreenIcon />
          {m.steps.fullScreen}
        </button>
      {/if}
    </div>
    {#if view}
      <p class="hint" aria-hidden="true">
        <span class="fine">{m.view.hintFine}</span>
        <span class="coarse">{m.view.hintCoarse}</span>
      </p>
    {/if}
    <div class="nav">
      <button type="button" onclick={() => go(step - 1)} disabled={step === 0}>
        {m.common.back}
      </button>
      <label class="slider">
        <span class="sr-only">{m.steps.stepLabel}</span>
        <input
          type="range"
          min="0"
          max={steps.length - 1}
          value={step}
          oninput={(e) => go(Number((e.target as HTMLInputElement).value))}
        />
      </label>
      <button
        type="button"
        class="next"
        onclick={() => go(step + 1)}
        disabled={step === steps.length - 1}
      >
        {m.common.next}
      </button>
    </div>
  </div>
  <div class="panel sheet" aria-live="polite">
    <p class="count">{m.steps.stepOf(step + 1, steps.length)}</p>
    <h3>{current?.title}</h3>
    {#if current?.placements.length}
      <ol class="placements">
        {#each current.placements as p, i (p.tile)}
          <li>
            <span class="step-badge">{i + 1}</span>
            <span>
              <strong>{p.label}</strong>{#if p.stack}<small class="on">
                  {p.tile < 0 ? m.steps.of : m.steps.on}
                  {p.stack}
                </small>{/if}
            </span>
          </li>
        {/each}
      </ol>
    {/if}
    <div class="step-plan" aria-label={m.steps.topView}>
      <CoursePlan {data} built={builtTiles} {builtRails} marked={markedTiles} compact />
    </div>
    <details class="take">
      <summary>{m.steps.partsForStep}</summary>
      <ul class="parts">
        {#each current?.parts ?? [] as p (p.label)}
          {@const name = p.kind ? pieceLabel(p.kind) : ''}
          {@const path = piecePath(name)}
          <li>
            <span class="n">{p.count}×</span>
            {#if name}<SmallPiece label={name} />{/if}
            {#if path}
              <!-- In a tab of its own, so that the build stays where it is. -->
              <a href={localPath(path, lang)} target="_blank">
                {p.label}<span class="sr-only"> {m.steps.newTab}</span>
              </a>
            {:else}
              {p.label}
            {/if}
          </li>
        {/each}
      </ul>
    </details>
    <button
      type="button"
      class="pill show-all"
      aria-expanded={showList}
      onclick={() => (showList = !showList)}
    >
      {showList ? m.steps.hideAll : m.steps.showAll}
    </button>
  </div>
</div>

{#if showList}
  <ol class="all">
    {#each steps as s, i (i)}
      <li>
        <button type="button" class="step-link" onclick={() => go(i)}>
          <strong>{m.steps.stepN(i + 1)}</strong>
          {s.title}
        </button>
        <span class="step-parts">{s.parts.map((p) => `${p.count}× ${p.label}`).join(', ')}</span>
      </li>
    {/each}
  </ol>
{/if}

<noscript>
  <ol class="all">
    {#each steps as s, i (i)}
      <li>
        <strong>{m.steps.stepN(i + 1)}</strong>
        {s.title}: {s.parts.map((p) => `${p.count}× ${p.label}`).join(', ')}
      </li>
    {/each}
  </ol>
</noscript>

<style>
  .start {
    display: none;
  }
  .build {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 22rem;
    gap: 1.25rem;
    align-items: start;
  }
  .stage-wrap {
    position: relative;
    background: var(--color-table);
    border-radius: var(--radius-control);
    overflow: hidden;
  }
  .picture {
    position: relative;
  }
  .stage {
    height: min(64vh, 600px);
    min-height: 320px;
    touch-action: pan-y;
    cursor: grab;
  }
  .stage:active {
    cursor: grabbing;
  }
  .stage :global(canvas) {
    display: block;
    width: 100%;
    height: 100%;
  }
  .full {
    position: absolute;
    top: 0.6rem;
    right: 0.6rem;
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    min-height: 44px;
    padding: 0 0.85rem;
    border: 0;
    border-radius: var(--radius-control);
    background: var(--color-accent);
    color: var(--color-ink);
    font: 700 0.95rem var(--font-sans);
    cursor: pointer;
  }
  .hint {
    max-width: calc(100% - 10.5rem);
    position: absolute;
    top: 0.75rem;
    left: 0.75rem;
    margin: 0;
    padding: 0.25rem 0.55rem;
    border-radius: var(--radius-control);
    background: var(--color-overlay);
    color: var(--color-table-soft);
    font-size: 0.8rem;
    pointer-events: none;
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.6rem 0.75rem;
    border-top: 1px solid rgb(255 255 255 / 0.07);
  }
  .nav button {
    font: 650 0.95rem/1 var(--font-sans);
    min-height: 44px;
    padding: 0 1.05rem;
    border-radius: var(--radius-control);
    border: 1.5px solid rgb(255 255 255 / 0.35);
    background: transparent;
    color: var(--color-table-ink);
    cursor: pointer;
  }
  .nav .next {
    background: var(--color-accent);
    border-color: var(--color-accent);
    color: var(--color-ink);
  }
  .nav button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .nav button:focus-visible {
    outline: 3px solid var(--color-brass);
    outline-offset: 2px;
  }
  .slider {
    flex: 1;
  }
  .slider input {
    width: 100%;
    accent-color: var(--color-brass);
  }
  .count {
    margin: 0;
    color: var(--color-ink);
    font: 800 1.05rem var(--font-display);
  }
  .panel h3 {
    margin: 0.2rem 0 0.8rem;
    font-size: 1.5rem;
    line-height: 1.1;
  }
  .placements {
    list-style: none;
    margin: 0 0 0.75rem;
    padding: 0;
    display: grid;
    gap: 0.5rem;
  }
  .placements li {
    display: flex;
    gap: 0.6rem;
    align-items: baseline;
  }
  .placements .on {
    margin-left: 0.35em;
  }
  .placements small {
    color: var(--color-ink-soft);
  }
  .step-badge {
    flex-shrink: 0;
    display: inline-grid;
    place-items: center;
    width: 1.6rem;
    height: 1.6rem;
    border-radius: 50%;
    background: var(--color-brass);
    color: var(--color-ink);
    font: 700 0.95rem var(--font-display);
  }
  .take summary {
    cursor: pointer;
    color: var(--color-ink-soft);
    margin-bottom: 0.4rem;
  }
  .parts {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.3rem;
  }
  .parts li {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    min-height: 2.75rem;
  }
  .n {
    display: inline-block;
    min-width: 2.2rem;
    font-weight: 600;
    color: var(--color-accent-strong);
  }
  .show-all {
    margin-top: 1rem;
  }
  .all {
    margin: 1.25rem 0 0;
    padding-left: 0;
    list-style: none;
    display: grid;
    gap: 0.5rem;
  }
  .step-link {
    min-height: 32px;
    border: 0;
    padding: 0;
    background: none;
    color: var(--color-link);
    font-weight: 650;
    text-align: left;
    text-decoration: underline 1.5px;
    text-underline-offset: 0.2em;
    cursor: pointer;
  }
  .step-parts {
    display: block;
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  @media (max-width: 900px) {
    .build {
      grid-template-columns: 1fr;
    }
  }
  /* Phones have no room for picture and list side by side. There the build
     has the whole screen. */
  @media (max-width: 760px) {
    .build {
      display: none;
    }
    .start {
      display: grid;
      gap: 0.8rem;
      padding: 1rem;
      border-radius: var(--radius-control);
      background: var(--color-card);
    }
    .start p {
      margin: 0;
    }
    .start .pill {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 0.45rem;
      min-height: 3rem;
    }
  }
  @media print {
    .stage-wrap,
    .show-all {
      display: none;
    }
  }
  .coarse {
    display: none;
  }
  @media (pointer: coarse) {
    .fine {
      display: none;
    }
    .coarse {
      display: inline;
    }
  }
  .step-plan {
    margin: 0.5rem 0 0.75rem;
  }
</style>
