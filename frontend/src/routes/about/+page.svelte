<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  const m = $derived(t(page.data.lang).about);
</script>

<h1 class="page-title">{m.title}</h1>
<ul class="about">
  <li>
    {m.builtBy} <a class="link" href="https://github.com/lfrancke" rel="noopener">Lars Francke</a>.
    {m.notAffiliated}
  </li>
  <li>
    {m.itIs}
    <a class="link" href="https://github.com/lfrancke/murmelbahn" rel="noopener">{m.openSource}</a>.
    {m.issue}
  </li>
  <li>
    {m.license[0]}
    <a class="link" href="https://github.com/lfrancke/murmelbahn/blob/main/LICENSE" rel="noopener">
      {m.license[1]}
    </a>{m.license[2]}
    <a class="link" href="https://github.com/lfrancke/murmelbahn/blob/main/NOTICE" rel="noopener">
      {m.license[3]}
    </a>{m.license[4]}
  </li>
  <li>
    {m.see}
    <a
      class="link"
      href="https://github.com/lfrancke/murmelbahn/blob/main/CHANGELOG.md"
      rel="noopener"
    >
      {m.changelog}
    </a>{m.whatsNew === '.' ? '.' : ` ${m.whatsNew}`}
  </li>
  <li>
    {m.alsoSee}
    <a
      class="link"
      href="https://docs.google.com/spreadsheets/d/1T-hLIBz05q4QMlt7xQ63Y1SrnG_3HYWchF_nLXvYkJg/template/preview"
      rel="noopener"
    >
      GraviSheet
    </a>{m.gravisheet.startsWith('an, ') ? ` ${m.gravisheet}` : `, ${m.gravisheet}`}
  </li>
  <li>{m.contact}: <span>murmelbahn (at) lars-francke.de</span></li>
</ul>

<style>
  .about {
    max-width: 44rem;
    margin: 1.75rem 0 0;
    padding: 0;
    list-style: none;
    font-size: 1.08rem;
    line-height: 1.55;
  }
  .about li {
    padding: 0.8rem 0;
    border-bottom: 1px solid var(--color-line);
  }
  .about a {
    color: var(--color-ink);
  }
</style>
