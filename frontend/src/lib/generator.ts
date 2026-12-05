import type { Inventory } from './inventory';
import type { Marble, Scene } from './scene/types';

export type Size = 'small' | 'medium' | 'large';

/** Everything that decides a generated course; a permalink carries exactly this. */
export interface GenerateParams {
  inventory: { sets: Record<string, number>; corrections: Record<string, number> };
  required: string[];
  seed?: number;
  size?: Size;
}

export interface Suggestion {
  code: string;
  scene: Scene;
  marbles: Marble[];
  parts: Record<string, number>;
  /** The course in the GraviTrax app's save format, base64. */
  app_file: string;
}

export interface GenerateResult {
  version: number;
  code: string;
  params: string;
  seed: number;
  size: Size;
  courses: Suggestion[];
  attempts: number;
  rejected: Record<string, number>;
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
      inventory: { sets: p.inventory.sets ?? {}, corrections: p.inventory.corrections ?? {} },
      required: Array.isArray(p.required) ? p.required.map(String) : [],
      seed: typeof p.seed === 'number' ? p.seed : undefined,
      size: p.size === 'small' || p.size === 'large' ? p.size : 'medium'
    };
  } catch {
    return null;
  }
}

export function paramsFromInventory(
  inv: Inventory,
  required: string[],
  size: Size,
  seed: number
): GenerateParams {
  return {
    inventory: { sets: { ...inv.sets }, corrections: { ...inv.corrections } },
    required: [...required].sort(),
    seed,
    size
  };
}

/** A seed small enough to survive JSON numbers exactly. */
export function randomSeed(): number {
  return Math.floor(Math.random() * 2 ** 48);
}
