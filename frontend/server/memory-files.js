import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { extname, join, relative, sep } from 'node:path';

/** @type {Record<string, string>} */
const TYPES = {
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.webp': 'image/webp',
  '.woff2': 'font/woff2'
};

/**
 * Answers requests for the files a page is made of from memory. Reading them
 * from disk for each visitor takes the small server longer than a finished
 * page, mostly for clearing up the buffers. Returns whether it answered:
 * anything unusual, such as a range or a browser without brotli, is left to
 * the regular handler.
 *
 * @param {string} root
 * @param {string[]} folders Folders below `root` that never change while the server runs.
 */
export function memoryFiles(root, folders) {
  /** @type {Map<string, { body: Buffer, headers: Record<string, string | number> }>} */
  const files = new Map();
  for (const folder of folders) {
    const names = readdirSync(join(root, folder), { recursive: true, encoding: 'utf8' });
    for (const name of names) {
      const type = TYPES[extname(name)];
      const file = join(root, folder, name);
      if (!type || !statSync(file).isFile()) continue;
      const packed = existsSync(`${file}.br`);
      const body = readFileSync(packed ? `${file}.br` : file);
      files.set(`/${relative(root, file).split(sep).join('/')}`, {
        body,
        headers: {
          'content-type': type,
          'content-length': body.length,
          // Both have a new address when they change: a hash, or a version.
          'cache-control': 'public,max-age=31536000,immutable',
          'x-content-type-options': 'nosniff',
          ...(packed ? { 'content-encoding': 'br', vary: 'accept-encoding' } : {})
        }
      });
    }
  }

  /**
   * @param {import('node:http').IncomingMessage} req
   * @param {import('node:http').ServerResponse} res
   */
  return (req, res) => {
    if (req.method !== 'GET' || req.headers.range) return false;
    const [path, query] = (req.url ?? '').split('?');
    const file = files.get(path);
    if (!file) return false;
    // Without its version, a picture's address stays the same when it changes.
    if (!path.startsWith('/_app/') && !query) return false;
    if (file.headers['content-encoding'] && !/\bbr\b/.test(req.headers['accept-encoding'] ?? ''))
      return false;
    res.writeHead(200, file.headers).end(file.body);
    return true;
  };
}
