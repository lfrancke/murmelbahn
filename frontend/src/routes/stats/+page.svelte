<script lang="ts">
  import { pieceSlug } from '$lib/pieces';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPieceName } from '$lib/scene/names';
  let { data } = $props();
  const m = $derived(t(page.data.lang));
  const top = $derived(Math.max(1, ...data.popular.map((p) => p.courses)));
</script>

<header>
  <p class="kicker">{m.stats.kicker}</p>
  <h1>{m.stats.title}</h1>
</header>

<div class="numbers">
  <p><strong>{data.total}</strong> {m.stats.saved}</p>
  <p><strong>{data.median}</strong> {m.stats.typical}</p>
</div>

<section aria-labelledby="popular">
  <h2 id="popular">{m.stats.popular}</h2>
  <ol class="bars">
    {#each data.popular as p (p.label)}
      <li>
        <a class="bar-label" href={`/pieces/${pieceSlug(p.label)}`}
          >{localPieceName(p.label, page.data.lang)}</a
        >
        <span class="bar" style:width={`${(p.courses / top) * 100}%`}></span>
        <span class="value">{m.common.courses(p.courses)} · {m.common.pieces(p.pieces)}</span>
      </li>
    {/each}
  </ol>
</section>

<section aria-labelledby="biggest">
  <h2 id="biggest">{m.stats.biggest}</h2>
  <ol class="biggest">
    {#each data.biggest as c (c.code)}
      <li>
        <a href={`/course/${c.code}`}>{c.title || c.code}</a>
        <small>{c.code} · {m.common.pieces(c.pieces)}</small>
      </li>
    {/each}
  </ol>
</section>

<style>
  .kicker {
    margin: 0;
    color: var(--color-accent-strong);
    font: 600 0.85rem var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  h1 {
    margin: 0.2rem 0 1rem;
    font-size: clamp(2rem, 5vw, 3rem);
    line-height: 1.05;
  }
  h2 {
    font-size: 1.5rem;
    margin: 2rem 0 0.75rem;
  }
  .numbers {
    display: flex;
    flex-wrap: wrap;
    gap: 2rem;
  }
  .numbers p {
    margin: 0;
    color: var(--color-ink-soft);
  }
  .numbers strong {
    display: block;
    font: 700 3.5rem/1 var(--font-display);
    color: var(--color-accent);
  }
  .bars {
    list-style: none;
    padding: 0;
    margin: 0;
    display: grid;
    gap: 0.35rem;
  }
  .bars li {
    display: grid;
    grid-template-columns: minmax(8rem, 14rem) 1fr;
    grid-template-areas: 'label bar' 'label value';
    column-gap: 0.75rem;
    align-items: center;
  }
  .bar-label {
    grid-area: label;
  }
  .bar {
    grid-area: bar;
    height: 0.6rem;
    border-radius: 999px;
    background: var(--color-accent);
  }
  .value {
    grid-area: value;
    color: var(--color-ink-soft);
    font-size: 0.85rem;
  }
  .biggest {
    padding-left: 1.25rem;
    display: grid;
    gap: 0.4rem;
  }
  .biggest a {
    font-weight: 600;
    color: var(--color-ink);
  }
  .biggest small {
    display: block;
    color: var(--color-ink-soft);
  }
</style>
