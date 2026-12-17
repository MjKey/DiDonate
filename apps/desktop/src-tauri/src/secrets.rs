//! Secret storage: Windows Credential Manager (DPAPI-protected) with a small
//! file fallback for non-Windows development environments.

pub const SECRET_DB_KEY: &str = "db_master_key";
pub const SECRET_SESSION: &str = "desktop_session";
pub const SECRET_DA_TOKEN: &str = "donationalerts_token";
pub const SECRET_WEBHOOK_SECRET: &str = "webhook_hmac_secret";
pub const SECRET_TWITCH_CHAT_TOKEN: &str = "twitch_chat_token";

fn target_name(name: &str) -> String {
    format!("DiDonate:{name}")
}

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;

    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    };

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn set_secret(name: &str, value: &str) -> Result<(), String> {
        let mut target = wide(&super::target_name(name));
        let mut user = wide("didonate");
        let mut blob = value.as_bytes().to_vec();
        let credential = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_mut_ptr(),
            Comment: std::ptr::null_mut(),
            LastWritten: FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            },
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: std::ptr::null_mut(),
            TargetAlias: std::ptr::null_mut(),
            UserName: user.as_mut_ptr(),
        };

        let ok = unsafe { CredWriteW(&credential, 0) };
        if ok == 0 {
            return Err("Не удалось сохранить секрет в Windows Credential Manager".to_owned());
        }
        Ok(())
    }

    pub fn get_secret(name: &str) -> Result<Option<String>, String> {
        let target = wide(&super::target_name(name));
        let mut credential_ptr: *mut CREDENTIALW = std::ptr::null_mut();
        let ok = unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential_ptr) };
        if ok == 0 || credential_ptr.is_null() {
            return Ok(None);
        }

        let bytes = unsafe {
            let credential = &*credential_ptr;
            let bytes = if credential.CredentialBlobSize == 0 {
                Vec::new()
            } else {
                std::slice::from_raw_parts(
                    credential.CredentialBlob,
                    credential.CredentialBlobSize as usize,
                )
                .to_vec()
            };
            CredFree(credential_ptr as *mut c_void);
            bytes
        };
        Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
    }

    pub fn delete_secret(name: &str) -> Result<(), String> {
        let target = wide(&super::target_name(name));
        unsafe {
            CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0);
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod platform {
    use std::fs;
    use std::path::PathBuf;

    fn secret_path(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join("didonate-secrets")
            .join(super::target_name(name))
    }

    pub fn set_secret(name: &str, value: &str) -> Result<(), String> {
        let path = secret_path(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        fs::write(path, value).map_err(|err| err.to_string())
    }

    pub fn get_secret(name: &str) -> Result<Option<String>, String> {
        match fs::read_to_string(secret_path(name)) {
            Ok(value) => Ok(Some(value)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err.to_string()),
        }
    }

    pub fn delete_secret(name: &str) -> Result<(), String> {
        let path = secret_path(name);
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.to_string()),
        }
    }
}

pub fn set_secret(name: &str, value: &str) -> Result<(), String> {
    platform::set_secret(name, value)
}

pub fn get_secret(name: &str) -> Result<Option<String>, String> {
    platform::get_secret(name)
}

pub fn delete_secret(name: &str) -> Result<(), String> {
    platform::delete_secret(name)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn credential_manager_roundtrip() {
        let name = format!("test_secret_{}", uuid::Uuid::new_v4());
        set_secret(&name, "value-123").unwrap();
        assert_eq!(get_secret(&name).unwrap().as_deref(), Some("value-123"));
        delete_secret(&name).unwrap();
        assert_eq!(get_secret(&name).unwrap(), None);
    }
}
