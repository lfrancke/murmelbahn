import type { Bom } from './api';
import { pieceLabel } from './scene/names';
import { t } from './i18n/messages';
import type { Lang } from './i18n/lang';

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
 * Rows keep the English product name, which piece pages are addressed by;
 * pages translate it on display.
 */
export function bomSections(bom: Bom, lang: Lang = 'en'): BomSection[] {
  const m = t(lang).parts;
  const sections: BomSection[] = [];
  const add = (title: string, r: BomRow[]) => {
    if (r.length) sections.push({ title, rows: r });
  };
  add(m.track, rows(pick(bom.tiles, (k) => !HEIGHT.has(k) && k !== 'DoubleBalcony')));
  add(m.height, rows(pick(bom.tiles, (k) => HEIGHT.has(k))));
  add(m.plates, rows(bom.layers));
  const straight: BomRow[] = [
    { label: 'Short Rail', count: bom.rails_small },
    { label: 'Medium Rail', count: bom.rails_medium },
    { label: 'Long Rail', count: bom.rails_large }
  ].filter((r) => r.count > 0);
  add(
    m.rails,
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
  add(m.walls, walls);
  if (bom.connectors > 0)
    add(m.connectors, [{ label: 'SkyTrax Connector', count: bom.connectors }]);
  return sections;
}
