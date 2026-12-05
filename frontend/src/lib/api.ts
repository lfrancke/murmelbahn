import { env } from '$env/dynamic/private';
import type { SceneResponse } from '$lib/scene/types';
import type { CourseIndex } from '$lib/inventory';
import type { GenerateParams, GenerateResult } from '$lib/generator';

const BASE = env.INTERNAL_API ?? 'http://localhost:8080';

export interface Name {
  language_code: string;
  name: string;
}
export interface SetInfo {
  id: string;
  names: Name[];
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
}

export interface SavedCourse {
  header: { version: string };
  course: { meta_data: { title: string; creation_timestamp: number } };
}

async function getJson<T>(path: string, fetcher: typeof fetch): Promise<T | null> {
  const res = await fetcher(`${BASE}${path}`);
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`API ${path} returned ${res.status}`);
  return (await res.json()) as T;
}

export function fetchSavedCourse(code: string, fetcher: typeof fetch) {
  return getJson<SavedCourse>(`/api/course/${encodeURIComponent(code)}/dump`, fetcher);
}

export function fetchScene(code: string, fetcher: typeof fetch) {
  return getJson<SceneResponse>(`/api/course/${encodeURIComponent(code)}/scene`, fetcher);
}

export function fetchBom(code: string, fetcher: typeof fetch) {
  return getJson<Bom>(`/api/course/${encodeURIComponent(code)}/bom`, fetcher);
}

export function fetchCourseIndex(fetcher: typeof fetch) {
  return getJson<CourseIndex>('/api/courses/index', fetcher);
}

export async function fetchSets(fetcher: typeof fetch): Promise<SetList> {
  return (await getJson<SetList>('/api/set/list', fetcher)) ?? {};
}

export async function fetchPlaceable(fetcher: typeof fetch): Promise<string[]> {
  const list = await getJson<{ kind: string }[]>('/api/generate/placeable', fetcher);
  return (list ?? []).map((p) => p.kind);
}

/** Runs the generator; on failure returns the backend's message and status. */
export async function generateCourses(
  params: GenerateParams,
  fetcher: typeof fetch,
  client: string
): Promise<{ result: GenerateResult } | { error: string; status: number }> {
  const res = await fetcher(`${BASE}/api/generate`, {
    method: 'POST',
    // The backend rate-limits per visitor, not per SvelteKit server.
    headers: { 'Content-Type': 'application/json', 'x-forwarded-for': client },
    body: JSON.stringify(params)
  });
  if (!res.ok) return { error: (await res.text()) || `Error ${res.status}`, status: res.status };
  return { result: (await res.json()) as GenerateResult };
}

export function englishName(set: SetInfo): string {
  return set.names.find((n) => n.language_code === 'en')?.name ?? set.names[0]?.name ?? set.id;
}
