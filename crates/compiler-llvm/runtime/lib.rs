//! Linked into each generated program, independently of the compiler.
#![no_std]

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linux_x86_64;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use linux_x86_64::write_all;

/// One sign, at most 19 decimal digits and a trailing newline.
#[unsafe(no_mangle)]
pub extern "C" fn mini_print(value: i64) {
    let mut line = [b'\n'; 21];
    let mut magnitude = value.unsigned_abs();
    // Fill backwards. Emit the first digit even when the value is zero.
    for i in (1..20).rev() {
        line[i] = b'0' + (magnitude % 10) as u8;
        magnitude /= 10;
        if magnitude == 0 {
            let mut start = i;
            if value < 0 {
                start -= 1;
                line[start] = b'-';
            }
            write_all(&line[start..]);
            return;
        }
    }
}

// Keep the host's startup and byte output on platforms without a syscall backend.
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
fn write_all(bytes: &[u8]) {
    unsafe extern "C" {
        fn putchar(byte: i32) -> i32;
    }
    for &byte in bytes {
        // SAFETY: Each byte is representable as an unsigned char.
        unsafe { putchar(i32::from(byte)) };
    }
}
