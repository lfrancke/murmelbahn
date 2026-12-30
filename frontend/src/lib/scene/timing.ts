/**
 * When each marble of the 3D view sets off and where it pauses. All marbles
 * roll at one speed, so times are distances: how far a marble that never
 * stops would have rolled since the start.
 */

export interface Stay {
  /** How far along its way the marble waits. */
  at: number;
  tile: number;
  /** When the marble comes to the piece in the simulation, to tell its visits apart. */
  time: number;
  /** The marble whose arrival sends this one on, or null when none does. */
  until: number | null;
}

export interface Rolling {
  start: number;
  /** The marble that sets this one free. */
  releasedBy: number | null;
  /** Leaves once the marble before it from the same start is on its way. */
  follows: boolean;
  total: number;
  stays: Stay[];
}

export interface Timing {
  delay: number;
  pauses: { at: number; length: number }[];
  end: number;
}

export function timing(marbles: Rolling[], gap: number): Timing[] {
  const delays = new Map<number, number>();
  const lengths = new Map<Stay, number>();

  /** When marble `i` has rolled `d`, before any pause it makes there. */
  const clock = (i: number, d: number): number =>
    marbles[i].stays.filter((s) => s.at < d).reduce((sum, s) => sum + pause(i, s), delay(i) + d);

  const pause = (i: number, stay: Stay): number => {
    const known = lengths.get(stay);
    if (known !== undefined) return known;
    let length = 0;
    if (stay.until !== null && stay.until !== i) {
      const push = arrival(stay.until, stay);
      if (push) length = Math.max(0, clock(stay.until, push.at) - clock(i, stay.at));
    }
    lengths.set(stay, length);
    return length;
  };

  const arrival = (i: number, stay: Stay): Stay | undefined =>
    marbles[i].stays.find((s) => s.tile === stay.tile && s.time >= stay.time);

  const delay = (i: number): number => {
    const known = delays.get(i);
    if (known !== undefined) return known;
    const m = marbles[i];
    let value: number;
    if (m.releasedBy !== null) {
      value = clock(m.releasedBy, marbles[m.releasedBy].total);
    } else if (m.follows) {
      const before = marbles.findLastIndex(
        (o, k) => k < i && o.start === m.start && o.releasedBy === null
      );
      // A marble that waits may wait for this one.
      const way = marbles[before].stays[0]?.at ?? marbles[before].total;
      value = clock(before, way) + gap;
    } else {
      value = pressed(m.start);
    }
    delays.set(i, value);
    return value;
  };

  /**
   * When a start is pressed: at once, unless one of its marbles pushes on a
   * marble of an earlier start, which has to be there by then.
   */
  const pressed = (start: number): number => {
    let at = 0;
    marbles.forEach((o, k) => {
      const stay = o.stays[0];
      if (!stay || stay.until === null || o.releasedBy !== null || o.start === start) return;
      const pusher = marbles[stay.until];
      if (stay.until < k || pusher.start !== start || pusher.releasedBy !== null) return;
      const push = arrival(stay.until, stay);
      if (push) at = Math.max(at, clock(k, stay.at) + gap - push.at);
    });
    return at;
  };

  return marbles.map((m, i) => ({
    delay: delay(i),
    pauses: m.stays.map((s) => ({ at: s.at, length: pause(i, s) })),
    end: clock(i, m.total)
  }));
}

/** When a marble comes to `at` on its way, the reverse of `progress`. */
export function reached(t: Timing, at: number): number {
  return t.pauses.reduce((sum, p) => sum + (p.at < at ? p.length : 0), t.delay + at);
}

/** How far along its way a marble is when `now` has passed. */
export function progress(t: Timing, total: number, now: number): number {
  let d = now - t.delay;
  for (const p of t.pauses) if (d > p.at) d = Math.max(p.at, d - p.length);
  return Math.max(0, Math.min(d, total));
}
