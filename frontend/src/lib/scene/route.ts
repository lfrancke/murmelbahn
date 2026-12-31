import { pieceLabel } from './names';
import { t } from '$lib/i18n/messages';
import type { Lang } from '$lib/i18n/lang';
import type { SceneResponse, Stop, Verdict } from './types';

export interface RouteSummary {
  /** Marbles that reach a finish, released marbles included. */
  finished: number;
  /** All marbles the simulation rolls, released marbles included. */
  total: number;
  /** Marbles whose job is to set others free (Cannon, Splash, Zipline). */
  triggers: number;
  /**
   * Marbles that stay where the course ends, at rest or in an endless loop,
   * and those that wait in a piece for others.
   */
  resting: number;
  /** Marbles that start at a start piece. */
  starts: number;
  /** Where a marble comes to rest on purpose, when none finishes. */
  restsIn: string | null;
  /** A marble goes round a battery driven loop for good. */
  endless: boolean;
  /** Why the furthest marble stops, when none finishes or rests on purpose. */
  reason: string | null;
  /** At least one marble moves past its start, so there is something to roll. */
  rollable: boolean;
  /** Why the course does not run to the end, when the course itself is to blame. */
  courseReason: string | null;
}

/**
 * A sentence for a course that cannot run to the end as built, or null when
 * the verdict blames the simulation.
 */
export function courseReason(v: Verdict | undefined, lang: Lang = 'en'): string | null {
  if (!v || v.blame !== 'course') return null;
  const m = t(lang).route;
  const piece = pieceLabel(v.kind ?? '', lang);
  switch (v.reason) {
    case 'NoStart':
      return m.noStart;
    case 'NothingAtStart':
      return m.nothingAtStart;
    case 'NoFinish':
      return m.noFinish;
    case 'OpenEnd':
      return m.openEnd(piece);
    case 'RailToNowhere':
      return m.railToNowhere;
    case 'NothingBelow':
      return m.nothingBelow(piece);
    case 'Collision':
      return m.marblesCollide;
    case 'StuckOnTrampoline':
      return m.stuckOnTrampoline(piece);
    case 'CannonFired':
      return m.cannonFired;
    case 'Waiting':
      return m.waiting(piece);
    case 'ThrowMisses':
      return m.throwMisses(piece);
    default:
      return null;
  }
}

/** A sentence saying why a marble stops, for the course page. */
export function stopReason(stop: Stop, lang: Lang = 'en'): string {
  const m = t(lang).route;
  switch (stop.reason) {
    case 'RailEnd':
      return m.railEnd;
    case 'Fall':
      return m.fall;
    case 'Loop':
      return m.loop;
    case 'NotModelled':
      return m.notModelled(pieceLabel(stop.kind, lang));
    case 'NothingAttached':
      return m.nothingAttached;
    case 'HeightMismatch':
      return m.heightMismatch;
    case 'TooSlow':
      return m.tooSlow;
    case 'RestBeforeFinish':
      return m.restBeforeFinish(pieceLabel(stop.kind, lang));
    case 'Waiting':
      return m.waiting(pieceLabel(stop.kind, lang));
    case 'Collision':
      return m.collision(stop.with + 1);
    case 'StuckOnTrampoline':
      return m.stuckOnTrampoline(pieceLabel(stop.kind, lang));
    default:
      return m.stops;
  }
}

export function routeSummary(data: SceneResponse, lang: Lang = 'en'): RouteSummary {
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
  const endless = marbles.some((m) => m.run.outcome === 'Looped' && !m.run.stop);
  const waits = (m: (typeof marbles)[number]) => m.run.stop?.reason === 'Waiting';
  const longest = marbles
    .filter((m) => !waits(m))
    .sort((a, b) => b.run.steps.length - a.run.steps.length)[0];
  const stop = longest?.run.stop;
  return {
    finished,
    total: marbles.length,
    triggers: marbles.filter((m) => m.run.outcome === 'Released').length,
    resting: marbles.filter(
      (m) => ((m.run.outcome === 'Rest' || m.run.outcome === 'Looped') && !m.run.stop) || waits(m)
    ).length,
    starts,
    restsIn: finished === 0 ? lastKind(resting) : null,
    endless,
    reason:
      finished === 0 && !resting && !endless
        ? stop
          ? stopReason(stop, lang)
          : longest
            ? t(lang).route.stopsAt(pieceLabel(lastKind(longest) ?? '', lang))
            : null
        : null,
    rollable: marbles.some((m) => m.run.steps.length > 1),
    courseReason: courseReason(data.verdict, lang)
  };
}

/** How a course does as a whole: every marble, some of them, or none. */
export type Result = 'all' | 'some' | 'none';

/** Counts of a course's marbles, from the scene or from the course list. */
export interface MarbleCounts {
  total: number;
  finished: number;
  /** Marbles that finish, set others free, or stay where the course ends. */
  done?: number;
  /** At least one marble gets to where the course ends. */
  complete: boolean;
}

/**
 * The verdict on a course, worded the same wherever it shows. Null when no
 * marble gets to the end, which needs a reason instead.
 */
export function courseResult(
  c: MarbleCounts,
  lang: Lang = 'en',
  short = false
): { text: string; result: Result } | null {
  const m = t(lang).route;
  if (!c.complete && c.finished === 0) return null;
  const lost = c.done === undefined ? null : c.total - c.done;
  const result: Result = lost === 0 || c.finished === c.total ? 'all' : 'some';
  if (short) {
    const s = m.short;
    if (c.finished === 0) return { text: s.ends, result };
    if (c.finished === c.total) return { text: c.total === 1 ? s.one : s.all(c.total), result };
    return { text: lost === 0 ? s.kept : s.some(c.finished, c.total), result };
  }
  if (c.finished === 0) return { text: m.endsElsewhere, result };
  if (c.finished === c.total)
    return { text: c.total === 1 ? m.oneFinishes : m.allFinish(c.total), result };
  if (lost === 0) return { text: m.noneLost(c.total, c.finished), result };
  return { text: m.someFinish(c.finished, c.total, lost), result };
}

/**
 * The line under the 3D view. It speaks of the simulation, because the model
 * can lose a marble on a course that works on the table.
 */
export function statusText(
  r: RouteSummary,
  lang: Lang = 'en'
): { text: string; result: Result } | null {
  const m = t(lang).route;
  if (r.finished === 0 && !r.restsIn && !r.endless && r.courseReason)
    return { text: r.courseReason, result: 'none' };
  if (r.starts === 0) return { text: m.noStart, result: 'none' };
  const counts = {
    total: r.total,
    finished: r.finished,
    done: r.finished + r.triggers + r.resting,
    complete: !!r.restsIn || r.endless
  };
  const verdict = courseResult(counts, lang);
  if (verdict && r.finished > 0) return verdict;
  if (verdict && r.restsIn)
    return { text: m.restsIn(pieceLabel(r.restsIn, lang)), result: verdict.result };
  if (r.endless) return { text: m.endless, result: 'all' };
  if (r.reason) return { text: m.lost(lowerFirst(r.reason, lang)), result: 'none' };
  return null;
}

export interface MarbleLine {
  index: number;
  /** "Marble 2", counted over the whole course, or "Released by the Splash,". */
  label: string;
  /** What happens to the marble, as a sentence fragment after the label. */
  outcome: string;
  ok: boolean;
}

/** German keeps the capital of a sentence's first noun ("Die Kugel" stays). */
function lowerFirst(s: string, lang: Lang = 'en'): string {
  if (lang === 'de') return s;
  return s.charAt(0).toLowerCase() + s.slice(1);
}

/** One line per marble: who it is and how its run ends. */
export function marbleLines(data: SceneResponse, lang: Lang = 'en'): MarbleLine[] {
  const msg = t(lang).route;
  return data.marbles.map((m, index) => {
    const by = m.run.released_by;
    const trigger = by != null ? data.marbles[by] : undefined;
    const triggerTile = trigger?.run.steps[trigger.run.steps.length - 1];
    const triggerKind = triggerTile ? data.scene.tiles[triggerTile.tile]?.kind : undefined;
    const label =
      by != null
        ? triggerKind
          ? msg.releasedBy(pieceLabel(triggerKind, lang))
          : msg.releasedByUnknown
        : msg.marbleN(index + 1);
    const last = m.run.steps[m.run.steps.length - 1];
    const lastKind = last ? data.scene.tiles[last.tile]?.kind : undefined;
    const run = m.run;
    let outcome: string;
    let ok = false;
    const lastName = lastKind ? pieceLabel(lastKind, lang) : msg.piece;
    if (run.outcome === 'Finished') {
      outcome = msg.reachesFinish;
      ok = true;
    } else if (run.outcome === 'Released') {
      outcome = msg.setsFree(lastName);
      ok = true;
    } else if (run.outcome === 'Rest' && last?.waits) {
      outcome = msg.waitsIn(lastName);
      ok = true;
    } else if (run.outcome === 'Rest' && !run.stop) {
      outcome = msg.comesToRest(lastName);
      ok = true;
    } else if (run.outcome === 'Looped' && !run.stop) {
      outcome = msg.goesRound;
      ok = true;
    } else if (run.stop) {
      outcome = msg.losesHere(lowerFirst(stopReason(run.stop, lang), lang));
    } else {
      outcome = lastKind ? msg.losesAt(lastName) : msg.doesNotMove;
    }
    return { index, label, outcome, ok };
  });
}

export interface MarbleResult {
  /** What happens, with the number of marbles when it is more than one. */
  text: string;
  ok: boolean;
  /** Positions of the marbles in the scene. */
  marbles: number[];
}

/** The marbles by what happens to them, each result once. */
export function marbleResults(data: SceneResponse, lang: Lang = 'en'): MarbleResult[] {
  const m = t(lang).route;
  const results = new Map<string, { lines: MarbleLine[]; released: boolean }>();
  for (const line of marbleLines(data, lang)) {
    const released = data.marbles[line.index].run.released_by != null;
    const key = released ? `${line.label} ${line.outcome}` : line.outcome;
    const result = results.get(key) ?? { lines: [], released };
    result.lines.push(line);
    results.set(key, result);
  }
  return [...results].map(([sentence, { lines, released }]) => {
    const n = lines.length;
    const text =
      n > 1 && !released && lines[0].outcome === m.reachesFinish
        ? m.reachFinish(n)
        : n > 1
          ? `${n}× ${sentence.charAt(0).toLowerCase()}${sentence.slice(1)}`
          : sentence.charAt(0).toUpperCase() + sentence.slice(1);
    return { text, ok: lines[0].ok, marbles: lines.map((l) => l.index) };
  });
}
