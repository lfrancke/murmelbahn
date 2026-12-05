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
  WallSmall: 'Short Wall',
  WallMedium: 'Medium Wall',
  WallLarge: 'Long Wall',
  BasicOpen: 'Basic Tile',
  BasicClosed: 'Closed Basic Tile',
  BasicStraight: 'Straight Basic Tile',
  TwoEntranceFunnel: '2 Entrance Funnel',
  ThreeEntranceFunnel: '3 Entrance Funnel',
  TwoWay: '2 Way',
  ThreeWay: '3 Way',
  SwitchInsert: 'Switch Insert',
  Catcher: 'Catcher',
  FlexTube: 'Flextube',
  MiniBaseLayer: 'Mini Base Plate',
  HalfMiniBaseLayer: 'Half Mini Base Plate',
  MicroBaseLayer: 'Micro Base Plate',
  LiftEntrance: 'Lift Entrance',
  LiftHeightTube: 'Lift Height Tube',
  LiftExit: 'Lift Exit'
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
