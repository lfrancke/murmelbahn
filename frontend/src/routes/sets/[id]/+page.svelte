<script lang="ts">
  import { page } from '$app/state';
  import PiecePicture from '$lib/components/PiecePicture.svelte';
  import SetPicture from '$lib/components/SetPicture.svelte';
  import { encodeParams } from '$lib/generator';
  import { localPath } from '$lib/i18n/links';
  import { t } from '$lib/i18n/messages';
  import { setTexts } from '$lib/i18n/set-page';
  import {
    emptyInventory,
    loadInventory,
    saveInventory,
    type CourseIndex,
    type Inventory,
    type Parts
  } from '$lib/inventory';
  import { breadcrumbs, jsonLdScript, webPage } from '$lib/jsonld';
  import { cardPicture } from '$lib/pictures';
  import { piecePath } from '$lib/pieces';
  import { localPieceName, pieceLabel } from '$lib/scene/names';
  import { arrival, bestCourses, manualUrl, ownGains, withCount } from '$lib/set-page';

  let { data } = $props();
  const lang = $derived(page.data.lang);
  const m = $derived(t(lang));
  const s = $derived(setTexts(lang));

  /** Special pieces shown with a picture before the rest is only counted. */
  const SPECIAL = 6;
  const special = $derived(data.special.slice(0, SPECIAL));

  let inv = $state<Inventory>(emptyInventory());
  let loaded = $state(false);
  let own = $state.raw<{ contents: Record<string, Parts>; index: CourseIndex } | null>(null);
  const count = $derived(inv.sets[data.id] ?? 0);
  const counted = $derived(
    Object.keys(inv.sets).length > 0 || Object.keys(inv.corrections).length > 0
  );
  /** Whether there are boxes besides this one, which is what makes the answer personal. */
  const others = $derived(
    Object.keys(inv.sets).some((id) => id !== data.id) || Object.keys(inv.corrections).length > 0
  );

  $effect(() => {
    inv = loadInventory();
    loaded = true;
  });

  // Only visitors who counted boxes need every set and course.
  $effect(() => {
    if (!others || own) return;
    Promise.all([
      fetch('/api/set/list').then((r) => r.json() as Promise<Record<string, { content: Parts }>>),
      fetch('/api/courses/index').then((r) => r.json() as Promise<CourseIndex>)
    ])
      .then(([sets, index]) => {
        const contents = Object.fromEntries(Object.entries(sets).map(([id, x]) => [id, x.content]));
        own = { contents, index };
      })
      // Without an answer the page stays as it is for everyone.
      .catch(() => {});
  });

  const mine = $derived(others && own ? ownGains(data.id, inv, own.contents, own.index) : null);
  /** Pieces in the other boxes, by the names the page uses. */
  const have = $derived.by(() => {
    if (!mine) return null;
    const byLabel: Record<string, number> = {};
    for (const [part, n] of Object.entries(mine.others)) {
      const label = pieceLabel(part);
      byLabel[label] = (byLabel[label] ?? 0) + n;
    }
    return byLabel;
  });
  const haveKinds = $derived(have ? data.pieces.filter((p) => (have[p.label] ?? 0) > 0).length : 0);
  const courses = $derived(
    mine
      ? bestCourses(mine.courses, 6).map((c) => ({ ...c, arrival: arrival(c) }))
      : (data.gains?.best ?? [])
  );

  function setCount(n: number) {
    // Another tab may have counted boxes since this page opened.
    inv = withCount(loadInventory(), data.id, n);
    saveInventory(inv);
  }

  const generateLink = $derived.by(() => {
    if (!data.generate) return null;
    const inventory = counted
      ? withCount($state.snapshot(inv) as Inventory, data.id, Math.max(1, count))
      : { sets: data.generate.sets, corrections: {} };
    const p = encodeParams({
      inventory: { sets: inventory.sets, corrections: inventory.corrections },
      required: data.generate.required,
      size: data.generate.size
    });
    return localPath(`/generate?p=${p}`, lang);
  });

  const jsonLd = $derived([
    webPage(page.data.origin, lang, `/sets/${data.id}`, data.seo.title, {
      '@type': 'Thing',
      name: `GraviTrax ${data.name}`,
      ...(data.otherName ? { alternateName: `GraviTrax ${data.otherName}` } : {}),
      ...(data.facts.articles ? { identifier: data.facts.articles } : {})
    }),
    breadcrumbs(page.data.origin, lang, [
      [m.sets.title, '/sets'],
      [data.name, `/sets/${data.id}`]
    ])
  ]);
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
<svelte:head>{@html jsonLdScript(jsonLd)}</svelte:head>

{#snippet name(label: string)}
  {@const path = piecePath(label)}
  {#if path}
    <a href={localPath(path, lang)}>{localPieceName(label, lang)}</a>
  {:else}
    <span>{localPieceName(label, lang)}</span>
  {/if}
{/snippet}

<p class="back"><a href={localPath('/sets', lang)}>← {s.back}</a></p>
<header class="head">
  <div>
    <h1 class="page-title">{data.name}</h1>
    <dl class="facts" aria-label={s.facts}>
      {#if data.otherName}
        <div>
          <dt>{s.otherName}</dt>
          <dd lang={lang === 'de' ? 'en' : 'de'}>{data.otherName}</dd>
        </div>
      {/if}
      <div>
        <dt>{s.count}</dt>
        <dd>
          {data.total}
          {#if data.facts.pieces && data.facts.pieces !== data.total}
            <small>{s.official(data.facts.pieces)}</small>
          {/if}
        </dd>
      </div>
      {#if data.facts.articles}
        <div>
          <dt>{s.articles(data.facts.articles.length)}</dt>
          <dd>{data.facts.articles.join(', ')}</dd>
        </div>
      {/if}
      {#if data.facts.year}
        <div>
          <dt>{s.year}</dt>
          <dd>{data.facts.year}</dd>
        </div>
      {/if}
      {#if data.facts.shop}
        <div>
          <dt>{s.shop}</dt>
          <dd>{s.shops[data.facts.shop]}</dd>
        </div>
      {/if}
      {#if data.facts.manual}
        <div>
          <dt>{s.manual}</dt>
          <dd><a href={manualUrl(data.facts.manual)} rel="external">{s.manualLink}</a></dd>
        </div>
      {/if}
    </dl>
    {#if data.note}<p class="note">{data.note}</p>{/if}
  </div>
  {#if data.pictures.length > 0}
    <div class="stage"><SetPicture id={data.id} kinds={data.pictures} /></div>
  {/if}
  <div class="own" class:owned={count > 0} class:loaded>
    <span class="own-title" id="own-title">{s.own}</span>
    <div class="stepper" role="group" aria-label={m.build.howMany(data.name)}>
      <button
        type="button"
        aria-label={m.build.oneLess(data.name)}
        disabled={count === 0}
        onclick={() => setCount(count - 1)}
      >
        −
      </button>
      <output aria-live="polite">{count}</output>
      <button
        type="button"
        aria-label={m.build.oneMore(data.name)}
        onclick={() => setCount(count + 1)}
      >
        +
      </button>
    </div>
    <p>
      {s.ownStored}
      <a href={localPath('/build', lang)}>{s.allBoxes}</a>
    </p>
  </div>
</header>

<section class="part">
  <h2>{s.contents}</h2>
  {#if special.length > 0}
    <h3>{s.special}</h3>
    <ul class="special">
      {#each special as p (p.label)}
        <li>
          <PiecePicture label={p.label} />
          <span class="title">{@render name(p.label)}</span>
          <span class="meta">{s.specialPiece(p.otherSets)}</span>
          {#if p.courses !== null}<span class="meta">{s.used(p.courses)}</span>{/if}
        </li>
      {/each}
    </ul>
    {#if data.special.length > SPECIAL}
      <p class="note">{s.moreSpecial(data.special.length - SPECIAL)}</p>
    {/if}
    <h3>{s.all}</h3>
  {/if}
  {#if have}<p class="note">{s.haveAll(haveKinds, data.pieces.length)}</p>{/if}
  <ul class="pieces">
    {#each data.pieces as p (p.label)}
      <li>
        <PiecePicture label={p.label} />
        <span class="n">{p.count}×</span>
        <span class="text">
          {@render name(p.label)}
          {#if have}<small class:some={(have[p.label] ?? 0) > 0}>
              {s.have(have[p.label] ?? 0)}
            </small>{/if}
        </span>
      </li>
    {/each}
  </ul>
</section>

<section class="part">
  <h2>{s.build}</h2>
  {#if data.gains}
    <div class="gains" aria-live="polite">
      {#if mine}
        <p class="mine">
          {count > 0 ? s.mineNeeds(mine.courses.length) : s.mineAdds(mine.courses.length)}
        </p>
      {/if}
      <p>{s.alone(data.gains.alone, data.gains.courses)}</p>
      {#if !mine && data.gains.starter}
        <p>
          {s.starter(data.gains.starter.gained, data.gains.starter.before, data.gains.starter.name)}
        </p>
      {/if}
    </div>
    {#if courses.length > 0}
      <ul class="cards">
        {#each courses as c (c.code)}
          <li>
            <a href={localPath(`/course/${c.code}`, lang)}>
              <img
                src={cardPicture(c.code)}
                alt=""
                width="480"
                height="300"
                loading="lazy"
                decoding="async"
              />
              <span class="title">{c.title || c.code}</span>
            </a>
            <span class="meta">{m.common.pieces(c.pieces)}</span>
            {#if c.arrival > 0}<span class="meta">{s.arrival[c.arrival]}</span>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  {:else}
    <p class="note">{s.unavailable}</p>
  {/if}
  <div class="ways">
    {#if generateLink}
      <a class="pill primary" href={generateLink} data-sveltekit-preload-data="off">{s.generate}</a>
    {/if}
    {#each data.editions as e (e.id)}
      <a class="pill" href={localPath(`/sets/compare?s=${data.id}&s=${e.id}`, lang)}>
        {s.edition(e.name)}
      </a>
    {/each}
    <a class="pill" href={localPath(`/sets/compare?s=${data.id}`, lang)}>{s.compare}</a>
  </div>
</section>

<style>
  .back {
    margin: 0;
  }
  .back a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    color: var(--color-ink);
  }
  a {
    color: var(--color-ink);
  }
  .head {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 20rem);
    gap: 1.5rem clamp(1.5rem, 4vw, 4rem);
    grid-template-rows: auto 1fr;
    align-items: start;
  }
  .head > :first-child {
    grid-row: 1 / -1;
  }
  .stage {
    --set-picture: 100%;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 1rem 2.25rem;
    margin: 1.5rem 0 0;
  }
  .facts dt {
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .facts dd {
    margin: 0.1rem 0 0;
    font-weight: 650;
  }
  .facts small {
    display: block;
    color: var(--color-ink-soft);
    font-size: 0.9rem;
    font-weight: 400;
  }
  .facts a,
  .own a {
    text-decoration: underline;
    text-underline-offset: 0.2em;
  }
  .note {
    max-width: 44rem;
    margin: 1rem 0;
    color: var(--color-ink-soft);
  }
  .own {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 0.5rem 1rem;
    padding: 1rem 1.1rem;
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-card);
    /* It counts in the browser, so it only shows where that works. */
    visibility: hidden;
  }
  .own.loaded {
    visibility: visible;
  }
  @media (scripting: none) {
    .own {
      display: none;
    }
  }
  .own.owned {
    background: var(--color-brass-soft);
  }
  .own-title {
    font-weight: 700;
  }
  .own p {
    grid-column: 1 / -1;
    margin: 0;
    font-size: 0.9rem;
  }
  .stepper {
    display: flex;
    align-items: center;
    gap: 0.25rem;
  }
  .stepper button {
    width: 44px;
    height: 44px;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font-size: 1.3rem;
    cursor: pointer;
  }
  .stepper button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .stepper output {
    min-width: 2.5ch;
    text-align: center;
    font-weight: 650;
  }
  .part {
    margin-top: clamp(2rem, 4vw, 3rem);
    padding-top: 0.7rem;
    border-top: 1px solid var(--color-line);
  }
  h2 {
    margin: 0 0 1rem;
    font-size: 1.6rem;
  }
  h3 {
    margin: 1.75rem 0 0.75rem;
    font-size: 1.15rem;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .special {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(12rem, 1fr));
    gap: 1.25rem;
  }
  .special li,
  .cards li {
    display: grid;
    align-content: start;
    gap: 0.15rem;
    min-width: 0;
  }
  .special .title {
    margin-top: 0.4rem;
  }
  .title {
    font-weight: 650;
    overflow-wrap: anywhere;
  }
  .meta {
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .pieces {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(17rem, 1fr));
    gap: 0 2rem;
  }
  .pieces li {
    display: grid;
    grid-template-columns: 4rem 3rem minmax(0, 1fr);
    align-items: center;
    gap: 0.75rem;
    padding: 0.5rem 0;
    border-bottom: 1px solid var(--color-line);
  }
  .pieces .n {
    text-align: right;
    font-weight: 750;
  }
  .pieces .text {
    overflow-wrap: anywhere;
  }
  .special a,
  .pieces .text a {
    display: inline-block;
    padding: 0.2rem 0;
  }
  .pieces small {
    display: block;
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .pieces small.some {
    color: var(--color-ink);
    font-weight: 650;
  }
  .gains p {
    max-width: 44rem;
    margin: 0 0 0.4rem;
  }
  .gains .mine {
    font-size: 1.15rem;
    font-weight: 700;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(12rem, 1fr));
    gap: 1.75rem 1.25rem;
    margin-top: 1.25rem;
  }
  .cards img {
    display: block;
    width: 100%;
    height: auto;
    aspect-ratio: 8 / 5;
    margin-bottom: 0.4rem;
    border-radius: var(--radius-control);
    background: var(--color-table);
  }
  .ways {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    margin-top: 1.75rem;
  }
  .ways .pill {
    padding-block: 0.5rem;
    text-align: center;
  }
  @media (max-width: 760px) {
    .head {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: none;
    }
    .head > :first-child {
      grid-row: auto;
    }
    .stage {
      --set-picture: min(100%, 18rem);
    }
    .facts {
      gap: 0.75rem 1.75rem;
      margin-top: 1rem;
    }
    .special,
    .cards {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 1.25rem 0.9rem;
    }
    .pieces {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
