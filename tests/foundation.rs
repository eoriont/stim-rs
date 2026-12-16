use stim_rs::*;

#[test]
fn core_types_round_trip() {
    let p: PauliString = "-iX_YZ".parse().unwrap();
    assert_eq!(p.to_string(), "-iX_YZ");
    assert_eq!(p.len(), 4);
    assert_eq!(p.clone(), p);
    assert!("XQ".parse::<PauliString>().is_err());
    let f: Flow = "X -> Z xor rec[-1]".parse().unwrap();
    assert_eq!(f.to_string(), "X -> Z xor rec[-1]");
    let t = Tableau::new(3).unwrap();
    assert_eq!(t.then(&t).unwrap(), t);
    assert!(t.then(&Tableau::new(2).unwrap()).is_err());
    assert_eq!(CliffordString::new(3).unwrap().to_string(), "I,I,I");
}

#[test]
fn bad_dem_text_is_an_error_not_an_abort() {
    let mut dem = DetectorErrorModel::new();
    assert!(dem.append_from_text("not a dem").is_err());
    assert!(dem.append_error(2.0, &[], "").is_err());
}

#[test]
fn handles_are_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<Circuit>();
    check::<DetectorErrorModel>();
    check::<PauliString>();
    check::<Tableau>();
}

#[test]
fn bit_table_layout() {
    let mut t = BitTable::new(2, 9);
    t.set(1, 8, true);
    assert_eq!(t.as_bytes(), &[0, 0, 0, 1]);
    assert_eq!(BitTable::from_rows(&t.to_bools(), 9).unwrap(), t);
    assert!(BitTable::from_packed(2, 9, vec![0; 3]).is_err());
}
