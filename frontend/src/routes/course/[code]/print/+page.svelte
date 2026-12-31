<script lang="ts">
  import { loadModels } from '$lib/scene/models';
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import PrintPlan from '$lib/components/PrintPlan.svelte';
  import SmallPiece from '$lib/components/SmallPiece.svelte';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  import type { Lang } from '$lib/i18n/lang';
  import { localPieceName } from '$lib/scene/names';
  import { planGrid } from '$lib/scene/grid';
  import { buildSteps, stackShort, stepItems, type StepItem } from '$lib/scene/steps';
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

  const grid = $derived(data.scene ? planGrid(data.scene.scene) : null);

  /** Width of a plan by its height. A wide one gets the whole width of the page. */
  const shape = $derived(grid ? (grid.box.width + 6) / (grid.box.height + 3.4) : 1);

  // Size of each step picture in pixels: about 450 dpi at 40 % of an A4 page's
  // width.
  const WIDTH = 1300;
  const HEIGHT = 930;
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

  /** Where a row of a step's list goes, in cells of the plan. */
  function place(item: StepItem): string {
    if (!data.scene || !grid) return '';
    const { scene } = data.scene;
    const index = Number(item.key.slice(1));
    if (item.key === 'plates') return '';
    switch (item.key[0]) {
      case 'r':
        return scene.rails[index].ends.map((e) => grid.name(e.cell)).join(' – ');
      case 'w':
        return `${grid.name(scene.walls[index].from)} – ${grid.name(scene.walls[index].to)}`;
      case 'l':
        return `${m.print.centre} ${grid.name(scene.layers[index].cell)}`;
      default:
        return grid.name(item.spots[0].cell);
    }
  }

  /** Said by the height missing from the plan, and by most rows of a list. */
  const onPlate = $derived(`${m.steps.on} ${m.steps.onThePlate}`);

  const railLetter = (item: StepItem) => {
    const length = data.scene?.scene.rails[Number(item.key.slice(1))].length;
    return length
      ? { Short: m.plan.railShort, Medium: m.plan.railMedium, Long: m.plan.railLong }[length]
      : '';
  };

  // The foot of every printed page. Margin boxes take only plain text from a
  // style sheet, so the course is written into one.
  const foot = $derived(
    /^[A-Z0-9]+$/.test(data.code)
      ? `<style>@page{@bottom-left{content:"${data.code} · ${page.url.host}${localPath(`/course/${data.code}`, lang)}"}}</style>`
      : ''
  );
</script>

<svelte:head>
  <meta name="robots" content="noindex" />
  <!-- eslint-disable-next-line svelte/no-at-html-tags -- the code is letters and digits only -->
  {@html foot}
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
    <p class="check">{m.print.check}</p>
    {#if data.sections.length === 0}
      <p>{m.course.noParts}</p>
    {:else}
      <div>
        {#each data.sections as section (section.title)}
          <div class="group">
            <h3>{section.title}</h3>
            <ul class="parts-grid">
              {#each section.rows as row (row.label)}
                <li>
                  <span class="tick"></span>
                  <SmallPiece label={row.label} eager />
                  <span class="n">{row.count}</span>
                  <span>{localPieceName(row.label, lang)}</span>
                </li>
              {/each}
            </ul>
          </div>
        {/each}
      </div>
    {/if}
  </section>

  {#if inBrowser && data.scene && grid && steps.length}
    <section class="key">
      <h2>{m.print.key}</h2>
      <ul>
        <li><span class="sample new"><span class="mark round">1</span></span>{m.print.newPiece}</li>
        <li><span class="sample old"></span>{m.print.oldPiece}</li>
        <li><b>{stackShort(7, lang)}</b>{m.print.heightKey}</li>
        <li><span class="mark">{m.plan.railLong}</span>{m.print.railKey}</li>
        <li><b>D7</b>{m.print.cellKey}</li>
      </ul>
    </section>
    {#each steps as step, i (i)}
      <section class="print-step" data-step={i + 1}>
        <h2>
          <span class="number">{m.print.step(i + 1, steps.length)}</span>
          {step.title}
        </h2>
        <p class="take">
          <b>{m.print.take}:</b>
          {step.parts.map((p) => `${p.count}\u00a0×\u00a0${p.label}`).join(', ')}
        </p>
        <div class="step-body" class:wide={shape > 1.5}>
          <div class="plan" style:--shape={shape}>
            <PrintPlan scene={data.scene.scene} {grid} {steps} current={i} />
          </div>
          <div class="side">
            {#if !noWebgl}
              <figure class="picture">
                {#if images[i]}
                  <img src={images[i]} alt={m.print.step(i + 1, steps.length)} />
                {:else}
                  <div class="placeholder"></div>
                {/if}
              </figure>
            {/if}
            <ol class="placements">
              {#each stepItems(data.scene.scene, step, lang).filter((x) => x.key !== 'plates') as item (item.key)}
                {@const kind = item.key[0]}
                <li>
                  {#if item.number}
                    <span class="mark round">{item.number}</span>
                  {:else if kind === 'r'}
                    <span class="mark" class:blank={!railLetter(item)}>{railLetter(item)}</span>
                  {:else}
                    <span class="mark" class:layer={kind === 'l'} class:wall={kind === 'w'}></span>
                  {/if}
                  <span>
                    <b>{place(item)}</b>
                    {item.label}{#if item.detail && kind !== 'r' && item.detail !== onPlate}<span
                        class="on"
                      >
                        {item.detail}
                      </span>{/if}
                  </span>
                </li>
              {/each}
            </ol>
          </div>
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
  .check,
  .take {
    margin: 0 0 0.6rem;
  }
  ul,
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .group {
    margin-bottom: 1rem;
  }
  .parts-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(15rem, 1fr));
    gap: 0.35rem 1.25rem;
  }
  .parts-grid li {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    break-inside: avoid;
    --small-piece: 3rem;
    --small-piece-ground: transparent;
  }
  .tick {
    flex: none;
    width: 1.1rem;
    height: 1.1rem;
    border: 1.5px solid var(--color-ink);
    border-radius: 3px;
  }
  .n {
    min-width: 1.6rem;
    font-size: 1.15em;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  .key {
    break-inside: avoid;
  }
  .key ul {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(18rem, 100%), 1fr));
    gap: 0.4rem 1.5rem;
  }
  .key li {
    display: grid;
    grid-template-columns: 3.4rem minmax(0, 1fr);
    align-items: center;
  }
  .sample {
    display: grid;
    place-items: center;
    width: 2.4rem;
    height: 2.1rem;
  }
  .sample.new {
    border: 3px solid var(--color-ink);
  }
  .sample.old {
    border: 1px solid #8c8c8c;
    background: repeating-linear-gradient(45deg, #fff 0 3px, #b4b4b4 3px 4px);
  }
  .number {
    margin-right: 0.6rem;
  }
  .step-body {
    display: grid;
    grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
    gap: 1rem;
    align-items: start;
  }
  .plan {
    width: min(100%, var(--plan-height, 40rem) * var(--shape));
    margin-inline: auto;
  }
  .step-body.wide {
    grid-template-columns: minmax(0, 1fr);
  }
  .wide .side:has(.picture) {
    display: grid;
    grid-template-columns: minmax(0, 3fr) minmax(0, 7fr);
    gap: 1rem;
  }
  .picture {
    margin: 0 0 0.5rem;
  }
  .picture img,
  .placeholder {
    display: block;
    width: 100%;
    aspect-ratio: 130 / 93;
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
    padding: 0.12rem 0;
  }
  .on {
    margin-left: 0.3em;
    color: var(--color-ink-soft);
  }
  .mark {
    flex: none;
    display: inline-grid;
    place-items: center;
    width: 1.5rem;
    height: 1.5rem;
    border: 2px solid var(--color-ink);
    background: #fff;
    font-size: 0.9em;
    font-weight: 700;
    line-height: 1;
  }
  .mark.round {
    border-radius: 50%;
  }
  .mark.layer {
    align-self: center;
    border-style: dashed;
  }
  .mark.wall {
    align-self: center;
    height: 0;
    border-width: 3px 0 0;
  }
  .mark.blank {
    border-color: transparent;
  }
  .sample .mark,
  .sample,
  .mark {
    print-color-adjust: exact;
    -webkit-print-color-adjust: exact;
  }
  .offscreen {
    position: fixed;
    left: -10000px;
    top: 0;
    width: 1300px;
    height: 930px;
    pointer-events: none;
  }
  @media screen and (max-width: 760px) {
    .step-body,
    .wide .side:has(.picture) {
      grid-template-columns: minmax(0, 1fr);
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
      color: #000;
      font-size: 11pt;
    }
    .sheet > :global(* + *) {
      margin-top: 4mm;
    }
    .print-step {
      break-inside: avoid;
    }
    .parts-grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 1mm 4mm;
    }
    .parts-grid li {
      --small-piece: 12mm;
      line-height: 1.15;
    }
    .key ul {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 1mm 6mm;
    }
    /* Two steps fit on a page, on A4 and on Letter. */
    .plan {
      --plan-height: 100mm;
    }
    .wide .plan {
      --plan-height: 68mm;
    }
    .wide .side:has(.picture) {
      grid-template-columns: 44mm minmax(0, 1fr);
      gap: 5mm;
    }
    .placements .mark {
      width: 5mm;
      height: 5mm;
      font-size: 10pt;
    }
    .placements .wall {
      height: 0;
    }
    .step-body.wide {
      gap: 1mm;
    }
    .step-body {
      gap: 4mm;
    }
    .picture {
      margin-bottom: 1mm;
    }
    .take {
      margin-bottom: 1.5mm;
      line-height: 1.25;
    }
    .placements li {
      padding: 0.3mm 0;
      line-height: 1.2;
    }
    .on {
      color: #000;
    }
    h2 {
      margin-bottom: 1mm;
      padding-top: 1.5mm;
      break-after: avoid;
      font-size: 14pt;
    }
    h3 {
      break-after: avoid;
      font-size: 11pt;
    }
    .group {
      margin-bottom: 3mm;
    }
    .head {
      border-top: 0;
      padding-top: 0;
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
    .picture img {
      print-color-adjust: exact;
      -webkit-print-color-adjust: exact;
    }
  }
  @page {
    margin: 13mm 12mm 14mm;
    font: 9pt sans-serif;
    @bottom-right {
      content: counter(page) ' / ' counter(pages);
    }
  }
</style>
