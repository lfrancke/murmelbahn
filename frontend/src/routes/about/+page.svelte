<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  const m = $derived(t(page.data.lang).about);
</script>

<h1 class="text-2xl font-bold">{m.title}</h1>
<ul class="mt-3 list-disc space-y-2 pl-6">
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
    {m.see}
    <a
      class="link"
      href="https://github.com/lfrancke/murmelbahn/blob/main/CHANGELOG.md"
      rel="noopener">{m.changelog}</a
    >{m.whatsNew === '.' ? '.' : ` ${m.whatsNew}`}
  </li>
  <li>
    {m.alsoSee}
    <a
      class="link"
      href="https://docs.google.com/spreadsheets/d/1T-hLIBz05q4QMlt7xQ63Y1SrnG_3HYWchF_nLXvYkJg/template/preview"
      rel="noopener">GraviSheet</a
    >{m.gravisheet.startsWith('an ') ? ` ${m.gravisheet}` : `, ${m.gravisheet}`}
  </li>
  <li>{m.contact}: <span class="font-mono">murmelbahn (at) lars-francke.de</span></li>
</ul>
