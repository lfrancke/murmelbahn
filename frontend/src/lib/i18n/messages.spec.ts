import { describe, expect, it } from 'vitest';
import { allMessages } from './messages';
import { pickLang } from './lang';
import { localPieceName, pieceLabel } from '$lib/scene/names';

type Tree = Record<string, unknown>;

/** Every leaf as "path: kind", with functions called with sample arguments. */
function leaves(tree: Tree, prefix = ''): [string, string][] {
  return Object.entries(tree).flatMap(([key, value]) => {
    const path = prefix ? `${prefix}.${key}` : key;
    if (typeof value === 'function') {
      const out = (value as (...a: unknown[]) => unknown)(2, 3, 'X', 4);
      return [[path, String(out)]] as [string, string][];
    }
    if (Array.isArray(value))
      return value.map((v, i): [string, string] => [`${path}.${i}`, String(v)]);
    if (value && typeof value === 'object') return leaves(value as Tree, path);
    return [[path, String(value)]] as [string, string][];
  });
}

describe('messages', () => {
  const en = leaves(allMessages.en as unknown as Tree);
  const de = leaves(allMessages.de as unknown as Tree);

  it('has the same keys in English and German', () => {
    expect(de.map(([k]) => k)).toEqual(en.map(([k]) => k));
  });

  it('has no empty texts and no em dashes', () => {
    for (const [key, text] of [...en, ...de]) {
      expect(text.trim(), key).not.toBe('');
      expect(text.includes('—'), key).toBe(false);
    }
  });
});

describe('pickLang', () => {
  it('prefers the cookie, then the browser language', () => {
    expect(pickLang('en', 'de-DE,de;q=0.9')).toBe('en');
    expect(pickLang(undefined, 'de-DE,de;q=0.9,en;q=0.8')).toBe('de');
    expect(pickLang(undefined, 'en-US,de;q=0.5')).toBe('en');
    expect(pickLang(undefined, 'fr-FR')).toBe('en');
    expect(pickLang('xx', null)).toBe('en');
  });
});

describe('piece names', () => {
  it('uses only confirmed German names and falls back to English', () => {
    expect(pieceLabel('Curve', 'de')).toBe('Kurve');
    expect(pieceLabel('Curve', 'en')).toBe('Curve');
    expect(localPieceName('Short Rail', 'de')).toBe('Schiene kurz');
    expect(pieceLabel('GoalBasin', 'de')).toBe(pieceLabel('GoalBasin', 'en'));
  });
});
