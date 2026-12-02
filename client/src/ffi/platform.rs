//! What the core asks of the platform (`Platform`), and on Android the
//! `crate::android` seam answered through it.

use super::CoreError;

/// What the core asks of the platform; the Kotlin `Platform` grows into this.
/// Never called on Android's main thread. Every Kotlin → Rust event export the
/// implementation reaches while answering must return without waiting on the core.
#[uniffi::export(with_foreign)]
#[async_trait::async_trait]
#[allow(clippy::double_must_use)]
pub trait Platform: Send + Sync {
    fn config_dir(&self) -> String;
    fn cache_dir(&self) -> String;
    fn system_language(&self) -> String;
    /// Android's vault passphrase as ASCII lowercase hex, `android.rs`'s exactly.
    /// The front end owns `vault.backend` and makes the Keystore key only while
    /// nothing is stored (trap 23); elsewhere the core never asks.
    fn vault_passphrase(&self) -> Result<Vec<u8>, CoreError>;

    fn permission_granted(&self, permission: AppPermission) -> Result<bool, CoreError>;
    /// Asks on use; false when the person refused.
    async fn request_permission(&self, permission: AppPermission) -> Result<bool, CoreError>;
    /// True once Android runs the call service in the foreground for `media`.
    async fn start_call_service(&self, media: CallMedia, slot: i64) -> Result<bool, CoreError>;
    /// Ignored unless `slot` is the one that started `media`.
    fn stop_call_service(&self, media: CallMedia, slot: i64) -> Result<(), CoreError>;
    fn update_call_notification(&self, notice: Option<CallNotice>) -> Result<(), CoreError>;

    fn set_notification_account(
        &self,
        account: String,
        labels: NotificationLabels,
    ) -> Result<(), CoreError>;
    fn clear_notification_account(&self, account: String) -> Result<(), CoreError>;
    fn show_dm_notification(&self, alert: DmAlert) -> Result<(), CoreError>;
    fn dismiss_dm_notification(&self, peer: String) -> Result<(), CoreError>;
    fn dismiss_read_dm_notification(
        &self,
        account: String,
        peer: String,
        at: i64,
    ) -> Result<(), CoreError>;
    /// Reports the stored token through `on_push_platform` before returning.
    fn request_push_token(&self) -> Result<(), CoreError>;
    fn push_available(&self) -> Result<bool, CoreError>;

    /// `None` in a build the updater leaves alone: debug, or another package.
    fn installed_version(&self) -> Result<Option<i64>, CoreError>;
    /// True installed, false cancelled.
    async fn install_update(&self, path: String, version: i64) -> Result<bool, CoreError>;
    fn cancel_update(&self) -> Result<(), CoreError>;

    /// Front-facing first, so the default camera is the one a person sees themselves in.
    fn camera_devices(&self) -> Result<Vec<super::video::CameraDevice>, CoreError>;
    /// The call service holds the camera, then the capturer feeds `slot`'s sink
    /// (`ffi/capture.rs`); false when either could not start.
    async fn start_camera_capture(
        &self,
        slot: u32,
        device: Option<String>,
        width: u32,
        height: u32,
        fps: u32,
    ) -> Result<bool, CoreError>;
    /// Returns before the capturer has stopped: a dropped publication must not wait.
    fn stop_camera_capture(&self, slot: u32) -> Result<(), CoreError>;
    async fn stop_camera_capture_wait(&self, slot: u32) -> Result<(), CoreError>;
    fn display_size(&self) -> Result<ScreenSize, CoreError>;
    /// MediaProjection's consent; true at once while an earlier grant is unused.
    async fn request_screen_capture(&self) -> Result<bool, CoreError>;
    /// Consent (the held grant, else asked), the call service for the projection,
    /// then the capturer into `slot`'s sink; false when refused or it failed.
    async fn start_screen_share(
        &self,
        slot: u32,
        width: u32,
        height: u32,
        fps: u32,
    ) -> Result<bool, CoreError>;
    /// On Android's main thread, which may be waiting on the core: so never a blocking call.
    async fn resize_screen_share(
        &self,
        slot: u32,
        width: u32,
        height: u32,
        fps: u32,
    ) -> Result<bool, CoreError>;
    fn stop_screen_share(&self, slot: u32) -> Result<(), CoreError>;
    /// The thermal status (0 to 6), plus 8 while memory is low.
    fn screen_capture_pressure(&self) -> Result<u8, CoreError>;
    /// Android 10 and later can record other apps' playback from a projection.
    fn playback_capture_supported(&self) -> Result<bool, CoreError>;
    /// The running share's projection, this app left out; samples come back
    /// through `ffi/capture.rs` 480 at a time. False without a share.
    async fn start_playback_audio(&self, slot: u32) -> Result<bool, CoreError>;
    async fn playback_audio_active(&self, slot: u32) -> Result<bool, CoreError>;
    fn stop_playback_audio(&self, slot: u32) -> Result<(), CoreError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ScreenSize {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AppPermission {
    Microphone,
    Camera,
    Notifications,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CallMedia {
    Microphone,
    Camera,
    MediaProjection,
}

/// `call_notifications::Notice`; labels arrive translated.
#[derive(Debug, Clone, PartialEq, serde::Deserialize, uniffi::Record)]
pub struct CallNotice {
    pub token: Option<String>,
    pub muted: bool,
    pub deafened: bool,
    pub channel: String,
    pub voice: String,
    pub camera: String,
    pub screen: String,
    pub mute: String,
    pub sound: String,
    pub hangup: String,
    pub muted_status: String,
    pub deafened_status: String,
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize, uniffi::Record)]
pub struct NotificationLabels {
    pub dm: String,
    pub mention: String,
    pub ping: String,
    pub reply: String,
    pub read: String,
}

/// `dm_alerts::Notice`, and a push's DM alert: `at` is the sender's clock in
/// seconds on both paths, so the two dedup.
#[derive(Debug, Clone, PartialEq, serde::Deserialize, uniffi::Record)]
pub struct DmAlert {
    pub account: String,
    pub peer: String,
    pub sender: String,
    pub message: String,
    #[serde(rename = "public")]
    pub public_text: String,
    pub silent: bool,
    pub at: i64,
    pub id: String,
}

/// `vault_passphrase`'s answer, held to the shape `android.rs` produced.
pub(super) fn passphrase_from(
    platform: &dyn Platform,
) -> Result<zeroize::Zeroizing<String>, String> {
    hex_passphrase(zeroize::Zeroizing::new(
        platform.vault_passphrase().map_err(|e| e.to_string())?,
    ))
}

pub(super) fn hex_passphrase(
    bytes: zeroize::Zeroizing<Vec<u8>>,
) -> Result<zeroize::Zeroizing<String>, String> {
    let hex = bytes.len() == 64
        && bytes
            .iter()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b));
    if !hex {
        return Err("The identity vault returned an invalid passphrase.".into());
    }
    Ok(zeroize::Zeroizing::new(
        String::from_utf8_lossy(&bytes).into_owned(),
    ))
}

/// A command `crate::android::notification_command` names, as the Dioxus APK's
/// Kotlin reads it: the same method names and payloads.
#[cfg(any(target_os = "android", test))]
pub(super) fn notification_command(
    platform: &dyn Platform,
    method: &str,
    payload: String,
) -> Result<(), CoreError> {
    fn parse<T: serde::de::DeserializeOwned>(payload: &str) -> Result<T, CoreError> {
        serde_json::from_str(payload).map_err(|e| CoreError::from(e.to_string()))
    }
    #[derive(serde::Deserialize)]
    struct Read {
        account: String,
        peer: String,
        at: i64,
    }
    match method {
        "showDmNotification" => platform.show_dm_notification(parse(&payload)?),
        "dismissDmNotification" => platform.dismiss_dm_notification(payload),
        "dismissReadDmNotification" => {
            let read: Read = parse(&payload)?;
            platform.dismiss_read_dm_notification(read.account, read.peer, read.at)
        }
        "clearDmNotificationAccount" => platform.clear_notification_account(payload),
        "updateCallNotification" => platform.update_call_notification(parse(&payload)?),
        other => Err(format!("unknown notification command {other}").into()),
    }
}

#[cfg(any(target_os = "android", test))]
pub(super) fn set_notification_account(
    platform: &dyn Platform,
    account: String,
    labels: &str,
) -> Result<(), CoreError> {
    let labels = serde_json::from_str(labels).map_err(|e| CoreError::from(e.to_string()))?;
    platform.set_notification_account(account, labels)
}

#[cfg(target_os = "android")]
pub(super) struct Host(pub(super) std::sync::Arc<dyn Platform>);

#[cfg(target_os = "android")]
impl crate::android::Host for Host {
    fn vault_passphrase(&self) -> Result<zeroize::Zeroizing<String>, String> {
        passphrase_from(&*self.0)
    }

    fn system_language(&self) -> String {
        self.0.system_language()
    }

    fn microphone_granted(&self) -> Result<bool, String> {
        self.0
            .permission_granted(AppPermission::Microphone)
            .map_err(|e| e.to_string())
    }

    fn request_microphone(&self) -> crate::android::Later<bool> {
        let platform = self.0.clone();
        Box::pin(async move {
            platform
                .request_permission(AppPermission::Microphone)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn camera_granted(&self) -> Result<bool, String> {
        self.0
            .permission_granted(AppPermission::Camera)
            .map_err(|e| e.to_string())
    }

    fn request_camera(&self) -> crate::android::Later<bool> {
        let platform = self.0.clone();
        Box::pin(async move {
            platform
                .request_permission(AppPermission::Camera)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn start_call_service(&self, slot: u32) -> crate::android::Later<bool> {
        let platform = self.0.clone();
        Box::pin(async move {
            platform
                .start_call_service(CallMedia::Microphone, i64::from(slot))
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn stop_call_service(&self, slot: u32) -> Result<(), String> {
        self.0
            .stop_call_service(CallMedia::Microphone, i64::from(slot))
            .map_err(|e| e.to_string())
    }

    fn notification_command(&self, method: &str, payload: String) -> Result<(), String> {
        notification_command(&*self.0, method, payload).map_err(|e| e.to_string())
    }

    fn set_notification_account(&self, account: String, labels: String) -> Result<(), String> {
        set_notification_account(&*self.0, account, &labels).map_err(|e| e.to_string())
    }

    fn request_push_token(&self) -> Result<(), String> {
        self.0.request_push_token().map_err(|e| e.to_string())
    }

    fn push_available(&self) -> Result<bool, String> {
        self.0.push_available().map_err(|e| e.to_string())
    }

    fn installed_version(&self) -> Result<Option<u64>, String> {
        self.0
            .installed_version()
            .map(|version| version.filter(|v| *v > 0).map(|v| v as u64))
            .map_err(|e| e.to_string())
    }

    fn install_update(&self, path: String, version: u64) -> crate::android::Later<bool> {
        let platform = self.0.clone();
        Box::pin(async move {
            let version = i64::try_from(version).map_err(|e| e.to_string())?;
            platform
                .install_update(path, version)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn cancel_update(&self) -> Result<(), String> {
        self.0.cancel_update().map_err(|e| e.to_string())
    }

    fn camera_devices(&self) -> Result<Vec<crate::state::CameraDevice>, String> {
        let devices = self.0.camera_devices().map_err(|e| e.to_string())?;
        Ok(devices
            .into_iter()
            .map(|d| crate::state::CameraDevice {
                id: d.id,
                label: d.label,
            })
            .collect())
    }

    fn start_camera_capture(
        &self,
        slot: u32,
        device: Option<String>,
        width: u32,
        height: u32,
        fps: u32,
    ) -> crate::android::Later<bool> {
        let platform = self.0.clone();
        Box::pin(async move {
            platform
                .start_camera_capture(slot, device, width, height, fps)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn stop_camera_capture(&self, slot: u32) -> Result<(), String> {
        self.0.stop_camera_capture(slot).map_err(|e| e.to_string())
    }

    fn stop_camera_capture_wait(&self, slot: u32) -> crate::android::Later<()> {
        let platform = self.0.clone();
        Box::pin(async move {
            platform
                .stop_camera_capture_wait(slot)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn display_size(&self) -> Result<(u32, u32), String> {
        let size = self.0.display_size().map_err(|e| e.to_string())?;
        Ok((size.width, size.height))
    }

    fn request_screen_capture(&self) -> crate::android::Later<bool> {
        let platform = self.0.clone();
        Box::pin(async move {
            platform
                .request_screen_capture()
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn start_screen_share(
        &self,
        slot: u32,
        width: u32,
        height: u32,
        fps: u32,
    ) -> crate::android::Later<bool> {
        let platform = self.0.clone();
        Box::pin(async move {
            platform
                .start_screen_share(slot, width, height, fps)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn resize_screen_share(
        &self,
        slot: u32,
        width: u32,
        height: u32,
        fps: u32,
    ) -> crate::android::Later<bool> {
        let platform = self.0.clone();
        Box::pin(async move {
            platform
                .resize_screen_share(slot, width, height, fps)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn stop_screen_share(&self, slot: u32) -> Result<(), String> {
        self.0.stop_screen_share(slot).map_err(|e| e.to_string())
    }

    fn screen_capture_pressure(&self) -> Result<u8, String> {
        self.0.screen_capture_pressure().map_err(|e| e.to_string())
    }

    fn playback_capture_supported(&self) -> Result<bool, String> {
        self.0
            .playback_capture_supported()
            .map_err(|e| e.to_string())
    }

    fn start_playback_audio(&self, slot: u32) -> crate::android::Later<bool> {
        let platform = self.0.clone();
        Box::pin(async move {
            platform
                .start_playback_audio(slot)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn playback_audio_active(&self, slot: u32) -> crate::android::Later<bool> {
        let platform = self.0.clone();
        Box::pin(async move {
            platform
                .playback_audio_active(slot)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn stop_playback_audio(&self, slot: u32) -> Result<(), String> {
        self.0.stop_playback_audio(slot).map_err(|e| e.to_string())
    }
}

/// What the Dioxus build's `run` registers, for the native app: DM notifications
/// show through the platform, and there is no webview (trap 43).
#[cfg(target_os = "android")]
pub(super) fn register_ports() {
    crate::ports::register(crate::ports::Ports {
        webview_js: |_| {},
        activity: |_| {},
        stop_webview_media: || Box::pin(async { Ok(()) }),
        dm_notification: crate::dm_notifications::show,
    });
}
