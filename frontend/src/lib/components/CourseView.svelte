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
    aria-label={`3D model of the course ${data.title || data.code}. Drag to turn, scroll or pinch to zoom.`}
  ></div>
  {#if hover}
    <div class="tip" style:left={`${hover.x}px`} style:top={`${hover.y}px`} role="status">
      <strong>{pieceLabel(data.scene.tiles[hover.tile].kind)}</strong>
      <span>{hover.level} small stackers up</span>
    </div>
  {/if}
  {#if unavailable}
    <p class="notice">
      This browser cannot show 3D (WebGL is off). The plan below shows the layout.
    </p>
  {/if}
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
        <button
          type="button"
          aria-pressed={playing}
          onclick={() => (playing ? view?.pause() : view?.play())}
          >{playing ? 'Pause marble' : 'Roll marble'}</button
        >
      {/if}
      {#if !hero}
        <button type="button" onclick={() => view?.resetCamera()}>Reset view</button>
      {/if}
    </div>
  {/if}
</figure>

<style>
  .course-view {
    position: relative;
    margin: 0;
    background: var(--felt, #1d3a2c);
    border-radius: 0.75rem;
    overflow: hidden;
  }
  .featured {
    border-radius: 0;
    background: transparent;
  }
  .featured .stage {
    height: min(78vh, 760px);
  }
  @media (max-width: 860px) {
    .featured .stage {
      height: 58vh;
    }
  }
  .featured .route-status {
    background: transparent;
    text-align: right;
  }
  .stage {
    height: min(72vh, 680px);
    min-height: 320px;
    touch-action: none;
  }
  .stage :global(canvas) {
    display: block;
    width: 100%;
    height: 100%;
  }
  .tip {
    position: absolute;
    transform: translate(-50%, calc(-100% - 14px));
    pointer-events: none;
    background: rgba(20, 42, 32, 0.95);
    color: #f3ede0;
    border: 1px solid rgba(243, 237, 224, 0.25);
    border-radius: 0.5rem;
    padding: 0.35rem 0.6rem;
    font-size: 0.85rem;
    line-height: 1.3;
    display: grid;
    white-space: nowrap;
  }
  .tip span {
    color: #b6c2b9;
  }
  .route-status {
    margin: 0;
    padding: 0.6rem 1rem;
    color: #d9dfd6;
    font-size: 0.9rem;
    background: rgba(0, 0, 0, 0.18);
  }
  .dot {
    display: inline-block;
    width: 0.6rem;
    height: 0.6rem;
    border-radius: 50%;
    background: #f0b33c;
    margin-right: 0.45rem;
  }
  .dot.ok {
    background: #8bd16b;
  }
  .notice {
    position: absolute;
    inset: auto 1rem 1rem 1rem;
    color: #f3ede0;
  }
  .controls {
    position: absolute;
    right: 0.75rem;
    bottom: 0.75rem;
    display: flex;
    gap: 0.5rem;
  }
  .controls button {
    font:
      600 0.95rem/1 'Barlow Condensed',
      'Barlow',
      system-ui,
      sans-serif;
    letter-spacing: 0.02em;
    text-transform: uppercase;
    padding: 0.65rem 0.9rem;
    min-height: 44px;
    border-radius: 999px;
    border: 0;
    color: #fff;
    background: #c23e17;
    cursor: pointer;
  }
  .controls button + button {
    background: rgba(243, 237, 224, 0.92);
    color: #1d3a2c;
  }
  .controls button:focus-visible {
    outline: 3px solid #f0b33c;
    outline-offset: 2px;
  }
  @media (max-width: 640px) {
    .controls {
      position: static;
      justify-content: flex-end;
      padding: 0 0.75rem 0.75rem;
    }
  }
</style>
