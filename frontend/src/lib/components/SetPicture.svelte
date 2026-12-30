<!--
  A small stage with the pieces that stand for a set, on the colour of its
  product line. Decorative: the name of the set is always next to it.
-->
<script lang="ts">
  import { smallPiecePicture } from '$lib/pictures';
  import { setLine } from '$lib/sets';
  let { id, kinds }: { id: string; kinds: string[] } = $props();
</script>

<span class="stage {setLine(id)} of-{kinds.length}" aria-hidden="true">
  {#each kinds as kind (kind)}
    <img
      src={smallPiecePicture(kind)}
      alt=""
      width="240"
      height="180"
      loading="lazy"
      decoding="async"
    />
  {/each}
</span>

<style>
  .stage {
    --ground: #2b8291;
    position: relative;
    /* Keeps the order of the pieces from mixing with what scrolls over the picture. */
    isolation: isolate;
    display: block;
    flex: none;
    width: var(--set-picture, 6.5rem);
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: 9px;
    background: radial-gradient(
      120% 70% at 50% 105%,
      color-mix(in srgb, var(--ground), white 22%) 60%,
      var(--ground) 61%
    );
  }
  .pro {
    --ground: #56678a;
  }
  .power {
    --ground: #a8604a;
  }
  .go {
    --ground: #5d8a63;
  }
  .game {
    --ground: #7a6794;
  }
  .advent {
    --ground: #94506a;
  }
  img {
    position: absolute;
    bottom: 6%;
    left: 24%;
    z-index: 1;
    width: 52%;
    height: auto;
  }
  img:nth-child(2) {
    bottom: 20%;
    left: 0;
    z-index: 0;
    width: 40%;
  }
  img:nth-child(3) {
    bottom: 20%;
    left: 60%;
    z-index: 0;
    width: 40%;
  }
  .of-1 img {
    left: 18%;
    width: 64%;
  }
  .of-2 img {
    left: 6%;
    width: 52%;
  }
  .of-2 img:nth-child(2) {
    bottom: 16%;
    left: 54%;
    width: 42%;
  }
</style>
