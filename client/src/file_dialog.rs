use std::path::{Path, PathBuf};

pub const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "avif", "bmp"];
/// For pictures stored as picked (stickers, event covers): what the server keeps and this
/// client can read. No BMP, which the store refuses, nor AVIF, which `image` here cannot open.
pub const STORED_IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp"];

pub struct PickedFile {
    path: PathBuf,
}

impl std::ops::Deref for PickedFile {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

pub async fn pick_file(filters: &[(&str, &[&str])]) -> Result<Option<PickedFile>, String> {
    {
        let mut dialog = rfd::AsyncFileDialog::new();
        for (name, extensions) in filters {
            dialog = dialog.add_filter(*name, &either_case(extensions));
        }
        Ok(dialog.pick_file().await.map(|file| PickedFile {
            path: file.path().to_owned(),
        }))
    }
}

/// Several at once, in the order the dialog gives them; none when it is closed.
pub async fn pick_files(filters: &[(&str, &[&str])]) -> Result<Vec<PickedFile>, String> {
    let mut dialog = rfd::AsyncFileDialog::new();
    for (name, extensions) in filters {
        dialog = dialog.add_filter(*name, &either_case(extensions));
    }
    Ok(dialog
        .pick_files()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|file| PickedFile {
            path: file.path().to_owned(),
        })
        .collect())
}

/// GTK matches a filter's patterns case-sensitively, so `PHOTO.JPG` would be greyed
/// out on Linux; macOS and Windows ignore case already.
fn either_case(extensions: &[&str]) -> Vec<String> {
    let mut all: Vec<String> = extensions.iter().map(|e| e.to_string()).collect();
    if cfg!(target_os = "linux") {
        all.extend(extensions.iter().map(|e| e.to_ascii_uppercase()));
    }
    all
}

pub async fn save_file(name: &str) -> Result<Option<PathBuf>, String> {
    {
        Ok(rfd::AsyncFileDialog::new()
            .set_file_name(name)
            .save_file()
            .await
            .map(|file| file.path().to_owned()))
    }
}

pub async fn pick_folder(start: &Path) -> Result<Option<PathBuf>, String> {
    {
        let mut dialog = rfd::AsyncFileDialog::new();
        if start.is_dir() {
            dialog = dialog.set_directory(start);
        }
        Ok(dialog
            .pick_folder()
            .await
            .map(|folder| folder.path().to_owned()))
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn linux_filters_offer_both_cases() {
        assert_eq!(
            super::either_case(&["jpg", "png"]),
            ["jpg", "png", "JPG", "PNG"]
        );
    }
}
