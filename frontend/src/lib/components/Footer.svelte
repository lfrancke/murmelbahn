<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  const m = $derived(t(page.data.lang));
</script>

<footer>
  <div class="wrap">
    <span>{m.site.footer}</span>
    <a href="https://github.com/lfrancke/murmelbahn" rel="noopener">GitHub</a>
    <a href="/about">{m.nav.about}</a>
    <span class="note">{m.site.notAffiliated}</span>
  </div>
</footer>

<style>
  footer {
    border-top: 1px solid var(--color-line);
    background: var(--color-card);
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  div {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 1.25rem;
    padding-block: 1.25rem;
  }
  a {
    color: var(--color-ink);
  }
  .note {
    margin-left: auto;
  }
</style>
