<!-- Course pieces that rain down once. Decorative, and absent with reduced motion. -->
<script lang="ts">
  import { onMount } from 'svelte';

  const COUNT = 36;
  const COLOURS = [
    'var(--color-card)',
    'var(--color-brass)',
    'var(--color-accent)',
    '#7a4fd0',
    '#8ec5cc'
  ];
  const SHAPES = ['tile', 'rail', 'marble', 'curve'] as const;
  /** Longest delay plus longest fall, in seconds. */
  const LENGTH = 2.8;

  let falling = $state(false);
  const between = (from: number, to: number) => from + Math.random() * (to - from);
  const pieces = Array.from({ length: COUNT }, (_, i) => ({
    shape: SHAPES[i % SHAPES.length],
    colour: COLOURS[(i * 3 + Math.floor(i / 4)) % COLOURS.length],
    left: between(2, 96),
    size: between(14, 26),
    delay: between(0, 0.7),
    time: between(1.5, 2.1),
    turn: between(-540, 540),
    drift: between(-60, 60)
  }));

  onMount(() => {
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    falling = true;
    const end = setTimeout(() => (falling = false), LENGTH * 1000);
    return () => clearTimeout(end);
  });
</script>

{#if falling}
  <div class="confetti" aria-hidden="true">
    {#each pieces as p, i (i)}
      <svg
        viewBox="0 0 20 20"
        width={p.size}
        height={p.size}
        style:left={`${p.left}%`}
        style:color={p.colour}
        style:animation-delay={`${p.delay}s`}
        style:animation-duration={`${p.time}s`}
        style:--turn={`${p.turn}deg`}
        style:--drift={`${p.drift}px`}
      >
        {#if p.shape === 'tile'}
          <path d="M5 1.3h10L20 10l-5 8.7H5L0 10z" fill="currentColor" />
        {:else if p.shape === 'rail'}
          <path d="M0 7h20M0 13h20M4 7v6M10 7v6M16 7v6" stroke="currentColor" stroke-width="2" />
        {:else if p.shape === 'marble'}
          <circle cx="10" cy="10" r="7" fill="currentColor" />
        {:else}
          <path d="M2 18A16 16 0 0 1 18 2" fill="none" stroke="currentColor" stroke-width="5" />
        {/if}
      </svg>
    {/each}
  </div>
{/if}

<style>
  .confetti {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
  }
  svg {
    position: absolute;
    top: -30px;
    animation: fall ease-in both;
  }
  @keyframes fall {
    from {
      transform: translate(0, 0) rotate(0);
    }
    80% {
      opacity: 1;
    }
    to {
      transform: translate(var(--drift), 90vh) rotate(var(--turn));
      opacity: 0;
    }
  }
</style>
