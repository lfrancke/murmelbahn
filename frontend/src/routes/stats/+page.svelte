<script lang="ts">
  import { piecePath } from '$lib/pieces';
  import { localPath } from '$lib/i18n/links';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPieceName } from '$lib/scene/names';
  let { data } = $props();
  const m = $derived(t(page.data.lang));
  const top = $derived(Math.max(1, ...data.popular.map((p) => p.courses)));
</script>

<header>
  <h1 class="page-title">{m.stats.title}</h1>
  <p class="page-lead">{m.stats.summary(data.total, data.median)}</p>
</header>

<section aria-labelledby="popular">
  <h2 id="popular">{m.stats.popular}</h2>
  <ol class="bars">
    {#each data.popular as p (p.label)}
      <li>
        <a class="bar-label" href={localPath(piecePath(p.label) ?? '/pieces', page.data.lang)}>
          {localPieceName(p.label, page.data.lang)}
        </a>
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
        <a href={localPath(`/course/${c.code}`, page.data.lang)}>{c.title || c.code}</a>
        <small>{c.code} · {m.common.pieces(c.pieces)}</small>
      </li>
    {/each}
  </ol>
</section>

<style>
  section {
    margin-top: clamp(2.5rem, 5vw, 3.5rem);
  }
  h2 {
    font-size: 1.5rem;
    margin: 0 0 0.5rem;
    padding-top: 0.7rem;
    border-top: 2px solid var(--color-rule);
  }
  .bars {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .bars li {
    display: grid;
    grid-template-columns: minmax(8rem, 14rem) minmax(0, 1fr) minmax(10rem, auto);
    grid-template-areas: 'label bar value';
    column-gap: 1rem;
    align-items: center;
    padding: 0.3rem 0;
    border-bottom: 1px solid var(--color-line);
  }
  .bar-label {
    grid-area: label;
    color: var(--color-ink);
    text-decoration: none;
  }
  .bar-label:hover {
    text-decoration: underline;
  }
  .bar {
    grid-area: bar;
    height: 0.9rem;
    background: var(--color-accent);
  }
  .value {
    grid-area: value;
    color: var(--color-ink-soft);
    font-size: 0.85rem;
    text-align: right;
  }
  .biggest {
    padding-left: 0;
    margin: 0;
    list-style: none;
    counter-reset: big;
    columns: 20rem;
    column-gap: 2.5rem;
  }
  .biggest li {
    counter-increment: big;
    break-inside: avoid;
    display: grid;
    grid-template-columns: 2.2rem 1fr;
    padding: 0.5rem 0;
    border-bottom: 1px solid var(--color-line);
  }
  .biggest li::before {
    content: counter(big);
    grid-row: span 2;
    font-weight: 800;
    font-stretch: 115%;
  }
  .biggest a {
    font-weight: 650;
    color: var(--color-ink);
  }
  .biggest small {
    display: block;
    color: var(--color-ink-soft);
  }
  @media (max-width: 640px) {
    .bars li {
      grid-template-columns: minmax(0, 1fr) auto;
      grid-template-areas: 'label value' 'bar bar';
    }
  }
</style>
