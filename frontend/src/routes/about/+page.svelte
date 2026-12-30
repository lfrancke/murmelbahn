<script lang="ts">
  import { page } from '$app/state';
  import { localPath } from '$lib/i18n/links';
  import { t } from '$lib/i18n/messages';
  const m = $derived(t(page.data.lang).about);
</script>

<h1 class="page-title">{m.title}</h1>
<ul class="about">
  <li>
    {m.builtBy} <a href="https://github.com/lfrancke" rel="noopener">Lars Francke</a>.
    {m.notAffiliated}
  </li>
  <li>
    {m.itIs}
    <a href="https://github.com/lfrancke/murmelbahn" rel="noopener">{m.openSource}</a>.
    {m.issue}
  </li>
  <li>
    {m.license[0]}
    <a href="https://github.com/lfrancke/murmelbahn/blob/main/LICENSE" rel="noopener">
      {m.license[1]}
    </a>{m.license[2]}
    <a href="https://github.com/lfrancke/murmelbahn/blob/main/NOTICE" rel="noopener">
      {m.license[3]}
    </a>{m.license[4]}
  </li>
  <li>
    {m.see}
    <a href="https://github.com/lfrancke/murmelbahn/blob/main/CHANGELOG.md" rel="noopener">
      {m.changelog}
    </a>{m.whatsNew === '.' ? '.' : ` ${m.whatsNew}`}
  </li>
  <li>
    {m.alsoSee}
    <a
      href="https://docs.google.com/spreadsheets/d/1T-hLIBz05q4QMlt7xQ63Y1SrnG_3HYWchF_nLXvYkJg/template/preview"
      rel="noopener"
    >
      GraviSheet
    </a>{m.gravisheet.startsWith('an, ') ? ` ${m.gravisheet}` : `, ${m.gravisheet}`}
  </li>
  <li>{m.contact}: <span>murmelbahn (at) lars-francke.de</span></li>
</ul>

<section id="api">
  <h2>{m.apiTitle}</h2>
  <p>{m.apiText}</p>
  <ul>
    <li><a href="/api/set/list"><code>/api/set/list</code></a>, {m.apiSets}</li>
    <li><code>/api/course/CODE/bom</code>, {m.apiBom}</li>
    <li><code>/api/course/CODE/dump</code>, {m.apiDump}</li>
    <li><a href={localPath('/llms.txt', page.data.lang)}>{m.apiMore}</a></li>
  </ul>
</section>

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
  #api {
    max-width: 44rem;
    margin-top: 2.5rem;
    line-height: 1.55;
  }
  #api h2 {
    margin: 0;
    font-size: 1.6rem;
  }
  #api ul {
    margin: 0.5rem 0 0;
    padding: 0;
    list-style: none;
  }
  #api li {
    padding: 0.3rem 0;
  }
</style>
