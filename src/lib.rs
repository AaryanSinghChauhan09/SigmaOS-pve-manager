//! SigmaOS-pve-manager — virtualization/cluster management plane.
//!
//! Nodes, KVM/LXC guests, storage resources, and scheduled backup jobs.
//! Guest control delegates to `qm`/`pct`/`vzdump` via the `Runner`
//! abstraction; state persists as atomic JSON.
#![forbid(unsafe_code)]

pub mod manager;
pub mod model;
pub mod runner;
pub mod state;

pub use manager::{parse_schedule, GuestSpec, ManagerError, PveManager};
pub use model::{
    BackupJob, Guest, GuestKind, GuestStatus, HaPolicy, HaResource, Node, NodeMetrics, NodeStatus,
    QuorumSummary, Schedule, State, Storage, StorageKind,
};
pub use runner::{ProcOutput, RecordingRunner, Runner, RunnerError, SysRunner};
pub use state::StateStore;
