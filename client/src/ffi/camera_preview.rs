//! The camera setup dialog's preview (`CameraSetupDialog`): `syscamera`'s preview
//! worker, over the capture path a published camera uses, while the dialog asks.

use super::*;

/// The latest frame, at most 480×270 on Android.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CameraPreview {
    /// JPEG.
    pub image: Option<Vec<u8>>,
    /// The camera's own size, rotated as the picture is.
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub error: Option<String>,
}

#[cfg(not(any(target_os = "android", target_os = "windows")))]
const NO_PREVIEW: &str = "The camera preview is not available on this platform.";
#[cfg(any(target_os = "android", target_os = "windows"))]
const PREVIEW_STOPPED: &str = "Camera preview worker stopped";

#[uniffi::export]
impl Core {
    /// As the dialog's effect on its device and quality: the preview restarts with
    /// them, releasing the camera first. `height`/`fps` are `CameraQuality`'s.
    pub async fn start_camera_preview(
        &self,
        device: Option<String>,
        height: u32,
        fps: u32,
    ) -> Answer<()> {
        self.run(move |inner| async move { inner.start_camera_preview(device, height, fps) })
            .await
    }

    /// As the dialog closing: returns once the camera is released.
    pub async fn stop_camera_preview(&self) -> Answer<()> {
        self.run(|inner| async move {
            inner.stop_camera_preview().await;
            Ok(())
        })
        .await
    }

    /// None while no preview runs; all fields empty while the next one opens.
    pub async fn camera_preview(&self) -> Answer<Option<CameraPreview>> {
        self.run(|inner| async move { Ok(inner.camera_preview()) })
            .await
    }
}

#[cfg(any(target_os = "android", target_os = "windows"))]
pub(super) struct Preview {
    commands: mpsc::UnboundedSender<crate::syscamera::PreviewCommand>,
    frames: tokio::sync::watch::Receiver<crate::syscamera::preview::PreviewFrame>,
    revision: u64,
    heard: tokio::task::JoinHandle<()>,
}

#[cfg(any(target_os = "android", target_os = "windows"))]
impl Drop for Preview {
    fn drop(&mut self) {
        self.heard.abort();
    }
}

#[cfg(any(target_os = "android", target_os = "windows"))]
pub(super) type PreviewSlot = RefCell<Option<Preview>>;
#[cfg(not(any(target_os = "android", target_os = "windows")))]
pub(super) type PreviewSlot = RefCell<()>;

#[cfg(any(target_os = "android", target_os = "windows"))]
impl Inner {
    fn start_camera_preview(
        self: &Rc<Self>,
        device: Option<String>,
        height: u32,
        fps: u32,
    ) -> Answer<()> {
        let mut slot = self.camera_preview.borrow_mut();
        let preview = slot.get_or_insert_with(|| {
            let (commands, frames) = crate::syscamera::preview_controller();
            let listener = self.listener.clone();
            let mut changes = frames.clone();
            let heard = tokio::task::spawn_local(async move {
                while changes.changed().await.is_ok() {
                    tokio::time::sleep(QUIET).await;
                    changes.borrow_and_update();
                    listener.changed();
                }
            });
            Preview {
                commands,
                frames,
                revision: 0,
                heard,
            }
        });
        preview.revision += 1;
        preview
            .commands
            .send(crate::syscamera::PreviewCommand::Configure {
                revision: preview.revision,
                device: device.filter(|id| !id.is_empty()),
                quality: crate::camera_quality::CameraQuality {
                    height,
                    fps,
                    capture_width: None,
                },
            })
            .map_err(|_| CoreError::from(PREVIEW_STOPPED))?;
        drop(slot);
        self.listener.changed();
        Ok(())
    }

    async fn stop_camera_preview(&self) {
        let Some(preview) = self.camera_preview.borrow_mut().take() else {
            return;
        };
        let (done, stopped) = oneshot::channel();
        if preview
            .commands
            .send(crate::syscamera::PreviewCommand::Stop(done))
            .is_ok()
        {
            let _ = tokio::time::timeout(Duration::from_secs(5), stopped).await;
        }
        drop(preview);
        self.listener.changed();
    }

    fn camera_preview(&self) -> Option<CameraPreview> {
        let slot = self.camera_preview.borrow();
        let preview = slot.as_ref()?;
        let frame = preview.frames.borrow();
        if frame.revision != preview.revision {
            return Some(preview_of(None, None, None));
        }
        Some(preview_of(
            frame.image.as_deref(),
            frame.dimensions,
            frame.error.clone(),
        ))
    }
}

#[cfg(not(any(target_os = "android", target_os = "windows")))]
impl Inner {
    fn start_camera_preview(self: &Rc<Self>, _: Option<String>, _: u32, _: u32) -> Answer<()> {
        Err(NO_PREVIEW.into())
    }

    async fn stop_camera_preview(&self) {}

    fn camera_preview(&self) -> Option<CameraPreview> {
        None
    }
}

/// The worker's `data:` URL as bytes; one that does not decode is the frame's error.
#[cfg(any(target_os = "android", target_os = "windows", test))]
fn preview_of(
    image: Option<&str>,
    dimensions: Option<(u32, u32)>,
    error: Option<String>,
) -> CameraPreview {
    use base64::Engine;
    let decoded = image.map(|url| {
        url.strip_prefix("data:image/jpeg;base64,")
            .and_then(|b64| base64::engine::general_purpose::STANDARD.decode(b64).ok())
    });
    let (image, error) = match decoded {
        Some(None) => (
            None,
            error.or_else(|| Some("Invalid camera preview".into())),
        ),
        Some(bytes) => (bytes, error),
        None => (None, error),
    };
    CameraPreview {
        image,
        width: dimensions.map(|d| d.0),
        height: dimensions.map(|d| d.1),
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_its_jpeg_bytes_and_a_broken_one_its_error() {
        let read = preview_of(Some("data:image/jpeg;base64,/9j/"), Some((270, 480)), None);
        assert_eq!(read.image.as_deref(), Some(&[0xff, 0xd8, 0xff][..]));
        assert_eq!((read.width, read.height), (Some(270), Some(480)));
        let broken = preview_of(Some("data:image/png;base64,AA=="), None, None);
        assert!(broken.image.is_none() && broken.error.is_some());
        let failed = preview_of(None, None, Some("No available camera".into()));
        assert_eq!(failed.error.as_deref(), Some("No available camera"));
        assert_eq!(preview_of(None, None, None).image, None);
    }
}
