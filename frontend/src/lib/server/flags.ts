import { env } from '$env/dynamic/private';

/** GENERATOR_ENABLED=false hides the generator, for deploying the rest of the site first. */
export function generatorEnabled(): boolean {
  return !['0', 'false', 'off', 'no'].includes((env.GENERATOR_ENABLED ?? '').toLowerCase());
}
