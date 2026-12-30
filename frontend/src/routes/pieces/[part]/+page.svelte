<script lang="ts">
  import { breadcrumbs, jsonLdScript, webPage } from '$lib/jsonld';
  import { page } from '$app/state';
  import CourseView from '$lib/components/CourseView.svelte';
  import {
    checkCourse,
    loadInventory,
    totalParts,
    type CourseIndex,
    type Parts
  } from '$lib/inventory';
  import { coursesWithPart } from '$lib/pieces';
  import { cardPicture, piecePicture } from '$lib/pictures';
  import { localPath } from '$lib/i18n/links';
  import { t } from '$lib/i18n/messages';

  let { data } = $props();
  const lang = $derived(page.data.lang);
  const m = $derived(t(lang));

  let chosen = $state(0);
  const variant = $derived(data.variants[Math.min(chosen, data.variants.length - 1)] ?? null);
  const FEW_BOXES = 8;
  let allBoxes = $state(false);
  const boxes = $derived(allBoxes ? data.boxes : data.boxes.slice(0, FEW_BOXES));

  /** How many the visitor owns, or null without counted boxes. */
  let owned = $state<number | null>(null);
  let buildable = $state<{ code: string; title: string; pieces: number; times: number }[]>([]);

  // Runs again when the visitor goes from one piece to another.
  $effect(() => {
    const part = data.part;
    chosen = 0;
    allBoxes = false;
    owned = null;
    buildable = [];
    const inv = loadInventory();
    if (Object.keys(inv.sets).length === 0 && Object.keys(inv.corrections).length === 0) return;
    let current = true;
    Promise.all([
      fetch('/api/set/list').then((r) => r.json() as Promise<Record<string, { content: Parts }>>),
      fetch('/api/courses/index').then((r) => r.json() as Promise<CourseIndex>)
    ])
      .then(([sets, index]) => {
        if (!current) return;
        const contents = Object.fromEntries(Object.entries(sets).map(([id, s]) => [id, s.content]));
        const have = totalParts(inv, contents);
        owned = have[part] ?? 0;
        buildable = coursesWithPart(index.courses, part)
          .filter((c) => checkCourse(have, c).missingTotal === 0)
          .slice(0, 6)
          .map((c) => ({
            code: c.code,
            title: c.title,
            pieces: c.pieces,
            times: c.parts[part]
          }));
      })
      // Without an answer the page stays as it is for everyone.
      .catch(() => {});
    return () => (current = false);
  });

  const mine = $derived(new Set(buildable.map((c) => c.code)));
  const courses = $derived([...buildable, ...data.courses.filter((c) => !mine.has(c.code))]);

  const jsonLd = $derived([
    webPage(page.data.origin, lang, `/pieces/${data.slug}`, data.seo.title, {
      '@type': 'Thing',
      name: `GraviTrax ${data.name}`,
      ...(data.text ? { description: data.text } : {})
    }),
    breadcrumbs(page.data.origin, lang, [
      [m.pieces.title, '/pieces'],
      [data.name, `/pieces/${data.slug}`]
    ])
  ]);
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
<svelte:head>{@html jsonLdScript(jsonLd)}</svelte:head>

<p class="back"><a href={localPath('/pieces', lang)}>← {m.pieces.title}</a></p>
<header class="head">
  <div>
    <h1 class="page-title">{data.name}</h1>
    {#if data.text}<p class="page-lead">{data.text}</p>{/if}
    {#if owned !== null}<p class="owned">{m.pieces.have(owned)}</p>{/if}
  </div>
  {#if variant}
    <img
      class="portrait"
      src={piecePicture(variant.kind)}
      alt={m.pieces.picture(variant.name ? `${data.name}, ${variant.name}` : data.name)}
      width="480"
      height="360"
    />
  {/if}
</header>

{#if data.variants.length > 1}
  <div class="variants" role="group" aria-label={m.pieces.variants}>
    {#each data.variants as v, i (v.kind)}
      <button type="button" class="pill" aria-pressed={i === chosen} onclick={() => (chosen = i)}>
        {v.name}
      </button>
    {/each}
  </div>
{/if}

{#if variant?.demo}
  <section class="part">
    <h2>{m.pieces.demo}</h2>
    {#key variant.kind}
      <CourseView data={{ ...variant.demo, title: data.name }} demo />
    {/key}
    <p class="note">
      {m.pieces.demoNote}
      {#if variant.demo.scene.tiles[0]?.kind === variant.kind}{m.pieces.demoRing}{/if}
    </p>
  </section>
{:else if data.unknown}
  <p class="note">{m.pieces.unknown}</p>
{/if}

<section class="part">
  <h2>{m.pieces.boxes}</h2>
  {#if data.boxes.length}
    <ul class="boxes">
      {#each boxes as b (b.id)}
        <li>
          <a href={localPath(`/sets/${b.id}`, lang)}>{b.name}</a>
          <span class="n">{m.pieces.times(b.count)}</span>
        </li>
      {/each}
    </ul>
    {#if data.boxes.length > FEW_BOXES && !allBoxes}
      <button type="button" class="pill" onclick={() => (allBoxes = true)}>
        {m.pieces.allBoxes(data.boxes.length)}
      </button>
    {/if}
  {:else}
    <p class="note">{m.pieces.noBox}</p>
  {/if}
</section>

<section class="part">
  <h2>{m.pieces.courses}</h2>
  {#if courses.length}
    <ul class="cards">
      {#each courses as c (c.code)}
        <li>
          <a href={localPath(`/course/${c.code}`, lang)}>
            <img
              src={cardPicture(c.code)}
              alt=""
              width="480"
              height="300"
              loading="lazy"
              decoding="async"
            />
            <span class="title">{c.title || c.code}</span>
          </a>
          <span class="meta">
            {m.common.pieces(c.pieces)} · {m.pieces.times(c.times)}
            {data.name}
          </span>
          {#if mine.has(c.code)}<span class="mine">{m.pieces.buildable}</span>{/if}
        </li>
      {/each}
    </ul>
    {#if data.count > data.courses.length}
      <a class="pill" href={localPath(`/courses?piece=${data.filter}`, lang)}>
        {m.pieces.allCourses(data.count)}
      </a>
    {/if}
  {:else}
    <p class="note">{m.pieces.noCourse}</p>
  {/if}
</section>

<style>
  .back {
    margin: 0 0 0.6rem;
    font-size: 0.95rem;
  }
  .back a {
    color: var(--color-ink);
  }
  .head {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 20rem);
    gap: 1.5rem clamp(1.5rem, 4vw, 4rem);
    align-items: start;
  }
  .portrait {
    display: block;
    width: 100%;
    height: auto;
    border-radius: var(--radius-control);
    background: var(--color-table);
  }
  .owned {
    margin: 1rem 0 0;
    font-weight: 650;
  }
  .variants {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    margin-top: 1.5rem;
  }
  .part {
    margin-top: clamp(2rem, 4vw, 3rem);
    padding-top: 0.7rem;
    border-top: 1px solid var(--color-line);
  }
  h2 {
    margin: 0 0 1rem;
    font-size: 1.6rem;
  }
  .note {
    margin: 0.75rem 0 0;
    color: var(--color-ink-soft);
  }
  .boxes {
    list-style: none;
    margin: 0 0 1.25rem;
    padding: 0;
    columns: 20rem;
    column-gap: 2.5rem;
  }
  .boxes li {
    break-inside: avoid;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    min-height: 44px;
    border-bottom: 1px solid var(--color-line);
  }
  .boxes a,
  .cards a {
    color: var(--color-ink);
  }
  .cards {
    list-style: none;
    margin: 0 0 1.5rem;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr));
    gap: 1.75rem 1.25rem;
  }
  .cards li {
    display: grid;
    align-content: start;
    gap: 0.15rem;
    min-width: 0;
  }
  .cards img {
    display: block;
    width: 100%;
    height: auto;
    aspect-ratio: 8 / 5;
    margin-bottom: 0.4rem;
    border-radius: var(--radius-control);
    background: var(--color-table);
  }
  .title {
    font-weight: 650;
    overflow-wrap: anywhere;
  }
  .meta {
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .mine {
    font-size: 0.9rem;
    font-weight: 650;
  }
  @media (max-width: 700px) {
    .head {
      grid-template-columns: minmax(0, 1fr);
    }
    .cards {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 1.25rem 0.9rem;
    }
  }
</style>
