<!-- A section of the page that folds under its heading on phones. -->
<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';

  let {
    id,
    title,
    note = '',
    children
  }: {
    id: string;
    title: string;
    /** What is inside, shown on phones. */
    note?: string;
    children: Snippet;
  } = $props();

  const phone = new MediaQuery('max-width: 760px', false);
  let open = $state(false);
  let ready = $state(false);

  function openFor(hash: string) {
    if (hash === `#${id}`) open = true;
  }

  onMount(() => {
    openFor(window.location.hash);
    ready = true;
  });
</script>

<svelte:window
  onhashchange={() => openFor(window.location.hash)}
  onclick={(e) => {
    const link = (e.target as Element).closest?.<HTMLAnchorElement>('a[href^="#"]');
    if (link) openFor(link.hash);
  }}
/>

<section {id}>
  <h2>
    {#if ready && phone.current}
      <button type="button" aria-expanded={open} onclick={() => (open = !open)}>
        <span>
          {title}{#if note}<small>{note}</small>{/if}
        </span>
        <svg aria-hidden="true" viewBox="0 0 16 16" width="16" height="16">
          <path d="M3 5.5l5 5 5-5" />
        </svg>
      </button>
    {:else}
      {title}
    {/if}
  </h2>
  <!-- Find in page still reaches it, and opens it. -->
  <div
    hidden={ready && phone.current && !open ? 'until-found' : undefined}
    onbeforematch={() => (open = true)}
  >
    {@render children()}
  </div>
</section>

<style>
  button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    width: 100%;
    min-height: 3.25rem;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    letter-spacing: inherit;
    text-align: left;
    cursor: pointer;
  }
  small {
    display: block;
    color: var(--color-ink-soft);
    font: 500 1rem/1.4 var(--font-sans);
    letter-spacing: 0;
  }
  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
  }
  button[aria-expanded='true'] svg {
    transform: rotate(180deg);
  }
</style>
