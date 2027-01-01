import { fold } from '$lib/fold';
import type { Lang } from '$lib/i18n/lang';
import type { Inventory } from '$lib/inventory';
import { GROUPS, PIECES, type PieceGroup } from '$lib/piece-info';
import { localPieceName, pieceLabel } from '$lib/scene/names';
import type { SetTag } from '$lib/data-rules';
import { setFacts } from '$lib/set-info';
import { groupSets, SET_CATEGORIES, setCategory } from '$lib/sets';

/** A piece with its number in each set. */
export interface TableRow {
  label: string;
  group: PieceGroup;
  /** Physical parts that go by this name. */
  parts: string[];
  /** Set id to number of pieces, only where there are any. */
  counts: Record<string, number>;
}

const PLACE = new Map<string, number>();
PIECES.forEach((info, at) => {
  for (const part of info.parts) PLACE.set(part, at);
});

/** Every piece in any set, in the groups and the order of the piece pages. */
export function tableRows(sets: { id: string; content: Record<string, number> }[]): TableRow[] {
  const rows = new Map<string, TableRow>();
  for (const { id, content } of sets) {
    for (const [part, n] of Object.entries(content)) {
      if (n <= 0) continue;
      const label = pieceLabel(part);
      let row = rows.get(label);
      if (!row) {
        const info = PIECES[PLACE.get(part) ?? -1];
        row = { label, group: info?.group ?? 'other', parts: [], counts: {} };
        rows.set(label, row);
      }
      if (!row.parts.includes(part)) row.parts.push(part);
      row.counts[id] = (row.counts[id] ?? 0) + n;
    }
  }
  const place = (r: TableRow) => PLACE.get(r.parts[0]) ?? PIECES.length;
  return [...rows.values()].sort(
    (a, b) =>
      GROUPS.indexOf(a.group) - GROUPS.indexOf(b.group) ||
      place(a) - place(b) ||
      a.label.localeCompare(b.label)
  );
}

/** Sets by family, the plain starter sets first. */
export function tableSets<T extends { id: string; name: string }>(sets: T[]): T[] {
  return groupSets(sets).flatMap((g) => g.sets);
}

const FAMILY_WORDS =
  /^((?:PRO|POWER|Power) )?(?:Accessory|Action-Stein|Action-Set|Expansion|Erweiterung|Starter-Set|Theme-Set|Element|Advent Calendar|Adventskalender|The Game:) (?=\S)/;
const FAMILY_ENDING = / (?:Action Set|Starter[ -]Set|Extension)(?= \(|$)/;

/** Name of a set below the heading of its family, without what the heading says. */
export function shortSetName(name: string): string {
  return name
    .replace(FAMILY_WORDS, '$1')
    .replace(FAMILY_ENDING, '')
    .replace(/, (?:without rails|ohne Schienen)\)$/, ')')
    .replace(/ \((?:formerly .*|G-Force)\)$/, '')
    .replace(/^\((\d+)\)$/, '$1');
}

/** Product lines to choose from. */
export const TABLE_LINES = ['classic', 'pro', 'power', 'skytrax'] as const satisfies SetTag[];

const slug = (family: string) => family.toLowerCase().replaceAll(' ', '-');
export const FAMILY_SLUGS = SET_CATEGORIES.map((name) => ({ name, slug: slug(name) }));

export interface TableFilter {
  family: string;
  line: string;
  mine: boolean;
  /** Also show pieces that none of the shown sets has. */
  every: boolean;
  piece: string;
  /** Numbers only, without pictures; on phones a table and no list. */
  compact: boolean;
}

export const NO_FILTER: TableFilter = {
  family: '',
  line: '',
  mine: false,
  every: false,
  piece: '',
  compact: false
};

export function readFilter(params: URLSearchParams): TableFilter {
  const known = (name: string, values: readonly string[]) => {
    const value = params.get(name) ?? '';
    return values.includes(value) ? value : '';
  };
  return {
    family: known(
      'family',
      FAMILY_SLUGS.map((f) => f.slug)
    ),
    line: known('line', TABLE_LINES),
    mine: params.get('mine') === '1',
    every: params.get('every') === '1',
    piece: (params.get('piece') ?? '').slice(0, 60),
    compact: params.get('view') === 'compact'
  };
}

export function filterQuery(f: TableFilter): string {
  const params = new URLSearchParams();
  if (f.family) params.set('family', f.family);
  if (f.line) params.set('line', f.line);
  if (f.mine) params.set('mine', '1');
  if (f.every) params.set('every', '1');
  if (f.piece.trim()) params.set('piece', f.piece.trim());
  if (f.compact) params.set('view', 'compact');
  const query = params.toString();
  return query && `?${query}`;
}

export function shownSets<T extends { id: string }>(
  sets: T[],
  f: TableFilter,
  owned: Record<string, number>
): T[] {
  return sets.filter(
    ({ id }) =>
      (!f.family || slug(setCategory(id)) === f.family) &&
      (!f.line || setFacts(id).tags.includes(f.line as SetTag)) &&
      (!f.mine || owned[id] > 0)
  );
}

/** How many of a piece an inventory has, with lost and extra ones counted in. */
export function ownedOf(row: TableRow, inv: Inventory): number {
  let n = 0;
  for (const [id, boxes] of Object.entries(inv.sets)) n += (row.counts[id] ?? 0) * boxes;
  for (const part of row.parts) n += inv.corrections[part] ?? 0;
  return Math.max(0, n);
}

export function shownRows(
  rows: TableRow[],
  sets: { id: string }[],
  f: TableFilter,
  inv: Inventory
): TableRow[] {
  if (f.every) return rows;
  // Extra pieces belong to no set, so they are part of the whole list only.
  const extras = f.mine && !f.family && !f.line;
  return rows.filter(
    (row) => sets.some((s) => row.counts[s.id]) || (extras && ownedOf(row, inv) > 0)
  );
}

/** Whether a piece goes by these words, in English or in German. */
export function namesPiece(row: TableRow, words: string): boolean {
  const q = fold(words);
  return q !== '' && fold(`${row.label} ${localPieceName(row.label, 'de')}`).includes(q);
}

/** How dark a number is in the compact table, from 1 to 5. */
export const shade = (n: number) => [2, 4, 8, 16].filter((from) => n >= from).length + 1;

const VIEW_KEY = 'murmelbahn.table';

/** Whether this browser was last left on the compact table. */
export function prefersCompact(): boolean {
  try {
    return localStorage.getItem(VIEW_KEY) === 'compact';
  } catch {
    return false;
  }
}

export function rememberView(compact: boolean): void {
  try {
    localStorage.setItem(VIEW_KEY, compact ? 'compact' : 'pictures');
  } catch {
    // Without storage the choice lives in the address only.
  }
}

/** The table as text for spreadsheets, which in German separate by semicolon. */
export function tableCsv(
  rows: TableRow[],
  sets: { id: string; name: string }[],
  lang: Lang,
  words: { piece: string; total: string; have: string },
  inv: Inventory | null
): string {
  const separator = lang === 'de' ? ';' : ',';
  const field = (value: string | number) =>
    /[";,\n]/.test(String(value)) ? `"${String(value).replaceAll('"', '""')}"` : String(value);
  const sum = (of: (row: TableRow) => number) => rows.reduce((n, row) => n + of(row), 0);
  const lines = [
    [words.piece, ...(inv ? [words.have] : []), ...sets.map((s) => s.name)],
    ...rows.map((row) => [
      localPieceName(row.label, lang),
      ...(inv ? [ownedOf(row, inv)] : []),
      ...sets.map((s) => row.counts[s.id] ?? '')
    ]),
    [
      words.total,
      ...(inv ? [sum((row) => ownedOf(row, inv))] : []),
      ...sets.map((s) => sum((row) => row.counts[s.id] ?? 0))
    ]
  ];
  // The mark at the start tells Excel that the text is UTF-8.
  return '\ufeff' + lines.map((line) => line.map(field).join(separator)).join('\r\n') + '\r\n';
}
