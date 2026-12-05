<script lang="ts">
  import { onMount } from 'svelte';
  import type { SceneResponse } from '$lib/scene/types';
  import type { CourseView } from '$lib/scene/render';
  import { buildSteps } from '$lib/scene/steps';

  let { data }: { data: SceneResponse } = $props();

  const steps = $derived(buildSteps(data.scene));
  let step = $state(0);
  let host: HTMLDivElement;
  let view = $state<CourseView | null>(null);
  let showList = $state(false);
  const current = $derived(steps[step]);

  function go(to: number) {
    step = Math.max(0, Math.min(steps.length - 1, to));
    view?.setStep(step);
  }

  function start() {
    showList = true;
  }

  onMount(() => {
    let disposed = false;
    let created: CourseView | null = null;
    // The 3D view starts when the section scrolls into sight, so the page
    // does not pay for two WebGL scenes up front.
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      observer.disconnect();
      import('$lib/scene/render').then((render) => {
        if (disposed || !render.webglAvailable()) return;
        created = render.createCourseView(host, data, { autoplay: false, steps });
        created.setStep(step);
        view = created;
      });
    });
    observer.observe(host);
    return () => {
      disposed = true;
      observer.disconnect();
      created?.dispose();
    };
  });
</script>

<div class="build">
  <div class="stage-wrap">
    <div
      class="stage"
      bind:this={host}
      role="img"
      aria-label={`Course after build step ${step + 1}`}
    ></div>
    <div class="nav">
      <button type="button" onclick={() => go(step - 1)} disabled={step === 0}>Back</button>
      <label class="slider">
        <span class="sr-only">Build step</span>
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
        disabled={step === steps.length - 1}>Next</button
      >
    </div>
  </div>
  <div class="panel" aria-live="polite">
    <p class="count">Step {step + 1} of {steps.length}</p>
    <h3>{current?.title}</h3>
    <ul class="parts">
      {#each current?.parts ?? [] as p (p.label)}
        <li><span class="n">{p.count}×</span> {p.label}</li>
      {/each}
    </ul>
    {#if !showList}
      <button type="button" class="link" onclick={start}>Show all steps as a list</button>
    {/if}
  </div>
</div>

{#if showList}
  <ol class="all">
    {#each steps as s, i (i)}
      <li>
        <button type="button" class="step-link" onclick={() => go(i)}>
          <strong>Step {i + 1}</strong>
          {s.title}
        </button>
        <span class="list">{s.parts.map((p) => `${p.count}× ${p.label}`).join(', ')}</span>
      </li>
    {/each}
  </ol>
{/if}

<noscript>
  <ol class="all">
    {#each steps as s, i (i)}
      <li>
        <strong>Step {i + 1}</strong>
        {s.title}: {s.parts.map((p) => `${p.count}× ${p.label}`).join(', ')}
      </li>
    {/each}
  </ol>
</noscript>

<style>
  .build {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 18rem;
    gap: 1rem;
    align-items: start;
  }
  .stage-wrap {
    background: #1d3a2c;
    border-radius: 0.9rem;
    overflow: hidden;
    box-shadow: inset 0 0 0 1px rgba(243, 237, 224, 0.08);
  }
  .stage {
    height: min(60vh, 520px);
    min-height: 300px;
    touch-action: none;
  }
  .stage :global(canvas) {
    display: block;
    width: 100%;
    height: 100%;
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.6rem 0.75rem;
    background: rgba(0, 0, 0, 0.2);
  }
  .nav button {
    font:
      600 0.95rem/1 'Barlow Condensed',
      'Barlow',
      sans-serif;
    text-transform: uppercase;
    letter-spacing: 0.02em;
    min-height: 44px;
    padding: 0 1rem;
    border-radius: 999px;
    border: 0;
    background: rgba(243, 237, 224, 0.92);
    color: #1d3a2c;
    cursor: pointer;
  }
  .nav .next {
    background: #c23e17;
    color: #fff;
  }
  .nav button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .slider {
    flex: 1;
  }
  .slider input {
    width: 100%;
    accent-color: #f0b33c;
  }
  .panel {
    background: rgba(0, 0, 0, 0.18);
    border-radius: 0.9rem;
    padding: 1rem 1.1rem;
  }
  .count {
    margin: 0;
    color: #f0b33c;
    font:
      600 0.85rem 'Barlow Condensed',
      sans-serif;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .panel h3 {
    margin: 0.2rem 0 0.7rem;
    font-size: 1.35rem;
    line-height: 1.15;
  }
  .parts {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.3rem;
  }
  .n {
    display: inline-block;
    min-width: 2.2rem;
    font-weight: 600;
    color: #f0b33c;
  }
  .link {
    margin-top: 1rem;
    background: none;
    border: 0;
    padding: 0;
    color: #f3ede0;
    text-decoration: underline;
    cursor: pointer;
  }
  .all {
    margin: 1.25rem 0 0;
    padding-left: 0;
    list-style: none;
    display: grid;
    gap: 0.5rem;
  }
  .step-link {
    background: none;
    border: 0;
    padding: 0;
    color: #f3ede0;
    cursor: pointer;
    text-align: left;
  }
  .list {
    display: block;
    color: #b6c2b9;
    font-size: 0.9rem;
  }
  @media (max-width: 760px) {
    .build {
      grid-template-columns: 1fr;
    }
  }
  @media print {
    .stage-wrap,
    .link {
      display: none;
    }
  }
</style>
