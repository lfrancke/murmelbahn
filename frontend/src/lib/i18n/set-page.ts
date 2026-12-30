import { fitting } from '$lib/seo';
import type { Lang } from './lang';

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

const en = {
  notFound: 'We do not know this set.',
  pageTitle: (name: string) =>
    fitting(
      `GraviTrax ${name}: all pieces and what you can build with it`,
      `GraviTrax ${name}: all pieces and what you can build`,
      `GraviTrax ${name}: pieces and courses`
    ),
  description: (name: string, pieces: number) =>
    `${name}: all ${pieces} pieces with pictures, and which saved GraviTrax courses you can build with it.`,
  facts: 'About the set',
  otherName: 'German name',
  articles: (n: number): string => (n === 1 ? 'Article number' : 'Article numbers'),
  year: 'Year',
  count: 'Pieces',
  official: (n: number) => `Ravensburger says ${n}`,
  shop: 'Shops in December 2026',
  shops: {
    germany: 'In Ravensburger’s German shop',
    abroad: 'Only in Ravensburger’s shops outside Germany'
  },
  manual: 'Manual',
  manualLink: 'PDF at Ravensburger',
  own: 'I own this',
  ownStored: 'Your boxes stay in this browser.',
  allBoxes: 'All your boxes',
  contents: 'In the box',
  special: 'Special about it',
  all: 'All pieces',
  specialPiece: (others: number) =>
    others === 0 ? 'Only in this set' : `Also in ${plural(others, 'other set', 'other sets')}`,
  used: (n: number) =>
    n === 0 ? 'In no saved course yet' : `In ${plural(n, 'course', 'courses')}`,
  moreSpecial: (n: number) => `And ${n} more that come in few other sets.`,
  have: (n: number) => `${n} in other boxes`,
  haveAll: (kinds: number, all: number) =>
    `Your other boxes have ${kinds} of its ${all} kinds of pieces.`,
  build: 'What you can build with it',
  alone: (n: number, all: number) =>
    n === 0
      ? 'It is not enough for a saved course by itself.'
      : `By itself it is enough for ${n} of the ${all} saved courses.`,
  starter: (gained: number, before: number, name: string) =>
    gained === 0
      ? `Together with one ${name} it adds no saved course.`
      : `Together with one ${name} you can build ${before + gained} instead of ${before}.`,
  mineAdds: (n: number) =>
    n === 0
      ? 'With your boxes it would add no saved course.'
      : `With your boxes you could build ${plural(n, 'more course', 'more courses')}.`,
  mineNeeds: (n: number) =>
    n === 0
      ? 'Your other boxes can already build every course you can build with it.'
      : `${plural(n, 'course', 'courses')} you can build ${n === 1 ? 'needs' : 'need'} this set.`,
  unavailable: 'The course list is not available right now.',
  arrival: ['', 'Some marbles reach the finish', 'All marbles reach the finish'],
  generate: 'Generate a course with it',
  compare: 'Compare with another set',
  edition: (name: string) => `Compare with ${name}`,
  about: 'Details and courses',
  back: 'Sets'
};

type Texts = typeof en;

const de: Texts = {
  notFound: 'Dieses Set kennen wir nicht.',
  pageTitle: (name) =>
    fitting(
      `GraviTrax ${name}: alle Teile und was du damit bauen kannst`,
      `GraviTrax ${name}: alle Teile und passende Bahnen`,
      `GraviTrax ${name}: Teile und Bahnen`
    ),
  description: (name, pieces) =>
    `${name}: alle ${pieces} Teile mit Bild und welche gespeicherten GraviTrax-Bahnen du damit bauen kannst.`,
  facts: 'Über das Set',
  otherName: 'Englischer Name',
  articles: (n) => (n === 1 ? 'Artikelnummer' : 'Artikelnummern'),
  year: 'Jahr',
  count: 'Teile',
  official: (n) => `Ravensburger nennt ${n}`,
  shop: 'Shops im Dezember 2026',
  shops: {
    germany: 'Im deutschen Shop von Ravensburger',
    abroad: 'Nur in Shops von Ravensburger im Ausland'
  },
  manual: 'Anleitung',
  manualLink: 'PDF bei Ravensburger',
  own: 'Habe ich',
  ownStored: 'Deine Kästen bleiben in diesem Browser.',
  allBoxes: 'Alle deine Kästen',
  contents: 'Im Kasten',
  special: 'Das Besondere',
  all: 'Alle Teile',
  specialPiece: (others) =>
    others === 0 ? 'Nur in diesem Set' : `Auch in ${plural(others, 'anderen Set', 'anderen Sets')}`,
  used: (n) => (n === 0 ? 'Noch in keiner Bahn' : `In ${plural(n, 'Bahn', 'Bahnen')}`),
  moreSpecial: (n) =>
    n === 1
      ? 'Und noch eins, das in wenigen anderen Sets steckt.'
      : `Und ${n} weitere, die in wenigen anderen Sets stecken.`,
  have: (n) => `${n} in anderen Kästen`,
  haveAll: (kinds, all) => `In deinen anderen Kästen stecken ${kinds} der ${all} Bauteilarten.`,
  build: 'Was du damit bauen kannst',
  alone: (n, all) =>
    n === 0
      ? 'Allein reicht es für keine gespeicherte Bahn.'
      : `Allein reicht es für ${n} der ${all} gespeicherten Bahnen.`,
  starter: (gained, before, name) =>
    gained === 0
      ? `Zusammen mit einem ${name} kommt keine gespeicherte Bahn dazu.`
      : `Zusammen mit einem ${name} kannst du ${before + gained} statt ${before} bauen.`,
  mineAdds: (n) =>
    n === 0
      ? 'Mit deinen Kästen käme keine gespeicherte Bahn dazu.'
      : `Mit deinen Kästen könntest du ${plural(n, 'Bahn', 'Bahnen')} mehr bauen.`,
  mineNeeds: (n) =>
    n === 0
      ? 'Alles, was du damit bauen kannst, geht auch mit deinen anderen Kästen.'
      : `Für ${plural(n, 'deiner baubaren Bahnen', 'deiner baubaren Bahnen')} brauchst du dieses Set.`,
  unavailable: 'Die Liste der Bahnen ist gerade nicht verfügbar.',
  arrival: ['', 'Einige Kugeln kommen ins Ziel', 'Alle Kugeln kommen ins Ziel'],
  generate: 'Eine Bahn damit erzeugen',
  compare: 'Mit einem anderen Set vergleichen',
  edition: (name) => `Mit ${name} vergleichen`,
  about: 'Details und Bahnen',
  back: 'Sets'
};

export const setTexts = (lang: Lang): Texts => (lang === 'de' ? de : en);
