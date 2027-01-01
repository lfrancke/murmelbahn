<!-- Counts up and down: how many of one set somebody owns. -->
<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';

  let {
    name,
    count,
    disabled = false,
    onchange
  }: {
    name: string;
    count: number;
    disabled?: boolean;
    onchange: (count: number) => void;
  } = $props();
  const m = $derived(t(page.data.lang).build);
</script>

<div class="stepper" role="group" aria-label={m.howMany(name)}>
  <button
    type="button"
    aria-label={m.oneLess(name)}
    disabled={disabled || count === 0}
    onclick={() => onchange(count - 1)}
  >
    −
  </button>
  <output aria-live="polite">{count}</output>
  <button type="button" aria-label={m.oneMore(name)} {disabled} onclick={() => onchange(count + 1)}>
    +
  </button>
</div>

<style>
  .stepper {
    display: flex;
    flex-shrink: 0;
    align-items: center;
    gap: 0.25rem;
  }
  button {
    width: 44px;
    height: 44px;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font-size: 1.3rem;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.3;
    cursor: default;
  }
  output {
    min-width: 2.4ch;
    font-weight: 700;
    text-align: center;
  }
</style>
