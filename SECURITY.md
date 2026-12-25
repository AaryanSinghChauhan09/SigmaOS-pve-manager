# Security Policy — SigmaOS-pve-manager

## Reporting

Report suspected vulnerabilities privately to the repository maintainers via
GitHub Security Advisories on `AaryanSinghChauhan09/SigmaOS-pve-manager`.
Do not open public issues for unpatched security bugs.

## Scope

This component manages virtualized guests and cluster state. Guest escape,
unauthorized cluster operations, and insecure state-file permissions are in
scope.

## Practices

- No hardcoded secrets; credentials via env vars or the SigmaOS secret manager.
- Secure defaults: fail closed on invalid state, least-privilege state files, atomic writes.
- `#![forbid(unsafe_code)]` enforced at crate root.
