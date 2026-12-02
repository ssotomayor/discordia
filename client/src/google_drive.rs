//! Google sign-in for one thing: the Drive folder only this app can see.
//! The token is used for one action and dropped; nothing about the account is kept.

#[cfg(not(target_os = "android"))]
mod loopback;

pub use crate::drive::Session;
#[cfg(not(target_os = "android"))]
use crate::drive::random_token;

#[cfg(not(target_os = "android"))]
const SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata";

/// Android asks Play services, which knows the app by its signing certificate;
/// desktop needs the OAuth client compiled in.
pub fn available() -> bool {
    #[cfg(target_os = "android")]
    return true;
    #[cfg(not(target_os = "android"))]
    loopback::configured()
}

/// `done_page` is what the browser tab shows afterwards on desktop.
pub async fn sign_in(done_page: String) -> Result<Session, String> {
    let http = crate::drive::client()?;
    #[cfg(target_os = "android")]
    let token = {
        let _ = done_page;
        crate::android::drive_access_token().await?
    };
    #[cfg(not(target_os = "android"))]
    let token = loopback::token(&http, done_page).await?;
    Ok(Session::new(token, http))
}
