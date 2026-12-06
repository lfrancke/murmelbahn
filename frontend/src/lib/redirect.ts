/**
 * A same-origin path to redirect to, or "/" for anything else. Parsing as a
 * URL catches what browsers turn into another host, such as `/\evil.com` or a
 * tab after the slash.
 */
export function sameOriginPath(to: string | null, origin: string): string {
  if (!to) return '/';
  try {
    const url = new URL(to, origin);
    if (url.origin !== origin) return '/';
    return url.pathname + url.search + url.hash;
  } catch {
    return '/';
  }
}

/** Labels of generated courses: "MB", eight characters of a hash, a suggestion number 1 to 3. */
const GENERATED_LABEL = /^MB[2-9A-HJ-NP-Z]{8}[1-3]$/;

export function isGeneratedLabel(code: string): boolean {
  return GENERATED_LABEL.test(code);
}
