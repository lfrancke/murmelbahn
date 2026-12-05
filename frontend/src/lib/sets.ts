/** Set families, in the order a builder looks for them. */
export const SET_CATEGORIES = [
  'Starter sets',
  'Extensions',
  'Action pieces',
  'Games',
  'GraviTrax GO',
  'Advent calendars'
] as const;

export type SetCategory = (typeof SET_CATEGORIES)[number];

/** Family of a set, from the prefix of its id (`starter_xxl`, `pro_action_helix`). */
export function setCategory(id: string): SetCategory {
  const base = id.replace(/^(pro|power)_/, '');
  if (base.startsWith('starter')) return 'Starter sets';
  if (base.startsWith('ext_')) return 'Extensions';
  if (base.startsWith('action_')) return 'Action pieces';
  if (base.startsWith('game_')) return 'Games';
  if (base.startsWith('go_')) return 'GraviTrax GO';
  if (base.startsWith('advent_')) return 'Advent calendars';
  return 'Extensions';
}

/** Groups items by set family, families in builder order, items by name. */
export function groupSets<T extends { id: string; name: string }>(
  sets: T[]
): { category: SetCategory; sets: T[] }[] {
  return SET_CATEGORIES.map((category) => ({
    category,
    sets: sets
      .filter((s) => setCategory(s.id) === category)
      .sort((a, b) => a.name.localeCompare(b.name))
  })).filter((g) => g.sets.length > 0);
}
