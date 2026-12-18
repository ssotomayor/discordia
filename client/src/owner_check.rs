//! Asks the operating system to confirm that whoever is at the keyboard owns
//! this computer: Touch ID or the login password on macOS, Windows Hello on Windows.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    #[cfg_attr(
        not(any(target_os = "macos", target_os = "windows")),
        expect(dead_code, reason = "only macOS and Windows have a check to pass")
    )]
    Confirmed,
    Refused,
    /// The system has no check to offer (Linux, or Windows without Hello).
    Unavailable,
}

#[cfg(target_os = "macos")]
pub(crate) async fn confirm(reason: &str) -> Owner {
    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_foundation::{NSError, NSString};
    use objc2_local_authentication::{LAContext, LAPolicy};

    let policy = LAPolicy::DeviceOwnerAuthentication;
    // SAFETY: a fresh context, used only here and kept alive until it replies.
    let context = unsafe { LAContext::new() };
    if unsafe { context.canEvaluatePolicy_error(policy) }.is_err() {
        return Owner::Unavailable;
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    let tx = std::sync::Mutex::new(Some(tx));
    let reply = RcBlock::new(move |ok: Bool, _: *mut NSError| {
        if let Some(tx) = tx.lock().ok().and_then(|mut tx| tx.take()) {
            let _ = tx.send(ok.as_bool());
        }
    });
    // SAFETY: the reply block is 'static and copied by the framework.
    unsafe {
        context.evaluatePolicy_localizedReason_reply(policy, &NSString::from_str(reason), &reply)
    };
    let confirmed = rx.await.unwrap_or(false);
    drop(context);
    if confirmed {
        Owner::Confirmed
    } else {
        Owner::Refused
    }
}

#[cfg(target_os = "windows")]
pub(crate) async fn confirm(reason: &str) -> Owner {
    use crate::platform::tao::platform::windows::WindowExtWindows;
    use windows::Security::Credentials::UI::{
        UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
    };
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
    use windows::core::HSTRING;
    use windows_future::IAsyncOperation;

    match UserConsentVerifier::CheckAvailabilityAsync() {
        Ok(check) => match check.await {
            Ok(UserConsentVerifierAvailability::Available) => {}
            _ => return Owner::Unavailable,
        },
        Err(_) => return Owner::Unavailable,
    }
    let hwnd = HWND(crate::platform::window().window.hwnd() as *mut _);
    // Through the interop, not RequestVerificationAsync: a desktop app's prompt
    // otherwise opens behind the window that asked for it.
    let request = windows::core::factory::<UserConsentVerifier, IUserConsentVerifierInterop>()
        .and_then(|interop| unsafe {
            interop.RequestVerificationForWindowAsync::<IAsyncOperation<UserConsentVerificationResult>>(
                hwnd,
                &HSTRING::from(reason),
            )
        });
    match request {
        Ok(request) => match request.await {
            Ok(UserConsentVerificationResult::Verified) => Owner::Confirmed,
            _ => Owner::Refused,
        },
        Err(error) => {
            tracing::warn!(%error, "Windows Hello would not start");
            Owner::Unavailable
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) async fn confirm(_reason: &str) -> Owner {
    Owner::Unavailable
}
