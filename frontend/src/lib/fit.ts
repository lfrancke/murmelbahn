import type { Inventory, Parts } from './inventory';
import { buildSteps } from './scene/steps';
import type { Lang } from './i18n/lang';
import type { Marble, Scene, SceneResponse } from './scene/types';

/** One piece replaced by another, or left out. */
export interface Swap {
  from: string;
  /** Other pieces that go together with `from`, with their number. */
  also?: [string, number][];
  /** Missing for a piece that is left out. */
  to?: string;
  /** Pieces of `from` and `to`: seven large stackers stand in for a tower. */
  counts: [number, number];
  /** Where the new piece is in the scene's tiles, or its rails. */
  tile?: number;
  rail?: number;
}

/** A course changed to need fewer pieces the visitor lacks. */
export interface Fit {
  code: string;
  title: string;
  /** `unchecked`: the simulation cannot run the course, so nothing was tried. */
  status: 'ready' | 'partly' | 'nothing' | 'unchecked';
  swaps: Swap[];
  parts: Parts;
  scene: Scene;
  marbles: Marble[];
  /** The server ran out of time and may know more on another try. */
  truncated?: boolean;
}

export type FitFailure = 'busy' | 'tooMany' | 'failed';

/** Asks the backend which missing pieces of a course the inventory can replace. */
export async function requestFit(
  code: string,
  inv: Inventory,
  fetcher: typeof fetch = fetch
): Promise<{ fit: Fit } | { failure: FitFailure }> {
  try {
    const res = await fetcher('/api/generate/fit', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        code,
        inventory: { sets: inv.sets, corrections: inv.corrections }
      })
    });
    if (res.ok) return { fit: (await res.json()) as Fit };
    if (res.status === 503) return { failure: 'busy' };
    return { failure: res.status === 429 ? 'tooMany' : 'failed' };
  } catch {
    return { failure: 'failed' };
  }
}

/** The same replacement in several places, as one line. */
export interface SwapLine {
  /** What is taken out, with the number of each. */
  from: [string, number][];
  to?: string;
  /** How many of `to`. */
  count: number;
  /** Building steps of the changed course, from 1. */
  steps: number[];
}

/** Swaps of one kind together, the ones that need most pieces first. */
export function swapLines(fit: Fit, lang: Lang): SwapLine[] {
  const steps = buildSteps(fit.scene, lang);
  const lines = new Map<string, SwapLine>();
  for (const { from, also = [], to, counts, tile, rail } of fit.swaps) {
    const out: [string, number][] = [[from, counts[0]], ...also];
    const key = `${out.map(([piece]) => piece).join('+')}>${to ?? ''}`;
    const line = lines.get(key) ?? {
      from: out.map(([piece]) => [piece, 0]),
      to,
      count: 0,
      steps: []
    };
    line.from = line.from.map(([piece, n], i) => [piece, n + out[i][1]]);
    line.count += counts[1];
    const step = steps.findIndex(
      (s) =>
        (tile !== undefined && s.tiles.includes(tile)) ||
        (rail !== undefined && s.rails.includes(rail))
    );
    if (step >= 0 && !line.steps.includes(step + 1)) line.steps.push(step + 1);
    lines.set(key, line);
  }
  return [...lines.values()]
    .map((l) => ({ ...l, steps: l.steps.sort((a, b) => a - b) }))
    .sort((a, b) => b.from[0][1] - a.from[0][1]);
}

/** The changed course in the form the 3D view and the steps take. */
export function fitScene(fit: Fit): SceneResponse {
  return { code: fit.code, title: fit.title, scene: fit.scene, marbles: fit.marbles };
}
