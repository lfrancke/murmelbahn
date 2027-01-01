<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { barePath, localPath } from '$lib/i18n/links';
  import SearchField from './SearchField.svelte';
  import { LANGS, type Lang } from '$lib/i18n/lang';
  const path = $derived(barePath(page.url.pathname));
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));
  const switchHref = (to: Lang, from = page.url.pathname + page.url.search) =>
    `/lang?set=${to}&to=${encodeURIComponent(localPath(from, to))}`;
  // The build step and the generator's suggestion change the address without
  // a navigation, so the link takes the address at the time of the click.
  function refresh(e: MouseEvent, to: Lang) {
    const { pathname, search, hash } = window.location;
    (e.currentTarget as HTMLAnchorElement).href = switchHref(to, pathname + search + hash);
  }
  // On phones the search opens as a popover, which needs no JavaScript.
  let search: HTMLDivElement;
  $effect(() => {
    void page.url;
    if ('hidePopover' in search && search.matches(':popover-open')) search.hidePopover();
  });
  const links = $derived([
    { href: '/build', sections: ['/build'], label: m.nav.build },
    { href: '/courses', sections: ['/course'], label: m.nav.courses },
    { href: '/sets', sections: ['/sets'], label: m.nav.sets },
    { href: '/pieces', sections: ['/pieces'], label: m.nav.pieces }
  ]);
  const current = (href: string, sections: string[]) =>
    path === href ? 'page' : sections.some((s) => path.startsWith(s)) ? 'true' : undefined;
</script>

<header>
  <nav class="wrap" aria-label={m.nav.primary}>
    <a href={localPath('/', page.data.lang)} class="brand">
      <span class="marble" aria-hidden="true"></span>Murmelbahn
    </a>
    <button
      type="button"
      class="search-toggle"
      popovertarget="site-search"
      aria-label={m.nav.search}
    >
      <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true">
        <circle cx="10.5" cy="10.5" r="6.5" /><path d="M15.5 15.5l5 5" />
      </svg>
    </button>
    <div
      id="site-search"
      popover
      bind:this={search}
      ontoggle={(e) => {
        if (e.newState === 'open') search.querySelector('input')?.focus();
      }}
    >
      <SearchField id="site-search-field" />
    </div>
    <ul id="primary-links">
      {#each links as link (link.href)}
        <li class="main">
          <a href={localPath(link.href, lang)} aria-current={current(link.href, link.sections)}>
            {link.label}
          </a>
        </li>
      {/each}
      <li class="langs">
        <span role="group" aria-label={m.nav.language}>
          {#each LANGS as l (l)}
            <a
              href={switchHref(l)}
              onclick={(e) => refresh(e, l)}
              hreflang={l}
              lang={l}
              data-sveltekit-reload
              data-sveltekit-preload-data="off"
              aria-current={l === lang ? 'true' : undefined}
            >
              {l.toUpperCase()}
            </a>
          {/each}
        </span>
      </li>
    </ul>
  </nav>
</header>

<style>
  header {
    background: var(--color-paper);
  }
  nav {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem 2rem;
    min-height: 4.5rem;
  }
  .brand {
    display: inline-flex;
    align-items: center;
    gap: 0.6rem;
    font: 850 1.65rem var(--font-display);
    letter-spacing: -0.02em;
    color: var(--color-ink);
    text-decoration: none;
  }
  .marble {
    width: 1.05rem;
    height: 1.05rem;
    border-radius: 50%;
    background: radial-gradient(circle at 35% 30%, #ffc4a6, var(--color-accent) 50%, #a8380f);
  }
  #site-search {
    display: block;
    position: static;
    flex: 0 1 21rem;
    width: auto;
    height: auto;
    overflow: visible;
    margin: 0;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
  }
  ul {
    display: flex;
    gap: 0 1.6rem;
    margin: 0 0 0 auto;
    padding: 0;
    list-style: none;
  }
  ul a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    border-bottom: 3px solid var(--color-line);
    padding-top: 3px;
    color: var(--color-ink);
    font-size: 1.05rem;
    font-weight: 600;
    text-decoration: none;
  }
  ul a:hover {
    border-bottom-color: var(--color-control);
  }
  .main a[aria-current] {
    border-bottom-color: var(--color-accent);
    font-weight: 750;
  }
  .langs {
    margin-left: 0.4rem;
    padding-left: 1.2rem;
    border-left: 1px solid var(--color-line);
  }
  .langs span {
    display: flex;
    gap: 0.6rem;
  }
  .langs a {
    justify-content: center;
    min-width: 24px;
    font-size: 0.9rem;
    color: var(--color-ink-soft);
  }
  .langs a[aria-current='true'] {
    color: var(--color-ink);
    font-weight: 750;
    border-bottom-color: var(--color-ink);
  }
  .search-toggle {
    display: none;
  }
  @media (max-width: 760px) {
    nav {
      min-height: 3.5rem;
      column-gap: 0.5rem;
    }
    .brand {
      font-size: clamp(1.25rem, 6.2vw, 1.5rem);
      min-height: 44px;
    }
    /* The tab bar has the main pages. */
    .main {
      display: none;
    }
    ul {
      margin: 0;
    }
    .langs {
      margin: 0;
      padding: 0;
      border: 0;
    }
    .langs span {
      gap: 0.1rem;
    }
    .langs a {
      min-width: 36px;
      font-size: 0.95rem;
    }
    #site-search {
      order: 1;
      flex: 1 0 100%;
      margin-bottom: 0.6rem;
    }
  }
  @supports selector(:popover-open) {
    @media (max-width: 760px) {
      .search-toggle {
        display: grid;
        place-items: center;
        width: 44px;
        height: 44px;
        margin-left: auto;
        border: 1.5px solid var(--color-control);
        border-radius: var(--radius-control);
        background: var(--color-card);
        color: var(--color-ink);
        cursor: pointer;
      }
      .search-toggle svg {
        fill: none;
        stroke: currentColor;
        stroke-width: 2.2;
        stroke-linecap: round;
      }
      #site-search {
        position: absolute;
        inset: 3.5rem 0 auto;
        margin: 0;
        padding: 0.4rem max(1rem, 4vw, env(safe-area-inset-right)) 0.9rem
          max(1rem, 4vw, env(safe-area-inset-left));
        border-bottom: 1px solid var(--color-line);
        background: var(--color-paper);
        box-shadow: var(--shadow-card);
      }
      #site-search:not(:popover-open) {
        display: none;
      }
    }
  }
</style>
