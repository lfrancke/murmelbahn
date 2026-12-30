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
      <a href={localPath('/stats', page.data.lang)}>{m.nav.stats}</a>
      <a href={localPath('/about', page.data.lang)}>{m.nav.about}</a>
      <a href={localPath('/about#api', page.data.lang)}>{m.nav.api}</a>
      <a href="https://github.com/lfrancke/murmelbahn" rel="noopener">GitHub</a>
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
    border-top: 1px solid var(--color-line);
  }
  a {
    display: inline-flex;
    align-items: center;
    min-height: 24px;
  }
  .note {
    margin-left: auto;
  }
</style>
