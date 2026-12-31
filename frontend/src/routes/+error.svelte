<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  const m = $derived(t(page.data.lang));
  const missing = $derived(page.status === 404);
  // SvelteKit's own messages are English and say little.
  const own = $derived(
    page.error?.message && !/^(Not Found|Internal Error|Not found)/.test(page.error.message)
      ? page.error.message
      : null
  );
</script>

<header class="intro">
  <h1 class="page-title">{missing ? m.error.notFound : m.error.failed}</h1>
  <p class="page-lead">{own ?? (missing ? m.error.notFoundText : m.error.failedText)}</p>
</header>

{#if missing}
  <svg class="scene" viewBox="0 0 640 280" aria-hidden="true">
    <rect width="640" height="280" rx="14" class="table" />
    <g class="tower">
      {#each [0, 1, 2, 3, 4] as i (i)}
        <path d={`M44 ${116 + i * 26}h76v24h-76z`} />
        <path class="side" d={`M100 ${116 + i * 26}h20v24h-20z`} />
      {/each}
    </g>
    <path class="tile" d="M34 98h96v18h-96z" />
    <path class="rail" d="M120 104 296 134M120 112 288 141" />
    <path class="ties" d="M150 109v8M184 115v8M218 121v8M252 127v8" />
    <text x="352" y="246">4</text>
    <text x="520" y="246">4</text>
    <g class="marble">
      <circle r="36" />
      <circle class="shine" cx="-12" cy="-13" r="8" />
    </g>
  </svg>
{/if}

<form class="lookup" action="/lookup" method="get">
  <input type="hidden" name="lang" value={page.data.lang} />
  <label for="error-code">{m.error.another}</label>
  <div>
    <input
      id="error-code"
      name="code"
      required
      autocomplete="off"
      autocapitalize="characters"
      spellcheck="false"
      placeholder="W9M3TKXB26"
    />
    <button class="pill primary" type="submit">{m.home.show}</button>
  </div>
</form>

<p class="ways">
  <a class="pill" href={localPath('/courses', page.data.lang)}>{m.error.browse}</a>
  <a class="pill" href={localPath('/', page.data.lang)}>{m.error.home}</a>
</p>

<style>
  .scene {
    display: block;
    width: 100%;
    max-width: 34rem;
    height: auto;
    margin-top: 1.75rem;
  }
  .table {
    fill: var(--color-table);
  }
  .tower path {
    fill: #c3cdd2;
  }
  .tower .side {
    fill: #94a3aa;
  }
  .tile {
    fill: #f3f1ea;
  }
  .rail,
  .ties {
    fill: none;
    stroke: #e4eaec;
    stroke-width: 4;
    stroke-linecap: round;
  }
  .ties {
    stroke-width: 3;
  }
  .scene text {
    fill: #f3f1ea;
    font: 850 118px var(--font-display);
    text-anchor: middle;
  }
  /* The marble leaves the broken rail and lands as the zero of the number. */
  .marble {
    fill: var(--color-accent);
    offset-path: path('M82 62 L296 98 C376 112 432 140 436 208');
    offset-rotate: 0deg;
    offset-distance: 100%;
    animation: roll 2.2s 0.5s cubic-bezier(0.5, 0, 0.9, 0.7) backwards;
  }
  .marble circle {
    animation: bounce 0.55s 2.7s ease-out;
  }
  .shine {
    fill: #fff;
    opacity: 0.75;
  }
  @keyframes roll {
    from {
      offset-distance: 0%;
    }
  }
  @keyframes bounce {
    35% {
      transform: translateY(-16px);
    }
    70% {
      transform: none;
    }
    84% {
      transform: translateY(-4px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .marble,
    .marble circle {
      animation: none;
    }
  }
  .lookup {
    max-width: 34rem;
    margin-top: 1.75rem;
  }
  .lookup label {
    display: block;
    margin-bottom: 0.4rem;
    font-weight: 650;
  }
  .lookup div {
    display: flex;
    gap: 0.6rem;
  }
  .lookup input {
    flex: 1;
    min-width: 0;
    min-height: 44px;
    padding: 0 0.8rem;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-ink);
    font: 650 1.1rem var(--font-sans);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .ways {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    margin-top: 1.5rem;
  }
</style>
