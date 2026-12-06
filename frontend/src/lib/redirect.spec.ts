import { describe, expect, it } from 'vitest';
import { isGeneratedLabel, sameOriginPath } from './redirect';

const origin = 'https://murmelbahn.example';

describe('sameOriginPath', () => {
  it('keeps paths on the site', () => {
    expect(sameOriginPath('/course/ABC?step=2#x', origin)).toBe('/course/ABC?step=2#x');
  });
  it('refuses other hosts however they are spelled', () => {
    for (const to of [
      '//evil.com',
      '/\\evil.com',
      '/\t/evil.com',
      'https://evil.com/',
      'javascript:alert(1)'
    ]) {
      expect(sameOriginPath(to, origin)).toBe('/');
    }
  });
  it('falls back to the home page without a target', () => {
    expect(sameOriginPath(null, origin)).toBe('/');
  });
});

describe('isGeneratedLabel', () => {
  it('matches every suggestion number', () => {
    expect(isGeneratedLabel('MBABCDEFGH1')).toBe(true);
    expect(isGeneratedLabel('MBABCDEFGH3')).toBe(true);
  });
  it('leaves share codes alone', () => {
    expect(isGeneratedLabel('MBABCDEFGH4')).toBe(false);
    expect(isGeneratedLabel('W9M3TKXB26')).toBe(false);
  });
});
