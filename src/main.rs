#![forbid(unsafe_code)]

//! sigmaos-pve-manager — virtualization/cluster management CLI.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Arg, ArgAction, Command};
use serde_json::json;
use sigmaos_pve_manager_lib::{
    parse_schedule, GuestKind, HaPolicy, ManagerError, NodeStatus, PveManager, StorageKind,
    SysRunner,
};

fn main() -> ExitCode {
    let cli = Command::new("sigmaos-pve-manager")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Virtualization/cluster management plane (nodes, guests, storage, backups)")
        .arg(
            Arg::new("state-dir")
                .long("state-dir")
                .value_name("DIR")
                .env("SIGMAOS_PVE_STATE")
                .default_value("/var/lib/pve-manager")
                .help("State directory"),
        )
        .arg(
            Arg::new("json")
                .long("json")
                .action(ArgAction::SetTrue)
                .global(true)
                .help("JSON output"),
        )
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(Command::new("status").about("Cluster status"))
        .subcommand(
            Command::new("add-node")
                .about("Register node")
                .arg(Arg::new("name").required(true))
                .arg(
                    Arg::new("cpus")
                        .long("cpus")
                        .default_value("1")
                        .value_parser(clap::value_parser!(u32)),
                )
                .arg(
                    Arg::new("mem")
                        .long("mem-mb")
                        .default_value("1024")
                        .value_parser(clap::value_parser!(u64)),
                )
                .arg(Arg::new("local").long("local").action(ArgAction::SetTrue)),
        )
        .subcommand(Command::new("list-nodes").about("List nodes"))
        .subcommand(
            Command::new("node-status")
                .about("Set node status")
                .arg(Arg::new("name").required(true))
                .arg(Arg::new("status").required(true).value_parser([
                    "online",
                    "offline",
                    "maintenance",
                ])),
        )
        .subcommand(
            Command::new("metrics")
                .about("Refresh local node metrics")
                .arg(Arg::new("name").required(true)),
        )
        .subcommand(
            Command::new("add-guest")
                .about("Register guest")
                .arg(Arg::new("name").required(true))
                .arg(Arg::new("kind").required(true).value_parser([
                    "qemu",
                    "kvm",
                    "vm",
                    "lxc",
                    "ct",
                    "container",
                ]))
                .arg(Arg::new("node").required(true))
                .arg(Arg::new("storage").required(true))
                .arg(Arg::new("template").required(true))
                .arg(
                    Arg::new("cpus")
                        .long("cpus")
                        .default_value("1")
                        .value_parser(clap::value_parser!(u32)),
                )
                .arg(
                    Arg::new("mem")
                        .long("mem-mb")
                        .default_value("512")
                        .value_parser(clap::value_parser!(u64)),
                )
                .arg(
                    Arg::new("disk")
                        .long("disk-gb")
                        .default_value("8")
                        .value_parser(clap::value_parser!(u32)),
                ),
        )
        .subcommand(Command::new("list-guests").about("List guests"))
        .subcommand(
            Command::new("guest-status").about("Guest detail").arg(
                Arg::new("vmid")
                    .required(true)
                    .value_parser(clap::value_parser!(u32)),
            ),
        )
        .subcommand(
            Command::new("guest-action")
                .about("start|stop|shutdown|reboot guest")
                .arg(
                    Arg::new("vmid")
                        .required(true)
                        .value_parser(clap::value_parser!(u32)),
                )
                .arg(
                    Arg::new("action")
                        .required(true)
                        .value_parser(["start", "stop", "shutdown", "reboot"]),
                ),
        )
        .subcommand(
            Command::new("remove-guest")
                .about("Remove guest record")
                .arg(
                    Arg::new("vmid")
                        .required(true)
                        .value_parser(clap::value_parser!(u32)),
                ),
        )
        .subcommand(
            Command::new("add-storage")
                .about("Register storage")
                .arg(Arg::new("id").required(true))
                .arg(Arg::new("node").required(true))
                .arg(Arg::new("path").required(true))
                .arg(
                    Arg::new("kind")
                        .long("kind")
                        .default_value("dir")
                        .value_parser(["dir", "zfs", "lvm", "nfs", "other"]),
                )
                .arg(
                    Arg::new("total")
                        .long("total-gb")
                        .required(true)
                        .value_parser(clap::value_parser!(u64)),
                ),
        )
        .subcommand(Command::new("list-storage").about("List storages"))
        .subcommand(
            Command::new("storage-usage")
                .about("Set storage used GB")
                .arg(Arg::new("id").required(true))
                .arg(
                    Arg::new("used")
                        .required(true)
                        .value_parser(clap::value_parser!(u64)),
                ),
        )
        .subcommand(
            Command::new("add-backup")
                .about("Create backup job")
                .arg(Arg::new("id").required(true))
                .arg(Arg::new("storage").required(true))
                .arg(
                    Arg::new("schedule")
                        .required(true)
                        .help("daily HH:MM | weekly D HH:MM | every Nh"),
                )
                .arg(
                    Arg::new("vmids")
                        .long("vmids")
                        .value_delimiter(',')
                        .value_parser(clap::value_parser!(u32)),
                )
                .arg(Arg::new("compress").long("compress").default_value("zstd")),
        )
        .subcommand(Command::new("list-backups").about("List backup jobs"))
        .subcommand(
            Command::new("run-backup")
                .about("Run backup job now")
                .arg(Arg::new("id").required(true)),
        )
        .subcommand(
            Command::new("remove-backup")
                .about("Delete backup job")
                .arg(Arg::new("id").required(true)),
        )
        .subcommand(
            Command::new("migrate-guest")
                .about("Migrate a guest to another node")
                .arg(
                    Arg::new("vmid")
                        .required(true)
                        .value_parser(clap::value_parser!(u32)),
                )
                .arg(Arg::new("target").required(true).help("Target node name"))
                .arg(
                    Arg::new("online")
                        .long("online")
                        .action(ArgAction::SetTrue)
                        .help("Live migration for running KVM guests"),
                ),
        )
        .subcommand(
            Command::new("ha-set")
                .about("Set HA policy for a guest")
                .arg(
                    Arg::new("vmid")
                        .required(true)
                        .value_parser(clap::value_parser!(u32)),
                )
                .arg(
                    Arg::new("policy")
                        .required(true)
                        .value_parser(["ignore", "restart", "fence"]),
                ),
        )
        .subcommand(
            Command::new("ha-remove").about("Remove HA resource").arg(
                Arg::new("vmid")
                    .required(true)
                    .value_parser(clap::value_parser!(u32)),
            ),
        )
        .subcommand(Command::new("ha-list").about("List HA resources"));

    let m = cli.get_matches();
    let dir = PathBuf::from(m.get_one::<String>("state-dir").unwrap());
    let json = m.get_flag("json");
    let mgr = PveManager::new(dir, SysRunner);

    let result = match m.subcommand() {
        Some(("status", _)) => cmd_status(&mgr, json),
        Some(("add-node", a)) => cmd_add_node(&mgr, json, a),
        Some(("list-nodes", _)) => cmd_list_nodes(&mgr, json),
        Some(("node-status", a)) => cmd_node_status(&mgr, json, a),
        Some(("metrics", a)) => cmd_metrics(&mgr, json, a.get_one::<String>("name").unwrap()),
        Some(("add-guest", a)) => cmd_add_guest(&mgr, json, a),
        Some(("list-guests", _)) => cmd_list_guests(&mgr, json),
        Some(("guest-status", a)) => {
            cmd_guest_status(&mgr, json, *a.get_one::<u32>("vmid").unwrap())
        }
        Some(("guest-action", a)) => cmd_guest_action(
            &mgr,
            json,
            *a.get_one::<u32>("vmid").unwrap(),
            a.get_one::<String>("action").unwrap(),
        ),
        Some(("remove-guest", a)) => {
            cmd_remove_guest(&mgr, json, *a.get_one::<u32>("vmid").unwrap())
        }
        Some(("add-storage", a)) => cmd_add_storage(&mgr, json, a),
        Some(("list-storage", _)) => cmd_list_storage(&mgr, json),
        Some(("storage-usage", a)) => cmd_storage_usage(&mgr, json, a),
        Some(("add-backup", a)) => cmd_add_backup(&mgr, json, a),
        Some(("list-backups", _)) => cmd_list_backups(&mgr, json),
        Some(("run-backup", a)) => cmd_run_backup(&mgr, json, a.get_one::<String>("id").unwrap()),
        Some(("remove-backup", a)) => {
            cmd_remove_backup(&mgr, json, a.get_one::<String>("id").unwrap())
        }
        Some(("migrate-guest", a)) => cmd_migrate_guest(&mgr, json, a),
        Some(("ha-set", a)) => cmd_ha_set(&mgr, json, a),
        Some(("ha-remove", a)) => cmd_ha_remove(&mgr, json, *a.get_one::<u32>("vmid").unwrap()),
        Some(("ha-list", _)) => cmd_ha_list(&mgr, json),
        _ => unreachable!(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sigmaos-pve-manager: {e}");
            ExitCode::from(1)
        }
    }
}

fn out(json_mode: bool, text: String, val: serde_json::Value) -> Result<(), String> {
    if json_mode {
        println!("{}", serde_json::to_string_pretty(&val).unwrap());
    } else {
        print!("{text}");
    }
    Ok(())
}
fn map_err(e: ManagerError) -> String {
    e.to_string()
}

fn cmd_status(m: &PveManager<SysRunner>, j: bool) -> Result<(), String> {
    let s = m.status().map_err(map_err)?;
    out(
        j,
        format!(
            "nodes={} guests={} storages={} backups={}\n",
            s.nodes.len(),
            s.guests.len(),
            s.storages.len(),
            s.backups.len()
        ),
        json!({"nodes": s.nodes.len(), "guests": s.guests.len(), "storages": s.storages.len(), "backups": s.backups.len()}),
    )
}

fn cmd_add_node(m: &PveManager<SysRunner>, j: bool, a: &clap::ArgMatches) -> Result<(), String> {
    let n = m
        .add_node(
            a.get_one::<String>("name").unwrap(),
            *a.get_one::<u32>("cpus").unwrap(),
            *a.get_one::<u64>("mem").unwrap(),
            a.get_flag("local"),
        )
        .map_err(map_err)?;
    out(j, format!("node {} added\n", n.name), json!({"node": n}))
}

fn cmd_list_nodes(m: &PveManager<SysRunner>, j: bool) -> Result<(), String> {
    let ns = m.nodes().map_err(map_err)?;
    if j {
        return out(true, String::new(), json!({"nodes": ns}));
    }
    for n in ns {
        println!(
            "{} status={:?} cpus={} mem_mb={} local={}",
            n.name, n.status, n.cpus, n.mem_mb, n.local
        );
    }
    Ok(())
}

fn cmd_node_status(m: &PveManager<SysRunner>, j: bool, a: &clap::ArgMatches) -> Result<(), String> {
    let st = match a.get_one::<String>("status").unwrap().as_str() {
        "online" => NodeStatus::Online,
        "offline" => NodeStatus::Offline,
        _ => NodeStatus::Maintenance,
    };
    m.set_node_status(a.get_one::<String>("name").unwrap(), st)
        .map_err(map_err)?;
    out(
        j,
        "node status updated\n".to_string(),
        json!({"node": a.get_one::<String>("name").unwrap(), "status": st}),
    )
}

fn cmd_metrics(m: &PveManager<SysRunner>, j: bool, name: &str) -> Result<(), String> {
    let mt = m.refresh_metrics(name).map_err(map_err)?;
    out(
        j,
        format!(
            "cpu={}% mem={}/{}MB\n",
            mt.cpu_pct, mt.mem_used_mb, mt.mem_total_mb
        ),
        json!({"metrics": mt}),
    )
}

fn cmd_add_guest(m: &PveManager<SysRunner>, j: bool, a: &clap::ArgMatches) -> Result<(), String> {
    let kind = GuestKind::parse(a.get_one::<String>("kind").unwrap()).unwrap();
    let kindname = a.get_one::<String>("kind").unwrap().clone();
    let spec = sigmaos_pve_manager_lib::GuestSpec {
        name: a.get_one::<String>("name").unwrap().clone(),
        kind,
        node: a.get_one::<String>("node").unwrap().clone(),
        cpus: *a.get_one::<u32>("cpus").unwrap(),
        mem_mb: *a.get_one::<u64>("mem").unwrap(),
        disk_gb: *a.get_one::<u32>("disk").unwrap(),
        storage: a.get_one::<String>("storage").unwrap().clone(),
        template: a.get_one::<String>("template").unwrap().clone(),
    };
    let g = m.add_guest(&spec).map_err(map_err)?;
    out(
        j,
        format!("guest {} ({}) added vmid={}\n", g.name, kindname, g.vmid),
        json!({"guest": g}),
    )
}

fn cmd_list_guests(m: &PveManager<SysRunner>, j: bool) -> Result<(), String> {
    let gs = m.guests().map_err(map_err)?;
    if j {
        return out(true, String::new(), json!({"guests": gs}));
    }
    for g in gs {
        println!(
            "{} name={} kind={:?} node={} status={:?} cpus={} mem_mb={} disk_gb={}",
            g.vmid, g.name, g.kind, g.node, g.status, g.cpus, g.mem_mb, g.disk_gb
        );
    }
    Ok(())
}

fn cmd_guest_status(m: &PveManager<SysRunner>, j: bool, vmid: u32) -> Result<(), String> {
    let g = m.guest(vmid).map_err(map_err)?;
    out(
        j,
        format!(
            "{} {} {}\n",
            g.vmid,
            g.name,
            g.status == sigmaos_pve_manager_lib::GuestStatus::Running
        ),
        json!({"guest": g}),
    )
}

fn cmd_guest_action(
    m: &PveManager<SysRunner>,
    j: bool,
    vmid: u32,
    action: &str,
) -> Result<(), String> {
    let g = m.guest_action(vmid, action).map_err(map_err)?;
    out(
        j,
        format!("guest {} {} -> {:?}\n", vmid, action, g.status),
        json!({"guest": g}),
    )
}

fn cmd_remove_guest(m: &PveManager<SysRunner>, j: bool, vmid: u32) -> Result<(), String> {
    m.remove_guest(vmid).map_err(map_err)?;
    out(
        j,
        format!("guest {} removed\n", vmid),
        json!({"removed": vmid}),
    )
}

fn cmd_add_storage(m: &PveManager<SysRunner>, j: bool, a: &clap::ArgMatches) -> Result<(), String> {
    let kind = match a.get_one::<String>("kind").unwrap().as_str() {
        "zfs" => StorageKind::Zfs,
        "lvm" => StorageKind::Lvm,
        "nfs" => StorageKind::Nfs,
        "other" => StorageKind::Other,
        _ => StorageKind::Dir,
    };
    let st = m
        .add_storage(
            a.get_one::<String>("id").unwrap(),
            a.get_one::<String>("node").unwrap(),
            kind,
            a.get_one::<String>("path").unwrap(),
            *a.get_one::<u64>("total").unwrap(),
        )
        .map_err(map_err)?;
    out(
        j,
        format!("storage {} added\n", st.id),
        json!({"storage": st}),
    )
}

fn cmd_list_storage(m: &PveManager<SysRunner>, j: bool) -> Result<(), String> {
    let ss = m.storages().map_err(map_err)?;
    if j {
        return out(true, String::new(), json!({"storages": ss}));
    }
    for s in ss {
        println!(
            "{} node={} kind={:?} {}/{}GB path={} images={} backup={}",
            s.id, s.node, s.kind, s.used_gb, s.total_gb, s.path, s.content_images, s.content_backup
        );
    }
    Ok(())
}

fn cmd_storage_usage(
    m: &PveManager<SysRunner>,
    j: bool,
    a: &clap::ArgMatches,
) -> Result<(), String> {
    let id = a.get_one::<String>("id").unwrap();
    let used = *a.get_one::<u64>("used").unwrap();
    m.set_storage_usage(id, used).map_err(map_err)?;
    out(
        j,
        format!("{} usage={}GB\n", id, used),
        json!({"id": id, "used_gb": used}),
    )
}

fn cmd_add_backup(m: &PveManager<SysRunner>, j: bool, a: &clap::ArgMatches) -> Result<(), String> {
    let sched = parse_schedule(a.get_one::<String>("schedule").unwrap())?;
    let vmids: Vec<u32> = a
        .get_many::<u32>("vmids")
        .map(|v| v.cloned().collect())
        .unwrap_or_default();
    let b = m
        .add_backup(
            a.get_one::<String>("id").unwrap(),
            a.get_one::<String>("storage").unwrap(),
            sched,
            vmids,
            a.get_one::<String>("compress").unwrap(),
        )
        .map_err(map_err)?;
    out(
        j,
        format!("backup job {} added\n", b.id),
        json!({"backup": b}),
    )
}

fn cmd_list_backups(m: &PveManager<SysRunner>, j: bool) -> Result<(), String> {
    let bs = m.backups().map_err(map_err)?;
    if j {
        return out(true, String::new(), json!({"backups": bs}));
    }
    for b in bs {
        println!(
            "{} storage={} schedule={:?} vmids={:?} enabled={} last={}",
            b.id, b.storage, b.schedule, b.vmids, b.enabled, b.last_result
        );
    }
    Ok(())
}

fn cmd_run_backup(m: &PveManager<SysRunner>, j: bool, id: &str) -> Result<(), String> {
    let done = m.run_backup(id).map_err(map_err)?;
    out(
        j,
        format!("backup {} done for {:?}\n", id, done),
        json!({"backed_up": done}),
    )
}

fn cmd_remove_backup(m: &PveManager<SysRunner>, j: bool, id: &str) -> Result<(), String> {
    m.remove_backup(id).map_err(map_err)?;
    out(
        j,
        format!("backup {} removed\n", id),
        json!({"removed": id}),
    )
}

fn cmd_migrate_guest(
    m: &PveManager<SysRunner>,
    j: bool,
    a: &clap::ArgMatches,
) -> Result<(), String> {
    let vmid = *a.get_one::<u32>("vmid").unwrap();
    let target = a.get_one::<String>("target").unwrap();
    let online = a.get_flag("online");
    let g = m.migrate_guest(vmid, target, online).map_err(map_err)?;
    out(
        j,
        format!("guest {} migrated to {}\n", vmid, target),
        json!({"guest": g}),
    )
}

fn cmd_ha_set(m: &PveManager<SysRunner>, j: bool, a: &clap::ArgMatches) -> Result<(), String> {
    let vmid = *a.get_one::<u32>("vmid").unwrap();
    let policy = match a.get_one::<String>("policy").unwrap().as_str() {
        "restart" => HaPolicy::Restart,
        "fence" => HaPolicy::Fence,
        _ => HaPolicy::Ignore,
    };
    let hr = m.set_ha_policy(vmid, policy).map_err(map_err)?;
    out(
        j,
        format!("ha-resource {} policy={:?}\n", vmid, hr.policy),
        json!({"ha_resource": {"vmid": hr.vmid, "policy": hr.policy, "target_node": hr.target_node}}),
    )
}

fn cmd_ha_remove(m: &PveManager<SysRunner>, j: bool, vmid: u32) -> Result<(), String> {
    m.remove_ha_resource(vmid).map_err(map_err)?;
    out(
        j,
        format!("ha-resource {} removed\n", vmid),
        json!({"removed_vmid": vmid}),
    )
}

fn cmd_ha_list(m: &PveManager<SysRunner>, j: bool) -> Result<(), String> {
    let hrs = m.ha_resources().map_err(map_err)?;
    if j {
        return out(true, String::new(), json!({"ha_resources": hrs}));
    }
    for hr in hrs {
        println!(
            "vmid={} policy={:?} target={}",
            hr.vmid, hr.policy, hr.target_node
        );
    }
    Ok(())
}
