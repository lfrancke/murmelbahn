/**
 * Adds the visitor's address to a server-side request for the backend, which
 * rate-limits lookups per client. Requests elsewhere pass unchanged, so the
 * address never leaves this server.
 */
export function withClientAddress(request: Request, backend: string, address: string): Request {
  if (new URL(request.url).origin !== new URL(backend).origin) return request;
  const headers = new Headers(request.headers);
  headers.set('x-forwarded-for', address);
  return new Request(request, { headers });
}
