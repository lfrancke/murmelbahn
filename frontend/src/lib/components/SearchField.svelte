<!-- The search over courses, pieces and sets. A plain form, so it needs no JavaScript. -->
<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  import type { Lang } from '$lib/i18n/lang';
  let { id, value = '' }: { id: string; value?: string } = $props();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang).search);
</script>

<form action={localPath('/search', lang)} method="get" role="search">
  <label class="sr-only" for={id}>{m.label}</label>
  <input
    {id}
    type="search"
    name="q"
    {value}
    placeholder={m.placeholder}
    maxlength="80"
    autocomplete="off"
    autocapitalize="none"
    spellcheck="false"
    enterkeyhint="search"
  />
  <button type="submit" aria-label={m.go}>
    <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
      <circle cx="10.5" cy="10.5" r="6.5" /><path d="M15.5 15.5l5 5" />
    </svg>
  </button>
</form>

<style>
  form {
    display: flex;
    border: 1.5px solid var(--color-control);
    border-radius: var(--radius-control);
    background: var(--color-card);
  }
  form:has(input:focus-visible) {
    outline: 3px solid var(--color-accent);
    outline-offset: 2px;
  }
  input {
    flex: 1;
    min-width: 0;
    min-height: 44px;
    padding: 0 0 0 0.8rem;
    border: 0;
    background: transparent;
    color: var(--color-ink);
    font: 500 1rem var(--font-sans);
  }
  input:focus-visible {
    outline: none;
  }
  input::placeholder {
    color: var(--color-ink-soft);
    opacity: 1;
  }
  button {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    border: 0;
    border-radius: var(--radius-control);
    background: none;
    color: var(--color-ink);
    cursor: pointer;
  }
  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 2.2;
    stroke-linecap: round;
  }
</style>
