<script lang="ts">
  import { onMount } from 'svelte';
  import type { SceneResponse } from '$lib/scene/types';
  import type { CourseView } from '$lib/scene/render';

  let { data }: { data: SceneResponse } = $props();

  let host: HTMLDivElement;
  let view = $state<CourseView | null>(null);
  let playing = $state(false);
  let unavailable = $state(false);
  const hasMarbles = $derived(data.marbles.some((m) => m.run.steps.length > 1));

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
        onPlayingChange: (p) => (playing = p)
      });
      view = created;
    });
    return () => {
      disposed = true;
      created?.dispose();
    };
  });
</script>

<figure class="course-view">
  <div
    class="stage"
    bind:this={host}
    role="img"
    aria-label={`3D model of the course ${data.title || data.code}. Drag to turn, scroll or pinch to zoom.`}
  ></div>
  {#if unavailable}
    <p class="notice">
      This browser cannot show 3D (WebGL is off). The plan below shows the layout.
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
      <button type="button" onclick={() => view?.resetCamera()}>Reset view</button>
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
</style>
