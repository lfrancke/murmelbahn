<script lang="ts">
  import '../app.css';
  import SeoHead from '$lib/components/SeoHead.svelte';
  import Nav from '$lib/components/Nav.svelte';
  import TabBar from '$lib/components/TabBar.svelte';
  import Footer from '$lib/components/Footer.svelte';
  import { onMount } from 'svelte';
  import { favourites } from '$lib/favourites.svelte';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  let { children } = $props();
  onMount(() => favourites.start());
  const m = $derived(t(page.data.lang));
</script>

<SeoHead />
<a class="skip" href="#content">{m.nav.skip}</a>
<Nav />
<TabBar />
<main class="wrap" id="content" tabindex="-1">
  {@render children()}
</main>
<Footer />

<style>
  main {
    padding-block: 2rem 3rem;
  }
  @media (max-width: 760px) {
    main {
      padding-block: 0.5rem 2rem;
    }
  }
  main:focus {
    outline: none;
  }
  .skip {
    position: absolute;
    left: 0.5rem;
    top: -4rem;
    z-index: 10;
    padding: 0.7rem 1rem;
    background: var(--color-ink);
    color: var(--color-paper);
    font-weight: 650;
  }
  .skip:focus {
    top: 0.5rem;
  }
  @media print {
    .skip {
      display: none;
    }
  }
</style>
