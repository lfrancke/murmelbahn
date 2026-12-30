import {
  checkCourse,
  SUBSTITUTES,
  UNKNOWN_PART,
  type IndexedCourse,
  type Parts
} from '$lib/inventory';

export interface BoxesFor {
  /** Boxes to add, with how many of each. Empty when no box has a missing piece. */
  boxes: { id: string; count: number }[];
  /** Whether it is certain that fewer boxes are not enough. */
  fewest: boolean;
  /** Missing pieces that come in none of the boxes. */
  nowhere: [string, number][];
}

/** Search steps before settling for a good answer. About 0.1 s on a desktop computer. */
const MAX_STEPS = 1000;
/** Weighs more than the pieces of any choice of boxes. */
const NOT_SOLD = 1_000_000;

/**
 * The fewest boxes that make `course` buildable for someone who has `have`.
 * Among equally few, boxes that are still sold win, then those with the
 * fewest pieces.
 */
export function boxesFor(
  have: Parts,
  course: IndexedCourse,
  allContents: Record<string, Parts>,
  isSold: (id: string) => boolean
): BoxesFor {
  // Only pieces this course can use matter, which keeps every step cheap.
  const usable = new Set(
    Object.keys(course.parts).flatMap((part) => [
      part,
      ...(SUBSTITUTES[part] ?? []).map(([other]) => other)
    ])
  );
  const only = (parts: Parts): Parts =>
    Object.fromEntries(Object.entries(parts).filter(([part, n]) => n > 0 && usable.has(part)));
  const contents = Object.fromEntries(
    Object.entries(allContents).map(([id, parts]) => [id, only(parts)])
  );
  have = only(have);
  /** Pieces of a box that count towards `part`, stand-ins included. */
  const worth = (box: Parts, part: string) =>
    (SUBSTITUTES[part] ?? []).reduce(
      (sum, [other, per]) => sum + (box[other] ?? 0) / per,
      box[part] ?? 0
    );
  const ids = Object.keys(contents);
  const missing = checkCourse(have, course).missing;
  const nowhere = missing.filter(
    ([part]) => part === UNKNOWN_PART || !ids.some((id) => worth(contents[id], part) > 0)
  );
  const lost = new Set(nowhere.map(([part]) => part));
  const wanted = missing.filter(([part]) => !lost.has(part));
  if (wanted.length === 0) return { boxes: [], fewest: true, nowhere };

  const price = new Map(
    ids.map((id) => [
      id,
      (isSold(id) ? 0 : NOT_SOLD) + Object.values(allContents[id]).reduce((a, b) => a + b, 0)
    ])
  );
  /** Pieces that are missing, and what can stand in for them. */
  const needed = [
    ...new Set(wanted.flatMap(([p]) => [p, ...(SUBSTITUTES[p] ?? []).map(([other]) => other)]))
  ];
  const helps = ids.filter((id) => wanted.some(([part]) => worth(contents[id], part) > 0));
  // A box is left out when a cheaper one has at least as much of everything.
  const useful = helps.filter(
    (id, i) =>
      !helps.some(
        (other, k) =>
          other !== id &&
          needed.every((part) => (contents[other][part] ?? 0) >= (contents[id][part] ?? 0)) &&
          (price.get(other)! < price.get(id)! || (price.get(other) === price.get(id) && k < i))
      )
  );
  const most = new Map(
    wanted.map(([part]) => [part, Math.max(...useful.map((id) => worth(contents[id], part)))])
  );
  const cost = (chosen: string[]) => chosen.reduce((sum, id) => sum + price.get(id)!, 0);
  const withBox = (parts: Parts, id: string) => {
    const next = { ...parts };
    for (const [part, n] of Object.entries(contents[id])) next[part] = (next[part] ?? 0) + n;
    return next;
  };
  const stillMissing = (parts: Parts) =>
    checkCourse(parts, course).missing.filter(([part]) => !lost.has(part));
  const total = (open: [string, number][]) => open.reduce((sum, [, n]) => sum + n, 0);
  /** Boxes that are needed at the very least. A spare small stacker can save one piece. */
  const atLeast = (open: [string, number][]) =>
    Math.max(
      ...open.map(([part, n]) =>
        Math.max(1, Math.ceil((SUBSTITUTES[part] ? n - 1 : n) / most.get(part)!))
      )
    );

  // A quick answer first: always the box that closes the largest gap.
  let quick: string[] = [];
  for (let parts = have, open = wanted; open.length > 0; open = stillMissing(parts)) {
    const best = useful
      .filter((id) => open.some(([part]) => worth(contents[id], part) > 0))
      .map((id) => ({ id, left: total(stillMissing(withBox(parts, id))) }))
      .sort((a, b) => a.left - b.left || price.get(a.id)! - price.get(b.id)!)[0];
    // A single small stacker closes no gap yet, but two of them do.
    quick.push(best.id);
    parts = withBox(parts, best.id);
    if (quick.length > 200) return { boxes: [], fewest: false, nowhere: missing };
  }
  for (const id of [...quick]) {
    const without = quick.toSpliced(quick.indexOf(id), 1);
    if (stillMissing(without.reduce(withBox, have)).length === 0) quick = without;
  }

  let steps = 0;
  let best = null as string[] | null;
  const seen = new Set<string>();
  /** Goes through the boxes with the piece that comes in the fewest of them. */
  function search(parts: Parts, open: [string, number][], chosen: string[], limit: number) {
    if (open.length === 0) {
      if (!best || cost(chosen) < cost(best)) best = chosen;
      return;
    }
    if (chosen.length + atLeast(open) > limit || steps > MAX_STEPS) return;
    const key = chosen.toSorted().join();
    if (seen.has(key)) return;
    seen.add(key);
    const ways = open.map(([part]) => useful.filter((id) => worth(contents[id], part) > 0));
    const fewestWays = ways.reduce((a, b) => (b.length < a.length ? b : a));
    for (const id of fewestWays) {
      steps += 1;
      const next = withBox(parts, id);
      search(next, stillMissing(next), [...chosen, id], limit);
    }
  }
  let fewest = false;
  for (let limit = atLeast(wanted); !best && steps <= MAX_STEPS; limit++) {
    // Every smaller number of boxes has been ruled out by now.
    fewest = true;
    if (limit === quick.length) best = quick;
    seen.clear();
    search(have, wanted, [], limit);
    if (!best && steps > MAX_STEPS) fewest = false;
  }
  const chosen = best ?? quick;
  const counts = new Map<string, number>();
  for (const id of chosen) counts.set(id, (counts.get(id) ?? 0) + 1);
  return { boxes: [...counts].map(([id, count]) => ({ id, count })), fewest, nowhere };
}
