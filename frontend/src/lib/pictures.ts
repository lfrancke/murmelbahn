/**
 * Part of every picture address. Browsers and other sites keep pictures for
 * days without asking again, so a new look needs new addresses. Goes up with
 * `PICTURE_VERSION` in the Rust code and with new pictures in `static/`.
 */
const VERSION = 3;

/** Address of the picture of a course on a card. */
export function cardPicture(code: string): string {
  return `/course/${encodeURIComponent(code)}/preview.jpg?size=card&v=${VERSION}`;
}

/** Address of the picture of a piece. */
export function piecePicture(kind: string): string {
  return `/pieces/${kind}.webp?v=${VERSION}`;
}

/** Address of the small picture of a piece without a ground. */
export function smallPiecePicture(kind: string): string {
  return `/pieces/small/${kind}.webp?v=${VERSION}`;
}

/** Address of the picture other sites show for a link to a course. */
export function linkPicture(code: string, lang: string): string {
  return `/course/${encodeURIComponent(code)}/preview.jpg?lang=${lang}&v=${VERSION}`;
}

/** Picture for links to every other page. */
export const SITE_PICTURE = `/preview.png?v=${VERSION}`;
