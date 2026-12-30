<!-- Size and pieces for a new course from the counted boxes. -->
<script lang="ts">
  import { page } from '$app/state';
  import PiecePicker from '$lib/components/PiecePicker.svelte';
  import {
    SIZES,
    ownedCount,
    paramsFromInventory,
    randomSeed,
    type GenerateParams,
    type Size
  } from '$lib/generator';
  import type { Lang } from '$lib/i18n/lang';
  import { t } from '$lib/i18n/messages';
  import type { Inventory, Parts } from '$lib/inventory';
  import { tileChoices } from '$lib/pieces';
  import { piecePicture } from '$lib/pictures';

  let {
    inv,
    have,
    placeable,
    start,
    busy,
    again,
    ongenerate
  }: {
    inv: Inventory;
    have: Parts;
    placeable: { kind: string; parts: string[] }[];
    /** Parameters of the course on show, which the form starts with. */
    start: GenerateParams | null;
    busy: boolean;
    again: boolean;
    ongenerate: (params: GenerateParams) => void;
  } = $props();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));

  // svelte-ignore state_referenced_locally
  let size = $state<Size>(start?.size ?? 'medium');
  // svelte-ignore state_referenced_locally
  let required = $state<string[]>([...(start?.required ?? [])]);
  let onlyMine = $state(true);

  const partsOf = $derived(new Map(placeable.map((p) => [p.kind, p.parts])));
  const pieces = $derived(
    tileChoices([...partsOf.keys()], lang).map((p) => {
      const owned = ownedCount(have, partsOf.get(p.slug) ?? []);
      const off = owned === 0;
      return { ...p, owned, off, note: off ? m.generate.notOwnedShort : `×${owned}` };
    })
  );
  const ownedKinds = $derived(pieces.filter((p) => p.owned > 0).length);
  const offered = $derived(
    onlyMine ? pieces.filter((p) => p.owned > 0 || required.includes(p.slug)) : pieces
  );
  const chosen = $derived(pieces.filter((p) => required.includes(p.slug)));
  const missing = $derived(chosen.filter((p) => p.off));

  function submit(event: SubmitEvent) {
    event.preventDefault();
    // The button stays enabled while it works, so it keeps the focus.
    if (!busy) ongenerate(paramsFromInventory(inv, required, size, randomSeed()));
  }
</script>

<form onsubmit={submit}>
  <fieldset>
    <legend>{m.generate.size}</legend>
    <div class="sizes">
      {#each SIZES as value (value)}
        <label class="size" class:on={size === value}>
          <input type="radio" name="size" {value} bind:group={size} />
          {m.generate.sizes[value][0]}
        </label>
      {/each}
    </div>
    <p class="hint" aria-live="polite">{m.generate.sizes[size][1]}</p>
  </fieldset>

  {#if pieces.length}
    <fieldset>
      <legend>{m.generate.mustInclude} <small>{m.generate.optional}</small></legend>
      <div class="must">
        {#each chosen as p (p.slug)}
          <button
            type="button"
            class="chosen"
            class:missing={p.off}
            aria-label={m.courses.dropPiece(p.label)}
            onclick={() => (required = required.filter((k) => k !== p.slug))}
          >
            {#if p.kind}
              <img src={piecePicture(p.kind)} alt="" width="480" height="360" />
            {/if}
            <span>{p.label}</span>
            <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
              <path d="M5 5l14 14M19 5L5 19" />
            </svg>
          </button>
        {/each}
        <PiecePicker
          pieces={offered}
          chosen={required}
          title={m.generate.mustInclude}
          text={m.generate.pickText}
          submit={() => m.generate.pickDone}
          onchoose={(kinds) => (required = kinds)}
        >
          {#snippet trigger()}{m.courses.choosePieces}{/snippet}
          {#snippet options()}
            <label class="only-mine">
              <input type="checkbox" bind:checked={onlyMine} />
              {m.generate.onlyMine(ownedKinds, pieces.length)}
            </label>
          {/snippet}
        </PiecePicker>
      </div>
      {#if missing.length}
        <p class="missing-note">
          {m.generate.requiredMissing(missing.map((p) => p.label).join(', '))}
        </p>
      {/if}
    </fieldset>
  {/if}

  <button class="pill primary go" type="submit" aria-disabled={busy}>
    {busy ? m.generate.generating : again ? m.generate.again : m.generate.go}
  </button>
</form>

<style>
  form {
    display: flex;
    flex-wrap: wrap;
    gap: 1.25rem clamp(1.5rem, 4vw, 3.5rem);
    margin-top: 1.25rem;
  }
  fieldset {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    margin-bottom: 0.5rem;
    font-weight: 750;
  }
  legend small {
    color: var(--color-ink-soft);
    font-size: 0.9rem;
    font-weight: 400;
  }
  .sizes {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }
  .size {
    display: inline-flex;
    align-items: center;
    min-height: 48px;
    padding: 0 0.95rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    font-weight: 650;
    cursor: pointer;
  }
  .size:hover {
    border-color: var(--color-ink);
  }
  .size.on {
    border-color: var(--color-ink);
    background: var(--color-brass);
    font-weight: 800;
  }
  .size input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }
  .size:focus-within {
    outline: 3px solid var(--color-accent);
    outline-offset: 2px;
  }
  .hint {
    margin: 0.5rem 0 0;
    color: var(--color-ink-soft);
    font-size: 0.95rem;
  }
  .must {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .must :global(.pick),
  .chosen {
    display: inline-flex;
    align-items: center;
    gap: 0.6rem;
    min-height: 48px;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font: 650 0.98rem var(--font-sans);
    text-align: left;
    cursor: pointer;
  }
  .must :global(.pick) {
    padding: 0 1.1rem;
  }
  .must :global(.pick:hover) {
    background: #e3eff0;
  }
  .chosen {
    padding: 3px 0.8rem 3px 3px;
    border-color: var(--color-ink);
    background: var(--color-brass);
  }
  .chosen img {
    width: 3.2rem;
    height: auto;
    aspect-ratio: 4 / 3;
    border-radius: 7px;
    background: var(--color-table);
  }
  .chosen svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.4;
  }
  .chosen.missing {
    border: 1.5px dashed #b3261e;
    background: var(--color-card);
    color: #8a1f17;
  }
  .missing-note {
    margin: 0.6rem 0 0;
    color: #8a1f17;
  }
  .only-mine {
    display: inline-flex;
    grid-column: 1 / -1;
    align-items: center;
    gap: 0.5rem;
    min-height: 44px;
    cursor: pointer;
  }
  .only-mine input {
    width: 1.1rem;
    height: 1.1rem;
  }
  .go {
    flex: none;
    align-self: start;
    min-height: 48px;
    margin-top: 2rem;
    padding-inline: 1.6rem;
  }
  .go[aria-disabled='true'] {
    border-color: var(--color-line);
    background: #e3ebec;
    cursor: default;
  }
  @media (max-width: 760px) {
    form {
      flex-direction: column;
    }
    .size {
      padding: 0 0.75rem;
    }
    .go {
      width: 100%;
      margin-top: 0;
    }
  }
</style>
