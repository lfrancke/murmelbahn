<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  import { localPieceName } from '$lib/scene/names';
  let { data } = $props();
  const m = $derived(t(page.data.lang));
  let filter = $state('');
  const name = (label: string) => localPieceName(label, page.data.lang);
  const shown = $derived(
    data.pieces.filter((p) => {
      const q = filter.trim().toLowerCase();
      return p.label.toLowerCase().includes(q) || name(p.label).toLowerCase().includes(q);
    })
  );
</script>

<header class="head">
  <h1 class="page-title">{m.pieces.title}</h1>
  <p class="page-lead">{m.pieces.lead(data.total)}</p>
  <label class="search">
    <span class="sr-only">{m.pieces.find}</span>
    <input type="search" placeholder={m.pieces.placeholder} bind:value={filter} />
  </label>
</header>

<ul class="register">
  {#each shown as p (p.slug)}
    <li>
      <a class="piece" href={localPath(`/pieces/${p.slug}`, page.data.lang)}>
        <span class="name">{name(p.label)}</span>
        <span class="n">{m.common.courses(p.courses)}</span>
      </a>
    </li>
  {:else}
    <li class="empty">{m.pieces.none(filter)}</li>
  {/each}
</ul>

<style>
  .search input {
    width: 100%;
    max-width: 32rem;
    margin-top: 1.5rem;
    min-height: 48px;
    padding: 0 0.25rem;
    border: 0;
    border-bottom: 3px solid var(--color-rule);
    border-radius: 0;
    background: transparent;
    color: var(--color-ink);
    font-size: 1.15rem;
  }
  .search input:focus-visible {
    outline: none;
    border-bottom-color: var(--color-accent);
  }
  .register {
    list-style: none;
    padding: 0.4rem 0 0;
    margin: 2rem 0 0;
    border-top: 2px solid var(--color-rule);
    columns: 17rem;
    column-gap: 2.5rem;
  }
  .register li {
    break-inside: avoid;
  }
  .piece {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
    min-height: 44px;
    padding: 0.55rem 0;
    border-bottom: 1px solid var(--color-line);
    color: var(--color-ink);
    text-decoration: none;
  }
  .piece .name {
    font-weight: 600;
  }
  .piece::after {
    content: '';
    order: 1;
    flex: 1;
    border-bottom: 1px dotted #a8a9a4;
    transform: translateY(-0.25em);
  }
  .piece .n {
    order: 2;
    color: var(--color-ink-soft);
    font-size: 0.9rem;
    white-space: nowrap;
  }
  .piece:hover .name {
    text-decoration: underline;
    text-decoration-thickness: 2px;
  }
  .empty {
    color: var(--color-ink-soft);
  }
</style>
