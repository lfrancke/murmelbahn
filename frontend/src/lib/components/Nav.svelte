<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  const path = $derived(page.url.pathname);
  // On phones the links fold behind a menu button. Without JavaScript they
  // stay visible, so the menu only folds once the page is running.
  let open = $state(false);
  let running = $state(false);
  onMount(() => (running = true));
  $effect(() => {
    void path;
    open = false;
  });
  const allLinks = [
    { href: '/courses', label: 'Courses' },
    { href: '/build', label: 'What can I build?' },
    { href: '/generate', label: 'Generate' },
    { href: '/pieces', label: 'Pieces' },
    { href: '/sets', label: 'Sets' },
    { href: '/stats', label: 'Statistics' },
    { href: '/about', label: 'About' }
  ];
  const links = $derived(
    allLinks.filter((l) => l.href !== '/generate' || page.data.generatorEnabled !== false)
  );
</script>

<header>
  <nav class="wrap" aria-label="Primary">
    <a href="/" class="brand"><span class="marble" aria-hidden="true"></span>Murmelbahn</a>
    {#if running}
      <button
        type="button"
        class="nav-toggle"
        aria-expanded={open}
        aria-controls="primary-links"
        onclick={() => (open = !open)}>{open ? 'Close' : 'Menu'}</button
      >
    {/if}
    <ul id="primary-links" class:folded={running && !open}>
      {#each links as link (link.href)}
        <li>
          <a href={link.href} aria-current={path.startsWith(link.href) ? 'page' : undefined}
            >{link.label}</a
          >
        </li>
      {/each}
    </ul>
  </nav>
</header>

<style>
  header {
    background: var(--color-card);
    border-bottom: 1px solid var(--color-line);
  }
  nav {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem 1.5rem;
    min-height: 4rem;
  }
  .brand {
    display: inline-flex;
    align-items: center;
    gap: 0.55rem;
    font: 700 1.6rem var(--font-display);
    letter-spacing: 0.01em;
    color: var(--color-ink);
    text-decoration: none;
  }
  .marble {
    width: 0.95rem;
    height: 0.95rem;
    border-radius: 50%;
    background: radial-gradient(circle at 35% 30%, #ffb38f, var(--color-accent) 55%, #9c3510);
  }
  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
    margin: 0 0 0 auto;
    padding: 0;
    list-style: none;
  }
  ul a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    padding: 0 0.8rem;
    border-radius: 999px;
    color: var(--color-ink);
    font-weight: 500;
    text-decoration: none;
  }
  ul a:hover {
    background: var(--color-paper);
  }
  ul a[aria-current='page'] {
    background: var(--color-ink);
    color: var(--color-paper);
  }
  .nav-toggle {
    display: none;
  }
  @media (max-width: 640px) {
    .nav-toggle {
      display: inline-flex;
      align-items: center;
      margin-left: auto;
      min-height: 44px;
      padding: 0 1rem;
      border-radius: 999px;
      border: 1px solid var(--color-line);
      background: var(--color-card);
      color: var(--color-ink);
      font: 600 0.95rem var(--font-display);
      letter-spacing: 0.03em;
      text-transform: uppercase;
      cursor: pointer;
    }
    ul {
      margin-left: -0.8rem;
      width: 100%;
      padding-bottom: 0.4rem;
    }
    ul.folded {
      display: none;
    }
  }
</style>
