<script lang="ts">
  import { itemList, jsonLdScript } from '$lib/jsonld';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  import { piecePicture } from '$lib/pictures';
  let { data } = $props();
  const lang = $derived(page.data.lang);
  const m = $derived(t(lang));
  let filter = $state('');
  const shown = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    return data.groups
      .map((g) => ({
        ...g,
        pieces: g.pieces.filter((p) => p.name.toLowerCase().includes(q) || p.words.includes(q))
      }))
      .filter((g) => g.pieces.length > 0);
  });

  const jsonLd = $derived(
    itemList(
      page.data.origin,
      lang,
      data.seo.title,
      data.groups.flatMap((g) =>
        g.pieces.map((p): [string, string] => [p.name, `/pieces/${p.slug}`])
      )
    )
  );
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
<svelte:head>{@html jsonLdScript(jsonLd)}</svelte:head>

<header class="head">
  <h1 class="page-title">{m.pieces.title}</h1>
  <p class="page-lead">{m.pieces.lead(data.total)}</p>
  <label class="search">
    <span class="sr-only">{m.pieces.find}</span>
    <input type="search" placeholder={m.pieces.placeholder} bind:value={filter} />
  </label>
  <nav class="jump" aria-label={m.pieces.jump}>
    {#each shown as g (g.group)}
      <a href={`#${g.group}`}>{m.pieces.groups[g.group]}</a>
    {/each}
  </nav>
</header>

{#each shown as g (g.group)}
  <section class="group" id={g.group}>
    <h2>{m.pieces.groups[g.group]}</h2>
    <ul class="register">
      {#each g.pieces as p (p.slug)}
        <li>
          <a class="piece" href={localPath(`/pieces/${p.slug}`, lang)}>
            {#if p.kind}
              <img
                src={piecePicture(p.kind)}
                alt=""
                width="480"
                height="360"
                loading="lazy"
                decoding="async"
              />
            {:else}
              <span class="blank"></span>
            {/if}
            <span class="name">{p.name}</span>
            {#if p.courses}<span class="n">{m.common.courses(p.courses)}</span>{/if}
          </a>
        </li>
      {/each}
    </ul>
  </section>
{:else}
  <p class="empty">{m.pieces.none(filter)}</p>
{/each}

<style>
  .search input {
    width: 100%;
    max-width: 32rem;
    margin-top: 1.5rem;
    min-height: 48px;
    padding: 0 0.9rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font-size: 1.15rem;
  }
  .group {
    margin-top: clamp(2rem, 4vw, 3rem);
    padding-top: 0.7rem;
    border-top: 1px solid var(--color-line);
  }
  h2 {
    margin: 0;
    font-size: 1.6rem;
  }
  .register {
    list-style: none;
    margin: 1rem 0 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(9.5rem, 1fr));
    gap: 1.5rem 1rem;
  }
  .piece {
    display: grid;
    gap: 0.1rem;
    color: var(--color-ink);
    text-decoration: none;
  }
  .piece img,
  .blank {
    display: block;
    width: 100%;
    height: auto;
    aspect-ratio: 4 / 3;
    margin-bottom: 0.35rem;
    border-radius: var(--radius-control);
    background: var(--color-table);
  }
  .blank {
    background: var(--color-table);
  }
  .name {
    font-weight: 650;
    line-height: 1.25;
    overflow-wrap: anywhere;
  }
  .piece:hover .name {
    text-decoration: underline;
    text-decoration-thickness: 2px;
  }
  .n {
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .jump {
    display: none;
  }
  @media (max-width: 760px) {
    .search input {
      margin-top: 0.5rem;
      font-size: 1rem;
    }
    .jump {
      display: flex;
      gap: 0 1.25rem;
      margin: 0.4rem -1rem 0;
      padding-inline: 1rem;
      overflow-x: auto;
      white-space: nowrap;
    }
    .jump a {
      display: inline-flex;
      align-items: center;
      min-height: 44px;
      color: var(--color-ink);
      font-weight: 600;
    }
    .group {
      margin-top: 1rem;
    }
    h2 {
      font-size: 1.3rem;
    }
    .register {
      grid-template-columns: repeat(auto-fill, minmax(6.4rem, 1fr));
      gap: 1rem 0.75rem;
    }
    .name {
      font-size: 0.95rem;
    }
  }
  .empty {
    margin-top: 2rem;
    color: var(--color-ink-soft);
  }
</style>
