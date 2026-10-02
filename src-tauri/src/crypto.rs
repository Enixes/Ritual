use aes_gcm::{
    aead::{rand_core::RngCore, Aead, KeyInit, OsRng},
    Aes256Gcm, Nonce,
};
use std::{fs, path::Path};

pub struct Crypto {
    key: [u8; 32],
}

impl Crypto {
    #[cfg(test)]
    pub fn from_key(key: [u8; 32]) -> Self {
        Self { key }
    }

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
#[cfg(not(windows))]
fn platform_protect(_: &[u8]) -> Result<Vec<u8>, String> {
    Err("Ritual capture requires Windows DPAPI".into())
}
#[cfg(not(windows))]
fn platform_unprotect(_: &[u8]) -> Result<Vec<u8>, String> {
    Err("Ritual capture requires Windows DPAPI".into())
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
    #[cfg(not(windows))]
    #[test]
    fn no_unprotected_archive_key_fallback() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Crypto::load_or_create(dir.path()).is_err());
        assert!(!dir.path().join("archive.key.dpapi").exists());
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
