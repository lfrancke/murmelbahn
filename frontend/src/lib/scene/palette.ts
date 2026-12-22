import type { Family } from './geometry';

export interface Palette {
  table: number;
  plate: number;
  plateSlot: number;
  /** Raised rim around each place on a plate. */
  plateRim: number;
  ivory: number;
  groove: number;
  lip: number;
  /** Body of a piece built from a model. */
  body: number;
  /** Light parts of a piece: a knob, a guard, a rail. */
  pale: number;
  /** Dark posts and axles inside a mechanism. */
  post: number;
  clip: number;
  stacker: number;
  /** Stackers and towers built from a model. */
  column: number;
  glass: number;
  rail: number;
  wall: number;
  balcony: number;
  marble: number;
  /** Outlines on piece edges, and how strongly they show. */
  edge: number;
  edgeOpacity: number;
}

export const COLOURS: Palette = {
  table: 0x22272b,
  plate: 0x384146,
  plateSlot: 0x2a3135,
  plateRim: 0x4d5960,
  ivory: 0xf3ede0,
  groove: 0x1f2326,
  lip: 0xd8dde0,
  body: 0x8d969c,
  pale: 0xb4bcc1,
  post: 0x3d4347,
  clip: 0x5a6670,
  stacker: 0xe4ebee,
  column: 0x7a848a,
  glass: 0xbfe2f1,
  rail: 0xcfe3ee,
  wall: 0x7d8f99,
  balcony: 0x8a969c,
  marble: 0xe8572a,
  edge: 0x0b120e,
  edgeOpacity: 0.45
};

/**
 * For printing: a white page with pale plates, mid-tone pieces and dark
 * outlines, so little ink goes on the page and pieces still read in grayscale.
 */
export const LIGHT_COLOURS: Palette = {
  table: 0xffffff,
  plate: 0xf1f3f4,
  plateSlot: 0xe2e6e8,
  plateRim: 0xdde2e5,
  ivory: 0xe9e4d8,
  groove: 0x22272b,
  lip: 0x4c555b,
  body: 0xc3c9cd,
  pale: 0xdfe4e7,
  post: 0x4c565e,
  clip: 0x4c565e,
  stacker: 0xaab4ba,
  column: 0xaab4ba,
  glass: 0x8fc0d6,
  rail: 0x56707f,
  wall: 0x6f7f88,
  balcony: 0x7a868c,
  marble: 0xe8572a,
  edge: 0x15191c,
  edgeOpacity: 0.9
};

export const FAMILY_COLOURS: Record<Family, number> = {
  start: 0xe8572a,
  finish: 0xf0b33c,
  track: 0x8e979c,
  tunnel: 0x6b7f8c,
  switch: 0x2f9e8f,
  mechanism: 0x4a78c9,
  skytrax: 0x5fb3e3,
  holder: 0x9aa4a9,
  stacker: 0xe4ebee
};

/** Further marbles after the first get these, in order. */
export const MARBLE_COLOURS = [0xe8572a, 0xf0b33c, 0x5fb3e3, 0xd65db1, 0x8bd16b];

export function css(colour: number): string {
  return `#${colour.toString(16).padStart(6, '0')}`;
}
