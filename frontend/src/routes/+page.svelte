<script lang="ts">
  import { jsonLdScript } from '$lib/jsonld';
  import { SITE_NAME, PUBLISHER } from '$lib/seo';
  import { page } from '$app/state';
  import CourseView from '$lib/components/CourseView.svelte';
  import { t } from '$lib/i18n/messages';
  let { data } = $props();
  const m = $derived(t(page.data.lang));
  const origin = $derived(page.data.origin as string | undefined);
  const websiteJsonLd = $derived({
    '@context': 'https://schema.org',
    '@type': 'WebSite',
    name: SITE_NAME,
    description: m.site.defaultDescription,
    url: origin
  });
  const orgJsonLd = $derived({
    '@context': 'https://schema.org',
    '@type': 'Organization',
    name: PUBLISHER.name,
    url: PUBLISHER.url
  });
</script>

<svelte:head>
  <!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
  {@html jsonLdScript(websiteJsonLd)}
  <!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
  {@html jsonLdScript(orgJsonLd)}
</svelte:head>

<section class="home-hero">
  <div class="pitch">
    <p class="kicker">{m.home.kicker}</p>
    <h1>{m.home.title}</h1>
    <p class="lead">{m.home.lead}</p>
    <form action="/lookup" method="get" role="search" class="lookup">
      <label for="code" class="sr-only">{m.home.codeLabel}</label>
      <input
        id="code"
        name="code"
        placeholder={m.home.codePlaceholder}
        maxlength="12"
        autocapitalize="characters"
        autocomplete="off"
        spellcheck="false"
      />
      <button type="submit">{m.home.show}</button>
    </form>
    {#if data.courseCount}
      <p class="count"><strong>{data.courseCount}</strong> {m.home.saved}</p>
    {/if}
  </div>
  {#if data.scene}
    <div class="stage">
      <CourseView data={data.scene} hero />
      <p class="caption">
        <a href={`/course/${data.scene.code}`}>{data.scene.title || data.scene.code}</a>,
        {m.home.caption}
      </p>
    </div>
  {/if}
</section>

<section class="paths" aria-label={m.home.pathsLabel}>
  <a href="/build" class="path">
    <span class="path-number">1</span>
    <h2>{m.home.path1Title}</h2>
    <p>{m.home.path1Text}</p>
  </a>
  <a href={data.scene ? `/course/${data.scene.code}#build` : '/build'} class="path">
    <span class="path-number">2</span>
    <h2>{m.home.path2Title}</h2>
    <p>{m.home.path2Text}</p>
  </a>
  <a href="/courses" class="path">
    <span class="path-number">3</span>
    <h2>{m.home.path3Title}</h2>
    <p>{m.home.path3Text}</p>
  </a>
</section>

<style>
  .home-hero {
    display: grid;
    grid-template-columns: minmax(0, 0.9fr) minmax(0, 1.4fr);
    gap: 1rem;
    align-items: center;
    margin: -2rem calc(50% - 50vw) 0;
    padding: 1rem max(clamp(1rem, 4vw, 3rem), calc(50vw - 44rem)) 0;
  }
  .kicker {
    margin: 0;
    color: var(--color-accent-strong);
    font: 600 0.85rem var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  h1 {
    margin: 0.4rem 0 0.75rem;
    font-size: clamp(2.6rem, 6vw, 4.6rem);
    line-height: 0.95;
  }
  .lead {
    color: var(--color-ink-soft);
    font-size: 1.1rem;
    max-width: 32rem;
  }
  .lookup {
    display: flex;
    gap: 0.5rem;
    margin-top: 1.5rem;
    max-width: 30rem;
  }
  .lookup input {
    flex: 1;
    min-width: 0;
    min-height: 52px;
    padding: 0 1.1rem;
    border-radius: 999px;
    border: 2px solid var(--color-line);
    background: var(--color-card);
    border: 1px solid var(--color-line);
    color: var(--color-ink);
    font: 600 1.3rem var(--font-display);
    letter-spacing: 0.18em;
    text-transform: uppercase;
  }
  .lookup input::placeholder {
    letter-spacing: 0.04em;
    text-transform: none;
    color: var(--color-line);
  }
  .lookup button {
    min-height: 52px;
    padding: 0 1.3rem;
    border-radius: 999px;
    border: 0;
    background: var(--color-accent-strong);
    color: #fff;
    font: 700 1.05rem var(--font-display);
    letter-spacing: 0.03em;
    text-transform: uppercase;
    cursor: pointer;
  }
  .count {
    margin-top: 1.25rem;
    color: var(--color-ink-soft);
  }
  .count strong {
    color: var(--color-accent);
    font: 700 1.6rem var(--font-display);
    margin-right: 0.25rem;
  }
  .stage {
    min-width: 0;
  }
  .caption {
    margin: 0;
    text-align: right;
    font-size: 0.85rem;
    color: var(--color-ink-soft);
  }
  .caption a {
    color: var(--color-ink);
  }
  .paths {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 1rem;
    margin-top: 2rem;
  }
  .path {
    display: block;
    padding: 1.1rem 1.2rem;
    border-radius: 0.9rem;
    background: var(--color-card);
    border: 1px solid var(--color-line);
    color: var(--color-ink);
    text-decoration: none;
  }
  .path:hover {
    background: var(--color-paper);
  }
  .path-number {
    display: inline-grid;
    place-items: center;
    width: 2rem;
    height: 2rem;
    border-radius: 50%;
    background: var(--color-brass);
    color: #1c1f22;
    font: 700 1.1rem var(--font-display);
  }
  .path h2 {
    margin: 0.6rem 0 0.3rem;
    font-size: 1.45rem;
  }
  .path p {
    margin: 0;
    color: var(--color-ink-soft);
  }
  @media (max-width: 860px) {
    .home-hero {
      grid-template-columns: 1fr;
      margin: 0;
      padding: 0;
    }
    .paths {
      grid-template-columns: 1fr;
    }
  }
</style>
