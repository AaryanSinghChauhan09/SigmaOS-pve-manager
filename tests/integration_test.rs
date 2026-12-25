use sigmaos_pve_manager_lib::{NodeStatus, PveManager, RecordingRunner};

#[test]
fn node_registration_persists_and_transitions_status() {
    // Arrange
    let dir = std::env::temp_dir().join("sigmaos_pve_manager_integration_test");
    let _ = std::fs::remove_dir_all(&dir);
    let mgr = PveManager::new(&dir, RecordingRunner::default());

    // Act
    let node = mgr
        .add_node("pve-sigma-01", 8, 32768, true)
        .expect("add node");
    mgr.set_node_status("pve-sigma-01", NodeStatus::Maintenance)
        .expect("update node status");
    let nodes = mgr.nodes().expect("list nodes");
    let _ = std::fs::remove_dir_all(&dir);

    // Assert
    assert_eq!(node.name, "pve-sigma-01");
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].status, NodeStatus::Maintenance);
}
