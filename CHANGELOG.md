# Changelog — SigmaOS-pve-manager

All notable changes to this component are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/); versions are
rolling (no tags — see fleet release policy).

## [Unreleased]

## [Unreleased]

### Added
- **Guest migration** (`migrate_guest`): moves a guest record to a target node;
  delegates to `qm migrate` (KVM) / `pct migrate` (LXC); online live-migration
  flag for running KVM guests; guards: offline target node, same-node no-op,
  missing backend binary.
- **HA policy** (`set_ha_policy`, `remove_ha_resource`, `ha_resources`):
  per-guest HA policy (ignore/restart/fence) persisted in cluster state;
  migration automatically syncs `target_node` on HA resources.
- **Root-fs metrics**: `Runner::root_fs_used_pct()` via `df -k /`;
  `refresh_metrics` now populates `NodeMetrics::root_used_pct`.
- **CLI subcommands**: `migrate-guest [--online]`, `ha-set`, `ha-remove`,
  `ha-list`; all support `--json`.
- 8 new AAA unit tests covering all new paths; total now 17 lib + 1 integration.

### Added (initial scaffold)
- Repository onboarded to fleet standard (manifest contract, docs, CI).
