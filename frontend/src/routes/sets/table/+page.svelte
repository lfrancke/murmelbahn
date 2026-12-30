<!--
  Every piece in every set. Wide screens get one table. Phones get a list of
  the pieces, each of which opens to the sets that have it. The server sends
  both and the browser keeps the one that fits.
-->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { replaceState } from '$app/navigation';
  import { page } from '$app/state';
  import SectionNav from '$lib/components/SectionNav.svelte';
  import SetPicture from '$lib/components/SetPicture.svelte';
  import SmallPiece from '$lib/components/SmallPiece.svelte';
  import { saveBlob } from '$lib/download';
  import { localPath } from '$lib/i18n/links';
  import { t } from '$lib/i18n/messages';
  import { emptyInventory, loadInventory, type Inventory } from '$lib/inventory';
  import { breadcrumbs, jsonLdScript } from '$lib/jsonld';
  import { GROUPS } from '$lib/piece-info';
  import { piecePath } from '$lib/pieces';
  import { localPieceName } from '$lib/scene/names';
  import {
    FAMILY_SLUGS,
    filterQuery,
    namesPiece,
    NO_FILTER,
    ownedOf,
    readFilter,
    shortSetName,
    shownRows,
    shownSets,
    TABLE_LINES,
    tableCsv,
    type TableFilter,
    type TableRow
  } from '$lib/set-table';
  import { groupSets, setCategory } from '$lib/sets';

  let { data } = $props();
  const lang = $derived(page.data.lang);
  const m = $derived(t(lang));

  let filter = $state<TableFilter>({ ...NO_FILTER });
  let inv = $state.raw<Inventory>(emptyInventory());
  let ready = $state(false);
  /** Whether the table fits this screen, once that is known. */
  let wide = $state<boolean | null>(null);
  let scroller = $state<HTMLElement>();

  const noBoxes = $derived(!Object.values(inv.sets).some((n) => n > 0));
  const sets = $derived(shownSets(data.sets, filter, inv.sets));
  const rows = $derived(sets.length ? shownRows(data.rows, sets, filter, inv) : []);
  const families = $derived(
    groupSets(sets).map((g) => ({
      name: m.sets.categories[g.category] ?? g.category,
      size: g.sets.length
    }))
  );
  const narrowed = $derived(!!filter.family || !!filter.line || filter.mine);
  const searching = $derived(filter.piece.trim() !== '');
  const hits = $derived(
    new Set(rows.filter((r) => namesPiece(r, filter.piece)).map((r) => r.label))
  );
  const byGroup = (list: TableRow[]) =>
    GROUPS.map((group) => ({ group, rows: list.filter((r) => r.group === group) })).filter(
      (g) => g.rows.length > 0
    );
  const groups = $derived(byGroup(rows));
  const listed = $derived(byGroup(searching ? rows.filter((r) => hits.has(r.label)) : rows));
  const ownedTotal = $derived(filter.mine ? rows.reduce((n, r) => n + ownedOf(r, inv), 0) : 0);

  onMount(() => {
    filter = readFilter(new URLSearchParams(window.location.search));
    inv = loadInventory();
    const query = window.matchMedia('(min-width: 761px)');
    const measure = () => (wide = query.matches);
    measure();
    query.addEventListener('change', measure);
    ready = true;
    if (filter.piece) showHit();
    return () => query.removeEventListener('change', measure);
  });

  function change(next: Partial<TableFilter>) {
    filter = { ...filter, ...next };
    replaceState(window.location.pathname + filterQuery(filter) + window.location.hash, page.state);
    if ('piece' in next) showHit();
  }

  /** Brings the first marked row under the head of the table. */
  async function showHit() {
    await tick();
    const row = scroller?.querySelector<HTMLElement>('tr.hit');
    const head = scroller?.querySelector('thead');
    if (!scroller || !row || !head) return;
    const place = row.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
    scroller.scrollTop += place - head.clientHeight - 40;
  }

  /**
   * The cells of a row as text. There are 14,000 of them, most of them empty:
   * as elements of their own they would make the page five times as big.
   */
  const cells = (row: TableRow) =>
    sets.map((s) => `<td>${Number(row.counts[s.id]) || ''}</td>`).join('');

  const inSets = (row: TableRow) =>
    sets.filter((s) => row.counts[s.id]).sort((a, b) => row.counts[b.id] - row.counts[a.id]);

  let opened = $state<Record<string, boolean>>({});

  function saveCsv() {
    const words = { piece: m.sets.piece, total: m.sets.tableTotal, have: m.sets.tableHave };
    const text = tableCsv(rows, sets, lang, words, filter.mine ? inv : null);
    saveBlob(new Blob([text], { type: 'text/csv;charset=utf-8' }), 'gravitrax-sets.csv');
  }

  const jsonLd = $derived(
    breadcrumbs(page.data.origin, lang, [
      [m.sets.title, '/sets'],
      [m.sets.table, '/sets/table']
    ])
  );
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
<svelte:head>{@html jsonLdScript(jsonLd)}</svelte:head>

<header>
  <SectionNav />
  <h1 class="page-title">{m.sets.table}</h1>
  <p class="page-lead">
    {m.sets.tableLead}
    <a href={localPath('/sets/compare', lang)}>{m.sets.tableCompare}</a>
  </p>
</header>

<div class="filters">
  <label class="find">
    <span>{m.pieces.find}</span>
    <input
      type="search"
      autocomplete="off"
      placeholder={m.pieces.placeholder}
      value={filter.piece}
      oninput={(e) => change({ piece: e.currentTarget.value })}
    />
  </label>
  <label>
    <span>{m.sets.tableFamily}</span>
    <select value={filter.family} onchange={(e) => change({ family: e.currentTarget.value })}>
      <option value="">{m.sets.tableAllFamilies}</option>
      {#each FAMILY_SLUGS as f (f.slug)}
        <option value={f.slug}>{m.sets.categories[f.name]}</option>
      {/each}
    </select>
  </label>
  <label>
    <span>{m.sets.tableLine}</span>
    <select value={filter.line} onchange={(e) => change({ line: e.currentTarget.value })}>
      <option value="">{m.sets.tableAllLines}</option>
      {#each TABLE_LINES as line (line)}
        <option value={line}>{m.sets.tableLines[line]}</option>
      {/each}
    </select>
  </label>
  <label class="tick">
    <input
      type="checkbox"
      checked={filter.mine}
      onchange={(e) => change({ mine: e.currentTarget.checked })}
    />
    {m.sets.tableMine}
  </label>
  {#if narrowed && sets.length}
    <label class="tick">
      <input
        type="checkbox"
        checked={filter.every}
        onchange={(e) => change({ every: e.currentTarget.checked })}
      />
      {m.sets.tableEvery}
    </label>
  {/if}
</div>

<div class="result">
  <p role="status">
    {#if sets.length}
      {m.sets.tableShown(
        sets.length,
        rows.length
      )}{#if filter.mine && !filter.family && !filter.line}, {m.sets.tableYouHave(
          ownedTotal
        )}{/if}{#if searching}. {hits.size
          ? m.sets.tableFound(hits.size)
          : m.pieces.none(filter.piece.trim())}{/if}
    {:else if ready && filter.mine && noBoxes}
      {m.sets.tableNoBoxes}
      <a href={localPath('/build', lang)}>{m.sets.tableCount}</a>
    {:else}
      {m.sets.tableNoSets}
    {/if}
  </p>
  {#if sets.length}
    <button type="button" class="pill csv" onclick={saveCsv}>{m.sets.tableCsv}</button>
  {/if}
</div>

{#if sets.length && wide !== false}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard users have to be able to scroll it) -->
  <div
    class="scroller"
    role="region"
    aria-label={m.sets.table}
    tabindex="0"
    bind:this={scroller}
    style:--columns={sets.length}
    class:mine={filter.mine}
  >
    <table>
      <colgroup>
        <col class="name-column" />
        {#if filter.mine}<col class="have-column" />{/if}
        <col span={sets.length} />
      </colgroup>
      <thead>
        <tr class="families">
          <td></td>
          {#if filter.mine}<td></td>{/if}
          {#each families as f (f.name)}
            <th scope="colgroup" colspan={f.size}><span>{f.name}</span></th>
          {/each}
        </tr>
        <tr>
          <th scope="col">{m.sets.piece}</th>
          {#if filter.mine}<th scope="col" class="have">{m.sets.tableHave}</th>{/if}
          {#each sets as s, i (s.id)}
            <th
              scope="col"
              class:first={i > 0 && setCategory(s.id) !== setCategory(sets[i - 1].id)}
            >
              <SetPicture id={s.id} kinds={s.pictures} />
              <a href={localPath(`/sets/${s.id}`, lang)} title={s.name}>{shortSetName(s.name)}</a>
              {#if filter.mine && inv.sets[s.id] > 1}<b>{inv.sets[s.id]}×</b>{/if}
            </th>
          {/each}
        </tr>
      </thead>
      {#each groups as g (g.group)}
        <tbody>
          <tr class="group">
            <th scope="rowgroup" colspan={sets.length + (filter.mine ? 2 : 1)}>
              <span>{m.pieces.groups[g.group]}</span>
            </th>
          </tr>
          {#each g.rows as row (row.label)}
            {@const path = piecePath(row.label)}
            <tr class:hit={hits.has(row.label)}>
              <th scope="row">
                <div>
                  <SmallPiece label={row.label} />
                  {#if path}
                    <a href={localPath(path, lang)}>{localPieceName(row.label, lang)}</a>
                  {:else}
                    <span>{localPieceName(row.label, lang)}</span>
                  {/if}
                </div>
              </th>
              {#if filter.mine}<td class="have">{ownedOf(row, inv)}</td>{/if}
              <!-- eslint-disable-next-line svelte/no-at-html-tags -- numbers only -->
              {@html cells(row)}
            </tr>
          {/each}
        </tbody>
      {/each}
      <tfoot>
        <tr>
          <th scope="row">{m.sets.tableTotal}</th>
          {#if filter.mine}<td class="have">{ownedTotal}</td>{/if}
          {#each sets as s (s.id)}<td>{s.total}</td>{/each}
        </tr>
      </tfoot>
    </table>
  </div>
{/if}

{#if sets.length && wide !== true}
  <div class="list">
    {#each listed as g (g.group)}
      <h2>{m.pieces.groups[g.group]}</h2>
      {#each g.rows as row (row.label)}
        {@const name = localPieceName(row.label, lang)}
        {@const path = piecePath(row.label)}
        <details
          ontoggle={(e) => (opened = { ...opened, [row.label]: e.currentTarget.open })}
          open={opened[row.label]}
        >
          <summary>
            <SmallPiece label={row.label} />
            <span class="name">{name}</span>
            <small>
              {#if filter.mine}<b>{m.sets.tableYouHave(ownedOf(row, inv))}</b>{/if}
              {m.sets.tableInSets(inSets(row).length)}
            </small>
          </summary>
          {#if opened[row.label]}
            <ul>
              {#each inSets(row) as s (s.id)}
                <li>
                  <SetPicture id={s.id} kinds={s.pictures} />
                  <a href={localPath(`/sets/${s.id}`, lang)}>{s.name}</a>
                  <b>{row.counts[s.id]}×</b>
                </li>
              {/each}
            </ul>
            {#if path}<p><a href={localPath(path, lang)}>{m.sets.tableAbout(name)}</a></p>{/if}
          {/if}
        </details>
      {/each}
    {/each}
  </div>
{/if}

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 0.75rem 1rem;
    margin-top: 1.5rem;
  }
  .filters label {
    display: grid;
    gap: 0.3rem;
    font-weight: 600;
  }
  .filters .find {
    flex: 1 1 16rem;
    max-width: 26rem;
  }
  .filters select,
  .find input {
    width: 100%;
    min-height: 44px;
    padding: 0 0.7rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font: 1rem var(--font-sans);
  }
  .filters .tick {
    display: inline-flex;
    align-items: center;
    gap: 0.6rem;
    min-height: 44px;
    cursor: pointer;
  }
  .tick input {
    flex: none;
    width: 1.25rem;
    height: 1.25rem;
  }
  .result {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem 2rem;
    margin: 1rem 0 0.75rem;
  }
  .result p {
    margin: 0;
  }

  .scroller {
    --name: 13.5rem;
    --column: 5.4rem;
    --have: 0rem;
    position: relative;
    width: fit-content;
    max-width: 100%;
    max-height: calc(100vh - 1.5rem);
    overflow: auto;
    /* What gets the focus must not end up under the fixed rows and columns. */
    scroll-padding: 10rem 1rem 3.5rem calc(var(--name) + var(--have) + 1rem);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-card);
    background: var(--color-card);
  }
  .scroller.mine {
    --have: 5rem;
  }
  /* The same width for every set, so the browser never has to measure all cells. */
  table {
    width: calc(var(--name) + var(--have) + var(--columns) * var(--column));
    table-layout: fixed;
    border-collapse: separate;
    border-spacing: 0;
    line-height: 1.2;
  }
  .name-column {
    width: var(--name);
  }
  .have-column {
    width: var(--have);
  }
  thead {
    position: sticky;
    z-index: 2;
    top: 0;
  }
  tfoot {
    position: sticky;
    z-index: 2;
    bottom: 0;
  }
  thead th,
  thead td,
  tfoot th,
  tfoot td {
    background: #e3eff0;
  }
  thead tr:last-child > * {
    border-bottom: 1.5px solid var(--color-control);
  }
  tfoot tr > * {
    border-top: 1.5px solid var(--color-control);
    font-weight: 750;
  }
  th,
  td,
  tbody :global(td) {
    padding: 0.35rem;
    text-align: center;
  }
  tr > :first-child {
    position: sticky;
    z-index: 1;
    left: 0;
    padding-left: 0.7rem;
    border-right: 1px solid var(--color-line);
    text-align: left;
  }
  .families th {
    padding: 0.4rem 0.35rem 0;
    text-align: left;
    font-weight: 750;
    white-space: nowrap;
  }
  .families th span {
    position: sticky;
    left: calc(var(--name) + 0.35rem);
    display: inline-block;
    max-width: 100%;
    overflow: hidden;
    font-size: 0.9rem;
    text-overflow: ellipsis;
    vertical-align: bottom;
  }
  thead tr:last-child th {
    --set-picture: 4.6rem;
    vertical-align: top;
    font-size: 0.85rem;
    font-weight: 600;
    hyphens: auto;
    overflow-wrap: anywhere;
  }
  thead tr:last-child th:first-child,
  thead tr:last-child .have {
    vertical-align: bottom;
    font-size: 1rem;
  }
  thead a {
    display: inline-block;
    margin-top: 0.3rem;
  }
  .first {
    border-left: 1px solid var(--color-control);
  }
  thead b {
    display: block;
  }
  .have {
    background: var(--color-brass-soft);
    font-weight: 750;
  }
  thead .have,
  tfoot .have {
    background: var(--color-brass);
  }
  .group th {
    padding: 0.9rem 0.7rem 0.3rem;
    background: var(--color-card);
    font-size: 1.05rem;
    font-weight: 800;
  }
  .group th {
    position: static;
    border-right: 0;
  }
  .group span {
    position: sticky;
    left: 0.7rem;
  }
  tbody tr:not(.group) > :global(*) {
    border-top: 1px solid var(--color-line);
    background: var(--color-card);
  }
  tbody :global(td) {
    font-weight: 700;
  }
  tbody tr:not(.group) > :global(td:not(:empty, .have)) {
    background: var(--color-table-soft);
  }
  tbody tr:not(.group) > .have {
    background: var(--color-brass-soft);
  }
  tbody tr:not(.group):hover > :global(*) {
    background: #d7e9eb;
  }
  tbody tr.hit:not(.group) > :global(*) {
    background: var(--color-brass-soft);
  }
  tbody tr.hit:not(.group) > :global(:not(:empty)) {
    background: var(--color-brass);
  }
  /* Firefox lets go of a fixed cell that is a flex box itself. */
  tbody th div {
    --small-piece: 3.2rem;
    display: flex;
    align-items: center;
    gap: 0.6rem;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .list {
    display: none;
  }
  @media (max-width: 760px) {
    .filters {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      margin-top: 1rem;
    }
    .filters .find,
    .filters .tick {
      grid-column: 1 / -1;
      max-width: none;
    }
    .filters .tick + .tick {
      margin-top: -0.75rem;
    }
    /* A file is of little use here, and the button would come before every piece. */
    .csv {
      display: none;
    }
  }
  @media (max-width: 760px) and (scripting: enabled) {
    .scroller {
      display: none;
    }
    .list {
      display: block;
    }
  }
  /* The filters work in the browser only. */
  @media (scripting: none) {
    .filters,
    .csv {
      display: none;
    }
  }
  .list h2 {
    margin: 1.25rem 0 0.3rem;
    font-size: 1.2rem;
  }
  details {
    border-top: 1px solid var(--color-line);
  }
  summary {
    --small-piece: 3.6rem;
    display: flex;
    align-items: center;
    gap: 0.75rem;
    min-height: 56px;
    padding: 0.3rem 0;
    cursor: pointer;
    list-style: none;
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary::after {
    content: '+';
    flex: none;
    width: 1rem;
    color: var(--color-accent-strong);
    font-size: 1.2rem;
    font-weight: 800;
    text-align: center;
  }
  [open] > summary::after {
    content: '−';
  }
  .name {
    flex: 1;
    min-width: 0;
    font-weight: 700;
    line-height: 1.2;
    overflow-wrap: anywhere;
  }
  summary small {
    flex: none;
    color: var(--color-ink-soft);
    font-size: 0.9rem;
    text-align: right;
  }
  summary b {
    display: block;
    color: var(--color-ink);
  }
  ul {
    margin: 0;
    padding: 0.25rem 0.75rem;
    border-radius: var(--radius-card);
    background: var(--color-card);
    list-style: none;
  }
  li {
    --set-picture: 5rem;
    display: flex;
    align-items: center;
    gap: 0.75rem;
    min-height: 44px;
    padding: 0.4rem 0;
  }
  li + li {
    border-top: 1px solid var(--color-line);
  }
  li a {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  details p {
    margin: 0.6rem 0 1rem;
  }
</style>
