<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  const m = $derived(t(page.data.lang));
</script>

<footer>
  <div class="wrap">
    <div class="row">
      <span>{m.site.footer}</span>
      <a href="https://github.com/lfrancke/murmelbahn" rel="noopener">GitHub</a>
      <a href={localPath('/about', page.data.lang)}>{m.nav.about}</a>
      <span class="note">{m.site.notAffiliated}</span>
    </div>
  </div>
</footer>

<style>
  footer {
    margin-top: 2rem;
    color: var(--color-ink-soft);
    font-size: 0.9rem;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 1.5rem;
    padding-block: 1rem 2rem;
    border-top: 3px solid var(--color-rule);
  }
  a {
    display: inline-flex;
    align-items: center;
    min-height: 24px;
    color: var(--color-ink);
  }
  .note {
    margin-left: auto;
  }
</style>
