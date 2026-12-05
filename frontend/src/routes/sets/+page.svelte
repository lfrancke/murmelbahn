<script lang="ts">
  import { pieceSlug } from '$lib/pieces';
  import { groupSets } from '$lib/sets';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPieceName } from '$lib/scene/names';
  let { data } = $props();
  const m = $derived(t(page.data.lang));
  const groups = $derived(groupSets(data.sets));
</script>

<header>
  <h1 class="text-4xl font-bold">{m.sets.title}</h1>
  <p class="text-base-content/70 mt-1">{m.sets.lead}</p>
  <nav class="mt-4 flex flex-wrap gap-2" aria-label={m.sets.families}>
    {#each groups as g (g.category)}
      <a class="family" href={`#${g.category.toLowerCase().replaceAll(' ', '-')}`}
        >{m.sets.categories[g.category] ?? g.category}</a
      >
    {/each}
  </nav>
</header>

{#each groups as g (g.category)}
  <section class="mt-8" id={g.category.toLowerCase().replaceAll(' ', '-')}>
    <h2 class="text-2xl font-semibold">{m.sets.categories[g.category] ?? g.category}</h2>
    {#each g.sets as set (set.id)}
      <details class="collapse-arrow bg-base-200 collapse mt-2">
        <summary class="collapse-title font-medium"
          >{set.name}
          <span class="text-base-content/60 text-sm"
            >{m.common.pieces(set.pieces.reduce((n, p) => n + p.count, 0))}</span
          ></summary
        >
        <div class="collapse-content">
          <table class="table w-full max-w-md">
            <thead><tr><th>{m.sets.piece}</th><th>{m.sets.count}</th></tr></thead>
            <tbody>
              {#each set.pieces as piece (piece.label)}
                <tr>
                  <td
                    ><a href={`/pieces/${pieceSlug(piece.label)}`}
                      >{localPieceName(piece.label, page.data.lang)}</a
                    ></td
                  >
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
