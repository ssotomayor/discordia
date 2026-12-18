//! Google sign-in for one thing: the Drive folder only this app can see.
//! The token serves the one sign-in it was asked for and is dropped; nothing about the account is kept.

mod loopback;

pub use crate::drive::Session;
use crate::drive::random_token;

const SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata";

/// Android asks Play services, which knows the app by its signing certificate;
/// desktop needs the OAuth client compiled in.
pub fn available() -> bool {
    loopback::configured()
}

/// `done_page` is what the browser tab shows afterwards on desktop.
pub async fn sign_in(done_page: String) -> Result<Session, String> {
    let http = crate::drive::client()?;
    let token = loopback::token(&http, done_page).await?;
    Ok(Session::new(token, http))
}
