import type { Family } from './geometry';

export const COLOURS = {
  felt: 0x1d3a2c,
  plate: 0x4f5b61,
  plateSlot: 0x5f6d74,
  ivory: 0xf3ede0,
  groove: 0x9a8f7c,
  stacker: 0xe4ebee,
  glass: 0xbfe2f1,
  rail: 0xa9bcc9,
  wall: 0x7d8f99,
  balcony: 0x8a969c,
  marble: 0xe8572a
};

export const FAMILY_COLOURS: Record<Family, number> = {
  start: 0xe8572a,
  finish: 0xf0b33c,
  track: 0xd9cfbd,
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
