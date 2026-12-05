<script lang="ts">
  let { data } = $props();
  let filter = $state('');
  const shown = $derived(
    data.pieces.filter((p) => p.label.toLowerCase().includes(filter.trim().toLowerCase()))
  );
</script>

<header class="head">
  <p class="kicker">Pieces</p>
  <h1>Find courses by piece</h1>
  <p class="lead">
    Pick a piece to see every saved course that uses it, out of {data.total} courses.
  </p>
  <label class="search">
    <span class="sr-only">Find a piece</span>
    <input type="search" placeholder="Find a piece, for example Scoop" bind:value={filter} />
  </label>
</header>

<ul class="grid">
  {#each shown as p (p.slug)}
    <li>
      <a class="sheet piece" href={`/pieces/${p.slug}`}>
        <strong>{p.label}</strong>
        <small>{p.courses} {p.courses === 1 ? 'course' : 'courses'}</small>
      </a>
    </li>
  {:else}
    <li class="empty">No piece matches “{filter}”.</li>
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
