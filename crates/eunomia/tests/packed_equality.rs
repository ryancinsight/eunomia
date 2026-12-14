//! #286: packed containers compare by their logical elements, like `[T]` and
//! `Cow`, not by raw backing storage.

use eunomia::{Bf4, Packed4Cow, Packed4Slice, Packed4Vec, F4};

#[test]
fn trailing_backing_bytes_are_not_part_of_the_value() {
    let a = Packed4Slice::<F4>::new(&[0x21], 2).expect("fits");
    let b = Packed4Slice::<F4>::new(&[0x21, 0xFF], 2).expect("fits");
    assert!(a.into_iter().eq(b.into_iter()));
    assert_eq!(a, b);
}

#[test]
fn odd_tail_high_nibble_is_not_part_of_the_value() {
    let c = Packed4Slice::<F4>::new(&[0x51], 1).expect("fits");
    let d = Packed4Slice::<F4>::new(&[0x31], 1).expect("fits");
    assert_eq!(c.get(0), d.get(0));
    assert_eq!(c, d);

    let pushed: Packed4Vec<F4> = [F4(1)].into_iter().collect();
    let copied = Packed4Cow::<F4>::from_packed_slice(&[0x51], 1)
        .expect("fits")
        .into_owned();
    assert_eq!(pushed, copied);
}

#[test]
fn borrowed_and_owned_compare_by_content() {
    let bor = Packed4Cow::<F4>::from_packed_slice(&[0x21, 0xEE], 3).expect("fits");
    let own = Packed4Cow::owned(bor.clone().into_owned());
    assert_eq!(bor, own);
    assert_eq!(own, bor);
    assert_eq!(bor.clone().into_owned(), own.clone().into_owned());
}

#[test]
fn different_elements_or_lengths_still_differ() {
    let base = Packed4Slice::<Bf4>::new(&[0x21, 0x43], 4).expect("fits");
    // A differing element in a full pair.
    assert_ne!(base, Packed4Slice::new(&[0x21, 0x53], 4).expect("fits"));
    // A differing odd-tail low nibble.
    assert_ne!(
        Packed4Slice::<Bf4>::new(&[0x21, 0x43], 3).expect("fits"),
        Packed4Slice::new(&[0x21, 0x44], 3).expect("fits")
    );
    // A shorter prefix of the same bytes.
    assert_ne!(base, Packed4Slice::new(&[0x21, 0x43], 3).expect("fits"));
    // Every element encoding at every position of an odd and an even length.
    for len in [5usize, 6] {
        let zeros = [0u8; 3];
        let zero = Packed4Slice::<F4>::new(&zeros, len).expect("fits");
        for i in 0..len {
            for code in 1u8..16 {
                let mut bytes = [0u8; 3];
                bytes[i / 2] = if i % 2 == 0 { code } else { code << 4 };
                let one = Packed4Slice::<F4>::new(&bytes, len).expect("fits");
                assert_ne!(zero, one, "len {len} index {i} code {code}");
            }
        }
    }
}
