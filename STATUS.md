# SigmaOS-pve-manager — Status

> **Last Inspected:** 2026-12-25 | **Component ID:** `sigmaos-pve-manager` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** Virtualization/cluster management plane — nodes, KVM guests, LXC containers, storage, backup jobs (Proxmox-inspired)
- **Working State**: Working — CLI verified end-to-end on fixture state
- **Declared Maturity**: Beta
- **Test Evidence**: 8 tests green (node/guest/storage/backup lifecycle, schedule parsing, backend delegation); CLI smoke-tested (add-node/storage/guest/backup, --json)
- **Next Milestone**: live cluster metrics, guest migration, HA/quorum, web UI
- **CI Workflows**: Not yet — candidate for `cargo test` matrix
- **Git State**: Local commit; GitHub repo creation pending (rate limit)

## 2. What's implemented

Nodes + status + local metrics · guests (VMID alloc, qm/pct delegation) ·
storage resources + usage · backup jobs (schedule model + vzdump delegation,
last-run recording) · atomic JSON state · loginctl-style `--json` CLI.

## 3. Architecture

`model`/`state`/`runner`/`manager` modules; `Runner` trait isolates hypervisor
binaries (`qm`/`pct`/`vzdump`) and `/proc` sampling from test doubles.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Beta`
- **Next milestone:** Live cluster metrics collection, guest migration, HA/HA-manager integration
- **Test evidence:** 8 tests: node/guest/storage/backup lifecycle + schedule parsing + backend-delegation; CLI e2e verified
- Declared next milestone: Live cluster metrics collection, guest migration, HA/HA-manager integration
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
