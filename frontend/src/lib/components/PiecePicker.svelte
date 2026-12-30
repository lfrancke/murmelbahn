<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { GROUPS } from '$lib/piece-info';
  import type { PieceChoice } from '$lib/pieces';

  let {
    pieces,
    chosen,
    count,
    onopen,
    onchoose
  }: {
    pieces: PieceChoice[];
    /** Slugs chosen so far. */
    chosen: string[];
    /** Courses a choice leaves, or null while that is not known. */
    count: (slugs: string[]) => number | null;
    onopen?: () => void;
    onchoose: (slugs: string[]) => void;
  } = $props();
  const m = $derived(t(page.data.lang));

  let dialog: HTMLDialogElement;
  let isOpen = $state(false);
  let picked = $state<string[]>([]);
  let find = $state('');

  const matching = $derived(count(picked));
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
  <span class="long">{m.courses.choosePieces}</span><span class="short">{m.nav.pieces}</span>
</button>

<dialog bind:this={dialog} aria-labelledby="picker-title" onclose={() => (isOpen = false)}>
  {#if isOpen}
    <div class="inside">
      <header>
        <h2 id="picker-title">{m.courses.pickTitle}</h2>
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
        <p>{m.courses.pickText}</p>
        <label>
          <span class="sr-only">{m.pieces.find}</span>
          <input type="search" placeholder={m.pieces.find} autocomplete="off" bind:value={find} />
        </label>
      </header>
      <div class="list">
        {#each groups as g (g.group)}
          <fieldset>
            <legend>{m.pieces.groups[g.group]}</legend>
            <div class="grid">
              {#each g.pieces as p (p.slug)}
                <label class="piece">
                  <input type="checkbox" value={p.slug} bind:group={picked} />
                  {#if p.kind}
                    <img
                      src={`/pieces/${p.kind}.webp`}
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
                  <span class="n">{m.common.courses(p.courses)}</span>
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
          <span role="status">
            {matching === null ? m.courses.showPlain : m.courses.show(matching)}
          </span>
        </button>
      </footer>
    </div>
  {/if}
</dialog>

<style>
  .short {
    display: none;
  }
  dialog {
    width: min(100vw, 52rem);
    max-width: none;
    height: min(100dvh, 48rem);
    max-height: none;
    margin: auto;
    padding: 0;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-paper);
    color: var(--color-ink);
  }
  dialog::backdrop {
    background: rgb(22 24 27 / 0.55);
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
    font-stretch: 110%;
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
    border-color: var(--color-rule);
    background: var(--color-brass-soft);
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
    accent-color: var(--color-accent-strong);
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
    .long {
      display: none;
    }
    .short {
      display: inline;
    }
    dialog {
      height: 100dvh;
      border: 0;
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
