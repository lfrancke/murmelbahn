<!-- Top view of one build step for paper: told by outline and hatching, not by colour. -->
<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import type { Lang } from '$lib/i18n/lang';
  import {
    CELL_RADIUS,
    cellCentre,
    exitPoint,
    family,
    isTower,
    layerCells,
    worldSide
  } from '$lib/scene/geometry';
  import { outline, type Grid, type Line } from '$lib/scene/grid';
  import { stackShort, type BuildStep } from '$lib/scene/steps';
  import type { Scene } from '$lib/scene/types';

  let {
    scene,
    grid,
    steps,
    current
  }: {
    scene: Scene;
    grid: Grid;
    steps: BuildStep[];
    /** Index of the step the plan is for. */
    current: number;
  } = $props();
  const id = $props.id();
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));
  const step = $derived(steps[current]);
  const before = $derived(steps.slice(0, current));

  type Cell = [number, number];
  const hex = ([x, z]: Cell, r: number, half = false) =>
    Array.from({ length: half ? 4 : 6 }, (_, i) => {
      const a = (Math.PI / 3) * i;
      return `${(x + r * Math.cos(a)).toFixed(2)},${(-z + r * Math.sin(a)).toFixed(2)}`;
    }).join(' ');
  const path = (lines: Line[]) =>
    lines.map((l) => `M${l.map((n) => n.toFixed(2)).join(' ')}`).join('');

  const hatch = Array.from({ length: 5 }, (_, i) => {
    // Slanted lines, each as long as the cell is wide there.
    const off = (i - 2) * 0.75;
    const reach = 1.75 - Math.abs(off) * 0.45;
    const [dx, dy] = [Math.SQRT1_2, -Math.SQRT1_2];
    const point = (s: number) =>
      `${(off * -dy + s * dx).toFixed(2)} ${(off * dx + s * dy).toFixed(2)}`;
    return `M${point(-reach)}L${point(reach)}`;
  }).join('');

  const layerPath = (index: number) => {
    const l = scene.layers[index];
    const cells = layerCells(l.kind, l.cell, new Set()).cells;
    return path(outline(cells.map((c): Cell => [l.cell[0] + c[0], l.cell[1] + c[1]])));
  };
  const clear = (index: number) => !scene.layers[index].kind.startsWith('BaseLayer');
  const wallLine = (index: number) => {
    const w = scene.walls[index];
    const [a, b] = [cellCentre(w.from), cellCentre(w.to)];
    return { x1: a[0], y1: -a[1], x2: b[0], y2: -b[1] };
  };
  const railLine = (index: number) => {
    const [a, b] = scene.rails[index].ends.map((e) => e.point);
    return a && b ? { x1: a[0], y1: -a[2], x2: b[0], y2: -b[2] } : null;
  };
  const railName = (index: number) => {
    const { length } = scene.rails[index];
    return length
      ? { Short: m.plan.railShort, Medium: m.plan.railMedium, Long: m.plan.railLong }[length]
      : '';
  };

  /** Ways stop short of the outline of their piece. */
  const WAY_END = 0.9;
  const shown = (tile: number) => {
    const { kind } = scene.tiles[tile];
    return family(kind) !== 'stacker' || isTower(kind);
  };
  const tileShape = (tile: number) => {
    const { kind, cell, rotation } = scene.tiles[tile];
    const [x, z] = cellCentre(cell);
    const ways = (scene.grooves[kind] ?? []).map(([a, b]) => {
      const [p, q] = [a, b].map((side) => {
        const [px, , pz] = exitPoint(cell, worldSide(side, rotation), 0);
        return [x + (px - x) * WAY_END, 0, z + (pz - z) * WAY_END];
      });
      return `M${p[0].toFixed(2)} ${(-p[2]).toFixed(2)}Q${x.toFixed(2)} ${(-z).toFixed(2)} ${q[0].toFixed(2)} ${(-q[2]).toFixed(2)}`;
    });
    return { centre: [x, z] as Cell, ways: ways.join('') };
  };
  const byLevel = (a: number, b: number) => scene.tiles[a].level - scene.tiles[b].level;
  const oldTiles = $derived(
    before
      .flatMap((s) => s.tiles)
      .filter(shown)
      .sort(byLevel)
      .map(tileShape)
  );
  const newTiles = $derived(step.tiles.filter(shown).sort(byLevel).map(tileShape));

  /** Numbers and heights per cell: one step can put a piece on top of another. */
  const labels = $derived.by(() => {
    const cells: { key: string; at: Cell; numbers: number[]; height: string }[] = [];
    step.placements.forEach((p, i) => {
      const pillar = p.tile < 0 ? scene.pillars[-1 - p.tile] : null;
      const cell = pillar ? pillar.cell : scene.tiles[p.tile].cell;
      const small = pillar ? pillar.upper - pillar.lower : scene.tiles[p.tile].stackers;
      const key = cell.join();
      let label = cells.find((c) => c.key === key);
      if (!label) {
        label = { key, at: cellCentre(cell), numbers: [], height: '' };
        cells.push(label);
      }
      label.numbers.push(i + 1);
      label.height ||= stackShort(small, lang);
    });
    return cells.map(({ at, numbers, height }) => ({
      x: at[0],
      y: -at[1] - (height ? 0.75 : 0),
      number: numbers.join('+'),
      width: 2.3 + (numbers.length - 1) * 1.5,
      height
    }));
  });

  const MARGIN = 3;
  const viewBox = $derived(
    [
      grid.box.x - MARGIN,
      grid.box.y - MARGIN,
      grid.box.width + 2 * MARGIN,
      grid.box.height + MARGIN + 0.4
    ]
      .map((n) => n.toFixed(1))
      .join(' ')
  );
</script>

<svg {viewBox} role="img" aria-label={m.print.planOf(current + 1)}>
  <defs>
    <!-- Lines and not a pattern, which would end up as a large picture in a PDF. -->
    <g id="{id}-old">
      <polygon points={hex([0, 0], CELL_RADIUS * 0.9)} class="old" />
      <path d={hatch} class="hatch" />
    </g>
  </defs>
  {#each grid.cells as { cell, half } (cell.join())}
    <polygon points={hex(cellCentre(cell), CELL_RADIUS, half)} class="cell" />
  {/each}
  <path d={path(grid.borders)} class="plate" />

  {#each before.flatMap((s) => s.pillars) as p (p)}
    {@const [x, z] = cellCentre(scene.pillars[p].cell)}
    <use href="#{id}-old" {x} y={-z} />
  {/each}
  {#each oldTiles as tile, i (i)}
    <use href="#{id}-old" x={tile.centre[0]} y={-tile.centre[1]} />
    <path d={tile.ways} class="old-way" />
  {/each}
  {#each before.flatMap((s) => s.walls) as w (w)}
    <line {...wallLine(w)} class="old-wall" />
  {/each}
  {#each before.flatMap((s) => s.rails) as r (r)}
    {@const line = railLine(r)}
    {#if line}<line {...line} class="old-rail" />{/if}
  {/each}
  {#each before.flatMap((s) => s.layers).filter(clear) as l (l)}
    <path d={layerPath(l)} class="old-layer" />
  {/each}

  {#each step.layers.filter(clear) as l (l)}
    <path d={layerPath(l)} class="layer" />
  {/each}
  {#each step.walls as w (w)}
    <line {...wallLine(w)} class="wall" />
  {/each}
  {#each step.pillars as p (p)}
    <polygon points={hex(cellCentre(scene.pillars[p].cell), CELL_RADIUS * 0.9)} class="new" />
  {/each}
  {#each newTiles as tile, i (i)}
    <polygon points={hex(tile.centre, CELL_RADIUS * 0.92)} class="new" />
    <path d={tile.ways} class="way" />
    <path d={tile.ways} class="way-inner" />
  {/each}
  {#each step.rails as r (r)}
    {@const line = railLine(r)}
    {#if line}
      <line {...line} class="rail" />
      <line {...line} class="rail-inner" />
    {/if}
  {/each}
  {#each step.rails as r (r)}
    {@const line = railLine(r)}
    {@const name = railName(r)}
    {#if line && name}
      {@const x = (line.x1 + line.x2) / 2}
      {@const y = (line.y1 + line.y2) / 2}
      <rect x={x - 0.85} y={y - 0.85} width="1.7" height="1.7" class="disc" />
      <text {x} y={y + 0.52} class="rail-name">{name}</text>
    {/if}
  {/each}
  {#each labels as l (l.number)}
    <rect
      x={l.x - l.width / 2}
      y={l.y - 1.15}
      width={l.width}
      height="2.3"
      rx="1.15"
      class="disc"
    />
    <text x={l.x} y={l.y + 0.66} class="number">{l.number}</text>
    {#if l.height}
      {@const width = 0.66 * l.height.length + 0.4}
      <rect x={l.x - width / 2} y={l.y + 1.2} {width} height="1.45" class="height-ground" />
      <text x={l.x} y={l.y + 2.42} class="height">{l.height}</text>
    {/if}
  {/each}

  {#each grid.columns as c (c.name)}
    <text x={c.x} y={grid.box.y - 0.8} class="edge">{c.name}</text>
  {/each}
  {#each grid.left as r (r.name)}
    <text x={grid.box.x - 1.4} y={r.y + 0.55} class="edge">{r.name}</text>
  {/each}
  {#each grid.right as r (r.name)}
    <text x={grid.box.x + grid.box.width + 1.4} y={r.y + 0.55} class="edge">{r.name}</text>
  {/each}
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    height: auto;
    background: #fff;
    print-color-adjust: exact;
    -webkit-print-color-adjust: exact;
  }
  path,
  line {
    fill: none;
  }
  .cell {
    fill: #fff;
    stroke: #c2c2c2;
    stroke-width: 0.1;
  }
  .plate {
    stroke: #6a6a6a;
    stroke-width: 0.22;
  }
  .old {
    fill: #fff;
    stroke: #8c8c8c;
    stroke-width: 0.16;
  }
  .hatch {
    stroke: #b4b4b4;
    stroke-width: 0.16;
  }
  .old-way {
    stroke: #8c8c8c;
    stroke-width: 0.4;
  }
  .old-rail {
    stroke: #8c8c8c;
    stroke-width: 0.45;
  }
  .old-wall {
    stroke: #8c8c8c;
    stroke-width: 0.8;
  }
  .old-layer {
    stroke: #6a6a6a;
    stroke-width: 0.2;
    stroke-dasharray: 0.7 0.7;
  }
  .layer {
    stroke: #000;
    stroke-width: 0.5;
    stroke-dasharray: 1.1 1;
  }
  .wall,
  .old-wall {
    stroke-linecap: round;
  }
  .wall {
    stroke: #000;
    stroke-width: 1;
  }
  .new {
    fill: #fff;
    stroke: #000;
    stroke-width: 0.5;
  }
  .way,
  .rail {
    stroke: #000;
    stroke-width: 1;
  }
  .way-inner,
  .rail-inner {
    stroke: #fff;
    stroke-width: 0.6;
  }
  .disc {
    fill: #fff;
    stroke: #000;
    stroke-width: 0.2;
  }
  .height-ground {
    fill: #fff;
  }
  text {
    fill: #000;
    font-family: 'Barlow Condensed', sans-serif;
    font-weight: 700;
    text-anchor: middle;
  }
  .number {
    font-size: 2px;
  }
  .height {
    font-size: 1.55px;
  }
  .rail-name {
    font-size: 1.5px;
  }
  .edge {
    font-size: 1.6px;
    font-weight: 600;
  }
</style>
