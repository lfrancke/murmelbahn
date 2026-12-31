import { SMALL_STACKER, family, isTower, layerCells } from './geometry';
import { pieceLabel } from './names';
import { t } from '$lib/i18n/messages';
import type { Lang } from '$lib/i18n/lang';
import type { Scene } from './types';

/** Stack of stackers in builder terms: "3 large + 1 small stacker". */
export function stackLabel(small: number, lang: Lang = 'en'): string {
  if (small <= 0) return '';
  return t(lang).steps.stack(Math.floor(small / 2), small % 2);
}

/** What a tile without stackers stands on, for "on the base plate". */
function supportLabel(scene: Scene, holder: number, lang: Lang): string {
  const m = t(lang).steps;
  const layer = scene.layers.find((l) => l.id === holder);
  if (layer) {
    return layer.kind === 'BaseLayerPiece' || layer.kind === 'BaseLayer'
      ? m.onThePlate
      : m.onTheLayer;
  }
  if (scene.walls.some((w) => w.balconies.some((b) => b.id === holder))) return m.onTheBalcony;
  const tile = scene.tiles.find((x) => x.retainer === holder);
  return tile ? m.onThePiece(pieceLabel(tile.kind, lang)) : '';
}

/** What a tile stands on: its stackers, and the balcony under them. */
function standsOn(scene: Scene, tile: Scene['tiles'][number], lang: Lang): string {
  const stack = stackLabel(tile.stackers, lang);
  const under = supportLabel(scene, tile.holder, lang);
  const onBalcony =
    scene.tiles.some((x) => x.retainer === tile.holder && x.kind === 'DoubleBalcony') ||
    scene.walls.some((w) => w.balconies.some((b) => b.id === tile.holder));
  if (stack && onBalcony) return `${stack} ${t(lang).steps.on} ${under}`;
  return stack || under;
}

/** Short stack notation for plans: "3L+1S". */
export function stackShort(small: number, lang: Lang = 'en'): string {
  if (small <= 0) return '';
  return t(lang).steps.stackShort(Math.floor(small / 2), small % 2);
}

/** One piece put down in a step, with the stack it stands on. */
export interface Placement {
  /** Tile index, or `-1 - pillar index` for a pillar. */
  tile: number;
  label: string;
  stack: string;
}

/** How many of a piece a step takes. */
export interface Part {
  label: string;
  count: number;
  /** Kind of the piece, for its picture and page. */
  kind?: string;
}

/** Pieces added in one build step, by index into the scene's lists. */
export interface BuildStep {
  title: string;
  placements: Placement[];
  layers: number[];
  tiles: number[];
  pillars: number[];
  walls: number[];
  rails: number[];
  parts: Part[];
}

/** Most pieces placed in one step, so a step fits in one look at the table. */
const STEP_SIZE = 8;

export interface StepOptions {
  /** Most pieces placed in one step. */
  size?: number;
  /**
   * Orders pieces of one height by neighbourhood, and starts a new step after
   * a clear layer, so what stands on it comes later.
   */
  near?: boolean;
}

/** Steps for the full-screen build mode: few pieces, close together. */
export const SMALL_STEPS: StepOptions = { size: 5, near: true };

const hexDistance = (a: [number, number], b: [number, number]) => {
  const [q, r] = [a[0] - b[0], a[1] - b[1]];
  return (Math.abs(q) + Math.abs(r) + Math.abs(q + r)) / 2;
};

/** The tile each end of a rail is attached to: the one in its cell nearest in height. */
function railTiles(scene: Scene, rail: number): number[] {
  return scene.rails[rail].ends.map((e) => {
    let best = -1;
    const at = e.point ? e.point[1] / SMALL_STACKER : 0;
    scene.tiles.forEach((tile, n) => {
      if (tile.cell[0] !== e.cell[0] || tile.cell[1] !== e.cell[1]) return;
      if (family(tile.kind) === 'stacker') return;
      if (best < 0 || Math.abs(tile.level - at) < Math.abs(scene.tiles[best].level - at)) best = n;
    });
    return best;
  });
}

/** Orders runs of equal height so that each piece is close to the one before. */
function byNeighbourhood<T extends { level: number }>(
  items: T[],
  cellOf: (item: T) => [number, number] | null
): T[] {
  const out: T[] = [];
  let last: [number, number] | null = null;
  for (let from = 0; from < items.length;) {
    let to = from;
    while (to < items.length && items[to].level === items[from].level) to++;
    const open = items.slice(from, to);
    while (open.length) {
      let best = 0;
      if (last) {
        const distance = (item: T) => {
          const cell = cellOf(item);
          return cell && last ? hexDistance(cell, last) : 0;
        };
        open.forEach((item, i) => {
          if (distance(item) < distance(open[best])) best = i;
        });
      }
      const [next] = open.splice(best, 1);
      last = cellOf(next) ?? last;
      out.push(next);
    }
    from = to;
  }
  return out;
}

function stackerParts(heights: number[], parts: Map<string, number>, lang: Lang) {
  const m = t(lang).steps;
  for (const h of heights) {
    if (h <= 0) continue;
    if (h % 2 === 1) parts.set(m.smallStacker, (parts.get(m.smallStacker) ?? 0) + 1);
    const large = Math.floor(h / 2);
    if (large > 0) parts.set(m.largeStacker, (parts.get(m.largeStacker) ?? 0) + large);
  }
}

function sorted(parts: Map<string, number>, kinds: Map<string, string>): Part[] {
  return [...parts]
    .map(([label, count]) => ({ label, count, kind: kinds.get(label) }))
    .sort((a, b) => b.count - a.count || a.label.localeCompare(b.label));
}

/**
 * Splits a course into build steps from the bottom up. Base plates come
 * first. Then tiles go in order of height, each with the stacker column
 * under it, at most a handful per step. A clear layer comes in the step
 * with the pillars that carry it, a wall once its first tower stands, and
 * a rail as soon as the tiles at both of its ends are placed.
 */
export function buildSteps(
  scene: Scene,
  lang: Lang = 'en',
  { size = STEP_SIZE, near = false }: StepOptions = {}
): BuildStep[] {
  const m = t(lang).steps;
  const railLabel: Record<string, string> = {
    Short: m.shortRail,
    Medium: m.mediumRail,
    Long: m.longRail
  };
  const kinds = new Map([
    [m.basePlate, 'BaseLayer'],
    [m.smallLayer, 'SmallClearLayer'],
    [m.largeLayer, 'LargeClearLayer'],
    [m.smallStacker, 'StackerSmall'],
    [m.largeStacker, 'Stacker'],
    [m.stackerTower, 'StackerTowerClosed'],
    [m.wall, 'WallMedium'],
    [m.balcony, 'Balcony'],
    [m.shortRail, 'StraightSmall'],
    [m.mediumRail, 'StraightMedium'],
    [m.longRail, 'StraightLarge']
  ]);
  for (const { kind } of [...scene.tiles, ...scene.rails]) {
    const label = pieceLabel(kind, lang);
    if (!kinds.has(label)) kinds.set(label, kind);
  }
  const steps: BuildStep[] = [];
  const empty = (title: string): BuildStep => ({
    title,
    layers: [],
    placements: [],
    tiles: [],
    pillars: [],
    walls: [],
    rails: [],
    parts: []
  });

  const plates = scene.layers
    .map((l, i) => ({ l, i }))
    .filter(({ l }) => l.kind === 'BaseLayerPiece' || l.kind === 'BaseLayer');
  if (plates.length) {
    const first = empty(m.platesTitle);
    first.layers = plates.map(({ i }) => i);
    first.parts = [{ label: m.basePlate, count: plates.length, kind: 'BaseLayer' }];
    steps.push(first);
  }

  // Everything above the plates, in the order a builder reaches its height.
  type Item = { kind: 'tile' | 'layer' | 'pillar' | 'wall'; index: number; level: number };
  let items: Item[] = [
    ...scene.tiles.map((t, index) => ({ kind: 'tile' as const, index, level: t.level })),
    ...scene.pillars.map((p, index) => ({ kind: 'pillar' as const, index, level: p.upper - 0.5 })),
    ...scene.walls.map((w, index) => ({ kind: 'wall' as const, index, level: w.base })),
    ...scene.layers
      .map((l, index) => ({ l, index }))
      .filter(({ l }) => l.kind !== 'BaseLayerPiece' && l.kind !== 'BaseLayer')
      .map(({ l, index }) => ({ kind: 'layer' as const, index, level: l.lower + 0.5 }))
  ].sort((a, b) => a.level - b.level || a.index - b.index);
  if (near)
    items = byNeighbourhood(items, ({ kind, index }) =>
      kind === 'tile'
        ? scene.tiles[index].cell
        : kind === 'pillar'
          ? scene.pillars[index].cell
          : kind === 'layer'
            ? scene.layers[index].cell
            : null
    );

  const placedCells = new Map<string, number>();
  const railDone = new Set<number>();
  const placedTiles = new Set<number>();
  const attached = near ? scene.rails.map((_, i) => railTiles(scene, i)) : [];
  let current = empty('');
  let count = 0;
  const flush = () => {
    if (count === 0) return;
    const parts = new Map<string, number>();
    const columns: number[] = [];
    for (const i of current.tiles) {
      const t = scene.tiles[i];
      const fam = family(t.kind);
      if (fam !== 'stacker' || isTower(t.kind)) {
        const label = isTower(t.kind) ? m.stackerTower : pieceLabel(t.kind, lang);
        parts.set(label, (parts.get(label) ?? 0) + 1);
      }
      columns.push(t.stackers);
    }
    for (const i of current.pillars) columns.push(scene.pillars[i].upper - scene.pillars[i].lower);
    stackerParts(columns, parts, lang);
    for (const i of current.layers) {
      const label = scene.layers[i].kind === 'SmallLayer' ? m.smallLayer : m.largeLayer;
      parts.set(label, (parts.get(label) ?? 0) + 1);
    }
    for (const i of current.walls) {
      parts.set(m.wall, (parts.get(m.wall) ?? 0) + 1);
      const b = scene.walls[i].balconies.length;
      if (b) parts.set(m.balcony, (parts.get(m.balcony) ?? 0) + b);
    }
    for (const i of current.rails) {
      const r = scene.rails[i];
      const label = (r.length && railLabel[r.length]) || pieceLabel(r.kind, lang);
      parts.set(label, (parts.get(label) ?? 0) + 1);
    }
    current.parts = sorted(parts, kinds);
    const tiles: Placement[] = current.tiles
      .filter((i) => family(scene.tiles[i].kind) !== 'stacker' || isTower(scene.tiles[i].kind))
      .map((i) => ({
        tile: i,
        label: pieceLabel(scene.tiles[i].kind, lang),
        stack: standsOn(scene, scene.tiles[i], lang)
      }));
    const pillars: Placement[] = current.pillars.map((i) => ({
      tile: -1 - i,
      label: m.pillar,
      stack: stackLabel(scene.pillars[i].upper - scene.pillars[i].lower, lang)
    }));
    current.placements = near ? [...pillars, ...tiles] : [...tiles, ...pillars];
    const top = Math.max(
      ...current.tiles.map((i) => scene.tiles[i].level),
      ...current.layers.map((i) => scene.layers[i].upper),
      0
    );
    const large = Math.round(top / 2);
    current.title =
      current.layers.length && !current.tiles.length
        ? m.layerTitle
        : top > 1
          ? m.upTo(large)
          : m.ground;
    steps.push(current);
    current = empty('');
    count = 0;
  };

  for (const item of items) {
    if (count >= size || (near && current.layers.length && item.kind !== 'layer')) flush();
    if (item.kind === 'tile') {
      current.tiles.push(item.index);
      placedTiles.add(item.index);
      const t = scene.tiles[item.index];
      placedCells.set(
        `${t.cell[0]},${t.cell[1]}`,
        Math.max(placedCells.get(`${t.cell[0]},${t.cell[1]}`) ?? -99, t.level)
      );
    } else if (item.kind === 'pillar') current.pillars.push(item.index);
    else if (item.kind === 'wall') current.walls.push(item.index);
    else current.layers.push(item.index);
    count += 1;

    // Rails whose two ends now both have a tile.
    scene.rails.forEach((r, i) => {
      if (railDone.has(i)) return;
      if (near) {
        if (item.kind !== 'tile' || !attached[i].includes(item.index)) return;
        if (!attached[i].every((tile) => tile < 0 || placedTiles.has(tile))) return;
        railDone.add(i);
        current.rails.push(i);
        count += 1;
        return;
      }
      const ready = r.ends.every((e) => placedCells.has(`${e.cell[0]},${e.cell[1]}`));
      if (!ready) return;
      const highest = Math.max(...r.ends.map((e) => (e.point ? e.point[1] : 0)));
      const reached = item.level * 0.36 + 1 >= highest || item === items[items.length - 1];
      if (reached) {
        railDone.add(i);
        current.rails.push(i);
      }
    });
  }
  // Rails left over end the build.
  scene.rails.forEach((_, i) => {
    if (railDone.has(i)) return;
    if (near && count >= size) flush();
    current.rails.push(i);
    if (near) count += 1;
  });
  if (current.rails.length && count === 0) count = 1;
  flush();
  return steps;
}

/** One thing to put down in the build mode, to be ticked off. */
export interface StepItem {
  /** Stays the same in every language. */
  key: string;
  /** Number of the piece in the 3D view, for tiles and pillars. */
  number: number | null;
  label: string;
  /** Where it goes: the stack it stands on, or the pieces a rail joins. */
  detail: string;
  /** How many pieces the row stands for. */
  count: number;
  /** Columns to point out in the 3D view, in small stackers. */
  spots: { cell: [number, number]; lower: number; upper: number }[];
}

/**
 * What a step puts down, in building order: pillars, the layers they carry,
 * walls, tiles, then rails. All base plates are one row.
 */
export function stepItems(scene: Scene, step: BuildStep, lang: Lang = 'en'): StepItem[] {
  const m = t(lang).steps;
  const items: StepItem[] = [];
  const isPlate = (i: number) => /^BaseLayer/.test(scene.layers[i].kind);
  const numberOf = new Map(step.placements.map((p, i) => [p.tile, i + 1]));

  const plates = step.layers.filter(isPlate);
  if (plates.length)
    items.push({
      key: 'plates',
      number: null,
      label: m.basePlate,
      detail: '',
      count: plates.length,
      spots: []
    });

  const placed: StepItem[] = step.placements.map((p, i) => {
    const onStack = p.stack ? `${p.tile < 0 ? m.of : m.on} ${p.stack}` : '';
    const spot =
      p.tile < 0
        ? scene.pillars[-1 - p.tile]
        : {
            cell: scene.tiles[p.tile].cell,
            lower: scene.tiles[p.tile].level - scene.tiles[p.tile].stackers,
            upper: scene.tiles[p.tile].level + 3
          };
    return {
      key: p.tile < 0 ? `p${-1 - p.tile}` : `t${p.tile}`,
      number: i + 1,
      label: p.label,
      detail: onStack,
      count: 1,
      spots: [{ cell: spot.cell, lower: spot.lower, upper: spot.upper }]
    };
  });
  items.push(...placed.filter((i) => i.key.startsWith('p')));

  for (const i of step.layers.filter((l) => !isPlate(l))) {
    const layer = scene.layers[i];
    items.push({
      key: `l${i}`,
      number: null,
      label: layer.kind === 'SmallLayer' ? m.smallLayer : m.largeLayer,
      detail: m.onPillars,
      count: 1,
      spots: layerCells(layer.kind, layer.cell, new Set()).cells.map((cell) => ({
        cell,
        lower: layer.lower,
        upper: layer.upper
      }))
    });
  }
  for (const i of step.walls) {
    const balconies = scene.walls[i].balconies.length;
    items.push({
      key: `w${i}`,
      number: null,
      label: m.wall,
      detail: balconies ? m.withBalconies(balconies) : '',
      count: 1 + balconies,
      spots: []
    });
  }
  items.push(...placed.filter((i) => i.key.startsWith('t')));

  for (const i of step.rails) {
    const rail = scene.rails[i];
    const lengths: Record<string, string> = {
      Short: m.shortRail,
      Medium: m.mediumRail,
      Long: m.longRail
    };
    const length = rail.length ? lengths[rail.length] : undefined;
    const ends = railTiles(scene, i);
    const name = (n: number) => {
      if (n < 0) return '?';
      const number = numberOf.get(n);
      const label = pieceLabel(scene.tiles[n].kind, lang);
      return number ? `${label} (${number})` : label;
    };
    items.push({
      key: `r${i}`,
      number: null,
      label: length ?? pieceLabel(rail.kind, lang),
      detail: ends.length === 2 ? m.between(name(ends[0]), name(ends[1])) : '',
      count: 1,
      spots: ends
        .filter((n) => n >= 0)
        .map((n) => ({
          cell: scene.tiles[n].cell,
          lower: scene.tiles[n].level,
          upper: scene.tiles[n].level + 3
        }))
    });
  }
  return items;
}

/** All parts of a course, added up over its steps. */
export function allParts(steps: BuildStep[]): Part[] {
  const parts = new Map<string, number>();
  const kinds = new Map<string, string>();
  for (const s of steps)
    for (const p of s.parts) {
      parts.set(p.label, (parts.get(p.label) ?? 0) + p.count);
      if (p.kind) kinds.set(p.label, p.kind);
    }
  return sorted(parts, kinds);
}
