# SigmaOS-ipcmk

ipcmk(1)-compatible IPC resource creator: SysV shm/msg/sem via shmget/msgget/semget with random keys, POSIX shm_open/mq_open/sem_open, ul_parse_size suffix engine, strtos32 range check, octal mode parsing (util-linux ipcmk port)

## Overview

`SigmaOS-ipcmk` — ipcmk(1)-compatible IPC resource creator: SysV shm/msg/sem via shmget/msgget/semget with random keys, POSIX shm_open/mq_open/sem_open, ul_parse_size suffix engine, strtos32 range check, octal mode parsing (util-linux ipcmk port). It follows the fleet-wide
engineering principles: single responsibility, fail-fast errors, secure
defaults, AAA-tested code, and SigmaOS identity only.

## Component Contract

See `COMPONENT.toml` for the machine-readable contract (`provides`,
`depends_on`, maturity). See `AGENTS.md` for agent/contributor rules.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry
