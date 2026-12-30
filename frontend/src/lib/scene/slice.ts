/**
 * Hides pieces on the graphics card, so that moving a cut or following a
 * marble changes a few numbers and no geometry. Every corner of a shape
 * carries the piece it is part of: the middle of the piece and the height it
 * counts for. The sums are those of `levels.ts`, where they are tested.
 */
import * as THREE from 'three';
import { SMALL_STACKER } from './geometry';
import { CLEARANCE, FAR, NEAR, hiddenAround, hiddenBy, type Cut, type Follow } from './levels';

/** The middle of a piece on the ground plane and its height in small stackers. */
export type Piece = [x: number, z: number, height: number];

/** Shapes that stand on the ground and are cut off instead of hidden have this added to their foot. */
const COLUMN = 10000;

/** A column of stackers or a wall with its foot at `base`. */
export const column = (x: number, z: number, base: number): Piece => [x, z, COLUMN + base];

export const PIECE = 'piece';

/** Marks all corners of a shape as part of `piece`. */
export function mark(g: THREE.BufferGeometry, piece: Piece) {
  const values = new Float32Array(g.getAttribute('position').count * 3);
  for (let i = 0; i < values.length; i += 3) values.set(piece, i);
  g.setAttribute(PIECE, new THREE.BufferAttribute(values, 3));
}

const f = (n: number) => n.toFixed(4);

const SHARE = /* glsl */ `
attribute vec3 ${PIECE};
uniform vec2 uCut;
uniform vec4 uMarble;
uniform vec4 uEye;
uniform bool uCrisp;
varying float vHidden;
float hiddenShare(vec3 p) {
  float cut = smoothstep(uCut.x, uCut.x + uCut.y, p.z);
  #ifdef CUT_ONLY
  return cut;
  #endif
  if (uEye.w <= 0.0) return cut;
  vec3 line = uEye.xyz - uMarble.xyz;
  vec3 to = vec3(p.x, p.z * ${f(SMALL_STACKER)}, p.y) - uMarble.xyz;
  float t = clamp(dot(to, line) / dot(line, line), 0.0, 1.0);
  float over = smoothstep(uMarble.w + ${f(CLEARANCE)}, uMarble.w + ${f(CLEARANCE + 1)}, p.z);
  float near = 1.0 - smoothstep(${f(NEAR)}, ${f(FAR)}, length(to - line * t));
  return max(cut, uEye.w * over * near);
}
`;

const PLACE = /* glsl */ `
#include <begin_vertex>
if (${PIECE}.z >= ${f(COLUMN / 2)}) {
  float foot = ${PIECE}.z - ${f(COLUMN)};
  float top = uCut.x;
  if (uEye.w > 0.0) {
    vec2 line = uEye.xz - uMarble.xz;
    vec2 to = ${PIECE}.xy - uMarble.xz;
    float t = clamp(dot(to, line) / max(dot(line, line), 0.0001), 0.0, 1.0);
    float near = uEye.w * (1.0 - smoothstep(${f(NEAR)}, ${f(FAR)}, length(to - line * t)));
    float sight = mix(uMarble.w, uEye.y / ${f(SMALL_STACKER)}, t);
    // Comes down to the line of sight as the marble gets nearer.
    top = min(top, sight + (1.0 - near) * 60.0);
  }
  vHidden = foot >= top ? 1.0 : 0.0;
  transformed.y = min(transformed.y, max(top, foot) * ${f(SMALL_STACKER)});
} else vHidden = hiddenShare(${PIECE});
if (uCrisp) vHidden = step(0.5, vHidden);
`;

// Hidden pieces leave the picture before they cost anything to fill in.
const DROP = /* glsl */ `
#include <project_vertex>
if (vHidden >= 1.0) gl_Position = vec4(0.0, 0.0, 2.0, 1.0);
`;

// Pieces fade in a fine grain, which needs no sorting.
const GRAIN = /* glsl */ `
#include <clipping_planes_fragment>
if (vHidden > 0.0 && fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) < vHidden) discard;
`;

/**
 * What of a shape shows: the pieces that are left, the hidden ones only, or all
 * with those faint. The highlighted route stays whole around the followed marble.
 */
export type Look = 'solid' | 'outline' | 'route' | 'highlight';

export class Slice {
  private uniforms = {
    /** The height of the cut and the band over which pieces fade. */
    uCut: { value: new THREE.Vector2(1e4, 1) },
    /** The followed marble and the height of the piece it is on. */
    uMarble: { value: new THREE.Vector4() },
    /** The camera, and how far following is switched on. */
    uEye: { value: new THREE.Vector4() },
    uCrisp: { value: false }
  };
  private follow: Follow = { amount: 0, marble: [0, 0, 0], height: 0, eye: [0, 0, 0] };
  private cut: Cut = { height: 1e4, band: 1 };

  constructor(
    /** Pieces are there or not, without fading. */
    private crisp: boolean
  ) {
    this.uniforms.uCrisp.value = crisp;
  }

  /** Draws shadows of what is left. */
  readonly depth = this.apply(new THREE.MeshDepthMaterial());

  apply<T extends THREE.Material>(mat: T, look: Look = 'solid'): T {
    mat.onBeforeCompile = (shader) => {
      Object.assign(shader.uniforms, this.uniforms);
      shader.vertexShader = shader.vertexShader
        .replace(
          '#include <common>',
          `#include <common>\n${look === 'highlight' ? '#define CUT_ONLY' : ''}\n${SHARE}`
        )
        .replace('#include <begin_vertex>', PLACE);
      let share = GRAIN;
      if (look === 'solid')
        shader.vertexShader = shader.vertexShader.replace('#include <project_vertex>', DROP);
      else
        share = `#include <clipping_planes_fragment>
          diffuseColor.a *= ${look === 'outline' ? 'vHidden' : 'mix(1.0, 0.2, vHidden)'};`;
      shader.fragmentShader = shader.fragmentShader
        .replace('#include <common>', '#include <common>\nvarying float vHidden;')
        .replace('#include <clipping_planes_fragment>', share);
    };
    mat.customProgramCacheKey = () => `slice-${look}`;
    return mat;
  }

  set(cut: Cut, follow: Follow) {
    this.cut = cut;
    this.follow = follow;
    this.uniforms.uCut.value.set(cut.height, cut.band);
    this.uniforms.uMarble.value.set(...follow.marble, follow.height);
    this.uniforms.uEye.value.set(...follow.eye, follow.amount);
  }

  /** How far a piece is hidden, from 0 to 1. */
  hidden([x, z, height]: Piece): number {
    const share = Math.max(
      hiddenBy(this.cut, height),
      this.follow.amount > 0 ? hiddenAround(this.follow, x, z, height) : 0
    );
    return this.crisp ? Math.round(share) : share;
  }

  dispose() {
    this.depth.dispose();
  }
}
