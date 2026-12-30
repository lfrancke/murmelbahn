/** Text as searches compare it: without accents, capitals and punctuation. */
export function fold(text: string): string {
  return text
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .replaceAll('ß', 'ss')
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();
}

/** How well folded names match a folded query, 0 being the best, or null when they do not. */
export function rank(names: string[], query: string): number | null {
  if (!query) return null;
  if (names.includes(query)) return 0;
  if (names.some((n) => n.startsWith(query))) return 1;
  const all = ` ${names.join(' ')}`;
  const words = query.split(' ');
  if (!words.every((w) => all.includes(w))) return null;
  return words.every((w) => all.includes(` ${w}`)) ? 2 : 3;
}
