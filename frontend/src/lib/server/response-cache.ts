import { createHash } from 'node:crypto';
import { promisify } from 'node:util';
import { gzip } from 'node:zlib';

const pack = promisify(gzip);

interface Stored {
  status: number;
  headers: [string, string][];
  plain: Uint8Array<ArrayBuffer>;
  packed: Uint8Array<ArrayBuffer> | null;
  etag: string;
  freshUntil: number;
}

export interface CacheOptions {
  maxBytes: number;
  /** Answers worked out at the same time. */
  slots: number;
  /** Requests that may wait for a slot; more are turned away at once. */
  queue: number;
  now?: () => number;
}

/** Too many answers are being worked out already. */
export class OverloadedError extends Error {}

const COMPRESSIBLE = /^(text\/|application\/(json|xml|javascript)|image\/svg)/;

/**
 * Finished answers, kept in memory. The site runs on one small shared CPU, and
 * most visitors ask for the same pages, so an answer is worked out once and
 * then handed out. An outdated one is still handed out while a single
 * request renews it, so nobody waits for that.
 */
export class ResponseCache {
  private entries = new Map<string, Stored>();
  private pending = new Map<string, Promise<Stored | Response>>();
  private bytes = 0;
  private running = 0;
  private waiting: (() => void)[] = [];

  constructor(private options: CacheOptions) {}

  private now() {
    return this.options.now?.() ?? Date.now();
  }

  /**
   * The answer for `key`, from memory or from `make`. Only complete, good
   * answers are kept, for `ttl` milliseconds. `state` says where it came from.
   */
  async respond(
    key: string,
    ttl: number,
    request: Request,
    make: () => Promise<Response>
  ): Promise<{ response: Response; state: 'hit' | 'stale' | 'miss' }> {
    const found = this.entries.get(key);
    if (found) {
      // Moves the entry to the end, away from eviction.
      this.entries.delete(key);
      this.entries.set(key, found);
      const stale = found.freshUntil <= this.now();
      // A renewal that fails leaves the old answer in place.
      if (stale) this.produce(key, ttl, make).catch(() => {});
      return { response: answer(found, request), state: stale ? 'stale' : 'hit' };
    }
    const shared = this.pending.has(key);
    const made = await this.produce(key, ttl, make);
    if (made instanceof Response) {
      // An answer that is not kept has one body, so others make their own.
      return { response: shared ? await this.limited(make) : made, state: 'miss' };
    }
    return { response: answer(made, request), state: 'miss' };
  }

  private produce(
    key: string,
    ttl: number,
    make: () => Promise<Response>
  ): Promise<Stored | Response> {
    const running = this.pending.get(key);
    if (running) return running;
    const work = (async () => {
      const response = await this.limited(make);
      if (response.status !== 200 || response.headers.has('set-cookie')) return response;
      const stored = await store(response, this.now() + ttl);
      this.keep(key, stored);
      return stored;
    })().finally(() => this.pending.delete(key));
    this.pending.set(key, work);
    return work;
  }

  /** Runs `make` once there is a free slot. */
  async limited(make: () => Promise<Response>): Promise<Response> {
    if (this.running >= this.options.slots) {
      if (this.waiting.length >= this.options.queue) throw new OverloadedError();
      await new Promise<void>((go) => this.waiting.push(go));
    } else this.running += 1;
    try {
      return await make();
    } finally {
      // A waiting request takes over the slot.
      const next = this.waiting.shift();
      if (next) next();
      else this.running -= 1;
    }
  }

  private keep(key: string, stored: Stored) {
    const old = this.entries.get(key);
    if (old) {
      this.bytes -= size(old);
      this.entries.delete(key);
    }
    if (size(stored) > this.options.maxBytes / 4) return;
    this.entries.set(key, stored);
    this.bytes += size(stored);
    for (const [oldest, entry] of this.entries) {
      if (this.bytes <= this.options.maxBytes) break;
      this.entries.delete(oldest);
      this.bytes -= size(entry);
    }
  }

  get stats() {
    return { entries: this.entries.size, bytes: this.bytes };
  }
}

/** Headers, key and bookkeeping take about 2 KB next to the body. */
const size = (s: Stored) => (s.packed ?? s.plain).byteLength + 2048;

async function store(response: Response, freshUntil: number): Promise<Stored> {
  const plain = new Uint8Array(await response.arrayBuffer());
  const type = response.headers.get('content-type') ?? '';
  const packed =
    COMPRESSIBLE.test(type) && plain.byteLength > 1000 ? new Uint8Array(await pack(plain)) : null;
  const headers = [...response.headers].filter(
    ([name]) => !['content-length', 'content-encoding', 'etag'].includes(name)
  );
  const etag = `W/"${createHash('sha1').update(plain).digest('base64url')}"`;
  return {
    status: response.status,
    headers,
    // Packed answers are unpacked again for the rare client that needs it.
    plain: packed ? new Uint8Array(0) : plain,
    packed,
    etag,
    freshUntil
  };
}

function answer(stored: Stored, request: Request): Response {
  const headers = new Headers(stored.headers);
  headers.set('etag', stored.etag);
  if (stored.packed) headers.append('vary', 'accept-encoding');
  const known = request.headers.get('if-none-match')?.split(/,\s*/) ?? [];
  if (known.includes(stored.etag)) return new Response(null, { status: 304, headers });
  if (!stored.packed) return new Response(stored.plain, { status: stored.status, headers });
  if (request.headers.get('accept-encoding')?.includes('gzip')) {
    headers.set('content-encoding', 'gzip');
    return new Response(stored.packed, { status: stored.status, headers });
  }
  const body = new Blob([stored.packed]).stream().pipeThrough(new DecompressionStream('gzip'));
  return new Response(body, { status: stored.status, headers });
}
