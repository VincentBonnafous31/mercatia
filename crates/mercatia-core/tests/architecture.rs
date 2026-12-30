use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    process::Command,
};

#[test]
fn dependency_boundaries_and_inherited_lints() {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--locked", "--offline"])
        .output()
        .expect("cargo metadata must run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: Value = serde_json::from_slice(&output.stdout).unwrap();
    let packages = metadata["packages"].as_array().unwrap();
    let names: HashMap<_, _> = packages
        .iter()
        .map(|p| (p["id"].as_str().unwrap(), p["name"].as_str().unwrap()))
        .collect();
    let nodes: HashMap<_, _> = metadata["resolve"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| (n["id"].as_str().unwrap(), n))
        .collect();
    for (root, forbidden) in [
        ("mercatia-core", vec!["wgpu", "egui", "eframe", "winit"]),
        ("mercatia-wgpu", vec!["egui", "eframe", "egui-wgpu"]),
    ] {
        let start = packages.iter().find(|p| p["name"] == root).unwrap()["id"]
            .as_str()
            .unwrap();
        let mut pending = vec![start];
        let mut visited = HashSet::new();
        while let Some(id) = pending.pop() {
            if !visited.insert(id) {
                continue;
            }
            assert!(
                !forbidden.contains(&names[&id]),
                "{root} depends on {}",
                names[&id]
            );
            pending.extend(
                nodes[id]["dependencies"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|d| d.as_str().unwrap()),
            );
        }
    }
    let members = metadata["workspace_members"].as_array().unwrap();
    assert_eq!(members.len(), 5);
    for id in members {
        let package = packages.iter().find(|p| p["id"] == *id).unwrap();
        let manifest = std::fs::read_to_string(package["manifest_path"].as_str().unwrap()).unwrap();
        assert!(manifest.contains("[lints]\nworkspace = true"));
        assert!(manifest.contains("license.workspace = true"));
    }
    let manifest = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml"),
    )
    .unwrap();
    assert!(manifest.contains("unsafe_code = \"deny\""));
}
