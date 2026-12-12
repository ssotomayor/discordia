use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraQuality {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture_width: Option<u32>,
    pub height: u32,
    pub fps: u32,
}

impl Default for CameraQuality {
    fn default() -> Self {
        Self {
            capture_width: None,
            height: 720,
            fps: 30,
        }
    }
}

impl CameraQuality {
    pub fn normalized(self) -> Self {
        if let Some(width) = self.capture_width
            && (160..=1920).contains(&width)
            && (120..=1080).contains(&self.height)
            && (1..=60).contains(&self.fps)
        {
            return self;
        }
        Self {
            capture_width: None,
            height: match self.height {
                480 | 720 | 1080 => self.height,
                _ => 720,
            },
            fps: match self.fps {
                15 | 30 | 60 => self.fps,
                _ => 30,
            },
        }
    }

    pub fn width(self) -> u32 {
        let mode = self.normalized();
        if let Some(width) = mode.capture_width {
            return width;
        }
        match mode.height {
            480 => 854,
            1080 => 1920,
            _ => 1280,
        }
    }

    pub fn bitrate(self) -> u32 {
        let quality = self.normalized();
        if let Some(width) = quality.capture_width {
            return (u64::from(width)
                * u64::from(quality.height)
                * u64::from(quality.fps)
                * 3_000_000
                / (1920 * 1080 * 30))
                .clamp(160_000, 6_000_000) as u32;
        }
        let baseline = match quality.height {
            480 => 600_000,
            1080 => 3_000_000,
            _ => 1_200_000,
        };
        baseline * quality.fps / 30
    }
}

#[cfg(any(feature = "ui", test))]
pub(crate) fn modes(raw: impl IntoIterator<Item = (u32, u32, u32)>) -> Vec<CameraQuality> {
    let mut modes: Vec<_> = raw
        .into_iter()
        .map(|(width, height, fps)| CameraQuality {
            capture_width: Some(width),
            height,
            fps,
        })
        .filter(|mode| mode.normalized() == *mode)
        .collect();
    modes.sort_unstable_by_key(|q| (q.height, q.width(), q.fps));
    modes.dedup();
    if modes.is_empty() {
        for height in [480, 720, 1080] {
            for fps in [15, 30, 60] {
                modes.push(CameraQuality {
                    capture_width: None,
                    height,
                    fps,
                });
            }
        }
    }
    modes
}

#[cfg(any(feature = "ui", test))]
pub(crate) fn closest(choices: &[CameraQuality], wanted: CameraQuality) -> CameraQuality {
    choices
        .iter()
        .copied()
        .min_by_key(|q| {
            (
                q.height.abs_diff(wanted.height),
                q.width().abs_diff(wanted.width()),
                q.fps.abs_diff(wanted.fps),
            )
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_keep_real_pairs_and_reconcile_saved_preferences() {
        let camera = super::modes([
            (1920, 1080, 30),
            (1280, 720, 60),
            (1920, 1080, 30),
            (0, 0, 0),
            (3840, 2160, 60),
        ]);
        assert_eq!(camera.len(), 2);
        let saved = CameraQuality {
            height: 1080,
            fps: 60,
            capture_width: None,
        };
        assert_eq!(super::closest(&camera, saved).fps, 30);
        let other = super::modes([(640, 480, 25)]);
        assert_eq!(super::closest(&other, saved).width(), 640);
        assert_eq!(super::modes([]).len(), 9);
        assert_eq!(super::closest(&super::modes([]), saved), saved);
    }

    #[test]
    fn saved_invalid_values_cannot_request_unbounded_capture() {
        let quality = CameraQuality {
            capture_width: None,
            height: u32::MAX,
            fps: u32::MAX,
        }
        .normalized();
        assert_eq!(quality, CameraQuality::default());
        assert_eq!(quality.bitrate(), 1_200_000);
    }

    #[test]
    fn automatic_budget_tracks_resolution_and_frame_rate() {
        assert_eq!(
            CameraQuality {
                capture_width: None,
                height: 480,
                fps: 15
            }
            .bitrate(),
            300_000
        );
        assert_eq!(
            CameraQuality {
                capture_width: None,
                height: 1080,
                fps: 60
            }
            .bitrate(),
            6_000_000
        );
        assert_eq!(
            serde_json::from_str::<CameraQuality>("{}").unwrap(),
            CameraQuality::default()
        );
    }
}
