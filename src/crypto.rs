//! Windows CNG AES-256-GCM and system RNG. Secret buffers are wiped on drop.
use serde::Deserialize;
use std::ffi::c_void;
#[derive(Default)]
pub struct Secret(pub String);
impl std::ops::Deref for Secret {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}
impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d).map(Self)
    }
}
impl Drop for Secret {
    fn drop(&mut self) {
        wipe_string(&mut self.0);
    }
}
pub fn wipe(bytes: &mut [u8]) {
    for b in bytes {
        unsafe {
            std::ptr::write_volatile(b, 0);
        }
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}
pub fn wipe_string(value: &mut String) {
    unsafe {
        wipe(value.as_mut_vec());
    }
    value.clear();
}
pub struct Key(pub [u8; 32]);
impl Drop for Key {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}
#[repr(C)]
struct AuthInfo {
    size: u32,
    version: u32,
    nonce: *mut u8,
    nonce_len: u32,
    aad: *mut u8,
    aad_len: u32,
    tag: *mut u8,
    tag_len: u32,
    mac: *mut u8,
    mac_len: u32,
    aad_total: u32,
    data_total: u64,
    flags: u32,
}
type Handle = *mut c_void;
#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptGenRandom(algorithm: Handle, buffer: *mut u8, length: u32, flags: u32) -> i32;
    fn BCryptOpenAlgorithmProvider(
        handle: *mut Handle,
        algorithm: *const u16,
        implementation: *const u16,
        flags: u32,
    ) -> i32;
    fn BCryptCloseAlgorithmProvider(handle: Handle, flags: u32) -> i32;
    fn BCryptSetProperty(
        handle: Handle,
        name: *const u16,
        value: *const u8,
        length: u32,
        flags: u32,
    ) -> i32;
    fn BCryptGetProperty(
        handle: Handle,
        name: *const u16,
        value: *mut u8,
        length: u32,
        written: *mut u32,
        flags: u32,
    ) -> i32;
    fn BCryptGenerateSymmetricKey(
        algorithm: Handle,
        key: *mut Handle,
        object: *mut u8,
        object_len: u32,
        secret: *const u8,
        secret_len: u32,
        flags: u32,
    ) -> i32;
    fn BCryptDestroyKey(key: Handle) -> i32;
    fn BCryptEncrypt(
        key: Handle,
        input: *const u8,
        input_len: u32,
        info: *mut AuthInfo,
        iv: *mut u8,
        iv_len: u32,
        output: *mut u8,
        output_len: u32,
        written: *mut u32,
        flags: u32,
    ) -> i32;
    fn BCryptDecrypt(
        key: Handle,
        input: *const u8,
        input_len: u32,
        info: *mut AuthInfo,
        iv: *mut u8,
        iv_len: u32,
        output: *mut u8,
        output_len: u32,
        written: *mut u32,
        flags: u32,
    ) -> i32;
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
fn status(code: i32) -> Result<(), String> {
    if code >= 0 {
        Ok(())
    } else {
        Err("Windows authenticated encryption failed. The vault was not changed.".into())
    }
}
pub fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0; N];
    status(unsafe { BCryptGenRandom(std::ptr::null_mut(), bytes.as_mut_ptr(), N as u32, 2) })?;
    Ok(bytes)
}
pub fn id() -> Result<String, String> {
    Ok(random::<16>()?.iter().map(|b| format!("{b:02x}")).collect())
}
struct Cipher {
    algorithm: Handle,
    key: Handle,
    object: Vec<u8>,
}
impl Drop for Cipher {
    fn drop(&mut self) {
        unsafe {
            if !self.key.is_null() {
                BCryptDestroyKey(self.key);
            }
            if !self.algorithm.is_null() {
                BCryptCloseAlgorithmProvider(self.algorithm, 0);
            }
        }
        wipe(&mut self.object);
    }
}
impl Cipher {
    fn new(key: &Key) -> Result<Self, String> {
        let mut c = Self {
            algorithm: std::ptr::null_mut(),
            key: std::ptr::null_mut(),
            object: vec![],
        };
        status(unsafe {
            BCryptOpenAlgorithmProvider(&mut c.algorithm, wide("AES").as_ptr(), std::ptr::null(), 0)
        })?;
        let mode = wide("ChainingModeGCM");
        status(unsafe {
            BCryptSetProperty(
                c.algorithm,
                wide("ChainingMode").as_ptr(),
                mode.as_ptr().cast(),
                (mode.len() * 2) as u32,
                0,
            )
        })?;
        let mut len = 0u32;
        let mut written = 0;
        status(unsafe {
            BCryptGetProperty(
                c.algorithm,
                wide("ObjectLength").as_ptr(),
                (&mut len as *mut u32).cast(),
                4,
                &mut written,
                0,
            )
        })?;
        c.object.resize(len as usize, 0);
        status(unsafe {
            BCryptGenerateSymmetricKey(
                c.algorithm,
                &mut c.key,
                c.object.as_mut_ptr(),
                len,
                key.0.as_ptr(),
                32,
                0,
            )
        })?;
        Ok(c)
    }
}
pub fn seal(
    key: &Key,
    nonce: &[u8; 12],
    aad: &[u8],
    plain: &[u8],
) -> Result<(Vec<u8>, [u8; 16]), String> {
    crypt(key, nonce, aad, plain, None)
}
pub fn open(
    key: &Key,
    nonce: &[u8; 12],
    aad: &[u8],
    data: &[u8],
    tag: &[u8; 16],
) -> Result<Vec<u8>, String> {
    crypt(key, nonce, aad, data, Some(tag)).map(|(p, _)| p)
}
fn crypt(
    key: &Key,
    nonce: &[u8; 12],
    aad: &[u8],
    input: &[u8],
    tag: Option<&[u8; 16]>,
) -> Result<(Vec<u8>, [u8; 16]), String> {
    if input.len() > 1_048_576 || aad.len() > 4096 {
        return Err("Vault record exceeds the permitted size.".into());
    }
    let c = Cipher::new(key)?;
    let mut nonce = *nonce;
    let mut aad = aad.to_vec();
    let mut auth_tag = tag.copied().unwrap_or([0; 16]);
    let mut info: AuthInfo = unsafe { std::mem::zeroed() };
    info.size = std::mem::size_of::<AuthInfo>() as u32;
    info.version = 1;
    info.nonce = nonce.as_mut_ptr();
    info.nonce_len = 12;
    info.aad = aad.as_mut_ptr();
    info.aad_len = aad.len() as u32;
    info.tag = auth_tag.as_mut_ptr();
    info.tag_len = 16;
    let mut output = vec![0; input.len().max(1)];
    let mut written = 0;
    let code = unsafe {
        if tag.is_some() {
            BCryptDecrypt(
                c.key,
                input.as_ptr(),
                input.len() as u32,
                &mut info,
                std::ptr::null_mut(),
                0,
                output.as_mut_ptr(),
                output.len() as u32,
                &mut written,
                0,
            )
        } else {
            BCryptEncrypt(
                c.key,
                input.as_ptr(),
                input.len() as u32,
                &mut info,
                std::ptr::null_mut(),
                0,
                output.as_mut_ptr(),
                output.len() as u32,
                &mut written,
                0,
            )
        }
    };
    if code < 0 {
        wipe(&mut output);
        return Err(
            "Vault authentication failed. The key or record may be damaged; no data was replaced."
                .into(),
        );
    }
    output.truncate(written as usize);
    Ok((output, auth_tag))
}
pub fn generate(length: usize) -> Result<Secret, String> {
    let alphabet = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%&*-_=+?";
    let length = length.clamp(16, 128);
    let mut result = Secret(String::with_capacity(length));
    while result.0.len() < length {
        let mut bytes = random::<64>()?;
        for b in &bytes {
            if usize::from(*b) < 256 / alphabet.len() * alphabet.len() {
                result
                    .0
                    .push(alphabet[usize::from(*b) % alphabet.len()] as char);
                if result.0.len() == length {
                    break;
                }
            }
        }
        wipe(&mut bytes);
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cng_aes256_gcm_known_answer_and_authentication() {
        let key = Key([0; 32]);
        let nonce = [0; 12];
        let (cipher, tag) = seal(&key, &nonce, b"", &[0; 16]).unwrap();
        assert_eq!(
            cipher,
            [
                0xce, 0xa7, 0x40, 0x3d, 0x4d, 0x60, 0x6b, 0x6e, 0x07, 0x4e, 0xc5, 0xd3, 0xba, 0xf3,
                0x9d, 0x18
            ]
        );
        assert_eq!(
            tag,
            [
                0xd0, 0xd1, 0xc8, 0xa7, 0x99, 0x99, 0x6b, 0xf0, 0x26, 0x5b, 0x98, 0xb5, 0xd4, 0x8a,
                0xb9, 0x19
            ]
        );
        assert_eq!(open(&key, &nonce, b"", &cipher, &tag).unwrap(), vec![0; 16]);
        assert!(open(&Key([1; 32]), &nonce, b"", &cipher, &tag).is_err());
        assert!(open(&key, &nonce, b"changed", &cipher, &tag).is_err());
        let mut corrupt = cipher;
        corrupt[0] ^= 1;
        assert!(open(&key, &nonce, b"", &corrupt, &tag).is_err());
    }
    #[test]
    fn generator_and_wipe() {
        let a = generate(24).unwrap();
        let b = generate(24).unwrap();
        assert_eq!(a.0.len(), 24);
        assert_ne!(a.0, b.0);
        let mut value = vec![1, 2, 3];
        wipe(&mut value);
        assert_eq!(value, [0, 0, 0]);
    }
}
