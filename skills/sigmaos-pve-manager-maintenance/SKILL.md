---
name: sigmaos-pve-manager-maintenance
description: Maintenance rules, current status, competitor gap analysis, and verification gates for SigmaOS-pve-manager.
---

# SigmaOS-pve-manager — Component Maintenance Skill

Use this skill whenever modifying `SigmaOS-pve-manager` code, tests, manifests, or documentation.

## 1. Component Identity

| Field | Value |
|-------|-------|
| **Name** | `SigmaOS-pve-manager` |
| **Kebab** | `pve-manager` |
| **Description** | Virtualization/cluster management plane — nodes, KVM guests, LXC containers, storage, backup jobs (Proxmox-inspired) |
| **Version** | 0.1.0 |
| **Kind** | component |
| **Category** | System Services |
| **Language** | rust |
| **License** | GPL-3.0-or-later |
| **Tier** | Tier 2 |
| **Provides** | "sigmaos-pve-manager" |
| **Depends on** | "SigmaOS-system" |

## 2. Current Status

- **Working State:** Working — CLI & library verified (`StorageKind::Btrfs`, `cluster_quorum`, nodes, KVM/LXC guests, backups)
- **Maturity:** Beta
- **Test Evidence:** `10` tests green (`9` lib + `1` integration; node/guest/storage/Btrfs/quorum/backup lifecycle, schedule parsing, backend delegation)
- **Next Milestone:** Live multi-node QEMU/ZFS/Btrfs daemon wiring and guest migration
- **CI Workflows:** `.github/workflows/ci.yml`
- **Git State:** `main` synced with `origin/main`

## 3. Rules & Guidelines

### 3.1 Non-Negotiable Directives (all SigmaOS repos)

- **SigmaOS Identity Only:** No upstream distro names, trademarks, or project references in shipped code, CLI output, comments, or UI strings. Internal skills and gap matrices may name competitors for benchmarking only.
- **No Demo, No Stub:** Every scaffold, `todo!()`, `unimplemented!()`, or dummy output must be real, tested, production-ready code before the work is considered done.
- **No Unsafe Code:** Rust crates enforce `#![forbid(unsafe_code)]` at the crate root. Exceptions only for kernel/driver/FFI crates with explicit, justified, reviewed `unsafe` blocks.
- **GPL-3.0-or-later:** All SigmaOS components carry `GPL-3.0-or-later`. Never introduce an incompatible license or strip license headers.
- **Zero Hardcoded Secrets:** No API keys, tokens, passwords, or private keys in source, configuration files, or logs. Use environment variables or `SigmaOS-secret-manager`.

### 3.2 Component-Specific Rules

### System Services & Debian Engineering Principles
- **Init Agnostic:** Support swappable init backends (systemd, OpenRC, runit, s6) via `COMPONENT.toml` contracts.
- **Service Isolation:** Each service runs in its own process group with least-privilege defaults.
- **Dependency Ordering:** Declare service start/stop ordering explicitly; no implicit coupling.
- **Health Checks & Quorum:** Expose deterministic status/quorum checks and validate pool capacities before provisioning.
- **SOLID, GRASP & Systems Discipline:** Single Responsibility, Open/Closed, Interface Segregation, Separation of Mechanism & Policy, Law of Demeter, CQS/CQRS, Gall's Law, Power of Ten, Boy Scout Rule, Atomic Operations, Fail-Fast, and FIRST + AAA tests.

### 3.3 Build & Test Commands

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```

## 4. Competitor Gap Analysis

Compare this component against open-source operating system equivalents. Never surface competitor names in shipped code or UI — use them only in internal skills, gap matrices, and wiki benchmarks.

| Competitor OS | Equivalent Feature | SigmaOS Status | Gap | Action |
|---------------|-------------------|----------------|-----|--------|
| systemd | Unit management, dependency ordering | SigmaOS-systemd exists | Full systemd unit parity | Verify dependency ordering & enablement links |
| OpenRC / runit / s6 | Swappable init contracts | Planned | No init abstraction layer | Add swappable init contracts in COMPONENT.toml |

## 5. Verification Gate (before any commit)

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```

For `[contract]` (`provides` / `depends_on`) changes, also run:
```sh
make verify   # in sigmaos-work/SigmaOS/
```

## 6. Fleet Sync Requirements

- Keep `COMPONENT.toml` truthful: `description` must not be a placeholder, `provides` and `depends_on` must be accurate.
- Keep `AGENTS.md` current — must reference this skill and build/test commands.
- Keep `tools-sigmaos.sh` functional (`info`, `test`, `build`, `check`, `status` commands).
- Keep `wiki/` free of `$comp` placeholders; sync to GitHub Wiki (`SigmaOS.wiki.git`).
- Keep `STATUS.md` dated and accurate.
- Run `make verify` in `sigmaos-work/SigmaOS/` when `[contract]` fields change.

## 7. How to Apply This Skill

AI agents must load this skill before modifying `SigmaOS-pve-manager`:

```
Load: ~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md
Load: ~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md
Load: .agents/skills/sigmaos-pve-manager-maintenance/SKILL.md
Load: skills/sigmaos-pve-manager-maintenance/SKILL.md   (alternate path)
```

For domain-specific rules (Debian packaging, kernel development, desktop GUI, network protocols, security/auth, storage/filesystem), also load the matching domain skill from `~/.agents/skills/`.
