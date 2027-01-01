<script lang="ts">
  import { page } from '$app/state';
  import { COLLECTIONS } from '$lib/collections';
  import type { Lang } from '$lib/i18n/lang';
  import { localPath } from '$lib/i18n/links';
  import { t } from '$lib/i18n/messages';
  import { cardPicture } from '$lib/pictures';
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));
</script>

<h1 class="page-title">{m.collections.title}</h1>
<p class="page-lead">{m.collections.lead}</p>
<ul>
  {#each COLLECTIONS as c (c.id)}
    <li>
      <a class="link-card" href={localPath(`/collections/${c.id}`, lang)}>
        <img src={cardPicture(c.courses[0])} alt="" width="480" height="300" decoding="async" />
        <span class="link-name">{c.name[lang]}</span>
        <span>{m.common.courses(c.courses.length)}</span>
      </a>
      <p>{c.text[lang]}</p>
    </li>
  {/each}
</ul>

<style>
  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 18rem), 1fr));
    gap: 1.25rem;
    margin: 2rem 0 0;
    padding: 0;
    list-style: none;
  }
  li {
    padding: 0.8rem;
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-card);
  }
  a {
    display: grid;
    gap: 0.2rem;
  }
  img {
    width: 100%;
    height: auto;
    margin-bottom: 0.4rem;
    border-radius: 9px;
  }
  .link-name {
    font-size: 1.15rem;
    font-weight: 700;
  }
  p:not(.page-lead) {
    margin: 0.5rem 0 0;
    color: var(--color-ink-soft);
    font-size: 0.95rem;
  }
</style>
