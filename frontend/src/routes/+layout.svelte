<script lang="ts">
  import '../app.css';
  import SeoHead from '$lib/components/SeoHead.svelte';
  import Nav from '$lib/components/Nav.svelte';
  import Footer from '$lib/components/Footer.svelte';
  let { children } = $props();
</script>

<SeoHead />
<Nav />
<main class="wrap">
  {@render children()}
</main>
<Footer />

<style>
  main {
    padding-block: 2rem 3rem;
  }
</style>
