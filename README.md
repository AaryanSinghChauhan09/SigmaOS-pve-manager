# SigmaOS-pve-manager

Virtualization/cluster management plane — nodes, KVM guests, LXC containers, storage, backup jobs (Proxmox-inspired)

- **Category:** System Services
- **Engine:** pve-manager
- **Tier:** 2
- **Language:** Rust
- **Provides:** `sigmaos-pve-manager`

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## Build & Test

```sh
cargo build
cargo test
```

## Contract

This component declares its interface in `COMPONENT.toml`:

- `provides` — capabilities other components may depend on
- `depends_on` — component names this component requires

## License

GPL-3.0-or-later — see [LICENSE](LICENSE).
