<script lang="ts">
  import { onMount } from 'svelte';
  import { loadInventory } from '$lib/inventory';
  import { jsonLdScript } from '$lib/jsonld';
  import { SITE_NAME, PUBLISHER } from '$lib/seo';
  import { page } from '$app/state';
  import CourseView from '$lib/components/CourseView.svelte';
  import SetPicture from '$lib/components/SetPicture.svelte';
  import { cardPicture } from '$lib/pictures';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  let { data } = $props();
  const m = $derived(t(page.data.lang));
  let counted = $state(false);
  onMount(() => {
    const inv = loadInventory();
    counted = Object.keys(inv.sets).length + Object.keys(inv.corrections).length > 0;
  });
  const origin = $derived(page.data.origin as string | undefined);
  const websiteJsonLd = $derived({
    '@context': 'https://schema.org',
    '@type': 'WebSite',
    name: SITE_NAME,
    description: m.site.defaultDescription,
    url: `${origin}${localPath('/', page.data.lang)}`,
    inLanguage: page.data.lang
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
    <h1>{m.home.title}</h1>
    <p class="lead">{m.home.lead(data.courseCount)}</p>
    <a class="boxes" href={localPath('/build', page.data.lang)}>
      {#if data.starters.length}
        <span class="box-pictures">
          {#each data.starters as s (s.id)}<SetPicture {...s} />{/each}
        </span>
      {/if}
      <span class="pill primary">{counted ? m.home.continue : m.home.choose}</span>
    </a>
  </div>
  <div class="known-code">
    <form action="/lookup" method="get" class="lookup">
      <input type="hidden" name="lang" value={page.data.lang} />
      <label for="code">{m.home.codeLabel}</label>
      <div class="field">
        <input
          id="code"
          name="code"
          placeholder="W9M3TKXB26"
          maxlength="12"
          autocapitalize="characters"
          autocomplete="off"
          spellcheck="false"
        />
        <button type="submit" class="pill">{m.home.show}</button>
      </div>
    </form>
    {#if data.courseCount}
      <p class="count">
        <a href={localPath('/courses', page.data.lang)}>{m.home.savedLink(data.courseCount)}</a>
      </p>
    {/if}
  </div>
  {#if data.scene}
    <figure class="stage">
      <CourseView data={data.scene} hero />
      <figcaption>
        <a href={localPath(`/course/${data.scene.code}`, page.data.lang)}>
          {data.scene.title || data.scene.code}
        </a>
        <span class="article-no">{data.scene.code}</span>
        <span class="note">{m.home.caption}</span>
      </figcaption>
    </figure>
  {/if}
</section>

{#if data.good.length}
  <section class="good">
    <h2>{m.home.good}</h2>
    <p>{m.home.goodText}</p>
    <ul>
      {#each data.good as c (c.code)}
        <li>
          <a class="link-card" href={localPath(`/course/${c.code}`, page.data.lang)}>
            <img
              src={cardPicture(c.code)}
              alt=""
              width="480"
              height="300"
              loading="lazy"
              decoding="async"
            />
            <span class="what link-name">{c.title}</span>
            <span class="why">
              {m.common.pieces(c.pieces)}{c.plates ? ` · ${m.common.plates(c.plates)}` : ''}
            </span>
          </a>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<nav class="toc" aria-label={m.home.pathsLabel}>
  <h2>{m.home.pathsLabel}</h2>
  <ol>
    <li>
      <a
        class="link-card"
        href={localPath(data.scene ? `/course/${data.scene.code}#build` : '/build', page.data.lang)}
      >
        <span class="what link-name">{m.home.path2Title}</span>
        <span class="why">{m.home.path2Text}</span>
        <span class="where">{data.scene?.title || m.nav.courses}</span>
      </a>
    </li>
    <li>
      <a class="link-card" href={localPath('/build#next', page.data.lang)}>
        <span class="what link-name">{m.home.path3Title}</span>
        <span class="why">{m.home.path3Text}</span>
        <span class="where">{m.build.nextBox}</span>
      </a>
    </li>
    <li>
      <a class="link-card" href={localPath('/pieces', page.data.lang)}>
        <span class="what link-name">{m.home.path4Title}</span>
        <span class="why">{m.home.path4Text}</span>
        <span class="where">{m.nav.pieces}</span>
      </a>
    </li>
  </ol>
</nav>

<style>
  .home-hero {
    display: grid;
    grid-template-columns: minmax(0, 0.85fr) minmax(0, 1.25fr);
    grid-template-rows: auto 1fr;
    gap: 1.75rem clamp(1.5rem, 4vw, 4rem);
    align-items: start;
    padding-top: 0.6rem;
  }
  h1 {
    margin: 0;
    font-size: clamp(2.5rem, 4.3vw, 4.1rem);
    line-height: 0.95;
    letter-spacing: -0.03em;
  }
  .lead {
    margin: 1.25rem 0 0;
    color: var(--color-ink-soft);
    font-size: 1.15rem;
    line-height: 1.5;
    max-width: 34rem;
  }
  .lookup,
  .boxes {
    max-width: 32rem;
  }
  .lookup label {
    display: block;
    font-weight: 650;
    font-size: 0.95rem;
    margin-bottom: 0.4rem;
  }
  .field {
    display: flex;
    align-items: center;
    padding: 5px 5px 5px 0.8rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-card);
    background: var(--color-card);
  }
  .lookup input {
    flex: 1;
    min-width: 0;
    min-height: 48px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--color-ink);
    font: 600 clamp(1.25rem, 4.2vw, 1.7rem) var(--font-display);
    letter-spacing: 0.1em;
    text-transform: uppercase;
    font-variant-numeric: slashed-zero;
  }
  .lookup input::placeholder {
    color: var(--color-ink-soft);
    opacity: 0.85;
  }
  .lookup input:focus-visible {
    outline: none;
  }
  .field:focus-within {
    border-color: var(--color-accent-strong);
    box-shadow: 0 0 0 2px var(--color-accent-strong);
  }
  .lookup button {
    align-self: center;
    min-height: 48px;
  }
  .count {
    margin: 1.25rem 0 0;
    font-size: 1rem;
  }
  .stage {
    grid-column: 2;
    grid-row: 1 / span 2;
    min-width: 0;
    margin: 0;
  }
  .stage :global(.course-view) {
    border-radius: 18px;
  }
  figcaption {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.2rem 0.8rem;
    margin-top: 0.6rem;
    font-size: 0.9rem;
    color: var(--color-ink-soft);
  }
  figcaption a {
    font-weight: 700;
  }
  figcaption .note {
    flex-basis: 100%;
  }
  .boxes {
    display: grid;
    gap: 0.9rem;
    margin-top: 1.5rem;
    padding: 1.1rem 1.2rem 1.25rem;
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-card);
    color: var(--color-ink);
    text-decoration: none;
  }
  .box-pictures {
    --set-picture: 100%;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0.6rem;
    width: 100%;
  }
  .boxes .pill {
    min-height: 52px;
    font-size: 1.1rem;
  }
  .boxes:hover .pill {
    background: #f06f3f;
  }
  .good {
    margin-top: clamp(2.5rem, 5vw, 4rem);
  }
  .good h2 {
    margin: 0;
    font-size: 1.5rem;
  }
  .good p {
    margin: 0.3rem 0 1rem;
    color: var(--color-ink-soft);
  }
  .good ul {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 1.25rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .good a {
    display: grid;
    align-content: start;
    height: 100%;
    padding: 0.7rem 0.7rem 0.9rem;
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-card);
  }
  .good img {
    display: block;
    width: 100%;
    height: auto;
    aspect-ratio: 8 / 5;
    margin-bottom: 0.6rem;
    border-radius: 9px;
    background: var(--color-table);
  }
  .good .what {
    font-size: 1.15rem;
    overflow-wrap: anywhere;
  }
  .toc {
    margin-top: clamp(3rem, 6vw, 5rem);
    padding-top: 0.9rem;
    border-top: 1px solid var(--color-line);
  }
  .toc h2 {
    margin: 0 0 0.5rem;
    font-size: 1.5rem;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    counter-reset: entry;
  }
  ol a {
    display: grid;
    grid-template-columns: 17rem minmax(0, 1fr) 13rem;
    gap: 0.25rem 2rem;
    align-items: baseline;
    padding: 1.1rem 0;
    border-bottom: 1px solid var(--color-line);
  }
  .what {
    font: 750 1.35rem var(--font-display);
    letter-spacing: -0.01em;
  }
  .why {
    color: var(--color-ink-soft);
    max-width: 40rem;
  }
  .where {
    font-weight: 650;
    text-align: right;
  }
  .where::after {
    content: ' →';
    color: var(--color-accent-strong);
  }
  @media (max-width: 760px) {
    .home-hero {
      gap: 1.25rem;
      padding-top: 0.6rem;
    }
    h1 {
      font-size: clamp(1.9rem, 9vw, 2.6rem);
    }
    .lead {
      margin-top: 0.75rem;
      font-size: 1.05rem;
      line-height: 1.45;
    }
    .boxes {
      margin-top: 1rem;
    }
    .count {
      margin-top: 0.4rem;
    }
    .count a {
      display: inline-flex;
      align-items: center;
      min-height: 44px;
    }
  }
  @media (max-width: 359px) {
    .lookup input {
      font-size: 1.05rem;
      letter-spacing: 0.03em;
    }
    .lookup .pill {
      padding-inline: 0.7rem;
    }
  }
  @media (max-width: 900px) {
    .home-hero {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: none;
    }
    .stage {
      grid-column: 1;
      grid-row: auto;
    }
    .good ul {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 0.8rem;
    }
    .good a {
      padding: 0.5rem 0.5rem 0.7rem;
    }
    ol a {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    ol .why {
      grid-column: 1 / -1;
      grid-row: 2;
    }
  }
</style>
