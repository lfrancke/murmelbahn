<!-- What the counted boxes can build now, what is almost buildable, and which box to get next. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { page } from '$app/state';
  import ProductLines from '$lib/components/ProductLines.svelte';
  import SetPicture from '$lib/components/SetPicture.svelte';
  import { linesOf, ALMOST, simulationLabel } from '$lib/courses';
  import type { Lang } from '$lib/i18n/lang';
  import { localPath } from '$lib/i18n/links';
  import { t } from '$lib/i18n/messages';
  import {
    bestNextSets,
    partLabel,
    type CourseCheck,
    type CourseIndex,
    type Inventory,
    type Parts
  } from '$lib/inventory';
  import { goodFirst } from '$lib/pieces';
  import { cardPicture } from '$lib/pictures';
  import type { Box } from './BoxEditor.svelte';

  export type View = 'buildable' | 'almost' | 'next';
  let {
    index,
    result,
    inv,
    sets,
    view = $bindable(),
    title = $bindable(),
    action
  }: {
    index: CourseIndex;
    result: { buildable: CourseCheck[]; almost: CourseCheck[] };
    inv: Inventory;
    sets: Box[];
    view: View;
    /** The heading, for whoever leads here. */
    title?: HTMLElement;
    action?: Snippet;
  } = $props();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));
  const label = (part: string) => partLabel(part, lang);

  const FIRST = 8;
  const STEP = 24;
  let shown = $state(FIRST);
  const place = $derived(new Map(goodFirst(index.courses).map((c, i) => [c.code, i])));
  const listed = $derived.by(() => {
    if (view === 'next') return [];
    // Sorting is stable, so of equally short courses the good ones come first.
    const good = [...result[view]].sort(
      (a, b) => place.get(a.course.code)! - place.get(b.course.code)!
    );
    return good.sort((a, b) => a.missingTotal - b.missingTotal);
  });
  const next = $derived.by(() => {
    if (view !== 'next') return [];
    const contents: Record<string, Parts> = Object.fromEntries(sets.map((s) => [s.id, s.content]));
    const byId = new Map(sets.map((s) => [s.id, s]));
    const best = bestNextSets(inv, contents, index, 3);
    return (['small', 'large'] as const)
      .map((size) => ({ size, boxes: best[size].map((n) => ({ ...byId.get(n.id)!, ...n })) }))
      .filter((group) => group.boxes.length > 0);
  });
  const views = $derived<[View, string, number | null][]>([
    ['buildable', m.build.buildable, result.buildable.length],
    ['almost', m.build.almost, result.almost.length],
    ['next', m.build.nextBox, null]
  ]);

  function show(which: View) {
    view = which;
    shown = FIRST;
  }

  /** Small stackers stand in for large ones in pairs. */
  const swapText = ([part, sub, n]: [string, string, number]) =>
    m.build.uses(
      n * (sub.includes('Small') && !part.includes('Small') ? 2 : 1),
      label(sub),
      n,
      label(part)
    );
</script>

<div class="top">
  <h2 class="big-number" tabindex="-1" bind:this={title}>
    <strong class="circled">{result.buildable.length}</strong>
    <span>{m.build.canBuild(index.courses.length)}</span>
  </h2>
  {@render action?.()}
</div>

<div class="views" role="group" aria-label={m.build.lists}>
  {#each views as [which, name, n] (which)}
    <button type="button" class="pill" aria-pressed={view === which} onclick={() => show(which)}>
      {name}
      {#if n !== null}<span>{n}</span>{/if}
    </button>
  {/each}
</div>

{#if view === 'next'}
  {#if next.length === 0}
    <p class="notice">{m.build.noNextBox}</p>
  {:else}
    <p class="notice">{m.build.nextText}</p>
    {#each next as group (group.size)}
      <h3>{m.build.boxSizes[group.size]}</h3>
      <ol class="cards">
        {#each group.boxes as n (n.id)}
          <li>
            <a class="link-card" href={localPath(`/sets/${n.id}`, lang)}>
              <SetPicture id={n.id} kinds={n.pictures} />
              <span class="title link-name">{n.name}</span>
            </a>
            <span class="meta">{m.common.pieces(n.pieces)}</span>
            <span class="meta">
              {m.build.gained(n.gained)}{inv.sets[n.id] ? m.build.extraCopy : ''}
            </span>
          </li>
        {/each}
      </ol>
    {/each}
  {/if}
{:else if listed.length === 0}
  <p class="notice">{view === 'buildable' ? m.build.nothingYet : m.build.noneShort(ALMOST)}</p>
{:else}
  <ul class="cards">
    {#each listed.slice(0, shown) as c (c.course.code)}
      {@const sim = simulationLabel(c.course, lang)}
      <li>
        <a class="link-card" href={localPath(`/course/${c.course.code}`, lang)}>
          <img
            src={cardPicture(c.course.code)}
            alt=""
            width="480"
            height="300"
            loading="lazy"
            decoding="async"
          />
          <span class="title link-name">{c.course.title || c.course.code}</span>
        </a>
        <span class="meta">
          {m.common.pieces(c.course.pieces)}
          <ProductLines lines={linesOf(c.course)} />
        </span>
        {#if c.missing.length}
          <span class="missing">
            {m.build.missing}
            {c.missing.map(([p, n]) => `${n}× ${label(p)}`).join(', ')}
          </span>
        {/if}
        {#if sim}
          <span class="meta">
            <span class="dot" class:ok={sim.result === 'all'} class:some={sim.result === 'some'}
            ></span>
            {sim.text}
          </span>
        {/if}
        {#if c.swaps.length}<span class="meta">{c.swaps.map(swapText).join(', ')}</span>{/if}
      </li>
    {/each}
  </ul>
  <p class="after">
    {#if shown < listed.length}
      <button type="button" class="pill" onclick={() => (shown += STEP)}>{m.build.more}</button>
    {/if}
    <a href={localPath(`/courses?mine=${view}`, lang)}>{m.build.all}</a>
  </p>
{/if}

<style>
  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem 1.5rem;
  }
  .big-number {
    margin: 0;
    font-size: clamp(1.4rem, 3vw, 2.1rem);
    line-height: 1.25;
  }
  .big-number:focus {
    outline: none;
  }
  .circled {
    margin-right: 0.15em;
  }
  .views {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin: 1rem 0 1.1rem;
  }
  h3 {
    margin: 1.4rem 0 0.6rem;
    font-size: 1.1rem;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(15rem, 1fr));
    gap: 1.1rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .cards li {
    --set-picture: 100%;
    display: grid;
    align-content: start;
    gap: 0.25rem;
    padding: 0.7rem 0.7rem 0.9rem;
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-card);
  }
  .cards a {
    display: grid;
    gap: 0.5rem;
  }
  .cards img {
    display: block;
    width: 100%;
    height: auto;
    aspect-ratio: 8 / 5;
    border-radius: 9px;
    background: var(--color-table);
  }
  .title {
    font-size: 1.1rem;
    font-weight: 750;
    line-height: 1.25;
    overflow-wrap: anywhere;
  }
  .meta {
    color: var(--color-ink-soft);
    font-size: 0.9rem;
    line-height: 1.35;
  }
  .missing {
    font-size: 0.95rem;
    font-weight: 600;
    line-height: 1.35;
  }
  .dot {
    display: inline-block;
    width: 0.55rem;
    height: 0.55rem;
    margin-right: 0.2rem;
    border-radius: 50%;
    background: var(--color-line);
  }
  .dot.some {
    border: 2px solid #3f9a55;
    background: none;
  }
  .dot.ok {
    background: #3f9a55;
  }
  .notice {
    margin: 0 0 1rem;
    color: var(--color-ink-soft);
  }
  .after {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 1.25rem;
    margin: 1.1rem 0 0;
  }
  .after a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
  }
  @media (max-width: 760px) {
    .views {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 0.4rem;
      margin: 0.8rem 0;
    }
    .views .pill {
      flex-direction: column;
      gap: 0.1rem;
      padding: 0.35rem 0.3rem;
      font-size: 0.9rem;
      line-height: 1.15;
      text-align: center;
    }
    /* Picture beside the text, so that several fit on the screen. */
    .cards {
      grid-template-columns: minmax(0, 1fr);
      gap: 0.6rem;
    }
    .cards li {
      grid-template-rows: repeat(4, auto) 1fr;
      grid-template-columns: 7rem minmax(0, 1fr);
      gap: 0.1rem 0.75rem;
      min-height: 5.6rem;
      padding: 0.55rem;
    }
    /* The link spans the card, and the lines after it lie on its rows. */
    .cards a {
      grid-row: 1 / span 5;
      grid-column: 1 / -1;
      grid-template-rows: subgrid;
      grid-template-columns: subgrid;
      gap: inherit;
    }
    .cards img,
    .cards :global(.stage) {
      grid-row: 1 / span 5;
    }
    /* Firefox makes the rows as high as the file's own 300 px if this is auto. */
    .cards img {
      height: 4.375rem;
    }
    .cards li > span,
    .title {
      grid-column: 2;
    }
    /* A tap on these lines goes to the link below them. */
    .cards li > span {
      pointer-events: none;
    }
    .cards li > :nth-child(2) {
      grid-row: 2;
    }
    .cards li > :nth-child(3) {
      grid-row: 3;
    }
    .cards li > :nth-child(4) {
      grid-row: 4;
    }
    .cards li > :nth-child(5) {
      grid-row: 5;
    }
  }
</style>
