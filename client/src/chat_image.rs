use std::io::{Cursor, Read};
use std::path::Path;

use base64::Engine as _;
use image::{ImageDecoder, ImageEncoder, ImageReader};

pub const MAX_BYTES: usize = crate::protocol::MAX_IMAGE_BYTES;
pub const MAX_DM_BYTES: usize = 10 * 1024 * 1024;
/// What the crop editor accepts before it crops: an avatar's, and a banner's or sticker's.
pub(crate) const MAX_AVATAR_INPUT_BYTES: usize = 8_000_000;
pub(crate) const MAX_BANNER_INPUT_BYTES: usize = 10_000_000;
const MAX_PIXELS: u64 = 16_000_000;
const TOO_LARGE: &str = "Image too large (max 2 MiB / 2,097,152 bytes).";

#[cfg(test)]
pub fn read_file(path: &Path) -> Result<String, String> {
    read_file_strict(path, MAX_BYTES)
}

#[cfg(test)]
fn read_file_strict(path: &Path, max_bytes: usize) -> Result<String, String> {
    let max_bytes = max_bytes.min(MAX_DM_BYTES);
    let file = std::fs::File::open(path).map_err(|_| "Couldn't read that file.")?;
    let metadata = file.metadata().map_err(|_| "Couldn't read that file.")?;
    if !metadata.is_file() {
        return Err("That's not an image file.".into());
    }
    if metadata.len() > max_bytes as u64 {
        return Err(size_error(max_bytes));
    }
    let mut bytes = Vec::new();
    file.take((max_bytes + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "Couldn't read that file.")?;
    from_bytes_with_limit(&bytes, max_bytes)
}

fn size_error(limit: usize) -> String {
    if limit == MAX_BYTES {
        TOO_LARGE.into()
    } else {
        format!("Image too large (max {limit} bytes).")
    }
}

const MAX_INPUT_FILE_BYTES: u64 = 50 * 1024 * 1024;

pub fn read_file_with_limit(path: &Path, max_bytes: usize) -> Result<String, String> {
    read_file_with(path, max_bytes, from_bytes_with_limit)
}

/// For the composer: what it reads is decoded in full only when sent, so
/// attaching a picture costs a file read, not the work of an upload.
pub fn attach_file(path: &Path, max_bytes: usize) -> Result<String, String> {
    read_file_with(path, max_bytes, from_header)
}

pub fn attach_dropped(bytes: &[u8], max_bytes: usize) -> Result<String, String> {
    let max_bytes = max_bytes.min(MAX_DM_BYTES);
    if bytes.len() <= max_bytes {
        from_header(bytes, max_bytes)
    } else {
        compress_image_bytes(bytes, max_bytes)
    }
}

type Accept = fn(&[u8], usize) -> Result<String, String>;

fn read_file_with(path: &Path, max_bytes: usize, accept: Accept) -> Result<String, String> {
    let max_bytes = max_bytes.min(MAX_DM_BYTES);
    let file = std::fs::File::open(path).map_err(|_| "Couldn't read that file.")?;
    let metadata = file.metadata().map_err(|_| "Couldn't read that file.")?;
    if !metadata.is_file() {
        return Err("That's not an image file.".into());
    }
    if metadata.len() > MAX_INPUT_FILE_BYTES {
        return Err(size_error(max_bytes));
    }
    if metadata.len() <= max_bytes as u64 {
        let mut bytes = Vec::new();
        file.take((max_bytes + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| "Couldn't read that file.")?;
        return accept(&bytes, max_bytes);
    }
    compress_image_file(path, max_bytes)
}

/// Read in the drop handler itself: a screenshot dragged from macOS's thumbnail
/// sits in a temporary folder that is emptied moments after the drop.
pub fn read_dropped(path: &Path) -> Option<std::sync::Arc<Vec<u8>>> {
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_INPUT_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_INPUT_FILE_BYTES).then(|| std::sync::Arc::new(bytes))
}

fn compress_image_file(path: &Path, max_bytes: usize) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|_| "Couldn't read that file.")?;
    let mut bytes = Vec::new();
    file.take(MAX_INPUT_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Couldn't read that file.")?;
    if bytes.len() > MAX_INPUT_FILE_BYTES as usize {
        return Err(size_error(max_bytes));
    }
    compress_image_bytes(&bytes, max_bytes)
}

pub fn compress_image_bytes(bytes: &[u8], max_bytes: usize) -> Result<String, String> {
    let format = image::guess_format(bytes).map_err(|_| "That's not a supported image.")?;
    if format == image::ImageFormat::Gif {
        return Err(size_error(max_bytes));
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(MAX_PIXELS * 8);
    reader.limits(limits);
    let decoder = reader
        .into_decoder()
        .map_err(|_| "Couldn't open that image.")?;
    let dynamic =
        image::DynamicImage::from_decoder(decoder).map_err(|_| "Couldn't decode that image.")?;

    for max_dim in [2048, 1600, 1280] {
        let resized = if dynamic.width() > max_dim || dynamic.height() > max_dim {
            dynamic.thumbnail(max_dim, max_dim)
        } else {
            dynamic.clone()
        };

        if resized.color().has_alpha() {
            let mut png_buf = Vec::new();
            if resized
                .write_to(&mut Cursor::new(&mut png_buf), image::ImageFormat::Png)
                .is_ok()
                && png_buf.len() <= max_bytes
            {
                return Ok(data_url("image/png", &png_buf));
            }
        }

        let rgb = resized.to_rgb8();
        for quality in [85, 75, 65] {
            let mut jpeg_buf = Vec::new();
            let mut encoder =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_buf, quality);
            if encoder
                .encode(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    image::ExtendedColorType::Rgb8,
                )
                .is_ok()
                && jpeg_buf.len() <= max_bytes
            {
                return Ok(data_url("image/jpeg", &jpeg_buf));
            }
        }
    }
    Err(size_error(max_bytes))
}

pub fn thumbnail_data_url(bytes: &[u8]) -> Result<String, String> {
    match discordia_image_policy::create(bytes)? {
        Some(preview) => Ok(data_url(preview.mime, &preview.bytes)),
        None => {
            let format = image::guess_format(bytes).map_err(|e| e.to_string())?;
            Ok(data_url(format.to_mime_type(), bytes))
        }
    }
}

pub fn data_url_bytes(url: &str) -> Result<Vec<u8>, &'static str> {
    let payload = url
        .strip_prefix("data:")
        .and_then(|rest| rest.split_once(";base64,"))
        .map(|(_, payload)| payload)
        .ok_or("Invalid image.")?;
    base64::engine::general_purpose::STANDARD
        .decode(payload)
        .map_err(|_| "Invalid image.")
}

pub fn preview_data_url(source_url: &str) -> Result<Option<String>, String> {
    let bytes = data_url_bytes(source_url)?;
    Ok(discordia_image_policy::create(&bytes)?
        .map(|preview| data_url(preview.mime, &preview.bytes)))
}

#[cfg(test)]
fn from_bytes(bytes: &[u8]) -> Result<String, String> {
    from_bytes_with_limit(bytes, MAX_BYTES)
}

pub(crate) fn from_bytes_with_limit(bytes: &[u8], max_bytes: usize) -> Result<String, String> {
    let (format, decoder) = open_checked(bytes, max_bytes)?;
    image::DynamicImage::from_decoder(decoder).map_err(|_| "Couldn't decode that image.")?;
    Ok(data_url(format.to_mime_type(), bytes))
}

fn from_header(bytes: &[u8], max_bytes: usize) -> Result<String, String> {
    let (format, _) = open_checked(bytes, max_bytes)?;
    Ok(data_url(format.to_mime_type(), bytes))
}

/// Reads the header alone: format, size and pixel count, before any pixel is decoded.
fn open_checked(
    bytes: &[u8],
    max_bytes: usize,
) -> Result<(image::ImageFormat, impl ImageDecoder + '_), String> {
    if bytes.len() > max_bytes.min(MAX_DM_BYTES) {
        return Err(size_error(max_bytes));
    }
    let format = image::guess_format(bytes).map_err(|_| "That's not a supported image.")?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(MAX_PIXELS * 8);
    reader.limits(limits);
    let decoder = reader
        .into_decoder()
        .map_err(|_| "Couldn't open that image.")?;
    let (width, height) = decoder.dimensions();
    check_dimensions(u64::from(width), u64::from(height))?;
    Ok((format, decoder))
}

#[cfg(feature = "ui")]
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn read_clipboard(max_bytes: usize) -> Result<String, String> {
    // The system clipboard is not to be read from two threads at once; a second ask is refused, not queued.
    static READING: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
    let _reading = READING
        .try_lock()
        .ok_or("Still reading the last picture.")?;
    let mut clipboard = arboard::Clipboard::new().map_err(|_| "Clipboard unavailable.")?;
    let image = clipboard
        .get_image()
        .map_err(|_| "Couldn't read an image from the clipboard.")?;
    rgba_png_with_limit(image.width, image.height, &image.bytes, max_bytes)
}

#[cfg(target_os = "android")]
pub fn read_clipboard(max_bytes: usize) -> Result<String, String> {
    from_bytes_with_limit(&crate::android::read_clipboard_image()?, max_bytes)
}

#[cfg(target_os = "ios")]
pub fn read_clipboard(_max_bytes: usize) -> Result<String, String> {
    Err("Pasting clipboard images is not available on mobile yet.".into())
}

fn check_dimensions(width: u64, height: u64) -> Result<(), String> {
    if width == 0 || height == 0 || width > 8192 || height > 8192 || width * height > MAX_PIXELS {
        return Err("That image has too many pixels.".into());
    }
    Ok(())
}

#[cfg(test)]
fn rgba_png(width: usize, height: usize, pixels: &[u8]) -> Result<String, String> {
    rgba_png_with_limit(width, height, pixels, MAX_BYTES)
}

fn rgba_png_with_limit(
    width: usize,
    height: usize,
    pixels: &[u8],
    max_bytes: usize,
) -> Result<String, String> {
    check_dimensions(width as u64, height as u64)?;
    if width.checked_mul(height).and_then(|n| n.checked_mul(4)) != Some(pixels.len()) {
        return Err("Invalid clipboard image.".into());
    }
    let mut bytes = BoundedBytes(Vec::new(), max_bytes.min(MAX_DM_BYTES));
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(
            pixels,
            width as u32,
            height as u32,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|_| size_error(max_bytes))?;
    Ok(data_url("image/png", &bytes.0))
}

struct BoundedBytes(Vec<u8>, usize);

impl std::io::Write for BoundedBytes {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > self.1.saturating_sub(self.0.len()) {
            return Err(std::io::Error::other(size_error(self.1)));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// What a base64 data URL decodes to.
pub(crate) fn data_url_len(url: &str) -> usize {
    let payload = url.split_once(',').map_or("", |(_, payload)| payload);
    let padding = payload.bytes().rev().take_while(|b| *b == b'=').count();
    (payload.len() / 4 * 3).saturating_sub(padding)
}

pub(crate) fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn community_image_limit_can_expand_without_changing_the_default() {
        let url = rgba_png(1, 1, &[1, 2, 3, 255]).unwrap();
        let mut bytes = base64::engine::general_purpose::STANDARD
            .decode(url.split_once(',').unwrap().1)
            .unwrap();
        bytes.resize(MAX_BYTES + 1, 0);
        assert!(from_bytes(&bytes).is_err());
        assert!(from_bytes_with_limit(&bytes, crate::protocol::MAX_GUILD_UPLOAD_BYTES).is_ok());
        assert!(from_bytes_with_limit(&bytes, 2_000_000).is_err());
        let mut sink = BoundedBytes(Vec::new(), crate::protocol::MAX_GUILD_UPLOAD_BYTES);
        use std::io::Write;
        assert!(
            sink.write_all(&vec![0; crate::protocol::MAX_GUILD_UPLOAD_BYTES])
                .is_ok()
        );
        assert!(sink.write_all(&[0]).is_err());
    }
    use super::*;

    #[test]
    fn animated_chat_images_keep_the_original_bytes() {
        let bytes = include_bytes!("../tests/fixtures/optimized-profile.gif");
        assert!(bytes.len() < 1_000_000);
        let url = from_bytes(bytes).unwrap();
        assert!(url.starts_with("data:image/gif;base64,"));
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(url.split_once(',').unwrap().1)
                .unwrap(),
            bytes
        );
    }

    #[test]
    fn rejects_non_images_and_oversized_input() {
        assert!(from_bytes(b"not an image").is_err());
        assert_eq!(from_bytes(&vec![0; MAX_BYTES + 1]), Err(TOO_LARGE.into()));
        assert!(rgba_png(1, 1, &[0; 3]).is_err());
        assert!(rgba_png(usize::MAX, 2, &[]).is_err());
    }

    #[test]
    fn clipboard_png_preserves_alpha_and_file_bytes() {
        let url = rgba_png(2, 1, &[255, 0, 0, 255, 0, 255, 0, 64]).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(url.split_once(',').unwrap().1)
            .unwrap();
        assert_eq!(from_bytes(&bytes).unwrap(), url);
        assert_eq!(
            image::load_from_memory(&bytes)
                .unwrap()
                .into_rgba8()
                .as_raw(),
            &[255, 0, 0, 255, 0, 255, 0, 64]
        );
        assert!(from_bytes(&bytes[..bytes.len() / 2]).is_err());
    }

    #[test]
    fn png_writer_never_exceeds_upload_limit() {
        use std::io::Write;
        let mut output = BoundedBytes(vec![0; MAX_BYTES - 1], MAX_BYTES);
        assert!(output.write_all(&[1, 2]).is_err());
        assert_eq!(output.0.len(), MAX_BYTES - 1);
        assert!(check_dimensions(8192, 8192).is_err());
    }

    #[test]
    fn native_file_read_is_bounded_and_uses_content_type() {
        let path =
            std::env::temp_dir().join(format!("discordia-image-{}.txt", uuid::Uuid::new_v4()));
        let url = rgba_png(1, 1, &[5, 6, 7, 255]).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(url.split_once(',').unwrap().1)
            .unwrap();
        std::fs::write(&path, bytes).unwrap();
        assert_eq!(read_file(&path).unwrap(), url);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len((MAX_BYTES + 1) as u64)
            .unwrap();
        assert_eq!(read_file(&path), Err(TOO_LARGE.into()));
        std::fs::remove_file(&path).unwrap();
        assert!(read_file(&path).is_err());
    }

    #[test]
    fn read_file_with_limit_allows_higher_configured_limit() {
        let path =
            std::env::temp_dir().join(format!("discordia-sticker-{}.png", uuid::Uuid::new_v4()));
        let mut seed = 123456789u32;
        let pixels: Vec<u8> = (0..800 * 800 * 4)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (seed >> 16) as u8
            })
            .collect();
        let url = rgba_png_with_limit(800, 800, &pixels, 5_000_000).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(url.split_once(',').unwrap().1)
            .unwrap();
        assert!(bytes.len() > MAX_BYTES);
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(read_file(&path), Err(TOO_LARGE.into()));
        assert!(read_file_with_limit(&path, 5_000_000).is_ok());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_dropped_screenshot_survives_its_file_being_removed() {
        let path =
            std::env::temp_dir().join(format!("discordia-drop-{}.png", uuid::Uuid::new_v4()));
        let url = rgba_png_with_limit(4, 4, &[200; 4 * 4 * 4], MAX_BYTES).unwrap();
        let png = base64::engine::general_purpose::STANDARD
            .decode(url.split_once(',').unwrap().1)
            .unwrap();
        std::fs::write(&path, &png).unwrap();
        let bytes = read_dropped(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(read_file_with_limit(&path, MAX_BYTES).is_err());
        assert!(
            attach_dropped(&bytes, MAX_BYTES)
                .unwrap()
                .starts_with("data:image/png")
        );
        assert!(read_dropped(&path).is_none());
    }

    #[test]
    fn attaching_checks_the_header_and_leaves_the_pixels_to_sending() {
        let url = rgba_png_with_limit(64, 64, &[90; 64 * 64 * 4], MAX_BYTES).unwrap();
        let mut png = base64::engine::general_purpose::STANDARD
            .decode(url.split_once(',').unwrap().1)
            .unwrap();
        let cut = png.len() - 20;
        png.truncate(cut);
        assert!(attach_dropped(&png, MAX_BYTES).is_ok());
        assert!(
            from_bytes_with_limit(&png, MAX_BYTES).is_err(),
            "sending still decodes it whole"
        );

        let mut huge = png.clone();
        huge[16..24].copy_from_slice(&[0, 0, 0x4e, 0x20, 0, 0, 0x4e, 0x20]);
        assert!(
            attach_dropped(&huge, MAX_BYTES).is_err(),
            "20000x20000 is refused from the header"
        );
        assert!(attach_dropped(b"not a picture", MAX_BYTES).is_err());
    }

    #[test]
    fn thumbnail_data_url_resizes_large_and_preserves_small() {
        let small_url = rgba_png(2, 1, &[255, 0, 0, 255, 0, 255, 0, 64]).unwrap();
        let small_bytes = base64::engine::general_purpose::STANDARD
            .decode(small_url.split_once(',').unwrap().1)
            .unwrap();
        let thumb_small = thumbnail_data_url(&small_bytes).unwrap();
        assert_eq!(thumb_small, small_url);

        let large_rgba = vec![128u8; 800 * 600 * 4];
        let mut large_png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut large_png)
            .write_image(&large_rgba, 800, 600, image::ExtendedColorType::Rgba8)
            .unwrap();
        let thumb_large = thumbnail_data_url(&large_png).unwrap();
        assert!(thumb_large.starts_with("data:image/"));
        let thumb_bytes = base64::engine::general_purpose::STANDARD
            .decode(thumb_large.split_once(',').unwrap().1)
            .unwrap();
        let decoded = image::load_from_memory(&thumb_bytes).unwrap();
        assert!(decoded.width() <= discordia_image_policy::WIDTH);
        assert!(decoded.height() <= discordia_image_policy::HEIGHT);
        assert_eq!(decoded.width(), 640);
        assert_eq!(decoded.height(), 480);
    }

    #[test]
    fn compress_image_bytes_downscales_oversized_photos() {
        let large_rgba = vec![200u8; 3000 * 2000 * 4];
        let mut large_png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut large_png)
            .write_image(&large_rgba, 3000, 2000, image::ExtendedColorType::Rgba8)
            .unwrap();
        let compressed_url = compress_image_bytes(&large_png, 100 * 1024).unwrap();
        assert!(compressed_url.starts_with("data:image/"));
        let compressed_bytes = base64::engine::general_purpose::STANDARD
            .decode(compressed_url.split_once(',').unwrap().1)
            .unwrap();
        assert!(compressed_bytes.len() <= 100 * 1024);
        let decoded = image::load_from_memory(&compressed_bytes).unwrap();
        assert!(decoded.width() <= 2048);
        assert!(decoded.height() <= 2048);
    }
}
