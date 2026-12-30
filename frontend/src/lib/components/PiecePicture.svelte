<!-- A piece by its product name. Decorative: the name is always next to it. -->
<script lang="ts">
  import { piecePicture } from '$lib/pictures';
  import { pieceKind } from '$lib/set-page';
  let { label }: { label: string } = $props();
  const MARBLES: Record<string, string> = {
    'Marble Red': '#d8352a',
    'Marble Green': '#2f9a54',
    'Marble Blue': '#2b62c9',
    'Marble Silver': '#b9c2c7',
    'Marble Gold': '#dcae3a'
  };
  const kind = $derived(pieceKind(label));
  const marble = $derived(MARBLES[label]);
</script>

<span class="picture" aria-hidden="true">
  {#if kind}
    <img src={piecePicture(kind)} alt="" width="480" height="360" loading="lazy" decoding="async" />
  {:else if marble}
    <svg viewBox="0 0 48 36">
      <ellipse cx="24" cy="28" rx="8" ry="2" fill="#000" opacity=".2" />
      <circle cx="24" cy="19" r="8" fill={marble} />
      <circle cx="21" cy="16" r="2.2" fill="#fff" opacity=".65" />
    </svg>
  {:else}
    <svg viewBox="0 0 48 36">
      <path
        d="M24 8l9 5.2v10.4L24 28.8l-9-5.2V13.2z"
        fill="none"
        stroke="currentColor"
        stroke-width="1.2"
        opacity=".6"
      />
    </svg>
  {/if}
</span>

<style>
  .picture {
    display: block;
    overflow: hidden;
    aspect-ratio: 4 / 3;
    border-radius: var(--radius-control);
    background: var(--color-table);
    color: var(--color-table-soft);
  }
  img,
  svg {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
