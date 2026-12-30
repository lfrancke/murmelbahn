<script lang="ts">
  import { page } from '$app/state';
  import SearchField from '$lib/components/SearchField.svelte';
  import SetPicture from '$lib/components/SetPicture.svelte';
  import { localPath } from '$lib/i18n/links';
  import { t } from '$lib/i18n/messages';
  import { cardPicture, piecePicture } from '$lib/pictures';
  let { data } = $props();
  const lang = $derived(page.data.lang);
  const m = $derived(t(lang));
  const found = $derived(data.found);
  const total = $derived(found ? found.matching + found.pieces.length + found.sets.length : 0);
</script>

<header>
  <h1 class="page-title">{m.search.title}</h1>
  <div class="field">
    {#key data.q}<SearchField id="search" value={data.q} />{/key}
  </div>
  <p class="count" role="status">
    {found ? m.search.found(total, data.q) : m.search.ask}
  </p>
  {#if data.unavailable}<p class="error">{m.search.unavailable}</p>{/if}
</header>

{#if found && total === 0}
  {#if data.code}
    <p>
      <a class="pill primary" href={localPath(`/course/${data.code}`, lang)}>
        {m.search.asCode(data.code)}
      </a>
    </p>
  {/if}
  <p>{m.search.noneText}</p>
  <p class="lists">
    <a class="pill" href={localPath('/courses', lang)}>{m.nav.courses}</a>
    <a class="pill" href={localPath('/pieces', lang)}>{m.nav.pieces}</a>
    <a class="pill" href={localPath('/sets', lang)}>{m.nav.sets}</a>
  </p>
{:else if found}
  {#each found.order as kind (kind)}
    <section>
      <h2>{m.nav[kind]}</h2>
      <ul>
        {#if kind === 'courses'}
          {#each found.courses as c (c.code)}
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
                <span class="name link-name">{c.title || c.code}</span>
                <span class="meta">{c.code} · {m.common.pieces(c.pieces)}</span>
              </a>
            </li>
          {/each}
        {:else if kind === 'pieces'}
          {#each found.pieces as p (p.slug)}
            <li>
              <a class="link-card" href={localPath(`/pieces/${p.slug}`, lang)}>
                {#if p.kind}
                  <img
                    src={piecePicture(p.kind)}
                    alt=""
                    width="480"
                    height="300"
                    loading="lazy"
                    decoding="async"
                  />
                {:else}
                  <span class="blank"></span>
                {/if}
                <span class="name link-name">{p.name}</span>
              </a>
            </li>
          {/each}
        {:else}
          {#each found.sets as s (s.id)}
            <li>
              <a class="link-card" href={localPath(`/sets/${s.id}`, lang)}>
                <SetPicture id={s.id} kinds={s.pictures} />
                <span class="name link-name">{s.name}</span>
              </a>
            </li>
          {/each}
        {/if}
      </ul>
      {#if kind === 'courses' && found.matching > found.courses.length}
        <p>
          <a class="pill" href={localPath(`/courses?q=${encodeURIComponent(data.q)}`, lang)}>
            {m.search.allCourses(found.matching)}
          </a>
        </p>
      {/if}
    </section>
  {/each}
{/if}

<style>
  .field {
    max-width: 34rem;
    margin-top: 1.25rem;
  }
  .count {
    margin: 0.9rem 0 1.25rem;
    color: var(--color-ink-soft);
  }
  .error {
    color: #8a1f17;
  }
  .lists {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
  }
  section {
    margin-top: 1.75rem;
  }
  h2 {
    margin: 0 0 0.8rem;
    font-size: 1.4rem;
  }
  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr));
    gap: 1.25rem 1rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li a {
    --set-picture: 100%;
    display: grid;
    gap: 0.15rem;
  }
  img,
  .blank,
  li :global(.stage) {
    display: block;
    width: 100%;
    height: auto;
    aspect-ratio: 8 / 5;
    margin-bottom: 0.35rem;
    border-radius: var(--radius-control);
    background-color: var(--color-table);
    object-fit: cover;
  }
  .name {
    font-weight: 700;
    line-height: 1.25;
    overflow-wrap: anywhere;
  }
  .meta {
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  @media (max-width: 480px) {
    ul {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
