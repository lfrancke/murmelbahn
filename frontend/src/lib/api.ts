import { env } from '$env/dynamic/private';
import type { SceneResponse } from '$lib/scene/types';
import type { CourseIndex } from '$lib/inventory';

const BASE = env.INTERNAL_API ?? 'http://localhost:8080';

export interface Name {
  language_code: string;
  name: string;
}
export interface SetInfo {
  id: string;
  names: Name[];
  /** Where the list differs from what is in the box. */
  notes?: { language_code: string; text: string }[];
  content: Record<string, number>;
}
export type SetList = Record<string, SetInfo>;

export interface Bom {
  layers: Record<string, number>;
  tiles: Record<string, number>;
  rails: Record<string, number>;
  walls: Record<string, number>;
  balconies: number;
  rails_small: number;
  rails_medium: number;
  rails_large: number;
  connectors: number;
  /**
   * The same course in parts as they lie in the box. Missing when the course
   * has a piece without a known part.
   */
  elements?: Record<string, number>;
}

export interface SavedCourse {
  header: { version: string };
  course: { meta_data: { title: string; creation_timestamp: number } };
}

/** The backend refused because this client looked up too many unknown codes. */
export class RateLimitedError extends Error {
  constructor(public retryAfter: number) {
    super(`rate limited, retry in ${retryAfter} s`);
  }
}

/** The backend is overloaded or did not answer in time. */
export class BusyError extends Error {
  constructor(public retryAfter: number) {
    super(`backend busy, retry in ${retryAfter} s`);
  }
}

async function getJson<T>(path: string, fetcher: typeof fetch): Promise<T | null> {
  let res: Response;
  try {
    res = await fetcher(`${BASE}${path}`);
  } catch (e) {
    if (e instanceof DOMException && (e.name === 'TimeoutError' || e.name === 'AbortError')) {
      throw new BusyError(10);
    }
    throw e;
  }
  if (res.status === 404) return null;
  if (res.status === 429) throw new RateLimitedError(Number(res.headers.get('retry-after')) || 10);
  if (res.status === 503) throw new BusyError(Number(res.headers.get('retry-after')) || 10);
  if (!res.ok) throw new Error(`API ${path} returned ${res.status}`);
  return (await res.json()) as T;
}

export function fetchSavedCourse(code: string, fetcher: typeof fetch) {
  return getJson<SavedCourse>(`/api/course/${encodeURIComponent(code)}/dump`, fetcher);
}

export function fetchScene(code: string, fetcher: typeof fetch) {
  return getJson<SceneResponse>(`/api/course/${encodeURIComponent(code)}/scene`, fetcher);
}

/** A small layout that shows what a piece does, or null for a piece without one. */
export function fetchDemo(kind: string, fetcher: typeof fetch) {
  return getJson<SceneResponse>(`/api/piece/${encodeURIComponent(kind)}/demo`, fetcher);
}

export function fetchBom(code: string, fetcher: typeof fetch) {
  return getJson<Bom>(`/api/course/${encodeURIComponent(code)}/bom`, fetcher);
}

const INDEX_FRESH_MS = 5 * 60_000;
let index: { value: CourseIndex; at: number } | null = null;
let loadingIndex: Promise<CourseIndex | null> | null = null;

/**
 * The course index, kept between requests: most pages need it and reading it
 * takes longer than everything else about them. An outdated one is still used
 * while a new one loads. Callers share the object and must not change it.
 */
export async function fetchCourseIndex(fetcher: typeof fetch): Promise<CourseIndex | null> {
  if (index && Date.now() - index.at < INDEX_FRESH_MS) return index.value;
  loadingIndex ??= getJson<CourseIndex>('/api/courses/index', fetcher)
    .then((value) => {
      if (value) index = { value, at: Date.now() };
      return value;
    })
    .finally(() => (loadingIndex = null));
  if (!index) return loadingIndex;
  loadingIndex.catch(() => {});
  return index.value;
}

export async function fetchSets(fetcher: typeof fetch): Promise<SetList> {
  return (await getJson<SetList>('/api/set/list', fetcher)) ?? {};
}

/** A piece the generator can place, and the parts one such tile takes. */
export interface PlaceablePiece {
  kind: string;
  parts: string[];
}

export async function fetchPlaceable(fetcher: typeof fetch): Promise<PlaceablePiece[]> {
  const list = await getJson<{ kind: string; parts?: string[] }[]>(
    '/api/generate/placeable',
    fetcher
  );
  return (list ?? []).map((p) => ({ kind: p.kind, parts: p.parts ?? [] }));
}

export function englishName(set: SetInfo): string {
  return set.names.find((n) => n.language_code === 'en')?.name ?? set.names[0]?.name ?? set.id;
}

/** The set's name in `lang`, falling back to English and then any name. */
export function localName(set: SetInfo, lang: 'en' | 'de'): string {
  return set.names.find((n) => n.language_code === lang)?.name ?? englishName(set);
}

/** What to know about the contents of a set, or null when there is nothing to say. */
export function localNote(set: SetInfo, lang: 'en' | 'de'): string | null {
  return set.notes?.find((n) => n.language_code === lang)?.text ?? null;
}
