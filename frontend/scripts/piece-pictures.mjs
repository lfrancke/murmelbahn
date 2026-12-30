// Draws the picture of every piece with the site's own 3D models and writes
// them to static/pieces/, and without a ground to static/pieces/small/, from
// which the set pictures are put together. Run after changing a model or adding a piece:
//
//   npm run pieces:pictures [KIND]...
//
// Needs Chrome, see CHROME_PATH.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import puppeteer from 'puppeteer-core';
import { createServer } from 'vite';

const FE = join(dirname(fileURLToPath(import.meta.url)), '..');
const OUT = join(FE, 'static', 'pieces');
const MODELS = join(FE, 'src', 'lib', 'scene', 'models');
const CHROME = process.env.CHROME_PATH ?? '/opt/google/chrome/chrome';
const data = (name) => JSON.parse(readFileSync(join(FE, '..', 'data', name), 'utf8'));
const tiles = data('tiles.json');
const flow = data('tile_flow.json');
const catches = data('tile_catches.json');
const demos = data('piece_demos.json');

const empty = { layers: [], tiles: [], pillars: [], walls: [], rails: [], connectors: [] };
const tile = (kind, extra = {}) => ({
  kind,
  cell: [0, 0],
  level: 0,
  stackers: 0,
  rotation: 0,
  retainer: null,
  holder: 0,
  ...extra
});

function grooves(kind) {
  const list = catches[kind]?.transitions ?? flow[kind]?.transitions ?? [];
  const pairs = list
    .filter((t) => typeof t.from === 'number' && typeof t.to === 'number' && t.from !== t.to)
    .map((t) => [Math.min(t.from, t.to), Math.max(t.from, t.to)]);
  return [...new Map(pairs.map((p) => [p.join(), p])).values()];
}

const RADIUS = 2.5;
const point = ([q, r], side, y) => {
  const centre = (a, b) => [1.5 * RADIUS * a, RADIUS * Math.sqrt(3) * (b + a / 2)];
  const [dq, dr] = [
    [0, -1],
    [1, -1],
    [1, 0],
    [0, 1],
    [-1, 1],
    [-1, 0]
  ][((side % 6) + 6) % 6];
  const [cx, cz] = centre(q, r);
  const [nx, nz] = centre(q + dq, r + dr);
  const along = 2.1 / (RADIUS * Math.sqrt(3));
  return [cx + (nx - cx) * along, y, cz + (nz - cz) * along];
};

const layer = (kind) => [{ id: 0, kind, cell: [0, 0], lower: -1, upper: 0 }];
const wall = (length, balconies = []) => ({
  ...empty,
  tiles: [tile('StackerTowerClosed'), tile('StackerTowerClosed', { cell: [0, -length] })],
  walls: [{ from: [0, 0], to: [0, -length], base: 0, balconies }]
});

/** Parts that are no tile and no rail with a demo. */
const PARTS = {
  Stacker: { ...empty, pillars: [{ cell: [0, 0], lower: 0, upper: 2 }] },
  StackerSmall: { ...empty, pillars: [{ cell: [0, 0], lower: 0, upper: 1 }] },
  // A plate nothing stands on is drawn faded.
  BaseLayer: {
    ...empty,
    layers: layer('BaseLayerPiece'),
    tiles: [tile('Curve', { cell: [3, -3] })]
  },
  LightStacker: { ...empty, pillars: [{ cell: [0, 0], lower: 0, upper: 2 }] },
  LightStackerSmall: { ...empty, pillars: [{ cell: [0, 0], lower: 0, upper: 1 }] },
  LargeClearLayer: { ...empty, layers: layer('LargeLayer') },
  SmallClearLayer: { ...empty, layers: layer('SmallLayer') },
  WallSmall: wall(2),
  WallMedium: wall(3),
  WallLarge: wall(4),
  Balcony: wall(3, [
    { id: 1, cell: [1, -2], wall_cell: [0, -1], column: 1, row: 2, east: true, level: 6 }
  ]),
  BasicOpen: { ...empty, tiles: [tile('BasicOpen')] },
  BasicClosed: { ...empty, tiles: [tile('BasicClosed')] },
  BasicStraight: { ...empty, tiles: [tile('BasicStraight')] }
};

/** Pieces with something high, turned so that their front is seen. */
const TURNED = /^(Bridge|Lever|Dynamo|TurboLift|VerticalCannon.*)$/;

function sceneOf(kind) {
  let scene;
  const demo = demos[kind];
  if (PARTS[kind]) scene = PARTS[kind];
  else if (demo?.rails) {
    const r = demo.rails[0];
    if (kind === demo.tiles[0].kind) scene = { ...empty, tiles: [tile(kind)] };
    else {
      const end = (t, side) => {
        const at = demo.tiles[t];
        const cell = at.cell;
        return { cell, side, point: point(cell, side, at.level * 0.36 + 0.27) };
      };
      scene = {
        ...empty,
        rails: [
          { kind: r.kind, length: null, ends: [end(r.from, r.from_side), end(r.to, r.to_side)] }
        ]
      };
    }
  } else if (kind === 'ZiplineStart') {
    const placed = demo.tiles
      .slice(0, 2)
      .map((t) => tile(t.kind, { cell: t.cell, rotation: t.rotation }));
    scene = { ...empty, tiles: placed, ropes: [{ start: 0, end: 1 }] };
  } else if (tiles[kind] || existsSync(join(MODELS, `${kind}.bin`)))
    scene = { ...empty, tiles: [tile(kind, { rotation: TURNED.test(kind) ? 3 : 0 })] };
  else return null;
  const kinds = [...new Set(scene.tiles.map((t) => t.kind))];
  return {
    version: 11,
    ...scene,
    exits: Object.fromEntries(kinds.map((k) => [k, tiles[k]?.exits ?? []])),
    grooves: Object.fromEntries(kinds.map((k) => [k, grooves(k)]))
  };
}

const server = await createServer({
  root: FE,
  configFile: false,
  logLevel: 'error',
  resolve: { alias: { $lib: join(FE, 'src', 'lib') } },
  server: { port: 5198, host: '127.0.0.1' },
  appType: 'custom'
});
server.middlewares.use('/picture', (_req, res) => {
  res.setHeader('content-type', 'text/html');
  res.end(`<!doctype html><style>body{margin:0;background:#0f7282}.clear{background:none}#v{width:480px;height:360px}
    canvas{display:block;width:100%;height:100%}</style><div id="v"></div>
    <script type="module">
      import { createCourseView } from '/src/lib/scene/render.ts';
      import { loadModels } from '/src/lib/scene/models.ts';
      let view;
      window.draw = async (scene) => {
        await loadModels(scene);
        view?.dispose();
        view = createCourseView(document.getElementById('v'), { code: '', title: '', scene, marbles: [] },
          { autoplay: false, transparent: true, closeUp: true });
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      };
      window.ready = true;
    </script>`);
});
await server.listen();

const browser = await puppeteer.launch({
  executablePath: CHROME,
  pipe: true,
  args: [
    '--no-sandbox',
    '--ozone-platform=headless',
    '--use-angle=swiftshader',
    '--use-gl=angle',
    '--enable-unsafe-swiftshader'
  ]
});
const page = await browser.newPage();
page.on('pageerror', (e) => console.error(e.message));
await page.setViewport({ width: 480, height: 360 });
await page.goto('http://127.0.0.1:5198/picture');
await page.waitForFunction('window.ready');

const info = await server.ssrLoadModule('/src/lib/piece-info.ts');
const only = process.argv.slice(2);
const kinds = info.PIECES.flatMap((p) => p.variants.map((v) => v.kind)).filter(
  (k) => !only.length || only.includes(k)
);
const SMALL = join(OUT, 'small');
mkdirSync(SMALL, { recursive: true });
let bytes = 0;
for (const kind of kinds) {
  const scene = sceneOf(kind);
  if (!scene) {
    console.error(`${kind}: nothing to draw`);
    continue;
  }
  await page.evaluate((s) => window.draw(s), scene);
  const file = await page.screenshot({ type: 'webp', quality: 82 });
  writeFileSync(join(OUT, `${kind}.webp`), file);
  bytes += file.length;
  await page.evaluate(() => document.body.classList.add('clear'));
  await page.setViewport({ width: 480, height: 360, deviceScaleFactor: 0.5 });
  const small = await page.screenshot({ type: 'webp', quality: 60, omitBackground: true });
  writeFileSync(join(SMALL, `${kind}.webp`), small);
  bytes += small.length;
  await page.evaluate(() => document.body.classList.remove('clear'));
  await page.setViewport({ width: 480, height: 360 });
}
console.log(`${kinds.length} pictures, ${Math.round(bytes / 1024)} KB`);
await browser.close();
await server.close();
