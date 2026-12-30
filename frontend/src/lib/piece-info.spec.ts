import { readFileSync, existsSync, readdirSync } from 'node:fs';
import { describe, it, expect } from 'vitest';
import { PIECES } from './piece-info';
import { infoSlug, pieceAt, piecePath } from './pieces';
import { pieceLabel } from './scene/names';

const root = new URL('../../../', import.meta.url).pathname;
const json = (path: string) => JSON.parse(readFileSync(root + path, 'utf8'));

describe('piece pages', () => {
  it('have an address of their own', () => {
    const slugs = PIECES.map(infoSlug);
    expect(new Set(slugs).size).toBe(slugs.length);
    for (const info of PIECES) expect(pieceAt(infoSlug(info))).toBe(info);
  });

  it('exist for every part in every box, except marbles', () => {
    const missing = new Set<string>();
    for (const file of readdirSync(`${root}data/sets`)) {
      const content: Record<string, number> = json(`data/sets/${file}`).content;
      for (const [part, n] of Object.entries(content))
        if (n > 0 && !part.startsWith('Marble') && !piecePath(pieceLabel(part))) missing.add(part);
    }
    expect([...missing]).toEqual([]);
  });

  it('exist for every tile kind', () => {
    const kinds = Object.keys(json('data/tiles.json')).filter((k) => !/Batch$/.test(k));
    expect(kinds.filter((k) => !piecePath(pieceLabel(k)))).toEqual([]);
  });

  it('have a picture for every version, and a demo unless the simulation has none', () => {
    const demos = json('data/piece_demos.json');
    const still = new Set(['height', 'plates']);
    // Pieces a saved course cannot have.
    const never =
      /^(Controller|Connect|Sound|Dynamo|TurboLift|Connector|KstBernoulli[LR]|KstSlide\d+[LR])$/;
    for (const info of PIECES)
      for (const v of info.variants) {
        expect(existsSync(`${root}frontend/static/pieces/${v.kind}.webp`), v.kind).toBe(true);
        if (
          !info.unknown &&
          !still.has(info.group) &&
          !/^(Basic|KstHs)/.test(v.kind) &&
          !never.test(v.kind)
        )
          if (v.kind !== 'VerticalCannon180' && v.kind !== 'KstMultiCatcher')
            expect(demos[v.kind], v.kind).toBeDefined();
      }
  });

  it('say the same in both languages', () => {
    for (const info of PIECES) {
      if (!info.text) continue;
      const [en, de] = info.text;
      expect(en.length && de.length, info.parts[0]).toBeTruthy();
      expect(en + de).not.toMatch(/[\u2013\u2014;]/);
    }
  });
});
