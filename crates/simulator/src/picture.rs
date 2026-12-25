//! Pictures drawn on the spot, always the same for the same things.

use griddo_core::{
    device::DeviceError,
    grid::{Cell, GridSpec, Span},
    item::{GridSize, Item},
    layout::Entry,
    raw::RawIconState,
    snapshot::Snapshot,
};

const ICON_SIDE: u32 = 180;

/// The picture of a screen: its size, where the icons start, and where the dock does.
const SCREEN: (u32, u32) = (390, 844);
const ICONS: (f32, f32) = (22.0, 64.0);
const DOCK: f32 = 734.0;
/// How much of its place an icon takes, and how round its corners are.
const FILLED: f32 = 0.68;
const CORNER: f32 = 14.0;

type Color = [f32; 3];

/// A shape inside a square that goes from -1 to 1 in both directions.
///
/// Returns how far the point is outside of the shape, with negative numbers inside.
type Shape = fn(f32, f32) -> f32;

const SHAPES: &[Shape] = &[disc, ring, diamond, plus, bars, triangle, square, waves];

/// A shape over a gradient, both picked by the identifier of the app.
struct Face {
    top: Color,
    bottom: Color,
    shape: Shape,
}

impl Face {
    fn of(identifier: &str) -> Self {
        let seed = hash(identifier);
        let hue = (seed % 360) as f32;
        Self {
            top: color(hue, 0.72, 0.62),
            bottom: color(hue + 38.0, 0.78, 0.44),
            shape: SHAPES[(seed >> 16) as usize % SHAPES.len()],
        }
    }

    /// The color of a point of the same square, where a pixel is this big.
    fn at(&self, x: f32, y: f32, pixel: f32) -> Color {
        let background = mix(self.top, self.bottom, ((y + 1.0) / 2.0).clamp(0.0, 1.0));
        let outside = (self.shape)(x / 0.62, y / 0.62) * 0.62;
        mix(background, [1.0; 3], covered(outside / pixel) * 0.94)
    }
}

/// How much of a pixel is inside of a border that is this many pixels away. Half a pixel to each
/// side makes the border look smooth.
fn covered(outside: f32) -> f32 {
    (0.5 - outside).clamp(0.0, 1.0)
}

/// An icon as the iPhone sends it: with the corners of iOS, and nothing behind them.
pub(crate) fn icon(identifier: &str) -> Result<Vec<u8>, DeviceError> {
    let face = Face::of(identifier);
    let pixel = 2.0 / ICON_SIDE as f32;
    draw(ICON_SIDE, ICON_SIDE, |column, row| {
        let (x, y) = (column * pixel - 1.0, row * pixel - 1.0);
        let outside = (x.abs().powi(5) + y.abs().powi(5)).powf(0.2) - 1.0;
        (face.at(x, y, pixel), covered(outside / pixel))
    })
}

/// Something in its place on the picture of a screen.
struct Tile {
    middle: (f32, f32),
    /// From the middle to the sides.
    half: (f32, f32),
    face: Face,
}

impl Tile {
    fn at(&self, x: f32, y: f32) -> Option<Color> {
        let (x, y) = (x - self.middle.0, y - self.middle.1);
        let beyond = |from: f32, half: f32| (from.abs() - half + CORNER).max(0.0);
        let corner = beyond(x, self.half.0).hypot(beyond(y, self.half.1));
        let pixel = 1.0 / self.half.0.min(self.half.1);
        (corner <= CORNER).then(|| self.face.at(x * pixel, y * pixel, pixel))
    }
}

/// The first screen and the dock, over a soft gradient.
pub(crate) fn first_screen(state: &RawIconState, grid: &GridSpec) -> Result<Vec<u8>, DeviceError> {
    let snapshot = Snapshot::from_raw(state);
    let layout = snapshot.layout();
    let (left, top) = ICONS;
    let width = (SCREEN.0 as f32 - 2.0 * left) / f32::from(grid.columns);
    let height = (DOCK - top) / f32::from(grid.rows);
    let tile = |entry: &Entry, cell: Cell, top: f32| {
        let (columns, rows) = (f32::from(cell.span.columns), f32::from(cell.span.rows));
        let around = width * (1.0 - FILLED);
        let half = (
            (columns * width - around) / 2.0,
            ((rows - 1.0) * height + width - around) / 2.0,
        );
        Tile {
            middle: (
                left + (f32::from(cell.column) + columns / 2.0) * width,
                top + (f32::from(cell.row) + rows / 2.0) * height,
            ),
            half,
            face: Face::of(name_of(&snapshot, entry)),
        }
    };
    let icons = layout.pages.first().map_or(&[][..], Vec::as_slice);
    let cells = grid.arrange(icons.iter().map(|entry| size_of(&snapshot, entry)));
    let placed = icons.iter().zip(cells);
    let mut tiles: Vec<Tile> = placed
        .filter_map(|(entry, cell)| Some(tile(entry, cell?, top)))
        .collect();
    let in_the_dock = (0..).map(|column| Cell {
        column,
        row: 0,
        span: Span::ICON,
    });
    let dock = layout.dock.iter().zip(in_the_dock);
    tiles.extend(dock.map(|(entry, cell)| tile(entry, cell, DOCK)));

    let sky = [color(215.0, 0.5, 0.24), color(285.0, 0.5, 0.42)];
    draw(SCREEN.0, SCREEN.1, |x, y| {
        let sky = mix(sky[0], sky[1], y / SCREEN.1 as f32);
        let behind = mix(sky, [1.0; 3], if y > DOCK { 0.22 } else { 0.0 });
        let mut on_top = tiles.iter().filter_map(|tile| tile.at(x, y));
        (on_top.next().unwrap_or(behind), 1.0)
    })
}

fn size_of<'a>(snapshot: &'a Snapshot, entry: &Entry) -> &'a GridSize {
    match entry {
        Entry::Item { id } => snapshot.item(id).map_or(&GridSize::Icon, Item::size),
        Entry::Folder(_) => &GridSize::Icon,
    }
}

/// What tells the picture of one thing from another.
fn name_of<'a>(snapshot: &'a Snapshot, entry: &'a Entry) -> &'a str {
    match entry {
        Entry::Item { id } => {
            let icon = snapshot.item(id).and_then(Item::icon_identifier);
            icon.unwrap_or(id.as_str())
        }
        Entry::Folder(folder) => &folder.name,
    }
}

/// Asks for the color and the opacity of each pixel.
fn draw(
    width: u32,
    height: u32,
    pixel: impl Fn(f32, f32) -> (Color, f32),
) -> Result<Vec<u8>, DeviceError> {
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height {
        for column in 0..width {
            let ([red, green, blue], opacity) = pixel(column as f32 + 0.5, row as f32 + 0.5);
            let channels = [red, green, blue, opacity];
            pixels.extend(channels.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
    }
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&pixels))
        .map_err(|error| DeviceError::UnexpectedReply(error.to_string()))?;
    Ok(file)
}

fn mix(one: Color, other: Color, amount: f32) -> Color {
    std::array::from_fn(|channel| one[channel] + (other[channel] - one[channel]) * amount)
}

/// From hue in degrees, saturation and lightness.
fn color(hue: f32, saturation: f32, lightness: f32) -> Color {
    let amplitude = saturation * lightness.min(1.0 - lightness);
    [0.0, 8.0, 4.0].map(|offset| {
        let position = (offset + hue / 30.0).rem_euclid(12.0);
        lightness - amplitude * (position - 3.0).min(9.0 - position).clamp(-1.0, 1.0)
    })
}

/// FNV-1a, which is short and gives the same number on every computer.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn disc(x: f32, y: f32) -> f32 {
    x.hypot(y) - 0.8
}

fn ring(x: f32, y: f32) -> f32 {
    (x.hypot(y) - 0.62).abs() - 0.2
}

fn diamond(x: f32, y: f32) -> f32 {
    (x.abs() + y.abs() - 0.95) * 0.7
}

fn plus(x: f32, y: f32) -> f32 {
    let (long, short) = (x.abs().max(y.abs()), x.abs().min(y.abs()));
    (long - 0.8).max(short - 0.24)
}

fn bars(x: f32, y: f32) -> f32 {
    [(-0.55, 0.1), (0.0, -0.35), (0.55, -0.75)]
        .map(|(center, top): (f32, f32)| {
            let middle = (0.75 + top) / 2.0;
            ((x - center).abs() - 0.18).max((y - middle).abs() - (0.75 - top) / 2.0)
        })
        .into_iter()
        .fold(f32::MAX, f32::min)
}

fn triangle(x: f32, y: f32) -> f32 {
    (0.87 * (x + 0.1).abs().max(0.0) + 0.5 * y)
        .max(-y)
        .max(0.87 * x.abs() - 0.5 * -y)
        - 0.42
}

fn square(x: f32, y: f32) -> f32 {
    let (x, y) = ((x.abs() - 0.45).max(0.0), (y.abs() - 0.45).max(0.0));
    x.hypot(y) - 0.25
}

fn waves(x: f32, y: f32) -> f32 {
    let wave = (x * 5.0).sin() * 0.12;
    let line = |height: f32| (y - height - wave).abs() - 0.13;
    let lines = line(-0.5).min(line(0.0)).min(line(0.5));
    lines.max(x.abs() - 0.8)
}
