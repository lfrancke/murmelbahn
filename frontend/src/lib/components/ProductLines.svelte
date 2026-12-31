<!-- Small labels for the product lines beyond the basic one whose pieces a course needs. -->
<script lang="ts">
  import { linesOf } from '$lib/courses';
  import type { IndexedCourse } from '$lib/inventory';

  let { course }: { course: IndexedCourse } = $props();
  const NAMES = { pro: 'PRO', power: 'POWER', skytrax: 'SkyTrax' };
</script>

{#each linesOf(course) as line (line)}<span class={line}>{NAMES[line]}</span>{/each}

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
</style>
