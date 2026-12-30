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
<div class="slice" style:--from-top={(view.levels - level) / (view.levels - 1)}>
  {#if following === null && level < view.levels}
    <p class="note" aria-hidden="true">{text}</p>
  {/if}
  <div class="rail" style:--levels={view.levels - 1}>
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
    height: min(56%, 300px);
    display: flex;
    align-items: flex-start;
    gap: 0.4rem;
    pointer-events: none;
  }
  .rail {
    position: relative;
    height: 100%;
    width: 44px;
    border-radius: 22px;
    background: var(--color-overlay);
    pointer-events: auto;
    /* The thumb is a background, which forced colours would take away. */
    forced-color-adjust: none;
  }
  /* One notch per level, where the middle of the thumb comes to rest. */
  .rail::before {
    content: '';
    position: absolute;
    inset: 21px 0;
    margin: 0 auto;
    width: 12px;
    background: repeating-linear-gradient(
      to top,
      var(--color-overlay-ink) 0 2px,
      transparent 2px calc((100% - 2px) / var(--levels))
    );
    opacity: 0.65;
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
  input::-webkit-slider-thumb {
    appearance: none;
    width: 36px;
    height: 44px;
    margin: 0 4px;
    border: 10px solid transparent;
    border-width: 11px 0;
    border-radius: 18px;
    background: var(--color-brass) padding-box;
  }
  input::-moz-range-thumb {
    box-sizing: border-box;
    width: 36px;
    height: 44px;
    border: 0 solid transparent;
    border-width: 11px 0;
    border-radius: 18px;
    background: var(--color-brass) padding-box;
  }
  input:focus-visible {
    outline: 3px solid var(--color-table-ink);
    outline-offset: 2px;
    border-radius: 22px;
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
