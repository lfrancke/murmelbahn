<script lang="ts">
  import { onMount } from 'svelte';
  import type { SceneResponse } from '$lib/scene/types';
  import type { CourseView, HoverInfo, RenderStats } from '$lib/scene/render';
  import { marbleGroups, routeSummary, statusText } from '$lib/scene/route';
  import { MARBLE_COLOURS, css } from '$lib/scene/palette';
  import { pieceLabel } from '$lib/scene/names';
  import CoursePlan from '$lib/components/CoursePlan.svelte';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import type { Lang } from '$lib/i18n/lang';

  let { data, hero = false }: { data: SceneResponse; hero?: boolean } = $props();

  let host: HTMLDivElement;
  let view = $state<CourseView | null>(null);
  let playing = $state(false);
  let unavailable = $state(false);
  let hover = $state<HoverInfo | null>(null);
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));
  const route = $derived(routeSummary(data, lang));
  const status = $derived(statusText(route, lang));
  const hasMarbles = $derived(route.rollable);
  const groups = $derived(marbleGroups(data, lang));
  let highlighted = $state<number | null>(null);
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
  }

  onMount(() => {
    const flag = new URL(window.location.href).searchParams.get('debug');
    debug = flag !== null && flag !== '0' && flag !== 'false';
    // `?debug=perf` shows the rendering numbers without the piece labels,
    // which add a draw call and a texture per piece.
    perfOnly = flag === 'perf';
    let disposed = false;
    let created: CourseView | null = null;
    import('$lib/scene/render').then((render) => {
      if (disposed) return;
      if (!render.webglAvailable()) {
        unavailable = true;
        return;
      }
      const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      created = render.createCourseView(host, data, {
        autoplay: !reduced,
        transparent: hero,
        debug: debug && !hero && !perfOnly,
        onStats: debug && !hero ? (s) => (stats = s) : undefined,
        onPlayingChange: (p) => (playing = p),
        onHover: (h) => (hover = h),
        onZoomHint: () => {
          zoomHint = true;
          clearTimeout(zoomHintTimer);
          zoomHintTimer = setTimeout(() => (zoomHint = false), 1600);
        }
      });
      view = created;
    });
    return () => {
      disposed = true;
      created?.dispose();
    };
  });
</script>

<figure class="course-view" class:featured={hero}>
  <div
    class="stage"
    bind:this={host}
    role="img"
    aria-label={m.view.aria(data.title || data.code)}
  ></div>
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
  {#if zoomHint}
    <p class="zoom-hint" role="status">{m.view.zoomHint}</p>
  {/if}
  {#if hover}
    <div class="tip" style:left={`${hover.x}px`} style:top={`${hover.y}px`} role="status">
      {#if debug}
        <strong>#{hover.tile} · {hover.name}</strong>
        <span
          >cell {hover.cell[0]},{hover.cell[1]} · {hover.level} small stackers up · rotation {hover.rotation}</span
        >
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
    {#if !hero}
      {#if status}
        <p class="route-status">
          <span class="dot" class:ok={status.ok}></span>{status.text}
        </p>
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
              <span aria-hidden="true">{playing ? '❚❚' : '▶'}</span>
              {playing ? m.view.pause : m.view.roll}
            </button>
            <button type="button" aria-label={m.view.restartAria} onclick={() => view?.restart()}>
              <span aria-hidden="true">↺</span>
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

{#if !hero && groups.length > 0}
  <section class="marbles" aria-labelledby="marbles-title">
    <h3 id="marbles-title">{m.view.marbles}</h3>
    {#each groups as group (group.title)}
      {#if groups.length > 1}<h4>{group.title}</h4>{/if}
      <ul>
        {#each group.lines as line (line.index)}
          <li>
            <button
              type="button"
              aria-pressed={highlighted === line.index}
              disabled={!view}
              onclick={() => toggleRoute(line.index)}
            >
              <span
                class="swatch"
                aria-hidden="true"
                style:background={css(MARBLE_COLOURS[line.index % MARBLE_COLOURS.length])}
              ></span>
              <span class="text">
                <strong>{line.label}</strong>
                <span class:ok={line.ok} class:lost={!line.ok}>{line.outcome}</span>
              </span>
            </button>
            {#if debug}
              <details class="route-debug">
                <summary>{m.view.routeById}</summary>
                <p>{routeText(line.index)}</p>
              </details>
            {/if}
          </li>
        {/each}
      </ul>
    {/each}
    <p class="list-hint">{m.view.listHint}</p>
  </section>
{/if}

<style>
  .perf {
    position: absolute;
    top: 2.6rem;
    right: 0.75rem;
    margin: 0;
    padding: 0.5rem 0.7rem;
    display: grid;
    grid-template-columns: auto auto;
    gap: 0.1rem 0.7rem;
    border-radius: 0.6rem;
    background: rgb(17 20 23 / 0.8);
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
    border-radius: 999px;
    background: #b8401a;
    color: #fff;
    font: 700 0.8rem var(--font-display, sans-serif);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .route-debug {
    margin: 0.25rem 0 0.5rem 2.2rem;
    font-size: 0.85rem;
  }
  .route-debug summary {
    cursor: pointer;
    color: var(--color-ink-soft, #4f565c);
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
    border-radius: 1rem;
    overflow: hidden;
  }
  .stage {
    height: min(72vh, 720px);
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
  .hint {
    position: absolute;
    top: 0.75rem;
    left: 0.75rem;
    margin: 0;
    padding: 0.3rem 0.7rem;
    border-radius: 999px;
    background: rgb(17 20 23 / 0.7);
    color: var(--color-table-ink);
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
    border-radius: 999px;
    background: rgb(17 20 23 / 0.85);
    color: var(--color-table-ink);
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
    border: 1px solid var(--color-line);
    border-radius: 0.5rem;
    box-shadow: 0 4px 14px rgb(0 0 0 / 0.25);
    padding: 0.35rem 0.6rem;
    font-size: 0.85rem;
    line-height: 1.3;
    display: grid;
    white-space: nowrap;
  }
  .tip span {
    color: var(--color-ink-soft);
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem 1rem;
    padding: 0.6rem 0.75rem 0.6rem 1rem;
    border-top: 1px solid rgb(255 255 255 / 0.07);
  }
  .route-status {
    margin: 0;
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
    background: #7fcf6a;
  }
  .notice {
    position: absolute;
    inset: auto 1rem 4rem 1rem;
    color: var(--color-table-ink);
  }
  .controls {
    display: flex;
    gap: 0.5rem;
    margin-left: auto;
  }
  .controls button {
    font: 600 0.95rem/1 var(--font-display);
    letter-spacing: 0.03em;
    text-transform: uppercase;
    padding: 0 1rem;
    min-height: 44px;
    border-radius: 999px;
    border: 1px solid rgb(255 255 255 / 0.25);
    color: var(--color-table-ink);
    background: transparent;
    cursor: pointer;
  }
  .controls .play {
    background: var(--color-accent-strong);
    border-color: var(--color-accent-strong);
    color: #fff;
  }
  .controls button:focus-visible {
    outline: 3px solid var(--color-brass);
    outline-offset: 2px;
  }
  .featured {
    border-radius: 0;
    background: transparent;
    color: var(--color-ink);
  }
  .featured .stage {
    height: min(80vh, 780px);
    /* Fades the model into the page instead of cutting it at the canvas edge. */
    mask-image: radial-gradient(ellipse closest-side, #000 72%, transparent 100%);
  }
  .featured .bar {
    border: 0;
    padding: 0;
    position: absolute;
    right: 0.75rem;
    bottom: 0.75rem;
  }
  .featured .hint {
    background: rgb(255 255 255 / 0.85);
    color: var(--color-ink);
    border: 1px solid var(--color-line);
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
  .player span {
    margin-right: 0.3rem;
    font-size: 0.85em;
  }
  .marbles {
    margin-top: 0.9rem;
    padding-inline: clamp(1rem, 4vw, 3rem);
  }
  .marbles h3 {
    margin: 0 0 0.4rem;
    font-size: 1.15rem;
    color: var(--color-ink);
  }
  .marbles ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.35rem;
  }
  .marbles button {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    width: 100%;
    min-height: 44px;
    padding: 0.4rem 0.8rem;
    text-align: left;
    background: var(--color-card);
    color: var(--color-ink);
    border: 1px solid var(--color-line);
    border-radius: 0.7rem;
    cursor: pointer;
    font: inherit;
  }
  .marbles button[aria-pressed='true'] {
    border-color: var(--color-accent-strong);
    box-shadow: inset 0 0 0 1px var(--color-accent-strong);
  }
  .marbles button:disabled {
    cursor: default;
  }
  .marbles button:focus-visible {
    outline: 3px solid var(--color-accent-strong);
    outline-offset: 2px;
  }
  .swatch {
    flex-shrink: 0;
    width: 1rem;
    height: 1rem;
    border-radius: 50%;
    box-shadow: inset 0 -2px 3px rgb(0 0 0 / 0.25);
  }
  .marbles .text {
    display: flex;
    flex-wrap: wrap;
    gap: 0 0.4rem;
  }
  .marbles .text span {
    color: var(--color-ink-soft);
  }
  .marbles .text span.ok {
    color: #2f7d4f;
  }
  .marbles .text span.lost {
    font-size: 0.85rem;
    font-style: italic;
  }
  .marbles .list-hint {
    margin: 0.4rem 0 0;
    font-size: 0.85rem;
    color: var(--color-ink-soft);
  }
  .marbles h4 {
    margin: 0.75rem 0 0.25rem;
    font: 700 0.85rem var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--color-ink-soft);
  }
</style>
