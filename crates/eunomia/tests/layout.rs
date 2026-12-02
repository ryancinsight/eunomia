//! Value-semantic contracts for the native byte-layout surface
//! ([`eunomia::layout`]).

use eunomia::layout::{
    bytes_of, bytes_of_mut, cast_slice, cast_slice_mut, from_bytes, pod_read_unaligned,
    try_cast_slice, try_cast_vec, try_from_bytes, try_pod_read_unaligned, PodCastError,
};
use eunomia::{Bf16, Complex32, Pod, Zeroable, F16};

#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NativeIndex(u32);

// SAFETY: `NativeIndex` is transparent over `u32`, whose all-zero bit pattern
// is valid.
unsafe impl Zeroable for NativeIndex {}
// SAFETY: the transparent `u32` representation has no padding or invalid bit
// patterns, and `NativeIndex` is `Copy + 'static`.
unsafe impl Pod for NativeIndex {}

#[test]
fn native_markers_support_user_types_without_derive_macros() {
    assert_eq!(NativeIndex::zeroed(), NativeIndex(0));

    let values = [NativeIndex(7), NativeIndex(11)];
    assert_eq!(cast_slice::<NativeIndex, u32>(&values), &[7, 11]);
}

fn cargo_dependency_tree(extra_args: &[&str]) -> String {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let output = std::process::Command::new(cargo)
        .current_dir(std::env::temp_dir())
        .args(["tree", "--locked", "-p", "eunomia"])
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

/// The version and local source Cargo assigns to a package.
///
/// The identity comes from `cargo pkgid`, so a registry copy of a workspace
/// package cannot satisfy a check that expects the workspace member.
fn cargo_package_identity(package: &str) -> (String, Option<String>) {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let output = std::process::Command::new(cargo)
        .current_dir(std::env::temp_dir())
        .args(["pkgid", "--locked", "-p", package])
        .arg("--manifest-path")
        .arg(manifest)
        .output()
        .expect("cargo pkgid should execute");
    assert!(
        output.status.success(),
        "cargo pkgid failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let identifier = String::from_utf8(output.stdout).expect("cargo pkgid should emit UTF-8");
    let identifier = identifier.trim();
    let (source, revision) = identifier
        .rsplit_once('#')
        .expect("a package identifier carries a revision");
    let version = revision
        .rsplit_once('@')
        .map_or(revision, |(_, version)| version);
    let local_path = source
        .strip_prefix("path+file://")
        .map(|path| path.trim_start_matches('/').to_string());
    (version.to_string(), local_path)
}

/// Whether the tree resolves exactly this package.
///
/// A path package's Cargo identifier is `path+file://<directory>#<version>`,
/// and `cargo tree` renders that identifier as the package name, the version,
/// and the package directory. Comparing the name, the version, and the whole
/// directory therefore compares the package identifiers: a copy of the package
/// in another directory, or a registry copy of the same name and version, does
/// not satisfy the check.
fn tree_resolves(tree: &str, name: &str, version: &str, local_path: &str) -> bool {
    let prefix = format!("{name} v{version} ");
    let expected = format!("({})", local_path.replace('\\', "/"));
    tree.lines()
        .filter(|line| line.starts_with(&prefix))
        .map(|line| line.replace('\\', "/"))
        .any(|line| {
            if cfg!(windows) {
                line.to_ascii_lowercase()
                    .ends_with(&expected.to_ascii_lowercase())
            } else {
                line.ends_with(&expected)
            }
        })
}

#[test]
fn derive_feature_controls_only_the_optional_macro_crate() {
    let (derive_version, derive_path) = cargo_package_identity("eunomia-derive");
    let derive_path = derive_path.expect("the derive package is a workspace path dependency");

    let default_tree = cargo_dependency_tree(&[]);
    assert!(
        tree_resolves(
            &default_tree,
            "eunomia-derive",
            &derive_version,
            &derive_path
        ),
        "the default graph must resolve the workspace eunomia-derive package:\n{default_tree}"
    );

    let no_default_tree = cargo_dependency_tree(&["--no-default-features"]);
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
        ["bytemuck", "eunomia", "libm"],
        "the no-default graph must contain only the native runtime dependencies:\n{no_default_tree}"
    );

    let derive_tree = cargo_dependency_tree(&["--no-default-features", "--features", "derive"]);
    assert!(
        tree_resolves(
            &derive_tree,
            "eunomia-derive",
            &derive_version,
            &derive_path
        ),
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
    let tree = cargo_dependency_tree(&["--no-default-features", "--features", "serde"]);
    assert!(
        !tree.lines().any(|line| line.starts_with("eunomia-derive ")),
        "another provider's derive feature must not enable eunomia's derive macros:\n{tree}"
    );
}

#[test]
fn zeroed_is_all_zero_bytes() {
    assert_eq!(u32::zeroed(), 0);
    assert_eq!(f64::zeroed(), 0.0);
    assert_eq!(Complex32::zeroed(), Complex32::new(0.0, 0.0));
    assert_eq!(bytes_of(&u64::zeroed()), &[0u8; 8]);
}

#[test]
fn bytes_of_matches_native_representation() {
    let x = 0x0102_0304_u32;
    assert_eq!(bytes_of(&x), &x.to_ne_bytes());
    let f = core::f32::consts::PI;
    assert_eq!(bytes_of(&f), &f.to_ne_bytes());
    assert_eq!(bytes_of(&x).len(), core::mem::size_of::<u32>());
}

#[test]
fn from_bytes_round_trips_single_value() {
    let x = 0xDEAD_BEEF_u32;
    let bytes = bytes_of(&x);
    assert_eq!(*from_bytes::<u32>(bytes), x);
    assert_eq!(try_from_bytes::<u32>(bytes), Ok(&x));
}

#[test]
fn bytes_of_mut_writes_through() {
    let mut x = 0u32;
    bytes_of_mut(&mut x).copy_from_slice(&0x1122_3344_u32.to_ne_bytes());
    assert_eq!(x, 0x1122_3344);
}

#[test]
fn cast_slice_reinterprets_and_round_trips() {
    let floats = [1.0_f32, 2.0, 3.0, 4.0];
    let bytes: &[u8] = cast_slice(&floats);
    assert_eq!(bytes.len(), 16);
    // The byte view came from an `f32` slice, so it re-casts back exactly.
    assert_eq!(cast_slice::<u8, f32>(bytes), &floats[..]);
}

#[test]
fn cast_slice_widens_bytes_to_scalars() {
    // Source is `u32`-aligned, so re-casting its bytes to `u32` is valid.
    let words = [0x1111_1111_u32, 0x2222_2222];
    let bytes: &[u8] = cast_slice(&words);
    assert_eq!(cast_slice::<u8, u32>(bytes), &words[..]);
}

#[test]
fn cast_slice_mut_writes_through() {
    let mut words = [0u32; 2];
    {
        let bytes: &mut [u8] = cast_slice_mut(&mut words);
        bytes.fill(0xFF);
    }
    assert_eq!(words, [u32::MAX, u32::MAX]);
}

#[test]
fn try_cast_slice_reports_size_mismatch() {
    let bytes = [0u8; 3];
    assert_eq!(
        try_cast_slice::<u8, u32>(&bytes),
        Err(PodCastError::SizeMismatch),
    );
}

#[test]
fn try_cast_slice_reports_alignment_mismatch() {
    // A `u32`-aligned buffer; offset 1 is 4 bytes long but misaligned for `u32`.
    let words = [0u32; 2];
    let bytes: &[u8] = cast_slice(&words);
    assert_eq!(
        try_cast_slice::<u8, u32>(&bytes[1..5]),
        Err(PodCastError::TargetAlignmentMismatch),
    );
}

#[test]
fn pod_read_unaligned_reads_from_any_offset() {
    let mut buf = [0u8; 8];
    let value = 0x0A0B_0C0D_u32;
    buf[1..5].copy_from_slice(&value.to_ne_bytes());
    // Offset 1 is misaligned for `u32`; the unaligned read still succeeds.
    assert_eq!(pod_read_unaligned::<u32>(&buf[1..]), value);
    assert_eq!(try_pod_read_unaligned::<u32>(&buf[1..]), Ok(value));
    assert_eq!(
        try_pod_read_unaligned::<u32>(&buf[..3]),
        Err(PodCastError::SizeMismatch),
    );
}

#[test]
fn eunomia_types_satisfy_the_bytemuck_boundary_contract() {
    fn assert_bytemuck_pod<T: bytemuck::Pod>() {}

    assert_bytemuck_pod::<F16>();
    assert_bytemuck_pod::<Bf16>();
    assert_bytemuck_pod::<Complex32>();

    let value = F16::from_bits(0x3C00);
    assert_eq!(bytemuck::bytes_of(&value), bytes_of(&value));
}

#[test]
fn complex_round_trips_through_bytes() {
    let z = Complex32::new(1.5, -2.25);
    let bytes = bytes_of(&z);
    assert_eq!(bytes.len(), 8);
    assert_eq!(*from_bytes::<Complex32>(bytes), z);
    // Layout-identical to a packed `[re, im]` pair.
    assert_eq!(cast_slice::<Complex32, f32>(&[z]), &[1.5_f32, -2.25]);
}

/// An exactly sized byte vector: `From<Box<[T]>>` keeps capacity equal to length.
fn exact_bytes(bytes: &[u8]) -> Vec<u8> {
    Vec::from(Box::<[u8]>::from(bytes))
}

#[test]
fn try_cast_vec_adopts_the_allocation_and_scales_length_and_capacity() {
    let bytes = exact_bytes(&[1, 2, 3, 4, 5, 6, 7, 8]);
    let address = bytes.as_ptr().addr();
    let pixels = try_cast_vec::<u8, [u8; 4]>(bytes).expect("eight bytes are two whole pixels");
    assert_eq!(pixels, [[1, 2, 3, 4], [5, 6, 7, 8]]);
    assert_eq!(pixels.capacity(), 2);
    // The same allocation backs the result: nothing was copied.
    assert_eq!(pixels.as_ptr().addr(), address);
}

#[test]
fn try_cast_vec_round_trips_and_writes_through_the_shared_allocation() {
    let mut pixels = try_cast_vec::<u8, [u8; 4]>(exact_bytes(&[0; 12]))
        .expect("twelve bytes are three whole pixels");
    pixels[1] = [9, 8, 7, 6];
    let bytes = try_cast_vec::<[u8; 4], u8>(pixels).expect("pixels are whole bytes");
    assert_eq!(bytes, [0, 0, 0, 0, 9, 8, 7, 6, 0, 0, 0, 0]);
    assert_eq!(bytes.capacity(), 12);
}

#[test]
fn try_cast_vec_rejects_a_length_that_is_not_a_whole_number_of_targets() {
    let bytes = exact_bytes(&[1, 2, 3, 4, 5, 6]);
    let address = bytes.as_ptr().addr();
    let (error, returned) =
        try_cast_vec::<u8, [u8; 4]>(bytes).expect_err("six bytes end in a partial pixel");
    assert_eq!(error, PodCastError::SizeMismatch);
    assert_eq!(returned, [1, 2, 3, 4, 5, 6]);
    assert_eq!(returned.as_ptr().addr(), address);
}

#[test]
fn try_cast_vec_rejects_a_capacity_that_is_not_a_whole_number_of_targets() {
    // Nine bytes of capacity hold eight initialized bytes: the length divides
    // into pixels but the allocation does not, so freeing it as two pixels
    // would use a different layout than it was allocated with.
    let mut bytes = exact_bytes(&[1, 2, 3, 4, 5, 6, 7, 8, 9]);
    bytes.truncate(8);
    assert_eq!(bytes.capacity(), 9);
    let (error, returned) = try_cast_vec::<u8, [u8; 4]>(bytes)
        .expect_err("nine bytes of capacity end in a partial pixel");
    assert_eq!(error, PodCastError::SizeMismatch);
    assert_eq!(returned.len(), 8);
    assert_eq!(returned.capacity(), 9);
}

#[test]
fn try_cast_vec_rejects_differing_alignment_even_when_the_sizes_divide() {
    let bytes = exact_bytes(&[1, 2, 3, 4]);
    let (error, returned) =
        try_cast_vec::<u8, u16>(bytes).expect_err("a byte allocation is not aligned for u16");
    assert_eq!(error, PodCastError::TargetAlignmentMismatch);
    assert_eq!(returned, [1, 2, 3, 4]);
}

#[test]
fn try_cast_vec_of_an_empty_vector_stays_empty() {
    let pixels =
        try_cast_vec::<u8, [u8; 4]>(Vec::new()).expect("an empty vector has no partial pixel");
    assert!(pixels.is_empty());
    assert_eq!(pixels.capacity(), 0);
}
