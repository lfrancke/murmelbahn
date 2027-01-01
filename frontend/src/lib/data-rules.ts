// What the files in `data` may contain. This module imports none of them, so that
// the check of the files can explain what is wrong with one that cannot be read.

/** What kind of product a set is. */
export const SET_GROUPS = ['complete', 'extension', 'element', 'game', 'go', 'advent'] as const;
export type SetGroup = (typeof SET_GROUPS)[number];

/** Product lines first, then themes. A set can have several. */
export const SET_TAGS = ['classic', 'pro', 'power', 'skytrax', 'movies'] as const;
export type SetTag = (typeof SET_TAGS)[number];

/** Where the videos of courses may be. */
const HOSTS = {
  'youtube.com': 'youtube',
  'youtu.be': 'youtube',
  'facebook.com': 'facebook',
  'fb.watch': 'facebook',
  'instagram.com': 'instagram'
} as const;

export type VideoHost = (typeof HOSTS)[keyof typeof HOSTS];

/** Where a video is, or null for an address this site does not link to. */
export function videoHost(address: string): VideoHost | null {
  if (!URL.canParse(address)) return null;
  const { protocol, hostname } = new URL(address);
  const host = hostname.replace(/^(www|m)\./, '');
  return protocol === 'https:' && Object.hasOwn(HOSTS, host)
    ? HOSTS[host as keyof typeof HOSTS]
    : null;
}
