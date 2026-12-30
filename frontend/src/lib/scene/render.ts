import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { RoomEnvironment } from 'three/examples/jsm/environments/RoomEnvironment.js';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import {
  CELL_RADIUS,
  EXIT_DISTANCE,
  MARBLE_RADIUS,
  SMALL_STACKER,
  TOWER_STACKERS,
  arcPoints,
  type Vec3,
  cellCentre,
  exitPoint,
  family,
  isTower,
  layerCells,
  levelHeight,
  localSide,
  marbleWay,
  trampolineMat,
  sideDirection,
  worldSide,
  zipMastTop
} from './geometry';
import type { Scene, SceneExit, SceneResponse, SceneTile } from './types';
import { COLOURS, FAMILY_COLOURS, LIGHT_COLOURS, MARBLE_COLOURS, type Palette } from './palette';
import { loadModels, loadedModels, STRAIGHT_RAILS, type Model, type Role } from './models';
import { pieceLabel } from './names';
import type { BuildStep } from './steps';
import {
  LINK_LENGTH,
  linkAngles,
  linkTo,
  movingParts,
  poseOf,
  type Move,
  type Part
} from './movement';
import { progress, reached, timing, type Rolling, type Timing } from './timing';
import { levelFor, levelsOf, railHeight, wayHeights, type Cut, type Follow } from './levels';
import { PIECE, Slice, column as standingAt, mark, type Look, type Piece } from './slice';

const TILE_RADIUS = CELL_RADIUS * 0.94;
const MARBLE_SPEED = 10;
/** Distance between one marble arriving and the next leaving the same start. */
const MARBLE_GAP = 6;
const GROOVE_WIDTH = 0.62;
/** Height of a plain tile, as tools/tiles builds it. */
const TILE_TOP = 0.72;
/** Between the middles of two neighbouring cells. */
const CELL_STEP = CELL_RADIUS * Math.sqrt(3);

function hexPrism(radius: number, height: number): THREE.BufferGeometry {
  const g = new THREE.CylinderGeometry(radius, radius, height, 6, 1);
  g.rotateY(Math.PI / 6);
  g.translate(0, height / 2, 0);
  return g;
}

function hexShape(radius: number): THREE.Shape {
  return new THREE.Shape(
    Array.from({ length: 6 }, (_, i) => {
      const a = (Math.PI / 3) * i;
      return new THREE.Vector2(radius * Math.cos(a), radius * Math.sin(a));
    })
  );
}

/** Flat hexagonal ring lying on the ground plane, `height` thick. */
function hexRing(outer: number, inner: number, height: number): THREE.BufferGeometry {
  const shape = hexShape(outer);
  shape.holes.push(new THREE.Path(hexShape(inner).getPoints()));
  const g = new THREE.ExtrudeGeometry(shape, { depth: height, bevelEnabled: false });
  g.rotateX(-Math.PI / 2);
  return g;
}

/**
 * Flat hexagonal ring facing up, `lift` above the origin: twelve triangles
 * where an extruded ring with a hole needs about fifty. Used for thin rims
 * whose sides nobody sees.
 */
function flatRing(outer: number, inner: number, lift: number): THREE.BufferGeometry {
  const corner = (r: number, i: number) => {
    const a = (Math.PI / 3) * i;
    return [r * Math.cos(a), lift, -r * Math.sin(a)];
  };
  const positions: number[] = [];
  for (let i = 0; i < 6; i++) {
    const o0 = corner(outer, i);
    const o1 = corner(outer, i + 1);
    const i0 = corner(inner, i);
    const i1 = corner(inner, i + 1);
    positions.push(...o0, ...o1, ...i1, ...o0, ...i1, ...i0);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  g.computeVertexNormals();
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

function ribbon(points: Vec3[], width: number, offset = 0): THREE.BufferGeometry {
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
    const lo = offset - width / 2;
    const hi = offset + width / 2;
    positions.push(p[0] - dz * lo, p[1], p[2] + dx * lo);
    positions.push(p[0] - dz * hi, p[1], p[2] + dx * hi);
    if (i > 0) {
      const k = i * 2;
      indices.push(k - 2, k, k - 1, k - 1, k, k + 1);
    }
  });
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  g.setIndex(indices);
  g.computeVertexNormals();
  return g;
}

function lighten(colour: number, amount: number): number {
  return new THREE.Color(colour).lerp(new THREE.Color(0xffffff), amount).getHex();
}

class Materials {
  private cache = new Map<string, THREE.Material>();

  /** What shiny materials reflect. */
  environment: THREE.Texture | null = null;

  constructor(
    readonly c: Palette = COLOURS,
    /** Hides pieces of a course that can be cut. */
    readonly slice: Slice | null = null
  ) {}

  /** Where two stackers of a column meet. */
  readonly seam = this.sliced(
    new THREE.LineBasicMaterial({ color: 0x9aa3a8, transparent: true, opacity: 0.55 })
  );

  /** What is left of a hidden piece. */
  readonly outline = this.sliced(
    new THREE.LineBasicMaterial({
      color: 0xffffff,
      transparent: true,
      opacity: 0.32,
      depthWrite: false
    }),
    'outline'
  );

  sliced<T extends THREE.Material>(mat: T, look?: Look): T {
    return this.slice ? this.slice.apply(mat, look) : mat;
  }

  shiny(colour: number, opts: Partial<THREE.MeshStandardMaterialParameters> = {}) {
    return this.standard(colour, { envMap: this.environment, envMapIntensity: 0.18, ...opts });
  }

  standard(colour: number, opts: Partial<THREE.MeshStandardMaterialParameters> = {}) {
    const key = `${colour}:${JSON.stringify({ ...opts, envMap: !!opts.envMap })}`;
    let m = this.cache.get(key);
    if (!m) {
      m = this.sliced(new THREE.MeshStandardMaterial({ color: colour, roughness: 0.55, ...opts }));
      this.cache.set(key, m);
    }
    return m as THREE.MeshStandardMaterial;
  }

  dispose() {
    this.cache.forEach((m) => m.dispose());
    this.seam.dispose();
    this.outline.dispose();
    this.slice?.dispose();
  }
}

/**
 * Collects geometry per material and merges it into one mesh each, so a
 * course with hundreds of tiles costs a handful of draw calls.
 */
class Batch {
  private parts = new Map<THREE.Material, THREE.BufferGeometry[]>();
  private lines: THREE.BufferGeometry[] = [];
  private seamLines: THREE.BufferGeometry[] = [];
  private noShadow = new Set<THREE.Material>();
  /** The piece the shapes added next are part of. */
  piece: Piece = [0, 0, 0];

  constructor(private slice: Slice | null) {}

  add(geo: THREE.BufferGeometry, mat: THREE.Material, at?: THREE.Matrix4, castShadow = true) {
    let g = geo.index ? geo.toNonIndexed() : geo.clone();
    g.deleteAttribute('uv');
    if (!g.getAttribute('normal')) g.computeVertexNormals();
    if (at) g = g.applyMatrix4(at);
    if (this.slice) mark(g, this.piece);
    if (!castShadow) this.noShadow.add(mat);
    const list = this.parts.get(mat) ?? [];
    list.push(g);
    this.parts.set(mat, list);
  }

  /** Adds lines as they are. */
  outline(geo: THREE.BufferGeometry, at?: THREE.Matrix4) {
    const g = geo.clone();
    if (at) g.applyMatrix4(at);
    if (this.slice) mark(g, this.piece);
    this.lines.push(g);
  }

  /** The lines alone, not drawn before something is hidden. */
  outlined(mat: THREE.LineBasicMaterial): THREE.LineSegments | null {
    const merged = this.lines.length ? mergeGeometries(this.lines) : null;
    this.lines.forEach((g) => g.dispose());
    if (!merged) return null;
    const lines = new THREE.LineSegments(merged, mat);
    lines.visible = false;
    return lines;
  }

  /** Hexagon outlines of radius `r` around (x, z) at each height in `ys`. */
  seams(x: number, z: number, r: number, ys: number[]) {
    const positions: number[] = [];
    for (const y of ys) {
      for (let i = 0; i < 6; i++) {
        const a0 = (Math.PI / 3) * i;
        const a1 = a0 + Math.PI / 3;
        positions.push(x + r * Math.cos(a0), y, z - r * Math.sin(a0));
        positions.push(x + r * Math.cos(a1), y, z - r * Math.sin(a1));
      }
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
    if (this.slice) {
      mark(g, [x, z, 0]);
      const heights = g.getAttribute(PIECE);
      for (let i = 0; i < heights.count; i++)
        heights.setZ(i, ys[Math.floor(i / 12)] / SMALL_STACKER);
    }
    this.seamLines.push(g);
  }

  edges(geo: THREE.BufferGeometry, at: THREE.Matrix4) {
    const g = new THREE.EdgesGeometry(geo, 30).applyMatrix4(at);
    if (this.slice) mark(g, this.piece);
    this.lines.push(g);
  }

  flush(group: THREE.Group, edgeMat: THREE.LineBasicMaterial, seamMat: THREE.LineBasicMaterial) {
    for (const [mat, list] of this.parts) {
      const merged = mergeGeometries(list);
      list.forEach((g) => g.dispose());
      if (!merged) continue;
      const mesh = new THREE.Mesh(merged, mat);
      mesh.castShadow = !this.noShadow.has(mat);
      mesh.receiveShadow = true;
      if (this.slice) mesh.customDepthMaterial = this.slice.depth;
      group.add(mesh);
    }
    if (this.lines.length) {
      const merged = mergeGeometries(this.lines);
      this.lines.forEach((g) => g.dispose());
      if (merged) group.add(new THREE.LineSegments(merged, edgeMat));
    }
    if (this.seamLines.length) {
      const merged = mergeGeometries(this.seamLines);
      this.seamLines.forEach((g) => g.dispose());
      if (merged) group.add(new THREE.LineSegments(merged, seamMat));
    }
  }
}

const modelGeometry = new WeakMap<Model, Map<Role, THREE.BufferGeometry>[]>();

/** A model's shapes per role, at one of its levels of detail. */
function geometryOf(model: Model, level: number): Map<Role, THREE.BufferGeometry> {
  let levels = modelGeometry.get(model);
  if (!levels) {
    levels = model.levels.map(
      (parts) =>
        new Map(
          parts.map((p) => {
            const g = new THREE.BufferGeometry();
            g.setAttribute('position', new THREE.BufferAttribute(p.positions, 3));
            g.setAttribute('normal', new THREE.BufferAttribute(p.normals, 3));
            g.setIndex(new THREE.BufferAttribute(p.index, 1));
            return [p.role, g] as const;
          })
        )
    );
    modelGeometry.set(model, levels);
  }
  return levels[level];
}

/** Collects the pieces drawn from models. */
class Crowd {
  private groups = new Map<string, Placed & { mat: THREE.Material; shadow: boolean }>();
  /** The piece the parts added next belong to. */
  piece: Piece = [0, 0, 0];

  constructor(
    readonly models: Map<string, Model>,
    /** The level of detail in use. */
    readonly level: number,
    /** Outlines for print, where shading alone does not separate pieces. */
    private outlines: Batch | null,
    private slice: Slice | null
  ) {}

  private moving = new Map<string, Moving>();

  /** Adds a part that `Moving.pose` can turn or push later. */
  move(part: Part, tile: number, at: THREE.Matrix4, looks: Record<Role, () => THREE.Material>) {
    let group = this.moving.get(part.model);
    if (!group) {
      group = new Moving(geometryOf(this.models.get(part.model)!, this.level), looks, this.slice);
      this.moving.set(part.model, group);
    }
    group.add(tile, part, at, this.piece);
    if (this.outlines)
      for (const g of geometryOf(this.models.get(part.model)!, 1).values())
        this.outlines.edges(g, at.clone().multiply(standing(part, [], 0)));
  }

  has(name: string): boolean {
    return this.models.has(name);
  }

  add(
    name: string,
    at: THREE.Matrix4,
    paint: (role: Role) => THREE.Material,
    { shadow = true, outline = true } = {}
  ) {
    const model = this.models.get(name)!;
    for (const [role, geometry] of geometryOf(model, this.level)) {
      const mat = paint(role);
      const key = `${name}:${role}:${mat.id}`;
      let group = this.groups.get(key);
      if (!group) this.groups.set(key, (group = { geometry, mat, at: [], pieces: [], shadow }));
      group.at.push(at);
      group.pieces.push(this.piece);
    }
    if (this.outlines && outline)
      for (const g of geometryOf(model, model.levels.length - 1).values())
        this.outlines.edges(g, at);
  }

  /** One mesh per material, however many kinds of pieces there are. */
  flush(group: THREE.Group): Moving[] {
    for (const part of this.moving.values()) part.flush(group);
    const byMat = new Map<THREE.Material, { shadow: boolean; list: Placed[] }>();
    for (const { mat, shadow, ...shapes } of this.groups.values()) {
      const entry = byMat.get(mat) ?? { shadow, list: [] };
      entry.list.push(shapes);
      byMat.set(mat, entry);
    }
    for (const [mat, { shadow, list }] of byMat) {
      const mesh = new THREE.Mesh(placed(list, !!this.slice), mat);
      mesh.castShadow = shadow;
      mesh.receiveShadow = true;
      if (this.slice) mesh.customDepthMaterial = this.slice.depth;
      group.add(mesh);
    }
    return [...this.moving.values()];
  }
}

/** Where a part stands on its piece at `now`. */
function standing(part: Part, moves: Move[], now: number): THREE.Matrix4 {
  const [x, y, z] = part.pivot;
  if (part.motion === 'link') {
    const m = new THREE.Matrix4().makeTranslation(x, y, z);
    linkAngles(part, moves, now)
      .slice(0, part.index + 1)
      .forEach((angle, i) => {
        if (i) m.multiply(new THREE.Matrix4().makeTranslation(0, 0, -LINK_LENGTH * part.stretch));
        m.multiply(new THREE.Matrix4().makeRotationX(angle));
      });
    return m.multiply(new THREE.Matrix4().makeScale(1, 1, part.stretch));
  }
  const { angle, lift, stretch } = poseOf(part, moves, now);
  const m = new THREE.Matrix4().makeTranslation(x, y + lift, z);
  if (part.motion !== 'arm')
    return m
      .multiply(new THREE.Matrix4().makeRotationY(angle))
      .multiply(new THREE.Matrix4().makeScale(1, stretch, 1));
  return m
    .multiply(new THREE.Matrix4().makeRotationY((-part.side * Math.PI) / 3))
    .multiply(new THREE.Matrix4().makeRotationX(angle));
}

/** The moving parts of one kind, drawn together. */
class Moving {
  private spots: { tile: number; part: Part; at: THREE.Matrix4; piece: Piece }[] = [];
  private meshes: THREE.InstancedMesh[] = [];

  constructor(
    private shapes: Map<Role, THREE.BufferGeometry>,
    private looks: Record<Role, () => THREE.Material>,
    private slice: Slice | null
  ) {}

  add(tile: number, part: Part, at: THREE.Matrix4, piece: Piece) {
    this.spots.push({ tile, part, at, piece });
  }

  flush(group: THREE.Group) {
    for (const [role, g] of this.shapes) {
      const mesh = new THREE.InstancedMesh(g.clone(), this.looks[role](), this.spots.length);
      if (this.slice) {
        const pieces = new Float32Array(this.spots.flatMap((s) => s.piece));
        mesh.geometry.setAttribute(PIECE, new THREE.InstancedBufferAttribute(pieces, 3));
        mesh.customDepthMaterial = this.slice.depth;
      }
      mesh.castShadow = role !== 'clear';
      mesh.receiveShadow = true;
      // Its parts leave the space they had when it was made.
      mesh.frustumCulled = false;
      this.meshes.push(mesh);
      group.add(mesh);
    }
    this.spots.forEach((_, i) => this.put(i, [], 0));
  }

  private put(i: number, moves: Move[], now: number) {
    const { part, at } = this.spots[i];
    const m = at.clone().multiply(standing(part, moves, now));
    for (const mesh of this.meshes) mesh.setMatrixAt(i, m);
  }

  /** Puts every part a marble comes to where it is at `now`. */
  pose(moves: Map<number, Move[]>, now: number) {
    let changed = false;
    this.spots.forEach(({ tile }, i) => {
      const own = moves.get(tile);
      if (!own) return;
      this.put(i, own, now);
      changed = true;
    });
    if (changed) for (const mesh of this.meshes) mesh.instanceMatrix.needsUpdate = true;
  }
}

interface Placed {
  geometry: THREE.BufferGeometry;
  at: THREE.Matrix4[];
  /** What each one is part of. */
  pieces: Piece[];
}

/** All of `groups` placed and put into one shape. */
function placed(groups: Placed[], marked: boolean): THREE.BufferGeometry {
  let points = 0;
  let corners = 0;
  for (const { geometry, at } of groups) {
    points += geometry.getAttribute('position').count * at.length;
    corners += geometry.index!.count * at.length;
  }
  const positions = new Float32Array(points * 3);
  const normals = new Float32Array(points * 3);
  const index = new Uint32Array(corners);
  const owners = marked ? new Float32Array(points * 3) : null;
  let p = 0;
  let c = 0;
  for (const { geometry, at, pieces } of groups) {
    const from = geometry.getAttribute('position').array;
    const normal = geometry.getAttribute('normal').array;
    const order = geometry.index!.array;
    for (const [n, { elements: m }] of at.entries()) {
      const first = p / 3;
      if (owners) for (let i = 0; i < from.length; i += 3) owners.set(pieces[n], p + i);
      for (let i = 0; i < from.length; i += 3, p += 3) {
        const [x, y, z] = [from[i], from[i + 1], from[i + 2]];
        positions[p] = m[0] * x + m[4] * y + m[8] * z + m[12];
        positions[p + 1] = m[1] * x + m[5] * y + m[9] * z + m[13];
        positions[p + 2] = m[2] * x + m[6] * y + m[10] * z + m[14];
        // Pieces are only turned, and rails hardly slanted, so the matrix
        // does for the normals too.
        const [u, v, w] = [normal[i], normal[i + 1], normal[i + 2]];
        normals[p] = m[0] * u + m[4] * v + m[8] * w;
        normals[p + 1] = m[1] * u + m[5] * v + m[9] * w;
        normals[p + 2] = m[2] * u + m[6] * v + m[10] * w;
      }
      for (let i = 0; i < order.length; i++) index[c++] = first + order[i];
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(positions, 3));
  g.setAttribute('normal', new THREE.BufferAttribute(normals, 3));
  if (owners) g.setAttribute(PIECE, new THREE.BufferAttribute(owners, 3));
  g.setIndex(new THREE.BufferAttribute(index, 1));
  return g;
}

/** Courses with more track pieces than this use the light models. */
const DETAILED_PIECES = 160;
/** More stackers than this are drawn as plain columns. */
const DETAILED_STACKERS = 700;

const at = (x: number, y: number, z: number) => new THREE.Matrix4().makeTranslation(x, y, z);

export interface Built {
  group: THREE.Group;
  /** One invisible instance per tile, for picking; instance id = tile id. */
  pick: THREE.InstancedMesh;
  /** Height of every tile's shape above its underside, in world units. */
  heights: number[];
  moving: Moving[];
  /** Outlines of hidden pieces, in a course that can be cut. */
  outline: THREE.LineSegments | null;
}

/** Builds the static course model, in the save format's coordinates. */
/** Indices of the pieces to build; everything when absent. */
export interface PieceFilter {
  layers: Set<number>;
  tiles: Set<number>;
  pillars: Set<number>;
  walls: Set<number>;
  rails: Set<number>;
}

export function buildCourse(
  scene: Scene,
  mats: Materials,
  only?: PieceFilter,
  /** Draws pieces from these; without them every piece is a simple shape. */
  models: Map<string, Model> | null = null,
  outlines = false
): Built {
  const group = new THREE.Group();
  const batch = new Batch(mats.slice);
  const crowd = models
    ? new Crowd(
        models,
        scene.tiles.length > DETAILED_PIECES ? 1 : 0,
        outlines ? batch : null,
        mats.slice
      )
    : null;
  /** Everything added from here on is part of this piece. */
  const partOf = (piece: Piece) => {
    batch.piece = piece;
    if (crowd) crowd.piece = piece;
  };
  const ghosts = new Batch(mats.slice);
  const hexagon = new THREE.BufferGeometry().setFromPoints(
    Array.from({ length: 12 }, (_, i) => {
      const a = (Math.PI / 3) * Math.ceil(i / 2);
      return new THREE.Vector3(TILE_RADIUS * Math.cos(a), 0, TILE_RADIUS * Math.sin(a));
    })
  );
  const edgeMat = mats.sliced(
    new THREE.LineBasicMaterial({
      color: mats.c.edge,
      transparent: true,
      opacity: mats.c.edgeOpacity
    })
  );

  // Base plates are one dark sheet with recessed slots. Plates nothing stands
  // on are faded so a small course on many plates still reads.
  const plateCells = new Set(
    scene.layers.filter((l) => l.kind === 'BaseLayerPiece').map((l) => `${l.cell[0]},${l.cell[1]}`)
  );
  const used = new Set(scene.tiles.map((t) => t.holder));
  const plateMat = mats.standard(mats.c.plate, { roughness: 0.85 });
  const rimMat = mats.standard(mats.c.plateRim, { roughness: 0.8 });
  const slotMat = mats.standard(mats.c.plateSlot, { roughness: 0.9 });
  const fadedPlate = mats.standard(mats.c.plate, {
    roughness: 0.85,
    transparent: true,
    opacity: 0.35
  });
  const glassMat = mats.standard(mats.c.glass, {
    transparent: true,
    opacity: 0.32,
    roughness: 0.08
  });
  const glassEdge = mats.standard(mats.c.glass, {
    roughness: 0.2,
    transparent: true,
    opacity: 0.7
  });
  const sheet = hexPrism(CELL_RADIUS * 1.001, SMALL_STACKER);
  const slot = flatRing(CELL_RADIUS * 0.84, CELL_RADIUS * 0.78, 0.02);
  const half = halfHexPrism(CELL_RADIUS * 1.001, SMALL_STACKER);
  for (const [li, layer] of scene.layers.entries()) {
    if (only && !only.layers.has(li)) continue;
    const { cells, half: halves } = layerCells(layer.kind, layer.cell, plateCells);
    const y = levelHeight(layer.lower);
    const pos = (c: [number, number]) => cellCentre([layer.cell[0] + c[0], layer.cell[1] + c[1]]);
    if (layer.kind === 'BaseLayerPiece' || layer.kind === 'BaseLayer') {
      const empty = !used.has(layer.id);
      const seat = empty ? fadedPlate : plateMat;
      const rim = empty ? fadedPlate : rimMat;
      for (const c of cells) {
        const [x, z] = pos(c);
        partOf([x, z, layer.upper]);
        if (crowd?.has('PlateCell')) {
          crowd.add('PlateCell', at(x, y, z), (role) => (role === 'dark' ? seat : rim), {
            shadow: false,
            outline: false
          });
          continue;
        }
        batch.add(sheet, empty ? fadedPlate : plateMat, at(x, y, z), false);
        if (!empty) batch.add(slot, slotMat, at(x, y + SMALL_STACKER, z), false);
      }
      for (const c of halves) {
        const [x, z] = pos(c);
        partOf([x, z, layer.upper]);
        batch.add(half, empty ? fadedPlate : plateMat, at(x, y, z), false);
      }
    } else {
      for (const c of cells) {
        const [x, z] = pos(c);
        // A layer goes with what stands on it.
        partOf([x, z, layer.upper]);
        if (crowd?.has('LayerCell')) {
          crowd.add('LayerCell', at(x, y, z), (role) => (role === 'dark' ? glassMat : glassEdge), {
            shadow: false,
            outline: false
          });
          continue;
        }
        batch.add(hexPrism(CELL_RADIUS * 0.985, SMALL_STACKER), glassMat, at(x, y, z), false);
        batch.add(
          flatRing(CELL_RADIUS * 0.985, CELL_RADIUS * 0.93, 0.03),
          glassEdge,
          at(x, y + SMALL_STACKER, z),
          false
        );
      }
    }
  }

  // Stacker columns under tiles and as pillars.
  const stackerMat = mats.standard(mats.c.stacker, {
    roughness: 0.35,
    transparent: true,
    opacity: 0.85
  });
  // One prism per column, with a line where two stackers meet: big courses
  // have ten thousand stackers, and a prism each cost most of the triangles.
  const columnMat = mats.standard(mats.c.column, { roughness: 0.5 });
  const stackers =
    scene.tiles.reduce((n, t) => n + t.stackers, 0) / 2 +
    scene.pillars.reduce((n, p) => n + p.upper - p.lower, 0) / 2;
  const column = (cell: [number, number], from: number, to: number) => {
    const [x, z] = cellCentre(cell);
    if (crowd?.has('Stacker') && crowd.has('StackerSmall') && stackers <= DETAILED_STACKERS) {
      for (let h = from; h < to;) {
        const small = (to - h) % 2 === 1;
        partOf([x, z, h + (small ? 1 : 2)]);
        crowd.add(small ? 'StackerSmall' : 'Stacker', at(x, levelHeight(h), z), () => columnMat);
        h += small ? 1 : 2;
      }
      return;
    }
    const height = levelHeight(to - from) - 0.04;
    partOf(standingAt(x, z, from));
    batch.add(hexPrism(1.15, height), crowd ? columnMat : stackerMat, at(x, levelHeight(from), z));
    const seams: number[] = [];
    let h = from + ((to - from) % 2 === 1 ? 1 : 2);
    for (; h < to; h += 2) seams.push(levelHeight(h));
    if (seams.length) batch.seams(x, z, 1.16, seams);
  };
  scene.tiles.forEach((t, i) => {
    if (t.stackers > 0 && (!only || only.tiles.has(i)))
      column(t.cell, t.level - t.stackers, t.level);
  });
  scene.pillars.forEach((p, i) => {
    if (p.upper > p.lower && (!only || only.pillars.has(i))) column(p.cell, p.lower, p.upper);
  });

  // Tiles
  const pick = new THREE.InstancedMesh(
    hexPrism(TILE_RADIUS, 1),
    new THREE.MeshBasicMaterial({ visible: false }),
    Math.max(1, scene.tiles.length)
  );
  const heights: number[] = [];
  scene.tiles.forEach((tile, i) => {
    if (only && !only.tiles.has(i)) return;
    const [x, z] = cellCentre(tile.cell);
    // A tower holds up others like a column of stackers.
    partOf(isTower(tile.kind) ? standingAt(x, z, tile.level) : [x, z, tile.level]);
    const height = addTile(scene, i, mats, batch, crowd);
    heights[i] = height;
    if (mats.slice) {
      ghosts.piece = [x, z, tile.level];
      ghosts.outline(hexagon, at(x, levelHeight(tile.level), z));
    }
    pick.setMatrixAt(
      i,
      at(x, levelHeight(tile.level), z).multiply(new THREE.Matrix4().makeScale(1, height, 1))
    );
  });
  pick.count = scene.tiles.length;
  pick.computeBoundingSphere();
  group.add(pick);

  // Walls and balconies
  const wallMat = mats.standard(mats.c.wall, { transparent: true, opacity: 0.55, roughness: 0.3 });
  const ringMat = mats.standard(mats.c.glass, {
    transparent: true,
    opacity: 0.55,
    roughness: 0.15
  });
  const clipMat = mats.standard(mats.c.clip, { roughness: 0.4 });
  for (const [wi, wall] of scene.walls.entries()) {
    if (only && !only.walls.has(wi)) continue;
    const [ax, az] = cellCentre(wall.from);
    const [bx, bz] = cellCentre(wall.to);
    const rows = Math.max(5, ...wall.balconies.map((b) => b.row + 1));
    const bottom = levelHeight(wall.base);
    const height = rows * 2 * SMALL_STACKER + SMALL_STACKER;
    const length = Math.hypot(bx - ax, bz - az);
    const geo = new THREE.BoxGeometry(length, height, 0.3);
    const m = at((ax + bx) / 2, bottom + height / 2, (az + bz) / 2).multiply(
      new THREE.Matrix4().makeRotationY(-Math.atan2(bz - az, bx - ax))
    );
    partOf(standingAt((ax + bx) / 2, (az + bz) / 2, wall.base));
    batch.add(geo, wallMat, m, false);
    batch.edges(geo, m);
    for (const b of wall.balconies) {
      const [x, z] = cellCentre(b.cell);
      partOf([x, z, b.level]);
      if (crowd?.has('Balcony')) {
        // Its arm goes the shortest way to the wall.
        const along = ((x - ax) * (bx - ax) + (z - az) * (bz - az)) / length ** 2;
        const [dx, dz] = [ax + (bx - ax) * along - x, az + (bz - az) * along - z];
        const turned = at(x, levelHeight(b.level - 1), z).multiply(
          new THREE.Matrix4().makeRotationY(-Math.atan2(dz, dx))
        );
        crowd.add('Balcony', turned, (role) => (role === 'clear' ? ringMat : clipMat));
        continue;
      }
      const slab = hexPrism(TILE_RADIUS, SMALL_STACKER);
      const mm = at(x, levelHeight(b.level - 1), z);
      batch.add(slab, mats.standard(mats.c.balcony), mm);
      batch.edges(slab, mm);
    }
  }

  // Rails
  for (const [ri, rail] of scene.rails.entries()) {
    if (only && !only.rails.has(ri)) continue;
    const [a, b] = rail.ends.map((e) => e.point);
    if (!a || !b) continue;
    if (mats.slice) {
      partOf([(a[0] + b[0]) / 2, (a[2] + b[2]) / 2, railHeight(scene, rail)]);
      ghosts.piece = batch.piece;
      ghosts.outline(
        new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(...a), new THREE.Vector3(...b)])
      );
    }
    addRail(rail.kind, a, b, mats, batch, crowd);
  }

  // Bridges without a model, drawn fully unfolded: a deck with rails from the bridge piece
  // across to the piece it comes down on, held up at both ends.
  for (const span of crowd?.has('BridgeLink') ? [] : (scene.spans ?? [])) {
    if (only && !only.tiles.has(span.tile)) continue;
    const [a, b] = span.ends.map((e) => e.point);
    if (!a || !b) continue;
    partOf([(a[0] + b[0]) / 2, (a[2] + b[2]) / 2, scene.tiles[span.tile].level]);
    addRail('Straight', a, b, mats, batch, null);
    const deckMat = mats.standard(FAMILY_COLOURS.mechanism, {
      roughness: 0.45,
      side: THREE.DoubleSide
    });
    batch.add(
      ribbon(
        [
          [a[0], a[1] - 0.14, a[2]],
          [b[0], b[1] - 0.14, b[2]]
        ],
        1.1
      ),
      deckMat
    );
    const edge = new THREE.BoxGeometry(0.06, 0.25, 0.06);
    for (const p of [a, b]) {
      batch.add(edge, deckMat, at(p[0], p[1] - 0.25, p[2]));
    }
  }

  // Zipline ropes, from mast top to mast top.
  for (const rope of scene.ropes ?? []) {
    if (only && !only.tiles.has(rope.start)) continue;
    const a = zipMastTop(scene, scene.tiles[rope.start]);
    const b = zipMastTop(scene, scene.tiles[rope.end]);
    const curve = new THREE.LineCurve3(new THREE.Vector3(...a), new THREE.Vector3(...b));
    const highest = Math.max(scene.tiles[rope.start].level, scene.tiles[rope.end].level);
    partOf([(a[0] + b[0]) / 2, (a[2] + b[2]) / 2, highest]);
    batch.add(
      new THREE.TubeGeometry(curve, 1, 0.06, 6),
      mats.standard(0xd8d2c4, { roughness: 0.6 }),
      undefined,
      false
    );
  }

  const moving = crowd?.flush(group) ?? [];
  batch.flush(group, edgeMat, mats.seam);
  const outline = ghosts.outlined(mats.outline);
  if (outline) group.add(outline);
  return { group, pick, heights, moving, outline };
}

/** Adds a tile and returns its height above its underside, in world units. */
function addTile(
  scene: Scene,
  index: number,
  mats: Materials,
  batch: Batch,
  crowd: Crowd | null
): number {
  const tile = scene.tiles[index];
  const [cx, cz] = cellCentre(tile.cell);
  const base = levelHeight(tile.level);
  const fam = family(tile.kind);
  const colour = FAMILY_COLOURS[fam];
  const exits = scene.exits[tile.kind] ?? [];

  const model = crowd?.models.get(tile.kind);
  if (crowd && model) {
    const looks: Record<Role, () => THREE.Material> = {
      body: () => mats.standard(mats.c.body, { roughness: 0.42 }),
      dark: () => mats.standard(mats.c.groove, { roughness: 0.55 }),
      accent: () => mats.shiny(colour, { roughness: 0.38 }),
      pale: () =>
        isTower(tile.kind)
          ? mats.standard(mats.c.column, { roughness: 0.5 })
          : mats.standard(mats.c.pale, { roughness: 0.4 }),
      steel: () => mats.shiny(0xaab0b6, { roughness: 0.22, metalness: 1, envMapIntensity: 0.7 }),
      post: () => mats.standard(mats.c.post, { roughness: 0.5 }),
      clear: () =>
        mats.standard(mats.c.glass, {
          transparent: true,
          opacity: fam === 'holder' ? 0.55 : 0.4,
          roughness: 0.15
        }),
      red: () => mats.shiny(0xd8372f, { roughness: 0.3 }),
      green: () => mats.shiny(0x4bab3c, { roughness: 0.3 }),
      blue: () => mats.shiny(0x2f7fd6, { roughness: 0.3 })
    };
    const spot = at(cx, base, cz).multiply(
      new THREE.Matrix4().makeRotationY((tile.rotation * Math.PI) / 3)
    );
    crowd.add(tile.kind, spot, (role) => looks[role]());
    const landing = scene.spans?.find((s) => s.tile === index)?.ends[1].point;
    for (const part of movingParts(tile.kind)) {
      if (!crowd.has(part.model)) continue;
      const own =
        part.motion === 'link' && landing
          ? linkTo(part, {
              distance: Math.hypot(landing[0] - cx, landing[2] - cz),
              height: landing[1] - base
            })
          : part;
      crowd.move(own, index, spot, looks);
    }
    if (model.whole) return model.height;
    const highest = exits.length ? Math.max(...exits.map((e) => e.height)) : 0.27;
    const feature = tile.kind.startsWith('Zipline')
      ? addZipline(scene, tile, base + model.height, colour, mats, batch)
      : addMechanism(tile, exits, fam, cx, cz, base, model.height, highest, colour, mats, batch);
    return Math.max(model.height, feature - base);
  }

  if (isTower(tile.kind)) {
    const h = TOWER_STACKERS * SMALL_STACKER;
    const geo = hexPrism(TILE_RADIUS * 0.9, h);
    const mat = mats.standard(mats.c.stacker, {
      transparent: true,
      opacity: 0.5,
      roughness: 0.25
    });
    batch.add(geo, mat, at(cx, base, cz));
    batch.edges(geo, at(cx, base, cz));
    return h;
  }

  const low = exits.length ? Math.min(...exits.map((e) => e.height)) : 0.27;
  const high = exits.length ? Math.max(...exits.map((e) => e.height)) : 0.27;
  // Pieces whose only exits sit high up (the Transfer's bowl) keep a flat
  // base; their raised part is drawn as a mechanism.
  const top = low > 1 ? 0.32 : Math.max(0.32, low + 0.1);
  const body = hexPrism(TILE_RADIUS, top);
  const bodyColour = fam === 'holder' ? mats.c.balcony : mats.c.body;
  batch.add(body, mats.standard(bodyColour, { roughness: 0.6 }), at(cx, base, cz));
  batch.edges(body, at(cx, base, cz));
  if (fam !== 'holder') {
    batch.add(
      flatRing(TILE_RADIUS, TILE_RADIUS * 0.86, 0.025),
      mats.standard(colour, { roughness: 0.45 }),
      at(cx, base + top, cz)
    );
  }

  // Grooves: a grey channel with a light middle between paired sides with a light lip on both
  // edges, or spokes from each unpaired exit into a cup.
  const y = base + top + 0.012;
  const grooveMat = mats.standard(mats.c.groove, { roughness: 0.8, side: THREE.DoubleSide });
  const lipMat = mats.standard(mats.c.lip, { roughness: 0.4, side: THREE.DoubleSide });
  const middleMat = mats.standard(mats.c.grooveLight, { roughness: 0.8, side: THREE.DoubleSide });
  const groove = (pts: Vec3[]) => {
    batch.add(ribbon(pts, GROOVE_WIDTH), grooveMat, undefined, false);
    const lip = pts.map((p) => [p[0], p[1] + 0.004, p[2]] as Vec3);
    batch.add(ribbon(lip, GROOVE_WIDTH * 0.4), middleMat, undefined, false);
    batch.add(ribbon(lip, 0.07, GROOVE_WIDTH / 2), lipMat, undefined, false);
    batch.add(ribbon(lip, 0.07, -GROOVE_WIDTH / 2), lipMat, undefined, false);
  };
  const paired = new Set<number>();
  // A mixer's paths run from its top entrances down through the turning part,
  // not across the tile, so only its low exits get grooves (as spokes).
  const pairs = tile.kind.startsWith('Mixer') ? [] : (scene.grooves[tile.kind] ?? []);
  for (const [a, b] of pairs) {
    paired.add(a);
    paired.add(b);
    const pa = exitPoint(tile.cell, worldSide(a, tile.rotation), y);
    const pb = exitPoint(tile.cell, worldSide(b, tile.rotation), y);
    groove(arcPoints(pa, pb, [cx, y, cz], 10));
  }
  const spokes = [...new Set(exits.filter((e) => e.height < 1).map((e) => e.side))].filter(
    (s) => !paired.has(s)
  );
  for (const s of spokes)
    groove([exitPoint(tile.cell, worldSide(s, tile.rotation), y), [cx, y, cz]]);
  if (spokes.length > 0) {
    const cup = new THREE.CircleGeometry(0.62, 24);
    cup.rotateX(-Math.PI / 2);
    batch.add(cup, grooveMat, at(cx, y + 0.003, cz), false);
  }

  const feature = tile.kind.startsWith('Zipline')
    ? addZipline(scene, tile, base + top, colour, mats, batch)
    : addMechanism(tile, exits, fam, cx, cz, base, top, high, colour, mats, batch);
  return Math.max(top, feature - base);
}

/**
 * A zipline mast standing on the tile's deck at `y`. The start's mast holds
 * the heavy weight ball under the rope; the end's has the stop the weight
 * runs into and the marble it knocks out through local side 0.
 */
function addZipline(
  scene: Scene,
  tile: SceneTile,
  y: number,
  colour: number,
  mats: Materials,
  batch: Batch
): number {
  const mat = mats.standard(colour, { roughness: 0.35 });
  const dark = mats.standard(mats.c.post, { roughness: 0.5 });
  const steel = mats.standard(0x8a9096, { roughness: 0.3, metalness: 0.7 });
  const [tx, ty, tz] = zipMastTop(scene, tile);
  const h = ty - y;
  const mast = new THREE.CylinderGeometry(0.16, 0.2, h, 10);
  batch.add(mast, dark, at(tx, y + h / 2, tz));
  batch.add(new THREE.BoxGeometry(0.7, 0.25, 0.7), mat, at(tx, y + 0.12, tz));
  batch.add(new THREE.SphereGeometry(0.14, 10, 8), mat, at(tx, ty, tz));
  const [cx, cz] = cellCentre(tile.cell);
  if (tile.kind === 'ZiplineStart') {
    batch.add(new THREE.SphereGeometry(0.5, 18, 12), steel, at(tx, ty - 0.75, tz));
  } else {
    const [dx, dz] = sideDirection(worldSide(0, tile.rotation));
    const marble = mats.standard(0xd9dee2, { roughness: 0.15, metalness: 0.6 });
    batch.add(
      new THREE.SphereGeometry(0.34, 16, 10),
      marble,
      at(cx + dx * 0.4, y + 0.3, cz + dz * 0.4)
    );
    batch.add(new THREE.BoxGeometry(0.5, 0.5, 0.5), mat, at(tx, ty - 0.4, tz));
  }
  return ty + 0.2;
}

/**
 * A simple, distinct silhouette for each action piece. Returns the world
 * height of its top.
 */
function addMechanism(
  tile: SceneTile,
  exits: SceneExit[],
  fam: string,
  x: number,
  z: number,
  base: number,
  top: number,
  high: number,
  colour: number,
  mats: Materials,
  batch: Batch
): number {
  const mat = mats.standard(colour, { roughness: 0.35 });
  const dark = mats.standard(mats.c.post, { roughness: 0.5 });
  const put = (geo: THREE.BufferGeometry, m: THREE.Material, dy = 0) =>
    batch.add(geo, m, at(x, y + dy, z));
  const y = base + top;
  const kind = tile.kind;

  if (kind === 'Loop') {
    // A vertical loop of track standing over the straight groove from local
    // side 0 to side 3; marbles run up, round and out the other side.
    const [ix, iz] = sideDirection(worldSide(0, tile.rotation));
    const angle = Math.atan2(iz, ix);
    // A wide flat band like the real track, made of two rings side by side.
    const radius = 1.75;
    const ring = new THREE.TorusGeometry(radius, 0.2, 10, 56);
    ring.scale(1, 1, 2.4);
    ring.translate(0, radius + 0.05, 0);
    const rail = new THREE.TorusGeometry(radius - 0.22, 0.07, 6, 56);
    rail.translate(0, radius + 0.05, 0);
    const m = new THREE.Matrix4()
      .makeTranslation(x, y, z)
      .multiply(new THREE.Matrix4().makeRotationY(-angle));
    const track = mats.standard(lighten(colour, 0.35), { roughness: 0.3 });
    batch.add(ring, track, m);
    batch.add(rail, track, m);
    return y + 2 * radius + 0.3;
  }
  const trampoline = /^Trampolin(\d)$/.exec(kind);
  if (trampoline) {
    // A hex frame with a dark stretched mat. The higher settings stand on a
    // post and tilt down towards local side 0, where they throw the marble.
    const setting = Number(trampoline[1]);
    const matHeight = trampolineMat(kind) ?? 0.35;
    const tilt = ([0, 4.5, 8.5][setting] ?? 0) * (Math.PI / 180);
    const [ix, iz] = sideDirection(worldSide(0, tile.rotation));
    const angle = Math.atan2(iz, ix);
    const lift = Math.max(base + matHeight - y, 0.05);
    if (setting > 0) put(new THREE.CylinderGeometry(0.4, 0.5, lift, 10), dark, lift / 2);
    const frame = new THREE.CylinderGeometry(2.1, 2.2, 0.36, 6, 1, true);
    const rim = flatRing(2.2, 1.6, 0.18);
    rim.rotateY(Math.PI / 6);
    const sheet = new THREE.CircleGeometry(1.6, 6);
    sheet.rotateX(-Math.PI / 2);
    sheet.rotateY(Math.PI / 6);
    sheet.translate(0, -0.02, 0);
    const m = new THREE.Matrix4()
      .makeTranslation(x, y + lift, z)
      .multiply(new THREE.Matrix4().makeRotationY(-angle))
      .multiply(new THREE.Matrix4().makeRotationZ(-tilt));
    const frameMat = mats.standard(colour, {
      roughness: 0.35,
      side: THREE.DoubleSide
    });
    batch.add(frame, frameMat, m);
    batch.add(rim, frameMat, m);
    batch.add(sheet, mats.standard(mats.c.dark, { roughness: 0.9 }), m);
    return y + lift + 0.4;
  }
  if (kind === 'Transfer') {
    // A stick on a pivot with a small bowl on top, leaning towards local side
    // 0 where the marble lands; it tips over towards side 3 to hand it on.
    const [ix, iz] = sideDirection(worldSide(0, tile.rotation));
    const angle = Math.atan2(iz, ix);
    const height = 3.6;
    const stick = new THREE.CylinderGeometry(0.09, 0.09, height, 8);
    stick.translate(0, height / 2, 0);
    stick.rotateZ(-0.32);
    const bowl = new THREE.CylinderGeometry(0.45, 0.2, 0.3, 16, 1, true);
    bowl.translate(0, height + 0.1, 0);
    bowl.rotateZ(-0.32);
    const pivot = new THREE.BoxGeometry(0.6, 0.35, 0.6);
    pivot.translate(0, 0.17, 0);
    const m = new THREE.Matrix4()
      .makeTranslation(x, y, z)
      .multiply(new THREE.Matrix4().makeRotationY(-angle));
    const solid = mats.standard(colour, { roughness: 0.35, side: THREE.DoubleSide });
    batch.add(pivot, dark, m);
    batch.add(stick, solid, m);
    batch.add(bowl, solid, m);
    return y + height + 0.4;
  }
  if (kind === 'Cascade') {
    // A lift arm on a post: the scoop at the low end takes the marble in at
    // local side 0, the arm swings it up and releases it over side 3, and two
    // counterweight marbles sit in a cup at the other end.
    const [ix, iz] = sideDirection(worldSide(0, tile.rotation));
    const angle = Math.atan2(iz, ix);
    const pivot = 1.9;
    const post = new THREE.BoxGeometry(0.35, pivot, 0.35);
    post.translate(0, pivot / 2, 0);
    const beam = new THREE.BoxGeometry(3.4, 0.18, 0.32);
    beam.rotateZ(-0.45);
    beam.translate(0, pivot, 0);
    const scoop = new THREE.CylinderGeometry(0.55, 0.35, 0.4, 16);
    scoop.translate(1.55, pivot - 0.75, 0);
    const weight = new THREE.CylinderGeometry(0.5, 0.42, 0.45, 16);
    weight.translate(-1.55, pivot + 0.8, 0);
    const marbleA = new THREE.SphereGeometry(0.28, 14, 10);
    marbleA.translate(-1.68, pivot + 1.18, 0.12);
    const marbleB = new THREE.SphereGeometry(0.28, 14, 10);
    marbleB.translate(-1.42, pivot + 1.18, -0.12);
    const m = new THREE.Matrix4()
      .makeTranslation(x, y, z)
      .multiply(new THREE.Matrix4().makeRotationY(-angle));
    batch.add(post, dark, m);
    batch.add(beam, mat, m);
    batch.add(scoop, mat, m);
    batch.add(weight, mat, m);
    const glass = mats.standard(0xdfe8ee, { roughness: 0.1, metalness: 0.1 });
    batch.add(marbleA, glass, m);
    batch.add(marbleB, glass, m);
    return y + pivot + 1.5;
  }
  // Open shapes need both faces drawn, or the near wall disappears and only
  // the inside of the far wall shows.
  const shell = mats.standard(colour, { roughness: 0.35, side: THREE.DoubleSide });
  const rim = (radius: number, dy: number) =>
    put(new THREE.TorusGeometry(radius, 0.07, 5, 24).rotateX(Math.PI / 2), mat, dy);
  /** An open vessel standing on the tile, `closed` adding a floor. */
  const vessel = (rTop: number, rBottom: number, h: number, closed: boolean) => {
    put(new THREE.CylinderGeometry(rTop, rBottom, h, 20, 1, true), shell, h / 2);
    rim(rTop, h);
    if (closed) put(new THREE.CircleGeometry(rBottom, 28).rotateX(-Math.PI / 2), shell, 0.01);
  };

  if (/Cannon/.test(kind)) {
    const vertical = kind.startsWith('Vertical');
    const length = vertical ? 2.4 : 1.2;
    const tube = new THREE.CylinderGeometry(0.55, 0.62, length, 12, 1, true);
    const ends = [
      new THREE.TorusGeometry(0.55, 0.07, 5, 16),
      new THREE.TorusGeometry(0.62, 0.07, 5, 16)
    ];
    if (vertical) {
      ends[0].rotateX(Math.PI / 2).translate(0, length / 2, 0);
      ends[1].rotateX(Math.PI / 2).translate(0, -length / 2, 0);
    } else {
      tube.rotateZ(Math.PI / 2);
      ends[0].rotateY(Math.PI / 2).translate(length / 2, 0, 0);
      ends[1].rotateY(Math.PI / 2).translate(-length / 2, 0, 0);
    }
    const centre = vertical ? length / 2 : 0.6;
    put(tube, shell, centre);
    for (const e of ends) put(e, mat, centre);
    return y + length;
  }
  if (kind === 'Volcano') {
    vessel(0.45, 1.5, 1.4, false);
    return y + 1.4;
  }
  if (/^(LiftSmall|LiftLarge|Elevator)/.test(kind)) {
    const h = kind === 'LiftLarge' ? 6 : 3.6;
    put(new THREE.BoxGeometry(0.9, h, 0.9), mat, h / 2);
    put(new THREE.BoxGeometry(1.3, 0.3, 1.3), dark, h);
    return y + h + 0.3;
  }
  if (kind === 'Spinner') {
    put(new THREE.CylinderGeometry(1.6, 1.6, 0.18, 32), mat, 0.6);
    put(new THREE.CylinderGeometry(0.25, 0.25, 0.6, 12), dark, 0.3);
    return y + 0.8;
  }
  if (kind === 'Splash' || /^Goal|KstFinish/.test(kind)) {
    vessel(1.5, 0.9, 0.5, true);
    if (kind === 'Splash') {
      // The splash holds three marbles, knocked out through sides 0, 2 and 4.
      const marble = mats.standard(0xd9dee2, { roughness: 0.15, metalness: 0.6 });
      for (let i = 0; i < 3; i++) {
        const a = (i * 2 * Math.PI) / 3 + Math.PI / 6;
        batch.add(
          new THREE.SphereGeometry(0.34, 16, 10),
          marble,
          at(x + Math.cos(a) * 0.5, y + 0.36, z + Math.sin(a) * 0.5)
        );
      }
    }
    return y + 0.5;
  }
  if (/^(Catch|Drop|ThreeEntranceFunnel|Funnel|KstMultiCatch|KstGtDrop)/.test(kind)) {
    vessel(1.25, 0.45, 0.9, false);
    return y + 0.9;
  }
  if (/^Spiral|Helix|ScrewSmall|ScrewMedium|ScrewLarge/.test(kind)) {
    const turns = /Large|300|Helix/.test(kind) ? 2.5 : 1.6;
    const rise = Math.max(base + high - y, 1.6);
    const pts: THREE.Vector3[] = [];
    for (let i = 0; i <= 64; i++) {
      const t = i / 64;
      const a = t * turns * Math.PI * 2;
      pts.push(new THREE.Vector3(Math.cos(a) * 1.25, rise * (1 - t), Math.sin(a) * 1.25));
    }
    put(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts), 48, 0.17, 6), mat);
    put(new THREE.CylinderGeometry(0.3, 0.3, rise, 10), dark, rise / 2);
    return y + rise;
  }
  if (kind.startsWith('Mixer')) {
    // Two parts: a top ring with an entrance chute towards each high exit,
    // on a post over the turning part that hands marbles to the low exits.
    const topY = Math.max(base + high - 0.25 - y, 1.8);
    const post = new THREE.CylinderGeometry(0.45, 0.55, topY, 12);
    put(post, dark, topY / 2);
    const turner = new THREE.CylinderGeometry(1.25, 1.35, 0.18, 24);
    put(turner, mat, 0.09);
    const pointer = new THREE.BoxGeometry(1.1, 0.12, 0.35);
    pointer.translate(0.7, 0.24, 0);
    put(pointer, dark);
    const ring = new THREE.CylinderGeometry(1.45, 0.9, 0.45, 24, 1, true);
    put(ring, mats.standard(colour, { roughness: 0.35, side: THREE.DoubleSide }), topY + 0.2);
    const sides = [...new Set(exits.filter((e) => e.height > 1).map((e) => e.side))];
    for (const local of sides) {
      const [dx, dz] = sideDirection(worldSide(local, tile.rotation));
      const chute = new THREE.BoxGeometry(1.0, 0.12, 0.55);
      const m = new THREE.Matrix4()
        .makeTranslation(x + dx * 1.75, y + topY + 0.05, z + dz * 1.75)
        .multiply(new THREE.Matrix4().makeRotationY(-Math.atan2(dz, dx)));
      batch.add(chute, mat, m);
    }
    return y + topY + 0.45;
  }
  if (/^(Turntable|Carousel)/.test(kind)) {
    const h = Math.max(base + high + 0.1 - y, 0.6);
    put(new THREE.CylinderGeometry(1.0, 1.2, h, 24), mat, h / 2);
    put(new THREE.TorusGeometry(1.25, 0.1, 8, 32).rotateX(Math.PI / 2), dark, h);
    return y + h;
  }
  if (kind === 'Hammer' || kind === 'Lever' || kind === 'Flip' || kind === 'Jumper') {
    put(new THREE.BoxGeometry(2.4, 0.22, 0.5), mat, 0.5);
    put(new THREE.BoxGeometry(0.4, 0.5, 0.4), dark, 0.25);
    return y + 0.6;
  }
  if (/Starter/.test(kind)) {
    put(new THREE.BoxGeometry(1.6, 1.1, 1.6), mat, 0.55);
    return y + 1.1;
  }
  if (fam === 'mechanism' || high > 1) {
    const h = Math.max(base + high + 0.15 - y, 0.7);
    put(new THREE.CylinderGeometry(0.85, 1.0, h, 6), mat, h / 2);
    return y + h;
  }
  return y;
}

function addRail(
  kind: string,
  a: Vec3,
  b: Vec3,
  mats: Materials,
  batch: Batch,
  crowd: Crowd | null
) {
  if (crowd && /^(Straight|Narrow|Slow)$/.test(kind) && crowd.has(STRAIGHT_RAILS[0])) {
    // The model that fits best, stretched the last bit and slanted. It keeps
    // standing upright, as the pieces at its ends do.
    const flat = Math.hypot(b[0] - a[0], b[2] - a[2]);
    const cells = Math.max(2, Math.min(4, Math.round((flat + 2 * EXIT_DISTANCE) / CELL_STEP)));
    const own = cells * CELL_STEP - 2 * EXIT_DISTANCE;
    const along = new THREE.Vector3(b[0] - a[0], b[1] - a[1], b[2] - a[2]).divideScalar(own);
    const across = new THREE.Vector3(-(b[2] - a[2]) / flat, 0, (b[0] - a[0]) / flat);
    const m = new THREE.Matrix4()
      .makeBasis(along, new THREE.Vector3(0, 1, 0), across)
      .setPosition(a[0], a[1], a[2]);
    const rods = mats.standard(mats.c.rail, { roughness: 0.3 });
    const ties = mats.standard(mats.c.clip, { roughness: 0.5 });
    crowd.add(STRAIGHT_RAILS[cells - 2], m, (role) => (role === 'pale' ? rods : ties));
    return;
  }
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
  if (kind.startsWith('FlexTube')) {
    batch.add(
      new THREE.TubeGeometry(curve, 16, 0.55, 10),
      mats.standard(mats.c.glass, { transparent: true, opacity: 0.4, roughness: 0.1 })
    );
    return;
  }
  // Two rods the marble rides between, with a clip at each end.
  const pts = curve.getPoints(20);
  const side = (sign: number) =>
    pts.map((p, i) => {
      const q = pts[Math.min(pts.length - 1, i + 1)];
      const r = pts[Math.max(0, i - 1)];
      const dx = q.x - r.x;
      const dz = q.z - r.z;
      const l = Math.hypot(dx, dz) || 1;
      return new THREE.Vector3(
        p.x - (dz / l) * 0.34 * sign,
        p.y - 0.05,
        p.z + (dx / l) * 0.34 * sign
      );
    });
  const rodMat = mats.standard(mats.c.rail, { roughness: 0.25, metalness: 0.55 });
  for (const sign of [1, -1]) {
    // A straight rail's rods are straight, one segment each.
    const segments = control === mid ? 1 : 12;
    batch.add(
      new THREE.TubeGeometry(new THREE.CatmullRomCurve3(side(sign)), segments, 0.09, 5),
      rodMat
    );
  }
  const clipMat = mats.standard(mats.c.clip, { roughness: 0.5 });
  for (const end of [pts[1], pts[pts.length - 2]]) {
    batch.add(new THREE.BoxGeometry(0.95, 0.14, 0.32), clipMat, at(end.x, end.y - 0.08, end.z));
  }
}

/**
 * A round badge with a number, always facing the camera: brass on screen, or
 * for print white with a dark ring and a fixed size on the picture.
 */
function numberSprite(n: number, print = false): THREE.Sprite {
  const size = 128;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = size;
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = print ? '#ffffff' : '#f0b33c';
  ctx.beginPath();
  ctx.arc(size / 2, size / 2, size / 2 - 6, 0, Math.PI * 2);
  ctx.fill();
  ctx.lineWidth = print ? 10 : 8;
  ctx.strokeStyle = print ? '#15191c' : '#142a20';
  ctx.stroke();
  ctx.fillStyle = print ? '#15191c' : '#142a20';
  ctx.font = `800 ${n > 9 ? 62 : 78}px 'Nunito Variable', 'Barlow Condensed', sans-serif`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(String(n), size / 2, size / 2 + 4);
  const map = new THREE.CanvasTexture(canvas);
  if (!print) map.colorSpace = THREE.SRGBColorSpace;
  const sprite = new THREE.Sprite(
    new THREE.SpriteMaterial({
      map,
      depthTest: false,
      // On screen the badges keep the colour they have in the list.
      toneMapped: print,
      // On a printed picture every badge gets the same size, however large
      // the course.
      sizeAttenuation: !print
    })
  );
  if (print) sprite.scale.set(0.05, 0.05, 1);
  else sprite.scale.set(2.6, 2.6, 1);
  // Above the highlight, so a pointed-out piece keeps its number.
  sprite.renderOrder = 30;
  return sprite;
}

/** A small white tag with a piece id, always facing the camera. */
function idSprite(id: number): THREE.Sprite {
  const w = 128;
  const h = 64;
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = 'rgba(255, 255, 255, 0.92)';
  ctx.beginPath();
  ctx.roundRect(4, 4, w - 8, h - 8, 14);
  ctx.fill();
  ctx.lineWidth = 4;
  ctx.strokeStyle = '#1c1f22';
  ctx.stroke();
  ctx.fillStyle = '#1c1f22';
  ctx.font = "700 40px 'Barlow Condensed', sans-serif";
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(`#${id}`, w / 2, h / 2 + 2);
  const sprite = new THREE.Sprite(
    new THREE.SpriteMaterial({ map: new THREE.CanvasTexture(canvas), depthTest: false })
  );
  sprite.scale.set(3.2, 1.6, 1);
  sprite.renderOrder = 9;
  return sprite;
}

/** A white ring around a marble, always facing the camera and in front of everything. */
function ringSprite(): THREE.Sprite {
  const size = 128;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = size;
  const ctx = canvas.getContext('2d')!;
  ctx.beginPath();
  ctx.arc(size / 2, size / 2, size / 2 - 14, 0, Math.PI * 2);
  ctx.lineWidth = 22;
  ctx.strokeStyle = '#142a20';
  ctx.stroke();
  ctx.lineWidth = 13;
  ctx.strokeStyle = '#ffffff';
  ctx.stroke();
  const map = new THREE.CanvasTexture(canvas);
  map.colorSpace = THREE.SRGBColorSpace;
  const sprite = new THREE.Sprite(
    new THREE.SpriteMaterial({ map, depthTest: false, toneMapped: false })
  );
  sprite.scale.setScalar(MARBLE_RADIUS * 4);
  sprite.renderOrder = 25;
  return sprite;
}

const dimmed = new WeakMap<THREE.Material, THREE.Material>();

/**
 * Fades a group's meshes so the current build step stands out. For print the
 * faded pieces stay opaque and only get lighter, so their outlines still show.
 */
function setDimmed(group: THREE.Group, on: boolean, print = false) {
  group.traverse((o) => {
    if (!(o instanceof THREE.Mesh)) return;
    const original =
      (o.userData.original as THREE.Material | undefined) ?? (o.material as THREE.Material);
    o.userData.original = original;
    if (!on) {
      o.material = original;
      return;
    }
    let faded = dimmed.get(original);
    if (!faded) {
      faded = original.clone();
      faded.onBeforeCompile = original.onBeforeCompile;
      faded.customProgramCacheKey = original.customProgramCacheKey;
      if (print) {
        if ('color' in faded && faded.color instanceof THREE.Color) {
          faded.color.lerp(new THREE.Color(0xffffff), 0.55);
        }
      } else {
        faded.transparent = true;
        faded.opacity = Math.min(original.opacity, 0.55);
        if ('color' in faded && faded.color instanceof THREE.Color) {
          faded.color.lerp(new THREE.Color(0x8a9590), 0.5);
        }
        faded.depthWrite = false;
      }
      dimmed.set(original, faded);
    }
    o.material = faded;
  });
}

interface Track {
  /** Index of the marble. */
  marble: number;
  mesh: THREE.Mesh;
  /** Height of the piece the marble is on at each point. */
  heights: number[];
  points: THREE.Vector3[];
  lengths: number[];
  total: number;
  timing: Timing;
}

export interface HoverInfo {
  tile: number;
  name: string;
  level: number;
  cell: [number, number];
  rotation: number;
  x: number;
  y: number;
}

/** Rendering cost of the 3D view, for judging whether a course is too heavy. */
export interface RenderStats {
  triangles: number;
  calls: number;
  geometries: number;
  textures: number;
  pixelRatio: number;
  width: number;
  height: number;
  /** Time to build the course model, in milliseconds. */
  buildMs: number;
  /** Mean and worst time between frames over the last 60, while something moves. */
  frameAvg: number | null;
  frameWorst: number | null;
  /** No frames are drawn because nothing moves. */
  idle: boolean;
}

export interface CourseView {
  /** Shows the course built up to and including `step`, or all of it for null. */
  setStep(step: number | null): void;
  play(): void;
  /** Puts the marbles back at their starts and rolls them again. */
  restart(): void;
  /** Emphasises the route of marble `index` and fades the others, or resets for null. */
  highlightRoute(index: number | null): void;
  /** How many levels the course can be cut at, 0 when it cannot. */
  readonly levels: number;
  /** Shows only the lowest `level` levels, and stops following a marble. */
  setLevel(level: number): void;
  /** Clears the way to marble `index` as it rolls, or stops that for null. */
  follow(index: number | null): void;
  /** Points out places, each a cell from one height to another, or none. */
  pointOut(spots: { cell: [number, number]; lower: number; upper: number }[]): void;
  pause(): void;
  readonly playing: boolean;
  resetCamera(): void;
  /**
   * Draws the course built up to `step`, framed on the whole course, into a
   * `width` by `height` JPEG and returns it as a data URL.
   */
  still(step: number, width: number, height: number): string;
  dispose(): void;
}

let available = false;

export function webglAvailable(): boolean {
  if (!available) {
    try {
      const gl = document.createElement('canvas').getContext('webgl2');
      available = !!gl;
      gl?.getExtension('WEBGL_lose_context')?.loseContext();
    } catch {
      return false;
    }
  }
  return available;
}

/** Box around the pieces, leaving out empty plates, in mirrored world space. */
function focusBox(scene: Scene, heights: number[]): THREE.Box3 {
  const box = new THREE.Box3();
  const add = (x: number, y: number, z: number) => box.expandByPoint(new THREE.Vector3(x, y, -z));
  for (const [i, t] of scene.tiles.entries()) {
    const [x, z] = cellCentre(t.cell);
    const top = levelHeight(t.level) + Math.max(1, heights[i] ?? 1);
    add(x - CELL_RADIUS, levelHeight(t.level - t.stackers), z - CELL_RADIUS);
    add(x + CELL_RADIUS, top, z + CELL_RADIUS);
  }
  for (const r of scene.rails) for (const e of r.ends) if (e.point) add(...e.point);
  if (box.isEmpty()) {
    const disc = (cell: [number, number], from: number, to: number) => {
      const [x, z] = cellCentre(cell);
      add(x - CELL_RADIUS, levelHeight(from), z - CELL_RADIUS);
      add(x + CELL_RADIUS, levelHeight(to), z + CELL_RADIUS);
    };
    for (const p of scene.pillars) disc(p.cell, p.lower, p.upper);
    for (const l of scene.layers)
      for (const c of layerCells(l.kind, l.cell, new Set()).cells)
        disc([l.cell[0] + c[0], l.cell[1] + c[1]], l.lower, l.upper);
  }
  if (box.isEmpty()) box.expandByPoint(new THREE.Vector3(0, 0, 0));
  return box.expandByScalar(1);
}

export function createCourseView(
  container: HTMLElement,
  data: SceneResponse,
  options: {
    autoplay: boolean;
    /** Draws no background or floor, only shadows, so the page shows through. */
    transparent?: boolean;
    /** Labels every piece with its id in `scene.tiles`, for describing problems. */
    debug?: boolean;
    /** White table and light pieces, for printing. */
    light?: boolean;
    /** Rings this tile, to tell it from the pieces around it. */
    mark?: number;
    /** Fills the picture with what is drawn, for pictures of single pieces. */
    closeUp?: boolean;
    steps?: BuildStep[];
    /** The view fills the screen, with no page to scroll behind it. */
    fullscreen?: boolean;
    /** Lets the course be cut, if it has levels. */
    slice?: boolean;
    /** The level shown or the marble followed has changed. */
    onSlice?: (level: number, following: number | null) => void;
    /** A marble was clicked. */
    onMarble?: (index: number) => void;
    onPlayingChange?: (playing: boolean) => void;
    onHover?: (info: HoverInfo | null) => void;
    /** Called when the wheel scrolls past the model instead of zooming it. */
    onZoomHint?: () => void;
    /** Receives rendering statistics about twice a second, only while set. */
    onStats?: (stats: RenderStats) => void;
  }
): CourseView {
  const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: !!options.transparent });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFShadowMap;
  // Neutral keeps the white of the tiles; on paper the softer curve saves ink.
  renderer.toneMapping = options.light ? THREE.ACESFilmicToneMapping : THREE.NeutralToneMapping;
  // Print pictures use neutral, dimmer light so mid-tone pieces stay mid-tone
  // on the white page instead of washing out.
  renderer.toneMappingExposure = options.light ? 0.8 : 1;
  container.appendChild(renderer.domElement);

  const scene3 = new THREE.Scene();
  const levels = options.slice ? levelsOf(data.scene) : [];
  const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const slice = levels.length ? new Slice(reducedMotion) : null;
  const mats = new Materials(options.light ? LIGHT_COLOURS : COLOURS, slice);
  scene3.background = options.transparent ? null : new THREE.Color(mats.c.table);

  // A plain room for steel and coloured plastic to reflect. The other pieces
  // do without: reflections on every surface would double the drawing time.
  const room = new RoomEnvironment();
  const reflections = new THREE.PMREMGenerator(renderer);
  const environment = reflections.fromScene(room, 0.06, 0.1, 100, { size: 64 });
  room.dispose();
  reflections.dispose();
  mats.environment = environment.texture;

  // The app shows courses mirrored relative to the save format's axes.
  const world = new THREE.Group();
  world.scale.z = -1;
  scene3.add(world);
  const buildStart = performance.now();
  // Pieces are simple shapes until their models are there. They stay that way
  // if the models cannot be loaded.
  let models = loadedModels(data.scene);
  let built = buildCourse(data.scene, mats, undefined, models, !!options.light);
  let buildMs = performance.now() - buildStart;
  world.add(built.group);
  // For tests: whether the pieces' models are in use.
  renderer.domElement.dataset.models = models ? 'loaded' : 'simple';
  if (options.debug) {
    const labels = new THREE.Group();
    data.scene.tiles.forEach((t, id) => {
      const fam = family(t.kind);
      if ((fam === 'stacker' && !isTower(t.kind)) || fam === 'holder') return;
      const [x, z] = cellCentre(t.cell);
      const top = levelHeight(t.level) + (isTower(t.kind) ? TOWER_STACKERS * SMALL_STACKER : 0.9);
      const label = idSprite(id);
      label.position.set(x, top + 1.3, z);
      labels.add(label);
    });
    world.add(labels);
  }

  const marked = options.mark === undefined ? undefined : data.scene.tiles[options.mark];
  if (marked) {
    const [x, z] = cellCentre(marked.cell);
    const ring = new THREE.Mesh(
      hexRing(CELL_RADIUS * 1.06, CELL_RADIUS * 0.92, 0.1),
      new THREE.MeshBasicMaterial({ color: 0xffffff })
    );
    ring.position.set(x, levelHeight(marked.level) - 0.02, z);
    world.add(ring);
  }

  const box = focusBox(data.scene, built.heights);
  const size = box.getSize(new THREE.Vector3());
  const centre = box.getCenter(new THREE.Vector3());
  const radius = Math.max(size.x, size.z, size.y, 10) * 0.5;

  const floor = new THREE.Mesh(
    new THREE.PlaneGeometry(radius * 16, radius * 16),
    // Only shadows are drawn on the table, so it has the same colour as the
    // page around the view and the pictures the server draws.
    new THREE.ShadowMaterial({ opacity: options.light ? 0.18 : 0.34 })
  );
  floor.rotation.x = -Math.PI / 2;
  floor.position.set(centre.x, -SMALL_STACKER - 0.01, centre.z);
  floor.receiveShadow = true;
  scene3.add(floor);

  scene3.add(
    options.light
      ? new THREE.HemisphereLight(0xffffff, 0x60666b, 1.6)
      : new THREE.HemisphereLight(0xffffff, 0xa9b6c2, 1.75)
  );
  const sun = new THREE.DirectionalLight(0xffffff, options.light ? 2.0 : 1.5);
  sun.position.set(centre.x - radius * 0.8, centre.y + radius * 1.8, centre.z + radius * 0.7);
  sun.target.position.copy(centre);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  sun.shadow.intensity = 0.55;
  sun.shadow.radius = 4;
  const sc = sun.shadow.camera;
  sc.left = sc.bottom = -radius * 1.5;
  sc.right = sc.top = radius * 1.5;
  sc.near = 1;
  sc.far = radius * 6;
  sun.shadow.bias = -0.0005;
  sun.shadow.normalBias = 0.03;
  scene3.add(sun, sun.target);

  const camera = new THREE.PerspectiveCamera(36, 1, 0.5, radius * 24);
  const controls = new OrbitControls(camera, renderer.domElement);
  controls.enableDamping = true;
  // Map-like: dragging moves the course across the table, right-drag (or
  // two fingers) turns it, the wheel or a pinch zooms. Panning stays parallel
  // to the table instead of following the screen.
  controls.screenSpacePanning = false;
  controls.mouseButtons = {
    LEFT: THREE.MOUSE.PAN,
    MIDDLE: THREE.MOUSE.DOLLY,
    RIGHT: THREE.MOUSE.ROTATE
  };
  // One finger is left to the page so it can scroll past the model; two
  // fingers move, zoom and, twisted, turn it. The controls switch touch
  // scrolling off on their element, so it has to be allowed again.
  controls.touches = { ONE: -1 as THREE.TOUCH, TWO: THREE.TOUCH.DOLLY_PAN };
  renderer.domElement.style.touchAction = 'pan-y';
  if (options.fullscreen) {
    // Nothing to scroll past here, so one finger moves the course.
    controls.touches.ONE = THREE.TOUCH.PAN;
    renderer.domElement.style.touchAction = 'none';
  }
  // The wheel scrolls the page until the model is clicked or focused, or
  // while Ctrl or Cmd is held, so scrolling past the view never gets stuck.
  controls.enableZoom = false;
  controls.maxPolarAngle = Math.PI * 0.47;
  controls.minDistance = 6;
  controls.maxDistance = radius * 6;
  controls.listenToKeyEvents(renderer.domElement);
  renderer.domElement.tabIndex = 0;

  const boxCorners = (b: THREE.Box3, top = b.max.y) => {
    const corners: THREE.Vector3[] = [];
    for (const x of [b.min.x, b.max.x])
      for (const y of [b.min.y, top])
        for (const z of [b.min.z, b.max.z]) corners.push(new THREE.Vector3(x, y, z));
    return corners;
  };

  /**
   * Places the camera along `dir` as close as it can get with all corners in
   * the picture and centred in it. Returns the point it looks at.
   */
  const fit = (dir: THREE.Vector3, corners: THREE.Vector3[], fill: number) => {
    const target = new THREE.Box3().setFromPoints(corners).getCenter(new THREE.Vector3());
    const extent = () => {
      camera.updateMatrixWorld();
      const b = new THREE.Box2();
      for (const c of corners) {
        const p = c.clone().project(camera);
        b.expandByPoint(new THREE.Vector2(p.x, p.y));
      }
      return b;
    };
    const place = (d: number) => {
      camera.position.copy(target).addScaledVector(dir, d);
      camera.lookAt(target);
    };
    // Fit the distance, then move the target so the pieces sit in the middle,
    // and fit once more.
    for (let round = 0; round < 3; round++) {
      let lo = radius * 0.05;
      let hi = radius * 20;
      for (let k = 0; k < 40; k++) {
        const mid = (lo + hi) / 2;
        place(mid);
        // Corners behind the camera project to misleading points.
        const infront = corners.every(
          (c) => c.clone().applyMatrix4(camera.matrixWorldInverse).z < -camera.near
        );
        const e = extent();
        const fits =
          infront &&
          Math.max(Math.abs(e.min.x), Math.abs(e.max.x), Math.abs(e.min.y), Math.abs(e.max.y)) <=
            fill;
        if (fits) hi = mid;
        else lo = mid;
      }
      place(hi);
      const c = extent().getCenter(new THREE.Vector2());
      if (round === 2) break;
      // Shift by the off-centre amount in the camera plane.
      const right = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 0);
      const up = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 1);
      const dist = camera.position.distanceTo(target);
      const halfH = Math.tan(THREE.MathUtils.degToRad(camera.fov) / 2) * dist;
      const halfW = halfH * camera.aspect;
      target.addScaledVector(right, c.x * halfW).addScaledVector(up, c.y * halfH);
    }
    return target;
  };

  /** Every few corners of the drawn shapes, in world space. */
  const drawnPoints = () => {
    const points: THREE.Vector3[] = [];
    world.updateMatrixWorld(true);
    built.group.traverse((o) => {
      if (!(o instanceof THREE.Mesh)) return;
      if (o instanceof THREE.InstancedMesh) {
        if (o === built.pick) return;
        const reach = new THREE.Box3();
        const spot = new THREE.Matrix4();
        o.geometry.computeBoundingBox();
        for (let i = 0; i < o.count; i++) {
          o.getMatrixAt(i, spot);
          reach.copy(o.geometry.boundingBox!).applyMatrix4(spot.premultiply(o.matrixWorld));
          points.push(...boxCorners(reach));
        }
        return;
      }
      const at = o.geometry.getAttribute('position');
      const step = Math.max(1, Math.floor(at.count / 400));
      for (let i = 0; i < at.count; i += step)
        points.push(new THREE.Vector3().fromBufferAttribute(at, i).applyMatrix4(o.matrixWorld));
    });
    return points.length ? points : boxCorners(box);
  };

  const resetCamera = () => {
    const dir = new THREE.Vector3(0.38, 0.72, 0.58).normalize();
    controls.target.copy(
      options.closeUp ? fit(dir, drawnPoints(), 0.88) : fit(dir, boxCorners(box), 0.94)
    );
    controls.update();
    requestRender();
  };

  /**
   * Places the camera for a printed picture: one steep view direction for
   * every step, so steps compare, with the placed pieces filling the picture
   * and centred in it.
   */
  const fitStill = () => {
    // Look across the course's shorter side, so its longer extent runs along
    // the landscape picture.
    const dir = (
      size.z > size.x * 1.1
        ? new THREE.Vector3(0.62, 0.95, 0.18)
        : new THREE.Vector3(0.18, 0.95, 0.62)
    ).normalize();
    // The badges stand on leader lines above the highest pieces.
    fit(dir, boxCorners(box, box.max.y + Math.max(3, radius * 0.12) * 2), 0.9);
    camera.near = 0.5;
    camera.far = radius * 40;
    camera.updateProjectionMatrix();
  };

  /**
   * Raises a step's print badges on their leader lines until none covers an
   * earlier one in the picture.
   */
  const separateBadges = (step: number) => {
    const badges = stepBadges[step] ?? [];
    camera.updateMatrixWorld();
    // A badge is drawn about 7% of the picture height across, which is 0.14
    // in normalised device units.
    const gap = 0.15;
    const placed: THREE.Vector2[] = [];
    const climb = Math.max(1.5, radius * 0.05);
    for (const b of badges) {
      const flat = (v: THREE.Vector3) => {
        // The world group mirrors z.
        const p = new THREE.Vector3(v.x, v.y, -v.z).project(camera);
        return new THREE.Vector2(p.x * camera.aspect, p.y);
      };
      let at = flat(b.label.position);
      for (let k = 0; k < 12 && placed.some((q) => q.distanceTo(at) < gap); k++) {
        b.label.position.y += climb;
        at = flat(b.label.position);
      }
      placed.push(at);
      b.leader.geometry.setFromPoints([b.base, b.label.position.clone()]);
    }
  };

  // Marbles and their routes
  const tracks: Track[] = [];
  const routeTubes: { route: THREE.Mesh; strong: THREE.Mesh }[] = [];
  // A released marble sets off when the marble that freed it arrives.
  // Pressing a starter or spinner releases all its marbles at once. Other
  // starts send theirs one after another, each once the one before has run
  // its way or waits in a piece.
  const rolling: Rolling[] = [];
  const pending: Omit<Track, 'timing'>[] = [];
  const rides: (Move & { tile: number })[][] = [];
  const releasesAtOnce = (start: number) =>
    /^(Starter|KstStarter|Spinner)$/.test(data.scene.tiles[start]?.kind ?? '');
  data.marbles.forEach((marble, i) => {
    const { points: path, waiting, rides: own, begins } = marbleWay(data.scene, marble);
    rolling[i] = {
      start: marble.start,
      releasedBy: marble.run.released_by ?? null,
      follows: (marble.run.sequence ?? 0) > 0 && !releasesAtOnce(marble.start),
      total: 0,
      stays: []
    };
    if (path.length < 2) return;
    const colour = MARBLE_COLOURS[i % MARBLE_COLOURS.length];
    const points = path.map((p) => new THREE.Vector3(...p));
    const heights = wayHeights(data.scene, marble.run.steps, begins, points.length);
    const lengths = [0];
    for (let k = 1; k < points.length; k++)
      lengths.push(lengths[k - 1] + points[k].distanceTo(points[k - 1]));
    let total = lengths[lengths.length - 1];
    const curve = new THREE.CatmullRomCurve3(points, false, 'catmullrom', 0.1);
    const tube = (radius: number, sides: number) => {
      const rings = points.length * 3;
      const g = new THREE.TubeGeometry(curve, rings, radius, sides);
      if (!slice) return g;
      const corners = g.getAttribute('position');
      const pieces = new Float32Array(corners.count * 3);
      let k = 1;
      for (let i = 0; i < corners.count; i++) {
        const along = (Math.floor(i / (sides + 1)) / rings) * total;
        while (k < lengths.length - 1 && lengths[k] < along) k++;
        const height = Math.max(heights[k - 1], heights[k]);
        pieces.set([corners.getX(i), corners.getZ(i), height], i * 3);
      }
      g.setAttribute(PIECE, new THREE.BufferAttribute(pieces, 3));
      return g;
    };
    const route = new THREE.Mesh(
      tube(0.11, 8),
      mats.sliced(
        new THREE.MeshBasicMaterial({ color: colour, transparent: true, opacity: 0.75 }),
        'route'
      )
    );
    world.add(route);
    // A thicker copy shown while this marble's route is highlighted.
    const strong = new THREE.Mesh(
      tube(0.24, 10),
      mats.sliced(new THREE.MeshBasicMaterial({ color: colour, transparent: !!slice }), 'highlight')
    );
    strong.visible = false;
    strong.renderOrder = 5;
    world.add(strong);
    routeTubes[i] = { route, strong };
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
    // Marbles that wait in one piece queue up behind each other.
    const stays = waiting.map(({ point, step }) => {
      const { tile, time = 0, waits } = marble.run.steps[step];
      const at = Math.max(0, lengths[point] - (waits?.place ?? 0) * 2.1 * MARBLE_RADIUS);
      return { at, tile, time, until: waits?.until ?? null };
    });
    const last = stays[stays.length - 1];
    if (last?.until === null) total = last.at;
    Object.assign(rolling[i], { total, stays });
    pending.push({ marble: i, mesh, points, heights, lengths, total });
    rides[i] = own.map(({ tile, from, to, entered, left }) => {
      const local = (side: number | null) =>
        side === null ? null : localSide(side, data.scene.tiles[tile].rotation);
      return {
        tile,
        from: lengths[from],
        to: lengths[to],
        entered: local(entered),
        left: local(left)
      };
    });
  });
  const timings = timing(rolling, MARBLE_GAP);
  for (const track of pending) {
    track.mesh.visible = timings[track.marble].delay === 0;
    tracks.push({ ...track, timing: timings[track.marble] });
  }

  // When the moving part of each piece has something to do.
  const moves = new Map<number, Move[]>();
  const addMove = (tile: number, move: Move) =>
    moves.set(
      tile,
      [...(moves.get(tile) ?? []), move].sort((a, b) => a.from - b.from)
    );
  timings.forEach((t, i) => {
    if (rolling[i].releasedBy === null)
      addMove(rolling[i].start, { from: t.delay, to: t.delay, entered: null, left: null });
    for (const r of rides[i] ?? [])
      if (r.to <= rolling[i].total)
        addMove(r.tile, { ...r, from: reached(t, r.from), to: reached(t, r.to) });
  });

  let playing = false;
  let distance = 0;
  let restartAt = 0;
  let last = performance.now();
  let frame = 0;

  const place = () => {
    for (const part of built.moving) part.pose(moves, distance);
    for (const t of tracks) {
      t.mesh.visible = distance >= t.timing.delay;
      const d = progress(t.timing, t.total, distance);
      let k = 1;
      while (k < t.lengths.length - 1 && t.lengths[k] < d) k++;
      const span = t.lengths[k] - t.lengths[k - 1] || 1;
      t.mesh.position.lerpVectors(t.points[k - 1], t.points[k], (d - t.lengths[k - 1]) / span);
      const { x, z } = t.mesh.position;
      t.mesh.userData.piece = [x, z, Math.max(t.heights[k - 1], t.heights[k])] satisfies Piece;
    }
  };

  // Cutting and following
  const highest = levels[levels.length - 1] ?? 0;
  // Seconds in which the cut goes most of the way to a new level.
  const EASE = 0.09;
  let level = levels.length;
  let followed: number | null = null;
  const cut: Cut = { height: highest, band: 1 };
  // Tells the followed marble from its route, which has its colour.
  const rim = ringSprite();
  const follow: Follow = { amount: 0, marble: [0, 0, 0], height: 0, eye: [0, 0, 0] };

  /** Moves cut and followed place on by `dt` seconds. True until they rest. */
  const slide = (dt: number): boolean => {
    if (!slice) return false;
    const ease = reducedMotion ? 1 : 1 - Math.exp(-dt / EASE);
    const near = (now: number, to: number, close: number) =>
      Math.abs(to - now) < close ? to : now + (to - now) * ease;
    const target = levels[level - 1];
    cut.height = near(cut.height, target, 0.02);
    cut.band = 1 + Math.abs(target - cut.height) * 0.6;

    const track = tracks.find((t) => t.marble === followed);
    if (track) {
      const { position } = track.mesh;
      const [x, y, z] = follow.marble;
      const height = (track.mesh.userData.piece as Piece)[2];
      // A jump in time fades in anew at the other place.
      if (position.distanceTo(new THREE.Vector3(x, y, z)) > 3) {
        follow.amount = 0;
        follow.height = height;
      }
      follow.marble = position.toArray();
      follow.height = near(follow.height, height, 0.02);
    }
    follow.amount = near(follow.amount, track ? 1 : 0, 0.01);
    follow.eye = [camera.position.x, camera.position.y, -camera.position.z];
    slice.set(cut, follow);

    const hides = follow.amount > 0 || cut.height < highest;
    for (const o of [built.outline, ...(stepGroups ?? []).map((g) => g.outline)])
      if (o) o.visible = hides;
    for (const o of stepGroups?.[shownStep ?? -1]?.mark.children ?? [])
      o.visible = slice.hidden([0, 0, o.userData.height]) < 0.5;
    for (const t of tracks) {
      const hidden = slice.hidden(t.mesh.userData.piece);
      t.mesh.scale.setScalar(t.marble === followed ? 1.25 : 1 - 0.55 * hidden);
      t.mesh.castShadow = hidden < 0.5;
    }
    const settled = track ? (track.mesh.userData.piece as Piece)[2] : follow.height;
    return cut.height !== target || follow.amount !== (track ? 1 : 0) || follow.height !== settled;
  };

  const setLevel = (to: number) => {
    level = Math.max(1, Math.min(levels.length, to));
    followed = null;
    rim.removeFromParent();
    options.onSlice?.(level, followed);
    requestRender();
  };

  // Build steps are built on first use, one merged group per step, plus a
  // brass outline on the tiles each step adds.
  let stepGroups:
    | {
        model: THREE.Group;
        outline: THREE.LineSegments | null;
        mark: THREE.Group;
        around: THREE.Box3 | null;
      }[]
    | null = null;

  let shownStep: number | null = null;
  let inSight = true;
  // Frames are drawn only while something moves: the marble, or the camera
  // while it settles after a drag.
  const tick = (now: number) => {
    frame = 0;
    const dt = Math.min(0.05, (now - last) / 1000);
    last = now;
    let again = false;
    if (playing && tracks.length) {
      const longest = Math.max(...tracks.map((t) => t.timing.end));
      if (restartAt) {
        if (now >= restartAt) {
          restartAt = 0;
          distance = 0;
        }
      } else if (distance >= longest) restartAt = now + 1200;
      // Goes on after the last marble has arrived, so that arms swing back.
      distance += MARBLE_SPEED * dt;
      place();
      again = true;
    }
    if (controls.update()) again = true;
    if (slide(dt)) again = true;
    renderer.render(scene3, camera);
    if (options.onStats) recordStats(now, again);
    if (again) requestRender();
  };

  // Frame times count only between consecutive frames of one movement, so a
  // pause in render-on-demand does not show up as a slow frame.
  const frameTimes: number[] = [];
  let previousFrame = 0;
  let lastReport = 0;
  function recordStats(now: number, moving: boolean) {
    if (previousFrame && now - previousFrame < 250) {
      frameTimes.push(now - previousFrame);
      if (frameTimes.length > 60) frameTimes.shift();
    }
    previousFrame = moving ? now : 0;
    if (moving && now - lastReport < 500) return;
    lastReport = now;
    const info = renderer.info;
    const size = renderer.getSize(new THREE.Vector2());
    options.onStats?.({
      triangles: info.render.triangles,
      calls: info.render.calls,
      geometries: info.memory.geometries,
      textures: info.memory.textures,
      pixelRatio: renderer.getPixelRatio(),
      width: Math.round(size.x),
      height: Math.round(size.y),
      buildMs,
      frameAvg: frameTimes.length
        ? frameTimes.reduce((a, b) => a + b, 0) / frameTimes.length
        : null,
      frameWorst: frameTimes.length ? Math.max(...frameTimes) : null,
      idle: !moving
    });
  }
  function requestRender() {
    if (!frame && inSight) {
      last = Math.min(last, performance.now());
      frame = requestAnimationFrame(tick);
    }
  }
  controls.addEventListener('change', requestRender);

  const canvas = renderer.domElement;
  const engage = () => (controls.enableZoom = true);
  const disengage = () => (controls.enableZoom = false);
  // Runs before the controls' own wheel listener on the same element.
  const onWheelCapture = (e: WheelEvent) => {
    if (e.ctrlKey || e.metaKey) controls.enableZoom = true;
    else if (document.activeElement !== canvas) {
      controls.enableZoom = false;
      options.onZoomHint?.();
    }
  };
  canvas.addEventListener('pointerdown', engage);
  canvas.addEventListener('focus', engage);
  canvas.addEventListener('blur', disengage);
  canvas.addEventListener('wheel', onWheelCapture, { capture: true });

  // Twisting two fingers turns the model with them, as on a map.
  let twist: number | null = null;
  const onTouch = (e: TouchEvent) => {
    if (e.touches.length !== 2) {
      twist = null;
      return;
    }
    // Keeps the browser from scrolling or zooming the page with this gesture.
    e.preventDefault();
    const [a, b] = [e.touches[0], e.touches[1]];
    const angle = Math.atan2(b.clientY - a.clientY, b.clientX - a.clientX);
    if (twist !== null && e.type === 'touchmove') {
      let turn = angle - twist;
      if (turn > Math.PI) turn -= 2 * Math.PI;
      if (turn < -Math.PI) turn += 2 * Math.PI;
      camera.position
        .sub(controls.target)
        .applyAxisAngle(new THREE.Vector3(0, 1, 0), turn)
        .add(controls.target);
      controls.update();
      requestRender();
    }
    twist = angle;
  };
  const touchEvents = ['touchstart', 'touchmove', 'touchend', 'touchcancel'] as const;
  for (const type of touchEvents) canvas.addEventListener(type, onTouch, { passive: false });

  const resize = () => {
    const w = container.clientWidth;
    const h = container.clientHeight;
    renderer.setSize(w, h, false);
    camera.aspect = w / Math.max(h, 1);
    camera.updateProjectionMatrix();
    requestRender();
  };
  const observer = new ResizeObserver(resize);
  observer.observe(container);
  // Nothing is drawn while the view is scrolled out of sight.
  const sight = new IntersectionObserver((entries) => {
    inSight = entries[entries.length - 1].isIntersecting;
    if (inSight) requestRender();
  });
  sight.observe(container);
  resize();
  resetCamera();

  // Hover and tap show the piece under the pointer.
  const raycaster = new THREE.Raycaster();
  const pointer = new THREE.Vector2();
  let down: { x: number; y: number } | null = null;

  // One highlight, moved to the piece under the pointer: an accent ring at
  // its foot and a translucent column over its height, drawn on top of
  // everything so it shows through pieces in front.
  const highlight = new THREE.Group();
  const ringMat = new THREE.MeshBasicMaterial({
    color: mats.c.marble,
    depthTest: false,
    transparent: true
  });
  const glowMat = new THREE.MeshBasicMaterial({
    color: mats.c.marble,
    depthTest: false,
    depthWrite: false,
    transparent: true,
    opacity: 0.22
  });
  const ring = new THREE.Mesh(hexRing(CELL_RADIUS * 1.04, CELL_RADIUS * 0.9, 0.06), ringMat);
  const glow = new THREE.Mesh(hexPrism(CELL_RADIUS * 0.98, 1), glowMat);
  const topRing = ring.clone();
  ring.renderOrder = topRing.renderOrder = glow.renderOrder = 20;
  highlight.add(ring, glow, topRing);
  highlight.visible = false;
  world.add(highlight);
  const pickMatrix = new THREE.Matrix4();
  const pickPos = new THREE.Vector3();
  const pickScale = new THREE.Vector3();
  const pickQuat = new THREE.Quaternion();
  const highlightTile = (id: number | null) => {
    if (id === null) {
      if (highlight.visible) {
        highlight.visible = false;
        requestRender();
      }
      return;
    }
    built.pick.getMatrixAt(id, pickMatrix);
    pickMatrix.decompose(pickPos, pickQuat, pickScale);
    highlight.position.copy(pickPos);
    glow.scale.set(1, Math.max(pickScale.y, 0.3), 1);
    ring.position.y = 0.01;
    topRing.position.y = Math.max(pickScale.y, 0.3) + 0.01;
    highlight.visible = true;
    requestRender();
  };

  const pickAt = (clientX: number, clientY: number) => {
    const rect = renderer.domElement.getBoundingClientRect();
    pointer.set(
      ((clientX - rect.left) / rect.width) * 2 - 1,
      -((clientY - rect.top) / rect.height) * 2 + 1
    );
    raycaster.setFromCamera(pointer, camera);
    const hit = raycaster.intersectObject(built.pick, false).find(({ instanceId }) => {
      if (!slice || instanceId === undefined) return true;
      const { cell, level } = data.scene.tiles[instanceId];
      return slice.hidden([...cellCentre(cell), level]) < 0.5;
    });
    if (hit?.instanceId === undefined) {
      highlightTile(null);
      return options.onHover?.(null);
    }
    const tile = data.scene.tiles[hit.instanceId];
    highlightTile(hit.instanceId);
    options.onHover?.({
      tile: hit.instanceId,
      name: pieceLabel(tile.kind),
      level: tile.level,
      cell: tile.cell,
      rotation: tile.rotation,
      x: clientX - rect.left,
      y: clientY - rect.top
    });
  };
  /** The marble within a fingertip of a place on the screen. */
  const marbleAt = (clientX: number, clientY: number, reach: number): number | null => {
    const rect = renderer.domElement.getBoundingClientRect();
    let found: number | null = null;
    let nearest = reach;
    for (const t of tracks) {
      if (!t.mesh.visible) continue;
      const p = t.mesh.getWorldPosition(new THREE.Vector3()).project(camera);
      const away = Math.hypot(
        rect.left + ((p.x + 1) / 2) * rect.width - clientX,
        rect.top + ((1 - p.y) / 2) * rect.height - clientY
      );
      if (away < nearest) [found, nearest] = [t.marble, away];
    }
    return found;
  };
  const onMove = (e: PointerEvent) => {
    if (e.pointerType === 'mouse' && e.buttons === 0) pickAt(e.clientX, e.clientY);
  };
  const onDown = (e: PointerEvent) => (down = { x: e.clientX, y: e.clientY });
  const onUp = (e: PointerEvent) => {
    if (down && Math.hypot(e.clientX - down.x, e.clientY - down.y) < 6) {
      const reach = e.pointerType === 'mouse' ? 14 : 26;
      const marble = options.onMarble ? marbleAt(down.x, down.y, reach) : null;
      if (marble === null) pickAt(e.clientX, e.clientY);
      else options.onMarble?.(marble);
    }
    down = null;
  };
  const onLeave = () => {
    highlightTile(null);
    options.onHover?.(null);
  };
  const el = renderer.domElement;
  el.addEventListener('pointermove', onMove);
  el.addEventListener('pointerdown', onDown);
  el.addEventListener('pointerup', onUp);
  el.addEventListener('pointerleave', onLeave);

  // Print badges of each step, so a picture can move them apart.
  const stepBadges: { label: THREE.Sprite; leader: THREE.Line; base: THREE.Vector3 }[][] = [];
  const print = !!options.light;
  const markMat = new THREE.MeshBasicMaterial({ color: print ? 0x15191c : 0xf0b33c });
  const leaderMat = new THREE.LineBasicMaterial({ color: 0x15191c, depthTest: false });
  // Only the marbles and their route tubes give way to the build steps. The
  // highlight copies, hover highlight and labels keep their own visibility.
  const routes = (): THREE.Object3D[] => [
    ...routeTubes.filter(Boolean).map((t) => t.route),
    ...tracks.map((t) => t.mesh)
  ];
  const stepModel = (s: BuildStep) =>
    buildCourse(
      data.scene,
      mats,
      {
        layers: new Set(s.layers),
        tiles: new Set(s.tiles),
        pillars: new Set(s.pillars),
        walls: new Set(s.walls),
        rails: new Set(s.rails)
      },
      models,
      print
    );
  /** Shows and fades the pieces for the current step. */
  const showPieces = () => {
    const step = shownStep;
    built.group.visible = step === null;
    stepGroups?.forEach((g, i) => {
      g.model.visible = step !== null && i <= step;
      g.mark.visible = step === i;
      setDimmed(g.model, step !== null && i < step, print);
    });
  };
  const setStep = (step: number | null) => {
    shownStep = step;
    if (step !== null && !stepGroups) {
      stepGroups = (options.steps ?? []).map((s) => {
        const { group: model, outline } = stepModel(s);
        const mark = new THREE.Group();
        for (const i of s.tiles) {
          const t = data.scene.tiles[i];
          const [x, z] = cellCentre(t.cell);
          const ring = new THREE.Mesh(
            hexRing(CELL_RADIUS * (print ? 1.08 : 1.02), CELL_RADIUS * (print ? 0.84 : 0.9), 0.08),
            markMat
          );
          // On top of the tile, but under a mechanism standing on it.
          ring.userData.height = t.level;
          ring.position.set(
            x,
            levelHeight(t.level) +
              (isTower(t.kind) ? 0 : Math.min(built.heights[i], TILE_TOP)) +
              0.01,
            z
          );
          mark.add(ring);
        }
        const around = new THREE.Box3();
        const badges: (typeof stepBadges)[number] = [];
        stepBadges.push(badges);
        s.placements.forEach((p, n) => {
          let cell: [number, number];
          let base: number;
          let top: number;
          if (p.tile >= 0) {
            const t = data.scene.tiles[p.tile];
            cell = t.cell;
            base = levelHeight(t.level);
            top = base + (isTower(t.kind) ? TOWER_STACKERS * SMALL_STACKER : 1.2);
          } else {
            const pillar = data.scene.pillars[-1 - p.tile];
            cell = pillar.cell;
            base = levelHeight(pillar.lower);
            top = levelHeight(pillar.upper);
          }
          const [x, z] = cellCentre(cell);
          const label = numberSprite(n + 1, print);
          // For print the badges stand on leader lines of three heights, so
          // the badges of neighbouring pieces do not cover each other.
          const lift = print ? Math.max(3, radius * 0.12) * (1 + (n % 3) * 0.5) : 1.6;
          label.position.set(x, top + lift, z);
          label.userData.height = base / SMALL_STACKER;
          mark.add(label);
          if (print) {
            const leader = new THREE.Line(
              new THREE.BufferGeometry().setFromPoints([
                new THREE.Vector3(x, top, z),
                new THREE.Vector3(x, top + lift, z)
              ]),
              leaderMat
            );
            leader.renderOrder = 9;
            mark.add(leader);
            badges.push({ label, leader, base: new THREE.Vector3(x, top, z) });
          }
          // The world group mirrors z.
          around.expandByPoint(new THREE.Vector3(x - CELL_RADIUS, base, -z - CELL_RADIUS));
          around.expandByPoint(new THREE.Vector3(x + CELL_RADIUS, top + 2, -z + CELL_RADIUS));
        });
        world.add(model, mark);
        return { model, outline, mark, around: s.placements.length ? around : null };
      });
    }
    showPieces();
    if (slice && step !== null) {
      // What the step adds is never cut away.
      const added = (options.steps ?? [])[step]?.tiles.map((i) => data.scene.tiles[i].level) ?? [];
      const needed = levelFor(levels, Math.max(0, ...added));
      if (needed > level || followed !== null) setLevel(Math.max(needed, level));
    }
    for (const o of routes()) o.visible = step === null;
    // Released marbles stay hidden until their trigger arrives.
    if (step === null) place();
    applyHighlight(step === null ? highlighted : null);
    // Keep the view direction and show all of the step's new pieces, with
    // some of their surroundings.
    const around = step !== null ? stepGroups?.[step]?.around : null;
    if (around) {
      const dir = camera.position.clone().sub(controls.target).normalize();
      const area = around
        .clone()
        .expandByVector(new THREE.Vector3(CELL_RADIUS * 3, 0, CELL_RADIUS * 3));
      controls.target.copy(fit(dir, boxCorners(area), 0.94));
      controls.update();
    }
    if (step !== null) setPlaying(false);
    requestRender();
  };

  const pointed = new THREE.Group();
  world.add(pointed);
  const pointOut: CourseView['pointOut'] = (spots) => {
    for (const mesh of pointed.children) if (mesh instanceof THREE.Mesh) mesh.geometry.dispose();
    pointed.clear();
    for (const s of spots) {
      const [x, z] = cellCentre(s.cell);
      const height = Math.max(levelHeight(s.upper) - levelHeight(s.lower), 0.3);
      const column = new THREE.Mesh(hexPrism(CELL_RADIUS * 0.98, height), glowMat);
      const foot = new THREE.Mesh(hexRing(CELL_RADIUS * 1.04, CELL_RADIUS * 0.88, 0.06), ringMat);
      column.position.set(x, levelHeight(s.lower), z);
      foot.position.set(x, levelHeight(s.upper), z);
      column.renderOrder = foot.renderOrder = 20;
      pointed.add(column, foot);
    }
    requestRender();
  };

  let highlighted: number | null = null;
  function applyHighlight(index: number | null) {
    routeTubes.forEach((t, i) => {
      if (!t) return;
      const mat = t.route.material as THREE.MeshBasicMaterial;
      mat.opacity = index === null ? 0.75 : i === index ? 0 : 0.15;
      t.strong.visible = i === index;
    });
    requestRender();
  }

  const setPlaying = (value: boolean) => {
    playing = value && tracks.length > 0;
    options.onPlayingChange?.(playing);
    requestRender();
  };
  place();
  if (options.autoplay) setPlaying(true);

  let disposed = false;
  if (!models)
    loadModels(data.scene).then(
      () => {
        models = loadedModels(data.scene);
        if (disposed || !models) return;
        const from = performance.now();
        const discard = (g: THREE.Group) => {
          world.remove(g);
          g.traverse((o) => {
            if (o instanceof THREE.Mesh || o instanceof THREE.LineSegments) o.geometry.dispose();
          });
        };
        discard(built.group);
        built = buildCourse(data.scene, mats, undefined, models, print);
        buildMs = performance.now() - from;
        world.add(built.group);
        if (shownStep === null) place();
        stepGroups?.forEach((g, i) => {
          discard(g.model);
          ({ group: g.model, outline: g.outline } = stepModel((options.steps ?? [])[i]));
          world.add(g.model);
        });
        showPieces();
        renderer.domElement.dataset.models = 'loaded';
        requestRender();
      },
      // The simple shapes stay.
      () => {}
    );

  return {
    setStep,
    pointOut,
    highlightRoute(index: number | null) {
      highlighted = index;
      applyHighlight(index);
    },
    levels: levels.length,
    setLevel,
    follow(index: number | null) {
      followed = slice ? index : null;
      rim.removeFromParent();
      tracks.find((t) => t.marble === followed)?.mesh.add(rim);
      if (followed !== null) level = levels.length;
      options.onSlice?.(level, followed);
      requestRender();
    },
    play: () => setPlaying(true),
    restart: () => {
      distance = 0;
      restartAt = 0;
      place();
      setPlaying(true);
    },
    pause: () => setPlaying(false),
    get playing() {
      return playing;
    },
    resetCamera,
    still(step: number, width: number, height: number) {
      renderer.setPixelRatio(1);
      renderer.setSize(width, height, false);
      camera.aspect = width / height;
      camera.updateProjectionMatrix();
      setStep(step);
      fitStill();
      separateBadges(step);
      renderer.render(scene3, camera);
      // Read the drawing buffer in the same task as the render, before the
      // browser may clear it.
      return renderer.domElement.toDataURL('image/jpeg', 0.85);
    },
    dispose() {
      disposed = true;
      if (frame) cancelAnimationFrame(frame);
      observer.disconnect();
      sight.disconnect();
      controls.dispose();
      canvas.removeEventListener('pointerdown', engage);
      canvas.removeEventListener('focus', engage);
      canvas.removeEventListener('blur', disengage);
      canvas.removeEventListener('wheel', onWheelCapture, { capture: true });
      for (const type of touchEvents) canvas.removeEventListener(type, onTouch);
      el.removeEventListener('pointermove', onMove);
      el.removeEventListener('pointerdown', onDown);
      el.removeEventListener('pointerup', onUp);
      el.removeEventListener('pointerleave', onLeave);
      scene3.traverse((o) => {
        if (o instanceof THREE.Mesh || o instanceof THREE.LineSegments) o.geometry.dispose();
      });
      mats.dispose();
      environment.dispose();
      renderer.dispose();
      // Browsers allow only about 16 contexts and otherwise keep this one, with
      // its graphics memory, until the next garbage collection.
      renderer.forceContextLoss();
      el.remove();
    }
  };
}
