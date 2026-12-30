<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { barePath, localPath } from '$lib/i18n/links';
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
  // On phones the links that the tab bar does not have open as a popover,
  // which needs no JavaScript.
  let menu: HTMLUListElement;
  $effect(() => {
    void path;
    if ('hidePopover' in menu && menu.matches(':popover-open')) menu.hidePopover();
  });
  const allLinks = $derived([
    { href: '/courses', label: m.nav.courses, tab: true },
    { href: '/build', label: m.nav.build, tab: true },
    { href: '/generate', label: m.nav.generate, tab: true },
    { href: '/pieces', label: m.nav.pieces, tab: true },
    { href: '/sets', label: m.nav.sets, tab: false },
    { href: '/stats', label: m.nav.stats, tab: false },
    { href: '/about', label: m.nav.about, tab: false }
  ]);
  const links = $derived(
    allLinks.filter((l) => l.href !== '/generate' || page.data.generatorEnabled !== false)
  );
</script>

<header>
  <nav class="wrap" aria-label={m.nav.primary}>
    <a href={localPath('/', page.data.lang)} class="brand">
      <span class="marble" aria-hidden="true"></span>Murmelbahn
    </a>
    <button type="button" class="nav-toggle" popovertarget="primary-links">{m.nav.menu}</button>
    <ul id="primary-links" popover bind:this={menu}>
      {#each links as link (link.href)}
        <li class:tab={link.tab}>
          <a
            href={localPath(link.href, lang)}
            aria-current={path.startsWith(link.href) ? 'page' : undefined}
          >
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
    font-stretch: 125%;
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
  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 0 1.4rem;
    position: static;
    width: auto;
    height: auto;
    overflow: visible;
    margin: 0 0 0 auto;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    list-style: none;
  }
  ul a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    border-bottom: 3px solid transparent;
    padding-top: 3px;
    color: var(--color-ink);
    font-weight: 550;
    text-decoration: none;
  }
  ul a:hover {
    border-bottom-color: var(--color-line);
  }
  ul a[aria-current='page'] {
    border-bottom-color: var(--color-accent);
    font-weight: 700;
  }
  .langs {
    display: flex;
    gap: 0.6rem;
    margin-left: 0.4rem;
    padding-left: 1.2rem;
    border-left: 1px solid var(--color-line);
  }
  .langs span {
    display: contents;
  }
  .langs a {
    font-size: 0.9rem;
    color: var(--color-ink-soft);
  }
  .langs a[aria-current='true'] {
    color: var(--color-ink);
    font-weight: 750;
    border-bottom-color: var(--color-ink);
  }
  .nav-toggle {
    display: none;
  }
  @media (max-width: 760px) {
    nav {
      min-height: 3.5rem;
      column-gap: 1rem;
    }
    .brand {
      font-size: clamp(1.25rem, 6.2vw, 1.5rem);
      min-height: 44px;
    }
    .nav-toggle {
      display: inline-flex;
      align-items: center;
      margin-left: auto;
      min-height: 44px;
      padding: 0 0.9rem;
      border-radius: var(--radius-control);
      border: 1.5px solid var(--color-control);
      background: transparent;
      color: var(--color-ink);
      font: 650 0.95rem var(--font-sans);
      cursor: pointer;
    }
    ul {
      flex-direction: column;
      width: 100%;
      margin: 0;
    }
    .tab {
      display: none;
    }
    ul a {
      width: 100%;
      border-bottom: 1px solid var(--color-line);
      font-size: 1.1rem;
    }
    ul a[aria-current='page'] {
      border-bottom: 1px solid var(--color-line);
    }
    ul a[aria-current='page']::after {
      content: '';
      width: 0.6rem;
      height: 0.6rem;
      margin-left: 0.6rem;
      border-radius: 50%;
      background: var(--color-accent);
    }
    .langs {
      margin: 0.5rem 0 0;
      padding: 0;
      border: 0;
      gap: 1.2rem;
    }
    .langs a {
      width: auto;
      border-bottom: 3px solid transparent;
    }
  }
  @supports selector(:popover-open) {
    @media (max-width: 760px) {
      ul {
        position: absolute;
        inset: 3.5rem 0 auto;
        padding: 0 max(1rem, 4vw, env(safe-area-inset-right)) 0.75rem
          max(1rem, 4vw, env(safe-area-inset-left));
        border-block: 1px solid var(--color-line);
        background: var(--color-paper);
      }
      ul:not(:popover-open) {
        display: none;
      }
    }
  }
</style>
