//! The crop tool's numbers and its output, as `image_editor.rs` crops: the front
//! end draws the frame, the core decodes, crops and encodes.

use super::*;
use crate::image_edit::CropShape as Shape;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CropShape {
    /// An avatar or an icon: 512 square.
    Square,
    /// A profile banner: 3 to 1, encoded as JPEG.
    Banner,
    /// Square, and may zoom out past the picture: what it does not cover is transparent.
    Sticker,
}

/// What the crop frame needs: `aspect` is width over height; `pads` lets the
/// least zoom show the whole picture instead of filling the frame.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct CropSpec {
    pub shape: CropShape,
    pub aspect: f64,
    pub output_width: u32,
    pub output_height: u32,
    pub max_input_bytes: u64,
    pub pads: bool,
}

/// The frame's region in the picture's own pixels.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct CropRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[uniffi::export]
impl Core {
    pub fn crop_specs(&self) -> Vec<CropSpec> {
        [CropShape::Square, CropShape::Banner, CropShape::Sticker]
            .into_iter()
            .map(crop_spec)
            .collect()
    }

    /// The least zoom the frame allows for a picture this size, as the editor clamps it.
    pub fn crop_least_zoom(
        &self,
        shape: CropShape,
        frame_width: f64,
        frame_height: f64,
        picture_width: f64,
        picture_height: f64,
    ) -> f64 {
        shape_of(shape).least_zoom((frame_width, frame_height), (picture_width, picture_height))
    }

    /// The encoded picture the editor's Apply makes from `path`.
    pub async fn crop_picture(
        &self,
        path: String,
        shape: CropShape,
        rect: CropRect,
    ) -> Answer<Vec<u8>> {
        self.run(move |_| async move {
            let url = cropped(path, shape_of(shape), rect).await?;
            Ok(crate::chat_image::data_url_bytes(&url)?)
        })
        .await
    }

    /// The sticker editor's Apply then Add: the picked picture cropped, as the web editor sends it.
    pub async fn create_cropped_sticker(
        &self,
        guild_id: String,
        name: String,
        path: String,
        rect: CropRect,
    ) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        if name.trim().is_empty() {
            return Err(NAME_MISSING.into());
        }
        self.run(move |inner| async move {
            let image = cropped(path, Shape::Sticker, rect).await?;
            inner.gateway()?.send(ClientMessage::CreateGuildSticker {
                guild_id,
                name,
                image,
            });
            Ok(())
        })
        .await
    }
}

pub(super) async fn cropped(path: String, shape: Shape, rect: CropRect) -> Answer<String> {
    let made = tokio::task::spawn_blocking(move || {
        let limit = shape.input_limit();
        let src = crate::chat_image::attach_file(std::path::Path::new(&path), limit)?;
        let image = crate::image_edit::decode(&src, limit)?;
        shape.crop(&image, [rect.x, rect.y, rect.width, rect.height])
    })
    .await
    .map_err(|e| format!("Couldn't process that image: {e}"))?;
    Ok(made?)
}

pub(super) fn shape_of(shape: CropShape) -> Shape {
    match shape {
        CropShape::Square => Shape::Square,
        CropShape::Banner => Shape::Banner,
        CropShape::Sticker => Shape::Sticker,
    }
}

pub(crate) fn crop_spec(shape: CropShape) -> CropSpec {
    let inner = shape_of(shape);
    let (output_width, output_height) = inner.output();
    CropSpec {
        shape,
        aspect: inner.aspect(),
        output_width,
        output_height,
        max_input_bytes: inner.input_limit() as u64,
        pads: inner == Shape::Sticker,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crop_frame_uses_the_editors_numbers() {
        let banner = crop_spec(CropShape::Banner);
        assert_eq!(banner.aspect, 3.0);
        assert_eq!(
            (banner.output_width, banner.output_height),
            Shape::Banner.output()
        );
        assert_eq!(
            banner.max_input_bytes as usize,
            crate::image_edit::MAX_BANNER_INPUT_BYTES
        );
        let square = crop_spec(CropShape::Square);
        assert_eq!((square.output_width, square.output_height), (512, 512));
        assert!(!square.pads && crop_spec(CropShape::Sticker).pads);
    }

    #[tokio::test]
    async fn a_crop_comes_out_at_the_shapes_size() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../target")
            .join(format!("test-crop-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("wide.png");
        image::RgbaImage::from_pixel(300, 100, image::Rgba([200, 40, 90, 255]))
            .save(&path)
            .unwrap();
        let rect = CropRect {
            x: 0.0,
            y: 0.0,
            width: 300.0,
            height: 100.0,
        };
        let banner = cropped(path.display().to_string(), Shape::Banner, rect)
            .await
            .unwrap();
        assert!(banner.starts_with("data:image/jpeg;base64,"));
        let decoded = crate::image_edit::decode(&banner, 10_000_000).unwrap();
        assert_eq!(decoded.pixels.dimensions(), Shape::Banner.output());
        let sticker = cropped(path.display().to_string(), Shape::Sticker, rect)
            .await
            .unwrap();
        let decoded = crate::image_edit::decode(&sticker, 10_000_000).unwrap();
        assert_eq!(decoded.pixels.dimensions(), Shape::Sticker.output());
    }
}
