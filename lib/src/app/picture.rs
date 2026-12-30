//! A picture of a course as a PNG, for link previews and course lists.
//!
//! The course is seen from the side the 3D view starts from, without
//! perspective, and painted from back to front. All cells have the same
//! footprint, so that order alone hides what stands behind.

use std::collections::HashSet;
use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, OutlineCurve, PxScale, ScaleFont};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

use crate::app::layer::{LayerKind, TileKind};
use crate::app::placement::{PlacedTile, SIDE_OFFSETS};
use crate::app::scene::{CELL_RADIUS, EXIT_DISTANCE, SMALL_STACKER_HEIGHT, Scene};
use crate::generate::flow::{Run, world_side};

/// Bumped when the same course gives a different picture, together with
/// `VERSION` in `frontend/src/lib/pictures.ts`.
pub const PICTURE_VERSION: u32 = 4;

/// JPEG quality. The pictures are about a fifth of the size of a PNG, and thin
/// lines still look clean.
const QUALITY: u8 = 82;

/// Text next to the picture.
pub struct Caption<'a> {
    pub title: &'a str,
    /// Lines below the title, such as the piece count and the code.
    pub lines: &'a [String],
}

const PAPER: u32 = 0xf3f8f8;
const INK: u32 = 0x14252a;
const INK_SOFT: u32 = 0x4a5c61;
const ACCENT: u32 = 0xe8572a;
const TABLE: u32 = 0x0f7282;
const PLATE: u32 = 0x0c6272;
const PLATE_EDGE: u32 = 0x2a8494;
const GLASS: u32 = 0xc9f0f6;
const STACKER: u32 = 0xd3e3e6;
const STACKER_DARK: u32 = 0x93b5bb;
const TILE: u32 = 0xfffdf6;
const TILE_SHADE: u32 = 0xd9dbd6;
const TILE_DARK: u32 = 0xaeb8b8;
const GROOVE: u32 = 0x7fa4ab;
const GROOVE_LIGHT: u32 = 0xb4ccd1;
const LIP: u32 = 0xffffff;
const RAIL: u32 = 0xf4fbfc;
const WALL: u32 = 0x9dbcc4;
const MARBLES: [u32; 5] = [0xe8572a, 0xf0b33c, 0x5fb3e3, 0xd65db1, 0x8bd16b];

/// Height of a tile's body in world units, for the drawing only.
const TILE_BODY: f32 = 0.55;
const TOWER_STACKERS: i32 = 14;

const PLATE_SLOTS: [(i32, i32); 27] = [
    (0, 0),
    (0, -1),
    (0, -2),
    (0, -3),
    (0, -4),
    (1, -1),
    (1, -2),
    (1, -3),
    (1, -4),
    (2, -1),
    (2, -2),
    (2, -3),
    (2, -4),
    (2, -5),
    (3, -2),
    (3, -3),
    (3, -4),
    (3, -5),
    (4, -2),
    (4, -3),
    (4, -4),
    (4, -5),
    (4, -6),
    (5, -3),
    (5, -4),
    (5, -5),
    (5, -6),
];
const PLATE_HALF_SLOTS: [(i32, i32); 3] = [(1, 0), (3, -1), (5, -2)];

type P3 = [f32; 3];

/// Colour of a piece's rim, by what it does.
fn rim(kind: &TileKind) -> u32 {
    let name = format!("{kind:?}");
    let starts = |list: &[&str]| list.iter().any(|p| name.starts_with(p));
    if matches!(
        kind,
        TileKind::Starter
            | TileKind::DomeStarter
            | TileKind::KstStarter
            | TileKind::ZiplineStart
            | TileKind::Spinner
    ) {
        0xec5a24
    } else if starts(&["Goal", "KstFinish", "Finish"]) {
        0xf4b53a
    } else if starts(&["Kst"]) {
        0x5fb3e3
    } else if name.contains("Tunnel") {
        0x6b7f8c
    } else if starts(&["Switch", "DropdownSwitch", "TwoWay", "Trigger", "Splitter"]) {
        0x6246c6
    } else if starts(&[
        "Curve",
        "Cross",
        "Threeway",
        "Straight",
        "Double",
        "Triple",
        "Catch",
        "Drop",
        "Flexible",
        "TwoInOne",
        "Ribbon",
        "MultiJunction",
    ]) {
        0xb4ccd1
    } else {
        0x8258e0
    }
}

fn is_tower(kind: &TileKind) -> bool {
    matches!(
        kind,
        TileKind::StackerTowerClosed | TileKind::StackerTowerOpened
    )
}

fn colour(rgb: u32) -> Color {
    faded(rgb, 255)
}

fn faded(rgb: u32, alpha: u8) -> Color {
    Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, alpha)
}

fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    p
}

fn centre(cell: (i32, i32)) -> (f32, f32) {
    let (q, r) = (cell.0 as f32, cell.1 as f32);
    (
        1.5 * CELL_RADIUS * q,
        CELL_RADIUS * 3f32.sqrt() * (r + q / 2.0),
    )
}

/// The view onto the table: right and towards the viewer on the ground, and
/// how much of depth and height shows.
#[derive(Clone, Copy)]
struct View {
    scale: f32,
    dx: f32,
    dy: f32,
}

const RIGHT: (f32, f32) = (0.836_5, -0.548);
const NEAR: (f32, f32) = (0.548, 0.836_5);
const DEPTH: f32 = 0.72;
const RISE: f32 = 0.693;

/// Distance towards the viewer. The format's z axis points away.
fn nearness(x: f32, z: f32) -> f32 {
    x * NEAR.0 - z * NEAR.1
}

fn flat([x, y, z]: P3) -> (f32, f32) {
    (x * RIGHT.0 - z * RIGHT.1, nearness(x, z) * DEPTH - y * RISE)
}

impl View {
    fn at(&self, p: P3) -> (f32, f32) {
        let (x, y) = flat(p);
        (x * self.scale + self.dx, y * self.scale + self.dy)
    }

    /// Scales and centres `points` into a rectangle.
    fn onto(points: impl Iterator<Item = P3>, area: Rect) -> Option<View> {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in points {
            let (x, y) = flat(p);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        if x0 > x1 {
            return None;
        }
        let scale = (area.width() / (x1 - x0).max(1.0)).min(area.height() / (y1 - y0).max(1.0));
        // A course of a few pieces is not blown up beyond recognition.
        let scale = scale.min(22.0);
        Some(View {
            scale,
            dx: area.x() + area.width() / 2.0 - (x0 + x1) / 2.0 * scale,
            dy: area.y() + area.height() / 2.0 - (y0 + y1) / 2.0 * scale,
        })
    }
}

fn corners(cell: (i32, i32), y: f32, radius: f32) -> [P3; 6] {
    let (x, z) = centre(cell);
    std::array::from_fn(|i| {
        let a = std::f32::consts::FRAC_PI_3 * i as f32;
        [x + radius * a.cos(), y, z + radius * a.sin()]
    })
}

fn polygon(points: &[(f32, f32)]) -> Option<Path> {
    let mut b = PathBuilder::new();
    let (first, rest) = points.split_first()?;
    b.move_to(first.0, first.1);
    for p in rest {
        b.line_to(p.0, p.1);
    }
    b.close();
    b.finish()
}

struct Canvas {
    pixels: Pixmap,
    view: View,
}

impl Canvas {
    fn fill(&mut self, path: Option<Path>, c: Color) {
        if let Some(path) = path {
            self.pixels.fill_path(
                &path,
                &paint(c),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    fn line(&mut self, path: Option<Path>, c: Color, width: f32) {
        if let Some(path) = path {
            let stroke = Stroke {
                width: (width * self.view.scale).max(0.6),
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            self.pixels
                .stroke_path(&path, &paint(c), &stroke, Transform::identity(), None);
        }
    }

    fn hexagon(&self, cell: (i32, i32), y: f32, radius: f32) -> Option<Path> {
        polygon(&corners(cell, y, radius).map(|p| self.view.at(p)))
    }

    /// The visible sides of a hexagonal column.
    fn column(&mut self, cell: (i32, i32), from: f32, to: f32, radius: f32, c: u32, dark: u32) {
        let (low, high) = (corners(cell, from, radius), corners(cell, to, radius));
        let (x, z) = centre(cell);
        for i in 0..6 {
            let j = (i + 1) % 6;
            let (mx, mz) = ((low[i][0] + low[j][0]) / 2.0, (low[i][2] + low[j][2]) / 2.0);
            // Sides facing away are hidden.
            if nearness(mx - x, mz - z) <= 0.01 {
                continue;
            }
            let right = (mx - x) * RIGHT.0 - (mz - z) * RIGHT.1;
            let side = polygon(&[low[i], low[j], high[j], high[i]].map(|p| self.view.at(p)));
            self.fill(side, colour(if right > 0.0 { dark } else { c }));
        }
    }

    fn curve(&self, a: P3, over: P3, b: P3) -> Option<Path> {
        let (a, o, b) = (self.view.at(a), self.view.at(over), self.view.at(b));
        let mut path = PathBuilder::new();
        path.move_to(a.0, a.1);
        path.quad_to(o.0, o.1, b.0, b.1);
        path.finish()
    }

    fn tile(&mut self, scene: &Scene, tile: &PlacedTile) {
        let cell = (tile.cell[0], tile.cell[1]);
        let base = tile.level as f32 * SMALL_STACKER_HEIGHT;
        let foot = (tile.level - tile.stackers) as f32 * SMALL_STACKER_HEIGHT;
        if tile.stackers > 0 {
            self.column(cell, foot, base, CELL_RADIUS * 0.62, STACKER, STACKER_DARK);
        }
        if is_tower(&tile.kind) {
            let top = base + TOWER_STACKERS as f32 * SMALL_STACKER_HEIGHT;
            self.column(cell, base, top, CELL_RADIUS * 0.7, STACKER, STACKER_DARK);
            let lid = self.hexagon(cell, top, CELL_RADIUS * 0.7);
            self.fill(lid, colour(LIP));
            return;
        }
        let top = base + TILE_BODY;
        self.column(cell, base, top, CELL_RADIUS * 0.93, TILE_SHADE, TILE_DARK);
        let lid = self.hexagon(cell, top, CELL_RADIUS * 0.93);
        self.fill(lid.clone(), colour(TILE));
        let (x, z) = centre(cell);
        let name = format!("{:?}", tile.kind);
        let mut grooves = Vec::new();
        for [a, b] in scene.grooves.get(&name).into_iter().flatten() {
            let end = |side: u8| exit(cell, world_side(side, tile.rotation), top);
            grooves.push(self.curve(end(*a), [x, top, z], end(*b)));
        }
        for g in &grooves {
            self.line(g.clone(), colour(LIP), 0.8);
        }
        for g in &grooves {
            self.line(g.clone(), colour(GROOVE), 0.6);
        }
        for g in grooves {
            self.line(g, colour(GROOVE_LIGHT), 0.2);
        }
        let mark = rim(&tile.kind);
        self.line(lid, colour(mark), 0.3);
        // Pieces that do something get a filled middle in their colour.
        if !matches!(mark, 0xb9b9c9 | 0x6b7f8c) {
            let dot = self.hexagon(cell, top, CELL_RADIUS * 0.36);
            self.fill(dot, colour(mark));
        }
    }
}

fn exit(cell: (i32, i32), side: u8, y: f32) -> P3 {
    let (x, z) = centre(cell);
    let (dq, dr) = SIDE_OFFSETS[usize::from(side % 6)];
    let (nx, nz) = centre((cell.0 + dq, cell.1 + dr));
    let along = EXIT_DISTANCE / (CELL_RADIUS * 3f32.sqrt());
    [x + (nx - x) * along, y, z + (nz - z) * along]
}

/// Cells a layer covers, from its own cell. The half slots of a base plate
/// count once a second plate has `completed` them.
pub(crate) fn layer_cells(kind: &LayerKind, completed: bool) -> Vec<(i32, i32)> {
    let disc = |radius: i32| {
        (-radius..=radius)
            .flat_map(|q| {
                ((-radius).max(-q - radius)..=radius.min(-q + radius)).map(move |r| (q, r))
            })
            .collect()
    };
    match kind {
        LayerKind::LargeLayer => disc(2),
        LayerKind::SmallLayer => disc(1),
        _ if completed => PLATE_SLOTS.into_iter().chain(PLATE_HALF_SLOTS).collect(),
        _ => PLATE_SLOTS.to_vec(),
    }
}

/// What gets painted, sorted from back to front.
enum Item<'a> {
    Glass((i32, i32), f32),
    Tile(&'a PlacedTile),
    Pillar((i32, i32), f32, f32),
    Rail(P3, P3),
    Wall(P3, P3),
}

fn draw(pixels: Pixmap, area: Rect, scene: &Scene, runs: &[(usize, Run)]) -> Pixmap {
    let height = |level: i32| level as f32 * SMALL_STACKER_HEIGHT;
    let base = |kind: &LayerKind| matches!(kind, LayerKind::BaseLayerPiece | LayerKind::BaseLayer);
    let plates: HashSet<(i32, i32)> = scene
        .layers
        .iter()
        .filter(|l| base(&l.kind))
        .map(|l| (l.cell[0], l.cell[1]))
        .collect();
    let cells_of = |l: &crate::app::scene::SceneLayer| -> Vec<(i32, i32)> {
        layer_cells(&l.kind, plates.contains(&(l.cell[0], l.cell[1] + 5)))
            .into_iter()
            .map(|(q, r)| (q + l.cell[0], r + l.cell[1]))
            .collect()
    };

    let around_tiles = scene.tiles.iter().flat_map(|t| {
        let cell = (t.cell[0], t.cell[1]);
        let top = t.level + if is_tower(&t.kind) { TOWER_STACKERS } else { 2 };
        corners(cell, height(t.level - t.stackers), CELL_RADIUS * 1.3)
            .into_iter()
            .chain(corners(cell, height(top), CELL_RADIUS))
    });
    let around_layers = scene.layers.iter().flat_map(|l| {
        cells_of(l)
            .into_iter()
            .flat_map(|c| corners(c, height(l.upper), CELL_RADIUS))
    });
    let Some(view) = View::onto(around_tiles, area).or_else(|| View::onto(around_layers, area))
    else {
        return pixels;
    };
    let mut canvas = Canvas { pixels, view };

    // Base plates lie flat below everything, so they come first.
    for layer in scene.layers.iter().filter(|l| base(&l.kind)) {
        for cell in cells_of(layer) {
            let slot = canvas.hexagon(cell, height(layer.upper), CELL_RADIUS * 0.97);
            canvas.fill(slot.clone(), colour(PLATE));
            canvas.line(slot, colour(PLATE_EDGE), 0.1);
        }
    }

    let mut items: Vec<(f32, f32, Item)> = Vec::new();
    let mut put = |cell: (i32, i32), y: f32, item| {
        let (x, z) = centre(cell);
        items.push((nearness(x, z), y, item));
    };
    for layer in scene.layers.iter().filter(|l| !base(&l.kind)) {
        for cell in cells_of(layer) {
            put(
                cell,
                height(layer.upper) - 0.01,
                Item::Glass(cell, height(layer.upper)),
            );
        }
    }
    for t in &scene.tiles {
        put(
            (t.cell[0], t.cell[1]),
            height(t.level - t.stackers),
            Item::Tile(t),
        );
    }
    for p in &scene.pillars {
        let cell = (p.cell[0], p.cell[1]);
        put(
            cell,
            height(p.lower),
            Item::Pillar(cell, height(p.lower), height(p.upper)),
        );
    }
    for w in &scene.walls {
        let end = |c: [i32; 2]| {
            let (x, z) = centre((c[0], c[1]));
            [x, height(w.base), z]
        };
        let (a, b) = (end(w.from), end(w.to));
        items.push((
            (nearness(a[0], a[2]) + nearness(b[0], b[2])) / 2.0,
            a[1],
            Item::Wall(a, b),
        ));
    }
    for r in &scene.rails {
        if let (Some(a), Some(b)) = (r.ends[0].point, r.ends[1].point) {
            // Just in front of its farther end, so it covers what it passes.
            let near = nearness(a[0], a[2]).max(nearness(b[0], b[2]));
            items.push((near - 0.1, a[1].min(b[1]), Item::Rail(a, b)));
        }
    }
    items.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let line = |view: &View, a: P3, b: P3| {
        let (a, b) = (view.at(a), view.at(b));
        let mut path = PathBuilder::new();
        path.move_to(a.0, a.1);
        path.line_to(b.0, b.1);
        path.finish()
    };
    for (_, _, item) in items {
        match item {
            Item::Glass(cell, y) => {
                let slot = canvas.hexagon(cell, y, CELL_RADIUS * 0.97);
                canvas.fill(slot.clone(), faded(GLASS, 46));
                canvas.line(slot, faded(GLASS, 120), 0.1);
            }
            Item::Tile(tile) => canvas.tile(scene, tile),
            Item::Pillar(cell, from, to) => {
                canvas.column(cell, from, to, CELL_RADIUS * 0.5, STACKER, STACKER_DARK);
            }
            Item::Rail(a, b) => {
                canvas.line(line(&view, a, b), colour(RAIL), 0.95);
                canvas.line(line(&view, a, b), colour(GROOVE), 0.45);
            }
            Item::Wall(a, b) => {
                let up = |p: P3| [p[0], p[1] + 1.2, p[2]];
                let side = polygon(&[a, b, up(b), up(a)].map(|p| view.at(p)));
                canvas.fill(side, faded(WALL, 200));
            }
        }
    }

    for (i, (_, run)) in runs.iter().enumerate() {
        let path = route(scene, run, &view);
        canvas.line(path, faded(MARBLES[i % MARBLES.len()], 235), 0.5);
    }
    canvas.pixels
}

/// The way of one marble, from piece to piece.
fn route(scene: &Scene, run: &Run, view: &View) -> Option<Path> {
    if run.steps.len() < 2 {
        return None;
    }
    let mut path = PathBuilder::new();
    for (i, step) in run.steps.iter().enumerate() {
        let tile = scene.tiles.get(step.tile)?;
        let cell = (tile.cell[0], tile.cell[1]);
        let y = tile.level as f32 * SMALL_STACKER_HEIGHT + TILE_BODY;
        let (x, z) = centre(cell);
        let middle = view.at([x, y, z]);
        let to = |b: &mut PathBuilder, p: (f32, f32)| {
            if b.is_empty() {
                b.move_to(p.0, p.1);
            } else {
                b.line_to(p.0, p.1);
            }
        };
        if let Some(side) = step.entered.filter(|_| i > 0) {
            to(&mut path, view.at(exit(cell, side, y)));
        }
        match step.left {
            Some(side) if !path.is_empty() => {
                let out = view.at(exit(cell, side, y));
                path.quad_to(middle.0, middle.1, out.0, out.1);
            }
            Some(side) => {
                path.move_to(middle.0, middle.1);
                let out = view.at(exit(cell, side, y));
                path.line_to(out.0, out.1);
            }
            None => to(&mut path, middle),
        }
    }
    path.finish()
}

struct Fonts {
    heading: FontRef<'static>,
    text: FontRef<'static>,
}

fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| Fonts {
        heading: FontRef::try_from_slice(include_bytes!("../../assets/nunito-heading.ttf"))
            .expect("bundled font"),
        text: FontRef::try_from_slice(include_bytes!("../../assets/nunito-text.ttf"))
            .expect("bundled font"),
    })
}

fn width(font: &FontRef, size: f32, text: &str) -> f32 {
    let scaled = font.as_scaled(PxScale::from(size));
    text.chars()
        .map(|c| scaled.h_advance(scaled.glyph_id(c)))
        .sum()
}

fn write(pixels: &mut Pixmap, font: &FontRef, size: f32, at: (f32, f32), c: u32, text: &str) {
    let scaled = font.as_scaled(PxScale::from(size));
    let (sx, sy) = (scaled.h_scale_factor(), scaled.v_scale_factor());
    let mut x = at.0;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(outline) = font.outline(id) {
            let mut path = PathBuilder::new();
            let place = |p: ab_glyph::Point| (x + p.x * sx, at.1 - p.y * sy);
            let mut last = None;
            for curve in outline.curves {
                let (from, to) = match &curve {
                    OutlineCurve::Line(a, b) => (*a, *b),
                    OutlineCurve::Quad(a, _, b) => (*a, *b),
                    OutlineCurve::Cubic(a, _, _, b) => (*a, *b),
                };
                if last != Some(from) {
                    if last.is_some() {
                        path.close();
                    }
                    let p = place(from);
                    path.move_to(p.0, p.1);
                }
                let end = place(to);
                match curve {
                    OutlineCurve::Line(..) => path.line_to(end.0, end.1),
                    OutlineCurve::Quad(_, k, _) => {
                        let k = place(k);
                        path.quad_to(k.0, k.1, end.0, end.1);
                    }
                    OutlineCurve::Cubic(_, k, l, _) => {
                        let (k, l) = (place(k), place(l));
                        path.cubic_to(k.0, k.1, l.0, l.1, end.0, end.1);
                    }
                }
                last = Some(to);
            }
            path.close();
            if let Some(path) = path.finish() {
                pixels.fill_path(
                    &path,
                    &paint(colour(c)),
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }
        x += scaled.h_advance(id);
    }
}

/// Characters the bundled font has no shape for become spaces.
fn printable(text: &str) -> String {
    let font = &fonts().heading;
    let known: String = text
        .chars()
        .map(|c| if font.glyph_id(c).0 == 0 { ' ' } else { c })
        .collect();
    known.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Breaks `text` into lines of at most `limit` pixels, splitting words that
/// are longer than a line.
fn wrap(font: &FontRef, size: f32, text: &str, limit: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let with = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if width(font, size, &with) <= limit {
            line = with;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        for c in word.chars() {
            if !line.is_empty() && width(font, size, &format!("{line}{c}")) > limit {
                lines.push(std::mem::take(&mut line));
            }
            line.push(c);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The course as a JPEG of the given size. With a caption the picture shares
/// the space with the text on its left.
pub fn picture(
    scene: &Scene,
    runs: &[(usize, Run)],
    size: (u32, u32),
    caption: Option<Caption>,
) -> Option<Vec<u8>> {
    let mut pixels = Pixmap::new(size.0, size.1)?;
    let (w, h) = (size.0 as f32, size.1 as f32);
    let edge = match &caption {
        Some(_) => (w * 0.34).round(),
        None => 0.0,
    };
    pixels.fill(colour(TABLE));
    let margin = h * 0.05;
    let area = Rect::from_ltrb(edge + margin, margin, w - margin, h - margin)?;
    let mut pixels = draw(pixels, area, scene, runs);
    if let Some(caption) = caption {
        pixels.fill_rect(
            Rect::from_xywh(0.0, 0.0, edge, h)?,
            &paint(colour(PAPER)),
            Transform::identity(),
            None,
        );
        captioned(&mut pixels, &caption, edge, h);
    }
    // The table fills the picture, so there is no transparency to lose.
    let rgb: Vec<u8> = pixels
        .pixels()
        .iter()
        .flat_map(|p| [p.red(), p.green(), p.blue()])
        .collect();
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, QUALITY)
        .encode(
            &rgb,
            u16::try_from(size.0).ok()?,
            u16::try_from(size.1).ok()?,
            jpeg_encoder::ColorType::Rgb,
        )
        .ok()?;
    Some(jpeg)
}

fn captioned(pixels: &mut Pixmap, caption: &Caption, edge: f32, h: f32) {
    let Fonts { heading, text } = fonts();
    let left = h * 0.07;
    let limit = edge - left * 1.6;

    if let Some(marble) = PathBuilder::from_circle(left + 13.0, left + 13.0, 13.0) {
        pixels.fill_path(
            &marble,
            &paint(colour(ACCENT)),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    write(
        pixels,
        heading,
        34.0,
        (left + 38.0, left + 24.0),
        INK,
        "Murmelbahn",
    );
    if let Some(rule) = Rect::from_xywh(left, left + 54.0, limit, 5.0) {
        pixels.fill_rect(rule, &paint(colour(INK)), Transform::identity(), None);
    }

    let title = printable(caption.title);
    let (mut size, mut lines) = (0.0, Vec::new());
    for candidate in [78.0, 64.0, 52.0, 42.0, 34.0] {
        size = candidate;
        lines = wrap(heading, size, &title, limit);
        let broken = title.split(' ').any(|w| width(heading, size, w) > limit);
        if !broken && lines.len() as f32 * size <= h * 0.42 {
            break;
        }
    }
    let room = ((h * 0.45) / size) as usize;
    if lines.len() > room {
        lines.truncate(room);
        if let Some(last) = lines.last_mut() {
            last.pop();
            last.push('…');
        }
    }
    let mut y = left + 80.0 + size * 0.85;
    for line in &lines {
        write(pixels, heading, size, (left, y), INK, line);
        y += size * 0.98;
    }

    let mut y = h - left - 40.0 * (caption.lines.len() as f32 - 1.0);
    for line in caption.lines {
        write(pixels, text, 32.0, (left, y), INK_SOFT, &printable(line));
        y += 40.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_titles_wrap_and_long_words_break() {
        let font = &fonts().heading;
        for line in wrap(
            font,
            50.0,
            "Own track Donaudampfschifffahrtsgesellschaft",
            300.0,
        ) {
            assert!(width(font, 50.0, &line) <= 300.0, "{line}");
        }
        assert_eq!(wrap(font, 20.0, "Own track", 300.0), ["Own track"]);
    }

    #[test]
    fn unknown_characters_leave_no_boxes() {
        assert_eq!(printable("Bahn \u{1f600} für  Ü"), "Bahn für Ü");
    }
}
