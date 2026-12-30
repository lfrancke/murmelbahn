<script lang="ts">
  import type { Snippet } from 'svelte';
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { GROUPS } from '$lib/piece-info';
  import type { PickablePiece } from '$lib/pieces';
  import { piecePicture } from '$lib/pictures';

  let {
    pieces,
    chosen,
    title,
    text,
    submit,
    trigger,
    options,
    onopen,
    onchoose
  }: {
    pieces: PickablePiece[];
    /** Slugs chosen so far. */
    chosen: string[];
    title: string;
    text: string;
    /** Label of the button that takes a choice. */
    submit: (slugs: string[]) => string;
    /** What the button that opens the dialog says. */
    trigger: Snippet;
    /** Settings below the search. */
    options?: Snippet;
    onopen?: () => void;
    onchoose: (slugs: string[]) => void;
  } = $props();
  const m = $derived(t(page.data.lang));

  let dialog: HTMLDialogElement;
  let isOpen = $state(false);
  let picked = $state<string[]>([]);
  let find = $state('');

  const groups = $derived.by(() => {
    const q = find.trim().toLowerCase();
    return GROUPS.map((group) => ({
      group,
      pieces: pieces.filter((p) => p.group === group && (!q || p.words.includes(q)))
    })).filter((g) => g.pieces.length > 0);
  });

  function open() {
    picked = [...chosen];
    find = '';
    isOpen = true;
    onopen?.();
    dialog.showModal();
  }

  function show() {
    dialog.close();
    onchoose(picked);
  }
</script>

<button type="button" class="chip pick" aria-haspopup="dialog" onclick={open}>
  {@render trigger()}
</button>

<dialog bind:this={dialog} aria-labelledby="picker-title" onclose={() => (isOpen = false)}>
  {#if isOpen}
    <div class="inside">
      <header>
        <h2 id="picker-title">{title}</h2>
        <button
          type="button"
          class="close"
          aria-label={m.courses.pickClose}
          onclick={() => dialog.close()}
        >
          <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true">
            <path d="M5 5l14 14M19 5L5 19" />
          </svg>
        </button>
        <p>{text}</p>
        <label>
          <span class="sr-only">{m.pieces.find}</span>
          <input type="search" placeholder={m.pieces.find} autocomplete="off" bind:value={find} />
        </label>
        {@render options?.()}
      </header>
      <div class="list">
        {#each groups as g (g.group)}
          <fieldset>
            <legend>{m.pieces.groups[g.group]}</legend>
            <div class="grid">
              {#each g.pieces as p (p.slug)}
                <label class="piece" class:off={p.off}>
                  <input
                    type="checkbox"
                    value={p.slug}
                    disabled={p.off && !picked.includes(p.slug)}
                    bind:group={picked}
                  />
                  {#if p.kind}
                    <img
                      src={piecePicture(p.kind)}
                      alt=""
                      width="480"
                      height="360"
                      loading="lazy"
                      decoding="async"
                    />
                  {:else}
                    <span class="blank"></span>
                  {/if}
                  <span class="name">{p.label}</span>
                  {#if p.note}<span class="n">{p.note}</span>{/if}
                </label>
              {/each}
            </div>
          </fieldset>
        {:else}
          <p class="none">{m.courses.pickNone(find)}</p>
        {/each}
      </div>
      <footer>
        <button type="button" class="pill" disabled={!picked.length} onclick={() => (picked = [])}>
          {m.courses.pickClear}{picked.length ? ` (${picked.length})` : ''}
        </button>
        <button type="button" class="pill primary" onclick={show}>
          <span role="status">{submit(picked)}</span>
        </button>
      </footer>
    </div>
  {/if}
</dialog>

<style>
  dialog {
    width: min(100vw, 52rem);
    max-width: none;
    height: min(100dvh, 48rem);
    max-height: none;
    margin: auto;
    padding: 0;
    border: 0;
    border-radius: var(--radius-card);
    background: var(--color-paper);
    color: var(--color-ink);
  }
  dialog::backdrop {
    background: rgb(8 48 56 / 0.6);
  }
  .inside {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  header {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 0.2rem 0.5rem;
    padding: 0.6rem 1rem 0.8rem;
    border-bottom: 1px solid var(--color-line);
  }
  header h2 {
    margin: 0;
    font-size: 1.3rem;
  }
  header p {
    grid-column: 1 / -1;
    margin: 0;
    color: var(--color-ink-soft);
    font-size: 0.95rem;
  }
  header label {
    grid-column: 1 / -1;
  }
  .close {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    margin-right: -0.6rem;
    border: 0;
    background: none;
    color: inherit;
    cursor: pointer;
  }
  .close svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 2.2;
  }
  input[type='search'] {
    width: 100%;
    min-height: 44px;
    margin-top: 0.4rem;
    padding: 0 0.7rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font-size: 1rem;
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 0 1rem 1rem;
  }
  fieldset {
    min-width: 0;
    margin: 1rem 0 0;
    padding: 0;
    border: 0;
  }
  legend {
    margin-bottom: 0.5rem;
    padding: 0;
    font: 750 1.05rem var(--font-display);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(6.4rem, 1fr));
    gap: 0.6rem;
  }
  .piece {
    position: relative;
    display: grid;
    align-content: start;
    padding: 3px 3px 0.4rem;
    border: 2px solid transparent;
    border-radius: var(--radius-control);
    cursor: pointer;
  }
  .piece:hover {
    border-color: var(--color-line);
  }
  .piece:has(:checked) {
    border-color: var(--color-ink);
    background: var(--color-brass);
  }
  .piece:has(:checked) .n {
    color: inherit;
  }
  .piece.off {
    cursor: default;
  }
  .piece.off img,
  .piece.off .blank {
    opacity: 0.45;
  }
  .piece:has(:focus-visible) {
    outline: 3px solid var(--color-accent);
    outline-offset: 1px;
  }
  .piece input {
    position: absolute;
    top: 0.5rem;
    left: 0.5rem;
    width: 1.35rem;
    height: 1.35rem;
    cursor: inherit;
  }
  .piece input:focus-visible {
    outline: none;
  }
  .piece img,
  .blank {
    display: block;
    width: 100%;
    height: auto;
    aspect-ratio: 4 / 3;
    margin-bottom: 0.3rem;
    border-radius: 7px;
    background: var(--color-table);
  }
  .name {
    font-size: 0.92rem;
    font-weight: 650;
    line-height: 1.2;
    overflow-wrap: anywhere;
  }
  .n {
    color: var(--color-ink-soft);
    font-size: 0.82rem;
  }
  .none {
    color: var(--color-ink-soft);
  }
  footer {
    display: flex;
    gap: 0.6rem;
    padding: 0.6rem 1rem calc(0.6rem + env(safe-area-inset-bottom));
    border-top: 1px solid var(--color-line);
  }
  footer .primary {
    flex: 1;
  }
  @media (max-width: 760px) {
    dialog {
      height: 100dvh;
      border-radius: 0;
    }
    header {
      padding-top: calc(0.4rem + env(safe-area-inset-top));
    }
  }
  /* On a very low screen the whole dialog scrolls, or the list has no room. */
  @media (max-height: 400px) {
    .inside {
      height: auto;
    }
    .list {
      overflow: visible;
    }
  }
</style>
