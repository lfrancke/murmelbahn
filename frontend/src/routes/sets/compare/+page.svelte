<script lang="ts">
  import { breadcrumbs, jsonLdScript } from '$lib/jsonld';
  import SetPicture from '$lib/components/SetPicture.svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { localPath } from '$lib/i18n/links';
  import { t } from '$lib/i18n/messages';
  import { piecePath } from '$lib/pieces';
  import { localPieceName } from '$lib/scene/names';
  import { groupSets, MAX_COMPARED } from '$lib/sets';
  let { data } = $props();
  const lang = $derived(page.data.lang);
  const m = $derived(t(lang));
  const groups = $derived(groupSets(data.choices));
  const slots = $derived(Math.min(MAX_COMPARED, Math.max(2, data.compared.length + 1)));
  const comparing = $derived(data.compared.length > 1);
  const differing = $derived(data.rows.filter((r) => r.differs));
  let onlyDifferences = $state(false);
  const rows = $derived(comparing && onlyDifferences ? differing : data.rows);

  function pick(e: Event) {
    const form = (e.currentTarget as HTMLSelectElement).form!;
    const ids = new FormData(form).getAll('s').filter((id) => id !== '');
    const query = new URLSearchParams(ids.map((id) => ['s', String(id)])).toString();
    goto(localPath(`/sets/compare${query && `?${query}`}`, lang), {
      keepFocus: true,
      noScroll: true
    });
  }

  const jsonLd = $derived(
    breadcrumbs(page.data.origin, lang, [
      [m.sets.title, '/sets'],
      [m.sets.compare, '/sets/compare']
    ])
  );
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
<svelte:head>{@html jsonLdScript(jsonLd)}</svelte:head>

<header>
  <a class="back" href={localPath('/sets', lang)}>← {m.sets.title}</a>
  <h1 class="page-title">{m.sets.compare}</h1>
  <p class="page-lead">{m.sets.compareLead}</p>
</header>

<form method="GET" action={localPath('/sets/compare', lang)}>
  {#each { length: slots }, i (i)}
    <label>
      <span>{m.sets.comparePick(i + 1)}</span>
      <select name="s" value={data.compared[i]?.id ?? ''} onchange={pick}>
        <option value="">{m.sets.compareNone}</option>
        {#each groups as g (g.category)}
          <optgroup label={m.sets.categories[g.category] ?? g.category}>
            {#each g.sets as s (s.id)}
              <option
                value={s.id}
                disabled={data.compared.some((c, at) => at !== i && c.id === s.id)}
              >
                {s.name}
              </option>
            {/each}
          </optgroup>
        {/each}
      </select>
    </label>
  {/each}
  <noscript><button class="pill primary">{m.sets.compare}</button></noscript>
</form>

<div class="result">
  <p role="status">
    {#if comparing}
      {m.sets.compareResult(differing.length, data.rows.length)}
    {:else if data.compared.length === 1}
      {m.sets.compareMore}
    {/if}
  </p>
  {#if comparing && differing.length > 0}
    <label class="only">
      <input type="checkbox" bind:checked={onlyDifferences} />
      {m.sets.compareOnly}
    </label>
  {/if}
</div>

{#each data.compared.filter((s) => s.note) as s (s.id)}
  <p class="note"><strong>{s.name}:</strong> {s.note}</p>
{/each}

{#if data.compared.length > 0}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard users have to be able to scroll it) -->
  <div class="scroller" role="region" aria-label={m.sets.compare} tabindex="0">
    <table>
      <thead>
        <tr>
          <th scope="col">{m.sets.piece}</th>
          {#each data.compared as s (s.id)}
            <th scope="col">
              <span class="head-picture"><SetPicture id={s.id} kinds={s.pictures} /></span>
              <a href={localPath(`/sets/${s.id}`, lang)}>{s.name}</a>
              <small>{m.common.pieces(s.total)}</small>
            </th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each rows as row (row.label)}
          {@const path = piecePath(row.label)}
          {@const most = Math.max(...row.counts)}
          <tr class:same={comparing && !row.differs}>
            <th scope="row">
              {#if path}
                <a href={localPath(path, lang)}>{localPieceName(row.label, lang)}</a>
              {:else}
                {localPieceName(row.label, lang)}
              {/if}
            </th>
            {#each row.counts as n, i (i)}
              <td class:most={row.differs && n === most}>
                {#if n > 0}
                  {n}
                {:else}
                  <span aria-hidden="true">–</span><span class="sr-only">
                    {m.sets.compareAbsent}
                  </span>
                {/if}
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}

<style>
  .back {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    color: var(--color-ink);
  }
  form {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 14rem), 1fr));
    gap: 1rem;
    margin-top: 1.75rem;
  }
  form label {
    display: grid;
    gap: 0.3rem;
    font-weight: 600;
  }
  select {
    width: 100%;
    min-height: 44px;
    padding: 0 0.6rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font: 1rem var(--font-sans);
  }
  .result {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0 2rem;
    min-height: 44px;
    margin-top: 1.5rem;
  }
  .only {
    display: inline-flex;
    align-items: center;
    gap: 0.6rem;
    min-height: 44px;
    cursor: pointer;
  }
  .only input {
    width: 1.25rem;
    height: 1.25rem;
  }
  .note {
    max-width: 44rem;
    margin: 0.5rem 0;
  }
  .scroller {
    margin-top: 0.75rem;
    /* Keeps the texts for screen readers, which are placed absolutely, inside. */
    position: relative;
    overflow-x: auto;
  }
  table {
    min-width: min(100%, 42rem);
    border-collapse: collapse;
  }
  th,
  td {
    padding: 0.5rem 0.75rem;
    border-bottom: 1px solid var(--color-line);
    text-align: right;
    min-width: 6rem;
    font-variant-numeric: tabular-nums;
  }
  th:first-child {
    position: sticky;
    left: 0;
    min-width: 8.5rem;
    padding-left: 0;
    background: var(--color-paper);
    text-align: left;
    font-weight: 500;
  }
  thead th {
    border-bottom: 1px solid var(--color-line);
    vertical-align: bottom;
    font-weight: 650;
    line-height: 1.25;
  }
  thead th:first-child {
    font-weight: 650;
  }
  .head-picture {
    --set-picture: 7.5rem;
    display: flex;
    justify-content: flex-end;
    margin-bottom: 0.4rem;
  }
  small {
    display: block;
    margin-top: 0.2rem;
    color: var(--color-ink-soft);
    font-size: 0.85rem;
    font-weight: 400;
  }
  th a {
    color: var(--color-ink);
  }
  td {
    color: var(--color-ink-soft);
  }
  .most {
    color: var(--color-ink);
    font-weight: 750;
  }
  @media (max-width: 480px) {
    th,
    td {
      min-width: 0;
      padding-inline: 0.4rem;
    }
    th:first-child {
      min-width: 6.5rem;
    }
    .head-picture {
      --set-picture: 5rem;
    }
    thead th {
      hyphens: auto;
      overflow-wrap: anywhere;
    }
  }
  @media (min-width: 60rem) {
    .scroller {
      overflow: visible;
    }
    thead th {
      position: sticky;
      top: 0;
      background: var(--color-paper);
    }
    thead th:first-child {
      z-index: 1;
    }
  }
</style>
