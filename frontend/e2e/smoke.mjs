// Browser smoke tests for the main pages. Renders pages with the built
// SvelteKit server against fixture API answers, opens them in Chrome and
// asserts on what a visitor sees. Run `npm run build` first, then `npm run e2e`.
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import puppeteer from 'puppeteer-core';

const FE = join(dirname(fileURLToPath(import.meta.url)), '..');
const FIXTURES = join(FE, 'e2e', 'fixtures');
const CLIENT = join(FE, 'build', 'client');
const CHROME = process.env.CHROME_PATH ?? '/opt/google/chrome/chrome';

const fixture = (name) => readFileSync(join(FIXTURES, name), 'utf8');
const sets = Object.fromEntries(
  readdirSync(join(FE, '..', 'data', 'sets'))
    .filter((f) => f.endsWith('.json'))
    .map((f) => {
      const set = JSON.parse(readFileSync(join(FE, '..', 'data', 'sets', f), 'utf8'));
      return [set.id, set];
    })
);
const scenes = { TESTFINISH: fixture('finish.scene.json'), TESTLOSTMB: fixture('lost.scene.json') };

// The same course with a second floor over the first, to be cut between them.
const twoFloors = JSON.parse(scenes.TESTFINISH);
twoFloors.scene.tiles.push(
  ...twoFloors.scene.tiles.map((t) => ({ ...t, level: t.level + 20, stackers: 0 }))
);
scenes.TESTLEVELS = JSON.stringify({ ...twoFloors, code: 'TESTLEVELS' });

// Two curves side by side on one double balcony.
const balcony = JSON.parse(scenes.TESTFINISH);
const [anyTile] = balcony.scene.tiles;
const onTower = (kind, cell, level, more) => ({
  ...anyTile,
  kind,
  cell,
  level,
  stackers: 0,
  retainer: null,
  holder: null,
  ...more
});
balcony.scene.tiles.push(
  onTower('StackerTowerClosed', [0, 0], 0, { retainer: 902 }),
  onTower('DoubleBalcony', [0, 0], 14, { holder: 902, retainer: 903 }),
  onTower('Curve', [0, 0], 15, { holder: 903 }),
  onTower('Curve', [0, -1], 15, { holder: 903 })
);
scenes.TESTBALCONY = JSON.stringify({ ...balcony, code: 'TESTBALCONY' });

// The first courses of a real collection, drawn as the test course.
const collections = JSON.parse(readFileSync(join(FE, 'data', 'collections.json'), 'utf8'));
const [collectionId, collection] = Object.entries(collections)[0];
for (const code of collection.courses.slice(0, 2))
  scenes[code] = JSON.stringify({ ...JSON.parse(scenes.TESTFINISH), code });

/** The backend's answer for an API path, or null for 404. */
function apiAnswer(path) {
  const course = path.match(/^\/api\/course\/([^/]+)\/(\w+)/);
  if (course) {
    const [, code, what] = course;
    if (!scenes[code]) return null;
    if (what === 'scene') return scenes[code];
    if (what === 'bom') return fixture('course.bom.json');
    if (what === 'dump') {
      const title = JSON.parse(scenes[code]).title;
      return JSON.stringify({
        header: { version: 'SkyTrax' },
        course: { meta_data: { title, creation_timestamp: 0 } }
      });
    }
    return null;
  }
  if (path === '/api/piece/Cascade/demo') return fixture('scoop.demo.json');
  if (path.startsWith('/api/courses/index'))
    return smallCourse ? withSmallCourse() : fixture('index.json');
  if (path.startsWith('/api/set/list')) return JSON.stringify(sets);
  if (path.startsWith('/api/generate/placeable')) return fixture('placeable.json');
  if (path === '/api/generate/fit') {
    const original = JSON.parse(scenes.TESTFINISH);
    const at = original.scene.tiles.findIndex((x) => x.kind === 'Curve');
    const tiles = original.scene.tiles.map((x, i) => (i === at ? { ...x, kind: 'Cross' } : x));
    return JSON.stringify({
      ...original,
      scene: { ...original.scene, tiles },
      status: 'ready',
      swaps: [{ from: 'Curve', to: 'Cross', counts: [1, 1], tile: at }],
      parts: { CurveTunnel: 1 }
    });
  }
  if (path.startsWith('/api/generate')) return fixture('generate.json');
  return null;
}

/** Whether the course list has one more course, which a Starter-Set can build. */
let smallCourse = false;
function withSmallCourse() {
  const index = JSON.parse(fixture('index.json'));
  const small = { code: 'TESTSMALL1', title: 'Small', pieces: 45, parts: { Curve: 4, Starter: 1 } };
  return JSON.stringify({
    ...index,
    courses: [...index.courses, { ...index.courses[0], ...small }]
  });
}

// Server-side rendering: the built server fetches the backend through
// INTERNAL_API, answered here from the fixtures.
process.env.INTERNAL_API = 'http://backend.test';
process.env.FEATURED_COURSE = 'TESTFINISH';
const realFetch = globalThis.fetch;
globalThis.fetch = async (input, init) => {
  const url = typeof input === 'string' ? input : input.url;
  if (!url.startsWith('http://backend.test')) return realFetch(input, init);
  const body = apiAnswer(new URL(url).pathname);
  return body === null
    ? new Response('not found', { status: 404 })
    : new Response(body, { headers: { 'content-type': 'application/json' } });
};

// adapter-node bundles build/server into hashed chunks, so load SvelteKit's own server output.
const { Server } = await import(join(FE, '.svelte-kit', 'output', 'server', 'index.js'));
const { manifest } = await import(join(FE, '.svelte-kit', 'output', 'server', 'manifest.js'));
const server = new Server(manifest);
await server.init({ env: process.env });

const rendered = [];

/** The server's answer for a route. */
const respond = (route, headers = {}) =>
  server.respond(new Request(`http://localhost${route}`, { headers }), {
    getClientAddress: () => '127.0.0.1'
  });

/** Renders a route to a file whose relative asset paths resolve under build/client. */
async function render(route, name, headers = {}, status = 200) {
  const res = await respond(route, headers);
  if (res.status !== status) throw new Error(`${route} rendered with status ${res.status}`);
  const depth = route.split('?')[0].split('/').filter(Boolean).length;
  // The page asks for assets relative to its own path, so it is placed at the
  // same depth below build/client.
  const dir =
    depth <= 1
      ? CLIENT
      : join(CLIENT, ...route.split('?')[0].split('/').filter(Boolean).slice(0, -1));
  mkdirSync(dir, { recursive: true });
  const file = join(dir, `e2e-${name}.html`);
  writeFileSync(file, await res.text());
  rendered.push(file);
  return file;
}

const browser = await puppeteer.launch({
  executablePath: CHROME,
  headless: true,
  pipe: true,
  args: [
    '--no-sandbox',
    '--ozone-platform=headless',
    '--use-angle=swiftshader',
    '--use-gl=angle',
    '--enable-unsafe-swiftshader',
    '--allow-file-access-from-files'
  ]
});

const failures = [];
let passed = 0;
function check(name, ok, detail = '') {
  if (ok) {
    passed += 1;
    console.log(`  ok    ${name}`);
  } else {
    failures.push(`${name}${detail ? `: ${detail}` : ''}`);
    console.log(`  FAIL  ${name}${detail ? `: ${detail}` : ''}`);
  }
}

const INVENTORY = JSON.stringify({ version: 1, sets: { starter_xxl: 2 }, corrections: {} });

/** Opens a rendered page in Chrome with client-side API calls answered from the fixtures. */
async function open(file, { width = 1440, height = 900, inventory = false, query = '' } = {}) {
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text());
  });
  await page.setRequestInterception(true);
  page.on('request', (req) => {
    const url = new URL(req.url());
    // Course previews are drawn by the backend, so any picture stands in for them.
    const name =
      url.pathname.match(/^\/pieces\/((?:small\/)?\w+)\.webp$/)?.[1] ??
      (/^\/course\/\w+\/preview\.jpg$/.test(url.pathname) ? 'Curve' : null);
    if (url.protocol === 'file:' && name) {
      const body = readFileSync(join(FE, 'static', 'pieces', `${name}.webp`));
      req.respond({ status: 200, contentType: 'image/webp', body });
      return;
    }
    if (url.protocol === 'file:' && url.pathname.startsWith('/api/')) {
      const body = apiAnswer(url.pathname);
      req.respond(
        body === null
          ? { status: 404, body: 'not found' }
          : { status: 200, contentType: 'application/json', body }
      );
    } else {
      req.continue();
    }
  });
  if (inventory) {
    await page.evaluateOnNewDocument(
      (inv) => localStorage.setItem('murmelbahn.inventory', inv),
      inventory === true ? INVENTORY : inventory
    );
  }
  await page.setViewport({ width, height });
  await page.goto(`file://${file}${query}`, { waitUntil: 'load' });
  await new Promise((r) => setTimeout(r, 1500));
  return { page, errors };
}

/** Whether the element's pixels on screen show more than a flat colour. */
async function drawn(page, selector) {
  const el = await page.$(selector);
  if (!el) return false;
  const shot = await el.screenshot({ encoding: 'base64' });
  return page.evaluate(async (data) => {
    const img = new Image();
    img.src = `data:image/png;base64,${data}`;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = img.width;
    c.height = img.height;
    const ctx = c.getContext('2d');
    ctx.drawImage(img, 0, 0);
    const px = ctx.getImageData(0, 0, c.width, c.height).data;
    const colours = new Set();
    for (let i = 0; i < px.length; i += 4 * 97)
      colours.add(`${px[i] >> 3},${px[i + 1] >> 3},${px[i + 2] >> 3}`);
    return colours.size > 20;
  }, shot);
}

const overflow = (page) =>
  page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
const text = (page, selector) =>
  page.evaluate(
    (s) => document.querySelector(s)?.textContent?.replace(/\s+/g, ' ').trim() ?? '',
    selector
  );

async function bothWidths(name, file, options, checks) {
  for (const width of [1440, 390]) {
    const { page, errors } = await open(file, {
      ...options,
      width,
      height: width > 600 ? 900 : 844
    });
    await checks(page, width);
    check(`${name} @${width}: no horizontal scroll`, (await overflow(page)) <= 0);
    check(
      `${name} @${width}: no console errors`,
      errors.length === 0,
      errors.slice(0, 3).join(' | ')
    );
    await page.close();
  }
}

const shows = (page, selector) =>
  page.$eval(selector, (e) => e.checkVisibility({ contentVisibilityAuto: true }));

console.log('home');
smallCourse = true;
const homeFile = await render('/', 'home');
smallCourse = false;
await bothWidths('home', homeFile, {}, async (page, width) => {
  const suggested = await page.$$eval('.good li a', (els) =>
    els.map((e) => e.getAttribute('href'))
  );
  check(
    'home: suggests only what one Starter-Set can build',
    suggested.length === 1 && suggested[0].endsWith('/course/TESTSMALL1'),
    suggested.join(' ')
  );
  check('home: leads to courses', (await page.$('.count a')) !== null);
  check('home: leads to the boxes', (await page.$('a.boxes')) !== null);
  if (width === 1440) check('home: hero model is drawn', await drawn(page, '.home-hero canvas'));
});

console.log('course with missing pieces');
await bothWidths(
  'missing pieces',
  await render('/course/TESTFINISH', 'missing'),
  {
    inventory: JSON.stringify({
      version: 1,
      sets: { starter_xxl: 1, ext_tunnel: 1 },
      corrections: { Cannon: -1 }
    })
  },
  async (page) => {
    const said = await text(page, '.can');
    check('missing pieces: says what is missing', /you are \d+ pieces? short/.test(said), said);
    check('missing pieces: says how many boxes', /more set|sets would be enough/.test(said), said);
    const boxes = await page.$$eval('.can .boxes a', (els) =>
      els.map((e) => e.getAttribute('href').split('/').pop())
    );
    const cannon = boxes.some((id) => sets[id]?.content.Cannon);
    check('missing pieces: the boxes have the missing piece', boxes.length > 0 && cannon, said);
    const parts = await text(page, '#parts');
    await page.click('.fit button');
    await page.waitForSelector('.own');
    const swaps = await text(page, '.fit');
    check('missing pieces: names the swap', /1× Curve.*1× Cross.*step \d/s.test(swaps), swaps);
    check('missing pieces: lists the new parts', (await text(page, '#parts')) !== parts);
    await page.click('.fit button');
    check('missing pieces: goes back', !(await page.$('.own')));
    check('missing pieces: lists the old parts', (await text(page, '#parts')) === parts);
  }
);

console.log('course with many missing pieces');
{
  const file = await render('/course/TESTFINISH', 'many-missing');
  const inventory = JSON.stringify({ version: 1, sets: { ext_tunnel: 1 }, corrections: {} });
  const { page } = await open(file, { inventory });
  const said = await text(page, '.can');
  check('many missing: says how many', Number(said.match(/you are (\d+)/)?.[1]) > 6, said);
  check('many missing: offers no swaps', (await page.$('.fit')) === null);
  await page.close();
}

console.log('all steps as a list');
{
  const { page } = await open(await render('/course/TESTFINISH', 'steps-list'));
  const items = () => page.$$eval('ol.all > li', (els) => els.length);
  await page.$eval('.show-all', (e) => e.click());
  await new Promise((r) => setTimeout(r, 200));
  check('steps: the list opens', (await items()) > 1);
  await page.$eval('.show-all', (e) => e.click());
  await new Promise((r) => setTimeout(r, 200));
  check('steps: the list closes again', (await items()) === 0);
  await page.$eval('.take summary', (e) => e.click());
  await new Promise((r) => setTimeout(r, 600));
  const parts = await page.$$eval('.take .parts li', (els) =>
    els.map((e) => ({
      picture: (e.querySelector('img')?.naturalWidth ?? 0) > 0,
      link: e.querySelector('a[target=_blank]')?.getAttribute('href') ?? ''
    }))
  );
  check(
    'steps: every part has a picture and a page',
    parts.length > 0 && parts.every((p) => p.picture && p.link.startsWith('/pieces/')),
    JSON.stringify(parts)
  );
  const hidden = await page.$$eval(
    'figure.plan svg',
    (plans) =>
      plans.filter((svg) => {
        const parts = [...svg.children];
        const label = parts.findIndex((e) => e.matches('text'));
        return parts.findLastIndex((e) => e.matches('polyline')) > label && label >= 0;
      }).length
  );
  check('plan: no marble route covers a label', hidden === 0, String(hidden));
  await page.close();
}

console.log('course list with few boxes');
await bothWidths(
  'course list',
  await render('/courses', 'courses-few'),
  { inventory: JSON.stringify({ version: 1, sets: { ext_tunnel: 1 }, corrections: {} }) },
  async (page) => {
    const cards = await page.$$eval('.cards .card', (els) =>
      els.map((e) => /\d+ pieces? short|Buildable/i.test(e.textContent))
    );
    check(
      'course list: every course says what the boxes lack',
      cards.length > 0 && cards.every(Boolean),
      JSON.stringify(cards)
    );
  }
);

console.log('course where the marble finishes');
await bothWidths(
  'course finish',
  await render('/course/TESTFINISH', 'finish'),
  {},
  async (page, width) => {
    if (width !== 1440) return;
    const status = await text(page, '.route-status');
    check(
      'course finish: status line',
      /reach(es)? the finish in our simulation/.test(status),
      status
    );
    const open = () => page.$eval('.marbles', (e) => e.open);
    check('course finish: marble list is closed', !(await open()));
    await page.waitForSelector('.marbles button:not(:disabled)');
    await page.focus('.marbles > summary');
    await page.keyboard.press('Enter');
    check('course finish: marble list opens by keyboard', await open());
    await page.click('.marbles li button');
    const pressed = await page.$eval('.marbles li button', (e) => e.getAttribute('aria-pressed'));
    check('course finish: a marble shows its path', pressed === 'true', pressed);
    check('course finish: model is drawn', await drawn(page, '.course-view canvas'));
  }
);

console.log('course where a marble is lost');
await bothWidths(
  'course lost',
  await render('/course/TESTLOSTMB', 'lost'),
  {},
  async (page, width) => {
    if (width !== 1440) return;
    const marbles = await text(page, '.marbles');
    check(
      'course lost: lost wording',
      /our simulation loses this marble/i.test(marbles),
      marbles.slice(0, 160)
    );
  }
);

console.log('German');
{
  const de = { cookie: 'lang=de' };
  await bothWidths('home de', await render('/de', 'home-de', de), {}, async (page, width) => {
    if (width !== 1440) return;
    const lang = await page.evaluate(() => document.documentElement.lang);
    check('home de: html lang is de', lang === 'de', lang);
    const h1 = await text(page, 'h1');
    check('home de: German headline', /Was kannst du mit deinem GraviTrax bauen/.test(h1), h1);
    const nav = await text(page, 'header nav');
    check(
      'home de: German navigation',
      /Bauen.*Bahnen.*Sets.*Bauteile/.test(nav),
      nav.slice(0, 120)
    );
  });
  await bothWidths(
    'course de',
    await render('/de/course/TESTFINISH', 'finish-de', de),
    {},
    async (page, width) => {
      if (width !== 1440) return;
      const status = await text(page, '.route-status');
      check('course de: German status line', /In unserer Simulation/.test(status), status);
      const steps = await text(page, '#build');
      check('course de: German build steps', /Schritt 1 von/.test(steps), steps.slice(0, 120));
    }
  );
}

console.log('a course with a double balcony');
for (const [name, path] of [
  ['course', '/course/TESTBALCONY'],
  ['print', '/course/TESTBALCONY/print']
]) {
  const { page, errors } = await open(await render(path, `balcony-${name}`));
  check(`balcony: ${name} page renders`, !!(await page.$('svg polygon')));
  if (name === 'course') {
    const drawn = await page.$$eval('.plan title', (all) =>
      all.some((e) => e.textContent === 'Double Balcony')
    );
    check('balcony: the top view shows it', drawn);
  }
  check(`balcony: no console errors on the ${name} page`, errors.length === 0, errors.join(' | '));
  await page.close();
}

console.log('cutting and following');
{
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const file = await render('/course/TESTLEVELS', 'levels');
  const { page, errors } = await open(file);
  const slider = '.course-view .slice input';
  await page.waitForSelector(slider);
  await page.waitForSelector('.course-view canvas[data-models="loaded"]');
  await page.$eval('.play', (e) => e.click());
  const canvas = await page.$('.course-view canvas');
  const shot = async () => {
    await wait(1200);
    return canvas.screenshot({ encoding: 'base64' });
  };
  const state = () =>
    page.$eval(slider, (e) => ({
      value: Number(e.value),
      max: Number(e.max),
      text: e.getAttribute('aria-valuetext'),
      name: e.getAttribute('aria-label')
    }));
  // A busy machine draws late, so compare pictures only once they hold still.
  let whole = await shot();
  for (let i = 0, last = ''; i < 5 && whole !== last; i += 1) {
    last = whole;
    whole = await shot();
  }
  const start = await state();
  check(
    'cut: starts with everything shown',
    start.value === start.max && start.max > 1 && !(await page.$('.course-view .note')),
    JSON.stringify(start)
  );
  await page.focus(slider);
  await page.keyboard.press('ArrowDown');
  const lower = await state();
  check(
    'cut: arrow key takes a level off',
    lower.value === start.max - 1 && lower.text === `Level ${lower.value} of ${start.max}`,
    JSON.stringify(lower)
  );
  check('cut: slider has a name', !!lower.name);
  await page.keyboard.press('Home');
  check('cut: pieces go away', (await shot()) !== whole);
  await page.keyboard.press('End');
  await page.evaluate(() => document.activeElement.blur());
  let back = await shot();
  for (let i = 0; i < 5 && back !== whole; i += 1) back = await shot();
  check('cut: all come back', back === whole);

  const rail = await (await page.$(slider)).boundingBox();
  await page.mouse.move(rail.x + rail.width / 2, rail.y + 22);
  await page.mouse.down();
  await page.mouse.move(rail.x + rail.width / 2, rail.y + rail.height - 22, { steps: 6 });
  await page.mouse.up();
  check('cut: dragging down leaves the lowest level', (await state()).value === 1);

  const pressed = () =>
    page.$eval('.marbles li button', (e) => e.getAttribute('aria-pressed') === 'true');
  const note = () => text(page, '.course-view .following');
  await page.$eval('.marbles li button', (e) => e.click());
  await wait(300);
  check(
    'follow: a marble from the list',
    (await note()) === 'Following marble 1' && (await state()).value === start.max,
    await note()
  );
  await page.click('.course-view .following');
  await wait(300);
  check('follow: one tap ends it', (await note()) === '' && !(await pressed()));
  await page.$eval('.marbles li button', (e) => e.click());
  await page.focus(slider);
  await page.keyboard.press('ArrowDown');
  await wait(300);
  check('follow: the slider ends it', (await note()) === '' && (await state()).value < start.max);
  check('cut: no console errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  await page.close();

  const flat = await open(await render('/course/TESTFINISH', 'flat'));
  await flat.page.waitForSelector('.course-view canvas');
  check('cut: no slider without levels', !(await flat.page.$('.course-view .slice')));
  await flat.page.close();

  const phone = await open(file, { width: 390, height: 844 });
  const touch = await phone.page.$eval(slider, (e) => {
    e.scrollIntoView({ block: 'center' });
    const r = e.getBoundingClientRect();
    return { width: r.width, right: innerWidth - r.right, action: getComputedStyle(e).touchAction };
  });
  check(
    'cut @390: thumb-sized and apart from page scrolling',
    touch.width >= 44 && touch.right >= 0 && touch.action === 'none',
    JSON.stringify(touch)
  );
  await phone.page.close();
}

console.log('build steps');
{
  const file = await render('/course/TESTFINISH', 'steps');
  const { page, errors } = await open(file, { width: 1180, height: 844 });
  await page.evaluate(() => document.getElementById('build')?.scrollIntoView());
  await new Promise((r) => setTimeout(r, 2500));
  check('build steps: step 1 model is drawn', await drawn(page, '.build .stage canvas'));
  const before = await text(page, '.build .count');
  await page.click('.build .nav .next');
  await new Promise((r) => setTimeout(r, 500));
  const after = await text(page, '.build .count');
  check(
    'build steps: next changes the step',
    before !== after && /Step 2 of/.test(after),
    `${before} -> ${after}`
  );
  await page.click('.build .full');
  await new Promise((r) => setTimeout(r, 1500));
  const where = await text(page, '.mode .where');
  check('build steps: full screen opens the same step', where.startsWith('2 /'), where);
  await page.click('.mode .go.next');
  await page.keyboard.press('Escape');
  await new Promise((r) => setTimeout(r, 800));
  const back = await text(page, '.build .count');
  check('build steps: go on where the full screen stopped', /Step 3 of/.test(back), back);
  await page.evaluate(() => localStorage.clear());
  check('build steps: no console errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  await page.close();
}

console.log('build mode');
{
  const file = await render('/course/TESTFINISH', 'mode');
  const { page, errors } = await open(file, { width: 390, height: 844 });
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const isOpen = () => page.evaluate(() => !!document.querySelector('dialog.mode')?.open);
  const click = async (selector, ms = 400) => {
    await page.$eval(selector, (e) => e.click());
    await wait(ms);
  };
  const loaded = new Set();
  const atOpening = (r) => loaded.add(r.url());
  page.on('request', atOpening);
  await click('.launch', 2000);
  page.off('request', atOpening);
  check('build mode: opens over the page', await isOpen());
  check(
    'build mode: covers the tab bar',
    await page.evaluate(() => {
      const at = document.elementFromPoint(innerWidth / 2, innerHeight - 5);
      return !!at?.closest('dialog.mode');
    })
  );
  check(
    'build mode: is the only 3D view',
    (await page.evaluate(() => document.querySelectorAll('canvas').length)) === 1
  );
  check('build mode: model is drawn', await drawn(page, '.mode canvas'));
  // Pictures under file:// are asked for again although the browser has them.
  const requests = [];
  page.on('request', (r) => {
    if (!loaded.has(r.url())) requests.push(r.url());
  });
  await click('.mode .go.next');
  await click('.mode .go.next');
  const where = await text(page, '.mode .where');
  check('build mode: next goes to step 2', where.startsWith('2 /'), where);
  check(
    'build mode: list and buttons fit one screen',
    await page.evaluate(() => {
      const b = document.querySelector('.mode .go.next').getBoundingClientRect();
      const r = document.querySelector('.mode .rows li').getBoundingClientRect();
      return r.top > 0 && r.bottom < b.top && b.bottom <= innerHeight;
    })
  );
  const before = await text(page, '.mode .how-far span');
  await click('.mode .rows input');
  const after = await text(page, '.mode .how-far span');
  check('build mode: ticking counts', before !== after, `${before} -> ${after}`);
  await page.keyboard.press('ArrowRight');
  await wait(300);
  const third = await text(page, '.mode .where');
  check('build mode: arrow key goes on', third.startsWith('3 /'), third);
  check('build mode: nothing is fetched while building', requests.length === 0, requests[0]);

  await page.goBack().catch(() => {});
  await wait(800);
  check('build mode: Back closes it', !(await isOpen()));
  const launch = await text(page, '.launch');
  check('build mode: offers to continue', /step 3/.test(launch), launch);
  check('build mode: the page view returns', (await page.$('.course-view canvas')) !== null);

  await click('.launch', 1500);
  await page.reload({ waitUntil: 'load' });
  await wait(2000);
  const resumed = await text(page, '.mode .where');
  check('build mode: a reload resumes', (await isOpen()) && resumed === third, resumed);
  const ticked = await page.evaluate(async () => {
    document.querySelector('.mode .go').click();
    await new Promise((r) => setTimeout(r, 300));
    return document.querySelector('.mode .rows input').checked;
  });
  check('build mode: ticks survive', ticked);
  await page.keyboard.press('Escape');
  await wait(600);
  check('build mode: Esc closes it', !(await isOpen()));
  await page.evaluate(() => document.getElementById('build').scrollIntoView());
  const [top, card] = [await text(page, '.launch'), await text(page, '.start .pill')];
  check('build mode @390: both buttons say the same', top === card, `${top} / ${card}`);
  check('build mode @390: the steps are on the full screen only', !(await shows(page, '.build')));
  await page.click('.start .pill');
  await wait(1500);
  const shares = await page.evaluate(() => {
    const height = (s) => document.querySelector(`.mode ${s}`).getBoundingClientRect().height;
    return { stage: height('.stage') / innerHeight, work: height('.work') / innerHeight };
  });
  check('build mode: opens from the steps', await isOpen());
  check(
    'build mode @390: the picture gets most of the screen',
    shares.stage > 0.45 && shares.work <= 0.32,
    JSON.stringify(shares)
  );
  check(
    'build mode: rows have pictures',
    await page.$$eval('.mode .rows li', (els) => els.some((e) => e.querySelector('img')))
  );
  check(
    'build mode: rows lead to the piece in a new tab',
    await page.$$eval('.mode .rows .about', (els) =>
      els.some((e) => e.target === '_blank' && e.getAttribute('href').startsWith('/pieces/'))
    )
  );
  while (await page.$('.mode .where')) await click('.mode footer .go', 60);
  await click('.mode .go.next', 60);
  while (await page.$('.mode .where')) {
    await page.$$eval('.mode .rows input:not(:checked)', (els) => els.forEach((e) => e.click()));
    await click('.mode .go.next', 60);
  }
  const last = await text(page, '.mode .work');
  check('build mode: ends with everything in place', /Everything in place/.test(last), last);
  const confetti = async () => (await page.$('.confetti')) !== null;
  const rained = await confetti();
  await wait(3200);
  check('build mode: confetti falls once', rained && !(await confetti()));
  const onward = await text(page, '.mode .go.ready');
  check('build mode: leads on to the next course', /next course/.test(onward), onward);
  await page.keyboard.press('Escape');
  await wait(600);
  const again = await text(page, '.launch');
  check('build mode: a finished build starts over', /Build now/.test(again), again);
  check('build mode: no console errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  await page.close();
}

console.log('folded sections on phones');
{
  const file = await render('/course/TESTFINISH', 'folds');
  const { page } = await open(file, { width: 390, height: 844 });
  check('folds: parts are folded', !(await shows(page, '#parts li')));
  const heading = await text(page, '#parts h2');
  check('folds: the heading says how many', /\d+ pieces/.test(heading), heading);
  await page.click('.actions a[href="#parts"]');
  await new Promise((r) => setTimeout(r, 300));
  check('folds: the link to the parts opens them', await shows(page, '#parts li'));
  await page.close();
  const wide = await open(file);
  check('folds: open on wide screens', await shows(wide.page, '#parts li'));
  check(
    'folds: nothing to press on wide screens',
    (await wide.page.$('#parts h2 button')) === null
  );
  await wide.page.close();
}

console.log('resources of the 3D views');
{
  const file = await render('/course/TESTFINISH', 'views');
  const page = await browser.newPage();
  // Weak references, so the test itself keeps nothing alive.
  await page.evaluateOnNewDocument(() => {
    const seen = [];
    const original = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
      const context = original.call(this, kind, ...rest);
      if (kind.startsWith('webgl') && context) seen.push(new WeakRef(context));
      return context;
    };
    window.liveContexts = () =>
      new Set(seen.map((r) => r.deref()).filter((c) => c && !c.isContextLost())).size;
    window.framesIn = (ms) =>
      new Promise((done) => {
        let frames = 0;
        const ask = window.requestAnimationFrame;
        window.requestAnimationFrame = (f) => ((frames += 1), ask.call(window, f));
        setTimeout(() => ((window.requestAnimationFrame = ask), done(frames)), ms);
      });
  });
  await page.setViewport({ width: 1440, height: 900 });
  await page.goto(`file://${file}`, { waitUntil: 'load' });
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  await wait(1500);
  const shown = await page.evaluate(() => window.framesIn(1000));
  check('3D view: draws while the marble rolls', shown > 0, `${shown} frames`);
  await page.evaluate(() => {
    document.querySelector('.course-view').style.marginBottom = '4000px';
    window.scrollTo(0, document.querySelector('.course-view').offsetTop + 2500);
  });
  // On a busy machine the last frame can come late, so give the view a few seconds to go quiet.
  let hidden = 1;
  for (let i = 0; i < 5 && hidden > 0; i += 1) {
    hidden = await page.evaluate(() => window.framesIn(1000));
  }
  check('3D view: rests out of sight', hidden === 0, `${hidden} frames`);
  await page.evaluate(() => window.scrollTo(0, 0));
  await wait(500);
  const again = await page.evaluate(() => window.framesIn(1000));
  check('3D view: goes on when it is back in sight', again > 0, `${again} frames`);
  for (let i = 0; i < 6; i++) {
    await page.$eval('.launch', (e) => e.click());
    await wait(700);
    await page.goBack().catch(() => {});
    await wait(500);
  }
  const live = await page.evaluate(() => window.liveContexts());
  check('3D view: closed views free their WebGL context', live <= 1, `${live} live contexts`);
  await page.close();
}

console.log('print instructions');
{
  const file = await render('/course/TESTFINISH/print', 'print');
  const sent = await (await respond('/course/TESTFINISH/print')).text();
  check('print: the server leaves the steps to the browser', !sent.includes('print-step"'));
  const { page, errors } = await open(file, { width: 1240, height: 1600 });
  await page
    .waitForFunction(
      () => {
        const b = document.querySelector('.controls button');
        return b && !b.disabled;
      },
      { timeout: 60000 }
    )
    .catch(() => {});
  const images = await page.$$eval(
    '.picture img',
    (els) => els.filter((e) => e.getAttribute('src')?.startsWith('data:image/jpeg')).length
  );
  const steps = await page.$$eval('.print-step', (els) => els.length);
  const rows = await page.$$eval('.placements li', (els) => els.map((e) => e.innerText.trim()));
  check(
    'print: every row of a step names its cell',
    rows.length > 0 && rows.every((r) => /[A-Z]+\d+/.test(r)),
    rows.join(' | ')
  );
  const numbered = await page.$$eval('.print-step', (els) =>
    els.every(
      (e) => e.querySelectorAll('.placements .round').length === 0 || e.querySelector('.plan .new')
    )
  );
  check('print: numbered pieces stand on the plan', numbered);
  const ticks = await page.$$eval('.parts .tick', (els) => els.length);
  check('print: the parts have tick boxes', ticks > 0, `${ticks}`);
  check('print: every step gets a picture', steps > 0 && images === steps, `${images}/${steps}`);
  check('print: no console errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  await page.close();
}

console.log('errors and addresses');
{
  const file = await render('/nothing/here', 'notfound', {}, 404);
  const { page } = await open(file);
  check('404: own title', (await page.title()).startsWith('Page not found'), await page.title());
  check('404: navigation', (await page.$('nav a[href="/courses"]')) !== null);
  check('404: course lookup', (await page.$('form[action="/lookup"] input[name=code]')) !== null);
  check(
    '404: not indexed',
    (await page.$eval('meta[name=robots]', (e) => e.content)) === 'noindex'
  );
  await page.close();

  const label = await respond('/course/MBABCDEFGH1');
  check(
    'generated label: explained on a full page',
    label.status === 404 && /label of a generated course/.test(await label.text())
  );
  const lower = await respond('/course/testfinish');
  check(
    'lowercase code: moves to the one address',
    lower.status === 301 && lower.headers.get('location') === '/course/TESTFINISH',
    `${lower.status} ${lower.headers.get('location')}`
  );
  const map = await (await respond('/sitemap.xml')).text();
  check('sitemap: courses and pieces', /\/course\//.test(map) && /\/pieces\//.test(map));
  const course = await (await respond('/course/TESTFINISH')).text();
  check(
    'course: link preview picture',
    /property="og:image" content="[^"]+\/course\/TESTFINISH\/preview\.jpg/.test(course)
  );
  const ids = [...course.matchAll(/ id="([^"]+)"/g)].map((m) => m[1]);
  const twice = ids.filter((id, n) => ids.indexOf(id) !== n);
  check('course: no id twice', twice.length === 0, twice.join(', '));
}

console.log('what can I build');
await bothWidths(
  'build page',
  await render('/build', 'build'),
  { inventory: true },
  async (page) => {
    const big = await text(page, '.big-number');
    check('build page: buildable count', /\d+ of \d+ saved courses/.test(big), big);
  }
);

// A generated course and its parameters, for the shared link check below.
let generatePage, generateParams;

console.log('generate');
{
  const params = Buffer.from(
    JSON.stringify({
      v: 5,
      inventory: { sets: { starter_xxl: 1 }, corrections: {} },
      required: [],
      seed: 11,
      size: 'medium'
    })
  ).toString('base64url');
  const file = await render(`/build?p=${params}`, 'generate');
  generatePage = file;
  generateParams = params;
  const generated = await (await respond(`/build?p=${params}`)).text();
  check(
    'generate: a generated course is not indexed',
    [...generated.matchAll(/name="robots" content="([^"]+)/g)].map((m) => m[1]).join() === 'noindex'
  );
  await bothWidths(
    'generate',
    file,
    { inventory: true, query: `?p=${params}` },
    async (page, width) => {
      if (width !== 1440) return;
      await new Promise((r) => setTimeout(r, 1500));
      const tabs = await page.$$eval('[role=tab]', (els) => els.map((e) => e.textContent?.trim()));
      check('generate: suggestion shown', tabs.includes('Suggestion 1'), JSON.stringify(tabs));
      const buttons = await page.$$eval('button', (els) => els.map((e) => e.textContent?.trim()));
      check(
        'generate: permalink button',
        buttons.some((b) => b === 'Copy link'),
        JSON.stringify(buttons)
      );
      await page.click('.pick');
      await page.waitForSelector('dialog[open] .piece');
      const pieces = () =>
        page.$$eval('dialog .piece', (els) =>
          els.map((e) => ({
            text: e.textContent?.replace(/\s+/g, ' ').trim(),
            off: e.querySelector('input').disabled
          }))
        );
      const mine = await pieces();
      check(
        'generate: owned pieces with their count, unowned hidden',
        mine.some((c) => c.text === 'Curve ×84') && !mine.some((c) => c.off),
        JSON.stringify(mine)
      );
      await page.click('dialog .only-mine input');
      const all = await pieces();
      const cascade = all.find((c) => c.text?.endsWith('not in your sets'));
      check(
        'generate: unowned pieces shown dimmed when the filter is off',
        all.length === mine.length + 1 && !!cascade && cascade.off,
        JSON.stringify(all)
      );
      await page.type('dialog input[type=search]', 'curve');
      await page.focus('dialog .piece input');
      await page.keyboard.press('Space');
      await page.click('dialog footer .primary');
      const chosen = await page.$$eval('.chosen', (els) => els.map((e) => e.textContent.trim()));
      check(
        'generate: a piece is chosen by search and keyboard',
        chosen.join() === 'Curve',
        chosen.join()
      );
      await page.click('.chosen');
      check('generate: a press takes it out again', (await page.$('.chosen')) === null);
    }
  );
}

{
  // A shared link opens the suggestion it was copied from.
  const count = JSON.parse(fixture('generate.json')).courses.length;
  const { page } = await open(generatePage, {
    inventory: true,
    query: `?p=${generateParams}&s=${count}`
  });
  await new Promise((r) => setTimeout(r, 1500));
  const selected = await text(page, '[role=tab][aria-selected=true]');
  check('generate: link opens its suggestion', selected === `Suggestion ${count}`, selected);
  await page.close();
}

console.log('Pieces');
{
  const moved = await respond('/pieces/lift-height-tube');
  check(
    'pieces: a part leads to its piece',
    moved.status === 301 && moved.headers.get('location') === '/pieces/lift',
    `${moved.status} ${moved.headers.get('location')}`
  );
  check('pieces: unknown piece is 404', (await respond('/pieces/nonsense')).status === 404);
  const scoop = await render('/pieces/scoop', 'piece');
  await bothWidths('piece', scoop, { inventory: true }, async (page) => {
    await new Promise((r) => setTimeout(r, 1200));
    const lead = await text(page, '.page-lead');
    check('piece: says what it does', lead.includes('lift without batteries'), lead);
    check('piece: demo is drawn', await drawn(page, '.course-view.demo canvas'));
    check('piece: one 3D view', (await page.$$('canvas')).length === 1);
    const boxes = await page.$$eval('.boxes a', (els) => els.map((e) => e.getAttribute('href')));
    check(
      'piece: links its boxes',
      boxes.some((h) => h.startsWith('/sets/')),
      boxes.join()
    );
    const own = await text(page, '.owned');
    check(
      'piece: says how many the visitor has',
      own.includes('your sets') || own.includes('You have'),
      own
    );
  });
  await bothWidths('pieces', await render('/pieces', 'pieces'), {}, async (page) => {
    await page.type('.search input', 'spiral base');
    const names = await page.$$eval('.piece .name', (els) => els.map((e) => e.textContent.trim()));
    check('pieces: search finds a part by its name', names.join() === 'Spiral', names.join());
  });
}

console.log('search');
{
  await bothWidths('search', await render('/search?q=vulkan', 'search'), {}, async (page) => {
    const found = await page.$$eval('main section a.link-card', (els) =>
      els.map((e) => e.getAttribute('href'))
    );
    check(
      'search: a German name finds piece and set',
      found.some((h) => h.startsWith('/pieces/')) && found.some((h) => h.startsWith('/sets/')),
      found.join()
    );
  });
  const answer = await (await respond('/search?q=volcano')).text();
  check('search: English names', answer.includes('/sets/action_volcano'));
  check('search: results are not indexed', answer.match(/content="noindex"/g)?.length === 1);
  const none = await (await respond('/search?q=qqqqzz')).text();
  check(
    'search: nothing found leads to the lists',
    /class="pill[^"]*" href="\/courses"/.test(none)
  );
  const odd = await (await respond('/search?q=%3Cscript%3Ealert(1)')).text();
  check('search: shows the words as text', !odd.includes('<script>alert(1)'));
  const long = await respond(`/search?q=${'a'.repeat(5000)}`);
  check('search: a very long text is no error', long.status === 200, String(long.status));
}

console.log('links look like links');
for (const route of [
  '/',
  '/build',
  '/courses',
  '/sets',
  '/sets/starter',
  '/sets/compare?s=starter&s=starter_xxl',
  '/sets/table',
  '/pieces',
  '/pieces/scoop',
  '/stats',
  '/about',
  '/search?q=curve',
  '/course/TESTFINISH'
]) {
  const { page } = await open(await render(route, 'links'), {
    inventory: true,
    width: 390,
    height: 844
  });
  // Underlined, or shaped as a button, in the text the link shows.
  const plain = await page.$$eval('main a, footer a, header ul a', (els) => {
    const line = (e) => {
      const s = getComputedStyle(e);
      // A line on an element without a box of its own is not drawn.
      if (s.display === 'contents') return false;
      return s.textDecorationLine.includes('underline') || parseFloat(s.borderBottomWidth) > 0;
    };
    return els
      .filter((a) => a.textContent.trim() && a.getClientRects().length)
      .filter((a) => !line(a) && ![...a.querySelectorAll('*')].some(line))
      .map((a) => a.textContent.trim().slice(0, 30));
  });
  check(`links: ${route}`, plain.length === 0, plain.slice(0, 5).join(' | '));
  await page.close();
}

console.log('comparing sets');
{
  const four = '/sets/compare?s=starter&s=starter_xxl&s=pro_starter_vertical&s=starter_speed';
  await bothWidths('compare', await render(four, 'compare'), {}, async (page) => {
    const rows = () => page.$$eval('tbody tr', (els) => els.length);
    const names = await page.$$eval('thead th', (els) => els.length);
    check('compare: a column per set', names === 5, String(names));
    const picked = await page.$$eval('select', (els) => els.map((e) => e.value));
    check(
      'compare: the sets are chosen in the form',
      picked.join() === 'starter,starter_xxl,pro_starter_vertical,starter_speed',
      picked.join()
    );
    const all = await rows();
    const same = await page.$$eval('tbody tr.same', (els) => els.length);
    await page.click('.only input');
    check('compare: only differences', (await rows()) === all - same, `${all} ${same}`);
  });
  const empty = await render('/sets/compare', 'compare-empty');
  await bothWidths('compare, nothing chosen', empty, {}, async (page) => {
    check('compare: two empty choices', (await page.$$('select')).length === 2);
    check('compare: no table yet', (await page.$('table')) === null);
  });
}

console.log('all sets and pieces');
{
  const html = await (await respond('/sets/table')).text();
  check('table: the page stays small', html.length < 450_000, `${html.length}`);
  const filled = Object.values(sets).reduce(
    (n, s) => n + Object.values(s.content).reduce((a, b) => a + b, 0),
    0
  );
  const file = await render('/sets/table', 'table');
  const { page, errors } = await open(file, { inventory: true });
  const seen = await page.evaluate(() => ({
    sets: document.querySelectorAll('thead tr:last-child th').length - 1,
    total: [...document.querySelectorAll('tbody td')].reduce((n, e) => n + Number(e.innerText), 0),
    foot: [...document.querySelectorAll('tfoot td')].reduce((n, e) => n + Number(e.innerText), 0),
    list: document.querySelectorAll('.list').length
  }));
  check(
    'table: every piece of every set',
    seen.sets === Object.keys(sets).length && seen.total === filled && seen.foot === filled,
    JSON.stringify({ ...seen, filled })
  );
  check('table: no list for phones next to it', seen.list === 0);
  const stuck = await page.evaluate(async () => {
    const box = document.querySelector('.scroller');
    box.scrollTo(3000, 2000);
    await new Promise((done) => requestAnimationFrame(done));
    const at = (q) => document.querySelector(q).getBoundingClientRect();
    const edge = box.getBoundingClientRect();
    return [at('thead').top - edge.top, at('tbody tr:nth-child(2) th').left - edge.left];
  });
  check(
    'table: names stay in sight',
    stuck.every((n) => Math.abs(n) < 3),
    stuck.join()
  );

  await page.type('.find input', 'kaskade');
  const hit = await page.evaluate(() => {
    const row = document.querySelector('tr.hit').getBoundingClientRect();
    const box = document.querySelector('.scroller').getBoundingClientRect();
    return [document.querySelectorAll('tr.hit').length, row.top > box.top && row.top < box.bottom];
  });
  check('table: a searched piece is marked and in sight', hit[0] === 1 && hit[1], hit.join());
  await page.select('.filters select', 'action-pieces');
  await page.click('.tick input');
  check(
    'table: the filters are in the address',
    page.url().endsWith('?family=action-pieces&mine=1&piece=kaskade'),
    page.url()
  );
  await page.select('.filters select', '');
  const own = await page.evaluate(() => ({
    sets: document.querySelectorAll('thead tr:last-child th').length - 2,
    have: Number(document.querySelector('tfoot .have').innerText)
  }));
  const twice = 2 * Object.values(sets.starter_xxl.content).reduce((a, b) => a + b, 0);
  check('table: own boxes count', own.sets === 1 && own.have === twice, JSON.stringify(own));

  // Counts what is whole between the fixed rows and columns.
  const inSight = (p) =>
    p.evaluate(() => {
      const box = document.querySelector('.scroller');
      window.scrollTo(0, box.getBoundingClientRect().top + scrollY - 2);
      const at = (e) => e.getBoundingClientRect();
      const [top, bottom] = [
        at(box.querySelector('thead')).bottom,
        at(box.querySelector('tfoot')).top
      ];
      const left = at(box.querySelector('tbody tr:not(.group) th')).right;
      const right = at(box).left + box.clientWidth + 2;
      return {
        sets: [...box.querySelectorAll('thead a')].filter((e) => {
          const cell = at(e.closest('th'));
          return cell.left > left - 2 && cell.right < right;
        }).length,
        rows: [...box.querySelectorAll('tbody tr:not(.group)')].filter(
          (e) => at(e).top > top - 2 && at(e).bottom < bottom + 2
        ).length
      };
    });
  const press = (p, n) => p.click(`.views div button:nth-child(${n})`);
  await press(page, 2);
  check('compact table: in the address', page.url().includes('view=compact'), page.url());
  const own2 = await page.$eval('tfoot .have', (e) => Number(e.innerText));
  check('compact table: own boxes count the same', own2 === twice, String(own2));
  await page.click('.tick input');
  await page.$eval('.find input', (e) => {
    e.value = '';
    e.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await page.setViewport({ width: 1440, height: 900 });
  const many = await inSight(page);
  check(
    'compact table: 30 sets by 30 pieces',
    many.sets >= 30 && many.rows >= 30,
    JSON.stringify(many)
  );
  const bare = await page.evaluate(() => ({
    pictures: document.querySelectorAll('.scroller img').length,
    total: [...document.querySelectorAll('tbody td')].reduce((n, e) => n + Number(e.innerText), 0)
  }));
  check(
    'compact table: every number, no picture',
    bare.pictures === 0 && bare.total === filled,
    JSON.stringify(bare)
  );
  const marks = () =>
    page.evaluate(() => [
      document.querySelectorAll('tr.marked').length,
      document.querySelectorAll('thead th.marked').length,
      document.querySelector('.column')
        ? Math.round(
            document.querySelector('.column').getBoundingClientRect().left -
              document.querySelector('thead th.marked').getBoundingClientRect().left
          )
        : null
    ]);
  const cell = 'tbody tr:nth-child(3) td:nth-child(4)';
  await page.click(cell);
  const on = (await marks()).join();
  await page.click(cell);
  const off = (await marks()).join();
  check(
    'compact table: a number marks its row and column',
    on === '1,1,0' && off === '0,0,',
    `${on} ${off}`
  );
  await page.focus('.scroller');
  await page.keyboard.press('Tab');
  check(
    'compact table: focus on a set marks it',
    (await marks()).join() === '0,1,0',
    (await marks()).join()
  );
  await page.goto(page.url().split('?')[0], { waitUntil: 'networkidle0' });
  check(
    'compact table: remembered',
    (await page.$('.scroller.compact')) !== null && page.url().includes('view=compact'),
    page.url()
  );
  await press(page, 1);
  check(
    'compact table: and left again',
    !page.url().includes('view') && (await page.$('.scroller img')) !== null
  );
  check('table: no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  await page.close();

  for (const width of [390, 320]) {
    const phone = await open(file, { width, height: 700, query: '?piece=curve' });
    check(`table @${width}: a list, no table`, (await phone.page.$('table')) === null);
    await phone.page.click('.list summary');
    await phone.page.waitForSelector('.list li a');
    const first = await phone.page.$eval('.list li', (e) => e.innerText);
    check(`table @${width}: a piece opens to its sets`, /\d+×/.test(first), first);
    check(`table @${width}: no horizontal scroll`, (await overflow(phone.page)) <= 0);
    await press(phone.page, 2);
    const small = await inSight(phone.page);
    const most = width === 390 ? 7 : 5;
    check(`compact table @${width}: sets in sight`, small.sets >= most, JSON.stringify(small));
    const above = () =>
      phone.page.$eval('.scroller', (e) => e.getBoundingClientRect().top + scrollY);
    const folded = await above();
    await phone.page.$eval('.fold', (e) => e.click());
    check(
      `compact table @${width}: the filters are folded away`,
      folded < 420 && (await above()) > folded + 100,
      `${folded}`
    );
    check(`compact table @${width}: no horizontal scroll`, (await overflow(phone.page)) <= 0);
    // The choice is remembered, and the next page starts with the list.
    await press(phone.page, 1);
    check(`table @${width}: no page errors`, phone.errors.length === 0, phone.errors.join(' | '));
    await phone.page.close();
  }
}

console.log('the list of sets');
{
  await bothWidths('sets', await render('/sets', 'sets'), {}, async (page) => {
    await page.evaluate(() => localStorage.clear());
    await page.reload({ waitUntil: 'networkidle0' });
    const names = () =>
      page.$$eval('.family-section li', (els) => els.map((e) => e.id.replace('set-', '')));
    const all = (await names()).length;
    check('sets: lists every set', all === Object.keys(sets).length, String(all));
    await page.click('#set-starter .stepper button:last-child');
    const stored = await page.evaluate(
      () => JSON.parse(localStorage.getItem('murmelbahn.inventory')).sets
    );
    check('sets: counting here counts for the whole site', stored.starter === 1);
    const total = await page.$eval('.owned-line', (e) => e.textContent);
    check('sets: says how many pieces that is', /1 set with 124 pieces/.test(total), total);
    await page.type('.search input', '12020017');
    const found = await names();
    check(
      'sets: the number on a box finds it',
      found.join() === 'action_m_spiderman',
      found.join()
    );
    await page.evaluate(() => localStorage.clear());
  });
  const movies = await (await respond('/sets?tag=movies')).text();
  check(
    'sets: a tag works without JavaScript',
    movies.includes('set-action_death_star') && !movies.includes('"set-action_cannon"')
  );
}

console.log('collections');
{
  const [first, second] = collection.courses;
  const html = await (await respond('/collections')).text();
  check(
    'collections: the list links every one',
    Object.keys(collections).every((id) => html.includes(`href="/collections/${id}"`))
  );
  check('collections: unknown one is 404', (await respond('/collections/nonsense')).status === 404);
  const file = await render(`/collections/${collectionId}`, 'collection');
  await bothWidths('collection', file, {}, async (page) => {
    const links = await page.$$eval('main ol a', (els) => els.map((e) => e.getAttribute('href')));
    check(
      'collection: its courses in their order',
      links.join() === collection.courses.map((code) => `/course/${code}`).join()
    );
  });
  const neighbours = async (code) => {
    const page = await (await respond(`/course/${code}`)).text();
    return ['prev', 'next'].map(
      (rel) => page.match(new RegExp(`<a href="([^"]+)" rel="${rel}"`))?.[1] ?? null
    );
  };
  const atStart = await neighbours(first);
  const after = await neighbours(second);
  check(
    'course: leads to its neighbours in the collection',
    atStart[0] === null && atStart[1] === `/course/${second}` && after[0] === `/course/${first}`,
    JSON.stringify([atStart, after])
  );
  const list = await open(await render(`/courses?collection=${collectionId}`, 'courses-in'), {
    query: `?collection=${collectionId}`
  });
  const filtered = await list.page.evaluate(() => [
    document.querySelector('select[name=collection]').value,
    document.querySelectorAll('.card').length
  ]);
  // No course of the fixture is in a collection.
  check(
    'course list: the address filters by collection',
    filtered[0] === collectionId && filtered[1] === 0,
    filtered.join()
  );
  await list.page.close();
  check(
    'course: outside a collection no neighbours',
    !(await neighbours('TESTFINISH')).some(Boolean)
  );
}

console.log('filters on a low screen');
{
  const { page } = await open(await render('/courses', 'courses-low'), {
    width: 1366,
    height: 560
  });
  const reach = await page.evaluate(() => {
    window.scrollTo(0, 400);
    const box = document.querySelector('.filters');
    box.scrollTop = box.scrollHeight;
    const last = [...box.querySelectorAll('input')].at(-1).getBoundingClientRect();
    return [Math.round(last.bottom), innerHeight];
  });
  check(
    'course list: every filter can be reached',
    reach[0] > 0 && reach[0] <= reach[1],
    reach.join()
  );
  await page.close();
}

console.log('a set');
{
  check('sets: unknown set is 404', (await respond('/sets/nonsense')).status === 404);
  check('sets: no page for a built-in name', (await respond('/sets/constructor')).status === 404);
  const german = await (await respond('/de/sets/action_volcano')).text();
  check('sets: German page', german.includes('Im Set') && german.includes('lang="de"'));
  const map = await (await respond('/sitemap.xml')).text();
  check('sitemap: sets', map.includes('/de/sets/action_volcano<'));
  check('sitemap: the table', map.includes('/de/sets/table<'));

  const cascade = await render('/sets/action_cascade', 'set');
  await bothWidths('set', cascade, {}, async (page) => {
    await page.evaluate(() => localStorage.clear());
    await page.reload({ waitUntil: 'networkidle0' });
    const rows = await page.$$eval('.pieces li', (els) => els.length);
    check('set: its pieces', rows > 0 && rows <= Object.keys(sets.action_cascade.content).length);
    check('set: nothing personal without boxes', (await page.$('.gains .mine')) === null);
    await page.click('.own .stepper button:last-child');
    const stored = await page.evaluate(
      () => JSON.parse(localStorage.getItem('murmelbahn.inventory')).sets
    );
    check('set: counting stores the box', stored.action_cascade === 1, JSON.stringify(stored));
    await page.evaluate(() => localStorage.clear());
  });
  await bothWidths('set, with boxes', cascade, { inventory: INVENTORY }, async (page) => {
    await page.waitForSelector('.gains .mine');
    check('set: pieces in the other boxes', (await page.$$('.pieces small')).length > 0);
    const link = await page.$eval('.ways .primary', (e) => e.href);
    const p = JSON.parse(Buffer.from(new URL(link).searchParams.get('p'), 'base64url').toString());
    check(
      'set: generates with the stored boxes and this one',
      p.inventory.sets.starter_xxl === 2 && p.inventory.sets.action_cascade === 1,
      JSON.stringify(p)
    );
  });
}

console.log('phone');
{
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const phone = { width: 390, height: 844 };
  const shown = (page, selector) =>
    page.$eval(selector, (e) => {
      const r = e.getBoundingClientRect();
      return r.width > 0 && r.height > 0 && r.top >= 0 && r.bottom <= innerHeight + 1;
    });
  const html = await (await respond('/de/courses?min=5')).text();
  check(
    'phone: the tab bar marks the current page',
    /<nav class="tabs[^]*?<a href="\/de\/courses" aria-current="page"/.test(html)
  );

  const courses = await render('/courses', 'phone-courses');
  for (const [width, height] of [
    [390, 844],
    [320, 640]
  ]) {
    const { page } = await open(courses, { width, height });
    check(`phone: tab bar in reach @${width}`, await shown(page, '.tabs'));
    const cut = await page.$$eval('.tabs a', (els) =>
      els
        .filter((e) => e.scrollWidth > e.clientWidth || e.clientHeight < 44)
        .map((e) => e.innerText)
    );
    check(`phone: tab labels fit @${width}`, cut.length === 0, cut.join());
    await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
    await wait(200);
    check(
      `phone: tab bar leaves the footer readable @${width}`,
      await page.evaluate(
        () =>
          document.querySelector('footer .note').getBoundingClientRect().bottom <=
          document.querySelector('.tabs').getBoundingClientRect().top
      )
    );
    await page.close();
  }
  const low = await open(courses, { width: 320, height: 256 });
  check(
    'phone: tab bar stays in the page on a low screen',
    (await low.page.$eval('.tabs', (e) => getComputedStyle(e).position)) === 'static'
  );
  await low.page.close();

  const { page, errors } = await open(courses, phone);
  const first = await page.$eval('.card', (e) => e.getBoundingClientRect().top);
  check('phone: first course near the top', first < 320, `${first}px`);
  await page.click('.search-toggle');
  await wait(100);
  check(
    'phone: the search opens with the focus in its field',
    (await shown(page, '#site-search-field')) &&
      (await page.evaluate(() => document.activeElement?.id)) === 'site-search-field'
  );
  await page.keyboard.press('Escape');
  check('phone: Escape closes the search', !(await shown(page, '#site-search-field')));

  await page.click('.pick');
  await wait(500);
  const go = () => text(page, 'dialog[open] footer .primary');
  const all = await go();
  check('picker: opens with a count', /^Show \d+ courses?$/.test(all), all);
  check(
    'picker: fills the screen',
    await page.$eval('dialog[open]', (e) => {
      const r = e.getBoundingClientRect();
      return r.top === 0 && r.width === innerWidth && r.height === innerHeight;
    })
  );
  // A piece that not every course uses.
  const rare = await page.$$eval('dialog .piece', (els) => {
    const uses = (e) => parseInt(e.querySelector('.n').textContent);
    return els.sort((a, b) => uses(a) - uses(b))[0].querySelector('.name').textContent;
  });
  await page.type('dialog input[type=search]', rare);
  await page.keyboard.press('Tab');
  await page.keyboard.press('Space');
  await wait(200);
  const fewer = await go();
  check(
    'picker: choosing changes the count',
    /^Show \d+/.test(fewer) && fewer !== all,
    `${rare}: ${all} -> ${fewer}`
  );
  await page.keyboard.press('Escape');
  await wait(100);
  check(
    'picker: Escape closes and returns the focus',
    await page.evaluate(
      () => !document.querySelector('dialog[open]') && document.activeElement?.matches('.pick')
    )
  );

  await page.click('.card .fav');
  const code = await page.$eval('.card .title', (e) => e.getAttribute('href').split('/').pop());
  const kept = await page.evaluate(() => localStorage.getItem('murmelbahn.favourites'));
  check('favourites: a press is kept in the browser', kept?.includes(code), kept);
  check('phone: no console errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  await page.close();

  const favourites = await open(await render('/courses?fav=1', 'phone-fav'), phone);
  const listed = await favourites.page.$$eval('.card .title', (els) =>
    els.map((e) => e.getAttribute('href').split('/').pop())
  );
  check('favourites: the filter shows only them', listed.join() === code, listed.join());
  await favourites.page.evaluate(() => localStorage.removeItem('murmelbahn.favourites'));
  await favourites.page.close();

  const build = await open(await render('/build', 'phone-build'), { ...phone, inventory: true });
  const top = await build.page.$eval('.big-number', (e) => e.getBoundingClientRect().top);
  check('phone: what can be built is near the top', top < 320, `${top}px`);
  await build.page.click('.change');
  check('phone: the way to the courses stays in reach', await shown(build.page, '.done button'));
  await build.page.click('.done button');
  await wait(200);
  check('phone: and folds the boxes again', await shown(build.page, '.big-number'));
  await build.page.close();
}

console.log('Touch');
{
  const { page } = await open(await render('/course/TESTFINISH', 'touch'), {
    width: 390,
    height: 844
  });
  const canvas = await page.$('.course-view canvas');
  await canvas.evaluate((el) => el.scrollIntoView({ block: 'center' }));
  const box = await canvas.boundingBox();
  const [cx, cy] = [box.x + box.width / 2, box.y + box.height / 2];
  const cdp = await page.createCDPSession();
  const scrollY = () => page.evaluate(() => window.scrollY);
  const before = await scrollY();
  const touch = (type, touchPoints) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints });
  await touch('touchStart', [{ x: cx, y: cy }]);
  for (let k = 1; k <= 15; k++) {
    await touch('touchMove', [{ x: cx, y: cy - k * 10 }]);
    await new Promise((r) => setTimeout(r, 16));
  }
  await touch('touchEnd', []);
  await new Promise((r) => setTimeout(r, 500));
  const moved = (await scrollY()) - before;
  check('touch: a swipe on the model scrolls the page', moved > 80, `${moved}px`);

  await canvas.evaluate((el) => el.scrollIntoView({ block: 'center' }));
  const top = await scrollY();
  const shot = () => canvas.screenshot({ encoding: 'base64' });
  await page.evaluate(() => document.querySelector('.play')?.click());
  await new Promise((r) => setTimeout(r, 300));
  const still = await shot();
  check('touch: a paused model stands still', (await shot()) === still);
  const at = (angle) =>
    [0, Math.PI].map((o, id) => ({
      x: cx + 70 * Math.cos(angle + o),
      y: cy + 70 * Math.sin(angle + o),
      id
    }));
  await touch('touchStart', at(0));
  for (let k = 1; k <= 12; k++) await touch('touchMove', at(k * 0.08));
  await touch('touchEnd', []);
  await new Promise((r) => setTimeout(r, 500));
  check('touch: twisting two fingers turns the model', (await shot()) !== still);
  check('touch: two fingers leave the page in place', (await scrollY()) === top);
  await page.close();
}

console.log('languages, on the running server');
{
  const backend = createServer((req, res) => {
    const body = apiAnswer(new URL(req.url, 'http://x').pathname);
    res.writeHead(body === null ? 404 : 200, { 'content-type': 'application/json' });
    res.end(body ?? 'not found');
  });
  const listening = (server) =>
    new Promise((r) => server.listen(0, '127.0.0.1', () => r(server.address().port)));
  const probe = createServer();
  const port = await listening(probe);
  await new Promise((r) => probe.close(r));
  const origin = `http://127.0.0.1:${port}`;
  const app = spawn(process.execPath, [join(FE, 'server.js')], {
    env: {
      ...process.env,
      INTERNAL_API: `http://127.0.0.1:${await listening(backend)}`,
      HOST: '127.0.0.1',
      PORT: String(port),
      ORIGIN: origin,
      FORMER_HOSTS: 'former.localhost'
    },
    stdio: 'ignore'
  });
  const german = { 'accept-language': 'de-DE,de;q=0.9,en;q=0.5' };
  const get = (path, headers = {}) =>
    realFetch(origin + path, { redirect: 'manual', headers: { accept: 'text/html', ...headers } });
  for (let k = 0; k < 50; k++) {
    if (await get('/about').catch(() => null)) break;
    await new Promise((r) => setTimeout(r, 100));
  }
  const goesTo = async (path, headers) => {
    const res = await get(path, headers);
    return `${res.status} ${(res.headers.get('location') ?? '').replace(origin, '')}`.trim();
  };
  const english = { 'accept-language': 'en-GB,en' };
  for (const [name, path, headers, expected] of [
    ['German browser', '/courses?max=40', german, '302 /de/courses?max=40'],
    ['German browser, home', '/', german, '302 /de'],
    ['German choice', '/sets', { ...english, cookie: 'lang=de' }, '302 /de/sets'],
    ['English choice in a German browser', '/sets', { ...german, cookie: 'lang=en' }, '200'],
    ['no language named', '/sets', {}, '200'],
    ['German address in an English browser', '/de/sets', english, '200'],
    ['trailing slash', '/de/', english, '308 /de'],
    ['doubled prefix', '/de/de/sets', german, '404'],
    ['lowercase code', '/de/course/testfinish', {}, '301 /de/course/TESTFINISH'],
    ['unknown page', '/de/nothing', {}, '404'],
    ['data', '/api/set/list', german, '200'],
    ['data under the prefix', '/de/api/set/list', german, '404'],
    ['file', '/robots.txt', german, '200'],
    ['file under the prefix', '/de/sitemap.xml', german, '404'],
    ['page data', '/sets/__data.json', german, '200'],
    ['lookup on a German page', '/lookup?code=abc-123&lang=de', english, '303 /de/course/ABC123'],
    ['switch', '/lang?set=en&to=%2Fsets', german, '303 /sets'],
    ['old generator page', '/generate', english, '301 /build#new'],
    ['old generator page, German', '/de/generate', english, '301 /de/build#new'],
    ['kept generated course', '/generate?p=abc&s=2', english, '301 /build?p=abc&s=2'],
    ['kept generated course, German', '/generate?p=abc&s=2', german, '302 /de/generate?p=abc&s=2'],
    ['code in the search', '/search?q=testfinish', english, '303 /course/TESTFINISH'],
    ['code in the German search', '/de/search?q=TESTFINISH', english, '303 /de/course/TESTFINISH']
  ]) {
    const got = await goesTo(path, headers);
    check(`${name}: ${path}`, got === expected, got);
  }
  const vary = (await get('/sets')).headers.get('vary') ?? '';
  check('bare pages vary by language', /Accept-Language/i.test(vary) && /Cookie/i.test(vary), vary);
  const html = await (await get('/de/course/TESTFINISH', english)).text();
  const has = (s) => html.includes(s);
  check('German page: html lang', has('<html lang="de"'));
  check(
    'German page: canonical and alternates',
    has(`rel="canonical" href="${origin}/de/course/TESTFINISH"`) &&
      has(`hreflang="en" href="${origin}/course/TESTFINISH"`) &&
      has(`hreflang="de" href="${origin}/de/course/TESTFINISH"`) &&
      has(`hreflang="x-default" href="${origin}/course/TESTFINISH"`)
  );
  const map = await (await get('/sitemap.xml')).text();
  check(
    'sitemap: both languages',
    map.includes('/de/courses</loc>') && map.includes('/courses</loc>')
  );

  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.setExtraHTTPHeaders({ 'accept-language': 'de-DE,de' });
  await page.setViewport({ width: 1440, height: 900 });
  const at = () => new URL(page.url()).pathname + new URL(page.url()).search;
  const h1 = () => page.$eval('h1', (e) => e.textContent.trim());
  const settle = () => new Promise((r) => setTimeout(r, 1000));
  await page.goto(`${origin}/`, { waitUntil: 'load' });
  await settle();
  check('browser: German home', at() === '/de', at());
  await page.evaluate(() => (window.stayed = true));
  await page.click('#primary-links a[href="/de/build"]');
  await settle();
  check(
    'browser: a link stays German without a reload',
    at() === '/de/build' && (await page.evaluate(() => window.stayed === true)),
    `${at()} ${await h1()}`
  );
  await page.goto(`${origin}/de/courses?max=100`, { waitUntil: 'load' });
  await settle();
  await page.type('input[name=min]', '5');
  await new Promise((r) => setTimeout(r, 1500));
  check(
    'browser: filters stay German',
    at().startsWith('/de/courses?') && at().includes('min=5'),
    at()
  );
  await page.click('.langs a[hreflang=en]');
  await settle();
  check(
    'browser: switching keeps the page and its filter',
    at().startsWith('/courses?') && at().includes('min=5') && at().includes('max=100'),
    at()
  );
  await page.click('#primary-links a[href="/sets"]');
  await settle();
  await page.reload({ waitUntil: 'load' });
  check('browser: English stays chosen', at() === '/sets', at());
  check('browser: no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  await page.close();

  // Pieces come from their models, and stay simple shapes when those are missing.
  const modelsOf = async (blocked) => {
    const p = await browser.newPage();
    p.on('pageerror', (err) => errors.push(err.message));
    let stopped = 0;
    if (blocked) {
      await p.setRequestInterception(true);
      p.on('request', async (req) => {
        const name = new URL(req.url()).pathname;
        const file = join(CLIENT, name);
        const model =
          name.endsWith('.js') && readFileSync(file, 'utf8').includes('data:application/octet');
        if (model) stopped += 1;
        return model ? req.abort() : req.continue();
      });
    }
    await p.goto(`${origin}/course/TESTFINISH`, { waitUntil: 'load' });
    await new Promise((r) => setTimeout(r, 2500));
    const state = await p.$eval('.course-view canvas', (c) => c.dataset.models);
    const picture = await drawn(p, '.course-view canvas');
    await p.close();
    return { state, picture, stopped };
  };
  const withModels = await modelsOf(false);
  check(
    'models: pieces are drawn from their models',
    withModels.state === 'loaded' && withModels.picture,
    JSON.stringify(withModels)
  );
  const without = await modelsOf(true);
  check(
    'models: simple shapes stand in when they cannot be loaded',
    without.stopped > 0 && without.state === 'simple' && without.picture,
    JSON.stringify(without)
  );

  // The ways visitors take, from the first page to what they came for.
  for (const width of [1440, 390, 320]) {
    const context = await browser.createBrowserContext();
    const p = await context.newPage();
    p.on('pageerror', (err) => errors.push(err.message));
    await p.setViewport({ width, height: width > 600 ? 900 : 844 });
    const where = () => new URL(p.url()).pathname + new URL(p.url()).hash;
    const top = (selector) => p.$eval(selector, (e) => e.getBoundingClientRect().top);
    const scrolled = () => p.evaluate(() => window.scrollY);
    await p.goto(`${origin}/`, { waitUntil: 'load' });
    await settle();
    await p.click('a.boxes');
    await settle();
    const plus = '.set-list li:first-child .stepper button:last-child';
    await p.click(plus);
    const [y, row] = [await scrolled(), await top(plus)];
    await p.keyboard.press('Enter');
    await new Promise((done) => setTimeout(done, 300));
    check(
      `first visit @${width}: counting moves nothing and keeps the focus`,
      (await scrolled()) === y &&
        (await top(plus)) === row &&
        (await p.$eval(plus, (e) => document.activeElement === e))
    );
    const counts = await p.evaluate(() => localStorage.getItem('murmelbahn.inventory'));
    check(
      `first visit @${width}: the first box is the Starter-Set`,
      JSON.parse(counts).sets.starter === 2,
      counts
    );
    await p.click('.done button');
    await settle();
    check(
      `first visit @${width}: leads to what can be built`,
      (await top('.big-number')) < 500 && (await p.$('.editor')) === null,
      String(await top('.big-number'))
    );
    await p.reload({ waitUntil: 'load' });
    await settle();
    check(`next visit @${width}: the boxes are folded`, (await p.$('.editor')) === null);
    await p.click('.change');
    check(`next visit @${width}: and open again`, (await p.$('.editor')) !== null);

    await p.$eval('ul.cards a', (e) => e.focus());
    check(
      `next visit @${width}: the results are reached by keyboard`,
      await p.$eval('ul.cards a', (e) => document.activeElement === e && e.offsetHeight > 40)
    );

    if (width < 761)
      check(
        `next visit @${width}: a tap anywhere on a result opens it`,
        await p.$eval('ul.cards li', (e) => {
          e.scrollIntoView({ block: 'center' });
          const r = e.getBoundingClientRect();
          const at = (x, y) =>
            document.elementFromPoint(r.left + r.width * x, r.top + r.height * y);
          return [0.2, 0.5, 0.8].every((x) => at(x, 0.5)?.closest('a') && at(x, 0.8)?.closest('a'));
        })
      );

    await p.goto(`${origin}/`, { waitUntil: 'load' });
    await settle();
    // In the middle, since the tab bar covers the lower edge on phones.
    await p.$eval('.toc a[href="/build#next"]', (e) => e.scrollIntoView({ block: 'center' }));
    await settle();
    await p.click('.toc a[href="/build#next"]');
    await settle();
    check(
      `next box @${width}: opens the list`,
      where() === '/build#next' &&
        (await p.$('.views button:last-child[aria-pressed=true]')) !== null,
      where()
    );
    await p.click('.top .pill');
    await settle();
    await p.click('.go');
    await new Promise((done) => setTimeout(done, 2000));
    const made = await top('.made').catch(() => null);
    check(
      `new course @${width}: is made on the same page`,
      where() === '/build' && made !== null && made < 200 && (await p.$('.made canvas')) !== null,
      `${where()} ${made}`
    );
    await p.goto(`${origin}/build?p=${generateParams}`, { waitUntil: 'load' });
    await new Promise((done) => setTimeout(done, 2500));
    check(
      `kept course @${width}: stands on top`,
      (await top('.made')) < (await top('.boxes')) && (await text(p, 'h1')) === 'Generated course',
      await text(p, 'h1')
    );

    await p.goto(`${origin}/about`, { waitUntil: 'load' });
    await settle();
    if (width < 761) await p.click('.search-toggle');
    await p.type('#site-search-field', 'testfinish');
    await p.keyboard.press('Enter');
    await new Promise((done) => setTimeout(done, 1500));
    check(`code @${width}: the search opens the course`, where() === '/course/TESTFINISH', where());
    await p.goto(`${origin}/sets#set-action_volcano`, { waitUntil: 'load' });
    await settle();
    check(
      `set in the list @${width}: leads to its page`,
      where() === '/sets/action_volcano',
      where()
    );
    check(`journeys @${width}: no horizontal scroll`, (await overflow(p)) <= 0);
    await context.close();
  }
  {
    const context = await browser.createBrowserContext();
    const p = await context.newPage();
    await p.setJavaScriptEnabled(false);
    await p.setViewport({ width: 390, height: 844 });
    await p.goto(`${origin}/`, { waitUntil: 'load' });
    await p.click('.search-toggle');
    await p.type('#site-search-field', 'vulkan');
    await p.keyboard.press('Enter');
    await settle();
    check(
      'without JavaScript: the search answers',
      (await p.$$('main a[href="/sets/action_volcano"]')).length === 1,
      p.url()
    );
    await p.goto(`${origin}/build`, { waitUntil: 'load' });
    check('without JavaScript: Build says what helps', (await text(p, 'noscript')).length > 20);
    await context.close();
  }

  // One device shares its boxes, another with a German browser takes them.
  const device = async (language, inventory) => {
    const context = await browser.createBrowserContext();
    const p = await context.newPage();
    p.on('pageerror', (e) => errors.push(e.message));
    await p.setExtraHTTPHeaders({ 'accept-language': language });
    await p.setViewport({ width: 820, height: 1180 });
    await p.evaluateOnNewDocument((inv) => {
      if (inv && !localStorage.getItem('murmelbahn.inventory'))
        localStorage.setItem('murmelbahn.inventory', inv);
    }, inventory);
    return { context, p };
  };
  const stored = (p) =>
    p.evaluate(() => JSON.parse(localStorage.getItem('murmelbahn.inventory') ?? '{}'));
  const press = async (p, selector) => {
    await p.click(selector);
    await settle();
  };
  const mine = { version: 1, sets: { starter_xxl: 2, ext_tunnel: 1 }, corrections: { Curve: -3 } };
  const pc = await device('en-GB', JSON.stringify(mine));
  await pc.p.goto(`${origin}/build`, { waitUntil: 'load' });
  await settle();
  check('save: no reminder before anything was saved', (await pc.p.$('.changed')) === null);
  await press(pc.p, '.save-toggle');
  const link = `${origin}/build#boxes=1;ext_tunnel,starter_xxl*2;Curve-3`;
  check('share: a QR code is drawn', (await pc.p.$('.qr svg path')) !== null);
  check(
    'save: the link holds the whole list',
    (await pc.p.$eval('.address', (e) => e.value)) === link
  );
  if (process.env.QR_SHOT) await (await pc.p.$('.save')).screenshot({ path: process.env.QR_SHOT });
  await pc.p.evaluate(() => {
    navigator.clipboard.writeText = async (text) => void (window.copiedText = text);
  });
  await press(pc.p, '.save .primary');
  check(
    'save: copying hands out the link',
    (await pc.p.evaluate(() => window.copiedText)) === link
  );
  check('save: no reminder right after saving', (await pc.p.$('.changed')) === null);
  await pc.p.evaluate(() => {
    const inv = JSON.parse(localStorage.getItem('murmelbahn.inventory'));
    inv.sets.ext_tunnel = 2;
    localStorage.setItem('murmelbahn.inventory', JSON.stringify(inv));
  });
  await pc.p.reload({ waitUntil: 'load' });
  await settle();
  check('save: a changed list gets a reminder', (await pc.p.$('.changed')) !== null);
  await press(pc.p, '.changed .pill:last-child');
  await pc.p.reload({ waitUntil: 'load' });
  await settle();
  check('save: a dismissed reminder stays away', (await pc.p.$('.changed')) === null);

  // A file from the earlier export, first into an empty list, then over an existing one.
  const file = join(FE, 'build', 'e2e-list.json');
  writeFileSync(
    file,
    JSON.stringify({ version: 1, sets: { starter: 1 }, corrections: { Cross: 2 } })
  );
  const fresh = await device('en-GB', null);
  await fresh.p.goto(`${origin}/build`, { waitUntil: 'load' });
  await settle();
  check(
    'save: an empty list offers to load one',
    (await text(fresh.p, '.save-toggle')) === 'Already have a list?'
  );
  await press(fresh.p, '.save-toggle');
  await (await fresh.p.$('.save input[type=file]')).uploadFile(file);
  await settle();
  await press(fresh.p, '.incoming .primary');
  check(
    'save: a file fills an empty list',
    (await stored(fresh.p)).sets.starter === 1 && (await stored(fresh.p)).corrections.Cross === 2,
    JSON.stringify(await stored(fresh.p))
  );
  await press(fresh.p, '.save-toggle');
  writeFileSync(file, JSON.stringify({ starter_xxl: 1 }));
  await (await fresh.p.$('.save input[type=file]')).uploadFile(file);
  await settle();
  check(
    'save: a file never replaces a list without asking',
    (await stored(fresh.p)).sets.starter === 1 && (await fresh.p.$('.incoming')) !== null
  );
  await fresh.context.close();
  rmSync(file);

  const tablet = await device('de-DE,de', null);
  await tablet.p.goto(link, { waitUntil: 'load' });
  await settle();
  check(
    'share: the other device asks in its own language',
    new URL(tablet.p.url()).pathname === '/de/build' &&
      (await text(tablet.p, '.incoming')).includes('3 Sets und 1 Korrektur'),
    `${tablet.p.url()} ${await text(tablet.p, '.incoming')}`
  );
  check(
    'share: nothing is taken before the answer',
    Object.keys((await stored(tablet.p)).sets ?? {}).length === 0
  );
  if (process.env.QR_SHOT)
    await tablet.p.screenshot({ path: process.env.QR_SHOT.replace('.png', '-in.png') });
  await press(tablet.p, '.incoming .primary');
  await tablet.p.reload({ waitUntil: 'load' });
  await settle();
  check(
    'share: the boxes stay after a reload, without asking again',
    JSON.stringify((await stored(tablet.p)).sets) ===
      JSON.stringify({ ext_tunnel: 1, starter_xxl: 2 }) &&
      (await stored(tablet.p)).corrections.Curve === -3 &&
      (await tablet.p.$('.incoming')) === null &&
      !tablet.p.url().includes('#'),
    JSON.stringify(await stored(tablet.p))
  );
  await tablet.p.evaluate(() => (location.hash = '#boxes=1;starter,starter_xxl;'));
  await settle();
  await press(tablet.p, '.incoming .pill:nth-child(2)');
  check(
    'share: adding counts both together',
    (await stored(tablet.p)).sets.starter_xxl === 3 && (await stored(tablet.p)).sets.starter === 1,
    JSON.stringify(await stored(tablet.p))
  );
  // Lost pieces: straight in, and by counting down past zero.
  await press(tablet.p, '.change');
  await press(tablet.p, '.extras > summary');
  const change = () => text(tablet.p, '.correction .change');
  const saved = async () => (await stored(tablet.p)).corrections;
  await tablet.p.select('.add-part select', 'Cross');
  await press(tablet.p, '.add-part button:nth-of-type(1)');
  check('corrections: a lost piece goes straight in', (await saved()).Cross === -1);
  const row = '.correction:nth-of-type(1) .stepper button:last-of-type';
  const first = await text(tablet.p, '.correction span');
  await press(tablet.p, row);
  await press(tablet.p, row);
  await press(tablet.p, row);
  await press(tablet.p, row);
  const up = await change();
  for (let k = 0; k < 4; k++)
    await press(tablet.p, '.correction:nth-of-type(1) .stepper button:first-of-type');
  check(
    'corrections: counting passes zero in both directions',
    /extra/.test(up) &&
      /verloren/.test(await change()) &&
      (await text(tablet.p, '.correction span')) === first,
    `${first}: ${up} -> ${await change()} ${JSON.stringify(await saved())}`
  );
  if (process.env.QR_SHOT) {
    await tablet.p.setViewport({ width: 390, height: 844 });
    await (
      await tablet.p.$('.corrections')
    ).screenshot({
      path: process.env.QR_SHOT.replace('.png', '-lost.png')
    });
  }
  check('share: no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));

  const former = `http://former.localhost:${port}`;
  const mover = await (await browser.createBrowserContext()).newPage();
  const kept = {
    'murmelbahn.inventory': JSON.stringify({ version: 1, sets: { starter: 2 }, corrections: {} }),
    'murmelbahn.favourites': JSON.stringify({ version: 1, codes: ['TESTFINISH'] })
  };
  await mover.goto(`${former}/api/set/list`);
  await mover.evaluate((all) => {
    for (const [key, value] of Object.entries(all)) localStorage.setItem(key, value);
  }, kept);
  const arrive = async (path) => {
    await mover.goto(former + path).catch(() => {});
    await mover.waitForFunction(
      (o) => location.origin === o && !location.hash.includes('moved='),
      {},
      origin
    );
    return mover.evaluate(
      (keys) => ({
        at: location.pathname + location.search + location.hash,
        kept: Object.fromEntries(keys.map((k) => [k, localStorage.getItem(k)]))
      }),
      Object.keys(kept)
    );
  };
  const moved1 = await arrive('/build?x=1#there');
  check('move: same page at the new address', /\/build(\?x=1)?#there$/.test(moved1.at), moved1.at);
  check(
    'move: boxes and favourites come along',
    JSON.stringify(moved1.kept) === JSON.stringify(kept),
    JSON.stringify(moved1.kept)
  );
  await mover.evaluate(() =>
    localStorage.setItem('murmelbahn.inventory', '{"version":1,"sets":{},"corrections":{}}')
  );
  const again = await arrive('/build');
  check(
    'move: a second visit replaces nothing',
    again.kept['murmelbahn.inventory'] === '{"version":1,"sets":{},"corrections":{}}',
    again.kept['murmelbahn.inventory']
  );
  await mover.browserContext().close();
  await pc.context.close();
  await tablet.context.close();
  app.kill();
  backend.close();
}

await browser.close();
for (const f of rendered) rmSync(f, { force: true });
console.log(`\n${passed} passed, ${failures.length} failed`);
if (failures.length) {
  for (const f of failures) console.log(`  - ${f}`);
  process.exit(1);
}
