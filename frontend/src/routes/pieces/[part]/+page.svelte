<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  import { localPieceName } from '$lib/scene/names';
  let { data } = $props();
  const m = $derived(t(page.data.lang));
</script>

<header class="head">
  <p class="back"><a href={localPath('/pieces', page.data.lang)}>← {m.pieces.title}</a></p>
  <h1 class="page-title">{localPieceName(data.label ?? '', page.data.lang)}</h1>
  <p class="page-lead">{m.pieces.usedIn(data.courses.length)}</p>
</header>

<ol class="course-list">
  {#each data.courses as c (c.code)}
    <li>
      <a href={localPath(`/course/${c.code}`, page.data.lang)}>{c.title || c.code}</a>
      <span class="count">{c.count}×</span>
      <small>{c.code} · {m.pieces.inTotal(c.pieces)}</small>
    </li>
  {/each}
</ol>

<style>
  .back {
    margin: 0 0 0.6rem;
    font-size: 0.95rem;
  }
  .back a {
    color: var(--color-ink);
  }
  .course-list {
    list-style: none;
    margin: 2rem 0 0;
    padding: 0;
    border-top: 2px solid var(--color-rule);
    columns: 22rem;
    column-gap: 2.5rem;
  }
  .course-list li {
    break-inside: avoid;
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0 1rem;
    padding: 0.6rem 0;
    border-bottom: 1px solid var(--color-line);
  }
  .course-list a {
    color: var(--color-ink);
    font-weight: 650;
  }
  .count {
    font: 800 1.1rem var(--font-display);
    font-stretch: 112%;
  }
  .course-list small {
    grid-column: 1 / -1;
    color: var(--color-ink-soft);
  }
</style>
