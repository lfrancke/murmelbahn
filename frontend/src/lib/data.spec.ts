// Checks the files in `data`, which people edit by hand on github.com. Every
// problem is a sentence that says where it is and what is allowed.
import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { SET_GROUPS, SET_TAGS, videoHost } from './data-rules';

type Entry = Record<string, unknown>;

/** The entries of a file, or what keeps it from being read. */
function read(file: string): { entries: [string, Entry][]; problems: string[] } {
  const text = readFileSync(new URL(`../../data/${file}`, import.meta.url), 'utf8');
  let data: Record<string, Entry>;
  try {
    data = JSON.parse(text);
  } catch (e) {
    const why = (e as Error).message;
    return {
      entries: [],
      problems: [`${file} cannot be read, most likely a comma, quote or bracket is wrong: ${why}`]
    };
  }
  // A name given twice is no error in JSON, the first entry just disappears.
  const names = [...text.matchAll(/^ {0,2}"([^"]+)"\s*:/gm)].map((m) => m[1]);
  const twice = names.filter((name, i) => names.indexOf(name) !== i);
  return {
    entries: Object.entries(data),
    problems: twice.map((name) => `${file}: "${name}" is there twice. Put everything in one entry.`)
  };
}

const quoted = (values: readonly string[]) => values.map((v) => `"${v}"`).join(', ');
const isText = (v: unknown) => typeof v === 'string' && v.trim() !== '';
const isCode = (v: unknown) => typeof v === 'string' && /^[A-Z0-9]{8,12}$/.test(v);
const isWebAddress = (v: unknown) =>
  typeof v === 'string' && v.startsWith('https://') && URL.canParse(v);

function unknownFields(where: string, entry: Entry, known: string[]): string[] {
  return Object.keys(entry)
    .filter((field) => !known.includes(field))
    .map((field) => `${where}: there is no field "${field}". Allowed are ${quoted(known)}.`);
}

const FIELDS = 'group tags discontinued articles year shop pieces manual'.split(' ');

describe('data/sets.json', () => {
  const { entries, problems } = read('sets.json');

  it('can be read and has sound values', () => {
    const owner = new Map<string, string>();
    for (const [id, set] of entries) {
      const say = (text: string) => problems.push(`sets.json, ${id}: ${text}`);
      problems.push(...unknownFields(`sets.json, ${id}`, set, FIELDS));
      if (!SET_GROUPS.some((g) => g === set.group))
        say(`"group" has to be one of ${quoted(SET_GROUPS)}.`);
      if (!Array.isArray(set.tags) || set.tags.length === 0)
        say('"tags" has to be a list with at least one tag, like ["classic"].');
      else
        for (const tag of set.tags)
          if (!SET_TAGS.some((known) => known === tag))
            say(`there is no tag "${tag}". Allowed are ${quoted(SET_TAGS)}.`);
      if (set.discontinued !== undefined && typeof set.discontinued !== 'boolean')
        say('"discontinued" has to be true or false, without quotes.');
      if (set.articles !== undefined) {
        if (!Array.isArray(set.articles)) say('"articles" has to be a list, like ["22410"].');
        else
          for (const n of set.articles) {
            if (typeof n !== 'string' || !/^(\d{5}|\d{8})$/.test(n))
              say(`article number ${JSON.stringify(n)} has to be 5 or 8 digits in quotes.`);
            else if (owner.has(n)) say(`article number ${n} is already at ${owner.get(n)}.`);
            else owner.set(n, id);
          }
      }
      if (set.year !== undefined && !(Number.isInteger(set.year) && Number(set.year) >= 2017))
        say('"year" has to be a year from 2017 on, without quotes.');
      if (set.shop !== undefined && set.shop !== 'germany' && set.shop !== 'abroad')
        say('"shop" has to be "germany" or "abroad".');
      for (const field of ['pieces', 'manual'])
        if (set[field] !== undefined && !Number.isInteger(set[field]))
          say(`"${field}" has to be a number without quotes.`);
    }
    expect(problems).toEqual([]);
  });

  it('has an entry for every set and no others', () => {
    const dir = new URL('../../../data/sets/', import.meta.url);
    const ids = readdirSync(dir).map(
      (f) => (JSON.parse(readFileSync(new URL(f, dir), 'utf8')) as { id: string }).id
    );
    const listed = entries.map(([id]) => id);
    expect([
      ...ids.filter((id) => !listed.includes(id)).map((id) => `sets.json has no entry for ${id}.`),
      ...listed.filter((id) => !ids.includes(id)).map((id) => `There is no set with the id ${id}.`)
    ]).toEqual([]);
  });
});

describe('data/collections.json', () => {
  it('can be read and has sound values', () => {
    const { entries, problems } = read('collections.json');
    for (const [id, c] of entries) {
      const say = (text: string) => problems.push(`collections.json, ${id}: ${text}`);
      problems.push(...unknownFields(`collections.json, ${id}`, c, ['name', 'text', 'courses']));
      if (!/^[a-z0-9-]+$/.test(id))
        say('the id is part of the address: only small letters, digits and dashes.');
      for (const field of ['name', 'text']) {
        const words = (c[field] ?? {}) as Entry;
        if (!isText(words.en) || !isText(words.de))
          say(`"${field}" needs an English ("en") and a German ("de") text.`);
      }
      if (!Array.isArray(c.courses) || c.courses.length === 0) {
        say('"courses" has to be a list with at least one course code.');
        continue;
      }
      c.courses.forEach((code: unknown, i: number, all: unknown[]) => {
        if (!isCode(code)) say(`${JSON.stringify(code)} is not a course code in capital letters.`);
        else if (all.indexOf(code) !== i) say(`course ${code} is in the list twice.`);
      });
    }
    expect(problems).toEqual([]);
  });
});

describe('data/courses.json and data/people.json', () => {
  it('can be read and have sound values', () => {
    const people = read('people.json');
    const { entries, problems } = read('courses.json');
    problems.push(...people.problems);
    for (const [id, person] of people.entries) {
      problems.push(...unknownFields(`people.json, ${id}`, person, ['name', 'link']));
      if (!isText(person.name)) problems.push(`people.json, ${id}: "name" is missing.`);
      if (person.link !== undefined && !isWebAddress(person.link))
        problems.push(`people.json, ${id}: "link" has to start with https://.`);
    }
    const known = people.entries.map(([id]) => id);
    for (const [code, c] of entries) {
      const say = (text: string) => problems.push(`courses.json, ${code}: ${text}`);
      problems.push(...unknownFields(`courses.json, ${code}`, c, ['note', 'by', 'video']));
      if (!isCode(code)) say('this is not a course code in capital letters.');
      if (c.note !== undefined && !isText(c.note)) say('"note" has no text.');
      if (c.by !== undefined && !known.includes(String(c.by)))
        say(`people.json has nobody with the id "${c.by}".`);
      if (c.video !== undefined && !(typeof c.video === 'string' && videoHost(c.video)))
        say('"video" has to be an https:// address on YouTube, Facebook or Instagram.');
    }
    expect(problems).toEqual([]);
  });
});
