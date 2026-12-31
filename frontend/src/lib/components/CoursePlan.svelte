<script lang="ts">
  import { page } from '$app/state';
  import { t } from '$lib/i18n/messages';
  import type { Lang } from '$lib/i18n/lang';
  import { pieceLabel } from '$lib/scene/names';
  import {
    CELL_RADIUS,
    cellCentre,
    exitPoint,
    family,
    layerCells,
    marblePath,
    worldSide,
    type Family
  } from '$lib/scene/geometry';
  import { COLOURS, FAMILY_COLOURS, LIGHT_COLOURS, MARBLE_COLOURS, css } from '$lib/scene/palette';
  import { stackShort } from '$lib/scene/steps';
  import type { SceneResponse } from '$lib/scene/types';

  let {
    data,
    built,
    marked,
    builtRails,
    compact = false,
    light = false
  }: {
    data: SceneResponse;
    /** Tiles to draw; all when absent. */
    built?: Set<number>;
    /** Tiles to mark, such as those the current build step adds. */
    marked?: Set<number>;
    /** Rails to draw; all when absent. */
    builtRails?: Set<number>;
    /** Leaves out the marble routes and the legend. */
    compact?: boolean;
    /** Light pieces on white, for printing. */
    light?: boolean;
  } = $props();
  // A page can show several plans, one per build step.
  const titleId = $props.id();
  const scene = $derived(data.scene);
  const colours = $derived(light ? LIGHT_COLOURS : COLOURS);

  // Top view: x to the right, the format's z pointing up, as the 3D camera
  // starts out.
  const hex = (x: number, z: number, r: number) =>
    Array.from({ length: 6 }, (_, i) => {
      const a = (Math.PI / 3) * i;
      return `${(x + r * Math.cos(a)).toFixed(2)},${(-(z + r * Math.sin(a))).toFixed(2)}`;
    }).join(' ');

  const plates = $derived.by(() => {
    const plateCells = new Set(
      scene.layers
        .filter((l) => l.kind === 'BaseLayerPiece')
        .map((l) => `${l.cell[0]},${l.cell[1]}`)
    );
    return scene.layers.map((l) => {
      const { cells } = layerCells(l.kind, l.cell, plateCells);
      return {
        clear: l.kind !== 'BaseLayerPiece' && l.kind !== 'BaseLayer',
        cells: cells.map((c) => cellCentre([l.cell[0] + c[0], l.cell[1] + c[1]]))
      };
    });
  });

  const tiles = $derived(
    scene.tiles
      .map((t, id) => ({ t, id, fam: family(t.kind) }))
      .filter(({ id }) => !built || built.has(id))
      .sort((a, b) => a.t.level - b.t.level)
      .map(({ t, id, fam }) => {
        const [x, z] = cellCentre(t.cell);
        const grooves = (scene.grooves[t.kind] ?? []).map(([a, b]) => {
          const p = exitPoint(t.cell, worldSide(a, t.rotation), 0);
          const q = exitPoint(t.cell, worldSide(b, t.rotation), 0);
          return `M${p[0].toFixed(2)},${(-p[2]).toFixed(2)} Q${x.toFixed(2)},${(-z).toFixed(2)} ${q[0].toFixed(2)},${(-q[2]).toFixed(2)}`;
        });
        return {
          id,
          kind: t.kind,
          level: t.level,
          stack: stackShort(t.stackers, lang),
          x,
          z,
          fam,
          grooves,
          marked: marked?.has(id) ?? false
        };
      })
  );

  /** Double balconies with a piece over the free side: the two cells each joins. */
  const balconies = $derived(
    scene.tiles.flatMap((b, id) => {
      if (b.kind !== 'DoubleBalcony' || (built && !built.has(id))) return [];
      const other = scene.tiles.find(
        (t) => t.holder === b.retainer && (t.cell[0] !== b.cell[0] || t.cell[1] !== b.cell[1])
      );
      return other ? [{ id, cells: [cellCentre(b.cell), cellCentre(other.cell)] }] : [];
    })
  );

  /** What stands under the topmost tile of each cell, where there is something. */
  const stacks = $derived(
    [
      ...new Map(
        tiles
          .filter((t) => t.fam !== 'stacker' && t.fam !== 'holder')
          .map((t) => [`${t.x},${t.z}`, t])
      ).values()
    ].filter((t) => t.stack)
  );

  const routes = $derived(
    (compact ? [] : data.marbles).map((m, i) => ({
      colour: css(MARBLE_COLOURS[i % MARBLE_COLOURS.length]),
      points: marblePath(scene, m)
        .map((p) => `${p[0].toFixed(2)},${(-p[2]).toFixed(2)}`)
        .join(' ')
    }))
  );

  const viewBox = $derived.by(() => {
    const xs: number[] = [];
    const zs: number[] = [];
    // Framed on the whole course, so a build step view does not jump.
    for (const t of scene.tiles) {
      const [x, z] = cellCentre(t.cell);
      xs.push(x);
      zs.push(-z);
    }
    if (xs.length === 0) {
      for (const p of plates) {
        for (const [x, z] of p.cells) {
          xs.push(x);
          zs.push(-z);
        }
      }
    }
    if (xs.length === 0) return '-10 -10 20 20';
    const pad = CELL_RADIUS * 1.6;
    const minX = Math.min(...xs) - pad;
    const minZ = Math.min(...zs) - pad;
    return `${minX.toFixed(1)} ${minZ.toFixed(1)} ${(Math.max(...xs) + pad - minX).toFixed(1)} ${(Math.max(...zs) + pad - minZ).toFixed(1)}`;
  });

  const tileFill = (fam: Family) => css(FAMILY_COLOURS[fam]);
  const rails = $derived(
    scene.rails.map((r) => {
      const [a, b] = [r.ends[0].point, r.ends[1].point];
      const label = r.length
        ? { Short: m.plan.railShort, Medium: m.plan.railMedium, Long: m.plan.railLong }[r.length]
        : '';
      return a && b
        ? { label, x: (a[0] + b[0]) / 2, y: -(a[2] + b[2]) / 2 }
        : { label: '', x: 0, y: 0 };
    })
  );
  const present = $derived(new Set(tiles.map((t) => t.fam)));
  const lang = $derived((page.data.lang as Lang | undefined) ?? 'en');
  const m = $derived(t(lang));
  const legend = $derived<[Family, string][]>([
    ['start', m.plan.start],
    ['track', m.plan.track],
    ['switch', m.plan.switch],
    ['mechanism', m.plan.action],
    ['tunnel', m.plan.tunnel],
    ['skytrax', m.plan.skytrax],
    ['finish', m.plan.finish]
  ]);
</script>

<figure class="plan" class:light>
  <svg {viewBox} role="img" aria-labelledby={titleId}>
    <title id={titleId}>{m.plan.title}</title>
    <desc>{m.plan.desc(tiles.length, plates.length, scene.rails.length)}</desc>
    {#each plates as p, i (i)}
      {#each p.cells as [x, z], j (j)}
        <polygon
          points={hex(x, z, CELL_RADIUS * 0.97)}
          fill={p.clear ? css(colours.glass) : css(colours.plate)}
          fill-opacity={p.clear ? 0.25 : 1}
          stroke={p.clear ? css(colours.glass) : light ? '#b4bcc1' : css(colours.plateRim)}
          stroke-width="0.12"
        />
      {/each}
    {/each}
    {#each scene.rails as r, i (i)}
      {#if r.ends[0].point && r.ends[1].point && (!builtRails || builtRails.has(i))}
        <line
          x1={r.ends[0].point[0]}
          y1={-r.ends[0].point[2]}
          x2={r.ends[1].point[0]}
          y2={-r.ends[1].point[2]}
          stroke={css(colours.rail)}
          stroke-width="0.7"
          stroke-linecap="round"
        />
      {/if}
    {/each}
    {#each balconies as b (b.id)}
      <g>
        <title>{pieceLabel('DoubleBalcony', lang)}</title>
        {#each b.cells as [x, z], j (j)}
          <polygon points={hex(x, z, CELL_RADIUS * 1.1)} fill={css(colours.balcony)} />
        {/each}
      </g>
    {/each}
    {#each tiles as t, i (i)}
      {#if t.fam !== 'stacker' && t.fam !== 'holder'}
        <g>
          <title>{m.plan.tileTitle(pieceLabel(t.kind, lang), t.level)}</title>
          <polygon
            points={hex(t.x, t.z, CELL_RADIUS * 0.9)}
            fill={css(colours.post)}
            stroke={tileFill(t.fam)}
            stroke-width="0.32"
          />
          {#each t.grooves as d, j (j)}
            <path {d} fill="none" stroke={css(colours.lip)} stroke-width="0.75" />
            <path {d} fill="none" stroke={css(colours.groove)} stroke-width="0.5" />
          {/each}
          {#if t.marked}
            <polygon
              points={hex(t.x, t.z, CELL_RADIUS * 1.02)}
              fill="none"
              stroke={light ? '#14252a' : '#f2b631'}
              stroke-width={light ? 0.6 : 0.45}
            />
          {/if}
        </g>
      {/if}
    {/each}
    {#each routes as r, i (i)}
      <polyline
        points={r.points}
        fill="none"
        stroke={r.colour}
        stroke-width="0.45"
        stroke-linejoin="round"
        stroke-linecap="round"
      />
    {/each}
    <!-- Over the routes, which run through the middle of most tiles and rails. -->
    {#each rails as r, i (i)}
      {#if r.label && (!builtRails || builtRails.has(i))}
        <circle cx={r.x} cy={r.y} r="0.72" class="rail-badge" />
        <text x={r.x} y={r.y + 0.4} class="rail">{r.label}</text>
      {/if}
    {/each}
    {#each stacks as t (t.id)}
      {@const width = 0.55 * t.stack.length + 0.7}
      <rect x={t.x - width / 2} y={-t.z - 0.8} {width} height="1.6" rx="0.4" class="level-badge" />
      <text x={t.x} y={-t.z + 0.47} class="level">{t.stack}</text>
    {/each}
  </svg>
  {#if !compact}<figcaption>
      <ul class="legend">
        {#each legend.filter(([fam]) => present.has(fam)) as [fam, label] (fam)}
          <li><span style:background={tileFill(fam)}></span>{label}</li>
        {/each}
        {#if routes.some((r) => r.points.length > 0)}
          <li><span class="route"></span>{m.plan.route}</li>
        {/if}
        <li class="note">{m.plan.note}</li>
      </ul>
    </figcaption>{/if}
</figure>

<style>
  .plan {
    margin: 0;
    background: var(--color-table);
    border-radius: var(--radius-control);
    padding: 0.75rem;
  }
  svg {
    display: block;
    width: 100%;
    height: auto;
    max-height: 70vh;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1rem;
    margin: 0.5rem 0 0;
    padding: 0;
    list-style: none;
    color: var(--color-table-ink);
    font-size: 0.85rem;
  }
  .legend li {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }
  .legend span {
    width: 0.9rem;
    height: 0.9rem;
    border-radius: 0.2rem;
    border: 1px solid rgb(255 255 255 / 0.35);
  }
  .level {
    font:
      600 1.3px 'Barlow Condensed',
      sans-serif;
    fill: #eef0ec;
    text-anchor: middle;
  }
  .level-badge {
    fill: #04303a;
    stroke: #eef0ec;
    stroke-width: 0.1px;
  }
  .rail {
    font:
      700 1.1px 'Barlow Condensed',
      sans-serif;
    fill: #14252a;
    text-anchor: middle;
  }
  .rail-badge {
    fill: #fff;
    stroke: #14252a;
    stroke-width: 0.1px;
  }
  .light {
    background: #fff;
    border: 1px solid var(--color-line);
  }
  .light .legend {
    color: var(--color-ink);
  }
  .light .legend .note {
    color: var(--color-ink-soft);
  }
  .light .level {
    fill: #14252a;
  }
  .light .level-badge {
    fill: #fff;
    stroke: #14252a;
  }
  .legend .note {
    color: var(--color-table-soft);
  }
  .legend .route {
    height: 0.25rem;
    background: #e8572a;
    border: 0;
  }
</style>
