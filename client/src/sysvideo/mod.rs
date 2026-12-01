#[cfg(target_os = "android")]
mod android;
#[cfg(any(
    target_os = "android",
    target_os = "macos",
    target_os = "windows",
    test
))]
pub(crate) mod fallback;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(
    target_os = "android",
    target_os = "macos",
    target_os = "windows",
    test
))]
pub(crate) mod metrics;
#[cfg(any(target_os = "android", test))]
pub(crate) mod mobile_budget;
#[cfg(any(target_os = "android", target_os = "windows", test))]
pub(crate) mod pacing;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "windows")]
pub struct Frame {
    pub buffer: livekit::webrtc::video_frame::I420Buffer,
    pub timestamp_us: i64,
}

/// Android hands over already-decoded I420 planes, so the frame carries the
/// rotation the capturer reported; the desktop backends bake theirs in.
#[cfg(target_os = "android")]
pub struct Frame {
    pub buffer: livekit::webrtc::video_frame::I420Buffer,
    pub timestamp_us: i64,
    pub rotation: livekit::webrtc::video_frame::VideoRotation,
    pub conversion_time: std::time::Duration,
    pub copy_time: std::time::Duration,
}

#[cfg(target_os = "macos")]
pub struct Frame {
    buffer: objc2_core_foundation::CFRetained<objc2_core_video::CVPixelBuffer>,
}

#[cfg(target_os = "macos")]
impl Frame {
    #[allow(clippy::wrong_self_convention)]
    pub fn into_consumable_pixel_buffer(&self) -> *mut std::ffi::c_void {
        objc2_core_foundation::CFRetained::into_raw(self.buffer.clone())
            .as_ptr()
            .cast()
    }
}

#[cfg(any(target_os = "android", target_os = "macos", target_os = "windows"))]
pub type FrameSink = Box<dyn Fn(Frame) + Send + Sync>;

#[cfg(target_os = "macos")]
pub struct Capture {
    _inner: macos::MacVideoCapture,
}

#[cfg(target_os = "windows")]
pub struct Capture {
    _inner: windows::WinVideoCapture,
}

#[cfg(target_os = "android")]
pub struct Capture {
    _inner: android::AndroidVideoCapture,
}

#[cfg(target_os = "android")]
impl Capture {
    pub(crate) fn control(&self) -> android::CaptureControl {
        self._inner.control.clone()
    }
}

#[cfg(any(target_os = "android", target_os = "macos", target_os = "windows"))]
impl Capture {
    pub(crate) fn metrics(&self) -> std::sync::Arc<metrics::Metrics> {
        self._inner.metrics.clone()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub max_bitrate: u64,
    pub adaptive_quality: bool,
    pub priority: Priority,
    pub codec: Codec,
    pub encoder: Encoder,
    pub gpu_preprocessing: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Encoder {
    #[default]
    Auto,
    Gpu,
    Cpu,
}

pub fn hardware_encoder_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "Hardware"
    } else {
        "GPU"
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Codec {
    #[default]
    Auto,
    H264,
    Vp8,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CodecCapabilities {
    pub software: Vec<String>,
    pub hardware: Vec<String>,
}

impl CodecCapabilities {
    pub fn supports(&self, codec: Codec, encoder: Encoder) -> bool {
        let name = match codec {
            Codec::Auto => return self.resolve(codec, encoder).is_ok(),
            Codec::H264 => "H264",
            Codec::Vp8 => "VP8",
        };
        let contains = |names: &[String]| names.iter().any(|n| n.eq_ignore_ascii_case(name));
        match encoder {
            Encoder::Cpu => contains(&self.software),
            Encoder::Gpu => contains(&self.hardware),
            Encoder::Auto => contains(&self.hardware) || contains(&self.software),
        }
    }

    pub fn resolve(&self, codec: Codec, encoder: Encoder) -> Result<Codec, String> {
        self.resolve_preference(codec, encoder, cfg!(target_os = "android"))
    }

    fn resolve_preference(
        &self,
        codec: Codec,
        encoder: Encoder,
        prefer_hardware: bool,
    ) -> Result<Codec, String> {
        if codec == Codec::Auto {
            if prefer_hardware
                && encoder == Encoder::Auto
                && let Some(codec) = [Codec::H264, Codec::Vp8]
                    .into_iter()
                    .find(|candidate| self.supports(*candidate, Encoder::Gpu))
            {
                return Ok(codec);
            }
            [Codec::H264, Codec::Vp8]
                .into_iter()
                .find(|candidate| self.supports(*candidate, encoder))
                .ok_or_else(|| "No compatible video codec. Choose another encoder.".into())
        } else if self.supports(codec, encoder) {
            Ok(codec)
        } else {
            Err("Video codec is not compatible with the selected encoder. Choose Automatic or another encoder.".into())
        }
    }
}

pub(crate) async fn codec_capabilities() -> Result<CodecCapabilities, String> {
    static CAPS: std::sync::OnceLock<CodecCapabilities> = std::sync::OnceLock::new();
    tokio::task::spawn_blocking(|| {
        CAPS.get_or_init(|| {
            use webrtc_sys::webrtc::ffi::{VideoEncoderBackend, video_encoder_codec_list};
            CodecCapabilities {
                software: video_encoder_codec_list(VideoEncoderBackend::Software),
                hardware: video_encoder_codec_list(VideoEncoderBackend::Hardware),
            }
        })
        .clone()
    })
    .await
    .map_err(|e| format!("Couldn't check video codec compatibility: {e}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Priority {
    Motion,
    Detail,
    Balanced,
}

pub(crate) fn fit_resolution(width: u32, height: u32, settings: Settings) -> (u32, u32) {
    #[cfg(target_os = "android")]
    let settings = mobile_resolution_bounds(width, height, settings);
    let ratio = (settings.width as f64 / width.max(1) as f64)
        .min(settings.height as f64 / height.max(1) as f64)
        .min(1.0);
    let even = |value: u32| (value / 2 * 2).max(2);
    (
        even((width as f64 * ratio) as u32),
        even((height as f64 * ratio) as u32),
    )
}

#[cfg(any(target_os = "android", test))]
fn mobile_resolution_bounds(width: u32, height: u32, mut settings: Settings) -> Settings {
    if (width < height) != (settings.width < settings.height) {
        std::mem::swap(&mut settings.width, &mut settings.height);
    }
    settings
}

/// `YuvConverter` wraps both chroma planes with the luma stride and interleaves
/// U and V inside each row, so only the last row of a plane is short.
#[cfg(any(target_os = "android", test))]
pub(crate) fn copy_i420_plane_into(
    source: &[u8],
    source_stride: usize,
    rows: usize,
    destination: &mut [u8],
    destination_stride: u32,
) -> Result<(), String> {
    let row_len = source_stride.min(destination_stride as usize);
    if source_stride == 0 || rows == 0 || row_len == 0 {
        return Err("invalid plane geometry".into());
    }
    let needed = source_stride
        .checked_mul(rows - 1)
        .and_then(|head| head.checked_add(row_len))
        .ok_or("invalid plane size")?;
    if source.len() < needed {
        return Err("the captured plane is shorter than its stride".into());
    }
    if source_stride == destination_stride as usize {
        let output = destination
            .get_mut(..needed)
            .ok_or("invalid plane stride")?;
        output.copy_from_slice(&source[..needed]);
        return Ok(());
    }
    for row in 0..rows {
        let from = row * source_stride;
        let to = row * destination_stride as usize;
        if to + row_len > destination.len() {
            return Err("invalid plane stride".into());
        }
        destination[to..to + row_len].copy_from_slice(&source[from..from + row_len]);
    }
    Ok(())
}

#[cfg(test)]
mod plane_tests {
    use super::copy_i420_plane_into;

    #[test]
    fn contiguous_planes_copy_in_bulk_without_overwriting_the_tail() {
        let mut output = [99; 14];
        copy_i420_plane_into(&[3; 12], 4, 3, &mut output, 4).unwrap();
        assert_eq!(&output[..12], &[3; 12]);
        assert_eq!(&output[12..], &[99; 2]);
        assert!(copy_i420_plane_into(&[3; 12], 4, 3, &mut [0; 11], 4).is_err());
    }

    #[test]
    fn interleaved_chroma_copies_its_short_last_row() {
        let stride = 8;
        let rows = 3;
        let source: Vec<u8> = (0..(stride * (rows - 1) + stride / 2) as u8).collect();
        let mut destination = vec![0u8; (stride / 2) * rows];
        copy_i420_plane_into(&source, stride, rows, &mut destination, (stride / 2) as u32).unwrap();
        assert_eq!(&destination[0..4], &[0, 1, 2, 3]);
        assert_eq!(&destination[4..8], &[8, 9, 10, 11]);
        assert_eq!(&destination[8..12], &[16, 17, 18, 19]);
    }

    #[test]
    fn a_plane_shorter_than_its_rows_is_refused() {
        assert!(copy_i420_plane_into(&[0; 10], 8, 3, &mut [0; 12], 4).is_err());
        assert!(copy_i420_plane_into(&[0; 20], 0, 1, &mut [0; 4], 4).is_err());
        assert!(copy_i420_plane_into(&[0; 20], 8, 0, &mut [0; 4], 4).is_err());
    }
}

#[cfg(test)]
mod resolution_tests {
    use super::{Codec, CodecCapabilities, Encoder};

    #[test]
    fn automatic_prefers_a_real_hardware_codec_over_software_h264() {
        let caps = CodecCapabilities {
            software: vec!["H264".into(), "VP8".into()],
            hardware: vec!["VP8".into()],
        };
        assert_eq!(
            caps.resolve_preference(Codec::Auto, Encoder::Auto, true),
            Ok(Codec::Vp8)
        );
        assert_eq!(
            caps.resolve_preference(Codec::Auto, Encoder::Auto, false),
            Ok(Codec::H264)
        );
        assert_eq!(caps.resolve(Codec::Auto, Encoder::Cpu), Ok(Codec::H264));
        assert_eq!(caps.resolve(Codec::H264, Encoder::Auto), Ok(Codec::H264));
    }

    #[test]
    fn automatic_codec_uses_available_encoders_without_assuming_hardware() {
        let caps = CodecCapabilities {
            software: vec!["VP8".into()],
            hardware: vec![],
        };
        assert_eq!(caps.resolve(Codec::Auto, Encoder::Auto), Ok(Codec::Vp8));
        assert_eq!(caps.resolve(Codec::Auto, Encoder::Cpu), Ok(Codec::Vp8));
        assert!(caps.resolve(Codec::Auto, Encoder::Gpu).is_err());
        assert!(caps.resolve(Codec::H264, Encoder::Auto).is_err());
    }

    #[test]
    fn codec_support_is_specific_to_the_selected_encoder() {
        let caps = CodecCapabilities {
            software: vec!["h264".into(), "vp8".into()],
            hardware: vec!["H264".into()],
        };
        for encoder in [Encoder::Auto, Encoder::Cpu, Encoder::Gpu] {
            assert_eq!(caps.resolve(Codec::Auto, encoder), Ok(Codec::H264));
        }
        assert!(caps.supports(Codec::Vp8, Encoder::Cpu));
        assert!(!caps.supports(Codec::Vp8, Encoder::Gpu));
        assert!(
            CodecCapabilities::default()
                .resolve(Codec::Auto, Encoder::Auto)
                .is_err()
        );
    }

    #[tokio::test]
    async fn native_codec_probe_reports_the_builtin_vp8_encoder() {
        let caps = super::codec_capabilities().await.unwrap();
        assert!(caps.supports(Codec::Vp8, Encoder::Cpu), "{caps:?}");
        assert!(caps.resolve(Codec::Auto, Encoder::Auto).is_ok());
        let cached = super::codec_capabilities().await.unwrap();
        assert_eq!(caps.software, cached.software);
        assert_eq!(caps.hardware, cached.hardware);
        #[cfg(target_os = "macos")]
        assert!(!caps.supports(Codec::Vp8, Encoder::Gpu), "{caps:?}");
        eprintln!("Native codec capabilities: {caps:?}");
    }

    #[test]
    fn capture_fits_portrait_and_ultrawide_without_stretching_or_upscaling() {
        let settings = super::Settings {
            width: 1920,
            height: 1080,
            fps: 60,
            max_bitrate: 16_000_000,
            adaptive_quality: false,
            priority: super::Priority::Motion,
            codec: super::Codec::H264,
            encoder: crate::sysvideo::Encoder::Auto,
            gpu_preprocessing: true,
        };
        assert_eq!(super::fit_resolution(3440, 1440, settings), (1920, 802));
        assert_eq!(
            super::fit_resolution(1080, 1920, settings),
            if cfg!(target_os = "android") {
                (1080, 1920)
            } else {
                (606, 1080)
            }
        );
        assert_eq!(super::fit_resolution(801, 601, settings), (800, 600));
    }

    #[cfg(feature = "ui")]
    #[test]
    fn mobile_capture_rotates_its_budget_with_the_display() {
        let settings = crate::features::screenshare::native_settings("720");
        for (width, height, expected) in [
            (1080, 2400, (576, 1280)),
            (2400, 1080, (1280, 576)),
            (1080, 1920, (720, 1280)),
            (1920, 1080, (1280, 720)),
            (360, 800, (360, 800)),
        ] {
            let bounds = super::mobile_resolution_bounds(width, height, settings);
            let actual = super::fit_resolution(width, height, bounds);
            assert_eq!(actual, expected);
            assert!(actual.0 * actual.1 <= 1280 * 720);
            assert_eq!(
                (bounds.fps, bounds.max_bitrate),
                (settings.fps, settings.max_bitrate)
            );
        }
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Display(u32),
    Window(u32),
    Application(i32),
    #[cfg(target_os = "android")]
    AndroidScreen,
    #[cfg(target_os = "windows")]
    WindowsMonitor(isize),
    #[cfg(target_os = "windows")]
    WindowsWindow(isize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub target: Target,
    pub title: String,
    pub app: Option<String>,
    pub width: u32,
    pub height: u32,
}

#[cfg(target_os = "macos")]
pub fn sources() -> Result<Vec<Source>, String> {
    macos::sources()
}

#[cfg(target_os = "macos")]
pub(crate) fn content_filter(
    target: Target,
) -> Result<objc2::rc::Retained<objc2_screen_capture_kit::SCContentFilter>, String> {
    macos::content_filter(target)
}

#[cfg(target_os = "windows")]
pub fn sources() -> Result<Vec<Source>, String> {
    windows::sources()
}

#[cfg(target_os = "android")]
pub fn sources() -> Result<Vec<Source>, String> {
    android::sources()
}

#[cfg(not(any(target_os = "android", target_os = "macos", target_os = "windows")))]
pub fn sources() -> Result<Vec<Source>, String> {
    Err("native screen capture isn't implemented on this platform".into())
}

pub fn supported() -> bool {
    cfg!(any(
        target_os = "android",
        target_os = "macos",
        target_os = "windows"
    ))
}

pub async fn thumbnail(target: Target) -> Result<String, String> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        static SLOTS: std::sync::OnceLock<std::sync::Arc<tokio::sync::Semaphore>> =
            std::sync::OnceLock::new();
        let permit = SLOTS
            .get_or_init(|| std::sync::Arc::new(tokio::sync::Semaphore::new(2)))
            .clone()
            .acquire_owned()
            .await
            .map_err(|e| e.to_string())?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            capture_thumbnail(target)
        })
        .await
        .map_err(|e| format!("preview worker failed: {e}"))?
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = target;
        Err("Native previews aren't available on this platform".into())
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn capture_thumbnail(target: Target) -> Result<String, String> {
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    let first = parking_lot::Mutex::new(Some(send));
    let sink: FrameSink = Box::new(move |frame| {
        if let Some(send) = first.lock().take()
            && send.send(frame_png(frame)).is_err()
        {
            tracing::debug!("preview receiver closed");
        }
    });
    let settings = Settings {
        width: 320,
        height: 180,
        fps: 1,
        max_bitrate: 0,
        adaptive_quality: false,
        priority: Priority::Detail,
        codec: Codec::H264,
        encoder: crate::sysvideo::Encoder::Auto,
        gpu_preprocessing: true,
    };
    let (fatal, _failures) = tokio::sync::mpsc::unbounded_channel();
    #[cfg(target_os = "windows")]
    let capture = windows::WinVideoCapture::start(target, settings, sink, fatal, false)?;
    #[cfg(target_os = "macos")]
    let capture = macos::MacVideoCapture::start(target, settings, sink, fatal, false)?;
    let result = receive
        .recv_timeout(std::time::Duration::from_secs(2))
        .map_err(|e| format!("No preview frame: {e}"));
    #[cfg(target_os = "windows")]
    capture.stop()?;
    #[cfg(target_os = "macos")]
    drop(capture);
    result?
}

#[cfg(all(test, target_os = "windows"))]
mod preview_tests {
    #[test]
    fn thumbnail_png_preserves_color_channels() {
        use base64::Engine;
        let mut buffer = livekit::webrtc::video_frame::I420Buffer::new(2, 2);
        let (sy, su, sv) = buffer.strides();
        let (y, u, v) = buffer.data_mut();
        let red = [0, 0, 255, 255].repeat(4);
        livekit::webrtc::native::yuv_helper::argb_to_i420(&red, 8, y, sy, u, su, v, sv, 2, 2);
        let data = super::frame_png(super::Frame {
            buffer,
            timestamp_us: 0,
        })
        .expect("encode preview");
        let png = base64::engine::general_purpose::STANDARD
            .decode(data.split(',').nth(1).expect("data URL"))
            .expect("base64");
        let image = image::load_from_memory(&png).expect("PNG").to_rgba8();
        let pixel = image.get_pixel(0, 0).0;
        assert!(pixel[0] > 240 && pixel[1] < 15 && pixel[2] < 15);
        assert_eq!(pixel[3], 255);
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn frame_png(frame: Frame) -> Result<String, String> {
    use base64::Engine;
    use image::ImageEncoder;
    use livekit::webrtc::video_frame::native::VideoFrameBufferExt;
    use livekit::webrtc::video_frame::{VideoBuffer, VideoFormatType};
    #[cfg(target_os = "windows")]
    let buffer = frame.buffer;
    #[cfg(target_os = "macos")]
    // SAFETY: the retained CVPixelBuffer is handed to LiveKit with its own reference.
    let buffer = unsafe {
        livekit::webrtc::video_frame::native::NativeBuffer::from_cv_pixel_buffer(
            frame.into_consumable_pixel_buffer(),
        )
    };
    let (width, height) = (buffer.width(), buffer.height());
    if width == 0 || height == 0 || width > 320 || height > 180 {
        return Err("Invalid preview size".into());
    }
    let mut pixels = vec![0; (width * height * 4) as usize];
    buffer.to_argb(
        VideoFormatType::ABGR,
        &mut pixels,
        width * 4,
        width as i32,
        height as i32,
    );
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(&pixels, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    ))
}

#[cfg(target_os = "windows")]
pub fn start(
    target: Target,
    settings: Settings,
    sink: FrameSink,
    fatal: tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<Capture, String> {
    Ok(Capture {
        _inner: windows::WinVideoCapture::start(target, settings, sink, fatal, true)?,
    })
}

/// Android's capture starts with a system consent dialog, so unlike the desktop
/// backends it cannot open on a blocking thread.
#[cfg(target_os = "android")]
pub async fn start(
    target: Target,
    settings: Settings,
    sink: FrameSink,
    fatal: tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<Capture, String> {
    Ok(Capture {
        _inner: android::AndroidVideoCapture::start(target, settings, sink, fatal).await?,
    })
}

#[cfg(target_os = "macos")]
pub fn start(
    target: Target,
    settings: Settings,
    sink: FrameSink,
    fatal: tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<Capture, String> {
    Ok(Capture {
        _inner: macos::MacVideoCapture::start(target, settings, sink, fatal, true)?,
    })
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[ignore = "needs Screen Recording permission and a display"]
    #[tokio::test(flavor = "multi_thread")]
    async fn frames_survive_the_encoder_handoff() {
        use livekit::webrtc::video_frame::native::NativeBuffer;
        use livekit::webrtc::video_frame::{VideoFrame, VideoRotation};
        use livekit::webrtc::video_source::VideoResolution;
        use livekit::webrtc::video_source::native::NativeVideoSource;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        let target = match super::sources() {
            Ok(v) => v.into_iter().next().expect("a display").target,
            Err(e) => {
                eprintln!("SKIP (no screen recording permission?): {e}");
                return;
            }
        };
        let source = NativeVideoSource::new(
            VideoResolution {
                width: 1280,
                height: 720,
            },
            true,
        );
        let count = Arc::new(AtomicUsize::new(0));
        let (fatal_tx, _fatal_rx) = tokio::sync::mpsc::unbounded_channel();
        let c = count.clone();
        let cap = super::start(
            target,
            super::Settings {
                width: 1280,
                height: 720,
                fps: 30,
                max_bitrate: 4_000_000,
                adaptive_quality: false,
                priority: super::Priority::Balanced,
                codec: super::Codec::H264,
                encoder: crate::sysvideo::Encoder::Auto,
                gpu_preprocessing: true,
            },
            Box::new(move |frame: super::Frame| {
                let buffer = unsafe {
                    NativeBuffer::from_cv_pixel_buffer(frame.into_consumable_pixel_buffer())
                };
                source.capture_frame(&VideoFrame {
                    rotation: VideoRotation::VideoRotation0,
                    timestamp_us: 0,
                    frame_metadata: None,
                    buffer,
                });
                c.fetch_add(1, Ordering::Relaxed);
            }),
            fatal_tx,
        )
        .expect("capture starts");

        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        drop(cap);
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        let n = count.load(Ordering::Relaxed);
        eprintln!("--- frames through the encoder handoff: {n} ---");
        assert!(n > 0, "no frames captured — the test proved nothing");
    }
}
