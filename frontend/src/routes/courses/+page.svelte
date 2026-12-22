<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import {
    PAGE_SIZE,
    filterCourses,
    filterQuery,
    simulationLabel,
    type CourseFilter,
    countOf
  } from '$lib/courses';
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

  // Form state starts from the address and is sent back to it on change.
  let q = $state('');
  let min = $state<string | number | null>('');
  let max = $state<string | number | null>('');
  let plates = $state<string | number | null>('');
  let piece = $state('');
  let complete = $state(false);
  let why = $state<CourseFilter['why']>('any');
  let power = $state<'any' | 'yes' | 'no'>('any');
  let skytrax = $state<'any' | 'yes' | 'no'>('any');
  let sort = $state<CourseFilter['sort']>('pieces');
  $effect.pre(() => {
    const f = data.filter;
    q = f.q;
    min = f.min === null ? '' : String(f.min);
    max = f.max === null ? '' : String(f.max);
    plates = f.plates === null ? '' : String(f.plates);
    piece = f.piece;
    complete = f.complete;
    why = f.why;
    power = f.power;
    skytrax = f.skytrax;
    sort = f.sort;
  });

  /** Only courses buildable ("buildable") or a few pieces short ("almost") with the saved boxes. */
  const mine = $derived(page.url.searchParams.get('mine') ?? '');
  let have = $state<Parts | null>(null);
  let fullIndex = $state<CourseIndex | null>(null);
  let shown = $state(PAGE_SIZE);

  const ALMOST = 3;

  function current(): CourseFilter {
    return {
      q,
      min: countOf(min),
      max: countOf(max),
      plates: countOf(plates),
      piece,
      complete,
      why,
      power,
      skytrax,
      sort,
      page: 1
    };
  }

  let timer: ReturnType<typeof setTimeout> | undefined;
  function apply(delay = 0, mineValue = mine) {
    clearTimeout(timer);
    timer = setTimeout(() => {
      let query = filterQuery(current());
      if (mineValue) query += `${query ? '&' : '?'}mine=${mineValue}`;
      shown = PAGE_SIZE;
      goto(localPath(`/courses${query}`, page.data.lang), {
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
    if (Object.keys(inv.sets).length === 0 && Object.keys(inv.corrections).length === 0) return;
    try {
      const sets = (await (await fetch('/api/set/list')).json()) as Record<
        string,
        { content: Parts }
      >;
      have = totalParts(
        inv,
        Object.fromEntries(Object.entries(sets).map(([id, s]) => [id, s.content]))
      );
    } catch {
      have = null;
    }
  });

  // Filtering by the saved boxes needs every course, so it runs in the browser.
  $effect(() => {
    if (mine && have && !fullIndex) {
      fetch('/api/courses/index')
        .then((r) => r.json() as Promise<CourseIndex>)
        .then((index) => (fullIndex = index))
        .catch(() => (fullIndex = null));
    }
  });

  const mineList = $derived.by(() => {
    if (!mine || !have || !fullIndex) return null;
    const limit = mine === 'almost' ? ALMOST : 0;
    return filterCourses(fullIndex.courses, data.filter).filter((c) => {
      const s = short(c);
      return s !== null && s <= limit;
    });
  });

  const list = $derived(mineList ? mineList.slice(0, shown) : data.courses);
  const count = $derived(mineList ? mineList.length : data.matching);
  const filtered = $derived(filterQuery({ ...data.filter, page: 1 }) !== '' || mine !== '');
  const pageHref = (p: number) => {
    let query = filterQuery(data.filter, p);
    if (mine) query += `${query ? '&' : '?'}mine=${mine}`;
    return localPath(`/courses${query}`, page.data.lang);
  };
</script>

<header class="intro">
  <h1 class="page-title">{m.courses.title}</h1>
  <p class="page-lead">{m.courses.lead(data.total)}</p>
</header>

<div class="layout">
  <form
    class="filters sheet"
    method="get"
    action={localPath('/courses', page.data.lang)}
    onsubmit={(e) => (e.preventDefault(), apply())}
  >
    <details bind:open={filtersOpen}>
      <summary class="filters-toggle">
        <h2>{m.courses.filters}</h2>
        {#if filtered}<span class="active">{m.courses.active}</span>{/if}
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
              placeholder={String(data.largest)}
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
        <label class="field">
          <span>{m.courses.piece}</span>
          <select name="piece" bind:value={piece} onchange={() => apply()}>
            <option value="">{m.courses.anyPiece}</option>
            {#each data.pieces as p (p.slug)}
              <option value={p.slug}>{p.label}</option>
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
        <fieldset class="tri">
          <legend>{m.courses.power}</legend>
          {#each [['any', m.courses.any], ['yes', m.courses.with], ['no', m.courses.without]] as [value, label] (value)}
            <label>
              <input
                type="radio"
                name="power"
                {value}
                bind:group={power}
                onchange={() => apply()}
              />
              {label}
            </label>
          {/each}
        </fieldset>
        <fieldset class="tri">
          <legend>{m.courses.skytrax}</legend>
          {#each [['any', m.courses.any], ['yes', m.courses.with], ['no', m.courses.without]] as [value, label] (value)}
            <label>
              <input
                type="radio"
                name="skytrax"
                {value}
                bind:group={skytrax}
                onchange={() => apply()}
              />
              {label}
            </label>
          {/each}
        </fieldset>
        <fieldset class="tri">
          <legend>{m.courses.mine}</legend>
          {#if have}
            {#each [['', m.courses.all], ['buildable', m.courses.buildable], ['almost', m.courses.almost(ALMOST)]] as [value, label] (value)}
              <label>
                <input
                  type="radio"
                  name="mine"
                  {value}
                  checked={mine === value}
                  onchange={() => apply(0, value)}
                />
                {label}
              </label>
            {/each}
          {:else}
            <p class="note">
              <a href={localPath('/build', page.data.lang)}>{m.courses.countBoxes}</a>{m.courses
                .toFilter}
            </p>
          {/if}
        </fieldset>
        <label class="field">
          <span>{m.courses.sort}</span>
          <select name="sort" bind:value={sort} onchange={() => apply()}>
            <option value="pieces">{m.courses.sortPieces}</option>
            <option value="height">{m.courses.sortHeight}</option>
            <option value="newest">{m.courses.sortNewest}</option>
            <option value="title">{m.courses.sortTitle}</option>
          </select>
        </label>
        <div class="actions">
          <noscript><button class="pill primary" type="submit">{m.courses.apply}</button></noscript>
          {#if filtered}
            <a class="pill" href={localPath('/courses', page.data.lang)}>{m.courses.clear}</a>
          {/if}
        </div>
      </div>
    </details>
  </form>

  <section class="results" aria-labelledby="results-title" aria-live="polite">
    <h2 id="results-title" class="count">
      {m.courses.count(count, filtered)}
    </h2>
    {#if mine && have && !fullIndex}
      <p class="note">{m.courses.checking}</p>
    {:else if list.length === 0}
      <div class="empty sheet">
        <p>{m.courses.noMatch}</p>
        <a class="pill" href={localPath('/courses', page.data.lang)}>{m.courses.showAll}</a>
      </div>
    {:else}
      <ul class="cards">
        {#each list as c (c.code)}
          {@const sim = simulationLabel(c, lang)}
          {@const missing = short(c)}
          <li class="card">
            <a
              class="thumb"
              href={localPath(`/course/${c.code}`, page.data.lang)}
              tabindex="-1"
              aria-hidden="true"
            >
              <img
                src={`/course/${c.code}/preview.png?size=card`}
                alt=""
                width="480"
                height="300"
                loading="lazy"
                decoding="async"
              />
            </a>
            {#if c.title}<span class="code article-no">{c.code}</span>{/if}
            <a class="title" href={localPath(`/course/${c.code}`, page.data.lang)}>
              {c.title || c.code}
            </a>
            <p class="meta">{metaLine(c)}</p>
            <p class="marks">
              {#if missing === 0}
                <span class="mark circled">{m.courses.buildableBadge}</span>
              {:else if missing !== null && missing <= ALMOST}
                <span class="mark short">{m.courses.short(missing)}</span>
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
              {#if c.power}<span class="mark tag">Power</span>{/if}
              {#if c.skytrax}<span class="mark tag">SkyTrax</span>{/if}
            </p>
          </li>
        {/each}
      </ul>
      {#if mineList}
        {#if shown < mineList.length}
          <button class="pill more" type="button" onclick={() => (shown += PAGE_SIZE)}>
            {m.courses.more}
          </button>
        {/if}
      {:else if data.pages > 1}
        <nav class="pager" aria-label={m.courses.pages}>
          {#if data.filter.page > 1}
            <a class="pill" href={pageHref(data.filter.page - 1)} rel="prev">{m.common.previous}</a>
          {/if}
          <span>{m.courses.pageOf(data.filter.page, data.pages)}</span>
          {#if data.filter.page < data.pages}
            <a class="pill" href={pageHref(data.filter.page + 1)} rel="next">{m.common.next}</a>
          {/if}
        </nav>
      {/if}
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
    min-width: 0;
    padding-top: 0.3rem;
    position: sticky;
    top: 1rem;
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
    border-radius: 2px;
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
    accent-color: var(--color-accent-strong);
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
  .count {
    margin: 0 0 0.25rem;
    padding-top: 0.7rem;
    border-top: 2px solid var(--color-rule);
    font-size: 1.3rem;
  }
  .cards {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(16rem, 1fr));
    column-gap: 2rem;
  }
  .card {
    padding: 0.9rem 0 1.1rem;
    border-bottom: 1px solid var(--color-line);
    display: grid;
    gap: 0.2rem;
    align-content: start;
  }
  .thumb {
    display: block;
    margin-bottom: 0.5rem;
    background: #22272b;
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
    color: var(--color-ink);
    font: 750 1.2rem var(--font-display);
    font-stretch: 110%;
    letter-spacing: -0.01em;
    line-height: 1.15;
    text-decoration: none;
    overflow-wrap: anywhere;
  }
  .title:hover {
    text-decoration: underline;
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
    background: var(--color-accent);
  }
  .mark.some::before {
    background: #f0b33c;
  }
  .mark.short {
    color: var(--color-ink);
  }
  .mark.short::before {
    background: var(--color-brass);
  }
  .mark.circled {
    margin: 0.15rem 0.5rem 0.15rem 0.45rem;
    color: var(--color-ink);
    font-weight: 700;
  }
  .mark.tag {
    padding: 0 0.35rem;
    border: 1px solid var(--color-line);
    border-radius: 2px;
    font-size: 0.78rem;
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
      grid-template-columns: 1fr;
    }
    .filters {
      position: static;
    }
  }
</style>
