import { env } from '$env/dynamic/private';

/** Engine new courses use: 6 unless GENERATOR_ENGINE says 5, as in the backend. */
export function defaultEngine(): 5 | 6 {
  return ['5', 'v5'].includes((env.GENERATOR_ENGINE ?? '').toLowerCase()) ? 5 : 6;
}

/** GENERATOR_ENABLED=false hides the generator, for deploying the rest of the site first. */
export function generatorEnabled(): boolean {
  return !['0', 'false', 'off', 'no'].includes((env.GENERATOR_ENABLED ?? '').toLowerCase());
}
