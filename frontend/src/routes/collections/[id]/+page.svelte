<script lang="ts">
  import { page } from '$app/state';
  import { localPath } from '$lib/i18n/links';
  import { t } from '$lib/i18n/messages';
  import { itemList, jsonLdScript } from '$lib/jsonld';
  import { cardPicture } from '$lib/pictures';
  let { data } = $props();
  const lang = $derived(page.data.lang);
  const m = $derived(t(lang));
  const jsonLd = $derived(
    itemList(
      page.data.origin,
      lang,
      data.seo.title,
      data.courses.map((c): [string, string] => [c.title, `/course/${c.code}`])
    )
  );
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- jsonLdScript sanitizes its input -->
<svelte:head>{@html jsonLdScript(jsonLd)}</svelte:head>

<p><a href={localPath('/collections', lang)}>← {m.collections.title}</a></p>
<h1 class="page-title">{data.name}</h1>
<p class="page-lead">{data.text}</p>
<p>
  <a href={localPath(`/courses?collection=${data.id}`, lang)}>{m.collections.filter}</a>
</p>
<ol>
  {#each data.courses as c (c.code)}
    <li>
      <a class="link-card" href={localPath(`/course/${c.code}`, lang)}>
        <img
          src={cardPicture(c.code)}
          alt=""
          width="480"
          height="300"
          loading="lazy"
          decoding="async"
        />
        <span class="link-name">{c.title}</span>
        {#if c.pieces !== null}<span class="n">{m.common.pieces(c.pieces)}</span>{/if}
      </a>
    </li>
  {/each}
</ol>

<style>
  ol {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(46%, 13rem), 1fr));
    gap: 1rem;
    margin: 1.5rem 0 0;
    padding: 0;
    list-style: none;
  }
  li {
    padding: 0.6rem;
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-card);
  }
  a.link-card {
    display: grid;
    gap: 0.1rem;
  }
  img {
    width: 100%;
    height: auto;
    margin-bottom: 0.3rem;
    border-radius: 9px;
  }
  .link-name {
    overflow-wrap: anywhere;
    font-weight: 700;
  }
  .n {
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
</style>
