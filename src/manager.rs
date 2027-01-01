//! PveManager — cluster/node/guest/storage/backup operations.

use crate::model::{
    BackupJob, Guest, GuestKind, GuestStatus, HaPolicy, HaResource, Node, NodeMetrics, NodeStatus,
    QuorumSummary, Schedule, State, Storage, StorageKind,
};
use crate::runner::{now, Runner};
use crate::state::StateStore;
use std::io;
use std::path::PathBuf;
use thiserror::Error;

/// Manager errors.
#[derive(Debug, Error)]
pub enum ManagerError {
    /// Io.
    #[error("io: {0}")]
    Io(#[from] io::Error),
    /// State.
    #[error("state: {0}")]
    State(String),
    /// Not found.
    #[error("not found: {0}")]
    NotFound(String),
    /// Conflict/invalid.
    #[error("invalid: {0}")]
    Invalid(String),
    /// Runner.
    #[error("runner: {0}")]
    Runner(String),
    /// Missing backend binary (qm/pct/vzdump).
    #[error("missing backend: {0}")]
    MissingBackend(String),
}

/// Guest registration spec.
#[derive(Debug, Clone)]
pub struct GuestSpec {
    /// Name.
    pub name: String,
    /// Kind.
    pub kind: GuestKind,
    /// Node.
    pub node: String,
    /// vCPUs.
    pub cpus: u32,
    /// Memory MB.
    pub mem_mb: u64,
    /// Disk GB.
    pub disk_gb: u32,
    /// Storage id.
    pub storage: String,
    /// Template label.
    pub template: String,
}

/// The management service.
pub struct PveManager<R: Runner> {
    store: StateStore,
    runner: R,
}

impl<R: Runner> PveManager<R> {
    /// New manager.
    pub fn new(dir: impl Into<PathBuf>, runner: R) -> Self {
        Self {
            store: StateStore::new(dir),
            runner,
        }
    }

    fn load(&self) -> Result<State, ManagerError> {
        self.store
            .load()
            .map_err(|e| ManagerError::State(e.to_string()))
    }
    fn save(&self, s: &State) -> Result<(), ManagerError> {
        self.store
            .save(s)
            .map_err(|e| ManagerError::State(e.to_string()))
    }

    // ---- nodes ----

    /// Register a node.
    pub fn add_node(
        &self,
        name: &str,
        cpus: u32,
        mem_mb: u64,
        local: bool,
    ) -> Result<Node, ManagerError> {
        let mut s = self.load()?;
        if s.node(name).is_some() {
            return Err(ManagerError::Invalid(format!("node exists: {name}")));
        }
        let n = Node {
            name: name.into(),
            status: NodeStatus::Online,
            cpus,
            mem_mb,
            local,
        };
        s.nodes.push(n.clone());
        self.save(&s)?;
        Ok(n)
    }

    /// List nodes.
    pub fn nodes(&self) -> Result<Vec<Node>, ManagerError> {
        Ok(self.load()?.nodes)
    }

    /// Set node status.
    pub fn set_node_status(&self, name: &str, st: NodeStatus) -> Result<(), ManagerError> {
        let mut s = self.load()?;
        let n = s
            .nodes
            .iter_mut()
            .find(|n| n.name == name)
            .ok_or_else(|| ManagerError::NotFound(format!("node {name}")))?;
        n.status = st;
        self.save(&s)
    }

    /// Evaluate cluster quorum (`online_nodes * 2 > total_nodes`).
    pub fn cluster_quorum(&self) -> Result<QuorumSummary, ManagerError> {
        let s = self.load()?;
        let total_nodes = s.nodes.len();
        let online_nodes = s
            .nodes
            .iter()
            .filter(|n| n.status == NodeStatus::Online)
            .count();
        Ok(QuorumSummary {
            total_nodes,
            online_nodes,
            quorate: online_nodes * 2 > total_nodes,
        })
    }

    /// Refresh metrics for a node (cpu/mem sampling on local node).
    pub fn refresh_metrics(&self, name: &str) -> Result<NodeMetrics, ManagerError> {
        let s = self.load()?;
        let node = s
            .node(name)
            .ok_or_else(|| ManagerError::NotFound(format!("node {name}")))?
            .clone();
        if !node.local {
            return Err(ManagerError::Invalid(
                "metrics only available for local node".into(),
            ));
        }
        let mut m = NodeMetrics {
            mem_total_mb: node.mem_mb,
            ..Default::default()
        };
        if let Some((total_kb, avail_kb)) = self.runner.meminfo() {
            m.mem_total_mb = total_kb / 1024;
            m.mem_used_mb = (total_kb - avail_kb) / 1024;
        }
        if let Some((t1, i1)) = self.runner.cpu_sample() {
            std::thread::sleep(std::time::Duration::from_millis(50));
            if let Some((t2, i2)) = self.runner.cpu_sample() {
                let dt = t2.saturating_sub(t1);
                let di = i2.saturating_sub(i1);
                if dt > 0 {
                    m.cpu_pct = ((dt - di) as f64 / dt as f64 * 1000.0).round() / 10.0;
                }
            }
        }
        if let Some(pct) = self.runner.root_fs_used_pct() {
            m.root_used_pct = pct;
        }
        let mut s2 = s;
        s2.metrics.insert(name.to_string(), m.clone());
        self.save(&s2)?;
        Ok(m)
    }

    // ---- guests ----

    /// Register a guest (VM or CT) from a spec.
    pub fn add_guest(&self, spec: &GuestSpec) -> Result<Guest, ManagerError> {
        let mut s = self.load()?;
        if s.node(&spec.node).is_none() {
            return Err(ManagerError::NotFound(format!("node {}", spec.node)));
        }
        if s.storage(&spec.storage).is_none() {
            return Err(ManagerError::NotFound(format!("storage {}", spec.storage)));
        }
        if s.guests.iter().any(|g| g.name == spec.name) {
            return Err(ManagerError::Invalid(format!(
                "guest name exists: {}",
                spec.name
            )));
        }
        let vmid = s.next_vmid.max(100);
        s.next_vmid = vmid + 1;
        let g = Guest {
            vmid,
            name: spec.name.clone(),
            kind: spec.kind,
            node: spec.node.clone(),
            status: GuestStatus::Stopped,
            cpus: spec.cpus,
            mem_mb: spec.mem_mb,
            disk_gb: spec.disk_gb,
            storage: spec.storage.clone(),
            template: spec.template.clone(),
        };
        s.guests.push(g.clone());
        self.save(&s)?;
        Ok(g)
    }

    /// List guests.
    pub fn guests(&self) -> Result<Vec<Guest>, ManagerError> {
        Ok(self.load()?.guests)
    }

    /// Guest by vmid.
    pub fn guest(&self, vmid: u32) -> Result<Guest, ManagerError> {
        self.load()?
            .guest(vmid)
            .cloned()
            .ok_or_else(|| ManagerError::NotFound(format!("guest {vmid}")))
    }

    /// Remove guest record (does not destroy on hypervisor — caller uses backend).
    pub fn remove_guest(&self, vmid: u32) -> Result<(), ManagerError> {
        let mut s = self.load()?;
        if !s.guests.iter().any(|g| g.vmid == vmid) {
            return Err(ManagerError::NotFound(format!("guest {vmid}")));
        }
        s.guests.retain(|g| g.vmid != vmid);
        self.save(&s)
    }

    /// Power action on a guest: start|stop|reboot|shutdown.
    /// Delegates to `qm`/`pct` when available; updates recorded state.
    pub fn guest_action(&self, vmid: u32, action: &str) -> Result<Guest, ManagerError> {
        let mut s = self.load()?;
        let idx = s
            .guests
            .iter()
            .position(|g| g.vmid == vmid)
            .ok_or_else(|| ManagerError::NotFound(format!("guest {vmid}")))?;
        let g = s.guests[idx].clone();
        let bin = match g.kind {
            GuestKind::Kvm => "qm",
            GuestKind::Lxc => "pct",
        };
        if !self.runner.has_binary(bin) {
            return Err(ManagerError::MissingBackend(bin.into()));
        }
        let arg = match action {
            "start" | "boot" => "start",
            "stop" => "stop",
            "shutdown" => "shutdown",
            "reboot" | "reset" => "reboot",
            _ => return Err(ManagerError::Invalid(format!("bad action {action}"))),
        };
        let out = self
            .runner
            .exec(&[bin.into(), arg.into(), vmid.to_string()])
            .map_err(|e| ManagerError::Runner(e.to_string()))?;
        if out.code != 0 {
            return Err(ManagerError::Runner(format!(
                "{bin} {arg} {vmid}: {}",
                out.stderr.trim()
            )));
        }
        let new_status = match action {
            "start" | "boot" => GuestStatus::Running,
            "stop" => GuestStatus::Stopped,
            "shutdown" => GuestStatus::Stopped,
            "reboot" | "reset" => GuestStatus::Running,
            _ => s.guests[idx].status,
        };
        s.guests[idx].status = new_status;
        let g2 = s.guests[idx].clone();
        self.save(&s)?;
        Ok(g2)
    }

    // ---- storage ----

    /// Register storage.
    pub fn add_storage(
        &self,
        id: &str,
        node: &str,
        kind: StorageKind,
        path: &str,
        total_gb: u64,
    ) -> Result<Storage, ManagerError> {
        let mut s = self.load()?;
        if s.node(node).is_none() {
            return Err(ManagerError::NotFound(format!("node {node}")));
        }
        if s.storage(id).is_some() {
            return Err(ManagerError::Invalid(format!("storage exists: {id}")));
        }
        let st = Storage {
            id: id.into(),
            node: node.into(),
            kind,
            path: path.into(),
            total_gb,
            used_gb: 0,
            content_images: true,
            content_rootdir: true,
            content_backup: true,
            content_iso: false,
        };
        s.storages.push(st.clone());
        self.save(&s)?;
        Ok(st)
    }

    /// List storages.
    pub fn storages(&self) -> Result<Vec<Storage>, ManagerError> {
        Ok(self.load()?.storages)
    }

    /// Update storage usage (manual or scanned).
    pub fn set_storage_usage(&self, id: &str, used_gb: u64) -> Result<(), ManagerError> {
        let mut s = self.load()?;
        let st = s
            .storages
            .iter_mut()
            .find(|x| x.id == id)
            .ok_or_else(|| ManagerError::NotFound(format!("storage {id}")))?;
        st.used_gb = used_gb.min(st.total_gb);
        self.save(&s)
    }

    // ---- backups ----

    /// Create a backup job.
    pub fn add_backup(
        &self,
        id: &str,
        storage: &str,
        schedule: Schedule,
        vmids: Vec<u32>,
        compress: &str,
    ) -> Result<BackupJob, ManagerError> {
        let mut s = self.load()?;
        if s.storage(storage).is_none() {
            return Err(ManagerError::NotFound(format!("storage {storage}")));
        }
        if s.backup(id).is_some() {
            return Err(ManagerError::Invalid(format!("backup exists: {id}")));
        }
        for v in &vmids {
            if s.guest(*v).is_none() {
                return Err(ManagerError::NotFound(format!("guest {v}")));
            }
        }
        let b = BackupJob {
            id: id.into(),
            storage: storage.into(),
            schedule,
            vmids,
            compress: compress.into(),
            enabled: true,
            last_run: 0,
            last_result: String::new(),
        };
        s.backups.push(b.clone());
        self.save(&s)?;
        Ok(b)
    }

    /// List backup jobs.
    pub fn backups(&self) -> Result<Vec<BackupJob>, ManagerError> {
        Ok(self.load()?.backups)
    }

    /// Run a backup job now: delegates to `vzdump` per guest (or all).
    pub fn run_backup(&self, id: &str) -> Result<Vec<u32>, ManagerError> {
        let mut s = self.load()?;
        let idx = s
            .backups
            .iter()
            .position(|b| b.id == id)
            .ok_or_else(|| ManagerError::NotFound(format!("backup {id}")))?;
        if !s.backups[idx].enabled {
            return Err(ManagerError::Invalid("backup job disabled".into()));
        }
        if !self.runner.has_binary("vzdump") {
            return Err(ManagerError::MissingBackend("vzdump".into()));
        }
        let job = s.backups[idx].clone();
        let targets: Vec<u32> = if job.vmids.is_empty() {
            s.guests.iter().map(|g| g.vmid).collect()
        } else {
            job.vmids.clone()
        };
        let mut done = Vec::new();
        let mut failures = Vec::new();
        for vmid in &targets {
            let out = self.runner.exec(&[
                "vzdump".into(),
                vmid.to_string(),
                "--storage".into(),
                job.storage.clone(),
                "--compress".into(),
                job.compress.clone(),
            ]);
            match out {
                Ok(o) if o.code == 0 => done.push(*vmid),
                Ok(o) => failures.push(format!("{vmid}: {}", o.stderr.trim())),
                Err(e) => failures.push(format!("{vmid}: {e}")),
            }
        }
        s.backups[idx].last_run = now();
        s.backups[idx].last_result = if failures.is_empty() {
            format!("ok ({} guests)", done.len())
        } else {
            format!("partial: {} failed", failures.len())
        };
        self.save(&s)?;
        if failures.is_empty() {
            Ok(done)
        } else {
            Err(ManagerError::Runner(format!(
                "backup partial: {}",
                failures.join("; ")
            )))
        }
    }

    /// Delete backup job.
    pub fn remove_backup(&self, id: &str) -> Result<(), ManagerError> {
        let mut s = self.load()?;
        if !s.backups.iter().any(|b| b.id == id) {
            return Err(ManagerError::NotFound(format!("backup {id}")));
        }
        s.backups.retain(|b| b.id != id);
        self.save(&s)
    }

    // ---- migration ----

    /// Migrate a guest to a different node.
    ///
    /// For a running KVM guest this triggers live migration via `qm migrate`.
    /// For stopped guests or LXC containers it uses offline migration via
    /// `qm migrate --offline` / `pct migrate`. The target node must be
    /// `Online` in the cluster registry. After a successful backend call the
    /// guest's recorded node is updated.
    pub fn migrate_guest(
        &self,
        vmid: u32,
        target_node: &str,
        online: bool,
    ) -> Result<Guest, ManagerError> {
        let mut s = self.load()?;
        // Validate target node exists and is online.
        let tnode = s
            .node(target_node)
            .ok_or_else(|| ManagerError::NotFound(format!("node {target_node}")))?;
        if tnode.status != NodeStatus::Online {
            return Err(ManagerError::Invalid(format!(
                "target node {target_node} is not online"
            )));
        }
        let idx = s
            .guests
            .iter()
            .position(|g| g.vmid == vmid)
            .ok_or_else(|| ManagerError::NotFound(format!("guest {vmid}")))?;
        let g = s.guests[idx].clone();
        if g.node == target_node {
            return Err(ManagerError::Invalid(format!(
                "guest {vmid} is already on {target_node}"
            )));
        }
        let bin = match g.kind {
            GuestKind::Kvm => "qm",
            GuestKind::Lxc => "pct",
        };
        if !self.runner.has_binary(bin) {
            return Err(ManagerError::MissingBackend(bin.into()));
        }
        // Build migrate args: qm migrate <vmid> <target> [--online]
        // pct migrate <vmid> <target> (always offline)
        let mut argv: Vec<String> = vec![
            bin.into(),
            "migrate".into(),
            vmid.to_string(),
            target_node.into(),
        ];
        if online && g.kind == GuestKind::Kvm && g.status == GuestStatus::Running {
            argv.push("--online".into());
        }
        let out = self
            .runner
            .exec(&argv)
            .map_err(|e| ManagerError::Runner(e.to_string()))?;
        if out.code != 0 {
            return Err(ManagerError::Runner(format!(
                "{bin} migrate {vmid} {target_node}: {}",
                out.stderr.trim()
            )));
        }
        s.guests[idx].node = target_node.into();
        // Also update HA resource target if managed.
        if let Some(hr) = s.ha_resources.iter_mut().find(|h| h.vmid == vmid) {
            hr.target_node = target_node.into();
        }
        let g2 = s.guests[idx].clone();
        self.save(&s)?;
        Ok(g2)
    }

    // ---- ha ----

    /// Set or update an HA policy for a guest.
    ///
    /// `policy` must be one of: `ignore`, `restart`, `fence`.
    /// The guest must already be registered.
    pub fn set_ha_policy(&self, vmid: u32, policy: HaPolicy) -> Result<HaResource, ManagerError> {
        let mut s = self.load()?;
        let g = s
            .guest(vmid)
            .ok_or_else(|| ManagerError::NotFound(format!("guest {vmid}")))?
            .clone();
        match s.ha_resources.iter_mut().find(|h| h.vmid == vmid) {
            Some(hr) => {
                hr.policy = policy;
            }
            None => {
                s.ha_resources.push(HaResource {
                    vmid,
                    policy,
                    target_node: g.node.clone(),
                });
            }
        }
        let hr = s.ha_resource(vmid).expect("just inserted").clone();
        self.save(&s)?;
        Ok(hr)
    }

    /// Remove an HA resource.
    pub fn remove_ha_resource(&self, vmid: u32) -> Result<(), ManagerError> {
        let mut s = self.load()?;
        if !s.ha_resources.iter().any(|h| h.vmid == vmid) {
            return Err(ManagerError::NotFound(format!("ha-resource {vmid}")));
        }
        s.ha_resources.retain(|h| h.vmid != vmid);
        self.save(&s)
    }

    /// List all HA resources.
    pub fn ha_resources(&self) -> Result<Vec<HaResource>, ManagerError> {
        Ok(self.load()?.ha_resources)
    }

    /// Cluster status summary.
    pub fn status(&self) -> Result<State, ManagerError> {
        self.load()
    }
}

/// Parse schedule spec: `daily HH:MM`, `weekly D HH:MM`, `every Nh`.
pub fn parse_schedule(spec: &str) -> Result<Schedule, String> {
    let parts: Vec<&str> = spec.split_whitespace().collect();
    match parts.as_slice() {
        ["daily", t] => {
            let (h, m) = parse_hm(t)?;
            Ok(Schedule::Daily { hour: h, minute: m })
        }
        ["weekly", d, t] => {
            let wd: u32 = d.parse().map_err(|_| "bad weekday".to_string())?;
            let (h, m) = parse_hm(t)?;
            Ok(Schedule::Weekly {
                weekday: wd,
                hour: h,
                minute: m,
            })
        }
        ["every", n] if n.ends_with('h') => {
            let h: u32 = n
                .trim_end_matches('h')
                .parse()
                .map_err(|_| "bad hours".to_string())?;
            Ok(Schedule::EveryHours(h))
        }
        _ => Err(format!("bad schedule spec: {spec}")),
    }
}

fn parse_hm(t: &str) -> Result<(u32, u32), String> {
    let (h, m) = t.split_once(':').ok_or("need HH:MM")?;
    let h: u32 = h.parse().map_err(|_| "bad hour")?;
    let m: u32 = m.parse().map_err(|_| "bad minute")?;
    if h > 23 || m > 59 {
        return Err("time out of range".into());
    }
    Ok((h, m))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::RecordingRunner;
    fn mgr() -> (tempfile::TempDir, PveManager<RecordingRunner>) {
        let d = tempfile::tempdir().unwrap();
        let m = PveManager::new(d.path().to_path_buf(), RecordingRunner::with_qm_pct());
        (d, m)
    }

    fn seeded() -> (tempfile::TempDir, PveManager<RecordingRunner>) {
        let (d, m) = mgr();
        m.add_node("pve1", 8, 32768, true).unwrap();
        m.add_storage("local", "pve1", StorageKind::Dir, "/var/lib/vz", 500)
            .unwrap();
        (d, m)
    }

    fn spec(name: &str, kind: GuestKind) -> GuestSpec {
        GuestSpec {
            name: name.into(),
            kind,
            node: "pve1".into(),
            cpus: 2,
            mem_mb: 2048,
            disk_gb: 32,
            storage: "local".into(),
            template: "debian".into(),
        }
    }

    #[test]
    fn node_lifecycle() {
        // Arrange
        let (_d, m) = mgr();
        // Act
        let n = m.add_node("n1", 4, 8192, true).unwrap();
        // Assert
        assert_eq!(n.status, NodeStatus::Online);
        m.set_node_status("n1", NodeStatus::Maintenance).unwrap();
        assert_eq!(m.nodes().unwrap()[0].status, NodeStatus::Maintenance);
    }

    #[test]
    fn guest_vmids_increment() {
        // Arrange
        let (_d, m) = seeded();
        // Act
        let a = m.add_guest(&spec("vm1", GuestKind::Kvm)).unwrap();
        let b = m.add_guest(&spec("ct1", GuestKind::Lxc)).unwrap();
        // Assert
        assert_eq!(a.vmid, 100);
        assert_eq!(b.vmid, 101);
        assert_eq!(b.kind, GuestKind::Lxc);
    }

    #[test]
    fn guest_action_delegates_qm() {
        // Arrange
        let (_d, m) = seeded();
        let g = m.add_guest(&spec("vm1", GuestKind::Kvm)).unwrap();
        // Act
        let g2 = m.guest_action(g.vmid, "start").unwrap();
        // Assert
        assert_eq!(g2.status, GuestStatus::Running);
    }

    #[test]
    fn guest_action_fails_without_backend() {
        // Arrange
        let d = tempfile::tempdir().unwrap();
        let m = PveManager::new(d.path().to_path_buf(), RecordingRunner::default());
        m.add_node("n1", 4, 8192, true).unwrap();
        m.add_storage("s", "n1", StorageKind::Dir, "/x", 100)
            .unwrap();
        let g = m
            .add_guest(&GuestSpec {
                name: "v".into(),
                kind: GuestKind::Kvm,
                node: "n1".into(),
                cpus: 1,
                mem_mb: 512,
                disk_gb: 8,
                storage: "s".into(),
                template: "t".into(),
            })
            .unwrap();
        // Act + Assert
        assert!(matches!(
            m.guest_action(g.vmid, "start"),
            Err(ManagerError::MissingBackend(_))
        ));
    }

    #[test]
    fn storage_usage_clamped() {
        // Arrange
        let (_d, m) = seeded();
        // Act
        m.set_storage_usage("local", 9999).unwrap();
        // Assert
        assert_eq!(m.storages().unwrap()[0].used_gb, 500);
    }

    #[test]
    fn backup_job_validates_guests() {
        // Arrange
        let (_d, m) = seeded();
        // Act + Assert — unknown vmid rejected
        assert!(m
            .add_backup(
                "nightly",
                "local",
                Schedule::Daily { hour: 2, minute: 0 },
                vec![999],
                "zstd"
            )
            .is_err());
    }

    #[test]
    fn parse_schedule_specs() {
        // Arrange + Act + Assert
        assert!(matches!(
            parse_schedule("daily 02:30").unwrap(),
            Schedule::Daily {
                hour: 2,
                minute: 30
            }
        ));
        assert!(matches!(
            parse_schedule("weekly 1 03:00").unwrap(),
            Schedule::Weekly { weekday: 1, .. }
        ));
        assert_eq!(parse_schedule("every 6h").unwrap(), Schedule::EveryHours(6));
        assert!(parse_schedule("bogus").is_err());
    }

    #[test]
    fn run_backup_records_result() {
        // Arrange
        let (_d, m) = seeded();
        let g = m.add_guest(&spec("vm1", GuestKind::Kvm)).unwrap();
        m.add_backup(
            "nightly",
            "local",
            Schedule::Daily { hour: 2, minute: 0 },
            vec![g.vmid],
            "zstd",
        )
        .unwrap();
        // Act — RecordingRunner claims vzdump; exec succeeds → job recorded
        let done = m.run_backup("nightly").unwrap();
        // Assert
        assert_eq!(done, vec![g.vmid]);
        let jobs = m.backups().unwrap();
        assert!(jobs[0].last_result.contains("ok"));
        assert!(jobs[0].last_run > 0);
    }

    #[test]
    fn btrfs_storage_and_cluster_quorum_evaluated() {
        // Arrange
        let (_d, m) = seeded();
        m.add_node("pve2", 8, 16384, false).unwrap();
        m.add_node("pve3", 8, 16384, false).unwrap();
        m.add_storage(
            "btrfs-pool",
            "pve2",
            StorageKind::Btrfs,
            "/var/lib/pve/btrfs",
            2000,
        )
        .unwrap();
        m.set_node_status("pve3", NodeStatus::Offline).unwrap();

        // Act
        let q_quorate = m.cluster_quorum().unwrap();
        m.set_node_status("pve2", NodeStatus::Offline).unwrap();
        let q_lost = m.cluster_quorum().unwrap();
        let storages = m.storages().unwrap();

        // Assert
        assert_eq!(q_quorate.total_nodes, 3);
        assert_eq!(q_quorate.online_nodes, 2);
        assert!(q_quorate.quorate);
        assert!(!q_lost.quorate);
        assert!(storages.iter().any(|s| s.kind == StorageKind::Btrfs));
    }

    // ---- migration tests ----

    #[test]
    fn migrate_guest_moves_to_online_node() {
        // Arrange
        let (_d, m) = seeded();
        m.add_node("pve2", 4, 8192, false).unwrap();
        let g = m.add_guest(&spec("vm1", GuestKind::Kvm)).unwrap();
        assert_eq!(g.node, "pve1");

        // Act
        let g2 = m.migrate_guest(g.vmid, "pve2", false).unwrap();

        // Assert — guest is now on pve2
        assert_eq!(g2.node, "pve2");
        let listed = m.guests().unwrap();
        assert_eq!(listed[0].node, "pve2");
    }

    #[test]
    fn migrate_guest_rejects_same_node() {
        // Arrange
        let (_d, m) = seeded();
        let g = m.add_guest(&spec("vm1", GuestKind::Kvm)).unwrap();

        // Act + Assert — same node is a no-op error
        assert!(matches!(
            m.migrate_guest(g.vmid, "pve1", false),
            Err(ManagerError::Invalid(_))
        ));
    }

    #[test]
    fn migrate_guest_rejects_offline_target() {
        // Arrange
        let (_d, m) = seeded();
        m.add_node("pve2", 4, 8192, false).unwrap();
        m.set_node_status("pve2", NodeStatus::Offline).unwrap();
        let g = m.add_guest(&spec("vm1", GuestKind::Kvm)).unwrap();

        // Act + Assert
        assert!(matches!(
            m.migrate_guest(g.vmid, "pve2", false),
            Err(ManagerError::Invalid(_))
        ));
    }

    #[test]
    fn migrate_guest_fails_without_backend() {
        // Arrange — runner has no qm/pct
        let d = tempfile::tempdir().unwrap();
        let m = PveManager::new(d.path().to_path_buf(), RecordingRunner::default());
        m.add_node("n1", 4, 8192, true).unwrap();
        m.add_node("n2", 4, 8192, false).unwrap();
        m.add_storage("s", "n1", StorageKind::Dir, "/x", 100)
            .unwrap();
        let g = m
            .add_guest(&GuestSpec {
                name: "v".into(),
                kind: GuestKind::Kvm,
                node: "n1".into(),
                cpus: 1,
                mem_mb: 512,
                disk_gb: 8,
                storage: "s".into(),
                template: "t".into(),
            })
            .unwrap();

        // Act + Assert
        assert!(matches!(
            m.migrate_guest(g.vmid, "n2", false),
            Err(ManagerError::MissingBackend(_))
        ));
    }

    // ---- HA tests ----

    #[test]
    fn ha_policy_set_and_listed() {
        // Arrange
        let (_d, m) = seeded();
        let g = m.add_guest(&spec("vm1", GuestKind::Kvm)).unwrap();

        // Act
        let hr = m.set_ha_policy(g.vmid, HaPolicy::Restart).unwrap();

        // Assert
        assert_eq!(hr.vmid, g.vmid);
        assert_eq!(hr.policy, HaPolicy::Restart);
        assert_eq!(hr.target_node, "pve1");
        let listed = m.ha_resources().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].policy, HaPolicy::Restart);
    }

    #[test]
    fn ha_policy_update_and_remove() {
        // Arrange
        let (_d, m) = seeded();
        let g = m.add_guest(&spec("vm1", GuestKind::Kvm)).unwrap();
        m.set_ha_policy(g.vmid, HaPolicy::Restart).unwrap();

        // Act — update policy
        let hr2 = m.set_ha_policy(g.vmid, HaPolicy::Fence).unwrap();
        assert_eq!(hr2.policy, HaPolicy::Fence);

        // Act — remove
        m.remove_ha_resource(g.vmid).unwrap();
        assert!(m.ha_resources().unwrap().is_empty());
    }

    #[test]
    fn ha_target_node_follows_migration() {
        // Arrange
        let (_d, m) = seeded();
        m.add_node("pve2", 4, 8192, false).unwrap();
        let g = m.add_guest(&spec("vm1", GuestKind::Kvm)).unwrap();
        m.set_ha_policy(g.vmid, HaPolicy::Restart).unwrap();

        // Act — migrate updates HA target_node
        m.migrate_guest(g.vmid, "pve2", false).unwrap();

        // Assert
        let hrs = m.ha_resources().unwrap();
        assert_eq!(hrs[0].target_node, "pve2");
    }

    #[test]
    fn root_fs_metrics_recorded() {
        // Arrange — provide a root_pct in the recording runner
        let d = tempfile::tempdir().unwrap();
        let r = RecordingRunner::default();
        *r.root_pct.lock().unwrap() = Some(42.5);
        let m = PveManager::new(d.path().to_path_buf(), r);
        m.add_node("local1", 4, 8192, true).unwrap();

        // Act
        let mt = m.refresh_metrics("local1").unwrap();

        // Assert
        assert!((mt.root_used_pct - 42.5).abs() < f64::EPSILON);
    }
}
