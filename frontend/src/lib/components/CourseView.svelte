<script lang="ts">
  import { onMount } from 'svelte';
  import type { SceneResponse } from '$lib/scene/types';
  import type { CourseView, HoverInfo } from '$lib/scene/render';
  import { routeSummary } from '$lib/scene/route';
  import { pieceLabel } from '$lib/scene/names';

  let { data, hero = false }: { data: SceneResponse; hero?: boolean } = $props();

  let host: HTMLDivElement;
  let view = $state<CourseView | null>(null);
  let playing = $state(false);
  let unavailable = $state(false);
  let hover = $state<HoverInfo | null>(null);
  const route = $derived(routeSummary(data));
  const hasMarbles = $derived(route.rollable);

  onMount(() => {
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
        onPlayingChange: (p) => (playing = p),
        onHover: (h) => (hover = h)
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
    aria-label={`3D model of the course ${data.title || data.code}. Drag to move it, right-drag to turn, scroll or pinch to zoom.`}
  ></div>
  {#if view}
    <p class="hint" aria-hidden="true">
      <span class="fine">Drag to move · right-drag to turn · scroll to zoom</span>
      <span class="coarse">Drag to move · two fingers to zoom and turn</span>
    </p>
  {/if}
  {#if hover}
    <div class="tip" style:left={`${hover.x}px`} style:top={`${hover.y}px`} role="status">
      <strong>{pieceLabel(data.scene.tiles[hover.tile].kind)}</strong>
      <span
        >{hover.level === 0
          ? 'On the ground'
          : `${hover.level} small ${hover.level === 1 ? 'stacker' : 'stackers'} up`}</span
      >
    </div>
  {/if}
  {#if unavailable}
    <p class="notice">
      This browser cannot show 3D (WebGL is off). The plan below shows the layout.
    </p>
  {/if}
  <div class="bar">
    {#if !hero}
      <p class="route-status">
        {#if route.starts === 0}
          No start piece in this course.
        {:else if route.finished > 0}
          <span class="dot ok"></span>{route.finished === route.starts
            ? 'The marble reaches the finish.'
            : `${route.finished} of ${route.starts} starts reach the finish.`}
        {:else if route.restsIn}
          <span class="dot ok"></span>The marble rolls to the {pieceLabel(route.restsIn)} and stops there.
        {:else if route.stopsAt}
          <span class="dot"></span>Marble route shown up to the {pieceLabel(route.stopsAt)}. What
          happens there is not modelled yet.
        {/if}
      </p>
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

<style>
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
    touch-action: none;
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
</style>
