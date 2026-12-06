import type { Inventory } from './inventory';
import type { Marble, Scene } from './scene/types';

export type Size = 'small' | 'medium' | 'large' | 'xl' | 'xxl';

export const SIZES: Size[] = ['small', 'medium', 'large', 'xl', 'xxl'];

/** Engine assumed when nothing says otherwise. The server's default wins, see `engineOf`. */
export const DEFAULT_ENGINE = 6;

/**
 * Engine a link is generated with: the one it names, v5 for a link from
 * before v6 (a version but no engine), otherwise the server's default.
 */
export function engineOf(params: GenerateParams | null, fallback: number): number {
  if (params?.engine !== undefined) return params.engine;
  if (params?.v !== undefined) return 5;
  return fallback;
}

/** Everything that decides a generated course; a permalink carries exactly this. */
export interface GenerateParams {
  /** Generator version the link was made with. */
  v?: number;
  inventory: { sets: Record<string, number>; corrections: Record<string, number> };
  required: string[];
  seed?: number;
  size?: Size;
  /** Generator engine, 5 or 6; absent means the server's default. */
  engine?: number;
}

export interface Suggestion {
  code: string;
  scene: Scene;
  marbles: Marble[];
  parts: Record<string, number>;
  /** The course in the GraviTrax app's save format, base64, when the server offers it. */
  app_file?: string;
}

export interface GenerateResult {
  version: number;
  engine?: number;
  /** Set when the link was made with an older generator version. */
  requested_version?: number;
  code: string;
  params: string;
  seed: number;
  size: Size;
  /** The server's safety net stopped the search early; the link may show other courses later. */
  truncated?: boolean;
  courses: Suggestion[];
}

/** Error body of the generate endpoint. */
export interface GenerateFailure {
  error: string;
  message: string;
  /** The piece the error is about, as a tile kind. */
  piece?: string;
  status: number;
}

/** Asks the backend for courses, from the browser. */
export async function requestCourses(
  params: GenerateParams,
  fetcher: typeof fetch = fetch
): Promise<{ result: GenerateResult } | { failure: GenerateFailure }> {
  let res: Response;
  try {
    res = await fetcher('/api/generate', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(params)
    });
  } catch {
    return { failure: { error: 'unreachable', message: '', status: 0 } };
  }
  if (res.ok) return { result: (await res.json()) as GenerateResult };
  const body = await res.json().catch(() => null);
  return {
    failure: {
      error: typeof body?.error === 'string' ? body.error : 'unknown',
      message: typeof body?.message === 'string' ? body.message : `Error ${res.status}`,
      piece: typeof body?.piece === 'string' ? body.piece : undefined,
      status: res.status
    }
  };
}

function toBase64Url(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let binary = '';
  for (const b of bytes) binary += String.fromCharCode(b);
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function fromBase64Url(value: string): string {
  const padded = value.replace(/-/g, '+').replace(/_/g, '/');
  const binary = atob(padded + '='.repeat((4 - (padded.length % 4)) % 4));
  return new TextDecoder().decode(Uint8Array.from(binary, (c) => c.charCodeAt(0)));
}

export function encodeParams(params: GenerateParams): string {
  return toBase64Url(JSON.stringify(params));
}

/** Reads permalink parameters, or null when they are not ours. */
export function decodeParams(value: string): GenerateParams | null {
  try {
    const p = JSON.parse(fromBase64Url(value)) as GenerateParams;
    if (!p || typeof p !== 'object' || !p.inventory || typeof p.inventory !== 'object') return null;
    return {
      ...(typeof p.v === 'number' ? { v: p.v } : {}),
      inventory: { sets: p.inventory.sets ?? {}, corrections: p.inventory.corrections ?? {} },
      required: Array.isArray(p.required) ? p.required.map(String) : [],
      seed: typeof p.seed === 'number' ? p.seed : undefined,
      size: SIZES.includes(p.size as Size) ? (p.size as Size) : 'medium',
      ...(p.engine === 5 || p.engine === 6 ? { engine: p.engine } : {})
    };
  } catch {
    return null;
  }
}

export function paramsFromInventory(
  inv: Inventory,
  required: string[],
  size: Size,
  seed: number,
  engine: number = DEFAULT_ENGINE
): GenerateParams {
  return {
    inventory: { sets: { ...inv.sets }, corrections: { ...inv.corrections } },
    required: [...required].sort(),
    seed,
    size,
    engine
  };
}

/**
 * How many tiles of a kind the parts allow, given the parts one tile takes.
 * A kind whose parts are unknown counts as none.
 */
export function ownedCount(have: Record<string, number>, parts: string[]): number {
  if (parts.length === 0) return 0;
  const need: Record<string, number> = {};
  for (const p of parts) need[p] = (need[p] ?? 0) + 1;
  return Math.min(...Object.entries(need).map(([p, n]) => Math.floor((have[p] ?? 0) / n)));
}

/** A seed small enough to survive JSON numbers exactly. */
export function randomSeed(): number {
  return Math.floor(Math.random() * 2 ** 48);
}
