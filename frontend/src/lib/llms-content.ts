import { SITE_NAME, DEFAULT_DESCRIPTION } from './seo';

// Markdown summary served at /llms.txt (llmstxt.org convention) so agents can
// understand the site and use the JSON/CSV API.
export function buildLlmsTxt(origin: string): string {
  return `# ${SITE_NAME}

> ${DEFAULT_DESCRIPTION}

## Pages

Addresses are in English. The German version of a page is at the same address under ${origin}/de, for example ${origin}/de/courses.

- [Home and course lookup](${origin}/)
- [Courses](${origin}/courses): every saved course, with filters by size, plates, pieces and your boxes.
- [What can I build?](${origin}/build): enter the sets you own to find the courses you can build and the set that would add the most, and to generate new courses, checked in a marble simulation.
- [Pieces](${origin}/pieces): every piece, with a page per piece: what it does, the sets it comes in and the courses that use it.
- [Sets](${origin}/sets): every set and its pieces, with a page per set: article numbers, all pieces and the courses it can build.
- ${origin}/course/CODE : a course by its app code, in 3D with its parts list. ${origin}/course/CODE/print has building instructions to print.
- [All sets and pieces](${origin}/sets/table): one table with how many of each piece every set has.
- [Compare sets](${origin}/sets/compare): the pieces of two to four sets side by side.
- Search: ${origin}/search?q=WORDS finds courses, pieces and sets by name, English or German, and sets by article number.
- [Statistics](${origin}/stats)
- [About](${origin}/about)

## API

A course is identified by its app code. For a code CODE:

- ${origin}/api/course/CODE/bom : bill of materials as JSON.
- ${origin}/api/course/CODE/bom?format=csv : bill of materials as GraviSheet CSV.
- ${origin}/api/course/CODE/dump : the full parsed course as JSON.
- ${origin}/api/course/CODE/scene : the course as placed 3D pieces, with the simulated marble runs.
- ${origin}/api/set/list : every known set and its contents.
`;
}
