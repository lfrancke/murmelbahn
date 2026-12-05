<script lang="ts">
  import { pieceSlug } from '$lib/pieces';
  import { groupSets } from '$lib/sets';
  let { data } = $props();
  const groups = $derived(groupSets(data.sets));
</script>

<header>
  <h1 class="text-4xl font-bold">Sets</h1>
  <p class="text-base-content/70 mt-1">
    Every set known to the database and the pieces it contains.
  </p>
  <nav class="mt-4 flex flex-wrap gap-2" aria-label="Set families">
    {#each groups as g (g.category)}
      <a class="family" href={`#${g.category.toLowerCase().replaceAll(' ', '-')}`}>{g.category}</a>
    {/each}
  </nav>
</header>

{#each groups as g (g.category)}
  <section class="mt-8" id={g.category.toLowerCase().replaceAll(' ', '-')}>
    <h2 class="text-2xl font-semibold">{g.category}</h2>
    {#each g.sets as set (set.id)}
      <details class="collapse-arrow bg-base-200 collapse mt-2">
        <summary class="collapse-title font-medium"
          >{set.name}
          <span class="text-base-content/60 text-sm"
            >{set.pieces.reduce((n, p) => n + p.count, 0)} pieces</span
          ></summary
        >
        <div class="collapse-content">
          <table class="table w-full max-w-md">
            <thead><tr><th>Piece</th><th>Count</th></tr></thead>
            <tbody>
              {#each set.pieces as piece (piece.label)}
                <tr>
                  <td><a href={`/pieces/${pieceSlug(piece.label)}`}>{piece.label}</a></td>
                  <td>{piece.count}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </details>
    {/each}
  </section>
{/each}

<style>
  .family {
    padding: 0.4rem 0.9rem;
    border-radius: 999px;
    border: 1px solid var(--color-line);
    min-height: 44px;
    display: inline-flex;
    align-items: center;
  }
</style>
