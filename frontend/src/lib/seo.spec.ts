import { describe, expect, it } from 'vitest';
import { buildPageTitle, fitting } from './seo';

describe('page titles', () => {
  it('takes the first title that fits, or the last one', () => {
    expect(fitting('x'.repeat(61), 'short', 'shorter')).toBe('short');
    expect(fitting('x'.repeat(61), 'y'.repeat(70))).toBe('y'.repeat(70));
  });

  it('adds the name of the site only where there is room and it is not there yet', () => {
    expect(buildPageTitle('GraviTrax sets')).toBe('GraviTrax sets · Murmelbahn');
    expect(buildPageTitle('x'.repeat(55))).toBe('x'.repeat(55));
    expect(buildPageTitle('About Murmelbahn')).toBe('About Murmelbahn');
  });
});
