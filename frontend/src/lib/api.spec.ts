import { afterEach, describe, expect, it, vi } from 'vitest';
import { BusyError, fetchBom, fetchCourseIndex } from './api';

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

describe('the course index', () => {
  afterEach(() => vi.useRealTimers());

  it('is loaded once, and again in the background when it is old', async () => {
    vi.useFakeTimers();
    let loads = 0;
    let status = 503;
    const backend = (async () => {
      loads += 1;
      return new Response(JSON.stringify({ version: loads, courses: [] }), { status });
    }) as unknown as typeof fetch;
    await expect(fetchCourseIndex(backend)).rejects.toBeInstanceOf(BusyError);
    status = 200;
    const [a, b] = await Promise.all([fetchCourseIndex(backend), fetchCourseIndex(backend)]);
    expect(a).toBe(b);
    expect(await fetchCourseIndex(backend)).toBe(a);
    expect(loads).toBe(2);

    vi.advanceTimersByTime(6 * 60_000);
    status = 503;
    expect(await fetchCourseIndex(backend)).toBe(a);
    await vi.advanceTimersByTimeAsync(1);
    status = 200;
    expect(await fetchCourseIndex(backend)).toBe(a);
    await vi.advanceTimersByTimeAsync(1);
    expect((await fetchCourseIndex(backend))?.version).toBe(4);
  });
});
