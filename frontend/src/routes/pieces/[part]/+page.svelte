<script lang="ts">
  let { data } = $props();
</script>

<header class="head">
  <p class="kicker"><a href="/pieces">Pieces</a></p>
  <h1>{data.label}</h1>
  <p class="lead">
    Used in {data.courses.length}
    {data.courses.length === 1 ? 'saved course' : 'saved courses'}, the ones using the most of it
    first.
  </p>
</header>

<ol class="course-list sheet">
  {#each data.courses as c (c.code)}
    <li>
      <a href={`/course/${c.code}`}>{c.title || c.code}</a>
      <span class="count">{c.count}×</span>
      <small>{c.code} · {c.pieces} pieces in total</small>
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
