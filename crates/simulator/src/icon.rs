//! Icons drawn on the spot, always the same for the same app.

use griddo_core::device::DeviceError;

const ICON_SIDE: u32 = 180;
const WALLPAPER: (u32, u32) = (390, 844);

type Color = [f32; 3];

/// A shape inside a square that goes from -1 to 1 in both directions.
///
/// Returns how far the point is outside of the shape, with negative numbers inside.
type Shape = fn(f32, f32) -> f32;

const SHAPES: &[Shape] = &[disc, ring, diamond, plus, bars, triangle, square, waves];

/// A shape over a gradient, both picked by the identifier of the app.
pub(crate) fn app(identifier: &str) -> Result<Vec<u8>, DeviceError> {
    let seed = hash(identifier);
    let hue = (seed % 360) as f32;
    let shape = SHAPES[(seed >> 16) as usize % SHAPES.len()];
    let top = color(hue, 0.72, 0.62);
    let bottom = color(hue + 38.0, 0.78, 0.44);
    let scale = 2.0 / ICON_SIDE as f32;
    draw(ICON_SIDE, ICON_SIDE, |column, row| {
        let (x, y) = (column * scale - 1.0, row * scale - 1.0);
        let background = mix(top, bottom, (y + 1.0) / 2.0);
        // Half a pixel to each side of the border makes it look smooth.
        let coverage = (0.5 - shape(x / 0.62, y / 0.62) * 0.62 / scale).clamp(0.0, 1.0);
        mix(background, [1.0; 3], coverage * 0.94)
    })
}

/// A soft gradient with two lights.
pub(crate) fn wallpaper(identifier: &str) -> Result<Vec<u8>, DeviceError> {
    let hue = (hash(identifier) % 360) as f32;
    let (width, height) = WALLPAPER;
    let base = [color(hue, 0.55, 0.22), color(hue + 70.0, 0.6, 0.42)];
    let lights = [
        (0.2, 0.25, color(hue + 30.0, 0.8, 0.66)),
        (0.85, 0.7, color(hue + 110.0, 0.7, 0.6)),
    ];
    draw(width, height, |column, row| {
        let (x, y) = (column / width as f32, row / height as f32);
        let mut pixel = mix(base[0], base[1], y);
        for (light_x, light_y, light) in lights {
            let distance = (x - light_x).hypot((y - light_y) * 1.6);
            pixel = mix(pixel, light, (1.0 - distance / 0.75).clamp(0.0, 1.0) * 0.7);
        }
        pixel
    })
}

fn draw(
    width: u32,
    height: u32,
    pixel: impl Fn(f32, f32) -> Color,
) -> Result<Vec<u8>, DeviceError> {
    let mut pixels = Vec::with_capacity((width * height * 3) as usize);
    for row in 0..height {
        for column in 0..width {
            let color = pixel(column as f32 + 0.5, row as f32 + 0.5);
            pixels.extend(color.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
    }
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgb);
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
