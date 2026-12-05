<script lang="ts">
  import { pieceSlug } from '$lib/pieces';
  import { jsonLdScript } from '$lib/jsonld';
  import { page } from '$app/state';
  import CourseView from '$lib/components/CourseView.svelte';
  import CoursePlan from '$lib/components/CoursePlan.svelte';
  import BuildSteps from '$lib/components/BuildSteps.svelte';
  import CanIBuild from '$lib/components/CanIBuild.svelte';
  let { data } = $props();
  const jsonLd = $derived({
    '@context': 'https://schema.org',
    '@type': 'CreativeWork',
    name: data.title,
    identifier: data.code,
    url: `${page.data.origin}/course/${data.code}`
  });
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
<svelte:head>{@html jsonLdScript(jsonLd)}</svelte:head>

<article>
  <header class="course-head">
    <p class="kicker">Course <span class="code">{data.code}</span></p>
    <h1>{data.title}</h1>
    <p class="meta">
      {data.version}{#if data.created}
        · saved {data.created}{/if}
    </p>
    <div class="actions">
      <a
        class="primary"
        href={`https://gravitrax.link.ravensburger.com/code/${data.code}`}
        rel="noopener">Open in the GraviTrax app</a
      >
      <a href="#build">Build it</a>
      <a href="#parts">Parts</a>
    </div>
    <CanIBuild code={data.code} />
  </header>

  {#if data.scene}
    <section class="model bleed mt-6" aria-label="Course model">
      <CourseView data={data.scene} />
    </section>
    <section class="mt-10" id="build">
      <h2 class="text-2xl font-semibold">Build it step by step</h2>
      <div class="mt-3"><BuildSteps data={data.scene} /></div>
    </section>
    <section class="mt-10">
      <h2 class="text-xl font-semibold">Plan</h2>
      <div class="mt-3"><CoursePlan data={data.scene} /></div>
    </section>
  {/if}

  <section class="mt-10" id="parts">
    <h2 class="text-2xl font-semibold">Parts</h2>
    {#if data.sections.length === 0}
      <p>No pieces were counted for this course.</p>
    {:else}
      <div class="parts-grid">
        {#each data.sections as section (section.title)}
          <div class="parts-card">
            <h3>{section.title}</h3>
            <ul>
              {#each section.rows as row (row.label)}
                <li>
                  <span class="n">{row.count}</span>
                  <a href={`/pieces/${pieceSlug(row.label)}`}>{row.label}</a>
                </li>
              {/each}
            </ul>
          </div>
        {/each}
      </div>
    {/if}
    <p class="downloads">
      Download: <a href={`/api/course/${data.code}/bom?format=csv`}>CSV for GraviSheet</a> ·
      <a href={`/api/course/${data.code}/bom`}>JSON</a> ·
      <a href={`/api/course/${data.code}/dump`}>full dump</a> ·
      <a href={`/api/course/${data.code}/raw`}>raw file</a>
    </p>
  </section>
</article>

<style>
  .model :global(.course-view) {
    border-radius: 0;
  }
  .course-head {
    display: grid;
    gap: 0.5rem;
    margin-bottom: 1.25rem;
  }
  .kicker {
    margin: 0;
    color: var(--color-accent-strong);
    font: 600 0.85rem var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .code {
    letter-spacing: 0.16em;
  }
  h1 {
    margin: 0;
    font-size: clamp(2.2rem, 5vw, 3.6rem);
    line-height: 1;
  }
  .meta {
    margin: 0;
    color: var(--color-ink-soft);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin: 0.4rem 0;
  }
  .actions a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    padding: 0 1.1rem;
    border-radius: 999px;
    border: 1px solid var(--color-line);
    color: var(--color-ink);
    font: 600 0.95rem var(--font-display);
    letter-spacing: 0.02em;
    text-transform: uppercase;
    text-decoration: none;
  }
  .actions a.primary {
    background: var(--color-accent-strong);
    border-color: var(--color-accent-strong);
    color: #fff;
  }
  .parts-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(16rem, 1fr));
    gap: 1rem;
    margin-top: 0.75rem;
  }
  .parts-card {
    background: var(--color-card);
    border: 1px solid var(--color-line);
    border-radius: 0.9rem;
    padding: 0.9rem 1.1rem;
  }
  .parts-card h3 {
    margin: 0 0 0.5rem;
    font-size: 1.2rem;
  }
  .parts-card ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.25rem;
  }
  .n {
    display: inline-block;
    min-width: 2.6rem;
    font-weight: 600;
    color: var(--color-accent-strong);
  }
  .downloads {
    margin-top: 1rem;
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .downloads a {
    color: var(--color-ink);
  }
</style>
