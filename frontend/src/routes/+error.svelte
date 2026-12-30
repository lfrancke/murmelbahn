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
  .lookup {
    max-width: 34rem;
    margin-top: 2.5rem;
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
