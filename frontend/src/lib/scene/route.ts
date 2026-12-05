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
  switch (stop.reason) {
    case 'RailEnd':
      return 'A rail ends where no piece takes the marble.';
    case 'Fall':
      return 'The marble falls through a piece with nothing below it.';
    case 'Loop':
      return 'The marble goes round in a loop.';
    case 'NotModelled':
      return `The marble reaches the ${pieceLabel(stop.kind)}, which this site does not model yet.`;
    case 'NothingAttached':
      return 'The marble leaves a piece where nothing is attached.';
    case 'HeightMismatch':
      return 'The next piece sits at a height the marble cannot roll into.';
    case 'RestBeforeFinish':
      return `The marble comes to rest in the ${pieceLabel(stop.kind)} before reaching the finish.`;
    default:
      return 'The marble stops here.';
  }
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

export interface MarbleLine {
  index: number;
  /** "Marble 2" or "Marble 3, released by the Splash,". */
  label: string;
  /** What happens to the marble, as a sentence fragment after the label. */
  outcome: string;
  ok: boolean;
}

function lowerFirst(s: string): string {
  return s.charAt(0).toLowerCase() + s.slice(1);
}

/** One line per marble: who it is and how its run ends. */
export function marbleLines(data: SceneResponse): MarbleLine[] {
  return data.marbles.map((m, index) => {
    const by = m.run.released_by;
    const trigger = by != null ? data.marbles[by] : undefined;
    const triggerTile = trigger?.run.steps[trigger.run.steps.length - 1];
    const triggerKind = triggerTile ? data.scene.tiles[triggerTile.tile]?.kind : undefined;
    const label =
      by != null
        ? `Marble ${index + 1}, released by the ${triggerKind ? pieceLabel(triggerKind) : 'piece it waits in'},`
        : `Marble ${index + 1}`;
    const last = m.run.steps[m.run.steps.length - 1];
    const lastKind = last ? data.scene.tiles[last.tile]?.kind : undefined;
    const run = m.run;
    let outcome: string;
    let ok = false;
    if (run.outcome === 'Finished') {
      outcome = 'reaches the finish';
      ok = true;
    } else if (run.outcome === 'Released') {
      outcome = `drops into the ${lastKind ? pieceLabel(lastKind) : 'piece'} and sets marbles free`;
      ok = true;
    } else if (run.outcome === 'Rest' && !run.stop) {
      outcome = `comes to rest in the ${lastKind ? pieceLabel(lastKind) : 'piece'}`;
      ok = true;
    } else if (run.stop) {
      outcome = `stops: ${lowerFirst(stopReason(run.stop))}`;
    } else {
      outcome = lastKind ? `stops at the ${pieceLabel(lastKind)}` : 'does not move';
    }
    return { index, label, outcome, ok };
  });
}
