import { pieceLabel } from './names';
import type { SceneResponse, Stop } from './types';

export interface RouteSummary {
  /** Marbles that reach a finish, released marbles included. */
  finished: number;
  /** All marbles the simulation rolls, released marbles included. */
  total: number;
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
    case 'TooSlow':
      return 'The marble runs out of speed before it gets to the next piece.';
    case 'RestBeforeFinish':
      return `The marble comes to rest in the ${pieceLabel(stop.kind)} before reaching the finish.`;
    default:
      return 'The marble stops here.';
  }
}

export function routeSummary(data: SceneResponse): RouteSummary {
  const marbles = data.marbles;
  const finished = marbles.filter((m) => m.run.outcome === 'Finished').length;
  const starts = marbles.filter(
    (m) => m.run.released_by == null && (m.run.sequence ?? 0) === 0
  ).length;
  const lastKind = (m: (typeof marbles)[number] | undefined) => {
    const last = m?.run.steps[m.run.steps.length - 1];
    return last ? (data.scene.tiles[last.tile]?.kind ?? null) : null;
  };
  const resting = marbles.find((m) => m.run.outcome === 'Rest' && !m.run.stop);
  const longest = [...marbles].sort((a, b) => b.run.steps.length - a.run.steps.length)[0];
  const stop = longest?.run.stop;
  return {
    finished,
    total: marbles.length,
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

/**
 * The line under the 3D view. It speaks of the simulation, because the model
 * can lose a marble on a course that works on the table.
 */
export function statusText(r: RouteSummary): { text: string; ok: boolean } | null {
  if (r.starts === 0) return { text: 'No start piece in this course.', ok: false };
  if (r.finished > 0) {
    const text =
      r.total === 1
        ? 'The marble reaches the finish in our simulation.'
        : `${r.finished} of ${r.total} marbles reach the finish in our simulation.`;
    return { text, ok: true };
  }
  if (r.restsIn) {
    return {
      text: `In our simulation the marble rolls to the ${pieceLabel(r.restsIn)} and stops there.`,
      ok: true
    };
  }
  if (r.reason) {
    return {
      text: `Our simulation loses the marble before the finish: ${lowerFirst(r.reason)}`,
      ok: false
    };
  }
  return null;
}

export interface MarbleLine {
  index: number;
  /** "Marble 2" (its place among its start's marbles) or "Released by the Splash,". */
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
        ? `Released by the ${triggerKind ? pieceLabel(triggerKind) : 'piece it waited in'},`
        : `Marble ${(m.run.sequence ?? 0) + 1}`;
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
      outcome = `our simulation loses this marble here: ${lowerFirst(stopReason(run.stop))}`;
    } else {
      outcome = lastKind
        ? `our simulation loses this marble at the ${pieceLabel(lastKind)}`
        : 'does not move';
    }
    return { index, label, outcome, ok };
  });
}

export interface MarbleGroup {
  /** "Start 1", numbered in the order the starts appear. */
  title: string;
  lines: MarbleLine[];
}

/**
 * Marble lines grouped by the start they come from. A released marble goes
 * with the start of the marble that set it free.
 */
export function marbleGroups(data: SceneResponse): MarbleGroup[] {
  const lines = marbleLines(data);
  const origin = (i: number): number => {
    let at = i;
    for (let guard = 0; guard < data.marbles.length; guard++) {
      const by = data.marbles[at]?.run.released_by;
      if (by == null) return data.marbles[at].start;
      at = by;
    }
    return data.marbles[i].start;
  };
  const groups = new Map<number, MarbleLine[]>();
  lines.forEach((line) => {
    const start = origin(line.index);
    groups.set(start, [...(groups.get(start) ?? []), line]);
  });
  return [...groups.values()].map((lines, n) => ({ title: `Start ${n + 1}`, lines }));
}
