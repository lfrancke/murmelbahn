<script lang="ts">
  import { onMount } from 'svelte';
  import type { SceneResponse } from '$lib/scene/types';
  import type { CourseView, HoverInfo } from '$lib/scene/render';
  import { marbleGroups, routeSummary, statusText } from '$lib/scene/route';
  import { MARBLE_COLOURS, css } from '$lib/scene/palette';
  import { pieceLabel } from '$lib/scene/names';
  import CoursePlan from '$lib/components/CoursePlan.svelte';

  let { data, hero = false }: { data: SceneResponse; hero?: boolean } = $props();

  let host: HTMLDivElement;
  let view = $state<CourseView | null>(null);
  let playing = $state(false);
  let unavailable = $state(false);
  let hover = $state<HoverInfo | null>(null);
  const route = $derived(routeSummary(data));
  const status = $derived(statusText(route));
  const hasMarbles = $derived(route.rollable);
  const groups = $derived(marbleGroups(data));
  let highlighted = $state<number | null>(null);
  let zoomHint = $state(false);
  let zoomHintTimer: ReturnType<typeof setTimeout> | undefined;
  // `?debug` in the address labels pieces with their ids and shows routes.
  let debug = $state(false);

  function routeText(index: number): string {
    const run = data.marbles[index]?.run;
    if (!run) return '';
    return run.steps
      .map((st) => {
        const t = data.scene.tiles[st.tile];
        const name = t ? pieceLabel(t.kind) : '?';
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
        debug: debug && !hero,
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
    aria-label={`3D model of the course ${data.title || data.code}. Drag to move it, right-drag to turn, click and scroll or pinch with two fingers to zoom.`}
  ></div>
  {#if debug && !hero}
    <p class="debug-badge">Debug</p>
  {/if}
  {#if view}
    <p class="hint" aria-hidden="true">
      <span class="fine">Drag to move · right-drag to turn · click, then scroll to zoom</span>
      <span class="coarse">Two fingers to move and zoom</span>
    </p>
  {/if}
  {#if zoomHint}
    <p class="zoom-hint" role="status">Click the model or hold Ctrl to zoom</p>
  {/if}
  {#if hover}
    <div class="tip" style:left={`${hover.x}px`} style:top={`${hover.y}px`} role="status">
      {#if debug}
        <strong>#{hover.tile} · {hover.name}</strong>
        <span
          >cell {hover.cell[0]},{hover.cell[1]} · {hover.level} small stackers up · rotation {hover.rotation}</span
        >
      {:else}
        <strong>{pieceLabel(data.scene.tiles[hover.tile].kind)}</strong>
        <span
          >{hover.level === 0
            ? 'On the ground'
            : `${hover.level} small ${hover.level === 1 ? 'stacker' : 'stackers'} up`}</span
        >
      {/if}
    </div>
  {/if}
  {#if unavailable && hero}
    <div class="fallback">
      <CoursePlan {data} compact />
    </div>
  {:else if unavailable}
    <p class="notice">
      This browser cannot show 3D (WebGL is off). The plan below shows the layout.
    </p>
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
          <div class="player" role="group" aria-label="Marble">
            <button
              type="button"
              class="play"
              aria-label={playing ? 'Pause the marble' : 'Roll the marble'}
              onclick={() => (playing ? view?.pause() : view?.play())}
            >
              <span aria-hidden="true">{playing ? '❚❚' : '▶'}</span>
              {playing ? 'Pause' : 'Roll'}
            </button>
            <button
              type="button"
              aria-label="Roll the marble from the start"
              onclick={() => view?.restart()}
            >
              <span aria-hidden="true">↺</span> From start
            </button>
          </div>
        {/if}
        {#if !hero}
          <button type="button" onclick={() => view?.resetCamera()}>Reset view</button>
        {/if}
      </div>
    {/if}
  </div>
</figure>

{#if !hero && groups.length > 0}
  <section class="marbles" aria-labelledby="marbles-title">
    <h3 id="marbles-title">Marbles</h3>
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
                <summary>Route by piece id</summary>
                <p>{routeText(line.index)}</p>
              </details>
            {/if}
          </li>
        {/each}
      </ul>
    {/each}
    <p class="list-hint">Pick a marble to highlight its route in the model.</p>
  </section>
{/if}

<style>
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
