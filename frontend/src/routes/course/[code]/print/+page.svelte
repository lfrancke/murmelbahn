<script lang="ts">
  import { loadModels } from '$lib/scene/models';
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import CoursePlan from '$lib/components/CoursePlan.svelte';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  import type { Lang } from '$lib/i18n/lang';
  import { localPieceName } from '$lib/scene/names';
  import { buildSteps } from '$lib/scene/steps';
  import type { CourseView } from '$lib/scene/render';

  let { data } = $props();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));
  const steps = $derived(data.scene ? buildSteps(data.scene.scene, lang) : []);
  const pieceCount = $derived(
    data.sections.reduce(
      (sum: number, s: { rows: { count: number }[] }) =>
        sum + s.rows.reduce((a, r) => a + r.count, 0),
      0
    )
  );

  // Size of each step picture in pixels: about 300 dpi at two thirds of an A4
  // page's width.
  const WIDTH = 1600;
  const HEIGHT = 1000;
  let images = $state<string[]>([]);
  let done = $state(0);
  let noWebgl = $state(false);
  let host: HTMLDivElement;
  let cancelled = false;
  // Every step draws the whole course so far. For a large course that is tens
  // of megabytes, more than the server has memory for.
  let inBrowser = $state(false);

  const ready = $derived(!data.scene || noWebgl || done === steps.length);

  async function prepare() {
    if (!data.scene || steps.length === 0) return;
    const [render] = await Promise.all([
      import('$lib/scene/render'),
      // Pictures cannot improve later, so they wait for the models a moment.
      Promise.race([
        loadModels(data.scene.scene).catch(() => {}),
        new Promise((r) => setTimeout(r, 8000))
      ])
    ]);
    if (!render.webglAvailable()) {
      noWebgl = true;
      return;
    }
    // One renderer for every picture, so a long course does not open a WebGL
    // context per step.
    const view: CourseView = render.createCourseView(host, data.scene, {
      autoplay: false,
      steps,
      light: true
    });
    try {
      for (let i = 0; i < steps.length; i++) {
        if (cancelled) return;
        images[i] = view.still(i, WIDTH, HEIGHT);
        done = i + 1;
        // Let the page paint the progress between pictures.
        await new Promise((r) => setTimeout(r, 0));
      }
    } finally {
      view.dispose();
    }
  }

  onMount(() => {
    inBrowser = true;
    prepare();
    return () => {
      cancelled = true;
    };
  });

  const builtUpTo = (i: number) => ({
    tiles: new Set(steps.slice(0, i + 1).flatMap((s) => s.tiles)),
    rails: new Set(steps.slice(0, i + 1).flatMap((s) => s.rails))
  });
</script>

<svelte:head>
  <meta name="robots" content="noindex" />
</svelte:head>

<article class="sheet">
  <header class="head">
    <p class="kicker">{m.course.buildTitle}</p>
    <h1>{data.title}</h1>
    <dl class="spec">
      <div>
        <dt>{m.course.code}</dt>
        <dd class="article-no">{data.code}</dd>
      </div>
      <div>
        <dt>{m.course.edition}</dt>
        <dd>{data.version}</dd>
      </div>
      {#if pieceCount > 0}
        <div>
          <dt>{m.course.pieces}</dt>
          <dd>{pieceCount}</dd>
        </div>
      {/if}
      {#if steps.length}
        <div>
          <dt>{m.print.steps}</dt>
          <dd>{steps.length}</dd>
        </div>
      {/if}
    </dl>
  </header>

  <div class="controls" aria-live="polite">
    <a href={localPath(`/course/${data.code}`, page.data.lang)}>{m.print.back}</a>
    <button type="button" class="pill primary" disabled={!ready} onclick={() => window.print()}>
      {m.print.print}
    </button>
    <span class="print-status">
      {#if !data.scene}
        {m.print.noScene}
      {:else if noWebgl}
        {m.print.noWebgl}
      {:else if done < steps.length}
        {m.print.preparing(done + 1, steps.length)}
      {:else}
        {m.print.ready(steps.length)}
      {/if}
    </span>
  </div>

  <section class="parts">
    <h2>{m.course.parts}</h2>
    {#if data.sections.length === 0}
      <p>{m.course.noParts}</p>
    {:else}
      <div class="parts-grid">
        {#each data.sections as section (section.title)}
          <div>
            <h3>{section.title}</h3>
            <ul>
              {#each section.rows as row (row.label)}
                <li>
                  <span class="n">{row.count}</span>
                  {localPieceName(row.label, lang)}
                </li>
              {/each}
            </ul>
          </div>
        {/each}
      </div>
    {/if}
  </section>

  {#if inBrowser && data.scene && steps.length}
    <p class="print-hint">{m.print.hint}</p>
    {#each steps as step, i (i)}
      {@const built = builtUpTo(i)}
      <section class="print-step" data-step={i + 1}>
        <h2>
          <span class="number">{m.print.step(i + 1, steps.length)}</span>
          {step.title}
        </h2>
        <div class="step-top">
          <figure class="picture">
            {#if images[i]}
              <img src={images[i]} alt={m.print.step(i + 1, steps.length)} />
            {:else if !noWebgl}
              <div class="placeholder"></div>
            {/if}
          </figure>
          <div class="plan">
            <CoursePlan
              data={data.scene}
              built={built.tiles}
              builtRails={built.rails}
              marked={new Set(step.tiles)}
              compact
              light
            />
          </div>
        </div>
        <div class="step-lists">
          {#if step.placements.length}
            <div>
              <h3>{m.print.add}</h3>
              <ol class="placements">
                {#each step.placements as p, n (n)}
                  <li>
                    <span class="print-badge">{n + 1}</span>
                    <span>
                      {p.label}{#if p.stack}<small>
                          {p.tile < 0 ? m.steps.of : m.steps.on}
                          {p.stack}
                        </small>{/if}
                    </span>
                  </li>
                {/each}
              </ol>
            </div>
          {/if}
          {#if step.parts.length}
            <div>
              <h3>{m.print.parts}</h3>
              <ul class="step-parts">
                {#each step.parts as part (part.label)}
                  <li><span class="n">{part.count}</span> {part.label}</li>
                {/each}
              </ul>
            </div>
          {/if}
        </div>
      </section>
    {/each}
  {/if}
</article>

<div class="offscreen" bind:this={host} aria-hidden="true"></div>

<style>
  .sheet {
    display: grid;
    gap: 1.5rem;
  }
  .head {
    padding-top: 0.9rem;
    border-top: 3px solid var(--color-ink);
  }
  .kicker {
    margin: 0 0 0.3rem;
    font-weight: 650;
  }
  h1 {
    margin: 0;
    font-size: clamp(2rem, 4.5vw, 3.4rem);
    line-height: 1;
    overflow-wrap: anywhere;
  }
  .spec {
    display: flex;
    flex-wrap: wrap;
    margin: 1rem 0 0;
    border-block: 1px solid var(--color-line);
  }
  .spec div {
    padding: 0.5rem 1.25rem 0.5rem 0;
    margin-right: 1.25rem;
  }
  .spec dt {
    font-size: 0.8rem;
    color: var(--color-ink-soft);
  }
  .spec dd {
    margin: 0;
    font-weight: 700;
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.75rem 1.5rem;
  }
  .print-status {
    color: var(--color-ink-soft);
  }
  h2 {
    margin: 0 0 0.6rem;
    padding-top: 0.6rem;
    border-top: 2px solid var(--color-ink);
    font-size: 1.35rem;
  }
  h3 {
    margin: 0 0 0.35rem;
    font-size: 0.95rem;
  }
  .parts-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr));
    gap: 1rem 2rem;
  }
  ul,
  ol {
    margin: 0 0 0.9rem;
    padding: 0;
    list-style: none;
  }
  li {
    padding: 0.12rem 0;
    break-inside: avoid;
  }
  .n {
    display: inline-block;
    min-width: 2.2rem;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .print-hint {
    margin: 0;
    color: var(--color-ink-soft);
  }
  .number {
    margin-right: 0.6rem;
  }
  .step-top {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 1fr);
    break-inside: avoid;
    gap: 1rem;
    align-items: start;
  }
  .step-lists {
    display: grid;
    grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
    gap: 1rem;
    margin-top: 0.75rem;
  }
  .picture {
    margin: 0;
    border: 1px solid var(--color-line);
  }
  .picture img,
  .placeholder {
    display: block;
    width: 100%;
    aspect-ratio: 16 / 10;
  }
  .placeholder {
    background: repeating-linear-gradient(
      45deg,
      var(--color-paper),
      var(--color-paper) 8px,
      var(--color-line) 8px,
      var(--color-line) 9px
    );
  }
  .placements li {
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
  }
  .placements small {
    margin-left: 0.35em;
    color: var(--color-ink-soft);
  }
  .print-badge {
    flex: none;
    display: inline-grid;
    place-items: center;
    width: 1.45rem;
    height: 1.45rem;
    border: 2px solid var(--color-ink);
    border-radius: 50%;
    background: #f0b33c;
    font-size: 0.8rem;
    font-weight: 700;
  }
  .offscreen {
    position: fixed;
    left: -10000px;
    top: 0;
    width: 1600px;
    height: 1000px;
    pointer-events: none;
  }
  @media (max-width: 760px) {
    .step-top,
    .step-lists {
      grid-template-columns: 1fr;
    }
  }
  @media print {
    :global(body > header),
    :global(body > footer),
    :global(header:has(> nav)),
    :global(footer) {
      display: none !important;
    }
    :global(main.wrap) {
      padding: 0 !important;
      max-width: none !important;
    }
    .controls,
    .offscreen {
      display: none;
    }
    .sheet {
      display: block;
      font-size: 9.5pt;
    }
    .sheet > :global(* + *) {
      margin-top: 0.8rem;
    }
    .parts {
      break-after: page;
    }
    .print-step {
      padding-top: 0.1rem;
    }
    .step-lists {
      margin-top: 0.4rem;
    }
    .plan :global(svg) {
      max-height: 62mm;
    }
    h2 {
      margin-bottom: 0.35rem;
      padding-top: 0.35rem;
    }
    ul,
    ol {
      margin-bottom: 0.4rem;
    }
    :global(html),
    :global(body) {
      background: #fff !important;
    }
    /* A page-high flex column adds an empty sheet after the last step. */
    :global(body) {
      display: block !important;
      min-height: 0 !important;
    }
    .print-step:last-of-type ul,
    .print-step:last-of-type ol {
      margin-bottom: 0;
    }
    .step-top {
      grid-template-columns: minmax(0, 2fr) minmax(0, 1fr);
    }
    .step-lists {
      grid-template-columns: minmax(0, 2fr) minmax(0, 1fr);
    }
    h2 {
      break-after: avoid;
    }
    .head {
      border-top: 0;
      padding-top: 0;
    }
    h2 {
      font-size: 13pt;
    }
    h3 {
      font-size: 10pt;
    }
    li {
      padding: 0.04rem 0;
    }
    .print-badge {
      width: 1.2rem;
      height: 1.2rem;
      font-size: 0.7rem;
    }
    .print-badge {
      print-color-adjust: exact;
      -webkit-print-color-adjust: exact;
    }
    .picture img {
      print-color-adjust: exact;
      -webkit-print-color-adjust: exact;
    }
  }
  @page {
    margin: 12mm;
  }
</style>
