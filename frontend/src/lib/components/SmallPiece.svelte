<!-- A piece as a small picture in a list. Decorative: the name is always next to it. -->
<script lang="ts">
  import PiecePicture from '$lib/components/PiecePicture.svelte';
  import { smallPiecePicture } from '$lib/pictures';
  import { pieceKind } from '$lib/set-page';
  let {
    label,
    eager = false
  }: {
    label: string;
    /** Loads at once, for pages to print. */
    eager?: boolean;
  } = $props();
  const kind = $derived(pieceKind(label));
</script>

<span class="small-piece" aria-hidden="true">
  {#if kind}
    <img
      src={smallPiecePicture(kind)}
      alt=""
      width="240"
      height="180"
      loading={eager ? 'eager' : 'lazy'}
      decoding="async"
    />
  {:else}
    <PiecePicture {label} />
  {/if}
</span>

<style>
  .small-piece {
    display: block;
    flex: none;
    width: var(--small-piece, 3.2rem);
    height: calc(var(--small-piece, 3.2rem) * 0.75);
    overflow: hidden;
    border-radius: 8px;
    background: var(--small-piece-ground, var(--color-table));
  }
  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
</style>
