<script lang="ts">
  import { itemList, jsonLdScript } from '$lib/jsonld';
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import FavouriteButton from '$lib/components/FavouriteButton.svelte';
  import ProductLines from '$lib/components/ProductLines.svelte';
  import PiecePicker from '$lib/components/PiecePicker.svelte';
  import {
    ALMOST,
    PAGE_SIZE,
    countOf,
    filterInBrowser,
    filterQuery,
    linesOf,
    needsBrowser,
    simulationLabel,
    type CourseFilter
  } from '$lib/courses';
  import { COLLECTIONS } from '$lib/collections';
  import { favourites } from '$lib/favourites.svelte';
  import { cardPicture } from '$lib/pictures';
  import {
    checkCourse,
    loadInventory,
    totalParts,
    type CourseIndex,
    type IndexedCourse,
    type Parts
  } from '$lib/inventory';

  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  import type { Lang } from '$lib/i18n/lang';

  let { data } = $props();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));

  let have = $state.raw<Parts | null>(null);
  /** With boxes counted, the courses closest to them come first unless the address says otherwise. */
  const byBoxes = $derived(
    have !== null && data.filter.page === 1 && !page.url.searchParams.has('sort')
  );
  const filter = $derived<CourseFilter>(
    byBoxes ? { ...data.filter, sort: 'missing' } : data.filter
  );

  // Form state starts from the address and is sent back to it on change.
  let q = $state('');
  let min = $state<string | number | null>('');
  let max = $state<string | number | null>('');
  let plates = $state<string | number | null>('');
  let collection = $state('');
  let complete = $state(false);
  let why = $state<CourseFilter['why']>('any');
  type Choice = CourseFilter['pro'];
  let pro = $state<Choice>('any');
  let power = $state<Choice>('any');
  let skytrax = $state<Choice>('any');
  let sort = $state<CourseFilter['sort']>('good');
  $effect.pre(() => {
    const f = data.filter;
    q = f.q;
    min = f.min === null ? '' : String(f.min);
    max = f.max === null ? '' : String(f.max);
    plates = f.plates === null ? '' : String(f.plates);
    collection = f.collection;
    complete = f.complete;
    why = f.why;
    pro = f.pro;
    power = f.power;
    skytrax = f.skytrax;
    sort = filter.sort;
  });

  // The server's pages are the same for everyone, so what depends on the
  // visitor's boxes and favourites is worked out here.
  let boxes = $state<'loading' | 'none' | 'known' | 'failed'>('loading');
  let fullIndex = $state.raw<CourseIndex | null>(null);
  let indexFailed = $state(false);
  let shown = $state(PAGE_SIZE);

  function href(change: Partial<CourseFilter>): string {
    const f = { ...filter, page: 1, ...change };
    if (!have) return localPath(`/courses${filterQuery(f)}`, lang);
    const query = filterQuery({ ...f, sort: f.sort === 'missing' ? 'good' : f.sort });
    const named = f.sort === 'good' ? `${query ? '&' : '?'}sort=good` : '';
    return localPath(`/courses${query}${named}`, lang);
  }

  let timer: ReturnType<typeof setTimeout> | undefined;
  function apply(delay = 0, change: Partial<CourseFilter> = {}) {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const form = {
        q,
        min: countOf(min),
        max: countOf(max),
        plates: countOf(plates),
        collection,
        complete,
        why,
        pro,
        power,
        skytrax,
        sort
      };
      shown = PAGE_SIZE;
      goto(href({ ...form, ...change }), {
        replaceState: true,
        keepFocus: true,
        noScroll: true
      });
    }, delay);
  }

  function metaLine(c: IndexedCourse): string {
    const parts = [m.common.pieces(c.pieces)];
    if (c.plates !== undefined) parts.push(m.common.plates(c.plates));
    if (c.height) parts.push(m.common.stackersHigh(Math.round(c.height / 2)));
    return parts.join(' · ');
  }

  function short(c: IndexedCourse): number | null {
    return have ? checkCourse(have, c).missingTotal : null;
  }

  // Filters start folded on narrow screens so the results come first.
  let filtersOpen = $state(false);

  onMount(async () => {
    filtersOpen = window.matchMedia('(min-width: 861px)').matches;
    const inv = loadInventory();
    if (Object.keys(inv.sets).length === 0 && Object.keys(inv.corrections).length === 0) {
      boxes = 'none';
      return;
    }
    try {
      const sets = (await (await fetch('/api/set/list')).json()) as Record<
        string,
        { content: Parts }
      >;
      have = totalParts(
        inv,
        Object.fromEntries(Object.entries(sets).map(([id, s]) => [id, s.content]))
      );
      boxes = 'known';
    } catch {
      boxes = 'failed';
    }
  });

  let indexAsked = false;
  /** Filtering in the browser needs every course. */
  function loadIndex() {
    if (indexAsked) return;
    indexAsked = true;
    fetch('/api/courses/index')
      .then((r) => (r.ok ? (r.json() as Promise<CourseIndex>) : Promise.reject(r.status)))
      .then((index) => (fullIndex = index))
      .catch(() => {
        indexFailed = true;
        indexAsked = false;
      });
  }

  const own = $derived(needsBrowser(filter));
  const needsBoxes = $derived(filter.mine !== '' || filter.sort === 'missing');
  $effect(() => {
    if (own) loadIndex();
  });

  const ownList = $derived(
    own && fullIndex && favourites.ready && (!needsBoxes || boxes === 'known' || boxes === 'none')
      ? filterInBrowser(fullIndex.courses, filter, have, favourites.codes)
      : null
  );
  // Until the order by boxes is worked out, the server's list stays.
  const waiting = $derived(own && !ownList && !(byBoxes && !data.filter.fav && !data.filter.mine));
  /** Favourites the course list does not have yet, as for a course just looked up. */
  const unlisted = $derived.by(() => {
    if (!filter.fav || !fullIndex) return [];
    const known = new Set(fullIndex.courses.map((c) => c.code));
    return [...favourites.codes].filter((code) => !known.has(code));
  });

  const list = $derived(ownList ? ownList.slice(0, shown) : data.courses);
  const count = $derived(ownList ? ownList.length : data.matching);
  const filtered = $derived(filterQuery({ ...filter, page: 1, sort: 'good' }) !== '');
  /** How many filters inside the panel are set. */
  const panelFilters = $derived(
    [
      filter.q !== '',
      filter.min !== null,
      filter.max !== null,
      filter.plates !== null,
      filter.collection !== '',
      filter.complete,
      filter.why !== 'any',
      filter.pro !== 'any',
      filter.power !== 'any',
      filter.skytrax !== 'any',
      filter.mine === 'almost'
    ].filter(Boolean).length
  );
  const chosen = $derived(
    filter.pieces.map((slug) => ({
      slug,
      label: data.pieces.find((p) => p.slug === slug)?.label ?? slug
    }))
  );
  const countFor = (slugs: string[]) =>
    fullIndex
      ? filterInBrowser(fullIndex.courses, { ...filter, pieces: slugs }, have, favourites.codes)
          .length
      : null;

  const jsonLd = $derived(
    itemList(
      page.data.origin,
      page.data.lang,
      data.seo.title,
      data.courses.map((c): [string, string] => [c.title || c.code, `/course/${c.code}`])
    )
  );
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
<svelte:head>{@html jsonLdScript(jsonLd)}</svelte:head>

{#snippet line(name: string, title: string, chosen: Choice, choose: (v: Choice) => void)}
  <fieldset class="switch">
    <legend>{title}</legend>
    {#each [['any', m.courses.any], ['yes', m.courses.with], ['no', m.courses.without]] as [value, label] (value)}
      <label>
        <input
          class="sr-only"
          type="radio"
          {name}
          {value}
          checked={chosen === value}
          onchange={() => {
            choose(value as Choice);
            apply();
          }}
        />
        <span>{label}</span>
      </label>
    {/each}
  </fieldset>
{/snippet}

{#snippet card(c: IndexedCourse)}
  {@const sim = simulationLabel(c, lang)}
  {@const missing = short(c)}
  <li class="card">
    <a class="thumb" href={localPath(`/course/${c.code}`, lang)} tabindex="-1" aria-hidden="true">
      <img
        src={cardPicture(c.code)}
        alt=""
        width="480"
        height="300"
        loading="lazy"
        decoding="async"
      />
    </a>
    <div class="about">
      {#if c.title}<span class="code article-no">{c.code}</span>{/if}
      <a class="title" href={localPath(`/course/${c.code}`, lang)}>{c.title || c.code}</a>
      <p class="meta">{metaLine(c)}</p>
      {#if linesOf(c).length}<p class="needs"><ProductLines lines={linesOf(c)} /></p>{/if}
    </div>
    <FavouriteButton code={c.code} title={c.title || c.code} />
    <p class="marks">
      {#if missing === 0}
        <span class="mark circled">{m.courses.buildable}</span>
      {:else if missing !== null}
        <span class="mark short" class:far={missing > ALMOST}>{m.courses.short(missing)}</span>
      {/if}
      {#if sim}
        <span
          class="mark"
          class:ok={sim.result === 'all'}
          class:some={sim.result === 'some'}
          class:plain={sim.result === 'none'}
        >
          {sim.text}
        </span>
      {/if}
    </p>
  </li>
{/snippet}

<header class="intro">
  <h1 class="page-title">{m.courses.title}</h1>
  <p class="page-lead">{m.courses.lead(data.total)}</p>
  <p class="to-collections"><a href={localPath('/collections', lang)}>{m.collections.link}</a></p>
</header>

<div class="layout">
  <form
    id="course-filters"
    class="filters"
    class:open={filtersOpen}
    method="get"
    action={localPath('/courses', lang)}
    onsubmit={(e) => (e.preventDefault(), apply())}
  >
    <details bind:open={filtersOpen}>
      <summary class="filters-toggle">
        <h2>{m.courses.filters}</h2>
        {#if panelFilters}
          <span class="active">
            <span aria-hidden="true">{panelFilters}</span>
            <span class="sr-only">{m.courses.active}</span>
          </span>
        {/if}
      </summary>
      <div class="filter-fields">
        <label class="field">
          <span>{m.courses.q}</span>
          <input
            type="search"
            name="q"
            bind:value={q}
            oninput={() => apply(300)}
            autocomplete="off"
          />
        </label>
        <div class="row">
          <label class="field">
            <span>{m.courses.min}</span>
            <input
              type="number"
              name="min"
              min="0"
              inputmode="numeric"
              bind:value={min}
              oninput={() => apply(400)}
            />
          </label>
          <label class="field">
            <span>{m.courses.max}</span>
            <input
              type="number"
              name="max"
              min="0"
              inputmode="numeric"
              bind:value={max}
              oninput={() => apply(400)}
            />
          </label>
        </div>
        <label class="field">
          <span>{m.courses.plates}</span>
          <input
            type="number"
            name="plates"
            min="0"
            inputmode="numeric"
            bind:value={plates}
            oninput={() => apply(400)}
          />
        </label>
        <noscript>
          <label class="field">
            <span>{m.courses.piece}</span>
            <select name="piece">
              <option value="">{m.courses.anyPiece}</option>
              {#each data.pieces as p (p.slug)}
                <option value={p.slug} selected={filter.pieces[0] === p.slug}>{p.label}</option>
              {/each}
            </select>
          </label>
        </noscript>
        <label class="field">
          <span>{m.collections.one}</span>
          <select name="collection" bind:value={collection} onchange={() => apply()}>
            <option value="">{m.courses.all}</option>
            {#each COLLECTIONS as c (c.id)}
              <option value={c.id}>{c.name[lang]}</option>
            {/each}
          </select>
        </label>
        <label class="check">
          <input
            type="checkbox"
            name="complete"
            value="1"
            bind:checked={complete}
            onchange={() => apply()}
          />
          {m.courses.complete}
        </label>
        <label class="field">
          <span>{m.courses.why}</span>
          <select name="why" bind:value={why} onchange={() => apply()}>
            <option value="any">{m.courses.whyAny}</option>
            <option value="course">{m.courses.whyCourse}</option>
            <option value="model">{m.courses.whyModel}</option>
          </select>
        </label>
        <div class="lines">
          {@render line('pro', 'PRO', pro, (v) => (pro = v))}
          {@render line('power', 'POWER', power, (v) => (power = v))}
          {@render line('skytrax', 'SkyTrax', skytrax, (v) => (skytrax = v))}
        </div>
        <fieldset class="tri">
          <legend>{m.courses.mine}</legend>
          {#if boxes === 'known'}
            {#each [['', m.courses.all], ['buildable', m.courses.buildable], ['almost', m.courses.almost(ALMOST)]] as [value, label] (value)}
              <label>
                <input
                  type="radio"
                  name="mine"
                  {value}
                  checked={filter.mine === value}
                  onchange={() => apply(0, { mine: value as CourseFilter['mine'] })}
                />
                {label}
              </label>
            {/each}
          {:else}
            <p class="note">
              <a href={localPath('/build', lang)}>{m.courses.countBoxes}</a>{m.courses.toFilter}
            </p>
          {/if}
        </fieldset>
        <div class="actions">
          <noscript><button class="pill primary" type="submit">{m.courses.apply}</button></noscript>
          {#if filtered}
            <a class="pill" href={localPath('/courses', lang)}>{m.courses.clear}</a>
          {/if}
        </div>
      </div>
    </details>
  </form>

  <div class="quick">
    <a
      class="chip"
      href={href({ mine: filter.mine === 'buildable' ? '' : 'buildable' })}
      aria-current={filter.mine === 'buildable' ? 'true' : undefined}
      data-sveltekit-noscroll
      data-sveltekit-replacestate
      data-sveltekit-keepfocus
    >
      {m.courses.buildable}
    </a>
    <a
      class="chip"
      href={href({ fav: !filter.fav })}
      aria-current={filter.fav ? 'true' : undefined}
      data-sveltekit-noscroll
      data-sveltekit-replacestate
      data-sveltekit-keepfocus
    >
      {m.favourites.many}
    </a>
    <PiecePicker
      pieces={data.pieces.map((p) => ({ ...p, note: m.common.courses(p.courses) }))}
      chosen={filter.pieces}
      title={m.courses.pickTitle}
      text={m.courses.pickText}
      submit={(slugs) => {
        const n = countFor(slugs);
        return n === null ? m.courses.showPlain : m.courses.show(n);
      }}
      onopen={loadIndex}
      onchoose={(pieces) => apply(0, { pieces })}
    >
      {#snippet trigger()}
        <span class="long">{m.courses.choosePieces}</span><span class="brief">{m.nav.pieces}</span>
      {/snippet}
    </PiecePicker>
    {#each chosen as p (p.slug)}
      <a
        class="chip piece"
        href={href({ pieces: filter.pieces.filter((s) => s !== p.slug) })}
        aria-label={m.courses.dropPiece(p.label)}
        data-sveltekit-noscroll
        data-sveltekit-replacestate
      >
        {p.label}
        <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
          <path d="M5 5l14 14M19 5L5 19" />
        </svg>
      </a>
    {/each}
  </div>

  <section class="results" aria-labelledby="results-title">
    <div class="head">
      <h2 id="results-title" class="count" role="status">
        {waiting ? m.courses.title : m.courses.count(count, filtered)}
      </h2>
      <label class="sort">
        <span class="sort-name">{m.courses.sort}</span>
        <select name="sort" form="course-filters" bind:value={sort} onchange={() => apply()}>
          <option value="good">{m.courses.sortGood}</option>
          <option value="pieces">{m.courses.sortPieces}</option>
          <option value="missing" disabled={boxes === 'none' && sort !== 'missing'}>
            {boxes === 'none' ? m.courses.sortMissingNoBoxes : m.courses.sortMissing}
          </option>
          <option value="height">{m.courses.sortHeight}</option>
          <option value="newest">{m.courses.sortNewest}</option>
          <option value="title">{m.courses.sortTitle}</option>
        </select>
      </label>
    </div>
    {#if filter.fav && favourites.ready}
      <p class="hint">{favourites.blocked ? m.favourites.blocked : m.favourites.stay}</p>
    {/if}
    {#if needsBoxes && boxes === 'none'}
      <p class="hint">
        {m.courses.noBoxes}
        <a href={localPath('/build', lang)}>{m.courses.countBoxes}</a>
      </p>
    {/if}
    {#if waiting}
      <p class="hint">
        {indexFailed || boxes === 'failed' ? m.courses.unavailable : m.courses.checking}
        <noscript>{m.courses.needsJs}</noscript>
      </p>
    {:else if list.length === 0}
      <div class="empty">
        <p>
          {!filter.fav
            ? m.courses.noMatch
            : favourites.codes.size > unlisted.length
              ? m.favourites.noMatch
              : m.favourites.none}
        </p>
        <a class="pill" href={localPath('/courses', lang)}>{m.courses.showAll}</a>
      </div>
    {:else}
      <ul class="cards">
        {#each list as c (c.code)}
          {@render card(c)}
        {/each}
      </ul>
      {#if ownList}
        {#if shown < ownList.length}
          <button class="pill more" type="button" onclick={() => (shown += PAGE_SIZE)}>
            {m.courses.more}
          </button>
        {/if}
      {:else if data.pages > 1}
        <nav class="pager" aria-label={m.courses.pages}>
          {#if filter.page > 1}
            <a class="pill" href={href({ page: filter.page - 1 })} rel="prev">
              {m.common.previous}
            </a>
          {/if}
          <span>{m.courses.pageOf(filter.page, data.pages)}</span>
          {#if filter.page < data.pages}
            <a class="pill" href={href({ page: filter.page + 1 })} rel="next">{m.common.next}</a>
          {/if}
        </nav>
      {/if}
    {/if}
    {#if unlisted.length}
      <p class="hint">
        {m.favourites.unlisted}
        {#each unlisted as code (code)}
          <a class="article-no" href={localPath(`/course/${code}`, lang)}>{code}</a>
        {/each}
      </p>
    {/if}
  </section>
</div>

<style>
  .layout {
    display: grid;
    grid-template-columns: 17rem minmax(0, 1fr);
    gap: clamp(1.5rem, 3vw, 3rem);
    margin-top: 2.5rem;
    align-items: start;
  }
  .filters {
    grid-row: 1 / span 2;
    min-width: 0;
    padding: 0.4rem 1rem;
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-card);
    position: sticky;
    top: 1rem;
    max-height: calc(100vh - 2rem);
    overflow-y: auto;
  }
  .filter-fields {
    display: grid;
    gap: 0.9rem;
    padding: 0.4rem 0 0.8rem;
  }
  .filters-toggle {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    min-height: 44px;
    cursor: pointer;
  }
  .filters-toggle h2 {
    margin: 0;
    font-size: 1.2rem;
  }
  .filters-toggle::after {
    content: '';
    width: 0.5rem;
    height: 0.5rem;
    margin: -0.25rem 0.2rem 0;
    border: solid currentColor;
    border-width: 0 2px 2px 0;
    transform: rotate(45deg);
  }
  details[open] .filters-toggle::after {
    margin-top: 0.25rem;
    transform: rotate(225deg);
  }
  .active {
    font-size: 0.85rem;
    font-weight: 650;
    color: var(--color-accent-strong);
  }
  .field {
    display: grid;
    gap: 0.3rem;
    font-size: 0.9rem;
    color: var(--color-ink-soft);
  }
  .field input,
  .field select {
    width: 100%;
    min-width: 0;
    box-sizing: border-box;
    min-height: 44px;
    padding: 0 0.7rem;
    border: 1.5px solid var(--color-line);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font: inherit;
  }
  .row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.6rem;
  }
  .check,
  .tri label {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-height: 44px;
    font-size: 0.95rem;
  }
  .check input,
  .tri input {
    width: 1.15rem;
    height: 1.15rem;
  }
  .tri {
    border: 0;
    padding: 0;
    margin: 0;
  }
  .tri legend {
    font-size: 0.9rem;
    color: var(--color-ink-soft);
    margin-bottom: 0.1rem;
  }
  .tri label {
    min-height: 36px;
  }
  .lines {
    display: grid;
    gap: 0.5rem;
  }
  .switch {
    display: flex;
    align-items: center;
    margin: 0;
    padding: 0;
    border: 0;
  }
  .switch legend {
    float: left;
    width: 3.9rem;
    font-size: 0.95rem;
  }
  .switch label {
    position: relative;
    flex: 1 1 auto;
    cursor: pointer;
  }
  .switch span {
    display: grid;
    place-items: center;
    min-height: 44px;
    margin-left: -1px;
    border: 1px solid var(--color-control);
    background: var(--color-card);
    font-size: 0.88rem;
  }
  .switch label:first-of-type span {
    border-radius: var(--radius-control) 0 0 var(--radius-control);
  }
  .switch label:last-of-type span {
    border-radius: 0 var(--radius-control) var(--radius-control) 0;
  }
  .switch :checked + span {
    background: var(--color-ink);
    color: var(--color-paper);
    font-weight: 700;
  }
  .switch :focus-visible + span {
    z-index: 1;
    outline: 3px solid var(--color-accent);
    outline-offset: 2px;
  }
  .needs {
    margin: 0.2rem 0 0;
  }
  .note {
    margin: 0;
    font-size: 0.9rem;
    color: var(--color-ink-soft);
  }
  .actions {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .results {
    grid-column: 2;
    min-width: 0;
  }
  .quick {
    grid-column: 2;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }
  .quick,
  .results {
    margin-top: -0.2rem;
  }
  .quick :global(.chip) {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    min-height: 44px;
    padding: 0 0.8rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font: 600 0.95rem var(--font-sans);
    text-decoration: none;
    cursor: pointer;
  }
  .quick :global(.chip:hover) {
    border-color: var(--color-ink);
  }
  .quick .chip[aria-current] {
    border-color: var(--color-ink);
    background: var(--color-brass);
  }
  .quick .chip.piece {
    border-color: var(--color-ink);
    background: var(--color-brass);
  }
  .brief {
    display: none;
  }
  .chip svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.4;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.2rem 1rem;
  }
  .count {
    margin: 0;
    font-size: 1.3rem;
  }
  .sort {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    max-width: 100%;
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .sort select {
    min-width: 0;
    max-width: 14.5rem;
    min-height: 44px;
    padding: 0 0.5rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font: 600 1rem var(--font-sans);
    text-overflow: ellipsis;
  }
  .hint {
    margin: 0.5rem 0 0;
    color: var(--color-ink-soft);
    font-size: 0.95rem;
  }
  .hint a {
    margin-right: 0.6rem;
  }
  .cards {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(16rem, 1fr));
    gap: 1.25rem;
    margin-top: 0.9rem;
  }
  .card {
    padding: 0.7rem 0.7rem 1rem;
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-card);
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 0.2rem 0.5rem;
    align-content: start;
  }
  .about,
  .marks {
    padding-inline: 0.25rem;
  }
  .about {
    display: grid;
    gap: 0.2rem;
    align-content: start;
  }
  .marks {
    grid-column: 1 / -1;
  }
  .thumb {
    grid-column: 1 / -1;
    display: block;
    margin-bottom: 0.5rem;
    border-radius: 9px;
    overflow: hidden;
    background: var(--color-table);
  }
  .thumb img {
    display: block;
    width: 100%;
    height: auto;
    aspect-ratio: 8 / 5;
  }
  .card .code {
    font-size: 0.82rem;
    color: var(--color-ink-soft);
  }
  .title {
    font: 750 1.2rem var(--font-display);
    letter-spacing: -0.01em;
    line-height: 1.15;
    overflow-wrap: anywhere;
  }
  .meta {
    margin: 0;
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .marks {
    margin: 0.4rem 0 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.35rem 0.9rem;
    font-size: 0.85rem;
  }
  .mark {
    color: var(--color-ink-soft);
  }
  .mark.ok {
    color: var(--color-ink);
    font-weight: 600;
  }
  .mark.ok::before,
  .mark.some::before,
  .mark.short::before {
    content: '';
    display: inline-block;
    width: 0.55rem;
    height: 0.55rem;
    margin-right: 0.35rem;
    border-radius: 50%;
    background: #3f9a55;
  }
  .mark.some::before {
    border: 2px solid #3f9a55;
    background: none;
  }
  .mark.short {
    color: var(--color-ink);
  }
  .mark.short::before {
    background: var(--color-accent);
  }
  .mark.short.far {
    color: var(--color-ink-soft);
  }
  .mark.short.far::before {
    border: 2px solid var(--color-accent);
    background: none;
  }
  .mark.circled {
    margin: 0.15rem 0;
    color: var(--color-ink);
    font-weight: 700;
  }
  .empty {
    padding: 1.25rem 0;
    display: grid;
    gap: 0.75rem;
    justify-items: start;
  }
  .empty p {
    margin: 0;
  }
  .pager {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    margin-top: 1rem;
    flex-wrap: wrap;
  }
  .more {
    margin-top: 1rem;
  }
  @media (max-width: 860px) {
    .layout {
      display: flex;
      flex-wrap: wrap;
      gap: 0.5rem;
      margin-top: 1.25rem;
    }
    .quick {
      display: contents;
    }
    .filters {
      position: static;
      max-height: none;
      overflow: visible;
    }
    .filters:not(.open) {
      padding: 0;
      background: none;
      box-shadow: none;
    }
    /* Folded, the filters are one more button in the row. */
    .filters:not(.open) .filters-toggle {
      padding: 0 0.8rem;
      border: 1.5px solid var(--color-control);
      border-radius: var(--radius-control);
    }
    .filters:not(.open) .filters-toggle h2 {
      font: 650 0.95rem var(--font-sans);
      letter-spacing: 0;
    }
    .filters.open,
    .results {
      flex: 1 0 100%;
      min-width: 0;
      max-width: 100%;
    }
    .filters.open {
      padding: 0.4rem 1rem;
    }
    .results {
      margin-top: 0.25rem;
    }
  }
  @media (max-width: 760px) {
    .intro .page-lead,
    .long {
      display: none;
    }
    .brief {
      display: inline;
    }
    .layout {
      margin-top: 0.75rem;
    }
    .field input,
    .field select {
      font-size: 1rem;
    }
    .tri label {
      min-height: 44px;
    }
    .filters:not(.open) .filters-toggle,
    .quick :global(.chip) {
      padding-inline: 0.55rem;
      font-size: 0.92rem;
    }
    .head {
      flex-wrap: nowrap;
    }
    .count {
      font-size: 1.1rem;
    }
    .sort {
      flex: 0 1 10.5rem;
      min-width: 6.5rem;
    }
    .sort select {
      width: 100%;
    }
    .sort .sort-name {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
  }
  @media (min-width: 360px) and (max-width: 760px) {
    .count {
      flex: 1 0 auto;
    }
  }
  @media (max-width: 359px) {
    .card .title {
      font-size: 0.98rem;
    }
  }
  /* A row per course, so several fit on the screen. */
  @media (max-width: 600px) {
    .cards {
      gap: 0.7rem;
      grid-template-columns: minmax(0, 1fr);
    }
    .card {
      grid-template-columns: clamp(5.5rem, 29vw, 10rem) minmax(0, 1fr) auto;
      gap: 0 0.45rem;
      padding: 0.6rem;
    }
    .thumb {
      grid-column: 1;
      grid-row: 1 / span 2;
      align-self: start;
      margin: 0;
    }
    .about {
      gap: 0.1rem;
    }
    .title {
      padding-block: 0.15rem;
      font-size: 1.08rem;
    }
    .card :global(.fav) {
      margin: -0.5rem -0.6rem 0 -0.4rem;
    }
    .marks {
      grid-column: 2 / -1;
      margin-top: 0.25rem;
      gap: 0.2rem 0.7rem;
    }
  }
</style>
