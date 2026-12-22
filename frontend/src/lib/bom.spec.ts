import { describe, it, expect } from 'vitest';
import { bomSections } from './bom';
import type { Bom } from './api';

const empty: Bom = {
  layers: {},
  tiles: {},
  rails: {},
  walls: {},
  balconies: 0,
  rails_small: 0,
  rails_medium: 0,
  rails_large: 0,
  connectors: 0
};

describe('bomSections', () => {
  it('lists the parts in the box when they are known', () => {
    const sections = bomSections({
      ...empty,
      tiles: { Catch: 1, Stacker: 4 },
      elements: { Catch: 1, BasicOpen: 1, Stacker: 4, StraightSmall: 2, WallLarge: 1, Connector: 3 }
    });
    expect(sections.map((s) => [s.title, s.rows.map((r) => `${r.count} ${r.label}`)])).toEqual([
      ['Track and action pieces', ['1 Basic Tile', '1 Catch']],
      ['Height', ['4 Stacker']],
      ['Rails', ['2 Short Rail']],
      ['Walls and balconies', ['1 Long Wall']],
      ['Connectors', ['3 SkyTrax Connector']]
    ]);
  });

  it('sorts track pieces by count and keeps stackers in their own group', () => {
    const bom: Bom = {
      ...empty,
      tiles: { Cannon: 2, Starter: 5, Stacker: 40, StackerSmall: 3 },
      connectors: 3
    };
    const sections = bomSections(bom);
    expect(sections[0].title).toBe('Track and action pieces');
    expect(sections[0].rows).toEqual([
      { label: 'Starter', count: 5 },
      { label: 'Cannon', count: 2 }
    ]);
    const height = sections.find((s) => s.title === 'Height');
    expect(height?.rows.map((r) => r.count)).toEqual([40, 3]);
    expect(sections.find((s) => s.title === 'Connectors')).toBeDefined();
  });

  it('lists straight rails, walls and balconies', () => {
    const bom: Bom = {
      ...empty,
      rails_small: 4,
      rails_large: 1,
      walls: { StraightMedium: 2 },
      balconies: 3
    };
    const sections = bomSections(bom);
    expect(sections.find((s) => s.title === 'Rails')?.rows).toEqual([
      { label: 'Short Rail', count: 4 },
      { label: 'Long Rail', count: 1 }
    ]);
    expect(sections.find((s) => s.title === 'Walls and balconies')?.rows).toEqual([
      { label: 'Medium Wall', count: 2 },
      { label: 'Balcony', count: 3 }
    ]);
  });

  it('omits empty groups', () => {
    const sections = bomSections(empty);
    expect(sections).toHaveLength(0);
  });
});
