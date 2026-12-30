<script lang="ts">
  import { page } from '$app/state';
  import { requestFit, swapLines, type Fit, type FitFailure } from '$lib/fit';
  import { checkCourse, loadInventory, partLabel, type Parts } from '$lib/inventory';
  import { t } from '$lib/i18n/messages';
  import type { Lang } from '$lib/i18n/lang';

  /** More lines than this fold up. */
  const MANY = 6;

  let {
    code,
    have,
    shown = $bindable(null)
  }: {
    code: string;
    have: Parts;
    /** The changed course while the page shows it. */
    shown?: Fit | null;
  } = $props();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang).fit);

  let asking = $state(false);
  let failure = $state<FitFailure | null>(null);
  let fit = $state.raw<Fit | null>(null);
  const lines = $derived(fit ? swapLines(fit, lang) : []);
  const missing = $derived(
    fit
      ? checkCourse(have, { code, title: '', pieces: 0, parts: fit.parts }).missing.sort(
          (a, b) => b[1] - a[1]
        )
      : []
  );

  async function ask() {
    asking = true;
    failure = null;
    const answer = await requestFit(code, loadInventory());
    asking = false;
    if ('failure' in answer) {
      failure = answer.failure;
      return;
    }
    fit = answer.fit;
    if (fit.swaps.length && missing.length === 0) shown = fit;
  }
</script>

{#snippet swaps()}
  <ul>
    {#each lines as l (`${l.from.map(([p]) => p)}>${l.to}`)}
      {@const out = l.from.map(([p, n]) => `${n}× ${partLabel(p, lang)}`).join(' + ')}
      <li>
        {#if l.to}
          {out}
          <span aria-hidden="true">→</span><span class="sr-only">{m.becomes}</span>
          <strong>{l.count}× {partLabel(l.to, lang)}</strong>
          {#if l.steps.length}<small>{m.steps(l.steps.length, l.steps.join(', '))}</small>{/if}
        {:else}
          {out}: <strong>{m.leaveOut}</strong>
          <small>{m.noMarble}</small>
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

<div class="fit">
  {#if !fit}
    <button type="button" class="pill" onclick={ask} disabled={asking}>
      {asking ? m.asking : m.ask}
    </button>
    {#if failure}<p>{m[failure]}</p>{/if}
  {:else if fit.status === 'unchecked'}
    <p>{m.unchecked}</p>
  {:else if fit.swaps.length === 0}
    <p>{m.nothing}</p>
  {:else}
    <p class="lead">{missing.length ? m.partly : m.ready}</p>
    {#if lines.length > MANY}
      <details>
        <summary>{m.kinds(lines.length)}</summary>
        {@render swaps()}
      </details>
    {:else}
      {@render swaps()}
    {/if}
    {#if missing.length}
      <p>
        {m.missing(
          missing
            .slice(0, MANY)
            .map(([p, n]) => `${n}× ${partLabel(p, lang)}`)
            .join(', '),
          missing.length - MANY
        )}
      </p>
    {/if}
    <p class="note">{m.checked}</p>
    <button type="button" class="pill" onclick={() => (shown = shown ? null : fit)}>
      {shown ? m.showOriginal : m.showOwn}
    </button>
  {/if}
</div>

<style>
  .fit {
    margin-top: 0.6rem;
  }
  p {
    margin: 0.3rem 0;
    color: var(--color-ink);
  }
  .lead {
    font-weight: 650;
  }
  .note,
  small {
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  ul {
    margin: 0.3rem 0;
    padding: 0;
    list-style: none;
  }
  li {
    padding: 0.2rem 0;
  }
  summary {
    min-height: 2.75rem;
    padding: 0.6rem 0;
    cursor: pointer;
  }
</style>
