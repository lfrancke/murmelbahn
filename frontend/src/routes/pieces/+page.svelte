<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPieceName } from '$lib/scene/names';
  let { data } = $props();
  const m = $derived(t(page.data.lang));
  let filter = $state('');
  const name = (label: string) => localPieceName(label, page.data.lang);
  const shown = $derived(
    data.pieces.filter((p) => {
      const q = filter.trim().toLowerCase();
      return p.label.toLowerCase().includes(q) || name(p.label).toLowerCase().includes(q);
    })
  );
</script>

<header class="head">
  <p class="kicker">{m.pieces.kicker}</p>
  <h1>{m.pieces.title}</h1>
  <p class="lead">{m.pieces.lead(data.total)}</p>
  <label class="search">
    <span class="sr-only">{m.pieces.find}</span>
    <input type="search" placeholder={m.pieces.placeholder} bind:value={filter} />
  </label>
</header>

<ul class="grid">
  {#each shown as p (p.slug)}
    <li>
      <a class="sheet piece" href={`/pieces/${p.slug}`}>
        <strong>{name(p.label)}</strong>
        <small>{m.common.courses(p.courses)}</small>
      </a>
    </li>
  {:else}
    <li class="empty">{m.pieces.none(filter)}</li>
  {/each}
</ul>

<style>
  .head {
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
  .search input {
    width: 100%;
    margin-top: 1rem;
    min-height: 44px;
    padding: 0 1rem;
    border-radius: 999px;
    border: 1px solid var(--color-line);
    background: var(--color-card);
    color: var(--color-ink);
  }
  .grid {
    list-style: none;
    padding: 0;
    margin: 1.5rem 0 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr));
    gap: 0.6rem;
  }
  .piece {
    display: grid;
    padding: 0.75rem 1rem;
    min-height: 44px;
    color: var(--color-ink);
    text-decoration: none;
  }
  .piece:hover {
    border-color: var(--color-accent-strong);
  }
  .piece small {
    color: var(--color-ink-soft);
  }
  .empty {
    color: var(--color-ink-soft);
  }
</style>
