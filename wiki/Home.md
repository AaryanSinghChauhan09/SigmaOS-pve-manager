# SigmaOS-pve-manager

Virtualization/cluster management plane — nodes, KVM guests, LXC containers, storage, backup jobs (Proxmox-inspired)

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-pve-manager`
- **Depends on:** `SigmaOS-system`
- **Test evidence:** `8 tests: node/guest/storage/backup lifecycle + schedule parsing + backend-delegation; CLI e2e verified`
- **Next milestone:** Live cluster metrics collection, guest migration, HA/HA-manager integration

## Modules

- `manager`
- `model`
- `runner`
- `state`

## Overview

Virtualization/cluster management plane — nodes, KVM guests, LXC containers,
storage resources, and scheduled backup jobs.

- **Category:** System Services
- **Engine:** virtualization management (Proxmox-inspired scope)
- **Tier:** 2
- **Language:** Rust
- **Provides:** `sigmaos-pve-manager`

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## What it does

- **Nodes** — register hypervisor hosts with CPU/mem specs, online/offline/
  maintenance status, local-node metrics refresh (`/proc/stat`, `/proc/meminfo`).
- **Guests** — VMIDs auto-allocated cluster-wide; KVM (`qm`) and LXC (`pct`)
  guests with cpus/mem/disk/storage/template; power actions
  start/stop/shutdown/reboot delegated to the hypervisor backend.
- **Storage** — dir/zfs/lvm/nfs resources per node with content flags
  (images/rootdir/backup/iso) and usage tracking (clamped).
- **Backups** — scheduled jobs (`daily HH:MM`, `weekly D HH:MM`, `every Nh`),
  per-VMID or all-guests targeting, `vzdump`-delegated execution with
  last-run status recording.
- **State** — atomic JSON persistence under `/var/lib/pve-manager`
  (`--state-dir`/`SIGMAOS_PVE_STATE` override).

## CLI

```sh
sigmaos-pve-manager status
sigmaos-pve-manager add-node pve1 --cpus 8 --mem-mb 32768 --local
sigmaos-pve-manager list-nodes | node-status NAME STATUS | metrics NAME
sigmaos-pve-manager add-guest NAME KIND NODE STORAGE TEMPLATE [--cpus N --mem-mb N --disk-gb N]
sigmaos-pve-manager list-guests | guest-status VMID | guest-action VMID ACTION | remove-guest VMID
sigmaos-pve-manager add-storage ID NODE PATH --kind KIND --total-gb N
sigmaos-pve-manager list-storage | storage-usage ID USED_GB
sigmaos-pve-manager add-backup ID STORAGE "daily 02:00" [--vmids 100,101] [--compress zstd]
sigmaos-pve-manager list-backups | run-backup ID | remove-backup ID
sigmaos-pve-manager --json <any command>
```

## Architecture

`model.rs` (Node/Guest/Storage/BackupJob/State) · `state.rs` (atomic JSON) ·
`runner.rs` (`Runner` trait: `SysRunner` shells `qm`/`pct`/`vzdump` + reads
`/proc`; `RecordingRunner` for tests) · `manager.rs` (`PveManager<R>`) ·
`main.rs` (clap CLI).

## Honest limits

- Requires `qm`/`pct`/`vzdump` on PATH for live guest/backup actions; without
  them the manager records state but reports `MissingBackend` — it does not
  fake hypervisor calls.
- No live migration, HA, or clustered quorum yet; single-node view with
  cluster-wide VMID allocation.
- Metrics are local-node `/proc` samples only.

## Build & Test

```sh
cargo build && cargo test   # 8 tests
cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

## License

GPL-3.0-or-later — see [LICENSE](../LICENSE).

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-pve-manager)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
