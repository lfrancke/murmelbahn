import type { PageServerLoad } from './$types';
import { fetchCourseIndex } from '$lib/api';
import { GROUPS, PIECES } from '$lib/piece-info';
import { infoSlug, pieceTitle } from '$lib/pieces';
import { pieceLabel } from '$lib/scene/names';
import { t } from '$lib/i18n/messages';

export const load: PageServerLoad = async ({ fetch, locals }) => {
  // The pieces themselves are known without the backend; only the numbers of
  // courses come from it.
  const index = await fetchCourseIndex(fetch).catch(() => null);
  const m = t(locals.lang);
  const uses = new Map<string, number>();
  for (const c of index?.courses ?? [])
    for (const [part, n] of Object.entries(c.parts))
      if (n > 0) uses.set(part, (uses.get(part) ?? 0) + 1);
  const pieces = PIECES.map((info) => ({
    slug: infoSlug(info),
    name: pieceTitle(info, locals.lang),
    // People search for the name on the box as well as for ours.
    words: [
      ...pieceTitle(info, 'en').split(' '),
      ...info.parts.map((p) => pieceLabel(p)),
      ...info.variants.map((v) => pieceLabel(v.kind))
    ]
      .join(' ')
      .toLowerCase(),
    group: info.group,
    kind: info.variants[0]?.kind ?? null,
    courses: index ? (uses.get(info.parts[0]) ?? 0) : null
  }));
  return {
    groups: GROUPS.map((group) => ({
      group,
      pieces: pieces
        .filter((p) => p.group === group)
        .sort(
          (a, b) =>
            Number(!!b.kind) - Number(!!a.kind) ||
            (b.courses ?? 0) - (a.courses ?? 0) ||
            a.name.localeCompare(b.name)
        )
    })).filter((g) => g.pieces.length > 0),
    total: index?.courses.length ?? 0,
    seo: {
      title: m.pieces.pageTitle,
      description: m.pieces.description
    }
  };
};
