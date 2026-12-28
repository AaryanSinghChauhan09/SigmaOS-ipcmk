// SPDX-License-Identifier: GPL-3.0-or-later
//! `ipcmk` — create SysV/POSIX IPC resources.
//!
//! Faithful port of util-linux 2.41.3 `sys-utils/ipcmk.c`.

#![forbid(unsafe_code)]

use sigmaos_ipcmk as im;
use std::env;
use std::os::unix::ffi::OsStrExt;
use std::process::exit;
use std::sync::OnceLock;

static ARGV0: OnceLock<Vec<u8>> = OnceLock::new();
static PROG: OnceLock<Vec<u8>> = OnceLock::new();

fn argv0_raw() -> &'static [u8] {
    ARGV0.get().map(Vec::as_slice).unwrap_or(b"ipcmk")
}
fn prog() -> &'static [u8] {
    PROG.get().map(Vec::as_slice).unwrap_or(b"ipcmk")
}

const USAGE_PREFIX: &str = "\nUsage:\n ";
const USAGE_SUFFIX: &str = " [options]\n\nCreate various IPC resources.\n\nOptions:\n -M, --shmem <size>       create shared memory segment of size <size>\n -m, --posix-shmem <size> create POSIX shared memory segment of size <size>\n -S, --semaphore <number> create semaphore array with <number> elements\n -s, --posix-semaphore    create POSIX semaphore\n -Q, --queue              create message queue\n -q, --posix-mqueue       create POSIX message queue\n -p, --mode <mode>        permission for the resource (default is 0644)\n -n, --name <name>        name of the POSIX resource\n\n -h, --help               display this help\n -V, --version            display version\n\nArguments:\n Values for <size> may be followed by a suffix: KiB, MiB,\n GiB, TiB, PiB, EiB, ZiB, or YiB (where the \"iB\" is optional).\n\n -n, --name <name> option is required for POSIX IPC\n\nFor more details see ipcmk(1).\n";

const VERSION: &str = "ipcmk from util-linux 2.41.3\n";

fn usage() -> ! {
    let mut b = Vec::new();
    b.extend_from_slice(USAGE_PREFIX.as_bytes());
    b.extend_from_slice(prog());
    b.extend_from_slice(USAGE_SUFFIX.as_bytes());
    im::stdout_write_bytes(&b);
    im::close_stdout_or_exit(0);
}

fn version() -> ! {
    im::stdout_write(VERSION);
    im::close_stdout_or_exit(0);
}

/// `errtryhelp`: diagnostic + Try-line then exit 1.
fn gopt_err(msg: &[u8]) -> ! {
    let mut b = Vec::with_capacity(argv0_raw().len() + msg.len() + 3);
    b.extend_from_slice(argv0_raw());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    im::stderr_write_bytes(&b);
    let mut t = Vec::new();
    t.extend_from_slice(b"Try '");
    t.extend_from_slice(prog());
    t.extend_from_slice(b" --help' for more information.\n");
    im::stderr_write_bytes(&t);
    exit(1);
}

/// Long option table in declaration order: (name, char, required_arg).
const LONGOPTS: &[(&str, u8, bool)] = &[
    ("shmem", b'M', true),
    ("posix-shmem", b'm', true),
    ("semaphore", b'S', true),
    ("posix-semaphore", b's', false),
    ("queue", b'Q', false),
    ("posix-mqueue", b'q', false),
    ("mode", b'p', true),
    ("name", b'n', true),
    ("version", b'V', false),
    ("help", b'h', false),
];

#[derive(Default)]
struct Parsed {
    size: u64,
    nsems: i32,
    permission: i32,
    name: Option<Vec<u8>>,
    ask_shm: bool,
    ask_msg: bool,
    ask_sem: bool,
    ask_pshm: bool,
    ask_pmsg: bool,
    ask_psem: bool,
}

/// getopt_long("hM:m:QqS:sp:n:Vh") emulation — permuting;
/// `POSIXLY_CORRECT` stops at the first non-option.
fn getopt(args: &[Vec<u8>]) -> Parsed {
    let mut p = Parsed {
        permission: 0o644,
        ..Default::default()
    };
    let posix = env::var_os("POSIXLY_CORRECT").is_some();
    let mut i = 0usize;
    let mut boundary = false;
    while i < args.len() {
        let a = &args[i];
        if boundary {
            break; // operands are ignored by ipcmk
        }
        let b = a.as_slice();
        if b == b"--" {
            boundary = true;
            i += 1;
            continue;
        }
        if b.len() <= 1 || b[0] != b'-' {
            if posix {
                break;
            }
            i += 1;
            continue;
        }
        if b[1] == b'-' {
            // long option
            let body = &b[2..];
            let eq = body.iter().position(|&c| c == b'=');
            let (name, attached) = match eq {
                Some(pp) => (&body[..pp], Some(&body[pp + 1..])),
                None => (body, None),
            };
            let mut cands: Vec<&'static str> = Vec::new();
            for (lname, _, _) in LONGOPTS {
                if lname.as_bytes().starts_with(name) {
                    cands.push(*lname);
                }
            }
            let chosen = if cands.len() == 1 {
                cands[0]
            } else if cands.iter().any(|l| l.as_bytes() == name) {
                *cands.iter().find(|l| l.as_bytes() == name).unwrap()
            } else if cands.is_empty() {
                let mut m = Vec::with_capacity(b.len() + 22);
                m.extend_from_slice(b"unrecognized option '");
                m.extend_from_slice(b);
                m.push(b'\'');
                gopt_err(&m);
            } else {
                let mut m = Vec::with_capacity(b.len() + 40);
                m.extend_from_slice(b"option '");
                m.extend_from_slice(b);
                m.extend_from_slice(b"' is ambiguous; possibilities:");
                for c in &cands {
                    m.extend_from_slice(b" '--");
                    m.extend_from_slice(c.as_bytes());
                    m.push(b'\'');
                }
                gopt_err(&m);
            };
            let (_, ch, req) = *LONGOPTS.iter().find(|(l, _, _)| *l == chosen).unwrap();
            let arg: Option<Vec<u8>> = if let Some(v) = attached {
                Some(v.to_vec())
            } else if req {
                i += 1;
                if i >= args.len() {
                    let mut m = Vec::with_capacity(chosen.len() + 30);
                    m.extend_from_slice(b"option '--");
                    m.extend_from_slice(chosen.as_bytes());
                    m.extend_from_slice(b"' requires an argument");
                    gopt_err(&m);
                }
                Some(args[i].clone())
            } else {
                None
            };
            if !req && attached.is_some() {
                let mut m = Vec::with_capacity(chosen.len() + 40);
                m.extend_from_slice(b"option '--");
                m.extend_from_slice(chosen.as_bytes());
                m.extend_from_slice(b"' doesn't allow an argument");
                gopt_err(&m);
            }
            apply(&mut p, ch, arg.as_deref());
            i += 1;
            continue;
        }
        // short cluster — getopt string "hM:m:QqS:sp:n:Vh"
        let mut j = 1usize;
        while j < b.len() {
            let c = b[j];
            let (ch, req) = match c {
                b'M' | b'm' | b'S' | b'p' | b'n' => (c, true),
                b'h' | b'Q' | b'q' | b's' | b'V' => (c, false),
                _ => {
                    let mut bytes = argv0_raw().to_vec();
                    bytes.extend_from_slice(b": invalid option -- '");
                    bytes.push(c);
                    bytes.extend_from_slice(b"'\n");
                    im::stderr_write_bytes(&bytes);
                    let mut t = Vec::new();
                    t.extend_from_slice(b"Try '");
                    t.extend_from_slice(prog());
                    t.extend_from_slice(b" --help' for more information.\n");
                    im::stderr_write_bytes(&t);
                    exit(1);
                }
            };
            let argb: Option<Vec<u8>> = if req {
                if j + 1 < b.len() {
                    Some(b[j + 1..].to_vec())
                } else {
                    i += 1;
                    if i >= args.len() {
                        let mut m = Vec::with_capacity(40);
                        m.extend_from_slice(b"option requires an argument -- '");
                        m.push(c);
                        m.push(b'\'');
                        gopt_err(&m);
                    }
                    Some(args[i].clone())
                }
            } else {
                None
            };
            apply(&mut p, ch, argb.as_deref());
            if req {
                j = b.len();
            }
            j += 1;
        }
        i += 1;
    }
    p
}

fn apply(p: &mut Parsed, ch: u8, arg: Option<&[u8]>) {
    match ch {
        b'M' => {
            p.size = im::strtosize_or_err(arg.unwrap_or(b""), b"failed to parse size");
            p.ask_shm = true;
        }
        b'm' => {
            p.size = im::strtosize_or_err(arg.unwrap_or(b""), b"failed to parse size");
            p.ask_pshm = true;
        }
        b'Q' => p.ask_msg = true,
        b'q' => p.ask_pmsg = true,
        b'S' => {
            p.nsems = im::strtos32_or_err(arg.unwrap_or(b""), b"failed to parse elements");
            p.ask_sem = true;
        }
        b's' => p.ask_psem = true,
        b'p' => match im::parse_mode(arg.unwrap_or(b"")) {
            Ok(v) => p.permission = v,
            Err(_) => im::err_mode(),
        },
        b'n' => p.name = Some(arg.unwrap_or(b"").to_vec()),
        b'h' => usage(),
        b'V' => version(),
        _ => unreachable!(),
    }
}

fn basename(a0: &[u8]) -> Vec<u8> {
    match a0.iter().rposition(|&c| c == b'/') {
        Some(i) => a0[i + 1..].to_vec(),
        None => a0.to_vec(),
    }
}

fn main() {
    let raw0: Vec<u8> = env::args_os()
        .next()
        .map(|s| s.as_bytes().to_vec())
        .unwrap_or_else(|| b"ipcmk".to_vec());
    let _ = ARGV0.set(raw0);
    let _ = PROG.set(basename(argv0_raw()));
    im::set_prog(prog());
    im::init();

    let args: Vec<Vec<u8>> = env::args_os()
        .skip(1)
        .map(|a| a.as_bytes().to_vec())
        .collect();
    let p = getopt(&args);

    if !(p.ask_shm || p.ask_msg || p.ask_sem || p.ask_pshm || p.ask_pmsg || p.ask_psem) {
        im::warnx("bad usage");
        im::tryhelp_exit(1);
    }

    let nposix = p.ask_pshm as i32 + p.ask_pmsg as i32 + p.ask_psem as i32;
    if nposix > 0 && p.name.is_none() {
        im::warnx("name is required for POSIX IPC");
        im::tryhelp_exit(1);
    }

    let name = p.name.clone().unwrap_or_default();

    if p.ask_shm {
        match im::create_shm(p.size, p.permission) {
            Ok(id) => {
                let mut b = b"Shared memory id: ".to_vec();
                b.extend_from_slice(id.to_string().as_bytes());
                b.push(b'\n');
                im::stdout_write_bytes(&b);
            }
            Err(e) => im::err_errno(1, "create share memory failed", e),
        }
    }

    if p.ask_pshm {
        if let Err(e) = im::create_posix_shm(&name, p.size, p.permission) {
            im::err_errno(1, "create POSIX shared memory failed", e);
        }
    }

    if p.ask_msg {
        match im::create_msg(p.permission) {
            Ok(id) => {
                let mut b = b"Message queue id: ".to_vec();
                b.extend_from_slice(id.to_string().as_bytes());
                b.push(b'\n');
                im::stdout_write_bytes(&b);
            }
            Err(e) => im::err_errno(1, "create message queue failed", e),
        }
    }

    if p.ask_pmsg {
        if let Err(e) = im::create_posix_msg(&name, p.permission) {
            im::err_errno(1, "create POSIX message queue failed", e);
        }
    }

    if p.ask_sem {
        match im::create_sem(p.nsems, p.permission) {
            Ok(id) => {
                let mut b = b"Semaphore id: ".to_vec();
                b.extend_from_slice(id.to_string().as_bytes());
                b.push(b'\n');
                im::stdout_write_bytes(&b);
            }
            Err(e) => im::err_errno(1, "create semaphore failed", e),
        }
    }

    if p.ask_psem {
        if let Err(e) = im::create_posix_sem(&name, p.permission) {
            im::err_errno(1, "create POSIX semaphore failed", e);
        }
    }

    im::close_stdout_or_exit(0);
}
