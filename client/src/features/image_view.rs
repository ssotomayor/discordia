use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Original {
    Community(String),
    Dm {
        owner: String,
        descriptor: Box<crate::nostr::dm_image::Descriptor>,
    },
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Load {
    Loading,
    Failed,
    Ready,
}
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct ImageView {
    pub id: Uuid,
    pub data: Arc<String>,
    pub original: Option<Arc<String>>,
    pub target: Option<Original>,
    pub status: Load,
    pub attempt: Uuid,
}
impl ImageView {
    pub fn new(data: Arc<String>, target: Option<Original>) -> Self {
        let status = if target.is_some() {
            Load::Loading
        } else {
            Load::Ready
        };
        Self {
            id: Uuid::new_v4(),
            data,
            original: None,
            target,
            status,
            attempt: Uuid::new_v4(),
        }
    }
    pub(super) fn loaded(&mut self, attempt: Uuid, data: Result<Arc<String>, ()>) {
        if self.attempt != attempt || self.status != Load::Loading {
            return;
        }
        match data {
            Ok(data) if !data.is_empty() => {
                if data == self.data {
                    self.status = Load::Ready;
                } else {
                    self.original = Some(data);
                }
            }
            _ => self.status = Load::Failed,
        }
    }
    pub(super) fn finish(&mut self, attempt: Uuid, success: bool) {
        if self.attempt != attempt || self.status != Load::Loading {
            return;
        }
        if success && let Some(data) = self.original.take() {
            self.data = data;
            self.status = Load::Ready;
        } else if !success {
            self.original = None;
            self.status = Load::Failed;
        }
    }
    pub(crate) fn retry(&mut self) {
        self.original = None;
        self.attempt = Uuid::new_v4();
        self.status = Load::Loading;
    }
}
impl From<String> for ImageView {
    fn from(data: String) -> Self {
        Self::new(Arc::new(data), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn view() -> ImageView {
        ImageView::new(
            Arc::new("preview".into()),
            Some(Original::Community("media:photo".into())),
        )
    }
    #[test]
    fn preview_remains_until_decode_and_session_survives_upgrade() {
        let mut view = view();
        let id = view.id;
        let token = view.attempt;
        view.loaded(token, Ok(Arc::new("original".into())));
        assert_eq!(view.data.as_str(), "preview");
        assert!(view.status == Load::Loading);
        view.finish(token, true);
        assert_eq!(view.id, id);
        assert_eq!(view.data.as_str(), "original");
        assert!(view.status == Load::Ready);
        view.finish(token, false);
        assert!(view.status == Load::Ready);
    }
    #[test]
    fn retry_rejects_stale_network_and_decode_results() {
        let mut view = view();
        let old = view.attempt;
        view.loaded(old, Err(()));
        assert!(view.status == Load::Failed);
        assert_eq!(view.data.as_str(), "preview");
        view.retry();
        view.loaded(old, Ok(Arc::new("stale".into())));
        view.finish(old, true);
        assert!(view.original.is_none());
        assert_eq!(view.data.as_str(), "preview");
        assert!(view.status == Load::Loading);
        view.loaded(view.attempt, Ok(Arc::new("fresh".into())));
        view.finish(view.attempt, false);
        assert!(view.original.is_none());
        assert!(view.status == Load::Failed);
        assert_eq!(view.data.as_str(), "preview");
    }
    #[test]
    fn already_original_source_needs_no_browser_upgrade() {
        let mut view = view();
        view.loaded(view.attempt, Ok(view.data.clone()));
        assert!(view.status == Load::Ready);
        assert!(view.original.is_none());
        let ready: ImageView = "original".to_string().into();
        assert!(ready.status == Load::Ready);
        assert!(ready.target.is_none());
    }

    #[test]
    fn retry_clears_negative_cache_and_ignores_a_replaced_viewer() {
        let mut state = crate::state::AppState::empty();
        let name = format!("{}.jpg", "d".repeat(64));
        let view = ImageView::new(
            Arc::new("preview".into()),
            Some(Original::Community(format!("media:{name}"))),
        );
        let id = view.id;
        let old = view.attempt;
        state.emoji_images.insert(name.clone(), String::new());
        state
            .emoji_requested
            .insert(name.clone(), std::time::Instant::now());
        state.image_viewer = Some(view);
        state.retry_image_viewer(Uuid::new_v4());
        assert_eq!(state.image_viewer.as_ref().unwrap().attempt, old);
        state.retry_image_viewer(id);
        assert_ne!(state.image_viewer.as_ref().unwrap().attempt, old);
        assert!(!state.emoji_images.contains_key(&name));
        assert!(!state.emoji_requested.contains_key(&name));
        state.image_viewer = None;
        state.retry_image_viewer(id);
        assert!(state.image_viewer.is_none());
    }
}
