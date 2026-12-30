import type { Family } from './geometry';

export interface Palette {
  table: number;
  plate: number;
  plateSlot: number;
  /** Raised rim around each place on a plate. */
  plateRim: number;
  ivory: number;
  groove: number;
  /** Line along the middle of a flat groove, so it reads as a half pipe. */
  grooveLight: number;
  /** Holes, sheets and other dark insides. */
  dark: number;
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
  table: 0x0f7282,
  plate: 0x04505f,
  plateSlot: 0x034754,
  plateRim: 0x0f6a7a,
  ivory: 0xffffff,
  groove: 0xa3a1b4,
  grooveLight: 0xcfcddb,
  dark: 0x33474f,
  lip: 0xffffff,
  body: 0xffffff,
  pale: 0xffffff,
  post: 0x47555c,
  clip: 0x6f8086,
  stacker: 0xc7d5d8,
  column: 0xa9c0c5,
  glass: 0xc9f0f6,
  rail: 0xf0f8fa,
  wall: 0x9dbcc4,
  balcony: 0xa9bcc0,
  marble: 0xe8572a,
  edge: 0x0c2f36,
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
  grooveLight: 0x22272b,
  dark: 0x22272b,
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

/** Bright plastic: white bodies, soft grooves. */
export const TOY_COLOURS: Palette = {
  ...COLOURS,
  body: 0xfffdf6,
  groove: 0x7fa4ab,
  pale: 0xffffff,
  post: 0x3f5b63
};

/** Clear tones with dark outlines, as in a picture book. */
export const BOOK_COLOURS: Palette = {
  ...COLOURS,
  body: 0xfff6e2,
  groove: 0x86b9bd,
  pale: 0xffffff,
  post: 0x35525b,
  edge: 0x0a2a31,
  edgeOpacity: 0.75
};

/** Accents that go with a petrol table and orange buttons. */
export const TOY_ACCENTS: Partial<Record<Family, number>> = {
  start: 0xec5a24,
  finish: 0xf4b53a,
  mechanism: 0xf58a2c,
  switch: 0x2fa896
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
