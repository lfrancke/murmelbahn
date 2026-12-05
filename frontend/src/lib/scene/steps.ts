import { family, isTower } from './geometry';
import { pieceLabel } from './names';
import type { Scene } from './types';

/** Stack of stackers in builder terms: "3 large + 1 small stacker". */
export function stackLabel(small: number): string {
  if (small <= 0) return '';
  const large = Math.floor(small / 2);
  const parts = [];
  if (large) parts.push(`${large} large`);
  if (small % 2) parts.push('1 small');
  return `${parts.join(' + ')} ${large + (small % 2) === 1 ? 'stacker' : 'stackers'}`;
}

/** What a tile without stackers stands on, for "on the base plate". */
function supportLabel(scene: Scene, holder: number): string {
  const layer = scene.layers.find((l) => l.id === holder);
  if (layer) {
    return layer.kind === 'BaseLayerPiece' || layer.kind === 'BaseLayer'
      ? 'the base plate'
      : 'the clear layer';
  }
  if (scene.walls.some((w) => w.balconies.some((b) => b.id === holder))) return 'the balcony';
  const tile = scene.tiles.find((t) => t.retainer === holder);
  return tile ? `the ${pieceLabel(tile.kind)}` : '';
}

/** Short stack notation for plans: "3L+1S". */
export function stackShort(small: number): string {
  if (small <= 0) return '';
  const large = Math.floor(small / 2);
  return [large ? `${large}L` : '', small % 2 ? '1S' : ''].filter(Boolean).join('+');
}

/** One piece put down in a step, with the stack it stands on. */
export interface Placement {
  /** Tile index, or `-1 - pillar index` for a pillar. */
  tile: number;
  label: string;
  stack: string;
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
  parts: { label: string; count: number }[];
}

/** Most pieces placed in one step, so a step fits in one look at the table. */
const STEP_SIZE = 8;

const RAIL_LABEL: Record<string, string> = {
  Short: 'Short rail',
  Medium: 'Medium rail',
  Long: 'Long rail'
};

function stackerParts(heights: number[], parts: Map<string, number>) {
  for (const h of heights) {
    if (h <= 0) continue;
    if (h % 2 === 1) parts.set('Small stacker', (parts.get('Small stacker') ?? 0) + 1);
    const large = Math.floor(h / 2);
    if (large > 0) parts.set('Large stacker', (parts.get('Large stacker') ?? 0) + large);
  }
}

function sorted(parts: Map<string, number>) {
  return [...parts]
    .map(([label, count]) => ({ label, count }))
    .sort((a, b) => b.count - a.count || a.label.localeCompare(b.label));
}

/**
 * Splits a course into build steps from the bottom up. Base plates come
 * first. Then tiles go in order of height, each with the stacker column
 * under it, at most a handful per step. A clear layer comes in the step
 * with the pillars that carry it, a wall once its first tower stands, and
 * a rail as soon as the tiles at both of its ends are placed.
 */
export function buildSteps(scene: Scene): BuildStep[] {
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
    const first = empty('Lay out the base plates');
    first.layers = plates.map(({ i }) => i);
    first.parts = [{ label: 'Base plate', count: plates.length }];
    steps.push(first);
  }

  // Everything above the plates, in the order a builder reaches its height.
  type Item = { kind: 'tile' | 'layer' | 'pillar' | 'wall'; index: number; level: number };
  const items: Item[] = [
    ...scene.tiles.map((t, index) => ({ kind: 'tile' as const, index, level: t.level })),
    ...scene.pillars.map((p, index) => ({ kind: 'pillar' as const, index, level: p.upper - 0.5 })),
    ...scene.walls.map((w, index) => ({ kind: 'wall' as const, index, level: w.base })),
    ...scene.layers
      .map((l, index) => ({ l, index }))
      .filter(({ l }) => l.kind !== 'BaseLayerPiece' && l.kind !== 'BaseLayer')
      .map(({ l, index }) => ({ kind: 'layer' as const, index, level: l.lower + 0.5 }))
  ].sort((a, b) => a.level - b.level || a.index - b.index);

  const placedCells = new Map<string, number>();
  const railDone = new Set<number>();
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
        const label = isTower(t.kind) ? 'Stacker tower' : pieceLabel(t.kind);
        parts.set(label, (parts.get(label) ?? 0) + 1);
      }
      columns.push(t.stackers);
    }
    for (const i of current.pillars) columns.push(scene.pillars[i].upper - scene.pillars[i].lower);
    stackerParts(columns, parts);
    for (const i of current.layers) {
      const label =
        scene.layers[i].kind === 'SmallLayer' ? 'Small clear level' : 'Large clear level';
      parts.set(label, (parts.get(label) ?? 0) + 1);
    }
    for (const i of current.walls) {
      parts.set('Wall', (parts.get('Wall') ?? 0) + 1);
      const b = scene.walls[i].balconies.length;
      if (b) parts.set('Balcony', (parts.get('Balcony') ?? 0) + b);
    }
    for (const i of current.rails) {
      const r = scene.rails[i];
      const label = (r.length && RAIL_LABEL[r.length]) || pieceLabel(r.kind);
      parts.set(label, (parts.get(label) ?? 0) + 1);
    }
    current.parts = sorted(parts);
    current.placements = current.tiles
      .filter((i) => family(scene.tiles[i].kind) !== 'stacker' || isTower(scene.tiles[i].kind))
      .map((i) => ({
        tile: i,
        label: pieceLabel(scene.tiles[i].kind),
        stack: stackLabel(scene.tiles[i].stackers) || supportLabel(scene, scene.tiles[i].holder)
      }))
      .concat(
        current.pillars.map((i) => ({
          tile: -1 - i,
          label: 'Pillar',
          stack: stackLabel(scene.pillars[i].upper - scene.pillars[i].lower)
        }))
      );
    const top = Math.max(
      ...current.tiles.map((i) => scene.tiles[i].level),
      ...current.layers.map((i) => scene.layers[i].upper),
      0
    );
    const large = Math.round(top / 2);
    current.title =
      current.layers.length && !current.tiles.length
        ? 'Clear layer on its pillars'
        : top > 1
          ? `Up to ${large} stackers high`
          : 'On the base plates';
    steps.push(current);
    current = empty('');
    count = 0;
  };

  for (const item of items) {
    if (count >= STEP_SIZE) flush();
    if (item.kind === 'tile') {
      current.tiles.push(item.index);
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
    if (!railDone.has(i)) current.rails.push(i);
  });
  if (current.rails.length && count === 0) count = 1;
  flush();
  return steps;
}
