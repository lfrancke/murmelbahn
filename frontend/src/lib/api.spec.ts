import { describe, expect, it } from 'vitest';
import { BusyError, fetchBom } from './api';

const answering = (status: number, headers: Record<string, string> = {}) =>
  (async () => new Response('{}', { status, headers })) as unknown as typeof fetch;

describe('backend errors', () => {
  it('turns a 503 into a busy error with the retry delay', async () => {
    const err = await fetchBom('ABC', answering(503, { 'retry-after': '5' })).catch((e) => e);
    expect(err).toBeInstanceOf(BusyError);
    expect(err.retryAfter).toBe(5);
  });

  it('turns a timed-out request into a busy error', async () => {
    const timedOut = (async () => {
      throw new DOMException('timed out', 'TimeoutError');
    }) as unknown as typeof fetch;
    await expect(fetchBom('ABC', timedOut)).rejects.toBeInstanceOf(BusyError);
  });

  it('still reports a missing course as absent', async () => {
    expect(await fetchBom('ABC', answering(404))).toBeNull();
  });
});
