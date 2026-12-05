import { pieceLabel } from './names';
import type { SceneResponse, Stop } from './types';

export interface RouteSummary {
  /** Marbles that reach a finish, released marbles included. */
  finished: number;
  /** Marbles that start at a start piece. */
  starts: number;
  /** Where a marble comes to rest on purpose, when none finishes. */
  restsIn: string | null;
  /** Why the furthest marble stops, when none finishes or rests on purpose. */
  reason: string | null;
  /** At least one marble moves past its start, so there is something to roll. */
  rollable: boolean;
}

/** A sentence saying why a marble stops, for the course page. */
export function stopReason(stop: Stop): string {
  if (stop === 'RailEnd') return 'A rail ends where no piece takes the marble.';
  if (stop === 'Fall') return 'The marble falls through a piece with nothing below it.';
  if (stop === 'Loop') return 'The marble goes round in a loop.';
  if ('NotModelled' in stop)
    return `The marble reaches the ${pieceLabel(stop.NotModelled.kind)}, which this site does not model yet.`;
  if ('NothingAttached' in stop) return 'The marble leaves a piece where nothing is attached.';
  if ('HeightMismatch' in stop)
    return 'The next piece sits at a height the marble cannot roll into.';
  return `The marble comes to rest in the ${pieceLabel(stop.RestBeforeFinish.kind)} before reaching the finish.`;
}

export function routeSummary(data: SceneResponse): RouteSummary {
  const marbles = data.marbles;
  const finished = marbles.filter((m) => m.run.outcome === 'Finished').length;
  const starts = marbles.filter((m) => m.run.released_by == null).length;
  const lastKind = (m: (typeof marbles)[number] | undefined) => {
    const last = m?.run.steps[m.run.steps.length - 1];
    return last ? (data.scene.tiles[last.tile]?.kind ?? null) : null;
  };
  const resting = marbles.find((m) => m.run.outcome === 'Rest' && !m.run.stop);
  const longest = [...marbles].sort((a, b) => b.run.steps.length - a.run.steps.length)[0];
  const stop = longest?.run.stop;
  return {
    finished,
    starts,
    restsIn: finished === 0 ? lastKind(resting) : null,
    reason:
      finished === 0 && !resting
        ? stop
          ? stopReason(stop)
          : longest
            ? `The marble stops at the ${pieceLabel(lastKind(longest) ?? '')}.`
            : null
        : null,
    rollable: marbles.some((m) => m.run.steps.length > 1)
  };
}
