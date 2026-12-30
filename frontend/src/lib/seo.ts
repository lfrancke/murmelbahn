export const SITE_NAME = 'Murmelbahn';
export const DEFAULT_DESCRIPTION =
  'What can you build with your GraviTrax? Find courses that fit your boxes, have new ones made, or look up a code from the app. See each course in 3D with every piece it needs.';
export const PUBLISHER = {
  name: 'Lars Francke',
  url: 'https://github.com/lfrancke'
};

/** Longest title search results show in full, more or less. */
const TITLE_LENGTH = 60;

/** The first of these titles that is short enough, or the last one. */
export function fitting(...titles: string[]): string {
  return titles.find((t) => t.length <= TITLE_LENGTH) ?? titles[titles.length - 1];
}

/** A page title with the name of the site, where there is room for it. */
export function buildPageTitle(pageTitle: string): string {
  if (pageTitle.includes(SITE_NAME)) return pageTitle;
  return fitting(`${pageTitle} · ${SITE_NAME}`, pageTitle);
}
