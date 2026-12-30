<script lang="ts">
  import { itemList, jsonLdScript } from '$lib/jsonld';
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import SectionNav from '$lib/components/SectionNav.svelte';
  import SetPicture from '$lib/components/SetPicture.svelte';
  import { localPath } from '$lib/i18n/links';
  import { groupSets } from '$lib/sets';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  let { data } = $props();
  const m = $derived(t(page.data.lang));
  const groups = $derived(groupSets(data.sets));

  // An address that names a set in this list leads to its page.
  onMount(() => {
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
      groups.flatMap((g) => g.sets.map((s): [string, string] => [s.name, `/sets/${s.id}`]))
    )
  );
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
<svelte:head>{@html jsonLdScript(jsonLd)}</svelte:head>

<header>
  <SectionNav />
  <h1 class="page-title">{m.sets.title}</h1>
  <p class="page-lead">{m.sets.lead}</p>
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
    <ul>
      {#each g.sets as set (set.id)}
        <li id={`set-${set.id}`}>
          <a class="set link-card" href={localPath(`/sets/${set.id}`, page.data.lang)}>
            <SetPicture id={set.id} kinds={set.pictures} />
            <span class="text">
              <span class="name link-name">{set.name}</span>
              {#if set.note}<span class="note">{set.note}</span>{/if}
            </span>
            <span class="n">{m.common.pieces(set.pieces)}</span>
            <span class="arrow" aria-hidden="true">→</span>
          </a>
        </li>
      {/each}
    </ul>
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
    border-bottom: 1px solid var(--color-line);
  }
  .set {
    display: flex;
    align-items: center;
    gap: 0.9rem;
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
  .note,
  .n {
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .note {
    max-width: 60ch;
    line-height: 1.35;
  }
  .n {
    flex: none;
  }
  .arrow {
    flex: none;
    color: var(--color-link);
    font-size: 1.2rem;
    font-weight: 700;
  }
  @media (max-width: 480px) {
    .set {
      --set-picture: clamp(4rem, 25vw, 6.5rem);
      gap: 0.6rem;
    }
  }
</style>
