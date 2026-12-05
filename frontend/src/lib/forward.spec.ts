import { describe, expect, it } from 'vitest';
import { withClientAddress } from './forward';

const BACKEND = 'http://127.0.0.1:8080';

describe('withClientAddress', () => {
  it('tells the backend who is asking', () => {
    const req = withClientAddress(
      new Request(`${BACKEND}/api/course/ABC/bom`),
      BACKEND,
      '203.0.113.7'
    );
    expect(req.headers.get('x-forwarded-for')).toBe('203.0.113.7');
  });

  it('replaces an address the request already names', () => {
    const req = withClientAddress(
      new Request(`${BACKEND}/api/set/list`, { headers: { 'x-forwarded-for': '1.1.1.1' } }),
      BACKEND,
      '203.0.113.7'
    );
    expect(req.headers.get('x-forwarded-for')).toBe('203.0.113.7');
  });

  it('leaves requests to other hosts alone', () => {
    const req = withClientAddress(new Request('https://example.org/x'), BACKEND, '203.0.113.7');
    expect(req.headers.get('x-forwarded-for')).toBeNull();
  });
});
