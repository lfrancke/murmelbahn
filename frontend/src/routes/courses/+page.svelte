<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import {
    PAGE_SIZE,
    filterCourses,
    filterQuery,
    simulationLabel,
    type CourseFilter
  } from '$lib/courses';
  import {
    checkCourse,
    loadInventory,
    totalParts,
    type CourseIndex,
    type IndexedCourse,
    type Parts
  } from '$lib/inventory';

  let { data } = $props();

  // Form state starts from the address and is sent back to it on change.
  let q = $state('');
  let min = $state('');
  let max = $state('');
  let plates = $state('');
  let piece = $state('');
  let complete = $state(false);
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
    const n = (v: string) => (v.trim() === '' ? null : Math.max(0, Math.trunc(Number(v))));
    return {
      q,
      min: n(min),
      max: n(max),
      plates: n(plates),
      piece,
      complete,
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
      goto(`/courses${query}`, { replaceState: true, keepFocus: true, noScroll: true });
    }, delay);
  }

  function metaLine(c: IndexedCourse): string {
    const parts = [`${c.pieces} pieces`];
    if (c.plates !== undefined) parts.push(`${c.plates} ${c.plates === 1 ? 'plate' : 'plates'}`);
    if (c.height) parts.push(`${Math.round(c.height / 2)} stackers high`);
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
    return `/courses${query}`;
  };
</script>

<header class="intro">
  <p class="kicker">Courses</p>
  <h1>Every saved course</h1>
  <p class="lead">
    {data.total} courses. Narrow them down by size, plates and pieces, or show only the ones your boxes
    can build.
  </p>
</header>

<div class="layout">
  <form
    class="filters sheet"
    method="get"
    action="/courses"
    onsubmit={(e) => (e.preventDefault(), apply())}
  >
    <details bind:open={filtersOpen}>
      <summary class="filters-toggle"
        ><h2>Filters</h2>
        {#if filtered}<span class="active">active</span>{/if}</summary
      >
      <div class="filter-fields">
        <label class="field">
          <span>Title or code</span>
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
            <span>From pieces</span>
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
            <span>To pieces</span>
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
          <span>At most base plates</span>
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
          <span>Uses the piece</span>
          <select name="piece" bind:value={piece} onchange={() => apply()}>
            <option value="">Any piece</option>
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
          Only courses that run to the end in our simulation
        </label>
        <fieldset class="tri">
          <legend>Power pieces</legend>
          {#each [['any', 'Any'], ['yes', 'With'], ['no', 'Without']] as [value, label] (value)}
            <label
              ><input
                type="radio"
                name="power"
                {value}
                bind:group={power}
                onchange={() => apply()}
              />
              {label}</label
            >
          {/each}
        </fieldset>
        <fieldset class="tri">
          <legend>SkyTrax pieces</legend>
          {#each [['any', 'Any'], ['yes', 'With'], ['no', 'Without']] as [value, label] (value)}
            <label
              ><input
                type="radio"
                name="skytrax"
                {value}
                bind:group={skytrax}
                onchange={() => apply()}
              />
              {label}</label
            >
          {/each}
        </fieldset>
        <fieldset class="tri">
          <legend>With your boxes</legend>
          {#if have}
            {#each [['', 'All courses'], ['buildable', 'Buildable'], ['almost', `Up to ${ALMOST} pieces short`]] as [value, label] (value)}
              <label
                ><input
                  type="radio"
                  name="mine"
                  {value}
                  checked={mine === value}
                  onchange={() => apply(0, value)}
                />
                {label}</label
              >
            {/each}
          {:else}
            <p class="note">
              <a href="/build">Count your boxes</a> to filter by what you can build.
            </p>
          {/if}
        </fieldset>
        <label class="field">
          <span>Sort by</span>
          <select name="sort" bind:value={sort} onchange={() => apply()}>
            <option value="pieces">Most pieces</option>
            <option value="height">Highest</option>
            <option value="newest">Newest</option>
            <option value="title">Title</option>
          </select>
        </label>
        <div class="actions">
          <noscript><button class="pill primary" type="submit">Apply</button></noscript>
          {#if filtered}
            <a class="pill" href="/courses">Clear filters</a>
          {/if}
        </div>
      </div>
    </details>
  </form>

  <section class="results" aria-labelledby="results-title" aria-live="polite">
    <h2 id="results-title" class="count">
      {`${count} ${count === 1 ? 'course' : 'courses'}${filtered ? (count === 1 ? ' matches' : ' match') : ''}`}
    </h2>
    {#if mine && have && !fullIndex}
      <p class="note">Checking every course against your boxes…</p>
    {:else if list.length === 0}
      <div class="empty sheet">
        <p>No course matches these filters.</p>
        <a class="pill" href="/courses">Show all courses</a>
      </div>
    {:else}
      <ul class="cards">
        {#each list as c (c.code)}
          {@const sim = simulationLabel(c)}
          {@const missing = short(c)}
          <li class="card sheet">
            <a class="title" href={`/course/${c.code}`}>{c.title || c.code}</a>
            <p class="meta">
              <span class="code">{c.code}</span>
              {` · ${metaLine(c)}`}
            </p>
            <p class="badges">
              {#if sim}
                <span class="badge" class:ok={sim.ok} class:plain={!sim.ok && !c.finishing}
                  >{sim.text}</span
                >
              {/if}
              {#if missing === 0}
                <span class="badge ok">Buildable with your boxes</span>
              {:else if missing !== null && missing <= ALMOST}
                <span class="badge">{missing} {missing === 1 ? 'piece' : 'pieces'} short</span>
              {/if}
              {#if c.power}<span class="badge plain">Power</span>{/if}
              {#if c.skytrax}<span class="badge plain">SkyTrax</span>{/if}
            </p>
          </li>
        {/each}
      </ul>
      {#if mineList}
        {#if shown < mineList.length}
          <button class="pill more" type="button" onclick={() => (shown += PAGE_SIZE)}
            >Show more</button
          >
        {/if}
      {:else if data.pages > 1}
        <nav class="pager" aria-label="Pages">
          {#if data.filter.page > 1}
            <a class="pill" href={pageHref(data.filter.page - 1)} rel="prev">Previous</a>
          {/if}
          <span>Page {data.filter.page} of {data.pages}</span>
          {#if data.filter.page < data.pages}
            <a class="pill" href={pageHref(data.filter.page + 1)} rel="next">Next</a>
          {/if}
        </nav>
      {/if}
    {/if}
  </section>
</div>

<style>
  .intro {
    max-width: 44rem;
  }
  h1 {
    margin: 0.2rem 0 0.4rem;
    font-size: clamp(2rem, 5vw, 3.2rem);
    line-height: 1;
  }
  .lead {
    margin: 0;
    color: var(--color-ink-soft);
  }
  .layout {
    display: grid;
    grid-template-columns: 18rem minmax(0, 1fr);
    gap: 1.5rem;
    margin-top: 1.5rem;
    align-items: start;
  }
  .filters {
    min-width: 0;
    padding: 0.4rem 1.1rem;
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
    font-size: 0.78rem;
    padding: 0.1rem 0.5rem;
    border-radius: 999px;
    background: #fbefe2;
    color: #7a3a0c;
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
    padding: 0 0.8rem;
    border: 1px solid var(--color-line);
    border-radius: 0.6rem;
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
    margin: 0 0 0.75rem;
    font-size: 1.4rem;
  }
  .cards {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(17rem, 1fr));
    gap: 0.75rem;
  }
  .card {
    padding: 0.85rem 1rem;
    display: grid;
    gap: 0.25rem;
    align-content: start;
  }
  .title {
    color: var(--color-ink);
    font-weight: 600;
    font-size: 1.05rem;
    text-decoration: none;
  }
  .title:hover {
    text-decoration: underline;
  }
  .meta {
    margin: 0;
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .code {
    letter-spacing: 0.08em;
  }
  .badges {
    margin: 0.25rem 0 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  .badge {
    font-size: 0.78rem;
    padding: 0.15rem 0.55rem;
    border-radius: 999px;
    background: #fbefe2;
    color: #7a3a0c;
  }
  .badge.ok {
    background: #e3f1e7;
    color: #1f5a37;
  }
  .badge.plain {
    background: var(--color-paper);
    color: var(--color-ink-soft);
  }
  .empty {
    padding: 1.25rem;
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
