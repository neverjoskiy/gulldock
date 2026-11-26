//! Null-terminated UTF-16 string helper for Win32 calls.

use windows::core::{PCWSTR, PWSTR};

/// An owned, null-terminated UTF-16 string.
pub struct Wide(Vec<u16>);

impl Wide {
    pub fn new(text: &str) -> Self {
        Wide(text.encode_utf16().chain(std::iter::once(0)).collect())
    }

    /// # Safety
    /// The returned pointer stays valid while this `Wide` is alive and unmodified.
    pub fn pcwstr(&self) -> PCWSTR {
        PCWSTR(self.0.as_ptr())
    }

    /// # Safety
    /// The returned pointer stays valid while this `Wide` is alive.
    pub fn pwstr(&mut self) -> PWSTR {
        PWSTR(self.0.as_mut_ptr())
    }
}

/// Convert a buffer holding a null-terminated UTF-16 string into a `String`.
pub fn to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}
