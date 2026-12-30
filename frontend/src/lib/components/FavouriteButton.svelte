<script lang="ts">
  import { page } from '$app/state';
  import { favourites } from '$lib/favourites.svelte';
  import { t } from '$lib/i18n/messages';

  let { code, title, wide = false }: { code: string; title: string; wide?: boolean } = $props();
  const m = $derived(t(page.data.lang));
  const on = $derived(favourites.codes.has(code));
  let pressed = $state(false);

  function toggle() {
    favourites.toggle(code);
    pressed = true;
  }
</script>

<button
  type="button"
  class="fav"
  class:pill={wide}
  aria-pressed={on}
  aria-label={m.favourites.mark(title)}
  onclick={toggle}
>
  <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true">
    <path
      d="M12 20.3C5.6 15.7 3 12.4 3 8.9A4.7 4.7 0 0 1 12 6.9a4.7 4.7 0 0 1 9 2c0 3.5-2.6 6.8-9 11.4z"
    />
  </svg>
  {#if wide}<span class="word">{m.favourites.one}</span>{/if}
</button>
{#if wide}
  <p class="where" role="status">
    {#if pressed && favourites.blocked}{m.favourites.blocked}
    {:else if pressed && on}{m.favourites.kept}{/if}
  </p>
{/if}

<style>
  .fav:not(.pill) {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--color-ink);
    cursor: pointer;
  }
  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linejoin: round;
  }
  .fav:hover svg {
    stroke: var(--color-accent-strong);
  }
  .fav[aria-pressed='true'] svg {
    fill: var(--color-accent);
    stroke: var(--color-accent-strong);
  }
  .where {
    flex-basis: 100%;
    margin: 0;
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  @media (max-width: 760px) {
    .fav.pill {
      background: transparent;
      padding: 0 0.6rem;
      border-color: transparent;
    }
    .fav.pill:hover {
      background: none;
    }
    .word {
      display: none;
    }
  }
  .where:empty {
    display: none;
  }
</style>
