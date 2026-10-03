use aes_gcm::{
    aead::{rand_core::RngCore, Aead, KeyInit, OsRng},
    Aes256Gcm, Nonce,
};
#[cfg(target_os = "linux")]
use argon2::{Algorithm, Argon2, Params, Version};
#[cfg(target_os = "linux")]
use base64::{engine::general_purpose::STANDARD, Engine};
#[cfg(target_os = "linux")]
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

pub struct Crypto {
    key: [u8; 32],
}

impl Crypto {
    #[cfg(test)]
    pub fn from_key(key: [u8; 32]) -> Self {
        Self { key }
    }

    #[cfg(windows)]
    pub fn load_or_create(root: &Path) -> Result<Self, String> {
        let path = root.join("archive.key.dpapi");
        if path.exists() {
            let wrapped = fs::read(&path).map_err(|e| e.to_string())?;
            let raw = platform_unprotect(&wrapped)?;
            let key: [u8; 32] = raw.try_into().map_err(|_| "Invalid archive key length")?;
            Ok(Self { key })
        } else {
            let mut key = [0u8; 32];
            OsRng.fill_bytes(&mut key);
            let wrapped = platform_protect(&key)?;
            let temp = root.join("archive.key.dpapi.tmp");
            fs::write(&temp, wrapped).map_err(|e| e.to_string())?;
            fs::rename(temp, path).map_err(|e| e.to_string())?;
            Ok(Self { key })
        }
    }

    #[cfg(target_os = "linux")]
    pub fn unlock_linux(
        root: &Path,
        passphrase: &str,
        confirmation: Option<&str>,
    ) -> Result<Self, String> {
        let path = root.join("archive.key.argon2");
        if path.exists() {
            let marker: LinuxKeyMarker =
                serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
                    .map_err(|_| "Invalid Linux archive key marker")?;
            if marker.schema_version != 1 {
                return Err("Unsupported Linux archive key version".into());
            }
            let salt = STANDARD
                .decode(marker.salt)
                .map_err(|_| "Invalid Linux archive salt")?;
            if salt.len() != 16 {
                return Err("Invalid Linux archive salt length".into());
            }
            let crypto = Self::derive_linux(passphrase, &salt)?;
            let check = STANDARD
                .decode(marker.check)
                .map_err(|_| "Invalid Linux archive key marker")?;
            if crypto.open(&check, b"archive.key.argon2")? != b"ritual-archive-key-v1" {
                return Err("Invalid Linux archive key marker".into());
            }
            Ok(crypto)
        } else {
            if passphrase.chars().count() < 12 {
                return Err("Use an archive passphrase of at least 12 characters".into());
            }
            if confirmation != Some(passphrase) {
                return Err("Archive passphrases do not match".into());
            }
            let mut salt = [0u8; 16];
            OsRng.fill_bytes(&mut salt);
            let crypto = Self::derive_linux(passphrase, &salt)?;
            let marker = LinuxKeyMarker {
                schema_version: 1,
                salt: STANDARD.encode(salt),
                check: STANDARD
                    .encode(crypto.seal(b"ritual-archive-key-v1", b"archive.key.argon2")?),
            };
            let temp = root.join("archive.key.argon2.tmp");
            fs::write(
                &temp,
                serde_json::to_vec(&marker).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            fs::rename(temp, path).map_err(|e| e.to_string())?;
            Ok(crypto)
        }
    }

    #[cfg(target_os = "linux")]
    fn derive_linux(passphrase: &str, salt: &[u8]) -> Result<Self, String> {
        let params = Params::new(64 * 1024, 3, 1, Some(32)).map_err(|e| e.to_string())?;
        let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut key = [0u8; 32];
        argon
            .hash_password_into(passphrase.as_bytes(), salt, &mut key)
            .map_err(|e| e.to_string())?;
        Ok(Self { key })
    }

    pub fn seal(&self, plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>, String> {
        let cipher = Aes256Gcm::new_from_slice(&self.key).map_err(|e| e.to_string())?;
        let mut nonce = [0u8; 12];
        OsRng.fill_bytes(&mut nonce);
        let ciphertext = cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                aes_gcm::aead::Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| "Encryption failed")?;
        let mut result = b"RITUAL01".to_vec();
        result.extend_from_slice(&nonce);
        result.extend(ciphertext);
        Ok(result)
    }

    pub fn open(&self, encrypted: &[u8], aad: &[u8]) -> Result<Vec<u8>, String> {
        if encrypted.len() < 36 || &encrypted[..8] != b"RITUAL01" {
            return Err("Invalid encrypted file".into());
        }
        let cipher = Aes256Gcm::new_from_slice(&self.key).map_err(|e| e.to_string())?;
        cipher
            .decrypt(
                Nonce::from_slice(&encrypted[8..20]),
                aes_gcm::aead::Payload {
                    msg: &encrypted[20..],
                    aad,
                },
            )
            .map_err(|_| "Authentication failed".into())
    }
}

#[cfg(target_os = "linux")]
#[derive(Serialize, Deserialize)]
struct LinuxKeyMarker {
    schema_version: u32,
    salt: String,
    check: String,
}

#[cfg(windows)]
mod dpapi {
    use std::ffi::c_void;
    #[repr(C)]
    struct DataBlob {
        len: u32,
        data: *mut u8,
    }
    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            input: *const DataBlob,
            description: *const u16,
            entropy: *const DataBlob,
            reserved: *const c_void,
            prompt: *const c_void,
            flags: u32,
            output: *mut DataBlob,
        ) -> i32;
        fn CryptUnprotectData(
            input: *const DataBlob,
            description: *mut *mut u16,
            entropy: *const DataBlob,
            reserved: *const c_void,
            prompt: *const c_void,
            flags: u32,
            output: *mut DataBlob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(ptr: *mut c_void) -> *mut c_void;
    }
    pub fn protect(data: &[u8], decrypt: bool) -> Result<Vec<u8>, String> {
        let input = DataBlob {
            len: data.len() as u32,
            data: data.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            len: 0,
            data: std::ptr::null_mut(),
        };
        let ok = unsafe {
            if decrypt {
                CryptUnprotectData(
                    &input,
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    1,
                    &mut output,
                )
            } else {
                CryptProtectData(
                    &input,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    1,
                    &mut output,
                )
            }
        };
        if ok == 0 {
            return Err(format!(
                "Windows DPAPI failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        let bytes =
            unsafe { std::slice::from_raw_parts(output.data, output.len as usize).to_vec() };
        unsafe {
            LocalFree(output.data as *mut c_void);
        }
        Ok(bytes)
    }
}
#[cfg(windows)]
fn platform_protect(data: &[u8]) -> Result<Vec<u8>, String> {
    dpapi::protect(data, false)
}
#[cfg(windows)]
fn platform_unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
    dpapi::protect(data, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_tamper_detection() {
        let c = Crypto::from_key([7; 32]);
        let encrypted = c.seal(b"sensitive", b"record-1").unwrap();
        assert!(!encrypted.windows(9).any(|w| w == b"sensitive"));
        assert_eq!(c.open(&encrypted, b"record-1").unwrap(), b"sensitive");
        assert!(c.open(&encrypted, b"record-2").is_err());
        let mut changed = encrypted;
        *changed.last_mut().unwrap() ^= 1;
        assert!(c.open(&changed, b"record-1").is_err());
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_passphrase_unlock_is_encrypted_and_fail_closed() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Crypto::unlock_linux(dir.path(), "short", Some("short")).is_err());
        assert!(
            Crypto::unlock_linux(dir.path(), "correct horse battery", Some("different")).is_err()
        );
        let first = Crypto::unlock_linux(
            dir.path(),
            "correct horse battery",
            Some("correct horse battery"),
        )
        .unwrap();
        let ciphertext = first.seal(b"private archive", b"record").unwrap();
        let marker = fs::read(dir.path().join("archive.key.argon2")).unwrap();
        assert!(!marker.windows(7).any(|chunk| chunk == b"correct"));
        assert!(Crypto::unlock_linux(dir.path(), "wrong passphrase", None).is_err());
        let reopened = Crypto::unlock_linux(dir.path(), "correct horse battery", None).unwrap();
        assert_eq!(
            reopened.open(&ciphertext, b"record").unwrap(),
            b"private archive"
        );
    }
    #[cfg(windows)]
    #[test]
    fn dpapi_protects_and_reopens_archive_key() {
        let dir = tempfile::tempdir().unwrap();
        let first = Crypto::load_or_create(dir.path()).unwrap();
        let sealed = first.seal(b"persisted capture", b"test").unwrap();
        let second = Crypto::load_or_create(dir.path()).unwrap();
        assert_eq!(second.open(&sealed, b"test").unwrap(), b"persisted capture");
        assert_ne!(
            std::fs::read(dir.path().join("archive.key.dpapi"))
                .unwrap()
                .len(),
            32
        );
    }
}
