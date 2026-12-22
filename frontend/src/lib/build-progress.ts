/** How far a course is built, kept in this browser. */
export interface BuildProgress {
  /** Step shown last, from 0. */
  step: number;
  /** Keys of the things placed, see `StepItem`. */
  placed: string[];
  /** Labels of the parts gathered beforehand. */
  gathered: string[];
}

interface Stored extends BuildProgress {
  /** `stepsHash` of the steps the progress belongs to. */
  hash: string;
  at: number;
}

const STORAGE_KEY = 'murmelbahn.build';
/** Courses remembered; the one not touched for longest goes first. */
const MAX_COURSES = 20;

function hash(text: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193);
  return (h >>> 0).toString(36);
}

/**
 * Identifies a division into steps by the keys in each. Progress saved for
 * another division would point at the wrong pieces.
 */
export function stepsHash(steps: { key: string }[][]): string {
  return hash(steps.map((s) => s.map((i) => i.key).join(',')).join(';'));
}

/** Short storage key for a generated course, whose address is long. */
export function generatedKey(params: string, suggestion: number): string {
  return `g-${hash(params)}-${suggestion}`;
}

function isStored(v: unknown): v is Stored {
  const s = v as Stored;
  return (
    !!s &&
    typeof s === 'object' &&
    typeof s.hash === 'string' &&
    Number.isInteger(s.step) &&
    Array.isArray(s.placed) &&
    Array.isArray(s.gathered)
  );
}

function readAll(): Record<string, Stored> {
  try {
    const raw = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}');
    if (!raw || typeof raw !== 'object') return {};
    return Object.fromEntries(Object.entries(raw).filter(([, v]) => isStored(v))) as Record<
      string,
      Stored
    >;
  } catch {
    return {};
  }
}

function writeAll(all: Record<string, Stored>) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(all));
  } catch {
    // Storage blocked or full: progress lasts as long as the page.
  }
}

export function loadProgress(course: string, stepHash: string): BuildProgress | null {
  const found = readAll()[course];
  if (!found || found.hash !== stepHash) return null;
  return { step: Math.max(0, found.step), placed: found.placed, gathered: found.gathered };
}

export function saveProgress(course: string, stepHash: string, progress: BuildProgress) {
  const all = readAll();
  all[course] = { ...progress, hash: stepHash, at: Date.now() };
  const kept = Object.entries(all)
    .sort(([, a], [, b]) => (b.at ?? 0) - (a.at ?? 0))
    .slice(0, MAX_COURSES);
  writeAll(Object.fromEntries(kept));
}

export function clearProgress(course: string) {
  const all = readAll();
  delete all[course];
  writeAll(all);
}
