<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import type { Lang } from '$lib/i18n/lang';
  import type { CourseView } from '$lib/scene/render';
  import { MARBLE_COLOURS, css } from '$lib/scene/palette';

  let {
    view,
    level,
    following = null,
    onunfollow
  }: {
    view: CourseView;
    /** How many levels are shown, from the bottom. */
    level: number;
    /** The marble whose way is kept clear. */
    following?: number | null;
    onunfollow?: () => void;
  } = $props();

  const m = $derived(t((page.data.lang as Lang | undefined) ?? 'en'));
  const text = $derived(m.view.levelOf(level, view.levels));
</script>

{#if following !== null}
  <button type="button" class="note following" onclick={onunfollow}>
    <span
      class="swatch"
      aria-hidden="true"
      style:background={css(MARBLE_COLOURS[following % MARBLE_COLOURS.length])}
    ></span>
    {m.view.following(following + 1)}
    <svg aria-hidden="true" viewBox="0 0 16 16" width="12" height="12">
      <path d="M3 3l10 10M13 3L3 13" />
    </svg>
  </button>
{/if}
<div
  class="slice"
  style:--steps={view.levels - 1}
  style:--from-top={(view.levels - level) / (view.levels - 1)}
>
  {#if following === null && level < view.levels}
    <p class="note" aria-hidden="true">{text}</p>
  {/if}
  <div class="rail">
    <!-- A tower with one height piece per level, the top one is the handle. -->
    <div class="tower" aria-hidden="true">
      {#each { length: view.levels }, i (i)}
        <span class:off={i >= level} class:handle={i === level - 1} style:--at={i}></span>
      {/each}
    </div>
    <input
      type="range"
      min="1"
      max={view.levels}
      step="1"
      value={level}
      aria-label={m.view.levels}
      aria-valuetext={text}
      title={m.view.levels}
      oninput={(e) => view.setLevel(Number(e.currentTarget.value))}
    />
  </div>
</div>

<style>
  /* Only the slider and its note take the pointer from the model. */
  .slice {
    position: absolute;
    top: 50%;
    right: calc(0.4rem + env(safe-area-inset-right));
    transform: translateY(-50%);
    height: min(56%, calc(44px + 30px * var(--steps)));
    display: flex;
    align-items: flex-start;
    gap: 0.4rem;
    pointer-events: none;
  }
  .rail {
    position: relative;
    height: 100%;
    width: 44px;
    border-radius: 10px;
    background: var(--color-overlay);
    box-shadow: 0 0 0 4px var(--color-overlay);
    pointer-events: auto;
    /* The pieces are backgrounds, which forced colours would take away. */
    forced-color-adjust: none;
  }
  .tower {
    --step: calc((100% - 44px) / var(--steps));
    position: absolute;
    inset: 0;
  }
  /* A hexagonal piece from above: three sides, and the top face over them. */
  .tower span {
    --top: #fbf7ec;
    --left: #cfd8d6;
    --front: #e6ebe7;
    --right: #aebcba;
    position: absolute;
    left: 3px;
    bottom: calc(var(--step) * var(--at) + 1px);
    width: 38px;
    height: calc(var(--step) + 12px);
    background: linear-gradient(
      to right,
      var(--left) 0 9.5px,
      var(--front) 9.5px 28.5px,
      var(--right) 28.5px
    );
    clip-path: polygon(
      0 6px,
      9.5px 0,
      28.5px 0,
      100% 6px,
      100% calc(100% - 7px),
      28.5px calc(100% - 1px),
      9.5px calc(100% - 1px),
      0 calc(100% - 7px)
    );
    transition:
      opacity 0.16s,
      translate 0.16s;
  }
  .tower span::before {
    content: '';
    position: absolute;
    inset: 0 0 auto;
    height: 12px;
    background: radial-gradient(ellipse 8px 3px at center, var(--right) 98%, transparent) var(--top);
    clip-path: polygon(0 50%, 25% 0, 75% 0, 100% 50%, 75% 100%, 25% 100%);
  }
  .tower .handle {
    --top: #ffa27c;
    --left: #d64d1c;
    --front: #f0602b;
    --right: #b03c12;
  }
  .tower .off {
    opacity: 0.18;
    translate: 0 -4px;
  }
  input {
    appearance: none;
    position: relative;
    display: block;
    width: 44px;
    height: 100%;
    margin: 0;
    background: none;
    writing-mode: vertical-lr;
    direction: rtl;
    cursor: ns-resize;
    /* The page does not scroll from here. */
    touch-action: none;
  }
  input::-webkit-slider-runnable-track {
    width: 44px;
    height: 100%;
    background: none;
  }
  input::-moz-range-track {
    background: none;
  }
  /* The handle of the tower lies below the thumb. */
  input::-webkit-slider-thumb {
    appearance: none;
    width: 44px;
    height: 44px;
    background: none;
  }
  input::-moz-range-thumb {
    box-sizing: border-box;
    width: 44px;
    height: 44px;
    border: 0;
    background: none;
  }
  input:focus-visible {
    outline: 3px solid var(--color-table-ink);
    outline-offset: 6px;
    border-radius: 10px;
  }
  .note {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    margin: 0;
    padding: 0.35rem 0.65rem;
    border: 0;
    border-radius: var(--radius-control);
    background: var(--color-overlay);
    color: var(--color-overlay-ink);
    font: 650 0.9rem/1.2 var(--font-sans);
    white-space: nowrap;
  }
  /* Beside the thumb. */
  p.note {
    position: relative;
    top: calc((100% - 44px) * var(--from-top) + 22px);
    transform: translateY(-50%);
  }
  .following {
    position: absolute;
    left: calc(0.75rem + env(safe-area-inset-left));
    bottom: 0.75rem;
    min-height: 44px;
    cursor: pointer;
  }
  button:hover {
    text-decoration: underline;
    text-underline-offset: 0.2em;
  }
  button:focus-visible {
    outline: 3px solid var(--color-table-ink);
    outline-offset: 2px;
  }
  .note svg {
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
  }
  .swatch {
    width: 0.9rem;
    height: 0.9rem;
    border-radius: 50%;
  }
  @media (prefers-reduced-motion: reduce) {
    .tower span {
      transition: none;
    }
  }
  @media print {
    .slice,
    .following {
      display: none;
    }
  }
</style>
