<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import type { Lang } from '$lib/i18n/lang';
  import type { CourseView } from '$lib/scene/render';
  import { MARBLE_COLOURS, css } from '$lib/scene/palette';

  /** Flat pieces per level. The style below divides by it too. */
  const FLAT = 3;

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
    <!-- A stack of flat height pieces, as high as the levels shown. -->
    <div class="pile off" aria-hidden="true">
      {#each { length: view.levels * FLAT }, i (i)}<span style:--at={i}></span>{/each}
    </div>
    <div class="pile" aria-hidden="true">
      {#each { length: level * FLAT }, i (i)}<span style:--at={i}></span>{/each}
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
  .pile {
    --piece: calc((100% - 44px) / var(--steps) / 3);
    position: absolute;
    inset: 0;
  }
  /* The levels taken off. */
  .off {
    opacity: 0.22;
  }
  /* A flat hexagonal piece from above: three sides, and the top face over them. */
  .pile span {
    position: absolute;
    left: 4px;
    bottom: calc(var(--piece) * var(--at) + 1px);
    width: 36px;
    height: calc(var(--piece) + 12px);
    background: linear-gradient(to right, #a9b7ba 0 9px, #bdc9cc 9px 27px, #8d9da1 27px);
    clip-path: polygon(
      0 6px,
      9px 0,
      27px 0,
      100% 6px,
      100% calc(100% - 7px),
      27px calc(100% - 1px),
      9px calc(100% - 1px),
      0 calc(100% - 7px)
    );
  }
  .pile span::before {
    content: '';
    position: absolute;
    inset: 0 0 auto;
    height: 12px;
    background: #6f8085;
    clip-path: polygon(0 50%, 25% 0, 75% 0, 100% 50%, 75% 100%, 25% 100%);
  }
  .pile span:last-child::before {
    background: #f4f7f7;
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
  /* The top of the stack lies below the thumb. */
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
  @media print {
    .slice,
    .following {
      display: none;
    }
  }
</style>
