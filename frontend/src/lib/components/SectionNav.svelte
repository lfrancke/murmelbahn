<!-- Switches between the lists that share the menu entry for boxes and pieces. -->
<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { barePath, localPath } from '$lib/i18n/links';
  const m = $derived(t(page.data.lang).nav);
  const path = $derived(barePath(page.url.pathname).replace(/\/$/, ''));
</script>

<nav aria-label={m.boxes}>
  {#each [['/sets', m.sets], ['/pieces', m.pieces], ['/sets/table', m.table], ['/sets/compare', m.compare]] as [href, label] (href)}
    <a href={localPath(href, page.data.lang)} aria-current={path === href ? 'page' : undefined}>
      {label}
    </a>
  {/each}
</nav>

<style>
  nav {
    display: flex;
    gap: 0.3rem;
    width: fit-content;
    margin-bottom: 1.25rem;
    padding: 0.25rem;
    border-radius: var(--radius-card);
    background: #e3eff0;
  }
  a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    padding: 0 1rem;
    border-radius: var(--radius-control);
    color: var(--color-ink);
    font-weight: 600;
    text-decoration-color: var(--color-control);
  }
  a[aria-current] {
    background: var(--color-card);
    box-shadow: var(--shadow-card);
    font-weight: 800;
    text-decoration-color: var(--color-accent);
    text-decoration-thickness: 3px;
  }
  @media (max-width: 760px) {
    nav {
      margin-bottom: 0.5rem;
    }
    a {
      padding: 0 0.8rem;
    }
  }
  @media (max-width: 420px) {
    nav {
      gap: 0;
      width: auto;
    }
    a {
      flex: 1 1 auto;
      justify-content: center;
      padding: 0 0.3rem;
      font-size: 0.95rem;
    }
  }
</style>
