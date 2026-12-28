//! Linked into each generated program, independently of the compiler.
#![no_std]

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linux_x86_64;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use linux_x86_64::{fail, read_byte, write_all};

/// Read one whitespace-separated decimal i64. Invalid or missing input is fatal.
#[unsafe(no_mangle)]
pub extern "C" fn mini_input() -> i64 {
    let mut ch = read_byte();
    while ch.is_some_and(|b| b.is_ascii_whitespace()) {
        ch = read_byte();
    }
    let negative = ch == Some(b'-');
    if matches!(ch, Some(b'-' | b'+')) {
        ch = read_byte();
    }
    if !ch.is_some_and(|b| b.is_ascii_digit()) {
        fail();
    }
    let mut value = 0i64;
    while let Some(b) = ch {
        if b.is_ascii_whitespace() {
            break;
        }
        if !b.is_ascii_digit() {
            fail();
        }
        let digit = i64::from(b - b'0');
        // Accumulate signed digits to allow i64::MIN.
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add(if negative { -digit } else { digit }))
            .unwrap_or_else(|| fail());
        ch = read_byte();
    }
    value
}

/// Dynamic divisors need the same zero and overflow handling as constant folding.
#[unsafe(no_mangle)]
pub extern "C" fn mini_div(lhs: i64, rhs: i64) -> i64 {
    if rhs == 0 {
        fail();
    }
    lhs.wrapping_div(rhs)
}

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

// Use the host C runtime on platforms without a syscall backend.
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
fn fail() -> ! {
    unsafe extern "C" {
        fn exit(status: i32) -> !;
    }
    unsafe { exit(1) }
}

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
fn read_byte() -> Option<u8> {
    unsafe extern "C" {
        fn getchar() -> i32;
    }
    u8::try_from(unsafe { getchar() }).ok()
}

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
