<!-- The courses the generator makes for one set of parameters. -->
<script lang="ts">
  import { replaceState } from '$app/navigation';
  import { page } from '$app/state';
  import BuildMode from '$lib/components/BuildMode.svelte';
  import BuildSteps from '$lib/components/BuildSteps.svelte';
  import CourseView from '$lib/components/CourseView.svelte';
  import { generatedKey } from '$lib/build-progress';
  import { saveBlob } from '$lib/download';
  import {
    requestCourses,
    type GenerateFailure,
    type GenerateParams,
    type GenerateResult
  } from '$lib/generator';
  import type { Lang } from '$lib/i18n/lang';
  import { t } from '$lib/i18n/messages';
  import { partLabel } from '$lib/inventory';
  import { tileChoices } from '$lib/pieces';
  import { pieceLabel } from '$lib/scene/names';
  import type { SceneResponse } from '$lib/scene/types';

  let {
    raw,
    params,
    kinds,
    lead,
    busy = $bindable()
  }: {
    /** The parameters as they stand in the address. */
    raw: string;
    params: GenerateParams;
    /** Kinds of pieces the generator knows, to name them as the form does. */
    kinds: string[];
    /** Whether to bring the first courses into view once they are there. */
    lead: boolean;
    busy: boolean;
  } = $props();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));

  let chosen = $state(0);
  let copied = $state(false);
  let result = $state<GenerateResult | null>(null);
  let failure = $state<GenerateFailure | null>(null);
  let made = $state<HTMLElement>();
  let runFor = '';

  const current = $derived(result?.courses[chosen] ?? null);
  const view = $derived<SceneResponse | null>(
    current
      ? {
          code: current.code,
          title: m.generate.suggestion(chosen + 1),
          scene: current.scene,
          marbles: current.marbles
        }
      : null
  );
  const parts = $derived(
    current
      ? Object.entries(current.parts)
          .filter(([, n]) => n > 0)
          .map(([part, n]) => ({ part, label: partLabel(part, lang), n }))
          .sort((a, b) => b.n - a.n || a.label.localeCompare(b.label))
      : []
  );

  $effect(() => {
    // Naming the generator version in the address asks for nothing new.
    if (raw === runFor) return;
    const wanted = (runFor = raw);
    busy = true;
    failure = null;
    requestCourses(params).then((outcome) => {
      if (runFor !== wanted) return;
      busy = false;
      if ('result' in outcome) {
        result = outcome.result;
        // The address names the suggestion a shared link is about.
        const n = Math.trunc(Number(page.url.searchParams.get('s')));
        chosen = n >= 1 && n <= outcome.result.courses.length ? n - 1 : 0;
        const url = suggestionUrl();
        runFor = url.searchParams.get('p') ?? wanted;
        replaceState(url, page.state);
        if (lead) requestAnimationFrame(() => made?.scrollIntoView({ block: 'start' }));
      } else {
        result = null;
        failure = outcome.failure;
      }
    });
  });

  function failureText(f: GenerateFailure): string {
    const piece = f.piece
      ? (tileChoices(kinds, lang).find((p) => p.slug === f.piece)?.label ??
        pieceLabel(f.piece, lang))
      : '';
    const g = m.generate;
    switch (f.error) {
      case 'cannot_place':
        return g.cannotPlace(piece);
      case 'not_in_stock':
        return g.notInStock(piece);
      case 'no_course':
        return g.noCourse;
      case 'busy':
      case 'rate_limited':
        return g.busy;
      case 'unreachable':
        return g.unreachable;
      default:
        return lang === 'en' && f.message ? f.message : g.failed;
    }
  }

  /**
   * Address of the suggestion on show. It names the generator version, so a
   * later version can say that it shows other courses. A link from an older
   * version stays as it is. The first suggestion needs no number.
   */
  function suggestionUrl(): URL {
    const url = new URL(window.location.href);
    if (result && !result.requested_version) url.searchParams.set('p', result.params);
    if (chosen > 0) url.searchParams.set('s', String(chosen + 1));
    else url.searchParams.delete('s');
    return url;
  }

  function choose(i: number) {
    chosen = i;
    replaceState(suggestionUrl(), page.state);
  }

  async function copyLink() {
    await navigator.clipboard.writeText(suggestionUrl().href);
    copied = true;
    setTimeout(() => (copied = false), 2000);
  }

  function download() {
    if (!current?.app_file) return;
    const bytes = Uint8Array.from(atob(current.app_file), (c) => c.charCodeAt(0));
    saveBlob(new Blob([bytes], { type: 'application/octet-stream' }), `${current.code}.course`);
  }
</script>

{#if failure}
  <p class="error" role="alert">{failureText(failure)}</p>
{/if}
<div role="status">
  {#if busy}
    <p class="notice">
      {params.size === 'xl' || params.size === 'xxl' ? m.generate.workingBig : m.generate.working}
    </p>
  {:else if result?.courses.length}
    <span class="sr-only">{m.generate.suggestions}: {result.courses.length}</span>
  {/if}
</div>
{#if result?.truncated}
  <p class="notice">{m.generate.truncated}</p>
{/if}
{#if result?.requested_version}
  <p class="notice">{m.generate.olderVersion}</p>
{/if}

{#if result}
  <section class="made" bind:this={made}>
    {#if result.courses.length === 0}
      <p class="notice">{m.generate.noCourse}</p>
    {:else}
      <div class="tab-row" role="tablist" aria-label={m.generate.suggestions}>
        {#each result.courses as c, i (c.code)}
          <button role="tab" class="pill" aria-selected={i === chosen} onclick={() => choose(i)}>
            {m.generate.suggestion(i + 1)}
          </button>
        {/each}
      </div>

      {#if current && view}
        <div class="course-head">
          <div>
            <h2 class="generated">
              {m.generate.generated} · {m.generate.suggestion(chosen + 1)}
            </h2>
            <p class="meta">{m.generate.labelNote}</p>
          </div>
          <div class="course-actions">
            {#key current.code}
              <BuildMode
                data={view}
                course={generatedKey(result.params, chosen + 1)}
                title={m.generate.suggestion(chosen + 1)}
                primary
              />
            {/key}
            <button type="button" class="pill" onclick={copyLink}>
              {copied ? m.generate.copied : m.generate.copy}
            </button>
            {#if current.app_file}
              <button type="button" class="pill" onclick={download}>{m.generate.download}</button>
            {/if}
          </div>
        </div>

        {#key current.code}
          <div class="bleed"><CourseView data={view} /></div>

          <section class="block">
            <h3>{m.generate.buildTitle}</h3>
            <BuildSteps data={view} />
          </section>
        {/key}

        <section class="block">
          <h3>{m.generate.parts}</h3>
          <ul class="parts sheet">
            {#each parts as p (p.part)}
              <li><span class="n">{p.n}</span> {p.label}</li>
            {/each}
          </ul>
        </section>
      {/if}
    {/if}
  </section>
{/if}

<style>
  .made {
    margin-top: 1.5rem;
    scroll-margin-top: 1rem;
  }
  .notice,
  .error {
    margin: 1.25rem 0 0;
  }
  .error {
    color: #8a1f17;
  }
  .generated {
    margin: 0;
    font-size: 1.4rem;
  }
  .tab-row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .course-head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: end;
    gap: 1rem;
    margin: 1.2rem 0 0.8rem;
  }
  .meta {
    margin: 0.2rem 0 0;
    color: var(--color-ink-soft);
  }
  .course-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .block {
    margin-top: clamp(2.5rem, 5vw, 4rem);
  }
  .parts {
    list-style: none;
    margin: 0;
    columns: 16rem;
    column-gap: 2rem;
  }
  .parts li {
    break-inside: avoid;
    padding: 0.3rem 0;
    border-bottom: 1px solid var(--color-line);
  }
  .n {
    display: inline-block;
    min-width: 2.6rem;
    font-weight: 750;
  }
  .block h3 {
    font-size: clamp(1.6rem, 3vw, 2.2rem);
    margin: 0 0 1rem;
    padding-top: 0.8rem;
    border-top: 1px solid var(--color-line);
  }
</style>
