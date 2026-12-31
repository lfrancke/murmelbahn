<script lang="ts">
  import { loadModels } from '$lib/scene/models';
  import { untrack } from 'svelte';
  import type { SceneResponse } from '$lib/scene/types';
  import type { CourseView, HoverInfo, RenderStats } from '$lib/scene/render';
  import { marbleResults, routeSummary, statusText } from '$lib/scene/route';
  import { MARBLE_COLOURS, css } from '$lib/scene/palette';
  import { pieceLabel } from '$lib/scene/names';
  import { buildMode } from '$lib/build-mode.svelte';
  import SliceSlider from '$lib/components/SliceSlider.svelte';
  import CoursePlan from '$lib/components/CoursePlan.svelte';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import type { Lang } from '$lib/i18n/lang';

  let {
    data,
    hero = false,
    demo = false
  }: {
    data: SceneResponse;
    hero?: boolean;
    /** Shows one piece at work: rings the first tile and leaves out the marble list. */
    demo?: boolean;
  } = $props();

  let host: HTMLDivElement;
  let view = $state<CourseView | null>(null);
  let playing = $state(false);
  let unavailable = $state(false);
  let loading = $state(false);
  let hover = $state<HoverInfo | null>(null);
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));
  const route = $derived(routeSummary(data, lang));
  const status = $derived(statusText(route, lang));
  const hasMarbles = $derived(route.rollable);
  const results = $derived(marbleResults(data, lang));
  let highlighted = $state<number | null>(null);
  let level = $state(0);
  let following = $state<number | null>(null);
  let zoomHint = $state(false);
  let zoomHintTimer: ReturnType<typeof setTimeout> | undefined;
  // `?debug` in the address labels pieces with their ids and shows routes.
  let debug = $state(false);
  let perfOnly = $state(false);
  let stats = $state<RenderStats | null>(null);

  function routeText(index: number): string {
    const run = data.marbles[index]?.run;
    if (!run) return '';
    return run.steps
      .map((st) => {
        const tile = data.scene.tiles[st.tile];
        const name = tile ? pieceLabel(tile.kind, lang) : '?';
        const sides = `${st.entered ?? '·'}→${st.left ?? '·'}`;
        return `#${st.tile} ${name} (${sides})`;
      })
      .join('  ›  ');
  }

  function toggleRoute(index: number) {
    highlighted = highlighted === index ? null : index;
    view?.highlightRoute(highlighted);
    view?.follow(highlighted);
  }

  // Gives the WebGL context back while the build mode covers the page.
  $effect(() => {
    if (!buildMode.open) return untrack(start);
  });

  function start() {
    const flag = new URL(window.location.href).searchParams.get('debug');
    debug = flag !== null && flag !== '0' && flag !== 'false';
    // `?debug=perf` shows the rendering numbers without the piece labels,
    // which add a draw call and a texture per piece.
    perfOnly = flag === 'perf';
    let disposed = false;
    let created: CourseView | null = null;
    // Starts here so the pieces' models arrive about when the renderer does.
    loadModels(data.scene).catch(() => {});
    loading = true;
    const renderer = import('$lib/scene/render');
    renderer.catch(() => {}).then(() => (loading = false));
    renderer.then((render) => {
      if (disposed) return;
      if (!render.webglAvailable()) {
        unavailable = true;
        return;
      }
      const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      created = render.createCourseView(host, data, {
        autoplay: !reduced,
        transparent: hero,
        // A demo of a rail has no tile to ring.
        mark: demo && data.scene.tiles[0]?.kind === data.code ? 0 : undefined,
        debug: debug && !hero && !perfOnly,
        slice: !hero && !demo,
        onSlice: (shown, marble) => {
          level = shown;
          following = marble;
        },
        onMarble: hero || demo ? undefined : toggleRoute,
        onStats: debug && !hero ? (s) => (stats = s) : undefined,
        onPlayingChange: (p) => (playing = p),
        onHover: (h) => (hover = h),
        onZoomHint: () => {
          zoomHint = true;
          clearTimeout(zoomHintTimer);
          zoomHintTimer = setTimeout(() => (zoomHint = false), 1600);
        }
      });
      level = created.levels;
      highlighted = following = null;
      view = created;
    });
    return () => {
      disposed = true;
      created?.dispose();
      view = null;
    };
  }
</script>

{#snippet verdict()}
  <span class="route-status">
    <span class="dot" class:ok={status?.result === 'all'} class:some={status?.result === 'some'}
    ></span>{status?.text ?? m.view.marbles}
  </span>
{/snippet}

<figure class="course-view" class:featured={hero} class:demo>
  <div class="picture">
    <div
      class="stage"
      bind:this={host}
      role="img"
      aria-label={m.view.aria(data.title || data.code)}
    ></div>
    {#if view?.levels}
      <SliceSlider
        {view}
        {level}
        {following}
        onunfollow={() => following !== null && toggleRoute(following)}
      />
    {/if}
  </div>
  {#if debug && !hero}
    <p class="debug-badge">Debug</p>
    {#if stats}
      <dl class="perf" aria-label={m.view.perf.title}>
        <dt>{m.view.perf.triangles}</dt>
        <dd>{stats.triangles.toLocaleString()}</dd>
        <dt>{m.view.perf.calls}</dt>
        <dd>{stats.calls}</dd>
        <dt>{m.view.perf.memory}</dt>
        <dd>{stats.geometries} / {stats.textures}</dd>
        <dt>{m.view.perf.canvas}</dt>
        <dd>{stats.width}×{stats.height} @{stats.pixelRatio}</dd>
        <dt>{m.view.perf.build}</dt>
        <dd>{Math.round(stats.buildMs)} ms</dd>
        <dt>{m.view.perf.frame}</dt>
        <dd>
          {#if stats.frameAvg !== null && stats.frameWorst !== null}
            {stats.frameAvg.toFixed(1)} / {stats.frameWorst.toFixed(1)} ms
          {:else}
            –
          {/if}
          {#if stats.idle}<span class="idle">({m.view.perf.idle})</span>{/if}
        </dd>
      </dl>
    {/if}
  {/if}
  {#if view}
    <p class="hint" aria-hidden="true">
      <span class="fine">{m.view.hintFine}</span>
      <span class="coarse">{m.view.hintCoarse}</span>
    </p>
  {/if}
  {#if loading}
    <p class="fetching">{m.view.loading}</p>
  {/if}
  {#if zoomHint}
    <p class="zoom-hint" role="status">{m.view.zoomHint}</p>
  {/if}
  {#if hover}
    <div class="tip" style:left={`${hover.x}px`} style:top={`${hover.y}px`} role="status">
      {#if debug}
        <strong>#{hover.tile} · {hover.name}</strong>
        <span>
          cell {hover.cell[0]},{hover.cell[1]} · {hover.level} small stackers up · rotation {hover.rotation}
        </span>
      {:else}
        <strong>{pieceLabel(data.scene.tiles[hover.tile].kind, lang)}</strong>
        <span>{hover.level === 0 ? m.view.onGround : m.view.up(hover.level)}</span>
      {/if}
    </div>
  {/if}
  {#if unavailable && hero}
    <div class="fallback">
      <CoursePlan {data} compact />
    </div>
  {:else if unavailable}
    <p class="notice">{m.view.noWebgl}</p>
  {/if}
  <div class="bar">
    {#if !hero && !demo}
      {#if results.length > 0}
        <details class="marbles">
          <summary>{@render verdict()}</summary>
          <ul class="results">
            {#each results as result (result.text)}
              <li>
                <span class="text">{result.text}</span>
                <span class="chips">
                  {#each result.marbles as i (i)}
                    <button
                      type="button"
                      aria-label={m.route.marbleN(i + 1)}
                      aria-pressed={highlighted === i}
                      disabled={!view}
                      onclick={() => toggleRoute(i)}
                    >
                      <span
                        class="swatch"
                        aria-hidden="true"
                        style:background={css(MARBLE_COLOURS[i % MARBLE_COLOURS.length])}
                      ></span>{i + 1}
                    </button>
                  {/each}
                </span>
                {#if debug}
                  <details class="route-debug">
                    <summary>{m.view.routeById}</summary>
                    {#each result.marbles as i (i)}<p>{i + 1}: {routeText(i)}</p>{/each}
                  </details>
                {/if}
              </li>
            {/each}
          </ul>
          {#if view}<p class="list-hint">
              {view.levels ? m.view.listHintFollow : m.view.listHint}
            </p>{/if}
        </details>
      {:else if status}
        <p class="alone">{@render verdict()}</p>
      {/if}
    {/if}
    {#if view}
      <div class="controls">
        {#if hasMarbles}
          <div class="player" role="group" aria-label={m.view.marble}>
            <button
              type="button"
              class="play"
              aria-label={playing ? m.view.pauseAria : m.view.rollAria}
              onclick={() => (playing ? view?.pause() : view?.play())}
            >
              <svg aria-hidden="true" viewBox="0 0 16 16" width="14" height="14">
                {#if playing}
                  <rect x="3" y="2.5" width="3.4" height="11" />
                  <rect x="9.6" y="2.5" width="3.4" height="11" />
                {:else}
                  <path d="M4 2.2v11.6L13.6 8z" />
                {/if}
              </svg>
              {playing ? m.view.pause : m.view.roll}
            </button>
            <button type="button" aria-label={m.view.restartAria} onclick={() => view?.restart()}>
              <svg aria-hidden="true" viewBox="0 0 16 16" width="14" height="14" class="stroke">
                <path d="M3.2 8a4.8 4.8 0 1 0 1.5-3.5" />
                <path d="M2.8 2.2v3.2H6" />
              </svg>
              {m.view.restart}
            </button>
          </div>
        {/if}
        {#if !hero}
          <button type="button" onclick={() => view?.resetCamera()}>{m.view.resetView}</button>
        {/if}
      </div>
    {/if}
  </div>
</figure>

<style>
  /* Only a slow connection gets to see this. */
  .fetching {
    position: absolute;
    inset: 45% 0 auto;
    margin: 0;
    color: var(--color-table-soft);
    text-align: center;
    animation: appear 0.2s 1.2s backwards;
  }
  @keyframes appear {
    from {
      opacity: 0;
    }
  }
  .perf {
    position: absolute;
    top: 2.6rem;
    right: 0.75rem;
    margin: 0;
    padding: 0.5rem 0.7rem;
    display: grid;
    grid-template-columns: auto auto;
    gap: 0.1rem 0.7rem;
    border-radius: var(--radius-control);
    background: var(--color-overlay);
    color: #eef0ec;
    font:
      0.75rem/1.35 ui-monospace,
      monospace;
    pointer-events: none;
  }
  .perf dt {
    opacity: 0.75;
  }
  .perf dd {
    margin: 0;
    text-align: right;
  }
  .perf .idle {
    display: block;
    opacity: 0.75;
  }
  .debug-badge {
    position: absolute;
    top: 0.75rem;
    right: 0.75rem;
    margin: 0;
    padding: 0.2rem 0.6rem;
    border-radius: var(--radius-control);
    background: var(--color-accent);
    color: var(--color-ink);
    font: 700 0.8rem var(--font-display, sans-serif);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .route-debug {
    margin: 0.4rem 0 0;
    font-size: 0.85rem;
  }
  .route-debug summary {
    cursor: pointer;
    color: var(--color-table-soft);
  }
  .route-debug p {
    margin: 0.3rem 0 0;
    font-family: ui-monospace, monospace;
    line-height: 1.5;
    word-break: break-word;
  }
  .course-view {
    position: relative;
    margin: 0;
    background: var(--color-table);
    color: var(--color-table-ink);
    border-radius: var(--radius-control);
    overflow: hidden;
  }
  .picture {
    position: relative;
  }
  .stage {
    height: min(72vh, 720px);
    min-height: 320px;
    touch-action: pan-y;
    cursor: grab;
  }
  .demo .stage {
    height: min(56vh, 460px);
  }
  .stage:active {
    cursor: grabbing;
  }
  .stage :global(canvas) {
    display: block;
    width: 100%;
    height: 100%;
  }
  .hint {
    position: absolute;
    top: 0.75rem;
    left: 0.75rem;
    margin: 0;
    padding: 0.25rem 0.55rem;
    border-radius: var(--radius-control);
    background: var(--color-overlay);
    color: var(--color-overlay-ink);
    font-size: 0.8rem;
    pointer-events: none;
  }
  .fallback {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding: 1rem;
  }
  .zoom-hint {
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    margin: 0;
    padding: 0.5rem 0.9rem;
    border-radius: var(--radius-control);
    background: var(--color-overlay);
    color: var(--color-overlay-ink);
    font-size: 0.95rem;
    pointer-events: none;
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
  .tip {
    position: absolute;
    transform: translate(-50%, calc(-100% - 14px));
    pointer-events: none;
    background: var(--color-card);
    color: var(--color-ink);
    border-radius: var(--radius-control);
    box-shadow: 0 6px 18px rgb(0 0 0 / 0.22);
    padding: 0.35rem 0.6rem;
    font-size: 0.85rem;
    line-height: 1.3;
    display: grid;
    white-space: nowrap;
  }
  .tip span {
    color: var(--color-ink-soft);
  }
  /* The controls sit on the line of the result, and its list opens below both. */
  .bar {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: start;
    gap: 0.5rem 1rem;
    padding: 0.6rem 0.75rem 0.6rem 1rem;
  }
  .route-status {
    color: var(--color-table-soft);
    font-size: 0.92rem;
  }
  .dot {
    display: inline-block;
    width: 0.6rem;
    height: 0.6rem;
    border-radius: 50%;
    background: var(--color-brass);
    margin-right: 0.45rem;
  }
  .dot.ok {
    background: #a6e88f;
  }
  .dot.some {
    background: #f0b33c;
  }
  .notice {
    position: absolute;
    inset: auto 1rem 4rem 1rem;
    color: var(--color-table-ink);
  }
  .controls {
    grid-area: 1 / 2;
    display: flex;
    gap: 0.5rem;
  }
  .alone {
    display: flex;
    align-items: center;
    min-height: 44px;
    margin: 0;
  }
  @media (min-width: 761px) {
    .marbles > summary {
      max-width: calc(100% - 27rem);
    }
  }
  @media (max-width: 760px) {
    .bar {
      grid-template-columns: minmax(0, 1fr);
    }
    .controls {
      grid-area: auto;
      flex-wrap: wrap;
    }
  }
  .controls button {
    white-space: nowrap;
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    font: 650 0.95rem/1 var(--font-sans);
    padding: 0 0.95rem;
    min-height: 44px;
    border-radius: var(--radius-control);
    border: 1.5px solid transparent;
    color: var(--color-ink);
    background: var(--color-card);
    cursor: pointer;
  }
  .controls button:hover {
    background: var(--color-brass-soft);
  }
  .controls svg {
    fill: currentColor;
  }
  .controls svg.stroke {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .controls .play {
    background: var(--color-accent);
    color: var(--color-ink);
  }
  .controls .play:hover {
    background: #f06f3f;
  }
  .controls button:focus-visible {
    outline: 3px solid var(--color-ink);
    outline-offset: 2px;
  }
  .featured .stage {
    height: min(74vh, 720px);
  }
  .featured .bar {
    border: 0;
    padding: 0;
    position: absolute;
    right: 0.75rem;
    bottom: 0.75rem;
  }
  @media (max-width: 860px) {
    .featured .stage {
      height: 60vh;
    }
  }
  .player {
    display: flex;
    gap: 0.5rem;
  }

  .marbles {
    grid-area: 1 / 1 / auto / -1;
  }
  .marbles > summary {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    width: fit-content;
    min-height: 44px;
    cursor: pointer;
    list-style: none;
  }
  .marbles > summary::-webkit-details-marker {
    display: none;
  }
  .marbles > summary::after {
    content: '';
    flex: none;
    width: 0.5rem;
    height: 0.5rem;
    margin: -0.25rem 0.3rem 0;
    border: solid currentColor;
    border-width: 0 2px 2px 0;
    transform: rotate(45deg);
  }
  .marbles[open] > summary::after {
    margin-top: 0.25rem;
    transform: rotate(225deg);
  }
  .marbles > summary:hover .route-status {
    text-decoration: underline;
    text-underline-offset: 0.2em;
  }
  .marbles > summary:focus-visible,
  .chips button:focus-visible {
    outline: 3px solid var(--color-table-ink);
    outline-offset: 2px;
  }
  .results {
    list-style: none;
    margin: 0.4rem 0 0;
    padding: 0;
  }
  .results li {
    padding: 0.6rem 0;
    border-top: 1px solid rgb(255 255 255 / 0.25);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 0.4rem;
  }
  .chips button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.4rem;
    min-width: 44px;
    min-height: 44px;
    padding: 0 0.7rem;
    border: 0;
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font: 650 0.95rem/1 var(--font-sans);
    cursor: pointer;
  }
  .chips button:hover:not(:disabled) {
    background: var(--color-brass-soft);
  }
  .chips button[aria-pressed='true'] {
    background: var(--color-brass);
  }
  .chips button:disabled {
    cursor: default;
  }
  .swatch {
    flex-shrink: 0;
    width: 1rem;
    height: 1rem;
    border-radius: 50%;
    box-shadow: inset 0 -2px 3px rgb(0 0 0 / 0.25);
  }
  .list-hint {
    margin: 0 0 0.4rem;
    color: var(--color-table-soft);
    font-size: 0.9rem;
  }
</style>
