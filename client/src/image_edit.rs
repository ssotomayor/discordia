use std::io::Cursor;

use base64::Engine as _;
use image::{AnimationDecoder, ImageDecoder, ImageReader, RgbaImage};

pub(crate) use crate::chat_image::{MAX_AVATAR_INPUT_BYTES, MAX_BANNER_INPUT_BYTES};
const MAX_PIXELS: u64 = 16_000_000;
const MAX_GIF_BYTES: usize = crate::protocol::MAX_IMAGE_BYTES;

const OUT_LONG_EDGE: u32 = 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CropShape {
    Square,
    Banner,
    /// Square, and may zoom out past the picture: what it does not cover is transparent.
    Sticker,
}

impl CropShape {
    pub(crate) fn input_limit(self) -> usize {
        match self {
            Self::Square => MAX_AVATAR_INPUT_BYTES,
            Self::Banner | Self::Sticker => MAX_BANNER_INPUT_BYTES,
        }
    }

    /// The zoom that shows the whole picture, for a shape that may pad, else the one
    /// that fills the frame.
    pub(crate) fn least_zoom(self, frame: (f64, f64), picture: (f64, f64)) -> f64 {
        let (across, down) = (frame.0 / picture.0, frame.1 / picture.1);
        if self == Self::Sticker {
            across.min(down)
        } else {
            across.max(down)
        }
    }

    pub(crate) fn aspect(self) -> f64 {
        match self {
            CropShape::Square | CropShape::Sticker => 1.0,
            CropShape::Banner => 3.0,
        }
    }

    pub(crate) fn output(self) -> (u32, u32) {
        match self {
            CropShape::Square => (512, 512),
            CropShape::Sticker => (
                crate::protocol::MAX_STICKER_SIDE,
                crate::protocol::MAX_STICKER_SIDE,
            ),
            CropShape::Banner => (OUT_LONG_EDGE, (OUT_LONG_EDGE as f64 / 3.0) as u32),
        }
    }

    /// The frame's region `rect` (x, y, width, height in the picture's pixels) at
    /// this shape's size: a banner as JPEG, a sticker padded with transparency.
    pub(crate) fn crop(self, image: &DecodedImage, rect: [f64; 4]) -> Result<String, String> {
        match self {
            CropShape::Sticker => crop_padded(image, rect, self.output()),
            _ => crop_image(image, rect, self.output(), self == CropShape::Banner),
        }
    }
}

pub(crate) const EMBED_MAX_BYTES: usize = crate::protocol::MAX_IMAGE_BYTES;

pub(crate) fn to_data_url(bytes: &[u8], mime: &str) -> String {
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!("data:{mime};base64,{b64}")
}

pub(crate) fn data_url_bytes(url: &str) -> Vec<u8> {
    url.split_once(";base64,")
        .and_then(|(_, b64)| base64::engine::general_purpose::STANDARD.decode(b64).ok())
        .unwrap_or_default()
}

/// The server stores the picture and hands back an address, so the only
/// thing a client ever sends is the bytes themselves — never a link for every
/// other member's webview to go and fetch.
pub(crate) fn embed_image(cropped: String) -> (Option<String>, Option<String>) {
    let n = data_url_bytes(&cropped).len();
    if n > EMBED_MAX_BYTES {
        return (
            None,
            Some(format!(
                "This image is {n} bytes after cropping — the limit is 2 MiB (2,097,152 bytes)."
            )),
        );
    }
    (Some(cropped), None)
}

pub struct DecodedImage {
    pub pixels: RgbaImage,
    pub preview: String,
    gif_bytes: Vec<u8>,
    animated: bool,
    original_bytes: usize,
    repeat: image::codecs::gif::Repeat,
}

impl DecodedImage {
    pub fn is_animated(&self) -> bool {
        self.animated
    }
}

pub fn decode(src: &str, max_input_bytes: usize) -> Result<DecodedImage, String> {
    let (header, payload) = src.split_once(',').ok_or("Invalid image data.")?;
    if !header.starts_with("data:image/") || !header.ends_with(";base64") {
        return Err("Expected an embedded image.".into());
    }
    if payload.len() > max_input_bytes.div_ceil(3) * 4 {
        return Err("That image is too large to edit.".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .map_err(|_| "Invalid image data.")?;
    if bytes.len() > max_input_bytes {
        return Err("That image is too large to edit.".into());
    }
    let original_bytes = bytes.len();
    let is_gif = bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a");
    let mut animated = false;
    let mut repeat = image::codecs::gif::Repeat::Infinite;
    if is_gif {
        let decoder = gif_decoder(&bytes)?;
        repeat = match decoder.loop_count() {
            image::metadata::LoopCount::Infinite => image::codecs::gif::Repeat::Infinite,
            image::metadata::LoopCount::Finite(n) => {
                image::codecs::gif::Repeat::Finite(n.get().min(u32::from(u16::MAX)) as u16)
            }
        };
        let (width, height) = decoder.dimensions();
        let frame_pixels = u64::from(width) * u64::from(height);
        if frame_pixels == 0 || frame_pixels > MAX_PIXELS {
            return Err("That GIF has too many pixels.".into());
        }
        for (index, frame) in decoder.into_frames().enumerate() {
            frame.map_err(|e| format!("Couldn't decode that GIF: {e}"))?;
            animated = index > 0;
        }
    }
    let mut reader = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|e| format!("Couldn't identify that image: {e}"))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(MAX_PIXELS * 8);
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| format!("Couldn't open that image: {e}"))?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("That image has too many pixels to edit.".into());
    }
    let orientation = decoder
        .orientation()
        .map_err(|e| format!("Couldn't read image orientation: {e}"))?;
    let mut image = image::DynamicImage::from_decoder(decoder)
        .map_err(|e| format!("Couldn't decode that image: {e}"))?;
    image.apply_orientation(orientation);
    let pixels = image.into_rgba8();
    let preview = if pixels.width() > 1024 || pixels.height() > 1024 {
        let edge = u64::from(pixels.width().max(pixels.height()));
        let width = (u64::from(pixels.width()) * 1024 / edge).max(1) as u32;
        let height = (u64::from(pixels.height()) * 1024 / edge).max(1) as u32;
        png_url(&image::imageops::thumbnail(&pixels, width, height))?
    } else {
        png_url(&pixels)?
    };
    let preview = if animated { src.to_owned() } else { preview };
    Ok(DecodedImage {
        pixels,
        preview,
        gif_bytes: if is_gif { bytes } else { Vec::new() },
        animated,
        original_bytes,
        repeat,
    })
}

fn gif_decoder(bytes: &[u8]) -> Result<image::codecs::gif::GifDecoder<Cursor<&[u8]>>, String> {
    let mut decoder = image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
        .map_err(|e| format!("Couldn't open that GIF: {e}"))?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_PIXELS * 8);
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    decoder.set_limits(limits).map_err(|e| e.to_string())?;
    Ok(decoder)
}

pub fn crop_image(
    image: &DecodedImage,
    rect: [f64; 4],
    output: (u32, u32),
    jpeg: bool,
) -> Result<String, String> {
    crop_with(image, rect, output, jpeg, false)
}

/// As `crop_image`, but `rect` may reach past the picture and what it covers there is
/// transparent: a sticker shows the whole of a picture that is not square.
pub fn crop_padded(
    image: &DecodedImage,
    rect: [f64; 4],
    output: (u32, u32),
) -> Result<String, String> {
    crop_with(image, rect, output, false, true)
}

fn crop_with(
    image: &DecodedImage,
    rect: [f64; 4],
    output: (u32, u32),
    jpeg: bool,
    pad: bool,
) -> Result<String, String> {
    let pad = pad && !inside(&image.pixels, rect);
    if !image.is_animated() {
        return crop(&image.pixels, rect, output, jpeg, pad);
    }
    let (width, height) = if pad {
        placement(&image.pixels, rect, output)?;
        (rect[2], rect[3])
    } else {
        let (left, top, width, height) = crop_bounds(&image.pixels, rect, output)?;
        // Re-encoding composited frames loses the original GIF's delta compression.
        if left == 0
            && top == 0
            && (width, height) == image.pixels.dimensions()
            && width <= output.0
            && height <= output.1
            && (u64::from(width) * u64::from(output.1))
                .abs_diff(u64::from(height) * u64::from(output.0))
                <= u64::from(width.max(height))
            && image.original_bytes <= MAX_GIF_BYTES
        {
            return Ok(image.preview.clone());
        }
        (f64::from(width), f64::from(height))
    };
    let scale = (width / f64::from(output.0))
        .min(height / f64::from(output.1))
        .min(1.0);
    let mut output = (
        (f64::from(output.0) * scale).floor().max(1.0) as u32,
        (f64::from(output.1) * scale).floor().max(1.0) as u32,
    );
    loop {
        if let Some(bytes) = encode_gif(&image.gif_bytes, rect, output, image.repeat, pad)? {
            return Ok(data_url("image/gif", &bytes));
        }
        if output.0.max(output.1) <= 64 {
            return Err("That animation cannot fit within 2 MiB. Choose a shorter GIF.".into());
        }
        output = ((output.0 * 3 / 4).max(1), (output.1 * 3 / 4).max(1));
    }
}

fn encode_gif(
    source: &[u8],
    rect: [f64; 4],
    output: (u32, u32),
    repeat: image::codecs::gif::Repeat,
    pad: bool,
) -> Result<Option<Vec<u8>>, String> {
    let mut bytes = Vec::new();
    let mut writer = GifOutput {
        bytes: &mut bytes,
        exceeded: false,
    };
    let result = (|| {
        let mut encoder = image::codecs::gif::GifEncoder::new_with_speed(&mut writer, 10);
        encoder.set_repeat(repeat).map_err(|e| e.to_string())?;
        // Keeping composited frames in memory rejects small, well-compressed GIFs.
        for frame in gif_decoder(source)?.into_frames() {
            let frame = frame.map_err(|e| format!("Couldn't decode that GIF: {e}"))?;
            let pixels = region(frame.buffer(), rect, output, pad)?;
            encoder
                .encode_frame(image::Frame::from_parts(pixels, 0, 0, frame.delay()))
                .map_err(|e| format!("Couldn't export that GIF: {e}"))?;
        }
        Ok::<(), String>(())
    })();
    if writer.exceeded {
        return Ok(None);
    }
    result?;
    Ok(Some(bytes))
}

struct GifOutput<'a> {
    bytes: &'a mut Vec<u8>,
    exceeded: bool,
}
impl std::io::Write for GifOutput<'_> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if self.bytes.len().saturating_add(data.len()) > MAX_GIF_BYTES {
            self.exceeded = true;
            return Err(std::io::Error::other("The cropped GIF exceeds 2 MiB."));
        }
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub fn crop(
    pixels: &RgbaImage,
    rect: [f64; 4],
    output: (u32, u32),
    jpeg: bool,
    pad: bool,
) -> Result<String, String> {
    let resized = region(pixels, rect, output, pad)?;
    if !jpeg {
        return png_url(&resized);
    }
    let rgb = image::RgbImage::from_fn(output.0, output.1, |x, y| {
        let rgba = resized.get_pixel(x, y).0;
        let alpha = u32::from(rgba[3]);
        image::Rgb(std::array::from_fn(|i| {
            ((u32::from(rgba[i]) * alpha + 255 * (255 - alpha) + 127) / 255) as u8
        }))
    });
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 92)
        .encode_image(&rgb)
        .map_err(|e| format!("Couldn't export that image: {e}"))?;
    Ok(data_url("image/jpeg", &bytes))
}

fn crop_pixels(
    pixels: &RgbaImage,
    rect: [f64; 4],
    output: (u32, u32),
) -> Result<RgbaImage, String> {
    let (left, top, width, height) = crop_bounds(pixels, rect, output)?;
    let region = image::imageops::crop_imm(pixels, left, top, width, height);
    let mut region = region.to_image();
    // Transparent RGB must not bleed into visible pixels while interpolating edges.
    for pixel in region.pixels_mut() {
        let alpha = u32::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            *channel = ((u32::from(*channel) * alpha + 127) / 255) as u8;
        }
    }
    let mut resized = image::imageops::resize(
        &region,
        output.0,
        output.1,
        image::imageops::FilterType::Lanczos3,
    );
    for pixel in resized.pixels_mut() {
        let alpha = u32::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            *channel = (u32::from(*channel) * 255 + alpha / 2)
                .checked_div(alpha)
                .unwrap_or(0)
                .min(255) as u8;
        }
    }
    Ok(resized)
}

fn region(
    pixels: &RgbaImage,
    rect: [f64; 4],
    output: (u32, u32),
    pad: bool,
) -> Result<RgbaImage, String> {
    if !pad {
        return crop_pixels(pixels, rect, output);
    }
    let (inner, (left, top, width, height)) = placement(pixels, rect, output)?;
    let part = crop_pixels(pixels, inner, (width, height))?;
    let mut canvas = RgbaImage::new(output.0, output.1);
    image::imageops::overlay(&mut canvas, &part, i64::from(left), i64::from(top));
    Ok(canvas)
}

fn inside(pixels: &RgbaImage, [x, y, width, height]: [f64; 4]) -> bool {
    x >= -0.001
        && y >= -0.001
        && x + width <= f64::from(pixels.width()) + 0.001
        && y + height <= f64::from(pixels.height()) + 0.001
}

/// Left, top, width and height in an output, in pixels.
type Spot = (u32, u32, u32, u32);

/// The part of `rect` the picture covers, and where it lands in `output`. A rect
/// may reach past the picture but must overlap it, and is at most twice its long edge.
fn placement(
    pixels: &RgbaImage,
    rect: [f64; 4],
    output: (u32, u32),
) -> Result<([f64; 4], Spot), String> {
    let [x, y, width, height] = rect;
    let (w, h) = (f64::from(pixels.width()), f64::from(pixels.height()));
    let reach = 2.0 * w.max(h);
    if !rect.iter().all(|v| v.is_finite())
        || w == 0.0
        || h == 0.0
        || width <= 0.0
        || height <= 0.0
        || width > reach
        || height > reach
        || output.0 == 0
        || output.1 == 0
        || output.0 > 1024
        || output.1 > 1024
    {
        return Err("Invalid image crop.".into());
    }
    let (left, top) = (x.max(0.0), y.max(0.0));
    let (right, bottom) = ((x + width).min(w), (y + height).min(h));
    let (sx, sy) = (f64::from(output.0) / width, f64::from(output.1) / height);
    let at_x = (((left - x) * sx).round() as u32).min(output.0 - 1);
    let at_y = (((top - y) * sy).round() as u32).min(output.1 - 1);
    let across = (((right - left) * sx).round() as u32).clamp(1, output.0 - at_x);
    let down = (((bottom - top) * sy).round() as u32).clamp(1, output.1 - at_y);
    if right - left < 1.0 || bottom - top < 1.0 {
        return Err("Invalid image crop.".into());
    }
    Ok((
        [left, top, right - left, bottom - top],
        (at_x, at_y, across, down),
    ))
}

fn crop_bounds(
    pixels: &RgbaImage,
    rect: [f64; 4],
    output: (u32, u32),
) -> Result<(u32, u32, u32, u32), String> {
    let [x, y, width, height] = rect;
    if !rect.iter().all(|v| v.is_finite())
        || pixels.width() == 0
        || pixels.height() == 0
        || x < -0.001
        || y < -0.001
        || width <= 0.0
        || height <= 0.0
        || x + width > f64::from(pixels.width()) + 0.001
        || y + height > f64::from(pixels.height()) + 0.001
        || output.0 == 0
        || output.1 == 0
        || output.0 > 1024
        || output.1 > 1024
    {
        return Err("Invalid image crop.".into());
    }
    let left = (x.max(0.0).round() as u32).min(pixels.width() - 1);
    let top = (y.max(0.0).round() as u32).min(pixels.height() - 1);
    let width = (width.round() as u32).min(pixels.width() - left).max(1);
    let height = (height.round() as u32).min(pixels.height() - top).max(1);
    Ok((left, top, width, height))
}

fn png_url(pixels: &RgbaImage) -> Result<String, String> {
    let mut bytes = Cursor::new(Vec::new());
    pixels
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|e| format!("Couldn't export that image: {e}"))?;
    Ok(data_url("image/png", bytes.get_ref()))
}

fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPTIMIZED_GIF: &[u8] = include_bytes!("../tests/fixtures/optimized-profile.gif");

    #[test]
    fn embedded_image_limit_accepts_two_mib_and_rejects_one_byte_more() {
        let mut bytes = vec![0; crate::protocol::MAX_IMAGE_BYTES];
        bytes[..6].copy_from_slice(b"GIF89a");
        let url = data_url("image/gif", &bytes);
        assert_eq!(embed_image(url.clone()), (Some(url), None));
        bytes.push(0);
        let (image, error) = embed_image(data_url("image/gif", &bytes));
        assert!(image.is_none());
        assert!(error.unwrap().contains("2,097,152 bytes"));
    }

    #[test]
    fn an_uncropped_small_gif_keeps_its_original_compression_and_loop_count() {
        assert!(OPTIMIZED_GIF.len() < 1_000_000);
        let source = data_url("image/gif", OPTIMIZED_GIF);
        let image = decode(&source, MAX_AVATAR_INPUT_BYTES).unwrap();
        assert!(image.is_animated());
        assert_eq!(
            crop_image(&image, [0.0, 0.0, 384.0, 384.0], (512, 512), false).unwrap(),
            source
        );
        assert!(crop_image(&image, [f64::NAN, 0.0, 384.0, 384.0], (512, 512), false).is_err());
        assert!(crop_image(&image, [0.0, 0.0, 384.0, 384.0], (2048, 2048), false).is_err());
    }

    #[test]
    fn a_small_optimized_gif_fits_after_cropping_without_losing_frames_or_timing() {
        let image = decode(
            &data_url("image/gif", OPTIMIZED_GIF),
            MAX_AVATAR_INPUT_BYTES,
        )
        .unwrap();
        let rect = [16.0, 16.0, 352.0, 352.0];
        assert!(
            encode_gif(&image.gif_bytes, rect, (352, 352), image.repeat, false)
                .unwrap()
                .is_none()
        );
        let result = crop_image(&image, rect, (512, 512), false).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(result.split_once(',').unwrap().1)
            .unwrap();
        assert!(bytes.len() <= MAX_GIF_BYTES);
        let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(bytes)).unwrap();
        assert!(
            matches!(decoder.loop_count(), image::metadata::LoopCount::Finite(n) if n.get() == 2)
        );
        let frames = decoder.into_frames().collect_frames().unwrap();
        let original = gif_decoder(OPTIMIZED_GIF)
            .unwrap()
            .into_frames()
            .collect_frames()
            .unwrap();
        assert_eq!(frames.len(), original.len());
        let (width, height) = frames[0].buffer().dimensions();
        assert_eq!(width, height);
        assert!(width < 352);
        for (before, after) in original.iter().zip(&frames) {
            assert_eq!(before.delay(), after.delay());
            assert_eq!(after.buffer().dimensions(), (width, height));
        }
    }

    #[test]
    fn animated_banner_crop_does_not_upscale_the_original() {
        let image = decode(
            &data_url("image/gif", OPTIMIZED_GIF),
            MAX_AVATAR_INPUT_BYTES,
        )
        .unwrap();
        let result = crop_image(&image, [0.0, 128.0, 384.0, 128.0], (1024, 341), true).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(result.split_once(',').unwrap().1)
            .unwrap();
        assert!(bytes.len() <= MAX_GIF_BYTES);
        let frames = image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
            .unwrap()
            .into_frames()
            .collect_frames()
            .unwrap();
        assert_eq!(frames.len(), 28);
        assert!(frames[0].buffer().width() <= 384);
        assert!(frames[0].buffer().height() <= 128);
    }

    #[test]
    fn gif_writer_stops_before_exceeding_the_limit() {
        use std::io::Write;
        let mut bytes = vec![0; MAX_GIF_BYTES - 1];
        let mut writer = GifOutput {
            bytes: &mut bytes,
            exceeded: false,
        };
        writer.write_all(&[1]).unwrap();
        assert!(!writer.exceeded);
        assert!(writer.write_all(&[2]).is_err());
        assert!(writer.exceeded);
        assert_eq!(bytes.len(), MAX_GIF_BYTES);
    }

    #[test]
    fn small_gif_exceeding_old_frame_and_pixel_limits_works_for_logo_and_banner() {
        let mut input = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new_with_speed(&mut input, 30);
            encoder
                .set_repeat(image::codecs::gif::Repeat::Finite(2))
                .unwrap();
            for index in 0..181 {
                let color = if index % 2 == 0 {
                    [255, 0, 0, 255]
                } else {
                    [0, 255, 0, 255]
                };
                let pixels = RgbaImage::from_fn(512, 384, |x, _| {
                    image::Rgba(if x < 256 { color } else { [0, 0, 255, 255] })
                });
                encoder
                    .encode_frame(image::Frame::from_parts(
                        pixels,
                        0,
                        0,
                        image::Delay::from_numer_denom_ms(100 + index * 10, 1),
                    ))
                    .unwrap();
            }
        }
        assert!(input.len() < MAX_GIF_BYTES);
        let source = data_url("image/gif", &input);
        let image = decode(&source, MAX_AVATAR_INPUT_BYTES).unwrap();
        assert!(
            u64::from(image.pixels.width()) * u64::from(image.pixels.height()) * 181 > 32_000_000
        );
        assert_eq!(
            crop_image(&image, [0.0, 0.0, 512.0, 384.0], (512, 384), false).unwrap(),
            source
        );
        for (rect, output, banner) in [
            ([0.0, 0.0, 128.0, 128.0], (128, 128), false),
            ([256.0, 128.0, 192.0, 64.0], (192, 64), true),
        ] {
            let url = crop_image(&image, rect, output, banner).unwrap();
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(url.split_once(',').unwrap().1)
                .unwrap();
            assert!(bytes.len() <= MAX_GIF_BYTES);
            let decoder = gif_decoder(&bytes).unwrap();
            assert!(
                matches!(decoder.loop_count(), image::metadata::LoopCount::Finite(n) if n.get() == 2)
            );
            let frames = decoder.into_frames().collect_frames().unwrap();
            assert_eq!(frames.len(), 181);
            for (index, frame) in frames.iter().enumerate() {
                assert_eq!(frame.buffer().dimensions(), output);
                assert_eq!(frame.delay().numer_denom_ms(), (100 + index as u32 * 10, 1));
                let color = if banner {
                    [0, 0, 255, 255]
                } else if index % 2 == 0 {
                    [255, 0, 0, 255]
                } else {
                    [0, 255, 0, 255]
                };
                assert_eq!(frame.buffer().get_pixel(0, 0).0, color);
            }
        }
    }

    #[test]
    fn transparent_gif_frames_clear_the_previous_image_after_cropping() {
        let mut input = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(&mut input);
            for right in [false, true] {
                let pixels = RgbaImage::from_fn(8, 8, |x, _| {
                    if (x >= 4) == right {
                        image::Rgba([255, 0, 0, 255])
                    } else {
                        image::Rgba([0, 0, 0, 0])
                    }
                });
                encoder.encode_frame(image::Frame::new(pixels)).unwrap();
            }
        }
        let image = decode(&data_url("image/gif", &input), MAX_AVATAR_INPUT_BYTES).unwrap();
        let result = crop_image(&image, [1.0, 1.0, 6.0, 6.0], (512, 512), false).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(result.split_once(',').unwrap().1)
            .unwrap();
        let frames = image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
            .unwrap()
            .into_frames()
            .collect_frames()
            .unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].buffer().get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(frames[0].buffer().get_pixel(5, 0)[3], 0);
        assert_eq!(frames[1].buffer().get_pixel(0, 0)[3], 0);
        assert_eq!(frames[1].buffer().get_pixel(5, 0).0, [255, 0, 0, 255]);
    }

    #[test]
    fn animated_profile_crop_keeps_frames_timing_and_selected_region() {
        let mut input = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(&mut input);
            encoder
                .set_repeat(image::codecs::gif::Repeat::Infinite)
                .unwrap();
            for (color, delay) in [([255, 0, 0, 255], 100), ([0, 255, 0, 255], 250)] {
                let pixels = RgbaImage::from_fn(8, 4, |x, _| {
                    if x < 4 {
                        image::Rgba(color)
                    } else {
                        image::Rgba([0, 0, 255, 255])
                    }
                });
                encoder
                    .encode_frame(image::Frame::from_parts(
                        pixels,
                        0,
                        0,
                        image::Delay::from_numer_denom_ms(delay, 1),
                    ))
                    .unwrap();
            }
        }
        let source = data_url("image/gif", &input);
        let decoded = decode(&source, MAX_AVATAR_INPUT_BYTES).unwrap();
        assert_eq!(decoded.preview, source);
        for (size, expected) in [((32, 32), (4, 4)), ((96, 32), (4, 1))] {
            let cropped = crop_image(&decoded, [0.0, 0.0, 4.0, 4.0], size, true).unwrap();
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(cropped.split_once(',').unwrap().1)
                .unwrap();
            let frames = image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
                .unwrap()
                .into_frames()
                .collect_frames()
                .unwrap();
            assert_eq!(frames.len(), 2);
            assert_eq!(frames[0].buffer().dimensions(), expected);
            assert_eq!(frames[0].buffer().get_pixel(0, 0).0, [255, 0, 0, 255]);
            assert_eq!(frames[1].buffer().get_pixel(0, 0).0, [0, 255, 0, 255]);
            assert_eq!(frames[0].delay().numer_denom_ms(), (100, 1));
            assert_eq!(frames[1].delay().numer_denom_ms(), (250, 1));
        }
    }

    #[test]
    fn a_sticker_crop_pads_what_lies_past_the_picture_with_transparency() {
        let pixels = RgbaImage::from_pixel(8, 4, image::Rgba([255, 0, 0, 255]));
        let image = decode(&png_url(&pixels).unwrap(), MAX_AVATAR_INPUT_BYTES).unwrap();
        let url = crop_padded(&image, [0.0, -2.0, 8.0, 8.0], (32, 32)).unwrap();
        let out = pixels_from_url(&url).into_rgba8();
        assert_eq!(out.dimensions(), (32, 32));
        assert_eq!(out.get_pixel(16, 2)[3], 0, "above the picture");
        assert_eq!(out.get_pixel(16, 29)[3], 0, "below the picture");
        assert_eq!(out.get_pixel(16, 16).0, [255, 0, 0, 255]);
        assert_eq!(
            out.get_pixel(0, 16).0,
            [255, 0, 0, 255],
            "the whole width kept"
        );
        let inside = crop_padded(&image, [0.0, 0.0, 4.0, 4.0], (32, 32)).unwrap();
        assert_eq!(
            pixels_from_url(&inside).into_rgba8().get_pixel(0, 0).0,
            [255, 0, 0, 255]
        );
        for rect in [
            [9.0, 0.0, 4.0, 4.0],
            [0.0, 0.0, 17.0, 17.0],
            [f64::NAN, 0.0, 8.0, 8.0],
        ] {
            assert!(crop_padded(&image, rect, (32, 32)).is_err(), "{rect:?}");
        }
    }

    #[test]
    fn an_animated_sticker_pads_every_frame_and_keeps_its_timing() {
        let mut input = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(&mut input);
            for (color, delay) in [([255, 0, 0, 255], 100), ([0, 255, 0, 255], 250)] {
                encoder
                    .encode_frame(image::Frame::from_parts(
                        RgbaImage::from_pixel(8, 4, image::Rgba(color)),
                        0,
                        0,
                        image::Delay::from_numer_denom_ms(delay, 1),
                    ))
                    .unwrap();
            }
        }
        let image = decode(&data_url("image/gif", &input), MAX_AVATAR_INPUT_BYTES).unwrap();
        let url = crop_padded(&image, [0.0, -2.0, 8.0, 8.0], (320, 320)).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(url.split_once(',').unwrap().1)
            .unwrap();
        let frames = image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
            .unwrap()
            .into_frames()
            .collect_frames()
            .unwrap();
        assert_eq!(frames.len(), 2);
        let (width, height) = frames[0].buffer().dimensions();
        assert_eq!((width, height), (8, 8), "never upscaled past the source");
        assert_eq!(frames[0].buffer().get_pixel(4, 0)[3], 0);
        assert_eq!(frames[0].buffer().get_pixel(4, 4).0, [255, 0, 0, 255]);
        assert_eq!(frames[1].buffer().get_pixel(4, 4).0, [0, 255, 0, 255]);
        assert_eq!(frames[1].delay().numer_denom_ms(), (250, 1));
    }

    fn pixels_from_url(url: &str) -> image::DynamicImage {
        let payload = url.split_once(',').unwrap().1;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(payload)
            .unwrap();
        image::load_from_memory(&bytes).unwrap()
    }

    #[test]
    fn crop_uses_selected_region_and_preserves_avatar_alpha() {
        let pixels = RgbaImage::from_fn(12, 4, |x, _| {
            if x < 4 {
                image::Rgba([255, 0, 0, 255])
            } else {
                image::Rgba([0, 0, 255, 128])
            }
        });
        let url = crop(&pixels, [4.0, 0.0, 4.0, 4.0], (512, 512), false, false).unwrap();
        let decoded = pixels_from_url(&url).into_rgba8();
        assert_eq!(decoded.dimensions(), (512, 512));
        assert_eq!(decoded.get_pixel(256, 256).0, [0, 0, 255, 128]);
    }

    #[test]
    fn banner_exports_jpeg_and_flattens_transparency_to_white() {
        let pixels = RgbaImage::from_pixel(6, 2, image::Rgba([0, 0, 0, 0]));
        let url = crop(&pixels, [0.0, 0.0, 6.0, 2.0], (1024, 341), true, false).unwrap();
        assert!(url.starts_with("data:image/jpeg;base64,"));
        let decoded = pixels_from_url(&url).into_rgb8();
        assert_eq!(decoded.dimensions(), (1024, 341));
        assert!(decoded.get_pixel(512, 170).0.iter().all(|v| *v >= 254));
    }

    #[test]
    fn transparent_colors_do_not_bleed_into_resized_edges() {
        let pixels = RgbaImage::from_fn(4, 4, |x, _| {
            if x < 2 {
                image::Rgba([255, 0, 0, 255])
            } else {
                image::Rgba([0, 0, 255, 0])
            }
        });
        let url = crop(&pixels, [0.0, 0.0, 4.0, 4.0], (64, 64), false, false).unwrap();
        let resized = pixels_from_url(&url).into_rgba8();
        assert!(
            resized
                .pixels()
                .any(|pixel| pixel[3] > 16 && pixel[3] < 240)
        );
        for pixel in resized.pixels().filter(|pixel| pixel[3] > 16) {
            assert_eq!(pixel[2], 0);
            assert!(pixel[0] >= 250);
        }
    }

    #[test]
    fn decode_rejects_corrupt_data_and_crop_rejects_invalid_coordinates() {
        assert!(decode("data:image/png;base64,broken", MAX_AVATAR_INPUT_BYTES).is_err());
        assert!(decode("https://example.com/avatar.png", MAX_AVATAR_INPUT_BYTES).is_err());
        let pixels = RgbaImage::new(4, 4);
        assert!(crop(&pixels, [f64::NAN, 0.0, 4.0, 4.0], (512, 512), false, false).is_err());
        assert!(crop(&pixels, [3.0, 0.0, 4.0, 4.0], (512, 512), false, false).is_err());
    }

    #[test]
    fn decode_prepares_a_stable_preview() {
        let pixels = RgbaImage::from_pixel(8, 6, image::Rgba([25, 50, 75, 255]));
        let decoded = decode(&png_url(&pixels).unwrap(), MAX_AVATAR_INPUT_BYTES).unwrap();
        assert_eq!(decoded.pixels, pixels);
        assert_eq!(pixels_from_url(&decoded.preview).into_rgba8(), pixels);
    }

    #[test]
    fn preview_is_bounded_without_reducing_crop_resolution() {
        let pixels = RgbaImage::from_pixel(2048, 1024, image::Rgba([25, 50, 75, 255]));
        let decoded = decode(&png_url(&pixels).unwrap(), MAX_AVATAR_INPUT_BYTES).unwrap();
        assert_eq!(decoded.pixels.dimensions(), (2048, 1024));
        let preview = pixels_from_url(&decoded.preview);
        assert_eq!((preview.width(), preview.height()), (1024, 512));
    }

    #[test]
    fn supported_upload_formats_decode_natively() {
        let pixels = RgbaImage::from_pixel(8, 6, image::Rgba([25, 50, 75, 255]));
        for (format, mime) in [
            (image::ImageFormat::Png, "image/png"),
            (image::ImageFormat::Jpeg, "image/jpeg"),
            (image::ImageFormat::Gif, "image/gif"),
            (image::ImageFormat::WebP, "image/webp"),
        ] {
            let mut bytes = Cursor::new(Vec::new());
            let image = image::DynamicImage::ImageRgba8(pixels.clone());
            if format == image::ImageFormat::Jpeg {
                image.to_rgb8().write_to(&mut bytes, format).unwrap();
            } else {
                image.write_to(&mut bytes, format).unwrap();
            }
            let decoded = decode(&data_url(mime, bytes.get_ref()), MAX_AVATAR_INPUT_BYTES).unwrap();
            assert_eq!(decoded.pixels.dimensions(), (8, 6), "{mime}");
        }
    }

    #[test]
    fn jpeg_orientation_matches_the_preview_and_crop() {
        let pixels = image::RgbImage::from_pixel(8, 6, image::Rgb([25, 50, 75]));
        let mut bytes = Cursor::new(Vec::new());
        pixels
            .write_to(&mut bytes, image::ImageFormat::Jpeg)
            .unwrap();
        let exif = [
            b'E', b'x', b'i', b'f', 0, 0, b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0,
            0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
        ];
        let mut oriented = vec![0xff, 0xd8, 0xff, 0xe1, 0, 34];
        oriented.extend_from_slice(&exif);
        oriented.extend_from_slice(&bytes.get_ref()[2..]);
        let decoded = decode(&data_url("image/jpeg", &oriented), MAX_AVATAR_INPUT_BYTES).unwrap();
        assert_eq!(decoded.pixels.dimensions(), (6, 8));
        let preview = pixels_from_url(&decoded.preview);
        assert_eq!((preview.width(), preview.height()), (6, 8));
    }
}
