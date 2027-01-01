<script lang="ts">
  import { piecePath } from '$lib/pieces';
  import { localPath } from '$lib/i18n/links';
  import { breadcrumbs, jsonLdScript } from '$lib/jsonld';
  import { page } from '$app/state';
  import CourseView from '$lib/components/CourseView.svelte';
  import CoursePlan from '$lib/components/CoursePlan.svelte';
  import BuildMode from '$lib/components/BuildMode.svelte';
  import BuildSteps from '$lib/components/BuildSteps.svelte';
  import Fold from '$lib/components/Fold.svelte';
  import FavouriteButton from '$lib/components/FavouriteButton.svelte';
  import CanIBuild from '$lib/components/CanIBuild.svelte';
  import { t } from '$lib/i18n/messages';
  import { elementSections } from '$lib/bom';
  import { fitScene, type Fit } from '$lib/fit';
  import { localPieceName } from '$lib/scene/names';
  let { data } = $props();
  const m = $derived(t(page.data.lang));
  let swapped = $state.raw<Fit | null>(null);
  let short = $state(0);
  // The version with swapped pieces belongs to the course it was made from.
  const own = $derived(swapped?.code === data.code ? swapped : null);
  const model = $derived(own ? fitScene(own) : data.scene);
  const sections = $derived(own ? elementSections(own.parts, page.data.lang) : data.sections);
  const pieceCount = $derived(
    sections.reduce(
      (sum: number, s: { rows: { count: number }[] }) =>
        sum + s.rows.reduce((a, r) => a + r.count, 0),
      0
    )
  );
  const jsonLd = $derived([
    {
      '@context': 'https://schema.org',
      '@type': 'CreativeWork',
      name: data.title,
      identifier: data.code,
      url: `${page.data.origin}${localPath(`/course/${data.code}`, page.data.lang)}`,
      image: `${page.data.origin}${data.seo.image}`,
      inLanguage: page.data.lang
    },
    breadcrumbs(page.data.origin, page.data.lang, [
      [t(page.data.lang).nav.courses, '/courses'],
      [data.title, `/course/${data.code}`]
    ])
  ]);
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
<svelte:head>{@html jsonLdScript(jsonLd)}</svelte:head>

<article>
  <header class="course-head">
    <div class="name">
      <h1>{data.title}</h1>
      <FavouriteButton code={data.code} title={data.title} wide />
    </div>
    <dl class="spec">
      <div>
        <dt>{m.course.code}</dt>
        <dd class="article-no">{data.code}</dd>
      </div>
      <div class="minor">
        <dt>{m.course.edition}</dt>
        <dd>{data.version}</dd>
      </div>
      {#if pieceCount > 0}
        <div>
          <dt>{m.course.pieces}</dt>
          <dd>{pieceCount}</dd>
        </div>
      {/if}
      {#if data.created}
        <div class="minor">
          <dt>{m.course.saved}</dt>
          <dd>{data.created}</dd>
        </div>
      {/if}
    </dl>
    <div class="actions">
      {#if model}
        {#key model}
          <BuildMode
            data={model}
            course={own ? `${data.code}-own` : data.code}
            title={data.title}
            primary
          />
        {/key}
        <noscript><a class="pill" href="#build">{m.course.buildIt}</a></noscript>
      {/if}
      <a
        class="pill"
        href={`https://gravitrax.link.ravensburger.com/code/${data.code}`}
        rel="noopener"
      >
        <span class="long">{m.course.openApp}</span><span class="short">
          {m.course.openAppShort}
        </span>
      </a>
      <a class="pill" href="#parts">{m.course.parts}</a>
      {#if data.scene && !own}
        <a class="pill print" href={localPath(`/course/${data.code}/print`, page.data.lang)}>
          {m.print.link}
        </a>
      {/if}
    </div>
    {#key data.code}<CanIBuild code={data.code} bind:shown={swapped} bind:short />{/key}
  </header>

  {#if model}
    {#if own}
      <p class="own">{m.fit.shown}</p>
    {/if}
    {#key model}
      <section class="model bleed mt-6" aria-label={m.course.model}>
        <CourseView data={model} />
      </section>
      {#if data.about && !own}<p class="about">{data.about}</p>{/if}
      {#if !own}
        {#if data.extras.note}<p class="about">{data.extras.note}</p>{/if}
        {#if data.extras.by || data.extras.video}
          <p class="extras">
            {#if data.extras.by}
              <span>
                {m.collections.by}
                {#if data.extras.by.link}
                  <a href={data.extras.by.link} rel="noopener">{data.extras.by.name}</a>
                {:else}{data.extras.by.name}{/if}
              </span>
            {/if}
            {#if data.extras.video}
              <a href={data.extras.video.url} rel="noopener">
                {m.collections.video[data.extras.video.host]}
              </a>
            {/if}
          </p>
        {/if}
        {#each data.collections as c (c.id)}
          <nav class="extras" aria-label={c.name}>
            <span>
              <a href={localPath(`/collections/${c.id}`, page.data.lang)}>{c.name}</a>,
              {m.collections.place(c.at, c.all)}
            </span>
            <span class="neighbours">
              {#if c.previous}
                <a href={localPath(`/course/${c.previous}`, page.data.lang)} rel="prev">
                  ← {m.collections.previous}
                </a>
              {/if}
              {#if c.next}
                <a href={localPath(`/course/${c.next}`, page.data.lang)} rel="next">
                  {m.collections.next} →
                </a>
              {/if}
            </span>
          </nav>
        {/each}
      {/if}
      <section class="part" id="build">
        <h2>{m.course.buildTitle}</h2>
        <BuildSteps
          data={model}
          print={own ? undefined : localPath(`/course/${data.code}/print`, page.data.lang)}
        />
      </section>
      <div class="part">
        <Fold id="plan" title={m.course.plan} note={m.course.planNote}>
          <CoursePlan data={model} />
        </Fold>
      </div>
    {/key}
  {/if}

  <div class="part">
    <Fold
      id="parts"
      title={m.course.parts}
      note={pieceCount > 0 ? m.course.partsNote(pieceCount, own ? 0 : short) : ''}
    >
      {#if sections.length === 0}
        <p>{m.course.noParts}</p>
      {:else}
        <div class="parts-grid">
          {#each sections as section (section.title)}
            <div class="parts-card">
              <h3>{section.title}</h3>
              <ul>
                {#each section.rows as row (row.label)}
                  <li>
                    <span class="n">{row.count}</span>
                    <a href={localPath(piecePath(row.label) ?? '/pieces', page.data.lang)}>
                      {localPieceName(row.label, page.data.lang)}
                    </a>
                  </li>
                {/each}
              </ul>
            </div>
          {/each}
        </div>
      {/if}
    </Fold>
    <p class="facts">
      {m.course.edition}
      {data.version}{#if data.created}<span>, {m.course.saved} {data.created}</span>{/if}
    </p>
    {#if !own}
      <p class="downloads">
        {m.course.download}:
        <a href={`/api/course/${data.code}/bom?format=csv`}>{m.course.csv}</a> ·
        <a href={`/api/course/${data.code}/bom`}>{m.course.json}</a> ·
        <a href={`/api/course/${data.code}/dump`}>{m.course.dump}</a> ·
        <a href={`/api/course/${data.code}/raw`}>{m.course.raw}</a>
      </p>
    {/if}
  </div>
</article>

<style>
  .extras {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem 1.4rem;
    margin: 0.8rem 0 0;
  }
  .neighbours {
    display: flex;
    gap: 1.4rem;
  }
  .about {
    max-width: 46rem;
    margin: 1.25rem 0 0;
    color: var(--color-ink-soft);
  }
  .course-head {
    display: grid;
    gap: 1rem;
    margin-bottom: 1.5rem;
    padding-top: 0.6rem;
  }
  .course-head > :global(*) {
    min-width: 0;
  }
  .name {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem 1rem;
  }
  h1 {
    flex: 1 1 0;
    min-width: 0;
    margin: 0;
    font-size: clamp(2.4rem, 5.5vw, 4.4rem);
    line-height: 0.98;
    overflow-wrap: anywhere;
  }
  .own {
    margin: 1.5rem 0 0.6rem;
    font-weight: 650;
  }
  .spec {
    display: flex;
    flex-wrap: wrap;
    margin: 0;
    border-block: 1px solid var(--color-line);
  }
  .spec div {
    padding: 0.55rem 1.5rem 0.6rem 0;
    margin-right: 1.5rem;
    border-right: 1px solid var(--color-line);
  }
  .spec div:last-child {
    border-right: 0;
  }
  .spec dt {
    font-size: 0.8rem;
    color: var(--color-ink-soft);
  }
  .spec dd {
    margin: 0;
    font-size: 1.15rem;
    font-weight: 650;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .short,
  .facts {
    display: none;
  }
  @media (max-width: 760px) {
    .course-head {
      gap: 0.6rem;
      margin-bottom: 0.75rem;
      padding-top: 0.6rem;
    }
    h1 {
      font-size: clamp(1.75rem, 8.5vw, 2.6rem);
      line-height: 1.02;
    }
    .spec {
      gap: 0 1rem;
      border-block: 0;
    }
    .spec div {
      display: flex;
      align-items: baseline;
      gap: 0.35rem;
      margin: 0;
      padding: 0;
      border: 0;
    }
    .spec dt {
      font-size: 0.85rem;
    }
    .spec dd {
      font-size: 0.95rem;
    }
    .spec .minor {
      display: none;
    }
    .actions .pill {
      padding-inline: 0.8rem;
    }
    .long {
      display: none;
    }
    .short {
      display: inline;
    }
    .facts {
      display: block;
      margin: 0.5rem 0 0;
      color: var(--color-ink-soft);
      font-size: 0.9rem;
    }
    /* Also linked with the downloads below. */
    .actions .print {
      display: none;
    }
    .model {
      margin-top: 0;
    }
    .part {
      margin-top: 1.75rem;
    }
    .part + .part:not(#build) {
      margin-top: 1rem;
    }
  }
  /* Three buttons in a row on small phones. */
  @media (max-width: 380px) {
    .actions .pill,
    .actions :global(.launch) {
      padding-inline: 0.55rem;
    }
  }
  @media (min-width: 761px) {
    .model {
      margin-inline: 0;
    }
    .model :global(.course-view) {
      border-radius: 18px;
    }
  }
  @media (max-width: 760px) {
    .model :global(.course-view) {
      border-radius: 0;
    }
  }
  .part {
    margin-top: clamp(2.5rem, 5vw, 4rem);
  }
  .part > h2,
  .part :global(section > h2) {
    margin: 0 0 1rem;
    padding-top: 0.8rem;
    border-top: 1px solid var(--color-line);
    font-size: clamp(1.6rem, 3vw, 2.2rem);
  }
  .parts-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(16rem, 1fr));
    gap: 0 2rem;
  }
  .parts-card {
    padding-top: 0.6rem;
    border-top: 1px solid var(--color-line);
  }
  .parts-card h3 {
    margin: 0 0 0.5rem;
    font-size: 1.1rem;
  }
  .parts-card ul {
    list-style: none;
    margin: 0 0 1.5rem;
    padding: 0;
  }
  .parts-card li {
    display: flex;
    align-items: baseline;
    padding: 0.3rem 0;
    border-bottom: 1px solid var(--color-line);
  }
  .n {
    display: inline-block;
    min-width: 3rem;
    font-weight: 750;
  }
  .n::after {
    content: '×';
    margin-left: 0.1em;
    font-weight: 400;
    color: var(--color-ink-soft);
  }
  .downloads {
    margin-top: 0.5rem;
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
</style>
