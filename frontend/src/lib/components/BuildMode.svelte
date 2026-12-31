<script lang="ts">
  import { loadModels } from '$lib/scene/models';
  import { onMount, tick, untrack } from 'svelte';
  import { goto, pushState, replaceState } from '$app/navigation';
  import { page } from '$app/state';
  import Confetti from '$lib/components/Confetti.svelte';
  import FullScreenIcon from '$lib/components/FullScreenIcon.svelte';
  import { localPath } from '$lib/i18n/links';
  import { piecePath } from '$lib/pieces';
  import SmallPiece from '$lib/components/SmallPiece.svelte';
  import { smallPiecePicture } from '$lib/pictures';
  import { pieceKind } from '$lib/set-page';
  import { pieceLabel } from '$lib/scene/names';
  import SliceSlider from '$lib/components/SliceSlider.svelte';
  import CoursePlan from '$lib/components/CoursePlan.svelte';
  import { buildMode, keepAwake } from '$lib/build-mode.svelte';
  import { clearProgress, loadProgress, saveProgress, stepsHash } from '$lib/build-progress';
  import { t } from '$lib/i18n/messages';
  import type { Lang } from '$lib/i18n/lang';
  import type { CourseView } from '$lib/scene/render';
  import { routeSummary } from '$lib/scene/route';
  import { allParts, buildSteps, stepItems, type StepItem } from '$lib/scene/steps';
  import type { SceneResponse } from '$lib/scene/types';

  let {
    data,
    course,
    title,
    primary = false
  }: {
    data: SceneResponse;
    /** Names the course in the browser's storage. */
    course: string;
    title: string;
    primary?: boolean;
  } = $props();

  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));
  const steps = $derived(buildSteps(data.scene, lang));
  const items = $derived(steps.map((s) => stepItems(data.scene, s, lang)));
  const everything = $derived(allParts(steps));
  const hash = $derived(stepsHash(items));
  const total = $derived(items.flat().reduce((n, i) => n + i.count, 0));

  let screen = $state<'gather' | 'step' | 'done'>('gather');
  let step = $state(0);
  let placed = $state<string[]>([]);
  let gathered = $state<string[]>([]);
  let resumable = $state(false);

  const now = $derived(items[step] ?? []);
  const placedCount = $derived(
    items.flat().reduce((n, i) => n + (placed.includes(i.key) ? i.count : 0), 0)
  );
  const stepDone = $derived(now.every((i) => placed.includes(i.key)));
  const openStep = $derived(items.findIndex((s) => s.some((i) => !placed.includes(i.key))));
  const openCount = $derived(total - placedCount);
  const canRoll = $derived(routeSummary(data, lang).rollable);

  const builtTiles = $derived(new Set(steps.slice(0, step + 1).flatMap((s) => s.tiles)));
  const builtRails = $derived(new Set(steps.slice(0, step + 1).flatMap((s) => s.rails)));
  const newTiles = $derived(new Set(steps[step]?.tiles ?? []));

  let dialog: HTMLDialogElement;
  let host = $state<HTMLDivElement | null>(null);
  let list = $state<HTMLElement | null>(null);
  let doneHeading = $state<HTMLElement | null>(null);
  let view = $state.raw<CourseView | null>(null);
  let level = $state(0);
  let following = $state<number | null>(null);
  let noModel = $state(false);
  let plan = $state(false);
  let playing = $state(false);
  let isOpen = $state(false);
  // Opened from the page, so going back in the browser returns to it.
  let pushed = false;
  // Kept while the mode is open, so every step has its pictures without a network.
  const pictures: HTMLImageElement[] = [];

  function remember() {
    saveProgress(course, hash, { step, placed: [...placed], gathered: [...gathered] });
    resumable = true;
  }

  function restore() {
    const saved = loadProgress(course, hash);
    step = Math.min(saved?.step ?? 0, steps.length - 1);
    placed = saved?.placed ?? [];
    gathered = saved?.gathered ?? [];
    resumable = !!saved && (saved.step > 0 || saved.placed.length > 0);
  }

  function address(open: boolean): URL {
    const url = new URL(window.location.href);
    if (open) url.searchParams.set('build', '1');
    else url.searchParams.delete('build');
    return url;
  }

  function open() {
    if (isOpen) return;
    pushed = true;
    pushState(address(true), { ...page.state, building: true });
    show();
  }

  function start(at?: number) {
    open();
    if (at !== undefined) go(at);
  }

  /** English name of the piece in a row, for its picture. */
  function pictured(label: string): string | null {
    const kind = steps[step].parts.find((p) => p.label === label)?.kind;
    return kind ? pieceLabel(kind) : null;
  }

  function show() {
    restore();
    screen = resumable ? 'step' : 'gather';
    plan = false;
    isOpen = true;
    for (const part of everything) {
      const kind = part.kind && pieceKind(pieceLabel(part.kind));
      if (!kind) continue;
      const picture = new Image();
      picture.src = smallPiecePicture(kind);
      pictures.push(picture);
    }
    buildMode.open = true;
    dialog.showModal();
  }

  /** Closes through the browser's history, so Back never reopens the mode. */
  function close() {
    if (pushed) history.back();
    else {
      replaceState(address(false), {});
      hide();
    }
  }

  function hide() {
    if (!isOpen) return;
    isOpen = false;
    pictures.length = 0;
    pushed = false;
    if (finished()) forget();
    buildMode.open = false;
    dialog.close();
  }

  onMount(() => {
    restore();
    buildMode.start = start;
    // A reload keeps the address, and with it the mode.
    if (new URL(window.location.href).searchParams.has('build')) {
      // The router takes state changes only once it has started.
      tick().then(show);
    }
    return () => {
      buildMode.open = false;
      if (buildMode.start === start) {
        buildMode.start = null;
        buildMode.step = null;
      }
    };
  });

  $effect(() => {
    // Going back changes one of the two: the state after opening from the
    // page, the address after a reload.
    const building = page.state.building;
    const query = page.url.search;
    untrack(() => {
      const named = new URLSearchParams(window.location.search).has('build');
      if (isOpen && !building && !named && query !== null) hide();
    });
  });

  $effect(() => {
    buildMode.step = resumable ? step : null;
  });

  $effect(() => {
    if (!isOpen) return;
    return keepAwake();
  });

  $effect(() => {
    if (!isOpen || !host) return;
    const target = host;
    return untrack(() => {
      let gone = false;
      let created: CourseView | null = null;
      loadModels(data.scene).catch(() => {});
      import('$lib/scene/render').then((render) => {
        if (gone) return;
        if (!render.webglAvailable()) {
          noModel = true;
          plan = true;
          return;
        }
        created = render.createCourseView(target, data, {
          autoplay: false,
          fullscreen: true,
          steps,
          slice: true,
          onSlice: (shown, marble) => {
            level = shown;
            following = marble;
            // No list here to switch the route off again.
            if (marble === null) view?.highlightRoute(null);
          },
          onMarble: (marble) => follow(marble),
          onPlayingChange: (p) => (playing = p)
        });
        level = created.levels;
        following = null;
        view = created;
        showInModel();
      });
      return () => {
        gone = true;
        created?.dispose();
        view = null;
      };
    });
  });

  function follow(marble: number) {
    const next = following === marble ? null : marble;
    view?.highlightRoute(next);
    view?.follow(next);
  }

  function showInModel() {
    view?.pointOut([]);
    if (screen !== 'done') view?.pause();
    view?.setStep(screen === 'step' ? step : null);
    if (screen !== 'step') view?.resetCamera();
  }

  function go(to: number) {
    screen = 'step';
    step = Math.max(0, Math.min(steps.length - 1, to));
    remember();
    showInModel();
    list?.scrollTo({ top: 0 });
  }

  function next() {
    // Whoever does not tick pieces off says with Next that the step is built.
    // Once some are ticked, the open ones are left open on purpose.
    if (!now.some((i) => placed.includes(i.key))) placed = [...placed, ...now.map((i) => i.key)];
    if (step < steps.length - 1) return go(step + 1);
    screen = 'done';
    remember();
    showInModel();
    list?.scrollTo({ top: 0 });
    // The button that had the focus is gone.
    tick().then(() => doneHeading?.focus());
    if (openCount > 0 || noModel) return;
    plan = false;
    if (canRoll && !matchMedia('(prefers-reduced-motion: reduce)').matches) view?.play();
  }

  /** On to what else can be built. The page of generated courses has it already. */
  function findNext() {
    const path = localPath('/build', lang);
    if (page.url.pathname === path) return close();
    if (finished()) clearProgress(course);
    goto(path, { replaceState: true });
  }

  function back() {
    if (screen === 'done') go(steps.length - 1);
    else if (step > 0) go(step - 1);
    else openGather();
  }

  function openGather() {
    screen = 'gather';
    showInModel();
    list?.scrollTo({ top: 0 });
  }

  function toggle(item: StepItem) {
    placed = placed.includes(item.key)
      ? placed.filter((k) => k !== item.key)
      : [...placed, item.key];
    view?.pointOut(item.spots);
    remember();
  }

  function toggleGathered(label: string) {
    gathered = gathered.includes(label)
      ? gathered.filter((l) => l !== label)
      : [...gathered, label];
    saveProgress(course, hash, { step, placed: [...placed], gathered: [...gathered] });
  }

  /** Nothing left to go on with, so the next time starts from the beginning. */
  const finished = () => screen === 'done' && openCount === 0;

  function forget() {
    clearProgress(course);
    step = 0;
    placed = [];
    gathered = [];
    resumable = false;
  }

  function startOver() {
    forget();
    openGather();
  }

  function onKey(e: KeyboardEvent) {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    // The model and its slider move with the arrow keys while they have the focus.
    if ((e.target as Element).matches('canvas, input[type="range"]')) return;
    if (screen === 'step' && e.key === 'ArrowRight') next();
    else if (screen === 'step' && e.key === 'ArrowLeft') back();
    else return;
    e.preventDefault();
  }
</script>

<button type="button" class="pill launch" class:primary onclick={open}>
  <FullScreenIcon />
  {resumable ? m.mode.resume(step + 1) : m.mode.open}
</button>

{#snippet about(name: string, label: string)}
  {@const path = piecePath(name)}
  {#if path}
    <!-- In a tab of its own, so that the build stays where it is. -->
    <a
      class="about"
      href={localPath(path, lang)}
      target="_blank"
      aria-label={`${m.mode.about(label)} ${m.steps.newTab}`}
    >
      <svg aria-hidden="true" viewBox="0 0 20 20" width="20" height="20">
        <circle cx="10" cy="10" r="8.5" />
        <path d="M10 9v5.5M10 5.4v1.8" />
      </svg>
    </a>
  {/if}
{/snippet}

<dialog
  bind:this={dialog}
  class="mode"
  class:gather={screen === 'gather'}
  aria-label={m.mode.dialog(title)}
  onkeydown={onKey}
  oncancel={(e) => {
    e.preventDefault();
    close();
  }}
  onclose={() => {
    // The browser may close a dialog on its own on a second Esc.
    if (isOpen) close();
  }}
>
  {#if isOpen}
    <header>
      <p class="how-far">
        <strong>{title}</strong>
        <span>{m.mode.placed(placedCount, total)}</span>
      </p>
      {#if screen === 'step'}
        <button type="button" class="pill tool" onclick={openGather}>{m.mode.parts}</button>
      {/if}
      <button type="button" class="pill tool" onclick={close}>{m.mode.close}</button>
      <div class="bar" aria-hidden="true">
        <span style:width={`${(100 * placedCount) / Math.max(total, 1)}%`}></span>
      </div>
    </header>

    <div class="stage">
      <div
        class="model"
        class:away={plan}
        bind:this={host}
        role="img"
        aria-label={screen === 'step' ? m.steps.stageAria(step + 1) : title}
      ></div>
      {#if plan}
        <div class="flat">
          <CoursePlan
            {data}
            built={screen === 'step' ? builtTiles : undefined}
            builtRails={screen === 'step' ? builtRails : undefined}
            marked={screen === 'step' ? newTiles : undefined}
            compact
          />
          {#if noModel}<p>{m.mode.noModel}</p>{/if}
        </div>
      {/if}
      {#if screen === 'done' && openCount === 0}<Confetti />{/if}
      {#if view?.levels && !plan}
        <SliceSlider
          {view}
          {level}
          {following}
          onunfollow={() => following !== null && follow(following)}
        />
      {/if}
      {#if !noModel}
        <div class="switch" role="group" aria-label={m.mode.viewLabel}>
          <button type="button" aria-pressed={!plan} onclick={() => (plan = false)}>
            {m.mode.view3d}
          </button>
          <button type="button" aria-pressed={plan} onclick={() => (plan = true)}>
            {m.mode.viewPlan}
          </button>
        </div>
      {/if}
    </div>

    <section class="work" bind:this={list}>
      <p class="sr-only" role="status">
        {screen === 'step'
          ? `${m.steps.stepOf(step + 1, steps.length)}: ${steps[step].title}`
          : screen === 'done'
            ? m.mode.doneTitle
            : m.mode.gatherTitle}
      </p>
      {#if screen === 'gather'}
        <h2>{m.mode.gatherTitle}</h2>
        <p class="lead">{m.mode.gatherLead}</p>
        <ul class="rows">
          {#each everything as p (p.label)}
            <li>
              <label class:ticked={gathered.includes(p.label)}>
                <input
                  type="checkbox"
                  checked={gathered.includes(p.label)}
                  onchange={() => toggleGathered(p.label)}
                />
                <span class="count">{p.count}×</span>
                {#if p.kind}<SmallPiece label={pieceLabel(p.kind)} />{/if}
                <strong>{p.label}</strong>
              </label>
              {#if p.kind}{@render about(pieceLabel(p.kind), p.label)}{/if}
            </li>
          {/each}
        </ul>
      {:else if screen === 'step'}
        <h2>{steps[step].title}</h2>
        <ul class="rows">
          {#each now as item (item.key)}
            {@const piece = pictured(item.label)}
            <li>
              <label class:ticked={placed.includes(item.key)}>
                <input
                  type="checkbox"
                  checked={placed.includes(item.key)}
                  onchange={() => toggle(item)}
                />
                {#if item.number}<span class="badge">{item.number}</span>{/if}
                {#if piece}<SmallPiece label={piece} />{/if}
                <span class="what">
                  <strong>
                    {item.count > 1 && item.key === 'plates' ? `${item.count}× ` : ''}{item.label}
                  </strong>
                  {#if item.detail}<small>{item.detail}</small>{/if}
                </span>
              </label>
              {#if piece}{@render about(piece, item.label)}{/if}
            </li>
          {/each}
        </ul>
        <p class="need">
          <strong>{m.mode.forStep}:</strong>
          {steps[step].parts.map((p) => `${p.count}× ${p.label}`).join(', ')}
        </p>
      {:else}
        <h2 bind:this={doneHeading} tabindex="-1">{m.mode.doneTitle}</h2>
        {#if openStep >= 0}
          <p class="lead">
            {m.mode.left(openCount)}
            <button type="button" class="pill inline" onclick={() => go(openStep)}>
              {m.mode.toStep(openStep + 1)}
            </button>
          </p>
        {:else}
          <p class="lead">{m.mode.doneLead}</p>
        {/if}
        <div class="after">
          {#if canRoll && view}
            <button
              type="button"
              class="pill"
              onclick={() => {
                plan = false;
                if (playing) view?.pause();
                else view?.play();
              }}
            >
              {playing ? m.view.pause : m.mode.roll}
            </button>
          {/if}
          <button type="button" class="pill" onclick={startOver}>{m.mode.again}</button>
        </div>
      {/if}
    </section>

    <footer>
      {#if screen === 'gather'}
        <button type="button" class="go next" onclick={() => go(step)}>
          {resumable ? m.mode.backToStep(step + 1) : m.mode.start}
        </button>
      {:else}
        <button type="button" class="go" onclick={back}>{m.common.back}</button>
        {#if screen === 'step'}
          <p class="where">{m.mode.stepShort(step + 1, steps.length)}</p>
          <button type="button" class="go next" class:ready={stepDone} onclick={next}>
            {step === steps.length - 1 ? m.mode.finish : m.common.next}
          </button>
        {:else}
          <button type="button" class="go next ready" onclick={findNext}>{m.mode.findNext}</button>
        {/if}
      {/if}
    </footer>
  {/if}
</dialog>

<style>
  .mode {
    width: 100vw;
    max-width: none;
    height: 100vh;
    height: 100dvh;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    background: var(--color-paper);
    color: var(--color-ink);
    overflow: hidden;
  }
  .mode[open] {
    display: grid;
    grid-template:
      'head' auto
      'stage' minmax(9rem, 40%)
      'work' minmax(0, 1fr)
      'foot' auto / minmax(0, 1fr);
  }
  /* The step's few rows get what they need, the picture all the rest. Its
     height stays the same from step to step, so the model does not jump. */
  .mode[open]:not(.gather) {
    grid-template-rows: auto minmax(9rem, 1fr) clamp(8rem, 30dvh, 17rem) auto;
  }
  .rows {
    --small-piece: 2.7rem;
  }
  :global(html:has(dialog.mode[open])) {
    overflow: hidden;
  }

  header {
    grid-area: head;
    position: relative;
    display: flex;
    align-items: center;
    gap: 0.25rem;
    /* The bar lies along the lower edge. */
    padding: env(safe-area-inset-top) max(0.5rem, env(safe-area-inset-right)) 7px
      max(1rem, env(safe-area-inset-left));
  }
  .how-far {
    flex: 1;
    min-width: 0;
    margin: 0;
    display: grid;
    line-height: 1.25;
  }
  .how-far > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .how-far span {
    color: var(--color-ink-soft);
    font-size: 0.85rem;
  }
  .tool {
    padding: 0 0.7rem;
  }
  .bar {
    position: absolute;
    inset: auto 0 0;
    height: 4px;
    background: var(--color-line);
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--color-accent);
  }

  .stage {
    grid-area: stage;
    position: relative;
    background: var(--color-table);
    overflow: hidden;
  }
  .model,
  .flat {
    position: absolute;
    inset: 0;
  }
  .model :global(canvas) {
    display: block;
    width: 100%;
    height: 100%;
  }
  .model.away {
    visibility: hidden;
  }
  .flat {
    display: grid;
    place-items: center;
    padding: 0.5rem;
    background: var(--color-table);
    color: var(--color-table-ink);
  }
  .flat :global(figure) {
    display: contents;
  }
  .flat :global(svg) {
    position: absolute;
    inset: 0.5rem;
    width: calc(100% - 1rem);
    height: calc(100% - 1rem);
    max-height: none;
  }
  .switch {
    position: absolute;
    right: calc(0.5rem + env(safe-area-inset-right));
    bottom: 0.5rem;
    display: flex;
    background: var(--color-overlay);
    border-radius: var(--radius-control);
  }
  .switch button {
    min-width: 48px;
    min-height: 44px;
    padding: 0 0.8rem;
    border: 0;
    border-bottom: 3px solid transparent;
    background: none;
    color: var(--color-table-ink);
    font: 600 0.9rem var(--font-sans);
    cursor: pointer;
  }
  .switch button[aria-pressed='true'] {
    border-color: var(--color-brass);
    font-weight: 800;
  }

  .work {
    grid-area: work;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 0.7rem max(1rem, env(safe-area-inset-right)) 1rem max(1rem, env(safe-area-inset-left));
  }
  h2 {
    margin: 0 0 0.35rem;
    font-size: 1.15rem;
    line-height: 1.2;
  }
  .lead {
    margin: 0 0 0.6rem;
    color: var(--color-ink-soft);
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .rows li {
    display: flex;
    align-items: center;
  }
  .rows li + li {
    border-top: 1px solid var(--color-line);
  }
  .about {
    flex: none;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    margin-right: -0.6rem;
    color: var(--color-link);
  }
  .about svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linecap: round;
  }
  h2:focus {
    outline: none;
  }
  .launch {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
  }
  .rows label {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 0.7rem;
    min-height: 48px;
    padding: 0.25rem 0;
    cursor: pointer;
    touch-action: manipulation;
  }
  .rows input {
    appearance: none;
    flex-shrink: 0;
    display: grid;
    place-items: center;
    width: 1.75rem;
    height: 1.75rem;
    margin: 0;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    cursor: pointer;
  }
  .rows input:checked {
    background: var(--color-ink);
  }
  .rows input:checked::after {
    content: '';
    width: 0.5rem;
    height: 0.95rem;
    margin-top: -0.2rem;
    border: solid #fff;
    border-width: 0 3px 3px 0;
    transform: rotate(45deg);
  }
  .badge {
    flex-shrink: 0;
    display: inline-grid;
    place-items: center;
    width: 1.75rem;
    height: 1.75rem;
    border-radius: 50%;
    background: var(--color-brass);
    color: var(--color-ink);
    font: 750 1rem var(--font-display);
  }
  .count {
    min-width: 2.4rem;
    font-weight: 700;
  }
  .what {
    display: grid;
    min-width: 0;
    line-height: 1.25;
  }
  .what small {
    color: var(--color-ink-soft);
    font-size: 0.92rem;
  }
  .ticked strong {
    text-decoration: line-through;
    text-decoration-thickness: 1.5px;
    font-weight: 500;
  }
  .ticked .badge {
    background: var(--color-line);
  }
  .need {
    margin: 0.75rem 0 0;
    padding-top: 0.6rem;
    border-top: 1px solid var(--color-line);
    color: var(--color-ink-soft);
    font-size: 0.95rem;
  }
  .need strong {
    color: var(--color-ink);
  }
  .after {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
  }
  .after .pill {
    min-height: 48px;
  }
  .inline {
    margin-top: 0.4rem;
  }

  footer {
    grid-area: foot;
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.5rem max(1rem, env(safe-area-inset-right)) calc(0.5rem + env(safe-area-inset-bottom))
      max(1rem, env(safe-area-inset-left));
    border-top: 1px solid var(--color-line);
    background: var(--color-paper);
  }
  .where {
    margin: 0;
    min-width: 4.5rem;
    text-align: center;
    font: 800 1.05rem var(--font-display);
  }
  .go {
    flex: 1;
    min-height: 54px;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--color-ink);
    font: 700 1.1rem var(--font-sans);
    cursor: pointer;
    touch-action: manipulation;
  }
  .go.next {
    flex: 1.6;
  }
  .go.ready,
  .go.next:only-child {
    background: var(--color-accent);
    border-color: var(--color-accent);
  }

  @media (max-width: 859px) and (min-height: 561px) {
    .mode:not(.gather) h2 {
      margin: 0;
      font-size: 1rem;
    }
    .mode:not(.gather) .work {
      padding-block: 0.45rem 0.6rem;
    }
    .mode:not(.gather) .rows label {
      min-height: 44px;
      padding: 0.1rem 0;
    }
  }

  /* Beside each other wherever the screen is wide enough, or too low. */
  @media (min-width: 860px), (orientation: landscape) and (max-height: 560px) {
    .mode[open],
    .mode[open]:not(.gather) {
      grid-template:
        'head head' auto
        'stage work' minmax(0, 1fr)
        'stage foot' auto / minmax(0, 1fr) minmax(18rem, 38%);
    }
  }
  @media (min-width: 1200px) {
    .mode[open] {
      grid-template-columns: minmax(0, 1fr) 27rem;
    }
    h2 {
      font-size: 1.4rem;
    }
  }
</style>
