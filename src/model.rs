//! Cluster/guest/storage/backup model — virtualization management plane.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Node (hypervisor host) state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeStatus {
    /// Online and accepting guests.
    Online,
    /// Offline/unreachable.
    Offline,
    /// Maintenance mode.
    Maintenance,
}

/// A cluster node.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    /// Node name (e.g. "pve1").
    pub name: String,
    /// Status.
    pub status: NodeStatus,
    /// CPU count.
    pub cpus: u32,
    /// Memory MB.
    pub mem_mb: u64,
    /// Whether this node is the local one.
    #[serde(default)]
    pub local: bool,
}

/// Guest type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GuestKind {
    /// KVM virtual machine.
    Kvm,
    /// LXC container.
    Lxc,
}

impl GuestKind {
    /// CLI name.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Kvm => "qemu",
            Self::Lxc => "lxc",
        }
    }
    /// Parse CLI name.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "qemu" | "kvm" | "vm" => Some(Self::Kvm),
            "lxc" | "ct" | "container" => Some(Self::Lxc),
            _ => None,
        }
    }
}

/// Guest power state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GuestStatus {
    /// Running.
    Running,
    /// Stopped.
    Stopped,
    /// Paused.
    Paused,
}

/// A VM or LXC container.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Guest {
    /// VMID (unique cluster-wide).
    pub vmid: u32,
    /// Display name.
    pub name: String,
    /// Kind.
    pub kind: GuestKind,
    /// Host node.
    pub node: String,
    /// Power state.
    pub status: GuestStatus,
    /// vCPUs.
    pub cpus: u32,
    /// Memory MB.
    pub mem_mb: u64,
    /// Root disk GB.
    pub disk_gb: u32,
    /// Primary storage id.
    pub storage: String,
    /// OS template/distro label.
    pub template: String,
}

/// Storage type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StorageKind {
    /// Directory storage.
    Dir,
    /// ZFS pool.
    Zfs,
    /// Btrfs subvolume pool.
    Btrfs,
    /// LVM volume group.
    Lvm,
    /// NFS share.
    Nfs,
    /// Other.
    Other,
}

/// Cluster quorum summary across registered nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuorumSummary {
    /// Total registered nodes.
    pub total_nodes: usize,
    /// Nodes currently `Online`.
    pub online_nodes: usize,
    /// Whether `online_nodes * 2 > total_nodes`.
    pub quorate: bool,
}

/// A storage resource on a node.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Storage {
    /// Storage id.
    pub id: String,
    /// Node name.
    pub node: String,
    /// Type.
    pub kind: StorageKind,
    /// Mount/path.
    pub path: String,
    /// Total GB.
    pub total_gb: u64,
    /// Used GB.
    pub used_gb: u64,
    /// Enabled for VM disks.
    #[serde(default = "yes")]
    pub content_images: bool,
    /// Enabled for container disks.
    #[serde(default = "yes")]
    pub content_rootdir: bool,
    /// Enabled for backups.
    #[serde(default = "yes")]
    pub content_backup: bool,
    /// Enabled for ISOs.
    #[serde(default)]
    pub content_iso: bool,
}

fn yes() -> bool {
    true
}

/// Backup schedule kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Schedule {
    /// Daily at HH:MM.
    Daily { hour: u32, minute: u32 },
    /// Weekly on weekday (0=Sun) at HH:MM.
    Weekly {
        weekday: u32,
        hour: u32,
        minute: u32,
    },
    /// Every N hours.
    EveryHours(u32),
}

/// A backup job.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupJob {
    /// Job id.
    pub id: String,
    /// Target storage id.
    pub storage: String,
    /// Schedule.
    pub schedule: Schedule,
    /// VMIDs covered (empty = all guests).
    pub vmids: Vec<u32>,
    /// Compression mode.
    pub compress: String,
    /// Enabled.
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Last run unix time (0 = never).
    #[serde(default)]
    pub last_run: u64,
    /// Last run result.
    #[serde(default)]
    pub last_result: String,
}

/// HA (high-availability) policy for a guest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum HaPolicy {
    /// No HA — guest is not managed by HA.
    #[default]
    Ignore,
    /// Restart the guest on node failure.
    Restart,
    /// Fence (stop) the guest on node failure.
    Fence,
}

/// HA state for a managed guest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HaResource {
    /// Guest vmid.
    pub vmid: u32,
    /// Policy.
    pub policy: HaPolicy,
    /// The node HA wants the guest on (may differ from current node).
    pub target_node: String,
}

/// Whole cluster state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    /// Nodes.
    pub nodes: Vec<Node>,
    /// Guests.
    pub guests: Vec<Guest>,
    /// Storages.
    pub storages: Vec<Storage>,
    /// Backup jobs.
    pub backups: Vec<BackupJob>,
    /// Next VMID hint.
    pub next_vmid: u32,
    /// Extra per-node metrics cache.
    #[serde(default)]
    pub metrics: BTreeMap<String, NodeMetrics>,
    /// HA resource policies.
    #[serde(default)]
    pub ha_resources: Vec<HaResource>,
}

/// Point-in-time node metrics.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NodeMetrics {
    /// CPU usage percent (0-100).
    pub cpu_pct: f64,
    /// Memory used MB.
    pub mem_used_mb: u64,
    /// Memory total MB.
    pub mem_total_mb: u64,
    /// Root fs used percent.
    pub root_used_pct: f64,
}

impl State {
    /// Find node.
    pub fn node(&self, name: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.name == name)
    }
    /// Find guest by vmid.
    pub fn guest(&self, vmid: u32) -> Option<&Guest> {
        self.guests.iter().find(|g| g.vmid == vmid)
    }
    /// Find storage.
    pub fn storage(&self, id: &str) -> Option<&Storage> {
        self.storages.iter().find(|s| s.id == id)
    }
    /// Find backup job.
    pub fn backup(&self, id: &str) -> Option<&BackupJob> {
        self.backups.iter().find(|b| b.id == id)
    }
    /// Find HA resource for a vmid.
    pub fn ha_resource(&self, vmid: u32) -> Option<&HaResource> {
        self.ha_resources.iter().find(|h| h.vmid == vmid)
    }
}
