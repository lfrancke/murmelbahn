import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  clearProgress,
  generatedKey,
  loadProgress,
  saveProgress,
  stepsHash
} from './build-progress';

const progress = (step: number) => ({ step, placed: ['t1'], gathered: ['Curve'] });

describe('build progress', () => {
  let store: Record<string, string>;
  beforeEach(() => {
    store = {};
    vi.useFakeTimers();
    vi.stubGlobal('localStorage', {
      getItem: (k: string) => store[k] ?? null,
      setItem: (k: string, v: string) => void (store[k] = v)
    });
  });

  it('comes back for the same steps only', () => {
    saveProgress('ABC', 'h1', progress(3));
    expect(loadProgress('ABC', 'h1')).toEqual(progress(3));
    expect(loadProgress('ABC', 'h2')).toBeNull();
    expect(loadProgress('XYZ', 'h1')).toBeNull();
    clearProgress('ABC');
    expect(loadProgress('ABC', 'h1')).toBeNull();
  });

  it('forgets the course not touched for longest', () => {
    for (let i = 0; i < 21; i++) {
      vi.setSystemTime(1000 + i);
      saveProgress(`C${i}`, 'h', progress(i));
    }
    expect(loadProgress('C0', 'h')).toBeNull();
    expect(loadProgress('C1', 'h')?.step).toBe(1);
    expect(loadProgress('C20', 'h')?.step).toBe(20);
  });

  it('survives damaged or blocked storage', () => {
    for (const raw of ['not json', 'null', '[]', '{"ABC":{"step":"x"}}', '{"ABC":null}']) {
      store['murmelbahn.build'] = raw;
      expect(loadProgress('ABC', 'h')).toBeNull();
    }
    vi.stubGlobal('localStorage', {
      getItem: () => {
        throw new Error('blocked');
      },
      setItem: () => {
        throw new Error('blocked');
      }
    });
    expect(() => saveProgress('ABC', 'h', progress(1))).not.toThrow();
    expect(loadProgress('ABC', 'h')).toBeNull();
  });

  it('tells other steps and suggestions apart', () => {
    const [a, b] = [{ key: 't1' }, { key: 't2' }];
    expect(stepsHash([[a, b]])).not.toBe(stepsHash([[a], [b]]));
    expect(stepsHash([[a], [b]])).toBe(stepsHash([[a], [b]]));
    expect(generatedKey('p', 1)).not.toBe(generatedKey('p', 2));
  });
});
