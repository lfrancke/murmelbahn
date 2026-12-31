import { linesOf } from './courses';
import { t } from './i18n/messages';
import type { Lang } from './i18n/lang';
import { checkCourse, type CourseIndex, type IndexedCourse, type Parts } from './inventory';
import { PIECES } from './piece-info';
import { localPieceName, pieceLabel } from './scene/names';

const PLAIN = new Set(['height', 'plates', 'ends', 'other']);
/** Pieces that make a course stand out, so not what lifts, carries, starts or ends it. */
const TELLING = new Set(PIECES.filter((p) => !PLAIN.has(p.group)).flatMap((p) => p.parts));

/** A piece in more than this share of all courses says little about one of them. */
const COMMON = 0.4;
const RARE = 0.05;

const usage = new WeakMap<CourseIndex, Map<string, number>>();
/** How many courses use each part. */
function usageOf(index: CourseIndex): Map<string, number> {
  let uses = usage.get(index);
  if (!uses) {
    uses = new Map();
    for (const c of index.courses)
      for (const [part, n] of Object.entries(c.parts))
        if (n > 0) uses.set(part, (uses.get(part) ?? 0) + 1);
    usage.set(index, uses);
  }
  return uses;
}

export interface CourseText {
  /** Sentences for the course's page. */
  text: string;
  /** One line for search results. */
  description: string;
}

/** What sets a course apart, in a few sentences made from its data. */
export function courseText(
  c: IndexedCourse,
  index: CourseIndex,
  starter: Parts | undefined,
  lang: Lang = 'en'
): CourseText {
  const { courseText: m, common } = t(lang);
  const total = index.courses.length;
  const uses = usageOf(index);
  const name = (part: string) => localPieceName(pieceLabel(part), lang);

  const size = [common.pieces(c.pieces)];
  if (c.plates) size.push(common.plates(c.plates));
  const height = c.height ? Math.round(c.height / 2) : 0;

  const special = Object.keys(c.parts)
    .filter((p) => c.parts[p] > 0 && TELLING.has(p) && uses.get(p)! / total < COMMON)
    .sort((a, b) => uses.get(a)! - uses.get(b)! || a.localeCompare(b))
    .slice(0, 3);
  const listed = special.map((p) => `${c.parts[p]}× ${name(p)}`).join(', ');
  const rarest = special[0];
  const and = new Intl.ListFormat(lang === 'de' ? 'de' : 'en-GB');
  const lines = linesOf(c).map((l) => m.lines[l]);

  const sentences = [m.size(c.title || c.code, c.pieces, c.plates ?? 0, height)];
  if (listed) sentences.push(m.special(listed));
  if (rarest && total >= 100 && uses.get(rarest)! / total < RARE)
    sentences.push(m.rare(name(rarest), uses.get(rarest)!, total));
  if (starter && checkCourse(starter, c).missingTotal === 0) sentences.push(m.starter);
  else sentences.push(lines.length ? m.needs(and.format(lines)) : m.basic);

  return {
    text: sentences.join(' '),
    description: m.description(
      c.title,
      c.code,
      size.join(', '),
      and.format(special.slice(0, 2).map(name))
    )
  };
}
