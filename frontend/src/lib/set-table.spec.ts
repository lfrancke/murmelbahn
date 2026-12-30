import { describe, expect, it } from 'vitest';
import {
  filterQuery,
  namesPiece,
  NO_FILTER,
  ownedOf,
  readFilter,
  shade,
  shortSetName,
  shownRows,
  shownSets,
  tableCsv,
  tableRows
} from './set-table';

const sets: { id: string; name: string; content: Record<string, number> }[] = [
  { id: 'starter', name: 'Starter-Set', content: { Curve: 21, Cascade: 0, Stacker: 4 } },
  { id: 'pro_action_helix', name: 'Helix, "PRO"', content: { Helix: 1, Curve: 1 } }
];
const rows = tableRows(sets);
const inv = { version: 1, sets: { starter: 2 }, corrections: { Curve: -3, Volcano: 1 } };

describe('the table of all sets', () => {
  it('has a row per piece in the order of the piece pages, without empty ones', () => {
    expect(rows.map((r) => r.label)).toEqual(['Curve', 'Helix', 'Stacker']);
    expect(rows[0].counts).toEqual({ starter: 21, pro_action_helix: 1 });
  });

  it('narrows sets by family, line and what is owned', () => {
    const ids = (f: object) => shownSets(sets, { ...NO_FILTER, ...f }, inv.sets).map((s) => s.id);
    expect(ids({})).toHaveLength(2);
    expect(ids({ family: 'action-pieces' })).toEqual(['pro_action_helix']);
    expect(ids({ line: 'classic' })).toEqual(['starter']);
    expect(ids({ mine: true })).toEqual(['starter']);
  });

  it('leaves out pieces the shown sets do not have, unless asked', () => {
    const own = { ...NO_FILTER, mine: true };
    const labels = (f: typeof own) => shownRows(rows, [sets[0]], f, inv).map((r) => r.label);
    expect(labels(own)).toEqual(['Curve', 'Stacker']);
    expect(labels({ ...own, every: true })).toHaveLength(3);
  });

  it('counts lost and extra pieces, and shows an extra piece no own set has', () => {
    expect(ownedOf(rows[0], inv)).toBe(39);
    const extra = { ...inv, corrections: { Helix: 1 } };
    expect(ownedOf(rows[1], extra)).toBe(1);
    const shown = shownRows(rows, [sets[0]], { ...NO_FILTER, mine: true }, extra);
    expect(shown.map((r) => r.label)).toContain('Helix');
  });

  it('keeps the filters in the address and drops what it does not know', () => {
    const filter = {
      family: 'extensions',
      line: 'pro',
      mine: true,
      every: true,
      piece: 'scoop',
      compact: true
    };
    expect(readFilter(new URLSearchParams(filterQuery(filter)))).toEqual(filter);
    expect(filterQuery(NO_FILTER)).toBe('');
    expect(readFilter(new URLSearchParams('family=x&line=<b>&mine=2'))).toEqual(NO_FILTER);
  });

  it('shades numbers in five steps', () => {
    expect([1, 2, 3, 4, 7, 8, 15, 16, 100].map(shade)).toEqual([1, 2, 2, 3, 3, 4, 4, 5, 5]);
  });

  it('finds a piece by its English and its German name', () => {
    const [scoop] = tableRows([{ id: 'a', content: { Cascade: 1 } }]);
    expect(namesPiece(scoop, 'scoop')).toBe(true);
    expect(namesPiece(scoop, 'KASKADE')).toBe(true);
    expect(namesPiece(scoop, ' ')).toBe(false);
  });

  it('shortens set names by what the heading above them says', () => {
    for (const [name, short] of [
      ['Starter-Set', 'Starter-Set'],
      ['XXL Starter-Set', 'XXL'],
      ['PRO Starter-Set Vertical', 'PRO Vertical'],
      ['Action-Stein Kaskade (22418, ohne Schienen)', 'Kaskade (22418)'],
      ['Twist Action Set (formerly Bounce)', 'Twist'],
      ['Advent Calendar (2021)', '2021']
    ])
      expect(shortSetName(name), name).toBe(short);
  });

  it('writes a file spreadsheets can read', () => {
    const words = { piece: 'Piece', total: 'All pieces', have: 'You have' };
    expect(tableCsv(rows, sets, 'en', words, null).split('\r\n')).toEqual([
      '\ufeffPiece,Starter-Set,"Helix, ""PRO"""',
      'Curve,21,1',
      'Helix,,1',
      'Stacker,4,',
      'All pieces,25,2',
      ''
    ]);
    expect(tableCsv(rows, [sets[0]], 'de', words, inv)).toContain('Kurve;39;21');
  });
});
