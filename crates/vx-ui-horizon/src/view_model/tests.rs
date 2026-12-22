use super::*;
use crate::screenshot_fixture;
use serde_json::json;

#[test]
fn the_server_line_follows_the_real_state_and_warns_about_offline_mode() {
    let up = json!({"available":true,"configured":true,"state":"running","offline":true});
    let panel = server_panel(&up);
    assert_eq!(panel.label, "Running");
    assert!(panel.offline && panel.can_stop && !panel.can_start && !panel.transitional);

    let starting = server_panel(&json!({"available":true,"configured":true,"state":"starting"}));
    assert_eq!(starting.label, "Starting…");
    assert!(starting.transitional && !starting.can_start && !starting.can_stop);

    let crashed = server_panel(&json!({"available":true,"configured":true,"state":"crashed"}));
    assert_eq!(crashed.label, "Crashed");
    assert!(crashed.can_start && !crashed.offline);

    let stopped = server_panel(
        &json!({"available":true,"configured":true,"state":"stopped","offline":false}),
    );
    assert_eq!(stopped.label, "Stopped");
    assert!(stopped.can_start && !stopped.can_stop && !stopped.offline);

    let unset = server_panel(
        &json!({"available":true,"configured":false,"state":"stopped","offline":true}),
    );
    assert_eq!(unset.label, "Not set up yet");
    assert!(!unset.can_start && !unset.offline);
    assert!(unset.can_setup && !unset.can_console && !unset.configured);

    let running = server_panel(
        &json!({"available":true,"configured":true,"state":"running","world":"survival","port":25570}),
    );
    assert!(!running.can_setup && running.can_console && running.configured);
    assert_eq!(
        (running.world.as_str(), running.port.as_str()),
        ("survival", "25570")
    );

    assert_eq!(
        server_panel(&json!({"available":false})).label,
        "Install Horizon first"
    );
}

#[test]
fn the_server_line_shows_the_join_address_once_set_up() {
    let set_up = server_panel(&json!({
        "available": true, "configured": true, "state": "running", "port": 25570,
        "join": {"address": "localhost:25570", "lan": ["192.168.1.5:25570"]},
    }));
    assert_eq!(
        set_up.address,
        "Players join at localhost:25570 · LAN 192.168.1.5:25570"
    );
    let no_lan = server_panel(&json!({
        "available": true, "configured": true, "state": "stopped",
        "join": {"address": "localhost:25565", "lan": []},
    }));
    assert_eq!(no_lan.address, "Players join at localhost:25565");
    let unset = server_panel(&json!({"available": true, "configured": false, "join": null}));
    assert_eq!(unset.address, "");
}

#[test]
fn setup_order_is_read_from_backend_and_current_step_is_marked() {
    let setup =
        json!({"player":true,"tools":true,"prepared":false,"played":false,"next":"prepare"});
    let vm = from_bridge_data(
        &json!({"builds":[]}),
        &setup,
        &json!({"instances":[]}),
        &json!({}),
    );
    assert!(vm.setup[0].complete);
    assert!(vm.setup[2].current);
    assert!(!vm.setup[3].current);
}

#[test]
fn a_later_step_is_not_done_while_an_earlier_one_is_pending() {
    let setup = json!({"player":true,"tools":false,"prepared":false,"played":true,"next":"tools"});
    let vm = from_bridge_data(
        &json!({"builds":[]}),
        &setup,
        &json!({"instances":[]}),
        &json!({}),
    );
    assert!(vm.setup[0].complete);
    assert!(!vm.setup[3].complete);
    assert!(vm.setup[1].current);
    assert_eq!(vm.update_label, "Install build");
    assert!(vm.update_available);
}

#[test]
fn a_missing_build_name_leaves_no_empty_separator() {
    let vm = from_bridge_data(
        &json!({"builds":[]}),
        &json!({"next":"done"}),
        &json!({"instances":[{"id":"h","name":"H","type":"horizon","mc_version":"1.21.4","horizon_build":""}]}),
        &json!({}),
    );
    assert_eq!(vm.instances[0].build, "");
}

#[test]
fn lists_every_horizon_instance_and_skips_other_types() {
    let rows = (0..5).map(|n| json!({"id":n.to_string(),"name":format!("H{n}"),"type":"horizon","version":"1.21.4"})).chain([json!({"type":"vanilla"})]).collect::<Vec<_>>();
    let vm = from_bridge_data(
        &json!({"builds":[]}),
        &json!({"next":"done"}),
        &json!({"instances":rows}),
        &json!({}),
    );
    assert_eq!(vm.instances.len(), 5);
}

#[test]
fn each_instance_maps_its_build_and_its_channel() {
    let status = json!({
        "builds": [{"id": "b1", "title": "Build 1", "prepared": true}, {"id": "b2", "title": "Build 2"}],
        "instance_builds": {"h1": "b2"},
    });
    let instances = json!({"instances": [
        {"id": "h1", "name": "H1", "type": "horizon", "horizon_channel": "nightly"},
        {"id": "h2", "name": "H2", "type": "horizon", "horizon_channel": "native", "state": "ready"},
    ]});
    let vm = from_bridge_data(&status, &json!({"next": "done"}), &instances, &json!({}));
    assert_eq!(vm.instances[0].build_id, "b2");
    assert_eq!(vm.instances[0].build_title, "Build 2");
    assert!(!vm.instances[0].ready && !vm.instances[0].native);
    assert_eq!(vm.instances[1].build_id, "");
    assert!(vm.instances[1].native && vm.instances[1].ready);
}

#[test]
fn used_by_names_the_instances_and_the_server_in_a_sentence() {
    let status = json!({"builds": [
        {"id": "b1", "prepared": true, "used_by": ["Horizon 26.3", "The Horizon server"]},
        {"id": "b2", "prepared": false, "used_by": [], "played_by": ["Horizon 26.3"]},
        {"id": "b3", "prepared": true, "used_by": [], "played_by": []},
        {"id": "b4", "prepared": false, "used_by": ["A", "B", "C"], "played_by": ["D"]},
    ]});
    let vm = from_bridge_data(&status, &json!({}), &json!({}), &json!({}));
    assert_eq!(
        vm.builds[0].used_by,
        "Used by Horizon 26.3 and the Horizon server"
    );
    assert_eq!(
        vm.builds[1].used_by,
        "Horizon 26.3 still plays this until you build its mods again"
    );
    assert_eq!(vm.builds[2].used_by, "Not used by any instance");
    assert_eq!(
        vm.builds[3].used_by,
        "Used by A, B and C. D still plays this until you build its mods again"
    );
}

#[test]
fn a_build_is_in_use_when_an_instance_uses_or_plays_it_and_prepared_is_separate() {
    let status = json!({"builds": [
        {"id": "b1", "prepared": false, "used_by": ["X"]},
        {"id": "b2", "prepared": true, "played_by": ["Y"]},
        {"id": "b3", "prepared": true, "used_by": []},
    ]});
    let vm = from_bridge_data(&status, &json!({}), &json!({}), &json!({}));
    assert!(vm.builds[0].in_use && !vm.builds[0].prepared);
    assert!(vm.builds[1].in_use);
    assert!(!vm.builds[2].in_use && vm.builds[2].prepared);
}

#[test]
fn the_base_build_is_the_first_instances_build_else_the_newest() {
    let vm = screenshot_fixture("two-instances").unwrap();
    assert_eq!(base_build(&vm).map(|b| b.id.as_str()), Some("nightly-184"));
    let none = HorizonViewModel {
        builds: vm.builds.clone(),
        ..HorizonViewModel::default()
    };
    assert_eq!(
        base_build(&none).map(|b| b.id.as_str()),
        Some("nightly-184")
    );
}

#[test]
fn disk_use_is_horizon_bytes_over_horizon_bytes_plus_free_space() {
    let storage = json!({
        "horizon_parts": {"builds": 1000, "tools": 500, "server": 500},
        "instances": [{"horizon": true, "size": 1000}],
        "free": 2000,
    });
    let vm = from_bridge_data(&json!({}), &json!({}), &json!({}), &storage);
    assert!((vm.disk_used_fraction - 0.6).abs() < 1e-6);
    let no_free = from_bridge_data(&json!({}), &json!({}), &json!({}), &json!({}));
    assert_eq!(no_free.disk_used_fraction, 0.0);
}

#[test]
fn formats_disk_sizes_at_megabyte_and_gigabyte_boundaries() {
    assert_eq!(format_bytes(1024 * 1024), "1 MB");
    assert_eq!(format_bytes(1536 * 1024), "2 MB");
    assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.0 GB");
}

#[test]
fn reads_available_per_build_sizes_without_reusing_aggregate_totals() {
    let vm = from_bridge_data(
        &json!({"builds":[
            {"id":"a","title":"A","minecraft":"1.21.4","size_bytes":1073741824},
            {"id":"b","title":"B","minecraft":"1.21.4"}
        ]}),
        &json!({"next":"done"}),
        &json!({"instances":[]}),
        &json!({"horizon_parts":{"builds":2147483648_u64,"build_sizes":{"b":524288000}}}),
    );
    assert_eq!(vm.builds[0].size, "1.0 GB");
    assert_eq!(vm.builds[1].size, "500 MB");
}
