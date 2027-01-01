<!-- Small labels for product lines beyond the basic one, and for themes. -->
<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import type { SetTag } from '$lib/data-rules';

  let { lines }: { lines: SetTag[] } = $props();
  const names = $derived(t(page.data.lang).sets.tags);
</script>

{#each lines.filter((l) => l !== 'classic') as line (line)}<span class={line}>
    {names[line]}
  </span>{/each}

<style>
  span {
    display: inline-block;
    margin-right: 0.3rem;
    padding: 0.05rem 0.4rem;
    border-radius: 5px;
    background: #56678a;
    color: #fff;
    font: 700 0.72rem/1.5 var(--font-sans);
    letter-spacing: 0.03em;
  }
  .power {
    background: #a8543c;
  }
  .skytrax {
    background: #20739c;
  }
  .movies {
    background: #6b4a8a;
  }
</style>
