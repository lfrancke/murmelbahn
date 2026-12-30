<script lang="ts">
  import { onMount } from 'svelte';
  import {
    checkCourse,
    loadInventory,
    partLabel,
    totalParts,
    type CourseCheck,
    type CourseIndex
  } from '$lib/inventory';

  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  import type { Lang } from '$lib/i18n/lang';

  let { code }: { code: string } = $props();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));

  type State =
    | { kind: 'loading' }
    | { kind: 'no-inventory' }
    | { kind: 'unknown' }
    | { kind: 'checked'; check: CourseCheck };
  let state = $state<State>({ kind: 'loading' });

  onMount(async () => {
    const inv = loadInventory();
    if (Object.keys(inv.sets).length === 0 && Object.keys(inv.corrections).length === 0) {
      state = { kind: 'no-inventory' };
      return;
    }
    try {
      const [index, sets] = await Promise.all([
        fetch('/api/courses/index').then((r) => r.json() as Promise<CourseIndex>),
        fetch('/api/set/list').then(
          (r) => r.json() as Promise<Record<string, { content: Record<string, number> }>>
        )
      ]);
      const course = index.courses.find((c) => c.code === code);
      if (!course) {
        state = { kind: 'unknown' };
        return;
      }
      const contents = Object.fromEntries(Object.entries(sets).map(([id, s]) => [id, s.content]));
      state = { kind: 'checked', check: checkCourse(totalParts(inv, contents), course) };
    } catch {
      state = { kind: 'unknown' };
    }
  });
</script>

<div class="can" aria-live="polite">
  {#if state.kind === 'no-inventory'}
    <p><a href={localPath('/build', page.data.lang)}>{m.can.countBoxes}</a>{m.can.toSee}</p>
  {:else if state.kind === 'checked' && state.check.missingTotal === 0}
    <p class="yes"><span class="circled">{m.can.yes[0]}</span>{m.can.yes[1]}</p>
  {:else if state.kind === 'checked'}
    <p>
      <span class="dot"></span>{m.can.short(state.check.missingTotal)}
      {state.check.missing
        .slice(0, 6)
        .map(([p, n]) => `${n}× ${partLabel(p, lang)}`)
        .join(', ')}{state.check.missing.length > 6
        ? m.can.more(state.check.missing.length - 6)
        : ''}.
      <a href={localPath('/build', page.data.lang)}>{m.can.help}</a>
    </p>
  {/if}
</div>

<style>
  .can p {
    margin: 0;
    color: var(--color-ink);
  }
  .can a {
    color: var(--color-ink);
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
