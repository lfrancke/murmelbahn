import { describe, it, expect } from 'vitest';
import { OverloadedError, ResponseCache } from './response-cache';

const request = (headers: Record<string, string> = {}) =>
  new Request('http://x/', { headers: { 'accept-encoding': 'gzip', ...headers } });
const page = (text: string, status = 200) =>
  new Response(text.padEnd(2000, ' '), { status, headers: { 'content-type': 'text/html' } });

function setup(options = {}) {
  let time = 0;
  let made = 0;
  const cache = new ResponseCache({
    maxBytes: 1_000_000,
    slots: 2,
    queue: 2,
    now: () => time,
    ...options
  });
  const make =
    (text = 'page') =>
    async () => {
      made += 1;
      return page(`${text} ${made}`);
    };
  return { cache, make, made: () => made, pass: (ms: number) => (time += ms) };
}
const read = async (r: Response) =>
  (r.headers.get('content-encoding') === 'gzip'
    ? await new Response(r.body!.pipeThrough(new DecompressionStream('gzip'))).text()
    : await r.text()
  ).trim();

describe('ResponseCache', () => {
  it('works an answer out once, also for requests at the same time', async () => {
    const { cache, make, made } = setup();
    const all = await Promise.all(
      [1, 2, 3, 4, 5].map(() => cache.respond('a', 1000, request(), make()))
    );
    expect(await Promise.all(all.map((r) => read(r.response)))).toEqual(Array(5).fill('page 1'));
    expect((await cache.respond('a', 1000, request(), make())).state).toBe('hit');
    expect(made()).toBe(1);
  });

  it('hands out an outdated answer while it is renewed', async () => {
    const { cache, make, made, pass } = setup();
    await cache.respond('a', 1000, request(), make());
    pass(2000);
    const late = await cache.respond('a', 1000, request(), make());
    expect([late.state, await read(late.response)]).toEqual(['stale', 'page 1']);
    await new Promise((r) => setTimeout(r, 20));
    expect(await read((await cache.respond('a', 1000, request(), make())).response)).toBe('page 2');
    expect(made()).toBe(2);
  });

  it('keeps the old answer when the renewal fails', async () => {
    const { cache, make, pass } = setup();
    await cache.respond('a', 1000, request(), make());
    pass(2000);
    await cache.respond('a', 1000, request(), async () => page('broken', 503));
    await new Promise((r) => setTimeout(r, 20));
    const after = await cache.respond('a', 1000, request(), async () => page('broken', 503));
    expect(await read(after.response)).toBe('page 1');
  });

  it('does not keep errors or answers that set cookies', async () => {
    const { cache } = setup();
    await cache.respond('a', 1000, request(), async () => page('gone', 404));
    await cache.respond('b', 1000, request(), async () => {
      const r = page('mine');
      r.headers.append('set-cookie', 'a=b');
      return r;
    });
    expect(cache.stats.entries).toBe(0);
  });

  it('answers 304 to a browser that has it, and plain text without gzip', async () => {
    const { cache, make } = setup();
    const first = (await cache.respond('a', 1000, request(), make())).response;
    const again = await cache.respond(
      'a',
      1000,
      request({ 'if-none-match': first.headers.get('etag')! }),
      make()
    );
    expect(again.response.status).toBe(304);
    const plain = await cache.respond('a', 1000, new Request('http://x/'), make());
    expect(plain.response.headers.get('content-encoding')).toBeNull();
    expect(await read(plain.response)).toBe('page 1');
  });

  it('turns requests away when too much is waiting, and recovers', async () => {
    const { cache } = setup();
    let open = () => {};
    const gate = new Promise<void>((r) => (open = r));
    const slow = async () => {
      await gate;
      return page('slow');
    };
    const busy = ['a', 'b', 'c', 'd'].map((k) => cache.respond(k, 1000, request(), slow));
    await expect(cache.respond('e', 1000, request(), slow)).rejects.toBeInstanceOf(OverloadedError);
    open();
    await Promise.all(busy);
    expect((await cache.respond('e', 1000, request(), slow)).response.status).toBe(200);
  });

  it('drops what was not used for longest when it is full', async () => {
    const { cache } = setup({ maxBytes: 16000 });
    const image = (n: number) => async () =>
      new Response(new Uint8Array(900).fill(n), { headers: { 'content-type': 'image/jpeg' } });
    for (let n = 0; n < 6; n++) {
      await cache.respond(`i${n}`, 1000, request(), image(n));
      await cache.respond('i0', 1000, request(), image(0));
    }
    expect(cache.stats.bytes).toBeLessThanOrEqual(16000);
    expect((await cache.respond('i0', 1000, request(), image(0))).state).toBe('hit');
    expect((await cache.respond('i1', 1000, request(), image(1))).state).toBe('miss');
  });
});
