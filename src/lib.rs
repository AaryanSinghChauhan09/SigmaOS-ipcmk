// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-ipcmk engine — faithful port of util-linux 2.41.3
//! `sys-utils/ipcmk.c` (302 lines) + strutils size/number parsing.
//!
//! `unsafe` is used for the libc calls — no safe-std equivalent exists.

#![warn(missing_docs)]

use std::ffi::{CStr, CString};
use std::sync::OnceLock;

static PROG: OnceLock<Vec<u8>> = OnceLock::new();

/// Set the program name used in diagnostics (raw argv bytes).
pub fn set_prog(name: &[u8]) {
    let _ = PROG.set(name.to_vec());
}

fn prog() -> &'static [u8] {
    PROG.get().map(Vec::as_slice).unwrap_or(b"switch_root")
}

/// Write bytes to the real glibc `stdout` FILE.
pub fn stdout_write_bytes(b: &[u8]) {
    if b.is_empty() {
        return;
    }
    // SAFETY: stdout is a valid FILE*; fwrite on a plain buffer.
    unsafe {
        libc::fwrite(b.as_ptr() as *const libc::c_void, 1, b.len(), stdout);
    }
}

/// Write a string to stdout.
pub fn stdout_write(s: &str) {
    stdout_write_bytes(s.as_bytes());
}

extern "C" {
    /// The real glibc `stdout` global.
    static stdout: *mut libc::FILE;
}

/// Write bytes to stderr without panicking.
pub fn stderr_write_bytes(s: &[u8]) {
    use std::io::Write;
    let mut e = std::io::stderr().lock();
    let _ = e.write_all(s);
    let _ = e.flush();
}

/// Write a string to stderr without panicking.
pub fn stderr_write(s: &str) {
    stderr_write_bytes(s.as_bytes());
}

/// `warnx`: `<prog>: <msg>`.
pub fn warnx(msg: &str) {
    warnx_b(msg.as_bytes());
}

/// `warnx` on raw bytes — C `%s` writes bytes verbatim.
pub fn warnx_b(msg: &[u8]) {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 3);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    stderr_write_bytes(&b);
}

/// `warn`: `<prog>: <msg>: <strerror(errno)>` with the given errno.
pub fn warn_errno(msg: &str, errno: i32) {
    warn_errno_b(msg.as_bytes(), errno);
}

/// `warn` on raw bytes.
pub fn warn_errno_b(msg: &[u8], errno: i32) {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 40);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.extend_from_slice(b": ");
    b.extend_from_slice(&errno_str_b(errno));
    b.push(b'\n');
    stderr_write_bytes(&b);
}

/// `warn` reading the current errno — call immediately after the
/// failing libc call, before any formatting can clobber it.
pub fn warn_now(msg: &str) {
    warn_now_b(msg.as_bytes());
}

/// `warn_now` on raw bytes.
pub fn warn_now_b(msg: &[u8]) {
    warn_errno_b(msg, errno_now());
}

/// `errx`: `<prog>: <msg>` then exit `code`.
pub fn errx(code: i32, msg: &str) -> ! {
    errx_b(code, msg.as_bytes())
}

/// `errx` on raw bytes.
pub fn errx_b(code: i32, msg: &[u8]) -> ! {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 3);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// `err`: `<prog>: <msg>: <strerror(errno)>` then exit `code`.
pub fn err_errno(code: i32, msg: &str, errno: i32) -> ! {
    err_errno_b(code, msg.as_bytes(), errno)
}

/// `err` on raw bytes.
pub fn err_errno_b(code: i32, msg: &[u8], errno: i32) -> ! {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 40);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.extend_from_slice(b": ");
    b.extend_from_slice(&errno_str_b(errno));
    b.push(b'\n');
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// Bare `Try 'prog --help' ...` line then exit `code`.
pub fn tryhelp_exit(code: i32) -> ! {
    let mut b = Vec::new();
    b.extend_from_slice(b"Try '");
    b.extend_from_slice(prog());
    b.extend_from_slice(b" --help' for more information.\n");
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// `errtryhelp`: diagnostic + Try-line then exit `code`.
pub fn errtryhelp(code: i32, msg: &str) -> ! {
    warnx(msg);
    tryhelp_exit(code);
}

/// `strerror(3)` text.
pub fn errno_str(e: i32) -> String {
    String::from_utf8_lossy(&errno_str_b(e)).into_owned()
}

/// `strerror(3)` raw bytes.
pub fn errno_str_b(e: i32) -> Vec<u8> {
    // SAFETY: strerror returns a pointer to a static/thread-local
    // buffer; contents are copied out immediately.
    unsafe {
        let p = libc::strerror(e);
        if p.is_null() {
            Vec::new()
        } else {
            CStr::from_ptr(p).to_bytes().to_vec()
        }
    }
}

fn errno_now() -> i32 {
    // SAFETY: thread-local errno.
    unsafe { *libc::__errno_location() }
}

/// Flush stdout; `Err(errno)` on pending write error (`close_stdout`).
pub fn flush_stdout() -> Result<(), i32> {
    // SAFETY: stdout is a valid FILE* for the process lifetime.
    unsafe {
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
        libc::fflush(stdout);
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
    }
    Ok(())
}

/// `close_stdout_atexit` behaviour.
pub fn close_stdout_or_exit(code: i32) -> ! {
    if let Err(e) = flush_stdout() {
        if e == 0 {
            let mut b = Vec::new();
            b.extend_from_slice(prog());
            b.extend_from_slice(b": write error\n");
            stderr_write_bytes(&b);
        } else {
            let mut m = Vec::new();
            m.extend_from_slice(b"write error");
            err_errno_b(1, &m, e);
        }
    }
    std::process::exit(code);
}

/// Apply the locale from the environment.
pub fn init() {
    // SAFETY: setlocale is a plain libc call.
    unsafe {
        libc::setlocale(libc::LC_ALL, c"".as_ptr());
    }
}

/// C `isspace(3)` for ASCII bytes.
pub fn is_space_c(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}
// ------------------------------------------------------------------
// ul_parse_size port (for -l/-o/-p) — errno-reporting variant
// ------------------------------------------------------------------

const EINVAL: i32 = libc::EINVAL;
const ERANGE: i32 = libc::ERANGE;

fn digit_val(c: u8) -> Option<u32> {
    match c {
        b'0'..=b'9' => Some((c - b'0') as u32),
        b'a'..=b'f' => Some((c - b'a' + 10) as u32),
        b'A'..=b'F' => Some((c - b'A' + 10) as u32),
        _ => None,
    }
}

fn strtoumax_base0(s: &[u8], start: usize) -> Result<(u64, usize), i32> {
    let mut i = start;
    while i < s.len() && is_space_c(s[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        neg = s[i] == b'-';
        i += 1;
    }
    let (base, mut j): (u32, usize) = if i + 1 < s.len() && s[i] == b'0' {
        if matches!(s[i + 1], b'x' | b'X') {
            let mut k = i + 2;
            let mut any = false;
            while k < s.len() && digit_val(s[k]).is_some() {
                any = true;
                k += 1;
            }
            if any {
                (16, i + 2)
            } else {
                (8, i)
            }
        } else {
            (8, i)
        }
    } else {
        (10, i)
    };
    let _ = base;
    let mut val: u64 = 0;
    let mut any = false;
    let mut overflow = false;
    while j < s.len() {
        let d = match digit_val(s[j]) {
            Some(d) if d < base => d,
            _ => break,
        };
        any = true;
        match val
            .checked_mul(base as u64)
            .and_then(|v| v.checked_add(d as u64))
        {
            Some(v) => val = v,
            None => overflow = true,
        }
        j += 1;
    }
    if !any {
        return Ok((0, start));
    }
    if overflow {
        return Err(ERANGE);
    }
    if neg {
        val = val.wrapping_neg();
    }
    Ok((val, j))
}

fn do_scale_by_power(x: &mut u64, base: u64, power: u32) -> Result<(), i32> {
    for _ in 0..power {
        if u64::MAX / base < *x {
            return Err(ERANGE);
        }
        *x *= base;
    }
    Ok(())
}

/// `ul_parse_size` — returns Ok(value) or Err(errno).
pub fn parse_size(s: &[u8]) -> Result<u64, i32> {
    let b = s;
    let mut i = 0usize;
    while i < b.len() && is_space_c(b[i]) {
        i += 1;
    }
    if i < b.len() && b[i] == b'-' {
        return Err(EINVAL);
    }
    let s_bytes = b;
    let (mut x, mut p) = strtoumax_base0(s_bytes, 0)?;
    if p == 0 {
        return Err(EINVAL);
    }
    if p >= s_bytes.len() {
        return Ok(x);
    }

    let suf = b"KMGTPEZY";
    let suf2 = b"kmgtpezy";
    let mut frac: u64 = 0;
    let mut frac_zeros = 0usize;
    let mut base: u64 = 1024;
    let mut rc: i32 = 0;

    loop {
        let p1 = s_bytes.get(p + 1).copied();
        let p2 = s_bytes.get(p + 2).copied();
        let p3 = s_bytes.get(p + 3).copied();
        if p1 == Some(b'i') && matches!(p2, Some(b'B') | Some(b'b')) && p3.is_none() {
            base = 1024;
        } else if matches!(p1, Some(b'B') | Some(b'b')) && p2.is_none() {
            base = 1000;
        } else if p1.is_some() {
            if frac == 0 && s_bytes[p] == b'.' {
                let mut f = p + 1;
                while f < s_bytes.len() && s_bytes[f] == b'0' {
                    frac_zeros += 1;
                    f += 1;
                }
                if f < s_bytes.len() && s_bytes[f].is_ascii_digit() {
                    let (fv, fe) = strtoumax_base0(s_bytes, f)?;
                    frac = fv;
                    f = fe;
                    p = f;
                } else {
                    p = f;
                }
                if frac != 0 && (p >= s_bytes.len()) {
                    return Err(EINVAL);
                }
                continue;
            }
            return Err(EINVAL);
        }
        let c = s_bytes[p];
        let pwr = suf
            .iter()
            .position(|&k| k == c)
            .or_else(|| suf2.iter().position(|&k| k == c));
        match pwr {
            Some(pos) => {
                let pwr = pos as u32 + 1;
                if let Err(e) = do_scale_by_power(&mut x, base, pwr) {
                    rc = e;
                }
                if frac != 0 && pwr != 0 {
                    let mut frac_base: u64 = 1;
                    let _ = do_scale_by_power(&mut frac_base, base, pwr);
                    let mut frac_div: u64 = 10;
                    let mut frac_poz: u64 = 1;
                    while frac_div < frac {
                        if frac_div <= u64::MAX / 10 {
                            frac_div *= 10;
                        } else {
                            frac /= 10;
                        }
                    }
                    for _ in 0..frac_zeros {
                        if frac_div <= u64::MAX / 10 {
                            frac_div *= 10;
                        } else {
                            frac /= 10;
                        }
                    }
                    loop {
                        let seg = frac % 10;
                        let seg_div = frac_div / frac_poz;
                        frac /= 10;
                        frac_poz = frac_poz.wrapping_mul(10);
                        if seg != 0 && seg_div / seg != 0 {
                            x = x.wrapping_add(frac_base / (seg_div / seg));
                        }
                        if frac == 0 {
                            break;
                        }
                    }
                }
                if rc != 0 {
                    return Err(rc);
                }
                return Ok(x);
            }
            None => return Err(EINVAL),
        }
    }
}

// ------------------------------------------------------------------
// strtos32_or_err port — str2num_or_err(s, 10, msg, INT32_MIN, INT32_MAX)
// ------------------------------------------------------------------

/// `ul_strtos64(str, &num, 10)` via libc strtoimax — exact glibc
/// semantics (leading whitespace, sign, ERANGE, endptr).
fn strtoimax_full(s: &[u8]) -> Result<i64, i32> {
    let c = match CString::new(s) {
        Ok(c) => c,
        Err(_) => return Err(libc::EINVAL),
    };
    let mut end: *mut libc::c_char = std::ptr::null_mut();
    // SAFETY: c is NUL-terminated; end receives the end pointer.
    let v = unsafe {
        *libc::__errno_location() = 0;
        libc::strtoll(c.as_ptr(), &mut end, 10)
    };
    let e = errno_now();
    if e != 0 {
        return Err(e);
    }
    if std::ptr::eq(end, c.as_ptr()) || unsafe { *end } != 0 {
        return Err(libc::EINVAL);
    }
    Ok(v)
}

/// `strtos32_or_err(optarg, msg)` — exits on error like C.
pub fn strtos32_or_err(s: &[u8], msg: &[u8]) -> i32 {
    let r = strtoimax_full(s).and_then(|v| {
        if v < i64::from(i32::MIN) || v > i64::from(i32::MAX) {
            Err(libc::ERANGE)
        } else {
            Ok(v as i32)
        }
    });
    match r {
        Ok(v) => v,
        Err(e) => {
            let mut m = Vec::with_capacity(msg.len() + s.len() + 4);
            m.extend_from_slice(msg);
            m.extend_from_slice(b": '");
            m.extend_from_slice(s);
            m.push(b'\'');
            if e == libc::ERANGE {
                err_errno(1, bytes_cstr(&m), e);
            } else {
                errx_b(1, &m);
            }
        }
    }
}

/// `err(1, "%s: '%s'", msg, str)` when errno set, else `errx` —
/// the strtosize_or_err contract.
pub fn strtosize_or_err(s: &[u8], msg: &[u8]) -> u64 {
    match parse_size(s) {
        Ok(v) => v,
        Err(e) => {
            let mut m = Vec::with_capacity(msg.len() + s.len() + 4);
            m.extend_from_slice(msg);
            m.extend_from_slice(b": '");
            m.extend_from_slice(s);
            m.push(b'\'');
            if e != 0 {
                err_errno_b(1, &m, e);
            } else {
                errx_b(1, &m);
            }
        }
    }
}

/// `err(1, msg)` — always with errno suffix (may be "Success").
pub fn err_mode() -> ! {
    let e = errno_now();
    err_errno_b(1, b"failed to parse mode", e);
}

/// `strtoul(optarg, &end, 8)` for -p — returns i32 like C's int.
pub fn parse_mode(s: &[u8]) -> Result<i32, i32> {
    let c = match CString::new(s) {
        Ok(c) => c,
        Err(_) => return Err(libc::EINVAL),
    };
    let mut end: *mut libc::c_char = std::ptr::null_mut();
    // SAFETY: valid pointers.
    let v = unsafe {
        *libc::__errno_location() = 0;
        libc::strtoul(c.as_ptr(), &mut end, 8)
    };
    let e = errno_now();
    if e != 0 || std::ptr::eq(end, c.as_ptr()) || unsafe { *end } != 0 {
        return Err(e); // errno may legitimately be 0 ("Success")
    }
    Ok(v as u32 as i32)
}

fn bytes_cstr(b: &[u8]) -> &str {
    // Only used where content is guaranteed ASCII-safe in practice;
    // kept for the err_errno str shim.
    std::str::from_utf8(b).unwrap_or("")
}

// ------------------------------------------------------------------
// IPC creation — same libc entry points as the C tool
// ------------------------------------------------------------------

const IPC_CREAT: libc::c_int = 0o1000;

fn rand_key() -> libc::key_t {
    let mut k: libc::key_t = 0;
    // SAFETY: buf is 4 writable bytes.
    let rc = unsafe { libc::getrandom(&mut k as *mut _ as *mut libc::c_void, 4, 0) };
    if rc != 4 {
        // fall back to /dev/urandom
        if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
            use std::io::Read;
            let _ = f.read_exact(unsafe {
                std::slice::from_raw_parts_mut(&mut k as *mut _ as *mut u8, 4)
            });
        }
    }
    k
}

/// `create_shm` — returns shmid or Err(errno).
pub fn create_shm(size: u64, permission: i32) -> Result<i32, i32> {
    // SAFETY: plain syscall wrapper.
    let id = unsafe { libc::shmget(rand_key(), size as usize, permission | IPC_CREAT) };
    if id < 0 {
        Err(errno_now())
    } else {
        Ok(id)
    }
}

/// `create_msg` — returns msqid or Err(errno).
pub fn create_msg(permission: i32) -> Result<i32, i32> {
    // SAFETY: plain syscall wrapper.
    let id = unsafe { libc::msgget(rand_key(), permission | IPC_CREAT) };
    if id < 0 {
        Err(errno_now())
    } else {
        Ok(id)
    }
}

/// `create_sem` — returns semid or Err(errno).
pub fn create_sem(nsems: i32, permission: i32) -> Result<i32, i32> {
    // SAFETY: plain syscall wrapper.
    let id = unsafe { libc::semget(rand_key(), nsems, permission | IPC_CREAT) };
    if id < 0 {
        Err(errno_now())
    } else {
        Ok(id)
    }
}

/// `create_posix_shm` — shm_open + ftruncate + close; prints the
/// "POSIX shared memory name" line on success like C's printf.
pub fn create_posix_shm(name: &[u8], size: u64, permission: i32) -> Result<(), i32> {
    let c = match CString::new(name) {
        Ok(c) => c,
        Err(_) => return Err(libc::EINVAL),
    };
    // SAFETY: valid name; mode is permission as mode_t.
    let fd = unsafe { libc::shm_open(c.as_ptr(), libc::O_RDWR | libc::O_CREAT, permission as u32) };
    if fd < 0 {
        return Err(errno_now());
    }
    // SAFETY: valid fd.
    if unsafe { libc::ftruncate(fd, size as libc::off_t) } != 0 {
        let e = errno_now();
        unsafe { libc::close(fd) };
        return Err(e);
    }
    unsafe { libc::close(fd) };
    let mut b = Vec::with_capacity(name.len() + 32);
    b.extend_from_slice(b"POSIX shared memory name: ");
    b.extend_from_slice(name);
    b.push(b'\n');
    stdout_write_bytes(&b);
    Ok(())
}

/// `create_posix_msg` — mq_open + mq_close + name line.
pub fn create_posix_msg(name: &[u8], permission: i32) -> Result<(), i32> {
    let c = match CString::new(name) {
        Ok(c) => c,
        Err(_) => return Err(libc::EINVAL),
    };
    // SAFETY: valid name; attr NULL like C.
    let mqd = unsafe {
        libc::mq_open(
            c.as_ptr(),
            libc::O_RDWR | libc::O_CREAT,
            permission as u32,
            std::ptr::null::<libc::mq_attr>(),
        )
    };
    if mqd as usize == usize::MAX {
        // MQD_INVALID == (mqd_t)-1
        return Err(errno_now());
    }
    unsafe { libc::mq_close(mqd) };
    let mut b = Vec::with_capacity(name.len() + 32);
    b.extend_from_slice(b"POSIX message queue name: ");
    b.extend_from_slice(name);
    b.push(b'\n');
    stdout_write_bytes(&b);
    Ok(())
}

/// `create_posix_sem` — sem_open + sem_close + name line.
pub fn create_posix_sem(name: &[u8], permission: i32) -> Result<(), i32> {
    let c = match CString::new(name) {
        Ok(c) => c,
        Err(_) => return Err(libc::EINVAL),
    };
    // SAFETY: valid name; value 0 like C's sem_open(name,O_CREAT,perm,0).
    let sem = unsafe { libc::sem_open(c.as_ptr(), libc::O_CREAT, permission as u32, 0) };
    if sem.is_null() {
        // SEM_FAILED == NULL on glibc
        return Err(errno_now());
    }
    unsafe { libc::sem_close(sem) };
    let mut b = Vec::with_capacity(name.len() + 32);
    b.extend_from_slice(b"POSIX semaphore name: ");
    b.extend_from_slice(name);
    b.push(b'\n');
    stdout_write_bytes(&b);
    Ok(())
}
