import { error } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import {
  fetchCourseIndex,
  fetchPlaceable,
  fetchSets,
  localName,
  localNote,
  type PlaceablePiece,
  type SetInfo
} from '$lib/api';
import type { Lang } from '$lib/i18n/lang';
import { setTexts } from '$lib/i18n/set-page';
import type { IndexedCourse } from '$lib/inventory';
import { piecesInIndex } from '$lib/pieces';
import { generatorEnabled } from '$lib/server/flags';
import {
  arrival,
  bestCourses,
  generateWith,
  otherEditions,
  rarestFirst,
  setGains,
  specialPieces,
  STARTER
} from '$lib/set-page';
import { piecePicture } from '$lib/pictures';
import { setFacts } from '$lib/set-info';
import { setPictures, setPieces } from '$lib/sets';

const COURSES = 6;

/** The name in the other language, when the set has one of its own there. */
function otherName(set: SetInfo, lang: Lang): string | null {
  const other = set.names.find((n) => n.language_code === (lang === 'de' ? 'en' : 'de'))?.name;
  return other && other !== localName(set, lang) ? other : null;
}

const card = (c: IndexedCourse) => ({
  code: c.code,
  title: c.title,
  pieces: c.pieces,
  arrival: arrival(c)
});

export const load: PageServerLoad = async ({ fetch, params, locals }) => {
  const lang = locals.lang;
  const m = setTexts(lang);
  const all = await fetchSets(fetch);
  const set = Object.hasOwn(all, params.id) ? all[params.id] : undefined;
  if (!set) throw error(404, m.notFound);

  // The page still shows the contents when the course list does not answer.
  const [index, placeable] = await Promise.all([
    fetchCourseIndex(fetch).catch(() => null),
    generatorEnabled()
      ? fetchPlaceable(fetch).catch(() => [] as PlaceablePiece[])
      : ([] as PlaceablePiece[])
  ]);
  const sets = Object.values(all);
  const contents = Object.fromEntries(sets.map((s) => [s.id, s.content]));
  const pieces = setPieces(set.content);
  const special = specialPieces(set, sets);
  const uses = new Map(index ? piecesInIndex(index).map((p) => [p.label, p.courses]) : []);
  const gains = index ? setGains(set.id, contents, index) : null;
  const name = localName(set, lang);
  const total = pieces.reduce((n, p) => n + p.count, 0);
  const pictures = setPictures(sets)[set.id];

  return {
    id: set.id,
    name,
    otherName: otherName(set, lang),
    pictures,
    note: localNote(set, lang),
    facts: setFacts(set.id),
    pieces,
    total,
    special: special.map((p) => ({ ...p, courses: index ? (uses.get(p.label) ?? 0) : null })),
    gains: gains && {
      courses: index!.courses.length,
      alone: gains.alone.length,
      starter: gains.withStarter && {
        name: localName(all[STARTER], lang),
        before: gains.withStarter.before,
        gained: gains.withStarter.gained.length
      },
      best: bestCourses(
        gains.alone.length > 0 ? gains.alone : (gains.withStarter?.gained ?? []),
        COURSES
      ).map(card)
    },
    editions: otherEditions(set.id, Object.keys(all)).map((id) => ({
      id,
      name: localName(all[id], lang)
    })),
    generate: generatorEnabled()
      ? generateWith(
          set,
          contents[STARTER] ?? {},
          rarestFirst(set, sets).map((p) => p.label),
          placeable
        )
      : null,
    seo: {
      title: m.pageTitle(name),
      description: m.description(name, total),
      ...(pictures[0] ? { image: piecePicture(pictures[0]), imageSize: [480, 360] } : {})
    }
  };
};
