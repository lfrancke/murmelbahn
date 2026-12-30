// The models built by tools/tiles. Every piece is a chunk of its own, so a
// course loads only the pieces it has, and nothing here depends on three.js.
import { isTower } from './geometry';
import { movingParts } from './movement';
import type { Scene } from './types';

/** What a surface is made of, in the order the model files number them. */
export const ROLES = [
  'body',
  'dark',
  'accent',
  'pale',
  'steel',
  'post',
  'clear',
  'red',
  'green',
  'blue'
] as const;
export type Role = (typeof ROLES)[number];

export interface ModelPart {
  role: Role;
  positions: Float32Array;
  normals: Float32Array;
  index: Uint16Array;
}

export interface Model {
  /** The model shows all of the piece, so no mechanism is drawn on it. */
  whole: boolean;
  /** The detailed model and the light one for big courses. */
  levels: ModelPart[][];
  /** Height above its underside. */
  height: number;
}

const files = import.meta.glob<string>('./models/*.bin', {
  query: '?url&inline',
  import: 'default'
});

const UNITS = 2000;
const VERSION = 2;

/** Reads a model file, see `write_model` in tools/tiles/tiles.py. */
export function decodeModel(bytes: Uint8Array): Model {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let at = 0;
  const u8 = () => view.getUint8(at++);
  const u16 = () => {
    at += 2;
    return view.getUint16(at - 2, true);
  };
  if (u8() !== VERSION) throw new Error('unknown model version');
  const whole = u8() === 1;
  const levels: ModelPart[][] = [];
  let height = 0;
  for (let level = u8(); level > 0; level--) {
    const parts: ModelPart[] = [];
    for (let part = u8(); part > 0; part--) {
      const role = ROLES[u8()];
      const points = u16();
      const corners = u16();
      const positions = new Float32Array(points * 3);
      const normals = new Float32Array(points * 3);
      for (let axis = 0; axis < 3; axis++) {
        let last = 0;
        for (let i = 0; i < points; i++, at += 2) {
          last = ((last + view.getInt16(at, true)) << 16) >> 16;
          positions[i * 3 + axis] = last / UNITS;
          if (axis === 1) height = Math.max(height, last / UNITS);
        }
      }
      for (let axis = 0; axis < 3; axis++) {
        let last = 0;
        for (let i = 0; i < points; i++, at++) {
          last = ((last + view.getInt8(at)) << 24) >> 24;
          normals[i * 3 + axis] = last / 127;
        }
      }
      const index = new Uint16Array(corners);
      let last = 0;
      for (let i = 0; i < corners; i++, at += 2) {
        last = (last + view.getInt16(at, true)) & 0xffff;
        index[i] = last;
      }
      parts.push({ role, positions, normals, index });
    }
    levels.push(parts);
  }
  return { whole, levels, height };
}

const loaded = new Map<string, Model>();
const loading = new Map<string, Promise<void>>();

function load(name: string): Promise<void> {
  let job = loading.get(name);
  if (!job) {
    job = files[`./models/${name}.bin`]().then((url) => {
      const text = atob(url.slice(url.indexOf(',') + 1));
      loaded.set(name, decodeModel(Uint8Array.from(text, (c) => c.charCodeAt(0))));
    });
    // A failed download may work the next time a course is opened.
    job.catch(() => loading.delete(name));
    loading.set(name, job);
  }
  return job;
}

export const STRAIGHT_RAILS = ['RailShort', 'RailMedium', 'RailLong'] as const;

/** The models a course needs, as far as there are any. */
export function modelNames(scene: Scene): string[] {
  const names = new Set(scene.tiles.map((t) => t.kind));
  for (const kind of [...names]) for (const part of movingParts(kind)) names.add(part.model);
  if (scene.walls.some((w) => w.balconies.length)) names.add('Balcony');
  if (scene.layers.some((l) => l.kind.startsWith('BaseLayer'))) names.add('PlateCell');
  if (scene.layers.some((l) => !l.kind.startsWith('BaseLayer'))) names.add('LayerCell');
  if (scene.pillars.length || scene.tiles.some((t) => t.stackers > 0 && !isTower(t.kind))) {
    names.add('Stacker');
    names.add('StackerSmall');
  }
  if (scene.rails.length) for (const name of STRAIGHT_RAILS) names.add(name);
  return [...names].filter((name) => `./models/${name}.bin` in files);
}

/** Loads the models of a course. Resolves once all are there. */
export async function loadModels(scene: Scene): Promise<void> {
  await Promise.all(modelNames(scene).map(load));
}

/** The models of a course if all of them are loaded, or null. */
export function loadedModels(scene: Scene): Map<string, Model> | null {
  const names = modelNames(scene);
  return names.every((name) => loaded.has(name)) ? loaded : null;
}
