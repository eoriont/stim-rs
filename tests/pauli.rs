use std::collections::HashSet;
use stim_rs::*;

fn ps(s: &str) -> PauliString {
    s.parse().unwrap()
}

fn fl(s: &str) -> Flow {
    s.parse().unwrap()
}

// =========================================================================
// PauliString tests (ported from pauli_string_pybind_test.py and stim.pyi)
// =========================================================================

#[test]
fn pauli_identity_and_empty() -> Result<(), StimError> {
    let e = PauliString::empty();
    assert_eq!(e.len(), 0);
    assert!(e.is_empty());
    assert_eq!(e.sign(), PauliSign::PlusOne);
    assert_eq!(e.to_string(), "+");
    assert_eq!(PauliString::default(), e);

    let p = PauliString::new(3)?;
    assert_eq!(p.len(), 3);
    assert!(!p.is_empty());
    assert_eq!(p.get(0)?, 0);
    assert_eq!(p.get(1)?, 0);
    assert_eq!(p.get(2)?, 0);
    assert_eq!(p.sign(), PauliSign::PlusOne);
    assert_eq!(p.sign_complex(), (1.0, 0.0));
    Ok(())
}

#[test]
fn pauli_from_str() -> Result<(), StimError> {
    let p = PauliString::from_text("-_XYZ_ZYX")?;
    assert_eq!(p.len(), 8);
    assert_eq!(p.get(0)?, 0);
    assert_eq!(p.get(1)?, 1);
    assert_eq!(p.get(2)?, 2);
    assert_eq!(p.get(3)?, 3);
    assert_eq!(p.get(4)?, 0);
    assert_eq!(p.get(5)?, 3);
    assert_eq!(p.get(6)?, 2);
    assert_eq!(p.get(7)?, 1);
    assert_eq!(p.sign(), PauliSign::MinusOne);

    let p = PauliString::from_text("")?;
    assert_eq!(p.len(), 0);
    assert_eq!(p.sign(), PauliSign::PlusOne);

    let p = PauliString::from_text("X")?;
    assert_eq!(p.len(), 1);
    assert_eq!(p.get(0)?, 1);
    assert_eq!(p.sign(), PauliSign::PlusOne);

    let p = PauliString::from_text("+X")?;
    assert_eq!(p.len(), 1);
    assert_eq!(p.get(0)?, 1);
    assert_eq!(p.sign(), PauliSign::PlusOne);

    let p = PauliString::from_text("iX")?;
    assert_eq!(p.len(), 1);
    assert_eq!(p.get(0)?, 1);
    assert_eq!(p.sign(), PauliSign::PlusI);
    assert_eq!(p.sign_complex(), (0.0, 1.0));

    let p = PauliString::from_text("+iX")?;
    assert_eq!(p.len(), 1);
    assert_eq!(p.get(0)?, 1);
    assert_eq!(p.sign(), PauliSign::PlusI);

    let p = PauliString::from_text("-iX")?;
    assert_eq!(p.len(), 1);
    assert_eq!(p.get(0)?, 1);
    assert_eq!(p.sign(), PauliSign::MinusI);
    assert_eq!(p.sign_complex(), (0.0, -1.0));

    assert_eq!(ps("X5*Y10"), ps("_____X____Y"));
    assert_eq!(ps("X5*Y5"), ps("iZ5"));
    assert_eq!(ps("-X2*Y6"), ps("-__X___Y"));
    assert_eq!(ps("X6*Y6"), ps("+i______Z"));

    assert!(PauliString::from_text("A").is_err());
    assert!(PauliString::from_text("X2*").is_err());
    Ok(())
}

#[test]
fn pauli_equality() -> Result<(), StimError> {
    assert_eq!(PauliString::new(4)?, PauliString::new(4)?);
    assert_ne!(PauliString::new(3)?, PauliString::new(4)?);

    assert_eq!(ps("+X"), ps("+X"));
    assert_ne!(ps("+X"), ps("-X"));
    assert_ne!(ps("+X"), ps("+Y"));
    assert_ne!(ps("+X"), ps("-Y"));
    assert_ne!(ps("+X"), ps("+iX"));
    assert_ne!(ps("+X"), ps("-iX"));

    assert_ne!(ps("__"), ps("_X"));
    assert_ne!(ps("__"), ps("X_"));
    assert_ne!(ps("__"), ps("XX"));
    assert_eq!(ps("__"), ps("__"));
    Ok(())
}

#[test]
fn pauli_random() -> Result<(), StimError> {
    let p1 = PauliString::random(100, false, None)?;
    let p2 = PauliString::random(100, false, None)?;
    assert_eq!(p1.len(), 100);
    assert_ne!(p1, p2);

    // Deterministic seeding.
    let s1 = PauliString::random(64, true, Some(999))?;
    let s2 = PauliString::random(64, true, Some(999))?;
    let s3 = PauliString::random(64, true, Some(1000))?;
    assert_eq!(s1, s2);
    assert_ne!(s1, s3);

    let mut seen_real = HashSet::new();
    for seed in 0..200u64 {
        seen_real.insert(PauliString::random(1, false, Some(seed))?.sign());
    }
    assert_eq!(
        seen_real,
        HashSet::from([PauliSign::PlusOne, PauliSign::MinusOne])
    );

    let mut seen_imag = HashSet::new();
    for seed in 0..200u64 {
        seen_imag.insert(PauliString::random(1, true, Some(seed))?.sign());
    }
    assert_eq!(
        seen_imag,
        HashSet::from([
            PauliSign::PlusOne,
            PauliSign::MinusOne,
            PauliSign::PlusI,
            PauliSign::MinusI,
        ])
    );
    Ok(())
}

#[test]
fn pauli_str_and_debug() -> Result<(), StimError> {
    assert_eq!(PauliString::new(3)?.to_string(), "+___");
    assert_eq!(ps("XYZ").to_string(), "+XYZ");
    assert_eq!(ps("-XYZ").to_string(), "-XYZ");
    assert_eq!(ps("iXYZ").to_string(), "+iXYZ");
    assert_eq!(ps("-iXYZ").to_string(), "-iXYZ");

    assert_eq!(
        format!("{:?}", PauliString::new(3)?),
        "PauliString(\"+___\")"
    );
    assert_eq!(format!("{:?}", ps("-XYZ")), "PauliString(\"-XYZ\")");
    assert_eq!(format!("{:?}", ps("iIXYZ")), "PauliString(\"+i_XYZ\")");
    Ok(())
}

#[test]
fn pauli_weight() {
    assert_eq!(ps("+___").weight(), 0);
    assert_eq!(ps("+__X").weight(), 1);
    assert_eq!(ps("+XYZ").weight(), 3);
    assert_eq!(ps("-XXX___XXYZ").weight(), 7);
    assert_eq!(ps("").weight(), 0);
}

#[test]
fn pauli_commutes() {
    let c = |a: &str, b: &str| ps(a).commutes(&ps(b));
    assert!(c("", ""));
    assert!(c("X", "_"));
    assert!(c("X", "X"));
    assert!(!c("X", "Y"));
    assert!(!c("X", "Z"));

    assert!(c("XXXX", "YYYY"));
    assert!(c("XXXX", "YYYZ"));
    assert!(!c("XXXX", "XXXZ"));
    assert!(!c("XXXX", "___Z"));
    assert!(!c("XXXX", "Z___"));
    assert!(c("XXXX", "Z_Z_"));

    // Different lengths (1000 vs 1).
    let x1000 = ps(&"X".repeat(1000));
    let z1000 = ps(&"Z".repeat(1000));
    let x1 = ps("X");
    let z1 = ps("Z");
    assert!(x1.commutes(&x1000));
    assert!(x1000.commutes(&x1));
    assert!(z1.commutes(&z1000));
    assert!(z1000.commutes(&z1));
    assert!(!z1.commutes(&x1000));
    assert!(!x1000.commutes(&z1));
    assert!(!x1.commutes(&z1000));
    assert!(!z1000.commutes(&x1));
}

#[test]
fn pauli_product_and_negation() -> Result<(), StimError> {
    assert_eq!(&ps("") * &ps(""), ps(""));
    assert_eq!(&ps("i") * &ps("i"), ps("-"));
    assert_eq!(&ps("i") * &ps("-i"), ps("+"));
    assert_eq!(&ps("-i") * &ps("-i"), ps("-"));
    assert_eq!(&ps("i") * &ps("-"), ps("-i"));

    let x = ps("X");
    let y = ps("Y");
    let z = ps("Z");

    assert_eq!(x, PauliSign::PlusOne * &x);
    assert_eq!(x, &x * PauliSign::PlusOne);
    assert_eq!(&x * PauliSign::MinusOne, -&x);
    assert_eq!(-&x, PauliSign::MinusOne * &x);
    assert_eq!((-&x).get(0)?, 1);
    assert_eq!((-&x).sign(), PauliSign::MinusOne);
    assert_eq!(-(-&x), x);

    assert_eq!(
        &PauliString::new(10)? * &PauliString::new(11)?,
        PauliString::new(11)?
    );

    assert_eq!(&x * &z, ps("-iY"));
    assert_eq!(&x * &x, PauliString::new(1)?);
    assert_eq!(&x * &y, ps("iZ"));
    assert_eq!(&y * &x, ps("-iZ"));
    assert_eq!(&x * &y, PauliSign::PlusI * &z);
    assert_eq!(&y * &x, &z * PauliSign::MinusI);
    assert_eq!(
        x.extended_product(&y),
        (PauliSign::PlusOne, PauliSign::PlusI * &z)
    );
    assert_eq!(
        y.extended_product(&x),
        (PauliSign::PlusOne, PauliSign::MinusI * &z)
    );
    assert_eq!(
        x.extended_product(&x),
        (PauliSign::PlusOne, PauliString::new(1)?)
    );

    let xx = ps("+XX");
    let yy = ps("+YY");
    let zz = ps("+ZZ");
    assert_eq!(&xx * &zz, -&yy);
    assert_eq!(xx.extended_product(&zz), (PauliSign::PlusOne, -&yy));

    assert_eq!(&ps("X") * &ps("XX_"), ps("+_X_"));
    assert_eq!(&ps("XXXX") * &ps("_XYZ"), ps("+X_ZY"));

    // Fallible complex multiplication
    assert_eq!(x.mul_complex(0.0, 1.0)?, ps("+iX"));
    assert!(x.mul_complex(2.0, 0.0).is_err());
    Ok(())
}

#[test]
fn pauli_inplace_product_and_different_sizes() {
    let mut p = ps("X");
    p *= PauliSign::PlusI;
    assert_eq!(p, ps("iX"));
    p *= PauliSign::PlusI;
    assert_eq!(p, ps("-X"));
    p *= PauliSign::PlusI;
    assert_eq!(p, ps("-iX"));
    p *= PauliSign::PlusI;
    assert_eq!(p, ps("+X"));

    p *= ps("Z");
    assert_eq!(p, ps("-iY"));

    p *= PauliSign::MinusI;
    assert_eq!(p, ps("-Y"));
    p *= PauliSign::MinusI;
    assert_eq!(p, ps("iY"));
    p *= PauliSign::MinusI;
    assert_eq!(p, ps("+Y"));
    p *= PauliSign::MinusI;
    assert_eq!(p, ps("-iY"));

    p *= ps("i_");
    assert_eq!(p, ps("+Y"));
    p *= ps("i_");
    assert_eq!(p, ps("iY"));
    p *= ps("i_");
    assert_eq!(p, ps("-Y"));
    p *= ps("i_");
    assert_eq!(p, ps("-iY"));

    p *= ps("-i_");
    assert_eq!(p, ps("-Y"));
    p *= ps("-i_");
    assert_eq!(p, ps("iY"));
    p *= ps("-i_");
    assert_eq!(p, ps("+Y"));
    p *= ps("-i_");
    assert_eq!(p, ps("-iY"));

    // Different sizes
    let x1000 = ps(&"X".repeat(1000));
    let z1000 = ps(&"Z".repeat(1000));
    assert_eq!(&ps("") * &x1000, x1000);
    assert_eq!(&x1000 * &ps(""), x1000);
    assert_eq!(&z1000 * &ps(""), z1000);

    let mut q = ps("Z");
    q *= ps("ZZZ");
    assert_eq!(q, ps("_ZZ"));
    q *= ps("Z");
    assert_eq!(q, ps("ZZZ"));
}

#[test]
fn pauli_imaginary_phase_and_get_set_sign() -> Result<(), StimError> {
    let p = ps("IXYZ");
    let ip = ps("iIXYZ");
    assert_eq!(PauliSign::PlusI * &p, &p * PauliSign::PlusI);
    assert_eq!(&p * PauliSign::PlusI, ip);
    assert_eq!(ip, -ps("-iIXYZ"));
    assert_eq!(p.sign(), PauliSign::PlusOne);
    assert_eq!((-&p).sign(), PauliSign::MinusOne);
    assert_eq!(ip.sign(), PauliSign::PlusI);
    assert_eq!((-&ip).sign(), PauliSign::MinusI);

    let mut q = PauliString::new(2)?;
    assert_eq!(q.sign(), PauliSign::PlusOne);
    q.set_sign(PauliSign::MinusOne);
    assert_eq!(q.to_string(), "-__");
    assert_eq!(q.sign(), PauliSign::MinusOne);
    q.set_sign(PauliSign::PlusOne);
    assert_eq!(q.to_string(), "+__");
    assert_eq!(q.sign(), PauliSign::PlusOne);

    assert!(q.set_sign_complex(5.0, 0.0).is_err());
    q.set_sign_complex(0.0, 1.0)?;
    assert_eq!(q.to_string(), "+i__");
    assert_eq!(q.sign(), PauliSign::PlusI);
    q.set_sign_complex(0.0, -1.0)?;
    assert_eq!(q.to_string(), "-i__");
    assert_eq!(q.sign(), PauliSign::MinusI);

    // PauliSign arithmetic
    assert_eq!(PauliSign::PlusI * PauliSign::PlusI, PauliSign::MinusOne);
    assert_eq!(PauliSign::PlusOne / PauliSign::PlusI, PauliSign::MinusI);
    assert_eq!(-PauliSign::PlusI, PauliSign::MinusI);
    assert_eq!(PauliSign::try_from(1)?, PauliSign::PlusOne);
    assert_eq!(PauliSign::try_from(-1)?, PauliSign::MinusOne);
    assert!(PauliSign::try_from(2).is_err());
    assert_eq!(PauliSign::try_from((0.0, 1.0))?, PauliSign::PlusI);
    assert!(PauliSign::try_from((1.0, 1.0)).is_err());
    Ok(())
}

#[test]
fn pauli_get_set_item() -> Result<(), StimError> {
    let mut p = PauliString::new(5)?;
    let items: Vec<u8> = (0..p.len()).map(|i| p.get(i).unwrap()).collect();
    assert_eq!(items, vec![0, 0, 0, 0, 0]);
    assert_eq!(p.get(0)?, 0);
    p.set(0, 1)?;
    assert_eq!(p.get(0)?, 1);
    p.set_char(0, 'Y')?;
    assert_eq!(p.get(0)?, 2);
    p.set_char(0, 'Z')?;
    assert_eq!(p.get(0)?, 3);
    p.set_char(0, 'I')?;
    assert_eq!(p.get(0)?, 0);
    p.set_char(0, '_')?;
    assert_eq!(p.get(0)?, 0);

    // Negative indexing
    p.set_char_signed(-1, 'Y')?;
    assert_eq!(p.get_signed(-1)?, 2);
    assert_eq!(p.get(4)?, 2);

    // Error cases
    assert!(p.set_char(0, 't').is_err());
    assert!(p.set(0, 10).is_err());
    assert!(p.set(0, 4).is_err());
    assert!(p.get(5).is_err());
    assert!(p.get_signed(-6).is_err());
    assert!(p.set(5, 1).is_err());
    assert!(p.set_signed(-6, 1).is_err());

    assert_eq!(p.get(1)?, 0);
    p.set(1, 2)?;
    assert_eq!(p.get(1)?, 2);
    Ok(())
}

#[test]
#[allow(clippy::reversed_empty_ranges)]
fn pauli_get_slice() -> Result<(), StimError> {
    let p = ps("XXXX__YYYY__ZZZZX");
    assert_eq!(p.slice(None, Some(7), None)?, ps("XXXX__Y"));
    assert_eq!(p.slice(None, Some(-3), None)?, ps("XXXX__YYYY__ZZ"));
    assert_eq!(p.slice(None, None, Some(2))?, ps("XX_YY_ZZX"));
    assert_eq!(p.slice(None, None, Some(-1))?, ps("XZZZZ__YYYY__XXXX"));
    assert_eq!(p.slice(Some(-3), Some(3), None)?, ps(""));
    assert_eq!(p.slice(Some(-6), Some(-1), None)?, ps("_ZZZZ"));
    assert_eq!(p.slice(Some(3), Some(5), Some(-1))?, ps(""));
    assert_eq!(p.slice(Some(5), Some(3), Some(-1))?, ps("__"));
    assert_eq!(p.slice(Some(4), Some(2), Some(-1))?, ps("_X"));
    assert_eq!(p.slice(Some(2), Some(0), Some(-1))?, ps("XX"));

    // Negative-step edge cases verified against Python stim.
    let q = ps("IXYZX");
    assert_eq!(q.slice(None, None, Some(-1))?, ps("+XZYX_"));
    assert_eq!(q.slice(None, Some(0), Some(-1))?, ps("+XZYX"));
    assert_eq!(q.slice(None, Some(-1), Some(-1))?, ps("+"));
    assert_eq!(q.slice(Some(2), Some(-10), Some(-1))?, ps("+YX_"));
    assert_eq!(q.slice(Some(-10), None, Some(-1))?, ps("+"));
    assert_eq!(q.slice(Some(10), None, Some(-1))?, ps("+XZYX_"));
    assert_eq!(q.slice(None, None, Some(-2))?, ps("+XY_"));
    assert_eq!(q.slice(Some(10), Some(-10), Some(-2))?, ps("+XY_"));
    assert_eq!(ps("").slice(None, None, Some(-1))?, ps("+"));

    // Slices always have positive sign.
    assert_eq!(ps("-iXYZ").slice(Some(1), Some(3), None)?, ps("+YZ"));

    // Step == 0 is an error.
    assert!(p.slice(None, None, Some(0)).is_err());

    // Rust range slicing.
    assert_eq!(ps("_XYZ").slice_range(..2)?, ps("+_X"));
    assert_eq!(ps("_XYZ").slice_range(1..=3)?, ps("+XYZ"));
    assert_eq!(ps("_XYZ").slice_range(2..2)?, ps(""));
    assert!(ps("_XYZ").slice_range(0..5).is_err());
    assert!(ps("_XYZ").slice_range(3..1).is_err());
    Ok(())
}

#[test]
#[allow(clippy::erasing_op)]
fn pauli_copy_add_div_repeat() -> Result<(), StimError> {
    let p = ps("-i_XYZ");
    let p2 = p.copy();
    assert_eq!(p, p2);

    // Tensor product (+ / +=)
    assert_eq!(
        &PauliString::new(0)? + &PauliString::new(0)?,
        PauliString::new(0)?
    );
    assert_eq!(
        &PauliString::new(3)? + &PauliString::new(1000)?,
        PauliString::new(1003)?
    );
    assert_eq!(
        &PauliString::new(1000)? + &PauliString::new(3)?,
        PauliString::new(1003)?
    );
    assert_eq!(&ps("_XYZ") + &ps("_ZZZ_"), ps("_XYZ_ZZZ_"));
    assert_eq!(&ps("iX") + &ps("-X"), ps("-iXX"));

    let mut q = ps("iX");
    q += ps("-YY");
    assert_eq!(q, ps("-iXYY"));

    let mut r = ps("_XYZ");
    r += r.clone();
    assert_eq!(r, ps("_XYZ_XYZ"));
    for k in 1..8usize {
        r += r.clone();
        assert_eq!(r, ps(&"_XYZ_XYZ".repeat(1 << k)));
    }

    // Division (/ / /=)
    assert_eq!(&ps("+XYZ") / PauliSign::PlusOne, ps("+XYZ"));
    assert_eq!(&ps("+XYZ") / PauliSign::MinusOne, ps("-XYZ"));
    assert_eq!(&ps("+XYZ") / PauliSign::PlusI, ps("-iXYZ"));
    assert_eq!(&ps("+XYZ") / PauliSign::MinusI, ps("iXYZ"));
    assert_eq!(&ps("iXYZ") / PauliSign::PlusI, ps("XYZ"));
    assert!(ps("X").div_complex(2.0, 0.0).is_err());

    let mut d = ps("__");
    assert_eq!(&d / PauliSign::MinusOne, ps("-__"));
    assert_eq!(d, ps("__"));
    d /= PauliSign::MinusOne;
    assert_eq!(d, ps("-__"));
    d /= PauliSign::PlusI;
    assert_eq!(d, ps("i__"));
    d /= PauliSign::PlusI;
    assert_eq!(d, ps("__"));
    d /= PauliSign::MinusI;
    assert_eq!(d, ps("i__"));
    d /= PauliSign::PlusOne;
    assert_eq!(d, ps("i__"));
    assert!(d.div_complex_assign(0.0, 2.0).is_err());

    // Tensor power (* usize / usize * / *= usize)
    assert_eq!(&ps("") * 100, ps(""));
    assert_eq!(&ps("X") * 100, ps(&"X".repeat(100)));
    assert_eq!(&ps("XYZ_") * 1000, ps(&"XYZ_".repeat(1000)));
    assert_eq!(&ps("XYZ_") * 1, ps("XYZ_"));
    assert_eq!(&ps("XYZ_") * 0, ps(""));

    assert_eq!(100 * &ps(""), ps(""));
    assert_eq!(100 * &ps("X"), ps(&"X".repeat(100)));
    assert_eq!(1000 * &ps("XYZ_"), ps(&"XYZ_".repeat(1000)));
    assert_eq!(1 * &ps("XYZ_"), ps("XYZ_"));
    assert_eq!(0 * &ps("XYZ_"), ps(""));

    assert_eq!(&ps("i") * 0, ps("+"));
    assert_eq!(&ps("i") * 1, ps("i"));
    assert_eq!(&ps("i") * 2, ps("-"));
    assert_eq!(&ps("i") * 3, ps("-i"));
    assert_eq!(&ps("i") * 4, ps("+"));
    assert_eq!(&ps("i") * 5, ps("i"));

    assert_eq!(&ps("-i") * 0, ps("+"));
    assert_eq!(&ps("-i") * 1, ps("-i"));
    assert_eq!(&ps("-i") * 2, ps("-"));
    assert_eq!(&ps("-i") * 3, ps("i"));
    assert_eq!(&ps("-i") * 4, ps("+"));
    assert_eq!(&ps("-i") * 5, ps("-i"));

    assert_eq!(&ps("-") * 0, ps("+"));
    assert_eq!(&ps("-") * 1, ps("-"));
    assert_eq!(&ps("-") * 2, ps("+"));
    assert_eq!(&ps("-") * 3, ps("-"));
    assert_eq!(&ps("-") * 4, ps("+"));
    assert_eq!(&ps("-") * 5, ps("-"));

    let mut rep = ps("iXY_");
    rep *= 3usize;
    assert_eq!(rep, ps("-iXY_XY_XY_"));
    assert!(ps("XX").repeat(usize::MAX).is_err());
    Ok(())
}

#[test]
fn pauli_init_from_lists_and_maps() -> Result<(), StimError> {
    assert_eq!(PauliString::from_paulis(&[])?, PauliString::new(0)?);
    assert_eq!(PauliString::from_paulis(&[0, 1, 2, 3])?, ps("_XYZ"));
    assert!(PauliString::from_paulis(&[4]).is_err());
    assert!(PauliString::from_paulis(&[255]).is_err());

    assert_eq!(
        PauliString::from_chars(&['_', 'X', 'y', 'Z', 'I'])?,
        ps("_XYZ_")
    );
    assert!(PauliString::from_chars(&['A']).is_err());

    // from_qubit_map
    assert_eq!(PauliString::from_qubit_map([])?, ps(""));
    assert_eq!(PauliString::from_qubit_map([(2, 1), (4, 3)])?, ps("__X_Z"));
    assert_eq!(PauliString::from_qubit_map([(0, 1), (1, 2)])?, ps("XY"));
    assert_eq!(
        PauliString::from_qubit_map([(1, 1), (3, 2), (5, 3)])?,
        ps("_X_Y_Z")
    );
    assert_eq!(
        PauliString::from_qubit_map([(1, 0), (3, 0), (4, 0)])?,
        ps("_____")
    );
    assert!(PauliString::from_qubit_map([(0, 4)]).is_err());

    // from_pauli_groups
    assert_eq!(
        PauliString::from_pauli_groups([(1, vec![0]), (3, vec![1])])?,
        ps("XZ")
    );
    assert_eq!(
        PauliString::from_pauli_groups([(1, vec![2]), (3, vec![4]), (2, vec![6]), (0, vec![5]),])?,
        ps("__X_Z_Y")
    );
    assert_eq!(
        PauliString::from_pauli_groups([(0, vec![9])])?,
        PauliString::new(10)?
    );
    assert_eq!(PauliString::from_pauli_groups([(0, vec![])])?, ps(""));

    // Acceptable collisions (same Pauli or trivial I).
    assert_eq!(
        PauliString::from_pauli_groups([(1, vec![2]), (0, vec![2])])?,
        ps("__X")
    );
    assert_eq!(
        PauliString::from_pauli_groups([(1, vec![2]), (1, vec![2])])?,
        ps("__X")
    );
    assert_eq!(
        PauliString::from_pauli_groups([
            (1, vec![2]),
            (0, vec![0, 1, 2, 3]),
            (3, vec![0]),
            (2, vec![1]),
        ])?,
        ps("ZYX_")
    );

    // Conflicting non-trivial Paulis at same qubit.
    assert!(PauliString::from_pauli_groups([(1, vec![0]), (2, vec![0])]).is_err());
    assert!(PauliString::from_pauli_groups([(3, vec![1]), (2, vec![4, 1])]).is_err());
    assert!(PauliString::from_pauli_groups([(4, vec![0])]).is_err());
    Ok(())
}

#[test]
fn pauli_to_from_numpy() -> Result<(), StimError> {
    let p = ps("_XYZ___XYXZYZ");
    let (xs, zs) = p.to_numpy();
    assert_eq!(
        xs,
        vec![false, true, true, false, false, false, false, true, true, true, false, true, false]
    );
    assert_eq!(
        zs,
        vec![false, false, true, true, false, false, false, false, true, false, true, true, true]
    );

    let (xs_p, zs_p) = p.to_numpy_bit_packed();
    assert_eq!(xs_p, vec![0x86, 0x0B]);
    assert_eq!(zs_p, vec![0x0C, 0x1D]);

    // Docstring example
    let (xs_d, zs_d) = ps("XXXXYYYZZ").to_numpy_bit_packed();
    assert_eq!(xs_d, vec![127, 0]);
    assert_eq!(zs_d, vec![240, 1]);

    // from_numpy unpacked
    let p2 = PauliString::from_numpy(&xs, &zs, PauliSign::PlusOne)?;
    assert_eq!(p2, p);

    // from_numpy bit packed
    let p3 =
        PauliString::from_numpy_bit_packed(&[0x86, 0x0B], &[0x0C, 0x1D], 13, PauliSign::PlusOne)?;
    assert_eq!(p3, p);
    let p4 =
        PauliString::from_numpy_bit_packed(&[0x86, 0x0B], &[0x0C, 0x1D], 15, PauliSign::PlusI)?;
    assert_eq!(p4, ps("i_XYZ___XYXZYZ__"));

    // Error cases (mismatched lengths and invalid packed num_qubits)
    assert!(PauliString::from_numpy(&xs, &zs[..zs.len() - 1], PauliSign::PlusOne).is_err());
    assert!(PauliString::from_numpy_bit_packed(
        &[0x86, 0x0B],
        &[0x0C, 0x1D],
        100,
        PauliSign::PlusOne
    )
    .is_err());
    assert!(PauliString::from_numpy_bit_packed(
        &[0x86, 0x0B],
        &[0x0C, 0x1D],
        0,
        PauliSign::PlusOne
    )
    .is_err());
    assert!(PauliString::from_numpy_bit_packed(
        &[0x86, 0x0B],
        &[0x0C, 0x1D],
        8,
        PauliSign::PlusOne
    )
    .is_err());
    assert!(PauliString::from_numpy_bit_packed(
        &[0x86, 0x0B],
        &[0x0C, 0x1D],
        17,
        PauliSign::PlusOne
    )
    .is_err());
    assert!(PauliString::from_numpy_bit_packed(&[], &[0x0C, 0x1D], 9, PauliSign::PlusOne).is_err());
    assert!(
        PauliString::from_numpy_bit_packed(&[0x86], &[0x0C, 0x1D], 9, PauliSign::PlusOne).is_err()
    );
    assert!(
        PauliString::from_numpy_bit_packed(&[0x86, 0x0B], &[0x0C], 9, PauliSign::PlusOne).is_err()
    );

    // Round trips across sizes including SIMD boundaries.
    for n in [0usize, 1, 41, 42, 1023, 1024, 1025] {
        let pr = PauliString::random(n, true, Some(n as u64 + 7))?;
        let (rx, rz) = pr.to_numpy();
        assert_eq!(PauliString::from_numpy(&rx, &rz, pr.sign())?, pr);
        let (rxp, rzp) = pr.to_numpy_bit_packed();
        assert_eq!(
            PauliString::from_numpy_bit_packed(&rxp, &rzp, n, pr.sign())?,
            pr
        );
    }
    Ok(())
}

#[test]
fn pauli_to_and_from_unitary_matrix() -> Result<(), StimError> {
    const Z: (f32, f32) = (0.0, 0.0);
    const P1: (f32, f32) = (1.0, 0.0);
    const M1: (f32, f32) = (-1.0, 0.0);
    const PI: (f32, f32) = (0.0, 1.0);
    const MI: (f32, f32) = (0.0, -1.0);

    assert_eq!(ps("").to_unitary_matrix("little")?, vec![vec![P1]]);
    assert_eq!(ps("-").to_unitary_matrix("big")?, vec![vec![M1]]);
    assert_eq!(ps("i").to_unitary_matrix("big")?, vec![vec![PI]]);
    assert_eq!(ps("-i").to_unitary_matrix("big")?, vec![vec![MI]]);
    assert_eq!(
        ps("I").to_unitary_matrix("little")?,
        vec![vec![P1, Z], vec![Z, P1]]
    );
    assert_eq!(
        ps("X").to_unitary_matrix("little")?,
        vec![vec![Z, P1], vec![P1, Z]]
    );
    assert_eq!(
        ps("Y").to_unitary_matrix("little")?,
        vec![vec![Z, MI], vec![PI, Z]]
    );
    assert_eq!(
        ps("iY").to_unitary_matrix("little")?,
        vec![vec![Z, P1], vec![M1, Z]]
    );
    assert_eq!(
        ps("Z").to_unitary_matrix("little")?,
        vec![vec![P1, Z], vec![Z, M1]]
    );
    assert_eq!(
        ps("-Z").to_unitary_matrix("little")?,
        vec![vec![M1, Z], vec![Z, P1]]
    );
    assert_eq!(
        ps("YY").to_unitary_matrix("little")?,
        vec![
            vec![Z, Z, Z, M1],
            vec![Z, Z, P1, Z],
            vec![Z, P1, Z, Z],
            vec![M1, Z, Z, Z],
        ]
    );
    assert_eq!(
        ps("-YZ").to_unitary_matrix("little")?,
        vec![
            vec![Z, PI, Z, Z],
            vec![MI, Z, Z, Z],
            vec![Z, Z, Z, MI],
            vec![Z, Z, PI, Z],
        ]
    );
    let xyz_mat = vec![
        vec![Z, Z, Z, MI, Z, Z, Z, Z],
        vec![Z, Z, MI, Z, Z, Z, Z, Z],
        vec![Z, PI, Z, Z, Z, Z, Z, Z],
        vec![PI, Z, Z, Z, Z, Z, Z, Z],
        vec![Z, Z, Z, Z, Z, Z, Z, PI],
        vec![Z, Z, Z, Z, Z, Z, PI, Z],
        vec![Z, Z, Z, Z, Z, MI, Z, Z],
        vec![Z, Z, Z, Z, MI, Z, Z, Z],
    ];
    assert_eq!(ps("XYZ").to_unitary_matrix("little")?, xyz_mat);
    assert_eq!(ps("ZYX").to_unitary_matrix("big")?, xyz_mat);

    // from_unitary_matrix
    assert_eq!(
        PauliString::from_unitary_matrix(&[[P1]], "little", false)?,
        ps("")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&[[M1]], "little", false)?,
        ps("-")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&[[PI]], "little", false)?,
        ps("i")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&[[MI]], "little", false)?,
        ps("-i")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&[[P1, Z], [Z, P1]], "little", false)?,
        ps("I")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&[[Z, P1], [P1, Z]], "little", false)?,
        ps("X")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&[[Z, MI], [PI, Z]], "little", false)?,
        ps("Y")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&[[P1, Z], [Z, M1]], "little", false)?,
        ps("Z")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&[[Z, P1], [M1, Z]], "little", false)?,
        ps("iY")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&[[Z, PI], [MI, Z]], "little", false)?,
        ps("-Y")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&[[PI, Z], [Z, MI]], "little", false)?,
        ps("iZ")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&[[M1, Z], [Z, P1]], "little", false)?,
        ps("-Z")
    );

    // unsigned=true with arbitrary global phase (1j**0.1 = cos(pi/20) + i sin(pi/20))
    let theta = std::f32::consts::FRAC_PI_2 * 0.1;
    let phase = (theta.cos(), theta.sin());
    let neg_phase = (-phase.0, -phase.1);
    assert_eq!(
        PauliString::from_unitary_matrix(&[[M1]], "little", true)?,
        ps("")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&[[Z, phase], [neg_phase, Z]], "little", true)?,
        ps("Y")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&xyz_mat, "little", false)?,
        ps("XYZ")
    );
    assert_eq!(
        PauliString::from_unitary_matrix(&xyz_mat, "big", false)?,
        ps("ZYX")
    );

    // Scale xyz_mat by phase (a + bi) * (c + di)
    let scaled_xyz: Vec<Vec<(f32, f32)>> = xyz_mat
        .iter()
        .map(|row| {
            row.iter()
                .map(|&(re, im)| (re * phase.0 - im * phase.1, re * phase.1 + im * phase.0))
                .collect()
        })
        .collect();
    assert_eq!(
        PauliString::from_unitary_matrix(&scaled_xyz, "big", true)?,
        ps("ZYX")
    );

    // Invalid endian
    assert!(ps("X").to_unitary_matrix("middle").is_err());
    assert!(PauliString::from_unitary_matrix(&[[P1]], "middle", false).is_err());
    // Too many qubits
    assert!(PauliString::new(32)?.to_unitary_matrix("little").is_err());

    // Error detection (ported from test_from_unitary_matrix_detect_bad_matrix)
    let empty_mat: &[&[(f32, f32)]] = &[];
    assert!(PauliString::from_unitary_matrix(empty_mat, "little", false).is_err());
    let empty_row: &[&[(f32, f32)]] = &[&[]];
    assert!(PauliString::from_unitary_matrix(empty_row, "little", false).is_err());
    assert!(PauliString::from_unitary_matrix(&[[Z]], "little", false).is_err());
    assert!(PauliString::from_unitary_matrix(&[[(0.5, 0.0)]], "little", false).is_err());
    assert!(PauliString::from_unitary_matrix(&[[P1, Z]], "little", false).is_err());
    assert!(PauliString::from_unitary_matrix(&[[P1], [Z]], "little", false).is_err());
    let jagged: &[&[(f32, f32)]] = &[&[Z, P1], &[P1]];
    assert!(PauliString::from_unitary_matrix(jagged, "little", false).is_err());
    assert!(PauliString::from_unitary_matrix(&[[P1, P1], [Z, P1]], "little", false).is_err());
    assert!(PauliString::from_unitary_matrix(&[[P1, Z], [P1, Z]], "little", false).is_err());
    assert!(PauliString::from_unitary_matrix(&[[P1, Z, Z], [Z, P1, Z]], "little", false).is_err());
    assert!(PauliString::from_unitary_matrix(&[[P1, Z], [Z, PI]], "little", false).is_err());
    assert!(PauliString::from_unitary_matrix(
        &[[P1, Z, Z], [Z, P1, Z], [Z, Z, P1]],
        "little",
        false
    )
    .is_err());
    assert!(PauliString::from_unitary_matrix(
        &[[P1, Z, Z, Z], [Z, P1, Z, Z], [Z, Z, Z, P1], [Z, Z, P1, Z],],
        "little",
        false
    )
    .is_err());
    assert!(PauliString::from_unitary_matrix(
        &[[P1, Z, Z, Z], [Z, P1, Z, Z], [Z, Z, P1, Z], [Z, Z, Z, M1],],
        "little",
        false
    )
    .is_err());

    // Roundtrip fuzz over n in 0..8 and both endians
    for n in 0..8usize {
        for endian in ["little", "big"] {
            let pr = PauliString::random(n, true, Some((n as u64) * 31 + endian.len() as u64))?;
            let u = pr.to_unitary_matrix(endian)?;
            let back = PauliString::from_unitary_matrix(&u, endian, false)?;
            assert_eq!(pr, back);
        }
    }
    Ok(())
}

#[test]
fn pauli_before_after_circuit_and_resets() -> Result<(), StimError> {
    let before = ps("XXXYYYZZZ");
    let after = ps("XYXYZYXZZ");
    let c = Circuit::from_text("C_XYZ 1 4 6")?;
    assert_eq!(before.after(&c)?, after);
    assert_eq!(after.before(&c)?, before);

    // Imaginary sign preserved
    assert_eq!(ps("iX").after(&Circuit::from_text("H 0")?)?, ps("+iZ"));
    assert_eq!(ps("-iX").before(&Circuit::from_text("S 0")?)?, ps("+iY"));

    // Reset & measurement propagation
    assert_eq!(ps("Z").before(&Circuit::from_text("R 0")?)?, ps("_"));
    assert_eq!(ps("Z").before(&Circuit::from_text("MR 0")?)?, ps("_"));
    assert_eq!(ps("Z").before(&Circuit::from_text("M 0")?)?, ps("Z"));

    assert_eq!(ps("X").before(&Circuit::from_text("RX 0")?)?, ps("_"));
    assert_eq!(ps("X").before(&Circuit::from_text("MRX 0")?)?, ps("_"));
    assert_eq!(ps("X").before(&Circuit::from_text("MX 0")?)?, ps("X"));

    assert_eq!(ps("Y").before(&Circuit::from_text("RY 0")?)?, ps("_"));
    assert_eq!(ps("Y").before(&Circuit::from_text("MRY 0")?)?, ps("_"));
    assert_eq!(ps("Y").before(&Circuit::from_text("MY 0")?)?, ps("Y"));

    assert_eq!(ps("_").after(&Circuit::from_text("R 0")?)?, ps("_"));
    assert_eq!(ps("Z").after(&Circuit::from_text("M 0")?)?, ps("Z"));

    // Anticommuting / non-deterministic errors
    for circuit_src in [
        "RX 0",
        "RY 0",
        "MRX 0",
        "MRY 0",
        "MX 0",
        "MY 0",
        "X_ERROR(0.1) 0",
    ] {
        assert!(ps("Z").before(&Circuit::from_text(circuit_src)?).is_err());
    }
    assert!(ps("X").after(&Circuit::from_text("R 0")?).is_err());
    assert!(ps("X").after(&Circuit::from_text("M 0")?).is_err());
    assert!(ps("X").after(&Circuit::from_text("H 5")?).is_err());

    // Tableau conjugation using PauliString::to_tableau (integration-level check)
    let tab_z = ps("Z").to_tableau();
    assert_eq!(ps("X").after_tableau(&tab_z, &[0])?, ps("-X"));
    assert_eq!(ps("X").before_tableau(&tab_z, &[0])?, ps("-X"));
    assert_eq!(ps("Z").after_tableau(&tab_z, &[0])?, ps("+Z"));
    Ok(())
}

#[test]
fn pauli_iter_all() -> Result<(), StimError> {
    assert_eq!(
        PauliString::iter_all(0, PauliStringIterOptions::default())?.collect::<Vec<_>>(),
        vec![PauliString::new(0)?]
    );
    assert_eq!(
        PauliString::iter_all(1, PauliStringIterOptions::default())?.collect::<Vec<_>>(),
        vec![ps("_"), ps("X"), ps("Y"), ps("Z")]
    );
    assert_eq!(
        PauliString::iter_all(
            1,
            PauliStringIterOptions {
                max_weight: Some(-1),
                ..Default::default()
            }
        )?
        .collect::<Vec<_>>(),
        Vec::<PauliString>::new()
    );
    assert_eq!(
        PauliString::iter_all(
            1,
            PauliStringIterOptions {
                max_weight: Some(0),
                ..Default::default()
            }
        )?
        .collect::<Vec<_>>(),
        vec![ps("_")]
    );
    assert_eq!(
        PauliString::iter_all(
            1,
            PauliStringIterOptions {
                min_weight: 1,
                max_weight: Some(1),
                ..Default::default()
            }
        )?
        .collect::<Vec<_>>(),
        vec![ps("X"), ps("Y"), ps("Z")]
    );
    assert_eq!(
        PauliString::iter_all(
            2,
            PauliStringIterOptions {
                min_weight: 1,
                max_weight: Some(1),
                allowed_paulis: "XY".to_string(),
            }
        )?
        .collect::<Vec<_>>(),
        vec![ps("X_"), ps("Y_"), ps("_X"), ps("_Y")]
    );

    // Docstring example for num_qubits=3, min_weight=1, max_weight=2, allowed_paulis="XZ"
    let got: Vec<String> = PauliString::iter_all(
        3,
        PauliStringIterOptions {
            min_weight: 1,
            max_weight: Some(2),
            allowed_paulis: "XZ".to_string(),
        },
    )?
    .map(|p| p.to_string())
    .collect();
    assert_eq!(
        got,
        vec![
            "+X__", "+Z__", "+_X_", "+_Z_", "+__X", "+__Z", "+XX_", "+XZ_", "+ZX_", "+ZZ_", "+X_X",
            "+X_Z", "+Z_X", "+Z_Z", "+_XX", "+_XZ", "+_ZX", "+_ZZ",
        ]
    );

    // Empty allowed_paulis with min_weight=0 yields only identity.
    assert_eq!(
        PauliString::iter_all(
            2,
            PauliStringIterOptions {
                allowed_paulis: String::new(),
                ..Default::default()
            }
        )?
        .collect::<Vec<_>>(),
        vec![ps("__")]
    );

    // Invalid allowed_paulis
    assert!(PauliString::iter_all(
        2,
        PauliStringIterOptions {
            allowed_paulis: "A".to_string(),
            ..Default::default()
        }
    )
    .is_err());

    // Reusable via Clone and restart()
    let mut it = PauliString::iter_all(2, PauliStringIterOptions::default())?;
    let vs1: Vec<_> = it.clone().collect();
    let vs2: Vec<_> = it.clone().collect();
    assert_eq!(vs1, vs2);
    assert_eq!(vs1.len(), 16);
    assert_eq!(it.by_ref().count(), 16);
    assert!(it.next().is_none());
    it.restart();
    assert_eq!(it.collect::<Vec<_>>(), vs1);
    Ok(())
}

#[test]
fn pauli_indices_tests() -> Result<(), StimError> {
    assert_eq!(
        PauliString::empty().pauli_indices("XYZ")?,
        Vec::<usize>::new()
    );
    assert_eq!(
        PauliString::empty().pauli_indices("X")?,
        Vec::<usize>::new()
    );
    assert_eq!(
        PauliString::empty().pauli_indices("I")?,
        Vec::<usize>::new()
    );
    assert_eq!(
        PauliString::new(5)?.pauli_indices("XYZ")?,
        Vec::<usize>::new()
    );
    assert_eq!(
        PauliString::new(5)?.pauli_indices("X")?,
        Vec::<usize>::new()
    );
    assert_eq!(
        PauliString::new(5)?.pauli_indices("I")?,
        vec![0, 1, 2, 3, 4]
    );
    assert_eq!(ps("X1000").pauli_indices("XYZ")?, vec![1000]);
    assert_eq!(ps("Y1000").pauli_indices("XYZ")?, vec![1000]);
    assert_eq!(ps("Z1000").pauli_indices("XYZ")?, vec![1000]);
    assert_eq!(ps("X1000").pauli_indices("YZ")?, Vec::<usize>::new());
    assert_eq!(ps("Y1000").pauli_indices("XZ")?, Vec::<usize>::new());
    assert_eq!(ps("Z1000").pauli_indices("XY")?, Vec::<usize>::new());
    assert_eq!(ps("X1000").pauli_indices("X")?, vec![1000]);
    assert_eq!(ps("Y1000").pauli_indices("Y")?, vec![1000]);
    assert_eq!(ps("Z1000").pauli_indices("Z")?, vec![1000]);

    assert_eq!(ps("_XYZ").pauli_indices("x")?, vec![1]);
    assert_eq!(ps("_XYZ").pauli_indices("X")?, vec![1]);
    assert_eq!(ps("_XYZ").pauli_indices("y")?, vec![2]);
    assert_eq!(ps("_XYZ").pauli_indices("Y")?, vec![2]);
    assert_eq!(ps("_XYZ").pauli_indices("z")?, vec![3]);
    assert_eq!(ps("_XYZ").pauli_indices("Z")?, vec![3]);
    assert_eq!(ps("_XYZ").pauli_indices("I")?, vec![0]);
    assert_eq!(ps("_XYZ").pauli_indices("_")?, vec![0]);
    assert_eq!(ps("-X103*Y100").pauli_indices("XYZ")?, vec![100, 103]);
    assert_eq!(
        ps("_____X___Y____Z___").pauli_indices("IY")?,
        vec![0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 15, 16, 17]
    );
    assert!(ps("_XYZ").pauli_indices("k").is_err());
    Ok(())
}

// =========================================================================
// Flow tests (ported from flow_pybind_test.py and stim.pyi)
// =========================================================================

#[test]
fn flow_basics() -> Result<(), StimError> {
    let f = Flow::empty();
    assert_eq!(f, Flow::default());
    assert_eq!(f.input_copy(), PauliString::new(0)?);
    assert_eq!(f.output_copy(), PauliString::new(0)?);
    assert_eq!(f.measurements_copy(), Vec::<i32>::new());
    assert_eq!(f.included_observables_copy(), Vec::<u32>::new());
    assert_eq!(f.to_string(), "1 -> 1");
    assert_eq!(format!("{f:?}"), "Flow(\"1 -> 1\")");

    let f = Flow::new(FlowOptions {
        input: Some(ps("XX")),
        output: Some(ps("-YYZ")),
        measurements: vec![-1, 2, 3],
        included_observables: vec![],
    })?;
    assert_eq!(f.input_copy(), ps("XX"));
    assert_eq!(f.output_copy(), ps("-YYZ"));
    assert_eq!(f.measurements_copy(), vec![-1, 2, 3]);
    assert_eq!(
        f.to_string(),
        "XX -> -YYZ xor rec[-1] xor rec[2] xor rec[3]"
    );
    assert_eq!(
        format!("{f:?}"),
        "Flow(\"XX -> -YYZ xor rec[-1] xor rec[2] xor rec[3]\")"
    );

    let f = Flow::from_text("-X1*Z2 -> Y3 xor rec[-1]")?;
    assert_eq!(f.input_copy(), ps("-_XZ"));
    assert_eq!(f.output_copy(), ps("___Y"));
    assert_eq!(f.measurements_copy(), vec![-1]);
    assert_eq!(f.to_string(), "-_XZ -> ___Y xor rec[-1]");

    let f = Flow::from_text("X20 -> Y xor rec[-1]")?;
    assert_eq!(f.input_copy(), ps("X20"));
    assert_eq!(f.output_copy(), ps("Y"));
    assert_eq!(f.measurements_copy(), vec![-1]);
    assert_eq!(f.to_string(), "X20 -> Y0 xor rec[-1]");

    let f = Flow::from_text("X20*I21 -> Y xor rec[-1]")?;
    assert_eq!(f.input_copy(), ps("____________________X_"));
    assert_eq!(f.output_copy(), ps("Y"));
    assert_eq!(f.measurements_copy(), vec![-1]);
    assert_eq!(f.to_string(), "____________________X_ -> Y xor rec[-1]");

    // Imaginary input & output cancel to Hermitian flow.
    let f = Flow::from_text("iX -> iY")?;
    assert_eq!(f.input_copy(), ps("X"));
    assert_eq!(f.output_copy(), ps("Y"));
    let f = Flow::from_text("iX -> -iY")?;
    assert_eq!(f.input_copy(), ps("X"));
    assert_eq!(f.output_copy(), ps("-Y"));
    let f = Flow::new(FlowOptions {
        input: Some(ps("iX")),
        output: Some(ps("iY")),
        ..Default::default()
    })?;
    assert_eq!(f.input_copy(), ps("X"));
    assert_eq!(f.output_copy(), ps("Y"));

    // Anti-Hermitian flows rejected.
    assert!(Flow::from_text("iX -> Y").is_err());
    assert!(Flow::new(FlowOptions {
        input: Some(ps("iX")),
        output: Some(ps("Y")),
        ..Default::default()
    })
    .is_err());
    assert!(Flow::from_text("not a flow").is_err());

    // GateTarget measurement helper
    let mut opts = FlowOptions {
        measurements: vec![2, -1],
        ..Default::default()
    };
    opts.push_measurement_target(GateTarget::rec(-1)?)?;
    assert!(opts.push_measurement_target(GateTarget::qubit(0)?).is_err());
    let f = Flow::new(opts)?;
    assert_eq!(f.measurements_copy(), vec![2]);
    Ok(())
}

#[test]
fn flow_equality_and_canonicalization() -> Result<(), StimError> {
    assert_eq!(fl("X -> Y"), fl("X -> Y"));
    assert_ne!(fl("X -> X"), fl("X -> Y"));
    assert_eq!(fl("X -> X xor rec[-1]"), fl("X -> X xor rec[-1]"));
    assert_ne!(fl("X -> X xor rec[-1]"), fl("Y -> X xor rec[-1]"));
    assert_ne!(fl("X -> X xor rec[-1]"), fl("X -> Y xor rec[-1]"));
    assert_ne!(fl("X -> X xor rec[-1]"), fl("X -> X xor rec[-2]"));

    assert_eq!(
        Flow::new(FlowOptions {
            measurements: vec![4, 0, 4],
            ..Default::default()
        })?,
        Flow::new(FlowOptions {
            measurements: vec![0],
            ..Default::default()
        })?
    );
    assert_eq!(
        Flow::new(FlowOptions {
            included_observables: vec![4, 0, 4],
            ..Default::default()
        })?,
        Flow::new(FlowOptions {
            included_observables: vec![0],
            ..Default::default()
        })?
    );
    assert_eq!(
        Flow::from_text("X2 -> Y2*Y2 xor rec[-2] xor rec[-2]")?,
        fl("__X -> ___")
    );
    assert_eq!(
        Flow::from_text("X -> Y xor obs[3] xor obs[3] xor obs[3]")?,
        fl("X -> Y xor obs[3]")
    );
    assert_eq!(
        Flow::new(FlowOptions {
            included_observables: vec![3, 2],
            ..Default::default()
        })?
        .included_observables_copy(),
        vec![2, 3]
    );
    Ok(())
}

#[test]
fn flow_multiplication() -> Result<(), StimError> {
    assert_eq!(&fl("XYZ -> 1") * &fl("1 -> XYZ"), fl("XYZ -> XYZ"));
    assert_eq!(&fl("XX_ -> 1") * &fl("_XX -> 1"), fl("X_X -> 1"));
    assert_eq!(&fl("1 -> XX_") * &fl("1 -> _XX"), fl("1 -> X_X"));
    assert_eq!(
        &fl("1 -> rec[-1] xor rec[-3]") * &fl("1 -> rec[-1] xor rec[-2]"),
        fl("1 -> rec[-2] xor rec[-3]")
    );
    assert_eq!(
        &fl("1 -> obs[1] xor obs[3]") * &fl("1 -> obs[1] xor obs[2]"),
        fl("1 -> obs[2] xor obs[3]")
    );
    assert_eq!(&fl("X -> X") * &fl("Z -> Z"), fl("Y -> Y"));
    assert_eq!(&fl("1 -> XX") * &fl("1 -> ZZ"), fl("1 -> -YY"));
    assert_eq!(&fl("1 -> obs[1]") * &fl("1 -> obs[1]"), fl("1 -> 1"));
    assert_eq!(&fl("1 -> rec[1]") * &fl("1 -> rec[1]"), fl("1 -> 1"));
    assert_eq!(
        &fl("X -> rec[-1]") * &fl("X -> rec[-2]"),
        fl("_ -> rec[-2] xor rec[-1]")
    );

    // Fallible multiplication errors on anticommuting flows.
    assert!(fl("1 -> X").mul(&fl("1 -> Y")).is_err());
    assert!(fl("1 -> Y").mul(&fl("1 -> X")).is_err());
    Ok(())
}
