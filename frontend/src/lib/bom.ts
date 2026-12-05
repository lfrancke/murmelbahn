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

export function bomSections(bom: Bom): BomSection[] {
  const sections: BomSection[] = [];
  for (const [title, map] of [
    ['Tiles', bom.tiles],
    ['Rails', bom.rails],
    ['Walls', bom.walls],
    ['Layers', bom.layers]
  ] as const) {
    const r = rows(map);
    if (r.length) sections.push({ title, rows: r });
  }
  if (bom.connectors > 0) {
    sections.push({ title: 'Connectors', rows: [{ label: 'Connector', count: bom.connectors }] });
  }
  return sections;
}
