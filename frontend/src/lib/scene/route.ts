import type { SceneResponse } from './types';

export interface RouteSummary {
  /** Starts whose marble reaches a finish. */
  finished: number;
  starts: number;
  /** Where a marble comes to rest on purpose, when none finishes. */
  restsIn: string | null;
  /** Where the furthest unfinished marble stops, when none finishes or rests. */
  stopsAt: string | null;
  /** At least one marble moves past its start, so there is something to roll. */
  rollable: boolean;
}

export function routeSummary(data: SceneResponse): RouteSummary {
  const marbles = data.marbles;
  const finished = marbles.filter((m) => m.run.outcome === 'Finished').length;
  const lastKind = (m: (typeof marbles)[number] | undefined) => {
    const last = m?.run.steps[m.run.steps.length - 1];
    return last ? (data.scene.tiles[last.tile]?.kind ?? null) : null;
  };
  const resting = marbles.find((m) => m.run.outcome === 'Rest');
  const longest = [...marbles].sort((a, b) => b.run.steps.length - a.run.steps.length)[0];
  return {
    finished,
    starts: marbles.length,
    restsIn: finished === 0 ? lastKind(resting) : null,
    stopsAt: finished === 0 && !resting ? lastKind(longest) : null,
    rollable: marbles.some((m) => m.run.steps.length > 1)
  };
}
