import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import {
  CELL_RADIUS,
  MARBLE_RADIUS,
  SMALL_STACKER,
  TOWER_STACKERS,
  type Vec3,
  cellCentre,
  exitPoint,
  family,
  isTower,
  layerCells,
  levelHeight,
  marblePath,
  worldSide
} from './geometry';
import type { Scene, SceneResponse, SceneTile } from './types';
import { COLOURS, FAMILY_COLOURS, MARBLE_COLOURS } from './palette';

const TILE_RADIUS = CELL_RADIUS * 0.95;
const MARBLE_SPEED = 10;

function hexPrism(radius: number, height: number): THREE.BufferGeometry {
  const g = new THREE.CylinderGeometry(radius, radius, height, 6, 1);
  g.rotateY(Math.PI / 6);
  g.translate(0, height / 2, 0);
  return g;
}

function halfHexPrism(radius: number, height: number): THREE.BufferGeometry {
  const s = Math.sqrt(3) / 2;
  const shape = new THREE.Shape([
    new THREE.Vector2(radius, 0),
    new THREE.Vector2(radius / 2, s * radius),
    new THREE.Vector2(-radius / 2, s * radius),
    new THREE.Vector2(-radius, 0)
  ]);
  const g = new THREE.ExtrudeGeometry(shape, { depth: height, bevelEnabled: false });
  // Shape y becomes -z, the half towards world side 0.
  g.rotateX(Math.PI / 2);
  g.translate(0, height, 0);
  return g;
}

function ribbon(points: Vec3[], width: number): THREE.BufferGeometry {
  const positions: number[] = [];
  const indices: number[] = [];
  points.forEach((p, i) => {
    const a = points[Math.max(0, i - 1)];
    const b = points[Math.min(points.length - 1, i + 1)];
    let dx = b[0] - a[0];
    let dz = b[2] - a[2];
    const l = Math.hypot(dx, dz) || 1;
    dx /= l;
    dz /= l;
    positions.push(p[0] - dz * width * 0.5, p[1], p[2] + dx * width * 0.5);
    positions.push(p[0] + dz * width * 0.5, p[1], p[2] - dx * width * 0.5);
    if (i > 0) {
      const k = i * 2;
      indices.push(k - 2, k - 1, k, k - 1, k + 1, k);
    }
  });
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  g.setIndex(indices);
  g.computeVertexNormals();
  return g;
}

function curvePoints(a: Vec3, c: Vec3, b: Vec3, steps = 14): Vec3[] {
  const out: Vec3[] = [];
  for (let i = 0; i <= steps; i++) {
    const t = i / steps;
    const u = 1 - t;
    out.push([
      u * u * a[0] + 2 * u * t * c[0] + t * t * b[0],
      u * u * a[1] + 2 * u * t * c[1] + t * t * b[1],
      u * u * a[2] + 2 * u * t * c[2] + t * t * b[2]
    ]);
  }
  return out;
}

class Materials {
  private cache = new Map<string, THREE.Material>();

  standard(colour: number, opts: Partial<THREE.MeshStandardMaterialParameters> = {}) {
    const key = `${colour}:${JSON.stringify(opts)}`;
    let m = this.cache.get(key);
    if (!m) {
      m = new THREE.MeshStandardMaterial({ color: colour, roughness: 0.55, ...opts });
      this.cache.set(key, m);
    }
    return m;
  }

  dispose() {
    this.cache.forEach((m) => m.dispose());
  }
}

/** Builds the static course model, in the save format's coordinates. */
export function buildCourse(scene: Scene, mats: Materials): THREE.Group {
  const group = new THREE.Group();
  const edgeMat = new THREE.LineBasicMaterial({
    color: 0x15201a,
    transparent: true,
    opacity: 0.35
  });

  // Layers
  const plateCells = new Set(
    scene.layers.filter((l) => l.kind === 'BaseLayerPiece').map((l) => `${l.cell[0]},${l.cell[1]}`)
  );
  const slab: THREE.Matrix4[] = [];
  const halfSlab: THREE.Matrix4[] = [];
  const glass: THREE.Matrix4[] = [];
  for (const layer of scene.layers) {
    const { cells, half } = layerCells(layer.kind, layer.cell, plateCells);
    const y = levelHeight(layer.lower);
    const place = (c: [number, number]) => {
      const [x, z] = cellCentre([layer.cell[0] + c[0], layer.cell[1] + c[1]]);
      return new THREE.Matrix4().makeTranslation(x, y, z);
    };
    if (layer.kind === 'BaseLayerPiece' || layer.kind === 'BaseLayer') {
      cells.forEach((c) => slab.push(place(c)));
      half.forEach((c) => halfSlab.push(place(c)));
    } else {
      cells.forEach((c) => glass.push(place(c)));
    }
  }
  const instanced = (geo: THREE.BufferGeometry, mat: THREE.Material, list: THREE.Matrix4[]) => {
    if (list.length === 0) return;
    const mesh = new THREE.InstancedMesh(geo, mat, list.length);
    list.forEach((m, i) => mesh.setMatrixAt(i, m));
    mesh.receiveShadow = true;
    mesh.castShadow = true;
    group.add(mesh);
    return mesh;
  };
  instanced(
    hexPrism(CELL_RADIUS * 0.985, SMALL_STACKER),
    mats.standard(COLOURS.plate, { roughness: 0.8 }),
    slab
  );
  instanced(
    hexPrism(CELL_RADIUS * 0.8, SMALL_STACKER + 0.015),
    mats.standard(COLOURS.plateSlot, { roughness: 0.85 }),
    slab
  );
  instanced(
    halfHexPrism(CELL_RADIUS * 0.985, SMALL_STACKER),
    mats.standard(COLOURS.plate, { roughness: 0.8 }),
    halfSlab
  );
  const glassMesh = instanced(
    hexPrism(CELL_RADIUS * 0.985, SMALL_STACKER),
    mats.standard(COLOURS.glass, {
      transparent: true,
      opacity: 0.38,
      roughness: 0.1,
      metalness: 0
    }),
    glass
  );
  if (glassMesh) glassMesh.castShadow = false;

  // Stacker columns: under tiles and as pillars.
  const large: THREE.Matrix4[] = [];
  const small: THREE.Matrix4[] = [];
  const column = (cell: [number, number], from: number, to: number) => {
    const [x, z] = cellCentre(cell);
    let h = from;
    if ((to - from) % 2 === 1) {
      small.push(new THREE.Matrix4().makeTranslation(x, levelHeight(h), z));
      h += 1;
    }
    for (; h + 2 <= to; h += 2)
      large.push(new THREE.Matrix4().makeTranslation(x, levelHeight(h), z));
  };
  for (const t of scene.tiles) if (t.stackers > 0) column(t.cell, t.level - t.stackers, t.level);
  for (const p of scene.pillars) if (p.upper > p.lower) column(p.cell, p.lower, p.upper);
  const stackerMat = mats.standard(COLOURS.stacker, {
    roughness: 0.3,
    transparent: true,
    opacity: 0.82
  });
  instanced(hexPrism(1.15, 2 * SMALL_STACKER - 0.03), stackerMat, large);
  instanced(hexPrism(1.15, SMALL_STACKER - 0.03), stackerMat, small);

  // Tiles
  const bodyEdges = new THREE.EdgesGeometry(hexPrism(TILE_RADIUS, 1), 30);
  for (const tile of scene.tiles) group.add(buildTile(scene, tile, mats, edgeMat, bodyEdges));

  // Walls and balconies
  for (const wall of scene.walls) {
    const [ax, az] = cellCentre(wall.from);
    const [bx, bz] = cellCentre(wall.to);
    const rows = Math.max(5, ...wall.balconies.map((b) => b.row + 1));
    const bottom = levelHeight(wall.base);
    const height = rows * 2 * SMALL_STACKER + SMALL_STACKER;
    const length = Math.hypot(bx - ax, bz - az);
    const geo = new THREE.BoxGeometry(length, height, 0.35);
    const mesh = new THREE.Mesh(
      geo,
      mats.standard(COLOURS.wall, { transparent: true, opacity: 0.75, roughness: 0.4 })
    );
    mesh.position.set((ax + bx) / 2, bottom + height / 2, (az + bz) / 2);
    mesh.rotation.y = -Math.atan2(bz - az, bx - ax);
    mesh.castShadow = true;
    group.add(mesh);
    for (const b of wall.balconies) {
      const [x, z] = cellCentre(b.cell);
      const m = new THREE.Mesh(
        hexPrism(TILE_RADIUS, SMALL_STACKER),
        mats.standard(COLOURS.balcony)
      );
      m.position.set(x, levelHeight(b.level - 1), z);
      m.castShadow = true;
      m.receiveShadow = true;
      group.add(m);
    }
  }

  // Rails
  for (const rail of scene.rails) {
    const [a, b] = rail.ends.map((e) => e.point);
    if (!a || !b) continue;
    group.add(buildRail(rail.kind, a, b, mats));
  }
  return group;
}

function buildTile(
  scene: Scene,
  tile: SceneTile,
  mats: Materials,
  edgeMat: THREE.LineBasicMaterial,
  bodyEdges: THREE.EdgesGeometry
): THREE.Group {
  const g = new THREE.Group();
  const [cx, cz] = cellCentre(tile.cell);
  const base = levelHeight(tile.level);
  const fam = family(tile.kind);
  const colour = FAMILY_COLOURS[fam];
  const exits = scene.exits[tile.kind] ?? [];

  if (isTower(tile.kind)) {
    const h = TOWER_STACKERS * SMALL_STACKER;
    const m = new THREE.Mesh(
      hexPrism(TILE_RADIUS * 0.9, h),
      mats.standard(COLOURS.stacker, { transparent: true, opacity: 0.55, roughness: 0.25 })
    );
    m.position.set(cx, base, cz);
    m.castShadow = true;
    g.add(m);
    const e = new THREE.LineSegments(
      new THREE.EdgesGeometry(hexPrism(TILE_RADIUS * 0.9, h), 30),
      edgeMat
    );
    e.position.copy(m.position);
    g.add(e);
    return g;
  }

  const low = exits.length ? Math.min(...exits.map((e) => e.height)) : 0.27;
  const high = exits.length ? Math.max(...exits.map((e) => e.height)) : 0.27;
  const top = Math.max(0.3, low + 0.06);
  const body = new THREE.Mesh(
    hexPrism(TILE_RADIUS, top),
    mats.standard(colour, { roughness: 0.45 })
  );
  body.position.set(cx, base, cz);
  body.castShadow = true;
  body.receiveShadow = true;
  g.add(body);
  const edges = new THREE.LineSegments(bodyEdges, edgeMat);
  edges.scale.set(1, top, 1);
  edges.position.copy(body.position);
  g.add(edges);

  if (fam !== 'holder') {
    const tint = new THREE.Color(colour).lerp(new THREE.Color(COLOURS.ivory), 0.55).getHex();
    const cap = new THREE.Mesh(
      hexPrism(TILE_RADIUS * 0.9, 0.02),
      mats.standard(fam === 'track' ? COLOURS.ivory : tint, { roughness: 0.5 })
    );
    cap.position.set(cx, base + top, cz);
    cap.receiveShadow = true;
    g.add(cap);
  }

  // Tall mechanisms get a core up to their highest exit.
  if (high > 1) {
    const core = new THREE.Mesh(
      new THREE.CylinderGeometry(0.8, 1.05, high + 0.25 - top, 18),
      mats.standard(new THREE.Color(colour).lerp(new THREE.Color(COLOURS.ivory), 0.3).getHex(), {
        roughness: 0.35
      })
    );
    core.position.set(cx, base + top + (high + 0.25 - top) / 2, cz);
    core.castShadow = true;
    g.add(core);
  }

  // Grooves: paired sides as curves, remaining exits as spokes to a cup.
  const y = base + top + 0.03;
  const grooveMat = mats.standard(COLOURS.groove, { roughness: 0.7, side: THREE.DoubleSide });
  const paired = new Set<number>();
  for (const [a, b] of scene.grooves[tile.kind] ?? []) {
    paired.add(a);
    paired.add(b);
    const wa = worldSide(a, tile.rotation);
    const wb = worldSide(b, tile.rotation);
    const pts = curvePoints(exitPoint(tile.cell, wa, y), [cx, y, cz], exitPoint(tile.cell, wb, y));
    g.add(new THREE.Mesh(ribbon(pts, 0.55), grooveMat));
  }
  const spokes = [...new Set(exits.map((e) => e.side))].filter((s) => !paired.has(s));
  for (const s of spokes) {
    const p = exitPoint(tile.cell, worldSide(s, tile.rotation), y);
    g.add(new THREE.Mesh(ribbon([p, [cx, y, cz]], 0.55), grooveMat));
  }
  if (spokes.length > 0 || exits.length === 0) {
    const cup = new THREE.Mesh(new THREE.CircleGeometry(0.6, 24), grooveMat);
    cup.rotation.x = -Math.PI / 2;
    cup.position.set(cx, y + 0.002, cz);
    g.add(cup);
  }
  return g;
}

function buildRail(kind: string, a: Vec3, b: Vec3, mats: Materials): THREE.Group {
  const g = new THREE.Group();
  const flex = kind.startsWith('FlexTube');
  const mid: Vec3 = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2];
  let control = mid;
  if (kind !== 'Straight' && kind !== 'Narrow' && kind !== 'Slow') {
    const dx = b[0] - a[0];
    const dz = b[2] - a[2];
    const bend = /Left|L$/.test(kind) ? 1 : /Right|R$/.test(kind) ? -1 : 0;
    control = [
      mid[0] - dz * 0.25 * bend,
      mid[1] - (bend === 0 ? 0.6 : 0),
      mid[2] + dx * 0.25 * bend
    ];
  }
  const curve = new THREE.QuadraticBezierCurve3(
    new THREE.Vector3(...a),
    new THREE.Vector3(...control),
    new THREE.Vector3(...b)
  );
  if (flex) {
    const tube = new THREE.Mesh(
      new THREE.TubeGeometry(curve, 24, 0.55, 12),
      mats.standard(COLOURS.glass, { transparent: true, opacity: 0.4, roughness: 0.1 })
    );
    tube.castShadow = true;
    g.add(tube);
    return g;
  }
  const pts = curve.getPoints(20);
  const offset = (sign: number) =>
    pts.map((p, i) => {
      const q = pts[Math.min(pts.length - 1, i + 1)];
      const r = pts[Math.max(0, i - 1)];
      const dx = q.x - r.x;
      const dz = q.z - r.z;
      const l = Math.hypot(dx, dz) || 1;
      return new THREE.Vector3(
        p.x - (dz / l) * 0.42 * sign,
        p.y + 0.05,
        p.z + (dx / l) * 0.42 * sign
      );
    });
  const railMat = mats.standard(COLOURS.rail, { roughness: 0.3, metalness: 0.4 });
  for (const sign of [1, -1]) {
    const tube = new THREE.Mesh(
      new THREE.TubeGeometry(new THREE.CatmullRomCurve3(offset(sign)), 20, 0.08, 6),
      railMat
    );
    tube.castShadow = true;
    g.add(tube);
  }
  const base = new THREE.Mesh(
    ribbon(
      pts.map((p) => [p.x, p.y - 0.08, p.z] as Vec3),
      0.84
    ),
    mats.standard(COLOURS.rail, { roughness: 0.5, side: THREE.DoubleSide })
  );
  base.castShadow = true;
  g.add(base);
  return g;
}

/** Box around the pieces, leaving out empty plates, in mirrored world space. */
function focusBox(scene: Scene): THREE.Box3 {
  const box = new THREE.Box3();
  const add = (x: number, y: number, z: number) => box.expandByPoint(new THREE.Vector3(x, y, -z));
  for (const t of scene.tiles) {
    const [x, z] = cellCentre(t.cell);
    const top = levelHeight(t.level) + (isTower(t.kind) ? TOWER_STACKERS * SMALL_STACKER : 1);
    add(x - CELL_RADIUS, levelHeight(t.level - t.stackers), z - CELL_RADIUS);
    add(x + CELL_RADIUS, top, z + CELL_RADIUS);
  }
  for (const r of scene.rails) for (const e of r.ends) if (e.point) add(...e.point);
  if (box.isEmpty()) {
    for (const l of scene.layers) {
      const [x, z] = cellCentre(l.cell);
      add(x, 0, z);
      add(x + 6 * CELL_RADIUS, 0, z - 6 * CELL_RADIUS);
    }
  }
  if (box.isEmpty()) box.expandByPoint(new THREE.Vector3(0, 0, 0));
  return box.expandByScalar(1);
}

interface Track {
  mesh: THREE.Mesh;
  points: THREE.Vector3[];
  lengths: number[];
  total: number;
}

export interface CourseView {
  play(): void;
  pause(): void;
  readonly playing: boolean;
  resetCamera(): void;
  dispose(): void;
}

export function webglAvailable(): boolean {
  try {
    const c = document.createElement('canvas');
    return !!(c.getContext('webgl2') || c.getContext('webgl'));
  } catch {
    return false;
  }
}

export function createCourseView(
  container: HTMLElement,
  data: SceneResponse,
  options: { autoplay: boolean; onPlayingChange?: (playing: boolean) => void }
): CourseView {
  const renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.05;
  container.appendChild(renderer.domElement);

  const scene3 = new THREE.Scene();
  scene3.background = new THREE.Color(COLOURS.felt);
  const mats = new Materials();

  // The app shows courses mirrored relative to the save format's axes.
  const world = new THREE.Group();
  world.scale.z = -1;
  scene3.add(world);
  const course = buildCourse(data.scene, mats);
  world.add(course);

  const box = focusBox(data.scene);
  const size = box.getSize(new THREE.Vector3());
  const centre = box.getCenter(new THREE.Vector3());
  const radius = Math.max(size.x, size.z, size.y, 10) * 0.5;

  const floor = new THREE.Mesh(
    new THREE.PlaneGeometry(radius * 12, radius * 12),
    mats.standard(COLOURS.felt, { roughness: 1 })
  );
  floor.rotation.x = -Math.PI / 2;
  floor.position.set(centre.x, box.min.y - 0.01, centre.z);
  floor.receiveShadow = true;
  scene3.add(floor);

  scene3.add(new THREE.HemisphereLight(0xfff4e2, 0x1d3a2c, 1.3));
  const sun = new THREE.DirectionalLight(0xfff1dc, 2.4);
  sun.position.set(centre.x - radius * 0.8, centre.y + radius * 1.6, centre.z + radius * 0.9);
  sun.target.position.copy(centre);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  const sc = sun.shadow.camera;
  sc.left = sc.bottom = -radius * 1.4;
  sc.right = sc.top = radius * 1.4;
  sc.near = 1;
  sc.far = radius * 6;
  sun.shadow.bias = -0.0005;
  sun.shadow.normalBias = 0.03;
  scene3.add(sun, sun.target);

  const camera = new THREE.PerspectiveCamera(36, 1, 0.5, radius * 20);
  const controls = new OrbitControls(camera, renderer.domElement);
  controls.enableDamping = true;
  controls.maxPolarAngle = Math.PI * 0.47;
  controls.minDistance = 6;
  controls.maxDistance = radius * 6;

  const resetCamera = () => {
    // Distance at which the bounding sphere fits the narrower field of view.
    const sphere = box.getBoundingSphere(new THREE.Sphere());
    const vfov = THREE.MathUtils.degToRad(camera.fov);
    const hfov = 2 * Math.atan(Math.tan(vfov / 2) * camera.aspect);
    const d = (sphere.radius * 0.75) / Math.sin(Math.min(vfov, hfov) / 2);
    const dir = new THREE.Vector3(0.38, 0.72, 0.58).normalize();
    camera.position.copy(sphere.center).addScaledVector(dir, d);
    controls.target.copy(centre);
    controls.update();
  };
  resetCamera();

  // Marbles and their routes
  const tracks: Track[] = [];
  data.marbles.forEach((marble, i) => {
    const path = marblePath(data.scene, marble);
    if (path.length < 2) return;
    const colour = MARBLE_COLOURS[i % MARBLE_COLOURS.length];
    const points = path.map((p) => new THREE.Vector3(...p));
    const route = new THREE.Mesh(
      new THREE.TubeGeometry(
        new THREE.CatmullRomCurve3(points, false, 'catmullrom', 0.1),
        points.length * 3,
        0.16,
        8
      ),
      new THREE.MeshBasicMaterial({ color: colour, transparent: true, opacity: 0.8 })
    );
    world.add(route);
    const mesh = new THREE.Mesh(
      new THREE.SphereGeometry(MARBLE_RADIUS, 32, 16),
      new THREE.MeshPhysicalMaterial({
        color: colour,
        roughness: 0.12,
        clearcoat: 1,
        clearcoatRoughness: 0.05
      })
    );
    mesh.castShadow = true;
    mesh.position.copy(points[0]);
    world.add(mesh);
    const lengths = [0];
    for (let k = 1; k < points.length; k++)
      lengths.push(lengths[k - 1] + points[k].distanceTo(points[k - 1]));
    tracks.push({ mesh, points, lengths, total: lengths[lengths.length - 1] });
  });

  let playing = false;
  let distance = 0;
  let restartAt = 0;
  let last = performance.now();
  let needsRender = true;
  controls.addEventListener('change', () => (needsRender = true));

  const place = () => {
    for (const t of tracks) {
      const d = Math.min(distance, t.total);
      let k = 1;
      while (k < t.lengths.length - 1 && t.lengths[k] < d) k++;
      const span = t.lengths[k] - t.lengths[k - 1] || 1;
      t.mesh.position.lerpVectors(t.points[k - 1], t.points[k], (d - t.lengths[k - 1]) / span);
    }
  };

  const resize = () => {
    const w = container.clientWidth;
    const h = container.clientHeight;
    renderer.setSize(w, h, false);
    camera.aspect = w / Math.max(h, 1);
    camera.updateProjectionMatrix();
    needsRender = true;
  };
  const observer = new ResizeObserver(resize);
  observer.observe(container);
  resize();
  resetCamera();

  let frame = 0;
  const loop = (now: number) => {
    frame = requestAnimationFrame(loop);
    const dt = Math.min(0.05, (now - last) / 1000);
    last = now;
    if (playing && tracks.length) {
      const longest = Math.max(...tracks.map((t) => t.total));
      if (restartAt) {
        if (now >= restartAt) {
          restartAt = 0;
          distance = 0;
        }
      } else {
        distance += MARBLE_SPEED * dt;
        if (distance >= longest) restartAt = now + 1200;
      }
      place();
      needsRender = true;
    }
    if (controls.update() || needsRender) {
      renderer.render(scene3, camera);
      needsRender = false;
    }
  };
  frame = requestAnimationFrame(loop);

  const setPlaying = (value: boolean) => {
    playing = value && tracks.length > 0;
    options.onPlayingChange?.(playing);
  };
  if (options.autoplay) {
    distance = Math.max(0, ...tracks.map((t) => t.total)) * 0.35;
    place();
    setPlaying(true);
  }

  return {
    play: () => setPlaying(true),
    pause: () => setPlaying(false),
    get playing() {
      return playing;
    },
    resetCamera,
    dispose() {
      cancelAnimationFrame(frame);
      observer.disconnect();
      controls.dispose();
      scene3.traverse((o) => {
        if (o instanceof THREE.Mesh || o instanceof THREE.LineSegments) o.geometry.dispose();
      });
      mats.dispose();
      renderer.dispose();
      renderer.domElement.remove();
    }
  };
}
