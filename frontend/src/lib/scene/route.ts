import type { SceneResponse } from './types';

export interface RouteSummary {
  /** Starts whose marble reaches a finish. */
  finished: number;
  starts: number;
  /** Where the furthest unfinished marble stops, when none finishes. */
  stopsAt: string | null;
  /** At least one marble moves past its start, so there is something to roll. */
  rollable: boolean;
}

export function routeSummary(data: SceneResponse): RouteSummary {
  const marbles = data.marbles;
  const finished = marbles.filter((m) => m.run.outcome === 'Finished').length;
  const longest = [...marbles].sort((a, b) => b.run.steps.length - a.run.steps.length)[0];
  const last = longest?.run.steps[longest.run.steps.length - 1];
  return {
    finished,
    starts: marbles.length,
    stopsAt: finished === 0 && last ? (data.scene.tiles[last.tile]?.kind ?? null) : null,
    rollable: marbles.some((m) => m.run.steps.length > 1)
  };
}
