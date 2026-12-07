use eunomia::layout::{bytes_of, cast_slice, cast_slice_mut};
use eunomia::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct DeviceParameters {
    count: u32,
    scale: f32,
    lanes: [u16; 2],
}

#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct DeviceIndex(u32);

#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct GenericParameters<T>(T);

#[repr(C)]
#[derive(Zeroable)]
struct PaddedParameters {
    tag: u8,
    count: u32,
}

#[test]
fn derives_provide_zeroed_and_byte_views() {
    let zero = DeviceParameters::zeroed();
    assert_eq!(
        zero,
        DeviceParameters {
            count: 0,
            scale: 0.0,
            lanes: [0, 0],
        }
    );

    let mut values = [DeviceIndex(7), DeviceIndex(11)];
    let bytes = cast_slice::<DeviceIndex, u8>(&values);
    assert_eq!(bytes.len(), core::mem::size_of_val(&values));
    assert_eq!(
        bytes_of(&values[0]).len(),
        core::mem::size_of::<DeviceIndex>()
    );

    let words = cast_slice_mut::<DeviceIndex, u32>(&mut values);
    words.copy_from_slice(&[13, 17]);
    assert_eq!(values, [DeviceIndex(13), DeviceIndex(17)]);

    assert_eq!(GenericParameters::<u32>::zeroed().0, 0);

    assert_eq!(core::mem::size_of::<PaddedParameters>(), 8);
    let padded = PaddedParameters::zeroed();
    assert_eq!((padded.tag, padded.count), (0, 0));
}

extern crate eunomia as scalar;

#[repr(transparent)]
#[derive(Clone, Copy, Pod, Zeroable)]
#[eunomia(crate_path = ::scalar)]
struct AliasedCounter(u32);

#[test]
fn derives_accept_an_explicit_dependency_path() {
    assert_eq!(AliasedCounter::zeroed().0, 0);
    assert_eq!(
        scalar::layout::bytes_of(&AliasedCounter(12)),
        &12_u32.to_ne_bytes()
    );
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Packet {
    bytes: [u8; Self::COUNT],
}

impl Packet {
    const COUNT: usize = 3;
}

#[test]
fn pod_accepts_field_types_that_reference_self() {
    assert_eq!(bytes_of(&Packet::zeroed()), &[0, 0, 0]);
    assert_eq!(bytes_of(&Packet { bytes: [1, 2, 3] }), &[1, 2, 3]);
}

#[test]
fn pod_derives_when_caller_names_match_generated_names() {
    #[allow(non_upper_case_globals)]
    const value: usize = 3;
    #[allow(non_upper_case_globals)]
    const field_size: usize = 1;

    #[repr(C)]
    #[derive(Clone, Copy, Pod, Zeroable)]
    struct T {
        bytes: [u8; value + field_size],
    }

    assert_eq!(
        bytes_of(&T {
            bytes: [1, 2, 3, 4]
        }),
        &[1, 2, 3, 4]
    );
}
