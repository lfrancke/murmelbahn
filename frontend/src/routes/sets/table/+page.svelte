<!--
  Every piece in every set. Wide screens get one table. Phones get a list of
  the pieces, each of which opens to the sets that have it. The server sends
  both and the browser keeps the one that fits. The compact table is the same
  table without its pictures, on phones too, and is made in the browser only.
-->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { afterNavigate, replaceState } from '$app/navigation';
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
    prefersCompact,
    readFilter,
    rememberView,
    shade,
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
  /** The row and the column followed with the eye in the compact table. */
  let marked = $state<{ row?: string; set?: string }>({});
  /** Whether a phone shows the filters above the table. */
  let unfolded = $state(false);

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
  const markedColumn = $derived(sets.findIndex((s) => s.id === marked.set));
  const filtersOn = $derived(
    [filter.piece.trim(), filter.family, filter.line, filter.mine].filter(Boolean).length
  );
  const ownedTotal = $derived(filter.mine ? rows.reduce((n, r) => n + ownedOf(r, inv), 0) : 0);

  onMount(() => {
    filter = readFilter(new URLSearchParams(window.location.search));
    filter.compact ||= prefersCompact();
    inv = loadInventory();
    const query = window.matchMedia('(min-width: 761px)');
    const measure = () => (wide = query.matches);
    measure();
    query.addEventListener('change', measure);
    ready = true;
    if (filter.piece) showHit();
    return () => query.removeEventListener('change', measure);
  });

  function writeAddress() {
    replaceState(window.location.pathname + filterQuery(filter) + window.location.hash, page.state);
  }

  // The view this browser remembers belongs in the address as well.
  afterNavigate(() => {
    if (filter.compact) writeAddress();
  });

  function change(next: Partial<TableFilter>) {
    filter = { ...filter, ...next };
    writeAddress();
    if ('piece' in next) showHit();
  }

  function show(compact: boolean) {
    rememberView(compact);
    change({ compact });
    if (searching) showHit();
  }

  /** A number marks its row and its column, a heading its own line. */
  function mark(e: MouseEvent) {
    const target = e.target as HTMLElement;
    const cell = target.closest<HTMLTableCellElement>('td, th');
    if (!filter.compact || !cell || target.closest('a')) return;
    const { row, set } = lineOf(cell);
    if (!row && !set) return;
    const again = (!row || row === marked.row) && (!set || set === marked.set);
    marked = {
      row: row ? (again ? undefined : row) : marked.row,
      set: set ? (again ? undefined : set) : marked.set
    };
  }

  /** With the keyboard, the line of the name that has the focus is marked. */
  function markFocused(e: FocusEvent) {
    const link = e.target as HTMLElement;
    const cell = link.closest<HTMLTableCellElement>('th');
    if (filter.compact && cell && link.matches(':focus-visible')) marked = lineOf(cell);
  }

  function lineOf(cell: HTMLTableCellElement): { row?: string; set?: string } {
    const tr = cell.parentElement as HTMLTableRowElement;
    if (tr.matches('.group, .families')) return {};
    const lines = [...(scroller?.querySelectorAll('tbody tr:not(.group)') ?? [])];
    const all = groups.flatMap((g) => g.rows);
    return {
      row: all[lines.indexOf(tr)]?.label,
      set: sets[cell.cellIndex - (filter.mine ? 2 : 1)]?.id
    };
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
    sets
      .map((s) => {
        const n = Number(row.counts[s.id]) || 0;
        if (!n) return '<td></td>';
        return filter.compact ? `<td class="n${shade(n)}">${n}</td>` : `<td>${n}</td>`;
      })
      .join('');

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

<div class="views">
  <div role="group" aria-label={m.sets.tableView}>
    <button type="button" class="pill" aria-pressed={!filter.compact} onclick={() => show(false)}>
      <span class="wide">{m.sets.tablePictures}</span>
      <span class="narrow">{m.sets.tableAsList}</span>
    </button>
    <button type="button" class="pill" aria-pressed={filter.compact} onclick={() => show(true)}>
      <span class="wide">{m.sets.tableCompact}</span>
      <span class="narrow">{m.sets.tableAsTable}</span>
    </button>
  </div>
  {#if filter.compact}
    <button
      type="button"
      class="pill fold"
      aria-expanded={unfolded}
      aria-controls="table-filters"
      onclick={() => (unfolded = !unfolded)}
    >
      {m.sets.tableFilters(filtersOn)}
    </button>
  {/if}
</div>

<div class="filters" id="table-filters" class:folded={filter.compact && !unfolded}>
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

{#if sets.length && (filter.compact || wide !== false)}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard users have to be able to scroll it) -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions (marking a line only helps the eye, and the focus on a name does it too) -->
  <div
    class="scroller"
    role="region"
    aria-label={m.sets.table}
    tabindex="0"
    bind:this={scroller}
    style:--columns={sets.length}
    class:mine={filter.mine}
    class:compact={filter.compact}
    onclick={mark}
    onfocusin={markFocused}
  >
    <div class="whole">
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
                class:marked={filter.compact && s.id === marked.set}
                class:first={i > 0 && setCategory(s.id) !== setCategory(sets[i - 1].id)}
              >
                {#if !filter.compact}<SetPicture id={s.id} kinds={s.pictures} />{/if}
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
              <tr
                class:hit={hits.has(row.label)}
                class:marked={filter.compact && row.label === marked.row}
              >
                <th scope="row">
                  <div>
                    {#if !filter.compact}<SmallPiece label={row.label} />{/if}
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
      {#if filter.compact && markedColumn >= 0}
        <div class="column" style:--at={markedColumn} aria-hidden="true"></div>
      {/if}
    </div>
  </div>
{/if}

{#if sets.length && !filter.compact && wide !== true}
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
  .views {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0.5rem;
    margin-top: 1.25rem;
  }
  .views div {
    display: flex;
  }
  .views div .pill:first-child {
    border-radius: var(--radius-control) 0 0 var(--radius-control);
  }
  .views div .pill:last-child {
    margin-left: -1.5px;
    border-radius: 0 var(--radius-control) var(--radius-control) 0;
  }
  .views .pill[aria-pressed='true'] {
    z-index: 1;
    font-weight: 800;
  }
  .narrow,
  .fold {
    display: none;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 0.75rem 1rem;
    margin-top: 1rem;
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
  .whole {
    position: relative;
    width: max-content;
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
  /* The color of links is too faint on brass. */
  .marked th a,
  th.marked a,
  .hit th a {
    color: var(--color-ink);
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

  .compact {
    --name: 14rem;
    --column: 2rem;
    max-height: calc(100vh - 0.25rem);
    scroll-padding: 9rem 0.5rem 2rem calc(var(--name) + var(--have) + 0.5rem);
  }
  .compact.mine {
    --have: 3.2rem;
  }
  .compact table {
    font-size: 0.85rem;
  }
  .compact :is(th, td),
  .compact tbody :global(td) {
    height: 1.5rem;
    padding: 0;
  }
  .compact tr > :first-child {
    padding-left: 0.6rem;
  }
  .compact .families :is(th, td) {
    height: 1.15rem;
    padding: 0 0 0 0.25rem;
    line-height: 1.15rem;
  }
  .compact .families th span {
    left: calc(var(--name) + var(--have) + 0.25rem);
    font-size: 0.85rem;
  }
  .compact thead tr:last-child th {
    padding: 0.1rem 0;
    font-size: 0.75rem;
    line-height: 1.2;
    vertical-align: bottom;
  }
  .compact thead tr:last-child th:first-child {
    padding-left: 0.6rem;
  }
  .compact thead tr:last-child th:is(:first-child, .have) {
    font-size: 0.85rem;
  }
  .compact tfoot :is(th, td) {
    height: 1.25rem;
  }
  /* Reads from the bottom up, like the back of a book. */
  .compact thead a {
    display: flex;
    flex-direction: column;
    justify-content: center;
    width: 1.95rem;
    height: 5.7rem;
    margin: 0 auto;
    writing-mode: vertical-rl;
    transform: rotate(180deg);
    text-align: left;
    text-decoration-thickness: 1px;
    text-underline-offset: 1px;
  }
  .compact .group th {
    height: 1.25rem;
    padding: 0 0.6rem;
    font-size: 0.9rem;
    line-height: 1.25rem;
  }
  .compact .group span {
    left: 0.6rem;
  }
  /* The link is as high as the whole row, with the line above it. */
  .compact tbody th div {
    margin-top: -1px;
    line-height: 1.15;
  }
  .compact tbody th div :is(a, span) {
    display: flex;
    align-items: center;
    min-height: 1.5rem;
  }
  /* The number says how many; the shade lets much and little be seen from afar. */
  .compact tbody tr > :global(td.n1:not(.have)) {
    background: #e6f4f5;
  }
  .compact tbody tr > :global(td.n2:not(.have)) {
    background: #bfe0e3;
  }
  .compact tbody tr > :global(td.n3:not(.have)) {
    background: #86c2c8;
  }
  .compact tbody tr > :global(td.n4:not(.have)) {
    background: #0f7282;
    color: #ffffff;
  }
  .compact tbody tr > :global(td.n5:not(.have)) {
    background: #083f49;
    color: #ffffff;
  }
  .compact tbody tr.marked > :global(td:empty) {
    background: var(--color-brass-soft);
  }
  .compact tbody tr.marked > :global(*) {
    box-shadow:
      inset 0 2px var(--color-accent-strong),
      inset 0 -2px var(--color-accent-strong);
  }
  /* Forced colors drop shadows and backgrounds. */
  @media (forced-colors: active) {
    .compact tbody tr.marked > :global(*) {
      border-block: 2px solid;
    }
    .compact thead th.marked {
      border-inline: 2px solid;
    }
  }
  .compact thead tr:last-child th.marked,
  .compact tbody tr.marked > th {
    background: var(--color-brass);
  }
  /* Lies over the numbers and under the fixed rows and columns. */
  .column {
    position: absolute;
    z-index: 0;
    top: 0;
    left: calc(var(--name) + var(--have) + var(--at) * var(--column));
    width: var(--column);
    height: 100%;
    border: solid var(--color-accent-strong);
    border-width: 0 2px;
    background: #fdf2d5;
    mix-blend-mode: multiply;
    pointer-events: none;
  }

  .list {
    display: none;
  }
  @media (max-width: 760px) {
    .wide {
      display: none;
    }
    .narrow {
      display: inline;
    }
    .fold {
      display: inline-flex;
    }
    .filters.folded {
      display: none;
    }
    .compact {
      --name: 7.5rem;
      max-height: calc(100vh - var(--tab-bar) - 4rem);
      max-height: calc(100svh - var(--tab-bar) - 4rem);
    }
    .compact table {
      font-size: 0.8rem;
    }
    .compact tbody th div :is(a, span) {
      min-height: 1.8rem;
    }
    .filters:not(.folded) {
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
    .scroller:not(.compact) {
      display: none;
    }
    .list {
      display: block;
    }
  }
  /* The filters work in the browser only. */
  @media (scripting: none) {
    .views,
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
