import { error } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchCourseIndex } from '$lib/api';
import { pieceLabel } from '$lib/scene/names';

export const load: PageServerLoad = async ({ fetch }) => {
  const index = await fetchCourseIndex(fetch).catch(() => null);
  if (!index) throw error(503, 'The course statistics are not available right now.');

  const courses = index.courses;
  const used = new Map<string, { pieces: number; courses: number }>();
  for (const c of courses) {
    for (const [part, n] of Object.entries(c.parts)) {
      if (n <= 0) continue;
      const label = pieceLabel(part);
      const entry = used.get(label) ?? { pieces: 0, courses: 0 };
      entry.pieces += n;
      entry.courses += 1;
      used.set(label, entry);
    }
  }
  const sizes = courses.map((c) => c.pieces).sort((a, b) => a - b);
  const median = sizes.length ? sizes[Math.floor(sizes.length / 2)] : 0;
  return {
    total: courses.length,
    median,
    popular: [...used]
      .map(([label, u]) => ({ label, ...u }))
      .sort((a, b) => b.courses - a.courses)
      .slice(0, 25),
    biggest: [...courses]
      .sort((a, b) => b.pieces - a.pieces)
      .slice(0, 10)
      .map((c) => ({ code: c.code, title: c.title, pieces: c.pieces })),
    seo: {
      title: 'Statistics',
      description: 'Which GraviTrax pieces the saved courses use most, and the biggest courses.'
    }
  };
};
