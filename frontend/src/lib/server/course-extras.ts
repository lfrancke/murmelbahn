import COURSES from '../../../data/courses.json';
import PEOPLE from '../../../data/people.json';
import { videoHost } from '$lib/data-rules';

/** What people know about a course that is not in its code, from `data/courses.json`. */
export interface CourseEntry {
  note?: string;
  /** Id of somebody in `data/people.json`. */
  by?: string;
  /** Address of a video of the built course. */
  video?: string;
}

export interface Person {
  name: string;
  link?: string;
}

export function courseExtras(
  code: string,
  courses = COURSES as unknown as Record<string, CourseEntry>,
  people = PEOPLE as unknown as Record<string, Person>
) {
  const entry = Object.hasOwn(courses, code) ? courses[code] : {};
  const host = entry.video ? videoHost(entry.video) : null;
  return {
    note: entry.note ?? null,
    by: entry.by ? (people[entry.by] ?? null) : null,
    video: entry.video && host ? { url: entry.video, host } : null
  };
}
