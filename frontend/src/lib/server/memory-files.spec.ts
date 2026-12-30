import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import http from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { memoryFiles } from '../../../server/memory-files.js';

const root = mkdtempSync(join(tmpdir(), 'files-'));
let server: http.Server;

/** Asks without fetch, which adds headers and unpacks answers by itself. */
function get(path: string, headers: http.OutgoingHttpHeaders = {}, method = 'GET') {
  const { port } = server.address() as AddressInfo;
  return new Promise<{ headers: http.IncomingHttpHeaders; body: string }>((done, fail) => {
    http
      .request({ port, path, method, headers }, (res) => {
        let body = '';
        res.on('data', (d) => (body += d));
        res.on('end', () => done({ headers: res.headers, body }));
      })
      .on('error', fail)
      .end();
  });
}

beforeAll(async () => {
  mkdirSync(join(root, '_app/immutable/chunks'), { recursive: true });
  mkdirSync(join(root, 'pieces/small'), { recursive: true });
  writeFileSync(join(root, '_app/immutable/chunks/a.js'), 'plain');
  writeFileSync(join(root, '_app/immutable/chunks/a.js.br'), 'packed');
  writeFileSync(join(root, 'pieces/small/Curve.webp'), 'picture');
  writeFileSync(join(root, 'secret.js'), 'secret');
  const answer = memoryFiles(root, ['_app/immutable', 'pieces/small']);
  server = http.createServer((req, res) => {
    if (!answer(req, res)) res.end('regular');
  });
  await new Promise<void>((done) => server.listen(0, done));
});
afterAll(() => {
  server.close();
  rmSync(root, { recursive: true });
});

describe('files from memory', () => {
  const br = { 'accept-encoding': 'gzip, br' };

  it('hands out the packed file for a year', async () => {
    const { headers, body } = await get('/_app/immutable/chunks/a.js', br);
    expect(body).toBe('packed');
    expect(headers['content-encoding']).toBe('br');
    expect(headers['content-type']).toBe('text/javascript');
    expect(headers['cache-control']).toContain('immutable');
  });

  it('keeps a picture only at the address with its version', async () => {
    expect((await get('/pieces/small/Curve.webp?v=4')).body).toBe('picture');
    expect((await get('/pieces/small/Curve.webp')).body).toBe('regular');
  });

  it('leaves everything unusual to the regular handler', async () => {
    const file = '/_app/immutable/chunks/a.js';
    expect((await get(file)).body).toBe('regular');
    expect((await get(file, { ...br, range: 'bytes=0-1' })).body).toBe('regular');
    expect((await get(file, br, 'POST')).body).toBe('regular');
    expect((await get('/_app/immutable/chunks/../../../secret.js', br)).body).toBe('regular');
    expect((await get('/_app/immutable/chunks/a.js.br', br)).body).toBe('regular');
  });
});
