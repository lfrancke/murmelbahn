<script lang="ts">
  import { itemList, jsonLdScript } from '$lib/jsonld';
  import { onMount } from 'svelte';
  import SetPicture from '$lib/components/SetPicture.svelte';
  import { piecePath } from '$lib/pieces';
  import { localPath } from '$lib/i18n/links';
  import { groupSets } from '$lib/sets';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { setTexts } from '$lib/i18n/set-page';
  import { localPieceName } from '$lib/scene/names';
  let { data } = $props();
  const m = $derived(t(page.data.lang));
  const groups = $derived(groupSets(data.sets));

  // A piece page links to a box here, which should then be open.
  onMount(() => {
    const target = document.getElementById(decodeURIComponent(window.location.hash.slice(1)));
    if (target instanceof HTMLDetailsElement) {
      target.open = true;
      target.scrollIntoView({ block: 'start' });
    }
  });

  const jsonLd = $derived(
    itemList(
      page.data.origin,
      page.data.lang,
      data.seo.title,
      groups.flatMap((g) => g.sets.map((s): [string, string] => [s.name, `/sets/${s.id}`]))
    )
  );
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
<svelte:head>{@html jsonLdScript(jsonLd)}</svelte:head>

<header>
  <h1 class="page-title">{m.sets.title}</h1>
  <p class="page-lead">{m.sets.lead}</p>
  <a class="pill" href={localPath('/sets/compare', page.data.lang)}>{m.sets.compare}</a>
  <nav class="families" aria-label={m.sets.families}>
    {#each groups as g (g.category)}
      <a class="family" href={`#${g.category.toLowerCase().replaceAll(' ', '-')}`}>
        {m.sets.categories[g.category] ?? g.category}
      </a>
    {/each}
  </nav>
</header>

{#each groups as g (g.category)}
  <section class="family-section" id={g.category.toLowerCase().replaceAll(' ', '-')}>
    <h2>{m.sets.categories[g.category] ?? g.category}</h2>
    {#each g.sets as set (set.id)}
      <details class="set" id={`set-${set.id}`}>
        <summary>
          <SetPicture id={set.id} kinds={set.pictures} />
          <span class="name">{set.name}</span>
          <span class="n">{m.common.pieces(set.pieces.reduce((n, p) => n + p.count, 0))}</span>
        </summary>
        <div class="set-contents">
          {#if set.note}<p class="note">{set.note}</p>{/if}
          <table>
            <thead><tr><th>{m.sets.piece}</th><th>{m.sets.count}</th></tr></thead>
            <tbody>
              {#each set.pieces as piece (piece.label)}
                <tr>
                  <td>
                    {#if piecePath(piece.label)}
                      <a href={localPath(piecePath(piece.label) ?? '', page.data.lang)}>
                        {localPieceName(piece.label, page.data.lang)}
                      </a>
                    {:else}
                      {localPieceName(piece.label, page.data.lang)}
                    {/if}
                  </td>
                  <td>{piece.count}</td>
                </tr>
              {/each}
            </tbody>
          </table>
          <a class="compare" href={localPath(`/sets/${set.id}`, page.data.lang)}>
            {setTexts(page.data.lang).about}
          </a>
          <a class="compare" href={localPath(`/sets/compare?s=${set.id}`, page.data.lang)}>
            {m.sets.compareWith}
          </a>
        </div>
      </details>
    {/each}
  </section>
{/each}

<style>
  .families {
    display: flex;
    flex-wrap: wrap;
    gap: 0 1.4rem;
    margin-top: 1.25rem;
  }
  .family {
    min-height: 44px;
    display: inline-flex;
    align-items: center;
    color: var(--color-ink);
    font-weight: 600;
  }
  .family-section {
    margin-top: clamp(2.5rem, 5vw, 3.5rem);
  }
  h2 {
    margin: 0;
    padding-top: 0.7rem;
    border-top: 1px solid var(--color-line);
    font-size: 1.6rem;
  }
  .set {
    border-bottom: 1px solid var(--color-line);
  }
  .set summary {
    display: flex;
    align-items: center;
    gap: 0.9rem;
    min-height: 48px;
    padding: 0.5rem 0;
    cursor: pointer;
    list-style: none;
  }
  .set summary::-webkit-details-marker {
    display: none;
  }
  .set summary::before {
    content: '+';
    width: 1rem;
    font-weight: 700;
    color: var(--color-accent-strong);
  }
  .set[open] summary::before {
    content: '−';
  }
  .set .name {
    min-width: 0;
    overflow-wrap: anywhere;
    font-weight: 650;
  }
  .set .n {
    flex: none;
    margin-left: auto;
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .set-contents {
    padding: 0 0 1rem 1.9rem;
  }
  .note {
    max-width: 60ch;
    margin: 0 0 0.75rem;
  }
  header .pill {
    margin-top: 1.25rem;
  }
  .compare {
    margin-right: 1.5rem;
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    color: var(--color-ink);
  }
  table {
    width: 100%;
    max-width: 30rem;
    border-collapse: collapse;
  }
  th {
    text-align: left;
    font-size: 0.85rem;
    font-weight: 600;
    color: var(--color-ink-soft);
    border-bottom: 1px solid var(--color-control);
    padding: 0.3rem 0;
  }
  th:last-child,
  td:last-child {
    text-align: right;
  }
  td {
    padding: 0.3rem 0;
    border-bottom: 1px solid var(--color-line);
  }
  td a {
    color: var(--color-ink);
  }
  @media (max-width: 480px) {
    .set summary {
      --set-picture: clamp(4rem, 25vw, 6.5rem);
      gap: 0.6rem;
    }
    .set summary::before {
      width: 0.7rem;
    }
  }
</style>
