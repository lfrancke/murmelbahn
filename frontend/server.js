import http from 'node:http';
import { join } from 'node:path';
import { memoryFiles } from './server/memory-files.js';

const seconds = (name, fallback) => Number(process.env[name] || fallback) * 1000;

const { handler } = await import('./build/handler.js');
const fromMemory = memoryFiles(join(import.meta.dirname, 'build', 'client'), [
  '_app/immutable',
  'pieces/small'
]);

const server = http.createServer((req, res) => {
  if (fromMemory(req, res)) return;
  handler(req, res, () => {
    res.statusCode = 404;
    res.end('Not found');
  });
});
server.keepAliveTimeout = seconds('KEEP_ALIVE_TIMEOUT', 5);
server.listen({ host: process.env.HOST || '0.0.0.0', port: Number(process.env.PORT || 3000) });

let stopping = false;
function stop() {
  if (stopping) return;
  stopping = true;
  server.close(() => process.exit(0));
  server.closeIdleConnections();
  setTimeout(() => process.exit(0), seconds('SHUTDOWN_TIMEOUT', 4)).unref();
}
process.on('SIGTERM', stop);
process.on('SIGINT', stop);
