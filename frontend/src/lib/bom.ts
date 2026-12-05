import type { Bom } from './api';
import { pieceLabel } from './scene/names';

export interface BomRow {
  label: string;
  count: number;
}
export interface BomSection {
  title: string;
  rows: BomRow[];
}

function rows(map: Record<string, number>): BomRow[] {
  // Variants of one product (such as the trampoline settings) share a name
  // and count as one row.
  const merged = new Map<string, number>();
  for (const [kind, count] of Object.entries(map)) {
    if (count > 0) merged.set(pieceLabel(kind), (merged.get(pieceLabel(kind)) ?? 0) + count);
  }
  return [...merged]
    .map(([label, count]) => ({ label, count }))
    .sort((a, b) => b.count - a.count || a.label.localeCompare(b.label));
}

/** Pieces that only lift other pieces: stackers, towers, holders. */
const HEIGHT = new Set([
  'Stacker',
  'StackerSmall',
  'LightStacker',
  'LightStackerSmall',
  'StackerAngled',
  'StackerTowerClosed',
  'StackerTowerOpened',
  'LightBase',
  'KstHs5',
  'KstHs20'
]);

const WALL_NAMES: Record<string, string> = {
  StraightSmall: 'Short Wall',
  StraightMedium: 'Medium Wall',
  StraightLarge: 'Long Wall'
};

function pick(map: Record<string, number>, keep: (kind: string) => boolean) {
  return Object.fromEntries(Object.entries(map).filter(([kind]) => keep(kind)));
}

/**
 * The parts list in the groups a builder sorts the box by: track and action
 * pieces, what gives height, plates and layers, rails, walls and balconies.
 */
export function bomSections(bom: Bom): BomSection[] {
  const sections: BomSection[] = [];
  const add = (title: string, r: BomRow[]) => {
    if (r.length) sections.push({ title, rows: r });
  };
  add(
    'Track and action pieces',
    rows(pick(bom.tiles, (k) => !HEIGHT.has(k) && k !== 'DoubleBalcony'))
  );
  add('Height', rows(pick(bom.tiles, (k) => HEIGHT.has(k))));
  add('Plates and layers', rows(bom.layers));
  const straight: BomRow[] = [
    { label: 'Short Rail', count: bom.rails_small },
    { label: 'Medium Rail', count: bom.rails_medium },
    { label: 'Long Rail', count: bom.rails_large }
  ].filter((r) => r.count > 0);
  add(
    'Rails',
    [...straight, ...rows(bom.rails)].sort(
      (a, b) => b.count - a.count || a.label.localeCompare(b.label)
    )
  );
  const walls: BomRow[] = Object.entries(bom.walls)
    .filter(([, n]) => n > 0)
    .map(([kind, count]) => ({ label: WALL_NAMES[kind] ?? pieceLabel(kind), count }));
  if (bom.balconies > 0) walls.push({ label: 'Balcony', count: bom.balconies });
  const double = bom.tiles.DoubleBalcony ?? 0;
  if (double > 0) walls.push({ label: pieceLabel('DoubleBalcony'), count: double });
  add('Walls and balconies', walls);
  if (bom.connectors > 0)
    add('Connectors', [{ label: 'SkyTrax Connector', count: bom.connectors }]);
  return sections;
}
