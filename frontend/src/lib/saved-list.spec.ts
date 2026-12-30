import { describe, expect, it } from 'vitest';
import { outdated, savedList } from './saved-list';

const inv = { version: 1, sets: { starter: 1 }, corrections: { Curve: -1 } };

describe('the saved list', () => {
  it('is outdated once boxes or single pieces change', () => {
    const saved = savedList(inv);
    expect(outdated(saved, inv)).toBe(false);
    expect(outdated(saved, { ...inv, sets: { starter: 2 } })).toBe(true);
    expect(outdated(saved, { ...inv, corrections: {} })).toBe(true);
  });

  it('reminds nobody who never saved or does not want to hear it', () => {
    expect(outdated(null, inv)).toBe(false);
    expect(outdated({ ...savedList(inv), quiet: true }, { ...inv, sets: {} })).toBe(false);
  });
});
