//! Todoist personal token in Windows Credential Manager (D4, FR-004).
//! The token is never written to config files, logs or the UI once saved.

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
    CRED_TYPE_GENERIC,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const TARGET_NAME: &str = "Blink.Todoist.Token";
const TARGET: PCWSTR = w!("Blink.Todoist.Token");
const TOKEN_PAGE: &str = "https://app.todoist.com/app/settings/integrations";

/// Saves the token in Windows Credential Manager (generic credential).
pub fn save_token(token: &str) -> bool {
    let token = token.trim();
    if token.is_empty() {
        return false;
    }
    unsafe {
        let mut target = crate::util::wide(TARGET_NAME);
        let mut user = crate::util::wide("Blink");
        let mut blob = token.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_mut_ptr()),
            UserName: PWSTR(user.as_mut_ptr()),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        let ok = CredWriteW(&cred, 0).is_ok();
        blob.fill(0);
        ok
    }
}

/// Reads the saved token. Public entry point for F3 sync.
pub fn load_token() -> Option<String> {
    unsafe {
        let mut raw: *mut CREDENTIALW = std::ptr::null_mut();
        CredReadW(TARGET, CRED_TYPE_GENERIC, None, &mut raw).ok()?;
        let cred = &*raw;
        let bytes = if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
            &[][..]
        } else {
            std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize)
        };
        let token = String::from_utf8_lossy(bytes).trim().to_string();
        CredFree(raw as *const _);
        (!token.is_empty()).then_some(token)
    }
}

pub fn has_token() -> bool {
    load_token().is_some()
}

pub fn delete_token() -> bool {
    unsafe { CredDeleteW(TARGET, CRED_TYPE_GENERIC, None).is_ok() || !has_token() }
}

/// Opens the Todoist integrations page where the personal token is shown.
pub fn open_token_page() {
    let url = crate::util::wide(TOKEN_PAGE);
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(url.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}
