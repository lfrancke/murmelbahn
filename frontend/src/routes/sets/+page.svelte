<script lang="ts">
  import { itemList, jsonLdScript } from '$lib/jsonld';
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import ProductLines from '$lib/components/ProductLines.svelte';
  import SectionNav from '$lib/components/SectionNav.svelte';
  import SetPicture from '$lib/components/SetPicture.svelte';
  import Stepper from '$lib/components/Stepper.svelte';
  import { localPath } from '$lib/i18n/links';
  import { emptyInventory, loadInventory, saveInventory } from '$lib/inventory';
  import { SET_TAGS } from '$lib/data-rules';
  import { listedSets, readTag } from '$lib/set-list';
  import { withCount } from '$lib/set-page';
  import { groupSets } from '$lib/sets';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  let { data } = $props();
  const m = $derived(t(page.data.lang));

  let inv = $state.raw(emptyInventory());
  let loaded = $state(false);
  let q = $state('');
  const tag = $derived(readTag(page.url.searchParams));
  const mine = $derived(loaded && page.url.searchParams.get('mine') === '1');
  const groups = $derived(groupSets(listedSets(data.sets, { tag, mine, q }, inv.sets)));
  const ownedSets = $derived(Object.values(inv.sets).reduce((a, b) => a + b, 0));
  const ownedPieces = $derived(
    data.sets.reduce((n, s) => n + s.pieces * (inv.sets[s.id] ?? 0), 0) +
      Object.values(inv.corrections).reduce((a, b) => a + b, 0)
  );
  const anchor = (category: string) => category.toLowerCase().replaceAll(' ', '-');

  const choices = $derived([
    { label: m.sets.tagAll, href: '/sets', on: !tag && !mine },
    ...SET_TAGS.map((known) => ({
      label: m.sets.tags[known],
      href: `/sets?tag=${known}`,
      on: tag === known
    })),
    ...(ownedSets ? [{ label: m.sets.yourBoxes, href: '/sets?mine=1', on: mine }] : [])
  ]);

  // Another tab may have counted in the meantime, so it starts from what is stored.
  function setCount(id: string, count: number) {
    inv = withCount(loadInventory(), id, count);
    saveInventory(inv);
  }

  // An address that names a set in this list leads to its page.
  onMount(() => {
    inv = loadInventory();
    loaded = true;
    const id = /^#set-(.+)$/.exec(window.location.hash)?.[1];
    if (id && data.sets.some((s) => s.id === id)) {
      goto(localPath(`/sets/${id}`, page.data.lang), { replaceState: true });
    }
  });

  const jsonLd = $derived(
    itemList(
      page.data.origin,
      page.data.lang,
      data.seo.title,
      groupSets(data.sets).flatMap((g) =>
        g.sets.map((s): [string, string] => [s.name, `/sets/${s.id}`])
      )
    )
  );
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
<svelte:head>{@html jsonLdScript(jsonLd)}</svelte:head>

<header>
  <SectionNav />
  <h1 class="page-title">{m.sets.title}</h1>
  <p class="page-lead">{m.sets.lead}</p>
  <div class="tools">
    <label class="search">
      <span class="sr-only">{m.sets.find}</span>
      <input type="search" placeholder={m.sets.find} autocomplete="off" bind:value={q} />
    </label>
    <nav class="tags" aria-label={m.sets.filter}>
      {#each choices as c (c.href)}
        <a
          href={localPath(c.href, page.data.lang)}
          aria-current={c.on ? 'true' : undefined}
          data-sveltekit-noscroll
          data-sveltekit-replacestate
          data-sveltekit-keepfocus
        >
          {c.label}
        </a>
      {/each}
    </nav>
  </div>
  {#if ownedSets}
    <p class="owned-line">
      {m.sets.owned(ownedSets, ownedPieces)}
      <a href={localPath('/build', page.data.lang)}>{m.sets.toBuild}</a>
    </p>
  {/if}
  {#if groups.length > 1}
    <nav class="families" aria-label={m.sets.families}>
      {#each groups as g (g.category)}
        <a class="family" href={`#${anchor(g.category)}`}>
          {m.sets.categories[g.category] ?? g.category}
        </a>
      {/each}
    </nav>
  {/if}
</header>

{#each groups as g (g.category)}
  <section class="family-section" id={anchor(g.category)}>
    <h2>{m.sets.categories[g.category] ?? g.category}</h2>
    <ul>
      {#each g.sets as set (set.id)}
        {@const count = inv.sets[set.id] ?? 0}
        <li id={`set-${set.id}`} class:owned={count > 0}>
          <a class="set link-card" href={localPath(`/sets/${set.id}`, page.data.lang)}>
            <SetPicture id={set.id} kinds={set.pictures} />
            <span class="text">
              <span class="name link-name">{set.name}</span>
              <span class="about">
                {m.common.pieces(set.pieces)}{set.facts.year ? `, ${set.facts.year}` : ''}
                <span class="labels">
                  <ProductLines lines={set.facts.tags} />
                  {#if set.facts.discontinued}<span class="gone">{m.sets.discontinued}</span>{/if}
                </span>
              </span>
              {#if set.note}<span class="note">{set.note}</span>{/if}
            </span>
          </a>
          <Stepper
            name={set.name}
            {count}
            disabled={!loaded}
            onchange={(n) => setCount(set.id, n)}
          />
        </li>
      {/each}
    </ul>
  </section>
{:else}
  <p class="none" role="status">{m.sets.noneFound}</p>
{/each}

<style>
  .tools {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.6rem 1rem;
    margin-top: 1.25rem;
  }
  .search {
    flex: 0 1 18rem;
  }
  .search input {
    width: 100%;
    min-height: 44px;
    padding: 0 0.8rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font-size: 1rem;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }
  .tags a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    padding: 0 0.8rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font-size: 0.95rem;
    font-weight: 600;
    text-decoration: none;
  }
  .tags a:hover {
    border-color: var(--color-ink);
  }
  .tags a[aria-current] {
    border-color: var(--color-ink);
    background: var(--color-brass);
  }
  .owned-line {
    margin: 1rem 0 0;
    font-weight: 650;
  }
  .owned-line a {
    margin-left: 0.6rem;
  }
  .families {
    display: flex;
    flex-wrap: wrap;
    gap: 0 1.4rem;
    margin-top: 0.75rem;
  }
  .family {
    min-height: 44px;
    display: inline-flex;
    align-items: center;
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
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    border-bottom: 1px solid var(--color-line);
  }
  li.owned {
    background: var(--color-brass-soft);
  }
  .set {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 0.9rem;
    min-width: 0;
    min-height: 48px;
    padding: 0.5rem 0.6rem 0.5rem 0;
  }
  .set:hover {
    background: #e3eff0;
  }
  .text {
    display: grid;
    flex: 1;
    gap: 0.1rem;
    min-width: 0;
  }
  .name {
    overflow-wrap: anywhere;
    font-weight: 650;
  }
  .about,
  .note {
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .labels {
    display: inline-block;
  }
  .gone {
    display: inline-block;
    padding: 0 0.4rem;
    border: 1px solid var(--color-control);
    border-radius: 5px;
    font: 650 0.72rem/1.5 var(--font-sans);
  }
  .note {
    max-width: 60ch;
    line-height: 1.35;
  }
  .none {
    margin-top: 2rem;
  }
  @media (max-width: 760px) {
    .families,
    .note {
      display: none;
    }
    .search {
      flex: 1 0 100%;
    }
    .tags a {
      padding-inline: 0.6rem;
      font-size: 0.92rem;
    }
  }
  @media (max-width: 480px) {
    li {
      gap: 0.3rem;
    }
    .set {
      --set-picture: clamp(3.4rem, 18vw, 5.6rem);
      gap: 0.6rem;
      padding-right: 0;
    }
  }
</style>
