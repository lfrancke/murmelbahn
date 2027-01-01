<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { barePath, localPath } from '$lib/i18n/links';
  import type { Lang } from '$lib/i18n/lang';

  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));
  const path = $derived(barePath(page.url.pathname));
  const tabs = $derived([
    { href: '/build', sections: ['/build'], label: m.nav.build, icon: 'build' },
    { href: '/courses', sections: ['/course'], label: m.nav.courses, icon: 'course' },
    { href: '/sets', sections: ['/sets'], label: m.nav.sets, icon: 'box' },
    { href: '/pieces', sections: ['/pieces'], label: m.nav.pieces, icon: 'piece' }
  ]);
  const current = (href: string, sections: string[]) =>
    path === href ? 'page' : sections.some((s) => path.startsWith(s)) ? 'true' : undefined;
</script>

<nav class="tabs" aria-label={m.nav.tabs}>
  <ul>
    {#each tabs as tab (tab.href)}
      <li>
        <a href={localPath(tab.href, lang)} aria-current={current(tab.href, tab.sections)}>
          <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true">
            {#if tab.icon === 'course'}
              <path d="M5.5 5.5h7a4 4 0 0 1 0 8h-2a3.5 3.5 0 0 0 0 7h8" />
              <circle class="marble" cx="4.5" cy="5.5" r="2.5" />
            {:else if tab.icon === 'box'}
              <path d="M3.5 8.5h17v12h-17zM3.5 8.5l3-5h11l3 5M12 3.5v5" />
              <path class="marble" d="M9.5 12h5v3h-5z" />
            {:else if tab.icon === 'piece'}
              <path d="M12 3.5l7.5 4.25v8.5L12 20.5l-7.5-4.25v-8.5z" />
              <path class="marble" d="M4.5 12c4 0 4-4 7.5-4s3.5 4 7.5 4" />
            {:else}
              <path d="M12 9.5l7 4v5l-7 4-7-4v-5zM5 13.5l7 4 7-4M12 17.5v5" />
              <circle class="marble" cx="12" cy="4.5" r="2.5" />
            {/if}
          </svg>
          {tab.label}
        </a>
      </li>
    {/each}
  </ul>
</nav>

<style>
  .tabs {
    display: none;
  }
  @media screen and (max-width: 760px) {
    .tabs {
      display: block;
      border-block: 1px solid var(--color-line);
      background: var(--color-card);
    }
    ul {
      display: flex;
      margin: 0;
      padding: 0 env(safe-area-inset-right) 0 env(safe-area-inset-left);
      list-style: none;
    }
    li {
      flex: 1 1 0;
      min-width: 0;
    }
    a {
      display: grid;
      justify-items: center;
      align-content: center;
      gap: 0.15rem;
      min-height: 3.5rem;
      padding: 0.2rem 0.1rem 0.3rem;
      border-top: 3px solid transparent;
      color: var(--color-ink-soft);
      font-size: 0.8rem;
      font-weight: 550;
      line-height: 1.15;
      text-align: center;
      text-decoration: none;
      overflow-wrap: anywhere;
    }
    a:focus-visible {
      outline-offset: -3px;
    }
    a[aria-current] {
      border-top-color: var(--color-accent);
      color: var(--color-ink);
      font-weight: 750;
    }
    svg {
      fill: none;
      stroke: currentColor;
      stroke-width: 1.8;
      stroke-linejoin: round;
      stroke-linecap: round;
    }
    a[aria-current] .marble {
      stroke: var(--color-accent-strong);
      stroke-width: 2.6;
    }
  }
  /* On a very low screen (400 % zoom) a fixed bar would cover too much, so it
     stays in the page below the header. */
  @media screen and (max-width: 760px) and (min-height: 401px) {
    .tabs {
      position: fixed;
      z-index: 5;
      inset: auto 0 0;
      border-top: 1px solid var(--color-line);
      border-bottom: 0;
      padding-bottom: env(safe-area-inset-bottom);
    }
  }
</style>
