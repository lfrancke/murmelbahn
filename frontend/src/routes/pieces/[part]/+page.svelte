<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPieceName } from '$lib/scene/names';
  let { data } = $props();
  const m = $derived(t(page.data.lang));
</script>

<header class="head">
  <p class="kicker"><a href="/pieces">{m.pieces.kicker}</a></p>
  <h1>{localPieceName(data.label ?? '', page.data.lang)}</h1>
  <p class="lead">{m.pieces.usedIn(data.courses.length)}</p>
</header>

<ol class="course-list sheet">
  {#each data.courses as c (c.code)}
    <li>
      <a href={`/course/${c.code}`}>{c.title || c.code}</a>
      <span class="count">{c.count}×</span>
      <small>{c.code} · {m.pieces.inTotal(c.pieces)}</small>
    </li>
  {/each}
</ol>

<style>
  .head {
    max-width: 44rem;
  }
  .kicker a {
    color: inherit;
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
  .course-list {
    list-style: none;
    margin: 1.5rem 0 0;
    padding: 0.25rem 1rem;
  }
  .course-list li {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0 1rem;
    padding: 0.6rem 0;
    border-bottom: 1px solid var(--color-line);
  }
  .course-list li:last-child {
    border-bottom: 0;
  }
  .course-list a {
    color: var(--color-ink);
    font-weight: 600;
  }
  .count {
    font: 700 1.1rem var(--font-display);
    color: var(--color-accent-strong);
  }
  .course-list small {
    grid-column: 1 / -1;
    color: var(--color-ink-soft);
  }
</style>
