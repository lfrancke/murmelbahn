import { piecePicture } from '$lib/pictures';
import { error, redirect } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchCourseIndex, fetchDemo, fetchSets, localName } from '$lib/api';
import { coursesWithPart, filterSlug, infoSlug, pieceAt, pieceTitle } from '$lib/pieces';
import { localPath } from '$lib/i18n/links';
import { t } from '$lib/i18n/messages';

/** Courses listed before the link to all of them. */
const LISTED = 12;

export const load: PageServerLoad = async ({ fetch, params, locals }) => {
  const m = t(locals.lang);
  const info = pieceAt(params.part);
  if (!info) throw error(404, m.pieces.notFound);
  const slug = infoSlug(info);
  if (slug !== params.part) throw redirect(301, localPath(`/pieces/${slug}`, locals.lang));

  // The page still explains the piece when the backend does not answer.
  const [index, sets, ...demos] = await Promise.all([
    fetchCourseIndex(fetch).catch(() => null),
    fetchSets(fetch).catch(() => ({})),
    ...info.variants.map((v) => fetchDemo(v.kind, fetch).catch(() => null))
  ]);
  const part = info.parts[0];
  const name = pieceTitle(info, locals.lang);
  const lang = locals.lang === 'de' ? 1 : 0;
  const text = info.text?.[lang] ?? null;
  const courses = coursesWithPart(index?.courses ?? [], part);
  const picture = info.variants[0]?.kind;
  return {
    slug,
    name,
    part,
    text,
    unknown: !!info.unknown,
    variants: info.variants.map((v, i) => ({
      kind: v.kind,
      name: v.name?.[lang] ?? null,
      demo: demos[i]
    })),
    boxes: Object.values(sets)
      .filter((s) => (s.content[part] ?? 0) > 0)
      .map((s) => ({ id: s.id, name: localName(s, locals.lang), count: s.content[part] }))
      .sort((a, b) => b.count - a.count || a.name.localeCompare(b.name)),
    filter: filterSlug(info),
    count: courses.length,
    courses: courses.slice(0, LISTED).map((c) => ({
      code: c.code,
      title: c.title,
      pieces: c.pieces,
      times: c.parts[part]
    })),
    seo: {
      title: m.pieces.piecePageTitle(name, text !== null),
      description: text ? `${name}: ${text}`.slice(0, 300) : m.pieces.pieceDescription(name),
      ...(picture ? { image: piecePicture(picture), imageSize: [480, 360] } : {})
    }
  };
};
