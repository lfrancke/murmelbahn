<script lang="ts">
  import { onMount } from 'svelte';
  import type { SetInfo } from '$lib/api';
  import FitCourse from '$lib/components/FitCourse.svelte';
  import type { Fit } from '$lib/fit';
  import { boxesFor, type BoxesFor } from '$lib/boxes-for';
  import { setFacts } from '$lib/set-info';
  import {
    checkCourse,
    loadInventory,
    partLabel,
    totalParts,
    type CourseCheck,
    type CourseIndex,
    type Parts
  } from '$lib/inventory';

  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  import type { Lang } from '$lib/i18n/lang';

  /** More kinds of boxes than this fold up. */
  const MANY = 4;
  /**
   * Most missing pieces for which swaps are offered. With one missing, every
   * second course becomes buildable, with six every twentieth. Beyond that it
   * is one in a hundred.
   */
  const MOST_SWAPPED = 6;

  let {
    code,
    shown = $bindable(null),
    short = $bindable(0)
  }: {
    code: string;
    shown?: Fit | null;
    /** How many pieces the visitor lacks. */
    short?: number;
  } = $props();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));

  type State =
    | { kind: 'loading' }
    | { kind: 'no-inventory' }
    | { kind: 'unknown' }
    | { kind: 'checked'; check: CourseCheck; have: Parts; sets: Record<string, SetInfo> };
  let answer = $state<State>({ kind: 'loading' });
  let help = $state<BoxesFor | null>(null);
  const boxCount = $derived(help?.boxes.reduce((n, b) => n + b.count, 0) ?? 0);
  const setName = (set: SetInfo) =>
    (set.names.find((n) => n.language_code === lang) ?? set.names[0]).name;
  const isSold = (id: string) => setFacts(id).shop !== undefined;

  onMount(async () => {
    const inv = loadInventory();
    if (Object.keys(inv.sets).length === 0 && Object.keys(inv.corrections).length === 0) {
      answer = { kind: 'no-inventory' };
      return;
    }
    try {
      const [index, sets] = await Promise.all([
        fetch('/api/courses/index').then((r) => r.json() as Promise<CourseIndex>),
        fetch('/api/set/list').then((r) => r.json() as Promise<Record<string, SetInfo>>)
      ]);
      const course = index.courses.find((c) => c.code === code);
      if (!course) {
        answer = { kind: 'unknown' };
        return;
      }
      const contents = Object.fromEntries(Object.entries(sets).map(([id, s]) => [id, s.content]));
      const have = totalParts(inv, contents);
      const check = checkCourse(have, course);
      answer = { kind: 'checked', check, have, sets };
      short = check.missingTotal;
      // The missing pieces show first, finding the boxes takes a moment.
      if (check.missingTotal > 0) {
        setTimeout(() => (help = boxesFor(have, course, contents, isSold)));
      }
    } catch {
      answer = { kind: 'unknown' };
    }
  });
</script>

<div class="can" aria-live="polite">
  {#if answer.kind === 'no-inventory'}
    <p><a href={localPath('/build', page.data.lang)}>{m.can.countBoxes}</a>{m.can.toSee}</p>
  {:else if answer.kind === 'checked' && answer.check.missingTotal === 0}
    <p class="yes"><span class="circled">{m.can.yes[0]}</span>{m.can.yes[1]}</p>
  {:else if answer.kind === 'checked'}
    <p>
      <span class="dot"></span>{m.can.short(answer.check.missingTotal)}
      {answer.check.missing
        .slice(0, 6)
        .map(([p, n]) => `${n}× ${partLabel(p, lang)}`)
        .join(', ')}{answer.check.missing.length > 6
        ? m.can.more(answer.check.missing.length - 6)
        : ''}.
    </p>
    {#if help}
      {@const sets = answer.sets}
      {#snippet boxes(list: BoxesFor['boxes'])}
        <ul>
          {#each list as b (b.id)}
            <li>
              {b.count > 1 ? `${b.count}× ` : ''}<a href={localPath(`/sets/${b.id}`, lang)}>
                {setName(sets[b.id])}
              </a>{#if !isSold(b.id)}<small> ({m.can.notSold})</small>{/if}
            </li>
          {/each}
        </ul>
      {/snippet}
      <div class="boxes">
        {#if help.boxes.length > MANY}
          <details>
            <summary>{m.can.boxes(boxCount, help.fewest)}</summary>
            {@render boxes(help.boxes)}
          </details>
        {:else if help.boxes.length}
          <p>{m.can.boxes(boxCount, help.fewest)}</p>
          {@render boxes(help.boxes)}
        {/if}
        {#if help.nowhere.length}
          <p>
            {m.can.nowhere(help.nowhere.map(([p, n]) => `${n}× ${partLabel(p, lang)}`).join(', '))}
          </p>
        {/if}
      </div>
    {/if}
    {#if answer.check.missingTotal <= MOST_SWAPPED}
      <FitCourse {code} have={answer.have} bind:shown />
    {/if}
  {/if}
</div>

<style>
  .can p {
    margin: 0;
    color: var(--color-ink);
  }
  .boxes {
    margin-top: 0.3rem;
  }
  .boxes ul {
    display: flex;
    flex-wrap: wrap;
    gap: 0 1.2rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .boxes a {
    display: inline-flex;
    align-items: center;
    min-height: 2.75rem;
    font-weight: 650;
  }
  .boxes small {
    color: var(--color-ink-soft);
  }
  .boxes summary {
    min-height: 2.75rem;
    padding: 0.6rem 0;
    cursor: pointer;
  }
  .dot {
    display: inline-block;
    width: 0.6rem;
    height: 0.6rem;
    border-radius: 50%;
    background: var(--color-accent);
    margin-right: 0.45rem;
  }
  .yes {
    padding: 0.35rem 0;
    font-weight: 650;
  }
  .yes .circled {
    margin-right: 0.15em;
    white-space: nowrap;
  }
  @media (max-width: 760px) {
    /* The answer comes after the page is up. Keep the model below in place. */
    .can {
      min-height: 2.75rem;
    }
  }
</style>
