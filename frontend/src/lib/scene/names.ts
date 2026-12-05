import names from '$lib/piece-names.json';

const NAMES: Record<string, string> = names;

/** Extra names for physical parts that have no tile kind of their own. */
const PART_NAMES: Record<string, string> = {
  StraightSmall: 'Short Rail',
  StraightMedium: 'Medium Rail',
  StraightLarge: 'Long Rail',
  BaseLayer: 'Base Layer',
  SmallClearLayer: 'Small Layer',
  LargeClearLayer: 'Large Layer',
  Balcony: 'Balcony',
  WallShort: 'Short Wall',
  WallMedium: 'Medium Wall',
  WallLong: 'Long Wall'
};

function spaced(kind: string): string {
  const words = kind
    .replace(/^Kst/, 'SkyTrax ')
    .replace(/([a-z])([A-Z0-9])/g, '$1 $2')
    .replace(/([0-9])([A-Z])/g, '$1 $2');
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/**
 * Product name of a tile, rail or layer kind, as GraviTrax builders know it
 * (the names GraviSheet uses), falling back to the spelled-out kind.
 */
export function pieceLabel(kind: string): string {
  return NAMES[kind] ?? PART_NAMES[kind] ?? spaced(kind);
}
