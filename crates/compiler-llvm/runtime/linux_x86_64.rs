use core::arch::{asm, global_asm};

// The kernel enters _start without a return address. Align the stack before
// calling the LLVM-generated main, then pass its return value to SYS_exit.
global_asm!(
    ".global _start",
    "_start:",
    "and rsp, -16",
    "call main",
    "mov edi, eax",
    "mov eax, 60",
    "syscall",
    "ud2",
);

const EINTR: isize = 4;

pub fn fail() -> ! {
    // SAFETY: SYS_exit terminates this single-threaded program.
    unsafe { asm!("syscall", in("rax") 60usize, in("rdi") 1usize, options(noreturn)) }
}

pub fn read_byte() -> Option<u8> {
    let mut byte = 0u8;
    loop {
        let read: isize;
        // SAFETY: SYS_read may write one byte into this live stack slot.
        unsafe {
            asm!(
                "syscall",
                inlateout("rax") 0isize => read,
                in("rdi") 0usize, // stdin
                in("rsi") &mut byte,
                in("rdx") 1usize,
                lateout("rcx") _,
                lateout("r11") _,
                options(nostack),
            );
        }
        match read {
            1 => return Some(byte),
            0 => return None,
            n if n == -EINTR => continue,
            _ => fail(),
        }
    }
}

pub fn write_all(mut bytes: &[u8]) {
    while !bytes.is_empty() {
        let written: isize;
        // SAFETY: SYS_write reads at most bytes.len() bytes from this live slice.
        // The syscall instruction clobbers rcx and r11.
        unsafe {
            asm!(
                "syscall",
                inlateout("rax") 1isize => written,
                in("rdi") 1usize, // stdout
                in("rsi") bytes.as_ptr(),
                in("rdx") bytes.len(),
                lateout("rcx") _,
                lateout("r11") _,
                options(nostack),
            );
        }
        if written == -EINTR {
            continue;
        }
        if written <= 0 || written as usize > bytes.len() {
            fail();
        }
        bytes = &bytes[written as usize..];
    }
}
