//! Dependency-graph contracts for the optional feature surface.

fn cargo_dependency_tree(package: &str, extra_args: &[&str]) -> String {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let output = std::process::Command::new(cargo)
        .current_dir(std::env::temp_dir())
        .args(["tree", "--locked", "-p", package])
        .args([
            "--edges",
            "normal,build",
            "--prefix",
            "none",
            "--format",
            "{p}",
        ])
        .args(extra_args)
        .arg("--manifest-path")
        .arg(manifest)
        .output()
        .expect("cargo tree should execute");
    assert!(
        output.status.success(),
        "cargo tree failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("cargo tree should emit UTF-8")
}

fn bytemuck_derive_enabled(tree: &str) -> bool {
    tree.lines()
        .any(|line| line.starts_with("bytemuck_derive "))
}

#[test]
fn bytemuck_derive_detection_distinguishes_package_from_path() {
    let enabled = "bytemuck v1.25.2 bytemuck_derive,derive\n\
                   bytemuck_derive v1.12.1 (proc-macro)";
    assert!(bytemuck_derive_enabled(enabled));

    let disabled = r"bytemuck v1.25.2 (D:\vendor,derive,cache\bytemuck)";
    assert!(!bytemuck_derive_enabled(disabled));
}

/// The line Cargo renders for a package itself.
///
/// Cargo renders a package as its name, version, kind and source, so the
/// rendering of the workspace member and the rendering of the same package
/// inside another package's graph are the same string when the resolved
/// package is that member. Both sides come from Cargo, so the comparison needs
/// no path parsing: a copy of the package in another directory, or a registry
/// copy of the same name and version, renders differently and fails.
fn cargo_package_line(package: &str) -> String {
    cargo_dependency_tree(package, &[])
        .lines()
        .next()
        .expect("cargo tree should render the package")
        .trim()
        .to_string()
}

/// The metadata Cargo reports for the workspace in the given feature
/// configuration.
fn cargo_metadata(extra_args: &[&str]) -> serde_json::Value {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let output = std::process::Command::new(cargo)
        .current_dir(std::env::temp_dir())
        .args(["metadata", "--locked", "--format-version", "1"])
        .args(extra_args)
        .arg("--manifest-path")
        .arg(manifest)
        .output()
        .expect("cargo metadata should execute");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("cargo metadata should emit JSON")
}

/// The package identifier of a workspace member.
fn workspace_member_id(metadata: &serde_json::Value, name: &str) -> String {
    let members = metadata["workspace_members"]
        .as_array()
        .expect("the metadata should list workspace members");
    let packages = metadata["packages"]
        .as_array()
        .expect("the metadata should list packages");
    let mut identifiers = packages
        .iter()
        .filter(|package| {
            package["name"] == name && members.iter().any(|member| member == &package["id"])
        })
        .map(|package| {
            package["id"]
                .as_str()
                .expect("a package identifier should be a string")
                .to_string()
        });
    let identifier = identifiers
        .next()
        .expect("the workspace should contain the package");
    assert!(
        identifiers.next().is_none(),
        "the workspace should contain one package named {name}"
    );
    identifier
}

/// The package identifiers of a member's active dependency edges.
fn active_dependency_ids(metadata: &serde_json::Value, member_id: &str) -> Vec<String> {
    let node = metadata["resolve"]["nodes"]
        .as_array()
        .expect("the metadata should list resolve nodes")
        .iter()
        .find(|node| node["id"] == member_id)
        .expect("the resolve graph should contain the member");
    node["deps"]
        .as_array()
        .expect("a resolve node should list dependencies")
        .iter()
        .map(|dependency| {
            dependency["pkg"]
                .as_str()
                .expect("a dependency should carry a package identifier")
                .to_string()
        })
        .collect()
}

#[test]
fn derive_feature_controls_only_the_optional_macro_crate() {
    let default_metadata = cargo_metadata(&[]);
    let derive_metadata = cargo_metadata(&["--no-default-features", "--features", "derive"]);
    let no_default_metadata = cargo_metadata(&["--no-default-features"]);

    let derive_member_id = workspace_member_id(&default_metadata, "eunomia-derive");
    let eunomia_id = workspace_member_id(&default_metadata, "eunomia");

    for (configuration, metadata) in [("default", &default_metadata), ("derive", &derive_metadata)]
    {
        assert!(
            active_dependency_ids(metadata, &eunomia_id).contains(&derive_member_id),
            "the {configuration} configuration must depend on the workspace member {derive_member_id}"
        );
    }
    assert!(
        !active_dependency_ids(&no_default_metadata, &eunomia_id).contains(&derive_member_id),
        "the no-default configuration must not depend on the derive package"
    );

    let default_tree = cargo_dependency_tree("eunomia", &[]);
    assert!(
        default_tree
            .lines()
            .any(|line| line.trim() == cargo_package_line("eunomia-derive")),
        "the default graph must resolve the workspace eunomia-derive package:\n{default_tree}"
    );

    let no_default_tree = cargo_dependency_tree("eunomia", &["--no-default-features"]);
    assert!(
        !no_default_tree
            .lines()
            .any(|line| line.starts_with("eunomia-derive ")),
        "the no-default graph must omit eunomia-derive:\n{no_default_tree}"
    );

    let mut no_default_packages: Vec<_> = no_default_tree
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    no_default_packages.sort_unstable();
    assert_eq!(
        no_default_packages.as_slice(),
        ["eunomia", "libm"],
        "the no-default graph must contain only the native runtime dependencies:\n{no_default_tree}"
    );

    let derive_tree = cargo_dependency_tree(
        "eunomia",
        &["--no-default-features", "--features", "derive"],
    );
    assert!(
        derive_tree
            .lines()
            .any(|line| line.trim() == cargo_package_line("eunomia-derive")),
        "the derive feature must resolve the workspace eunomia-derive package:\n{derive_tree}"
    );

    for tree in [&default_tree, &no_default_tree, &derive_tree] {
        assert!(
            !bytemuck_derive_enabled(tree),
            "bytemuck's procedural derive feature must stay disabled:\n{tree}"
        );
    }
}

#[test]
fn eunomia_derive_stays_off_when_another_provider_enables_its_derive_feature() {
    let tree = cargo_dependency_tree("eunomia", &["--no-default-features", "--features", "serde"]);
    assert!(
        !tree.lines().any(|line| line.starts_with("eunomia-derive ")),
        "another provider's derive feature must not enable eunomia's derive macros:\n{tree}"
    );
}

/// The feature values Eunomia declares for itself.
///
/// A declared value is one of the ways the crate can ask another package for
/// a feature; a dependency can also request features directly in its own
/// table. A value that names `bytemuck/derive` would enable the foreign
/// procedural macro even when another package in the graph already pulls it.
fn eunomia_declared_features(metadata: &serde_json::Value) -> Vec<(String, String)> {
    let member_id = workspace_member_id(metadata, "eunomia");
    let package = metadata["packages"]
        .as_array()
        .expect("cargo metadata should list packages")
        .iter()
        .find(|package| package["id"] == member_id)
        .expect("cargo metadata should list the eunomia package");
    let mut declared = Vec::new();
    for (feature, values) in package["features"]
        .as_object()
        .expect("the eunomia package should declare features")
    {
        for value in values.as_array().unwrap_or(&Vec::new()) {
            declared.push((
                feature.clone(),
                value.as_str().unwrap_or_default().to_owned(),
            ));
        }
    }
    declared
}

#[test]
fn bytemuck_feature_controls_only_the_foreign_bridge() {
    let bytemuck_tree = cargo_dependency_tree(
        "eunomia",
        &["--no-default-features", "--features", "bytemuck"],
    );
    assert!(
        bytemuck_tree
            .lines()
            .any(|line| line.split_whitespace().next() == Some("bytemuck")),
        "the bytemuck feature must resolve the bridge package:\n{bytemuck_tree}"
    );
    assert!(
        !bytemuck_tree
            .lines()
            .any(|line| line.starts_with("eunomia-derive ")),
        "the bytemuck feature must not enable the derive macros:\n{bytemuck_tree}"
    );
    assert!(
        !bytemuck_derive_enabled(&bytemuck_tree),
        "the bridge must not pull bytemuck's procedural derive feature:\n{bytemuck_tree}"
    );

    let mut bytemuck_packages: Vec<_> = bytemuck_tree
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    bytemuck_packages.sort_unstable();
    assert_eq!(
        bytemuck_packages.as_slice(),
        ["bytemuck", "eunomia", "libm"],
        "the bridge feature must add the bridge package and nothing else:\n{bytemuck_tree}"
    );

    let no_default_tree = cargo_dependency_tree("eunomia", &["--no-default-features"]);
    assert!(
        !no_default_tree
            .lines()
            .any(|line| line.split_whitespace().next() == Some("bytemuck")),
        "the no-default graph must exclude the bridge package:\n{no_default_tree}"
    );

    let derive_tree = cargo_dependency_tree(
        "eunomia",
        &["--no-default-features", "--features", "derive"],
    );
    assert!(
        !derive_tree
            .lines()
            .any(|line| line.split_whitespace().next() == Some("bytemuck")),
        "the derive feature must not pull the bridge package:\n{derive_tree}"
    );

    for tree in [
        &bytemuck_tree,
        &no_default_tree,
        &derive_tree,
        &cargo_dependency_tree("eunomia", &["--no-default-features", "--features", "serde"]),
        &cargo_dependency_tree(
            "eunomia",
            &["--no-default-features", "--features", "bytemuck,serde"],
        ),
        &cargo_dependency_tree("eunomia", &["--no-default-features", "--features", "rkyv"]),
        &cargo_dependency_tree("eunomia", &["--no-default-features", "--all-features"]),
        &cargo_dependency_tree("eunomia", &["--all-features"]),
    ] {
        assert!(
            !bytemuck_derive_enabled(tree),
            "bytemuck's procedural derive feature must stay disabled in every configuration:
\n{tree}"
        );
    }

    // Eunomia's own declaration must never ask for the foreign macro, in any
    // configuration.
    for arguments in [
        vec!["--no-default-features", "--all-features"],
        vec!["--all-features"],
    ] {
        let metadata = cargo_metadata(&arguments);
        let declared = eunomia_declared_features(&metadata);
        assert!(
            !declared
                .iter()
                .any(|(_, value)| { value.replace('?', "").contains("bytemuck/derive") }),
            "Eunomia must not declare bytemuck's procedural derive feature: {declared:?}"
        );
    }
}
