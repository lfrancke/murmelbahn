import names from '$lib/piece-names.json';
import namesDe from '$lib/piece-names.de.json';
import { t } from '$lib/i18n/messages';
import type { Lang } from '$lib/i18n/lang';

const NAMES: Record<string, string> = names;
/**
 * German names, only those confirmed from German set names or standard
 * GraviTrax terms. Anything else falls back to the English name, because a
 * wrong German name is worse than an English one when matching the box.
 */
const NAMES_DE: Record<string, string> = namesDe;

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
export function pieceLabel(kind: string, lang: Lang = 'en'): string {
  if (kind.startsWith('Unknown')) return t(lang).course.unknownPiece;
  if (lang === 'de' && NAMES_DE[kind]) return NAMES_DE[kind];
  return NAMES[kind] ?? PART_NAMES[kind] ?? spaced(kind);
}

const EN_TO_DE = new Map<string, string>();
for (const [kind, de] of Object.entries(NAMES_DE)) {
  const en = NAMES[kind] ?? PART_NAMES[kind] ?? spaced(kind);
  if (!EN_TO_DE.has(en)) EN_TO_DE.set(en, de);
}

/**
 * The name to show for an English product name. Pages are addressed and
 * grouped by the English name, so lists keep it and translate on display.
 */
export function localPieceName(english: string, lang: Lang): string {
  return lang === 'de' ? (EN_TO_DE.get(english) ?? english) : english;
}
