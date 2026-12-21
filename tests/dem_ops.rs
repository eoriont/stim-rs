use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use stim_rs::*;

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let base = Path::new(env!("CARGO_TARGET_TMPDIR"));
        let path = base.join(format!("dem_ops_{label}_{}_{id}", std::process::id()));
        fs::create_dir_all(&path).expect("failed to create test temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

// ============================================================================
// DemTarget tests (ported from detector_error_model_target_pybind_test.py)
// ============================================================================

#[test]
fn dem_target_equality() -> Result<(), StimError> {
    assert_eq!(
        target_relative_detector_id(5)?,
        target_relative_detector_id(5)?
    );
    assert_ne!(
        target_relative_detector_id(4)?,
        target_relative_detector_id(5)?
    );
    assert_ne!(
        target_relative_detector_id(5)?,
        target_logical_observable_id(5)?
    );
    assert_eq!(
        target_logical_observable_id(5)?,
        target_logical_observable_id(5)?
    );
    assert_ne!(target_relative_detector_id(5)?, target_separator());
    assert_eq!(target_separator(), target_separator());
    Ok(())
}

#[test]
fn dem_target_str() -> Result<(), StimError> {
    assert_eq!(target_relative_detector_id(5)?.to_string(), "D5");
    assert_eq!(target_logical_observable_id(6)?.to_string(), "L6");
    assert_eq!(target_separator().to_string(), "^");
    Ok(())
}

#[test]
fn dem_target_properties() -> Result<(), StimError> {
    assert_eq!(target_relative_detector_id(6)?.val()?, 6);
    assert_eq!(target_relative_detector_id(5)?.val()?, 5);
    assert!(target_relative_detector_id(5)?.is_relative_detector_id());
    assert!(!target_relative_detector_id(5)?.is_logical_observable_id());
    assert!(!target_relative_detector_id(5)?.is_separator());

    assert_eq!(target_logical_observable_id(6)?.val()?, 6);
    assert_eq!(target_logical_observable_id(5)?.val()?, 5);
    assert!(!target_logical_observable_id(5)?.is_relative_detector_id());
    assert!(target_logical_observable_id(5)?.is_logical_observable_id());
    assert!(!target_logical_observable_id(5)?.is_separator());

    assert!(!target_separator().is_relative_detector_id());
    assert!(!target_separator().is_logical_observable_id());
    assert!(target_separator().is_separator());
    let err = target_separator().val().unwrap_err().to_string();
    assert!(err.contains("Separator"), "unexpected error: {err}");
    Ok(())
}

#[test]
fn dem_target_static_constructors_and_hashable() -> Result<(), StimError> {
    assert_eq!(
        DemTarget::relative_detector_id(5)?,
        target_relative_detector_id(5)?
    );
    assert_eq!(
        DemTarget::logical_observable_id(5)?,
        target_logical_observable_id(5)?
    );
    assert_eq!(DemTarget::separator(), target_separator());

    let a = DemTarget::relative_detector_id(3)?;
    let b = DemTarget::logical_observable_id(5)?;
    let c = DemTarget::relative_detector_id(3)?;
    let set: HashSet<DemTarget> = [a, b, c].into_iter().collect();
    assert_eq!(set.len(), 2);
    Ok(())
}

#[test]
fn dem_target_from_str_and_bounds() -> Result<(), StimError> {
    assert_eq!("D0".parse::<DemTarget>()?, target_relative_detector_id(0)?);
    assert_eq!("D5".parse::<DemTarget>()?, target_relative_detector_id(5)?);
    assert_eq!("L0".parse::<DemTarget>()?, target_logical_observable_id(0)?);
    assert_eq!("L5".parse::<DemTarget>()?, target_logical_observable_id(5)?);
    assert_eq!("^".parse::<DemTarget>()?, target_separator());

    let max_det = (1u64 << 62) - 1;
    assert_eq!(
        DemTarget::from_text(&format!("D{max_det}"))?,
        target_relative_detector_id(max_det)?
    );
    assert_eq!(
        DemTarget::from_text(&format!("L{}", 0xFFFF_FFFFu64))?,
        target_logical_observable_id(0xFFFF_FFFF)?
    );

    assert!(DemTarget::from_text(&format!("D{}", 1u64 << 62)).is_err());
    assert!(DemTarget::from_text(&format!("L{}", 0x1_0000_0000u64)).is_err());
    assert!(DemTarget::from_text("L-1").is_err());
    assert!(DemTarget::from_text("X5").is_err());
    assert!(DemTarget::from_text("5").is_err());
    assert!(DemTarget::from_text("").is_err());

    assert!(DemTarget::relative_detector_id(1u64 << 62).is_err());
    assert!(DemTarget::logical_observable_id(0x1_0000_0000).is_err());
    Ok(())
}

#[test]
fn dem_target_checked_shift_safety() -> Result<(), StimError> {
    let d5 = DemTarget::relative_detector_id(5)?;
    assert_eq!(d5.checked_shift(3)?, DemTarget::relative_detector_id(8)?);
    assert_eq!(d5.checked_shift(-5)?, DemTarget::relative_detector_id(0)?);
    assert_eq!(d5.shift(2), DemTarget::relative_detector_id(7)?);
    assert!(d5.checked_shift(-6).is_err());
    assert!(DemTarget::relative_detector_id((1u64 << 62) - 1)?
        .checked_shift(1)
        .is_err());

    let l3 = DemTarget::logical_observable_id(3)?;
    assert_eq!(l3.checked_shift(10)?, l3);
    assert_eq!(
        DemTarget::separator().checked_shift(10)?,
        DemTarget::separator()
    );

    // Struct literal with out-of-range value must return Err instead of aborting.
    let bad_obs = DemTarget {
        kind: DemTargetKind::ObservableId,
        value: u64::MAX,
    };
    assert!(bad_obs.checked_shift(0).is_err());
    let bad_det = DemTarget {
        kind: DemTargetKind::RelativeDetectorId,
        value: u64::MAX,
    };
    assert!(bad_det.checked_shift(0).is_err());
    Ok(())
}

// ============================================================================
// DemInstruction tests (ported from dem_instruction_pybind_test.py)
// ============================================================================

#[test]
fn dem_instruction_args_targets_type_equality() -> Result<(), StimError> {
    let i1 = DemInstruction::new("error", &[0.25], &[target_relative_detector_id(3)?], "")?;
    assert_eq!(i1.args_copy(), vec![0.25]);
    assert_eq!(i1.instruction_type(), "error");

    let i2 = DemInstruction::new("ERROR", &[0.125], &[target_relative_detector_id(3)?], "")?;
    assert_eq!(i2.args_copy(), vec![0.125]);
    assert_eq!(i2.instruction_type(), "error");

    let s1 = DemInstruction::new("shift_detectors", &[], &[1u64], "")?;
    assert_eq!(s1.args_copy(), Vec::<f64>::new());
    assert_eq!(s1.targets_copy(), vec![DemInstructionTarget::Shift(1)]);
    assert_eq!(s1.instruction_type(), "shift_detectors");

    let s2 = DemInstruction::new("shift_detectors", &[0.125, 0.25], &[1u64], "")?;
    assert_eq!(s2.args_copy(), vec![0.125, 0.25]);

    let t1 = vec![
        target_relative_detector_id(3)?,
        target_separator(),
        target_logical_observable_id(2)?,
    ];
    let i3 = DemInstruction::new("error", &[0.25], &t1, "")?;
    assert_eq!(
        i3.targets_copy(),
        t1.iter()
            .cloned()
            .map(DemInstructionTarget::Target)
            .collect::<Vec<_>>()
    );

    let det = DemInstruction::new("detector", &[], &[target_relative_detector_id(3)?], "")?;
    assert_eq!(det.instruction_type(), "detector");

    let obs = DemInstruction::new(
        "logical_observable",
        &[],
        &[target_logical_observable_id(3)?],
        "",
    )?;
    assert_eq!(obs.instruction_type(), "logical_observable");
    assert_eq!(
        obs.targets_copy(),
        vec![DemInstructionTarget::Target(target_logical_observable_id(
            3
        )?)]
    );

    // Equality
    let e1 = DemInstruction::new("error", &[0.25], &[target_relative_detector_id(3)?], "")?;
    assert_eq!(
        e1,
        DemInstruction::new("error", &[0.25], &[target_relative_detector_id(3)?], "")?
    );
    assert_ne!(
        e1,
        DemInstruction::new("error", &[0.35], &[target_relative_detector_id(3)?], "")?
    );
    assert_ne!(
        e1,
        DemInstruction::new("error", &[0.35], &[target_relative_detector_id(4)?], "")?
    );
    assert_ne!(
        e1,
        DemInstruction::new("shift_detectors", &[0.35], &[3u64], "")?
    );
    Ok(())
}

#[test]
fn dem_instruction_validation_errors() -> Result<(), StimError> {
    let d3 = target_relative_detector_id(3)?;
    let d3_slice = std::slice::from_ref(&d3);
    assert!(DemInstruction::new("error", &[], d3_slice, "").is_err());
    assert!(DemInstruction::new("error", &[0.5, 0.5], d3_slice, "").is_err());
    assert!(DemInstruction::new("error", &[0.25], &[target_separator()], "").is_err());
    assert!(DemInstruction::new("error", &[-0.1], d3_slice, "").is_err());
    assert!(DemInstruction::new("error", &[1.1], d3_slice, "").is_err());
    assert!(DemInstruction::new("error", &[f64::NAN], d3_slice, "").is_err());
    assert!(DemInstruction::new("error", &[0.25], &[3u64], "").is_err());
    assert!(DemInstruction::new("shift_detectors", &[1.1], d3_slice, "").is_err());
    assert!(DemInstruction::new("unknown_op", &[], d3_slice, "").is_err());
    assert!(DemInstruction::new("repeat", &[], &[5u64], "").is_err());
    assert!(DemInstruction::new("detector", &[], &[target_logical_observable_id(0)?], "").is_err());
    assert!(DemInstruction::new(
        "logical_observable",
        &[0.1],
        &[target_logical_observable_id(0)?],
        ""
    )
    .is_err());
    assert!(DemInstruction::new("logical_observable", &[], &[d3], "").is_err());
    assert!(DemInstruction::new(
        "error",
        &[0.25],
        &[
            target_relative_detector_id(0)?,
            target_separator(),
            target_separator(),
            target_relative_detector_id(1)?,
        ],
        ""
    )
    .is_err());
    Ok(())
}

#[test]
fn dem_instruction_str_parse_groups_and_tag() -> Result<(), StimError> {
    let v = DemInstruction::new(
        "ERROR",
        &[0.125],
        &[
            target_relative_detector_id(3)?,
            target_logical_observable_id(6)?,
        ],
        "",
    )?;
    assert_eq!(v.to_string(), "error(0.125) D3 L6");

    let s = DemInstruction::new("Shift_detectors", &[1.5, 2.5, 5.5], &[6u64], "")?;
    assert_eq!(s.to_string(), "shift_detectors(1.5, 2.5, 5.5) 6");

    let parsed: DemInstruction = "detector D0".parse()?;
    assert_eq!(
        parsed,
        DemInstruction::new("detector", &[], &[target_relative_detector_id(0)?], "")?
    );
    assert_eq!(
        "error(0.125) D0 D1".parse::<DemInstruction>()?,
        DemInstruction::new(
            "error",
            &[0.125],
            &["D0".parse::<DemTarget>()?, "D1".parse::<DemTarget>()?],
            ""
        )?
    );

    // Invalid single-instruction parses
    assert!(DemInstruction::from_text("").is_err());
    assert!(
        DemInstruction::from_text("repeat 5 {\n error(0.25) D0\n shift_detectors 1\n}").is_err()
    );
    assert!(DemInstruction::from_text("detector D0\ndetector D1").is_err());

    // target_groups (matching stim.pyi examples)
    let dem = DetectorErrorModel::from_text(
        "error(0.01) D0 D1 ^ D2\nerror(0.01) D0 L0\nerror(0.01)\ndetector D0\n",
    )?;
    assert_eq!(
        dem.get(0)?.as_instruction().unwrap().target_groups(),
        vec![vec!["D0".parse()?, "D1".parse()?], vec!["D2".parse()?],]
    );
    assert_eq!(
        dem.get(1)?.as_instruction().unwrap().target_groups(),
        vec![vec!["D0".parse()?, "L0".parse()?]]
    );
    assert_eq!(
        dem.get(2)?.as_instruction().unwrap().target_groups(),
        vec![Vec::<DemTarget>::new()]
    );
    assert_eq!(
        dem.get(3)?.as_instruction().unwrap().target_groups(),
        vec![vec!["D0".parse()?]]
    );

    // Tag
    assert_eq!(
        "error[test](0.25) D1".parse::<DemInstruction>()?.tag(),
        "test"
    );
    assert_eq!(
        DemInstruction::new("error", &[0.25], &["D1".parse::<DemTarget>()?], "test")?.tag(),
        "test"
    );
    let tagged = DetectorErrorModel::from_text("error[test-tag](0.125) D0\nerror(0.125) D0\n")?;
    assert_eq!(tagged.get(0)?.as_instruction().unwrap().tag(), "test-tag");
    assert_eq!(tagged.get(1)?.as_instruction().unwrap().tag(), "");
    assert_eq!(
        tagged.get(0)?.as_instruction().unwrap().to_string(),
        "error[test-tag](0.125) D0"
    );
    Ok(())
}

// ============================================================================
// DemRepeatBlock tests (ported from detector_error_model_repeat_block_pybind_test.py)
// ============================================================================

#[test]
fn dem_repeat_block_properties_equality_and_type() -> Result<(), StimError> {
    let body = DetectorErrorModel::from_text("error(0.125) D1 L2")?;
    let v = DemRepeatBlock::new(5, body.clone());
    assert_eq!(v.repeat_count(), 5);
    assert_eq!(v.body_copy(), body);
    assert_eq!(v.instruction_type(), "repeat");

    let m0 = DetectorErrorModel::new();
    let m1 = DetectorErrorModel::from_text("error(0.125) D1 L2")?;
    assert_eq!(
        DemRepeatBlock::new(5, m0.clone()),
        DemRepeatBlock::new(5, m0.clone())
    );
    assert_ne!(
        DemRepeatBlock::new(5, m0.clone()),
        DemRepeatBlock::new(5, m1)
    );
    assert_ne!(
        DemRepeatBlock::new(5, m0.clone()),
        DemRepeatBlock::new(6, m0)
    );

    let dem = DetectorErrorModel::from_text(
        "detector D0\nREPEAT 5 {\n error(0.1) D0\n}\nlogical_observable L0\n",
    )?;
    let types: Vec<&str> = dem.iter().map(|e| e.instruction_type()).collect();
    assert_eq!(types, vec!["detector", "repeat", "logical_observable"]);
    Ok(())
}

// ============================================================================
// DetectorErrorModel tests (ported from detector_error_model_pybind_test.py)
// ============================================================================

#[test]
fn dem_init_len_get_and_slice() -> Result<(), StimError> {
    let model = DetectorErrorModel::from_text(
        r#"
        error(0.125) D0 L0
        ERROR(0.25) D0 ^ D1
        repeat 100 {
            shift_detectors 1
            error(0.125) D0 D1
        }
        shift_detectors(1, 1.5, 2, 2.5) 1
        shift_detectors 5
        "#,
    )?;
    assert_eq!(model.len(), 5);
    assert!(!model.is_empty());

    assert_eq!(
        model.get(0)?,
        DemItem::Instruction(DemInstruction::new(
            "error",
            &[0.125],
            &[
                target_relative_detector_id(0)?,
                target_logical_observable_id(0)?,
            ],
            "",
        )?)
    );
    assert_eq!(
        model.get(1)?,
        DemItem::Instruction(DemInstruction::new(
            "error",
            &[0.25],
            &[
                target_relative_detector_id(0)?,
                target_separator(),
                target_relative_detector_id(1)?,
            ],
            "",
        )?)
    );
    assert_eq!(
        model.get(2)?,
        DemItem::RepeatBlock(DemRepeatBlock::new(
            100,
            DetectorErrorModel::from_text("shift_detectors 1\nerror(0.125) D0 D1")?,
        ))
    );
    assert_eq!(
        model.get(3)?,
        DemItem::Instruction(DemInstruction::new(
            "shift_detectors",
            &[1.0, 1.5, 2.0, 2.5],
            &[1u64],
            "",
        )?)
    );
    assert_eq!(
        model.get(4)?,
        DemItem::Instruction(DemInstruction::new("shift_detectors", &[], &[5u64], "")?)
    );
    assert!(model.get(5).is_err());

    // Slicing (including stim.pyi example model[1::2], negative indices, reverse, step=0)
    let m2 = DetectorErrorModel::from_text(
        r#"
        error(0.125) D0
        error(0.125) D1 L1
        repeat 100 {
            error(0.125) D1 D2
            shift_detectors 1
        }
        error(0.125) D2
        logical_observable L0
        detector D5
        "#,
    )?;
    assert_eq!(
        m2.slice(Some(1), None, Some(2))?,
        DetectorErrorModel::from_text("error(0.125) D1 L1\nerror(0.125) D2\ndetector D5")?
    );
    assert_eq!(
        m2.slice(Some(-2), None, None)?,
        DetectorErrorModel::from_text("logical_observable L0\ndetector D5")?
    );
    assert_eq!(
        m2.slice(Some(1), Some(0), Some(1))?,
        DetectorErrorModel::new()
    );
    assert_eq!(
        DetectorErrorModel::from_text("error(0.1) D0\nerror(0.2) D1\nerror(0.3) D2")?.slice(
            None,
            None,
            Some(-1)
        )?,
        DetectorErrorModel::from_text("error(0.3) D2\nerror(0.2) D1\nerror(0.1) D0")?
    );
    assert!(m2.slice(None, None, Some(0)).is_err());
    Ok(())
}

#[test]
fn dem_equality_approx_equals_clear_copy() -> Result<(), StimError> {
    assert_eq!(DetectorErrorModel::new(), DetectorErrorModel::default());
    assert!(DetectorErrorModel::new().is_empty());
    assert_ne!(
        DetectorErrorModel::new(),
        DetectorErrorModel::from_text("error(0.125) D0")?
    );
    assert_eq!(
        DetectorErrorModel::from_text("error(0.125) D0")?,
        "error(0.125) D0".parse::<DetectorErrorModel>()?
    );
    assert_ne!(
        DetectorErrorModel::from_text("error(0.125) D0")?,
        DetectorErrorModel::from_text("error(0.126) D0")?
    );
    assert_ne!(
        DetectorErrorModel::from_text("error(0.125) D0")?,
        DetectorErrorModel::from_text("detector(0.125) D0")?
    );
    assert_ne!(
        DetectorErrorModel::from_text("REPEAT 3 {\n shift_detectors 4\n}")?,
        DetectorErrorModel::from_text("REPEAT 4 {\n shift_detectors 4\n}")?
    );
    assert_ne!(
        DetectorErrorModel::from_text("REPEAT 3 {\n shift_detectors 4\n}")?,
        DetectorErrorModel::from_text("REPEAT 3 {\n shift_detectors 5\n}")?
    );

    // approx_equals
    let base = DetectorErrorModel::from_text("error(0.099) D0")?;
    assert!(!base.approx_equals(&DetectorErrorModel::from_text("error(0.101) D0")?, 0.0));
    assert!(!base.approx_equals(&DetectorErrorModel::from_text("error(0.101) D0")?, 0.00001));
    assert!(base.approx_equals(&DetectorErrorModel::from_text("error(0.101) D0")?, 0.01));
    assert!(base.approx_equals(&DetectorErrorModel::from_text("error(0.101) D0")?, 999.0));
    assert!(!base.approx_equals(&DetectorErrorModel::from_text("error(0.101) D0 D1")?, 999.0));

    // copy & clear
    let mut c1 = DetectorErrorModel::from_text("error(0.1) D0 D1")?;
    let c2 = c1.copy();
    assert_eq!(c1, c2);
    c1.clear();
    assert_eq!(c1, DetectorErrorModel::new());
    assert_eq!(c1.len(), 0);
    assert_eq!(c2.len(), 1);
    Ok(())
}

#[test]
fn dem_append_and_arithmetic() -> Result<(), StimError> {
    let mut m = DetectorErrorModel::new();
    m.append_instruction(
        "error",
        &[0.125],
        &[DemTarget::relative_detector_id(1)?],
        "",
    )?;
    m.append_instruction(
        "error",
        &[0.25],
        &[
            DemTarget::relative_detector_id(1)?,
            DemTarget::separator(),
            DemTarget::relative_detector_id(2)?,
            DemTarget::logical_observable_id(3)?,
        ],
        "",
    )?;
    m.append_instruction("shift_detectors", &[1.0, 2.0, 3.0], &[5u64], "")?;

    let rep3 = &m * 3;
    assert_eq!(rep3, 3 * &m);
    m += &rep3;
    let first = m.get(0)?;
    let last = m.get(m.len() - 1)?;
    m.append(&first)?;
    m.append(&last)?;

    assert_eq!(
        m,
        DetectorErrorModel::from_text(
            r#"
            error(0.125) D1
            error(0.25) D1 ^ D2 L3
            shift_detectors(1, 2, 3) 5
            repeat 3 {
                error(0.125) D1
                error(0.25) D1 ^ D2 L3
                shift_detectors(1, 2, 3) 5
            }
            error(0.125) D1
            repeat 3 {
                error(0.125) D1
                error(0.25) D1 ^ D2 L3
                shift_detectors(1, 2, 3) 5
            }
            "#
        )?
    );

    // Append another DEM
    let mut d = DetectorErrorModel::from_text("error(0.25) D0")?;
    let d2 = DetectorErrorModel::from_text("error(0.125) D1\nerror(0.25) D2")?;
    d.append(&d2)?;
    assert_eq!(
        d,
        DetectorErrorModel::from_text("error(0.25) D0\nerror(0.125) D1\nerror(0.25) D2")?
    );

    // MulAssign special cases (0, 1, 3)
    let orig = DetectorErrorModel::from_text("error(0.25) D0\nshift_detectors 1")?;
    #[allow(clippy::erasing_op)]
    {
        assert_eq!(&orig * 0, DetectorErrorModel::new());
    }
    assert_eq!(&orig * 1, orig);

    let mut m0 = orig.copy();
    m0 *= 0;
    assert_eq!(m0, DetectorErrorModel::new());

    let mut m1 = orig.copy();
    m1 *= 1;
    assert_eq!(m1, orig);

    let mut m3 = orig.copy();
    m3 *= 3;
    assert_eq!(
        m3,
        DetectorErrorModel::from_text("repeat 3 {\n error(0.25) D0\n shift_detectors 1\n}")?
    );

    // Bad append cases
    let mut bad = DetectorErrorModel::new();
    assert!(bad
        .append_instruction(
            "shift_detectors",
            &[0.125, 0.25],
            &[target_relative_detector_id(0)?],
            ""
        )
        .is_err());
    assert!(bad
        .append_instruction(
            "error",
            &[0.125, 0.25],
            &[target_relative_detector_id(0)?],
            ""
        )
        .is_err());
    assert!(bad
        .append_instruction("error", &[0.125], &[0u64], "")
        .is_err());
    assert!(bad
        .append_error(f64::NAN, &[target_relative_detector_id(0)?], "")
        .is_err());
    Ok(())
}

#[test]
fn dem_counts_and_shifts() -> Result<(), StimError> {
    assert_eq!(DetectorErrorModel::new().num_errors(), 0);
    assert_eq!(DetectorErrorModel::new().num_detectors(), 0);
    assert_eq!(DetectorErrorModel::new().num_observables(), 0);

    let m = DetectorErrorModel::from_text(
        r#"
        logical_observable L100
        detector D100
        shift_detectors(100, 100, 100) 100
        error(0.125) D100
        "#,
    )?;
    assert_eq!(m.num_errors(), 1);
    assert_eq!(m.num_detectors(), 201);
    assert_eq!(m.num_observables(), 101);

    let nested = DetectorErrorModel::from_text(
        r#"
        error(0.125) D0
        REPEAT 100 {
            REPEAT 5 {
                error(0.25) D1
            }
        }
        "#,
    )?;
    assert_eq!(nested.num_errors(), 501);

    assert_eq!(
        DetectorErrorModel::from_text("shift_detectors 1000\nerror(0.1) D0 D199")?.num_detectors(),
        1200
    );
    assert_eq!(
        DetectorErrorModel::from_text("error(0.1) L399")?.num_observables(),
        400
    );
    Ok(())
}

#[test]
fn dem_shortest_graphlike_error() -> Result<(), StimError> {
    assert!(DetectorErrorModel::new()
        .shortest_graphlike_error(true)
        .is_err());
    assert!(DetectorErrorModel::from_text("error(0.1) D0")?
        .shortest_graphlike_error(true)
        .is_err());
    assert!(DetectorErrorModel::from_text("error(0.1) D0 L0")?
        .shortest_graphlike_error(true)
        .is_err());

    assert_eq!(
        DetectorErrorModel::from_text("error(0.1) L0")?.shortest_graphlike_error(true)?,
        DetectorErrorModel::from_text("error(1) L0")?
    );
    assert_eq!(
        DetectorErrorModel::from_text("error(0.1) D0 D1 L0\nerror(0.1) D0 D1")?
            .shortest_graphlike_error(true)?,
        DetectorErrorModel::from_text("error(1) D0 D1\nerror(1) D0 D1 L0")?
    );

    assert_eq!(
        DetectorErrorModel::from_text(
            "error(0.125) D0\nerror(0.125) D0 D1\nerror(0.125) D1 L55\nerror(0.125) D1"
        )?
        .shortest_graphlike_error(true)?,
        DetectorErrorModel::from_text("error(1) D1\nerror(1) D1 L55")?
    );

    let long_line = DetectorErrorModel::from_text(
        r#"
        error(0.1) D0 D1 L5
        REPEAT 1000 {
            error(0.1) D0 D2
            error(0.1) D1 D3
            shift_detectors 2
        }
        error(0.1) D0
        error(0.1) D1
        "#,
    )?;
    assert_eq!(long_line.shortest_graphlike_error(true)?.len(), 2003);

    // ignore_ungraphlike_errors
    let hyper = DetectorErrorModel::from_text("error(0.125) D0 D1 D2\nerror(0.125) L0")?;
    assert_eq!(
        hyper.shortest_graphlike_error(true)?,
        DetectorErrorModel::from_text("error(1) L0")?
    );
    assert!(hyper.shortest_graphlike_error(false).is_err());

    // Remnant test from detector_error_model_pybind_test.py
    let d = DetectorErrorModel::from_text(
        r#"
        error(0.125) D0
        error(0.125) D0 ^ D4 D6
        error(0.125) D1 D2
        error(0.125) D1 L0
        error(0.125) D2 D3
        error(0.125) D3 D4
        error(0.125) D4 D5
        error(0.125) D5 D6
        error(0.125) D6 D7
        error(0.125) D7
        "#,
    )?;
    assert_eq!(d.shortest_graphlike_error(false)?.len(), 7);
    assert_eq!(d.shortest_graphlike_error(true)?.len(), 8);

    // Diagnostic messages
    let empty_err = DetectorErrorModel::new()
        .shortest_graphlike_error(true)
        .unwrap_err()
        .to_string();
    assert!(empty_err.contains("NO OBSERVABLES"));
    assert!(empty_err.contains("NO DETECTORS"));
    assert!(empty_err.contains("NO ERRORS"));
    Ok(())
}

#[test]
fn dem_get_detector_coordinates_and_errors() -> Result<(), StimError> {
    let circuit = Circuit::from_text(
        r#"
        M 0
        DETECTOR(1, 2, 3) rec[-1]
        REPEAT 3 {
            DETECTOR(2) rec[-1]
            SHIFT_COORDS(5)
        }
        "#,
    )?;
    let dem = DetectorErrorModel::from_circuit(&circuit, DemOptions::default())?;

    let expected_all: BTreeMap<u64, Vec<f64>> = [
        (0, vec![1.0, 2.0, 3.0]),
        (1, vec![2.0]),
        (2, vec![7.0]),
        (3, vec![12.0]),
    ]
    .into_iter()
    .collect();
    assert_eq!(dem.get_detector_coordinates(None)?, expected_all);
    assert_eq!(
        dem.get_detector_coordinates(Some(&[1]))?,
        [(1, vec![2.0])].into_iter().collect()
    );
    assert_eq!(
        dem.get_detector_coordinates(Some(&[2, 3]))?,
        [(2, vec![7.0]), (3, vec![12.0])].into_iter().collect()
    );
    assert_eq!(dem.get_detector_coordinates(Some(&[]))?, BTreeMap::new());

    // Out-of-range detector index must return Err, never abort.
    let err = dem
        .get_detector_coordinates(Some(&[500]))
        .unwrap_err()
        .to_string();
    assert!(err.contains("too big"), "unexpected error: {err}");
    Ok(())
}

#[test]
fn dem_from_file_to_file_and_append_from_file() -> Result<(), StimError> {
    let dir = TempDir::new("io");
    let path = dir.path().join("tmp.dem");

    let c = DetectorErrorModel::from_text("error(0.125) D0 L5\n")?;
    c.to_file(&path)?;
    assert_eq!(fs::read_to_string(&path).unwrap(), "error(0.125) D0 L5\n");
    assert_eq!(DetectorErrorModel::from_file(&path)?, c);

    // to_writer / from_reader
    let mut buf = Vec::new();
    c.to_writer(&mut buf)?;
    assert_eq!(
        String::from_utf8(buf.clone()).unwrap(),
        "error(0.125) D0 L5\n"
    );
    assert_eq!(DetectorErrorModel::from_reader(buf.as_slice())?, c);

    // append_from_file
    let mut m = DetectorErrorModel::new();
    m.append_from_file(path.to_str().unwrap())?;
    assert_eq!(m, c);

    // Error cases (missing file, empty path)
    assert!(DetectorErrorModel::from_file(dir.path().join("does_not_exist.dem")).is_err());
    assert!(DetectorErrorModel::from_file("").is_err());
    assert!(m.append_from_file("").is_err());
    Ok(())
}

#[test]
fn dem_flattened_rounded_without_tags_and_overflow_audit() -> Result<(), StimError> {
    let dem =
        DetectorErrorModel::from_text("shift_detectors 5\nrepeat 2 {\n error(0.125) D0 D1\n}\n")?;
    assert_eq!(
        dem.flattened(),
        DetectorErrorModel::from_text("error(0.125) D5 D6\nerror(0.125) D5 D6")?
    );

    // Overflow audit: huge detector shift must return Err in try_flattened / flattened_error_instructions,
    // and large shift_detectors must still round-trip through instructions() without aborting!
    let mut huge = DetectorErrorModel::new();
    huge.append_shift_detectors(&[], (1u64 << 62) - 1, "")?;
    huge.append_error(0.1, &[DemTarget::relative_detector_id(5)?], "")?;
    assert!(huge.try_flattened().is_err());
    assert!(huge.flattened_error_instructions().is_err());
    let insts = huge.instructions()?;
    assert_eq!(insts.len(), 2);
    assert_eq!(
        insts[0].targets_copy(),
        vec![DemInstructionTarget::Shift((1u64 << 62) - 1)]
    );

    // Even u64::MAX shift_detectors must not corrupt/abort instructions() or get().
    let mut max_shift = DetectorErrorModel::new();
    max_shift.append_shift_detectors(&[], u64::MAX, "")?;
    assert_eq!(
        max_shift.get(0)?.as_instruction().unwrap().targets_copy(),
        vec![DemInstructionTarget::Shift(u64::MAX)]
    );
    assert_eq!(
        max_shift.instructions()?[0].targets_copy(),
        vec![DemInstructionTarget::Shift(u64::MAX)]
    );

    // rounded
    let r1 = DetectorErrorModel::from_text("error(0.1248) D0 D1")?;
    assert_eq!(
        r1.rounded(1),
        DetectorErrorModel::from_text("error(0.1) D0 D1")?
    );
    assert_eq!(
        r1.rounded(2),
        DetectorErrorModel::from_text("error(0.12) D0 D1")?
    );
    assert_eq!(
        r1.rounded(3),
        DetectorErrorModel::from_text("error(0.125) D0 D1")?
    );
    assert_eq!(
        r1.rounded(4),
        DetectorErrorModel::from_text("error(0.1248) D0 D1")?
    );
    assert_eq!(
        r1.rounded(5),
        DetectorErrorModel::from_text("error(0.1248) D0 D1")?
    );

    let r2 = DetectorErrorModel::from_text("error(0.01248) D0 D1")?;
    assert_eq!(
        r2.rounded(1),
        DetectorErrorModel::from_text("error(0) D0 D1")?
    );
    assert_eq!(
        r2.rounded(2),
        DetectorErrorModel::from_text("error(0.01) D0 D1")?
    );
    assert_eq!(
        r2.rounded(3),
        DetectorErrorModel::from_text("error(0.012) D0 D1")?
    );
    assert_eq!(
        r2.rounded(4),
        DetectorErrorModel::from_text("error(0.0125) D0 D1")?
    );

    assert_eq!(
        DetectorErrorModel::from_text("error(0.6) D0")?.rounded(0),
        DetectorErrorModel::from_text("error(1) D0")?
    );

    // without_tags
    let tagged = DetectorErrorModel::from_text("error[tag](0.25) D5")?;
    assert_eq!(
        tagged.without_tags(),
        DetectorErrorModel::from_text("error(0.25) D5")?
    );
    Ok(())
}

// ============================================================================
// CompiledDemSampler tests (ported from dem_sampler_pybind_test.py + stim.pyi)
// ============================================================================

#[test]
fn dem_sampler_deterministic_and_bit_packed() -> Result<(), StimError> {
    let dem = DetectorErrorModel::from_text("error(0) D0\nerror(1) D1 D2 L0\n")?;
    let mut sampler = dem.compile_sampler(Some(1))?;
    assert_eq!(sampler.num_detectors(), 3);
    assert_eq!(sampler.num_observables(), 1);
    assert_eq!(sampler.num_errors(), 2);

    // Default options (return_errors = false)
    let b1 = sampler.sample(4, DemSampleOptions::default())?;
    assert_eq!(b1.det_data.to_bools(), vec![vec![false, true, true]; 4]);
    assert_eq!(b1.obs_data.to_bools(), vec![vec![true]; 4]);
    assert!(b1.err_data.is_none());

    // return_errors = true + check exact packed bytes matching stim.pyi ([6], [1], [2])
    let b2 = sampler.sample(
        4,
        DemSampleOptions {
            return_errors: true,
            recorded_errors_to_replay: None,
        },
    )?;
    assert_eq!(b2.det_data.as_bytes(), &[6, 6, 6, 6]);
    assert_eq!(b2.obs_data.as_bytes(), &[1, 1, 1, 1]);
    let err = b2.err_data.as_ref().unwrap();
    assert_eq!(err.as_bytes(), &[2, 2, 2, 2]);
    assert_eq!(err.to_bools(), vec![vec![false, true]; 4]);
    Ok(())
}

#[test]
fn dem_sampler_replay_and_errors() -> Result<(), StimError> {
    let noisy_dem = DetectorErrorModel::from_text("error(0.125) D0\nerror(0.25) D1 L0\n")?;
    let mut sampler = noisy_dem.compile_sampler(Some(99))?;
    let batch = sampler.sample(
        100,
        DemSampleOptions {
            return_errors: true,
            recorded_errors_to_replay: None,
        },
    )?;
    let err_data = batch.err_data.as_ref().unwrap();

    let replayed = sampler.sample(
        100,
        DemSampleOptions {
            return_errors: true,
            recorded_errors_to_replay: Some(err_data),
        },
    )?;
    assert_eq!(batch.det_data, replayed.det_data);
    assert_eq!(batch.obs_data, replayed.obs_data);
    assert_eq!(batch.err_data, replayed.err_data);

    // Shape mismatches must return Err
    let wrong_shots = BitTable::new(50, 2);
    assert!(sampler
        .sample(
            100,
            DemSampleOptions {
                return_errors: false,
                recorded_errors_to_replay: Some(&wrong_shots),
            }
        )
        .is_err());

    let wrong_cols = BitTable::new(100, 3);
    assert!(sampler
        .sample(
            100,
            DemSampleOptions {
                return_errors: false,
                recorded_errors_to_replay: Some(&wrong_cols),
            }
        )
        .is_err());
    Ok(())
}

#[test]
fn dem_sampler_actually_fills_obs_array_and_edge_cases() -> Result<(), StimError> {
    let dem = DetectorErrorModel::from_text("error(1) L0\n")?;
    let mut sampler = dem.compile_sampler(None)?;
    let batch = sampler.sample(10_000, DemSampleOptions::default())?;
    assert_eq!(batch.obs_data.rows(), 10_000);
    assert_eq!(batch.obs_data.cols(), 1);
    assert!((0..10_000).all(|s| batch.obs_data.get(s, 0)));

    // shots = 0
    let b0 = sampler.sample(
        0,
        DemSampleOptions {
            return_errors: true,
            recorded_errors_to_replay: None,
        },
    )?;
    assert_eq!(b0.det_data.rows(), 0);
    assert_eq!(b0.obs_data.rows(), 0);
    assert_eq!(b0.err_data.as_ref().unwrap().rows(), 0);

    // Replay with 0 shots
    let b0r = sampler.sample(
        0,
        DemSampleOptions {
            return_errors: true,
            recorded_errors_to_replay: b0.err_data.as_ref(),
        },
    )?;
    assert_eq!(b0r.obs_data.rows(), 0);

    // Empty DEM
    let empty = DetectorErrorModel::new();
    let mut es = empty.compile_sampler(Some(7))?;
    let eb = es.sample(
        5,
        DemSampleOptions {
            return_errors: true,
            recorded_errors_to_replay: None,
        },
    )?;
    assert_eq!(eb.det_data.rows(), 5);
    assert_eq!(eb.det_data.cols(), 0);
    assert_eq!(eb.obs_data.cols(), 0);
    assert_eq!(eb.err_data.unwrap().cols(), 0);
    Ok(())
}

#[test]
fn dem_sampler_sample_write_and_replay_files() -> Result<(), StimError> {
    let dir = TempDir::new("sample_write");
    let dets_path = dir.path().join("dets.01");
    let obs_path = dir.path().join("obs.01");
    let err_hits_path = dir.path().join("err.hits");
    let err2_path = dir.path().join("err2.01");

    let dem = DetectorErrorModel::from_text(
        r#"
        error(0) D0
        error(0) D1
        error(0) D0
        error(1) D1 D2 L0
        error(0) D0
        "#,
    )?;
    let mut sampler = dem.compile_sampler(Some(1))?;
    // Calling sample(0) first must not break subsequent sample_write!
    sampler.sample(0, DemSampleOptions::default())?;

    sampler.sample_write(
        1,
        DemSampleWriteOptions {
            det_out_file: Some(dets_path.clone()),
            det_out_format: SampleFormat::Format01,
            obs_out_file: Some(obs_path.clone()),
            obs_out_format: SampleFormat::Format01,
            err_out_file: Some(err_hits_path.clone()),
            err_out_format: SampleFormat::Hits,
            ..Default::default()
        },
    )?;
    assert_eq!(fs::read_to_string(&dets_path).unwrap(), "011\n");
    assert_eq!(fs::read_to_string(&obs_path).unwrap(), "1\n");
    assert_eq!(fs::read_to_string(&err_hits_path).unwrap(), "3\n");

    // Replay from err.hits into a DEM where all errors have p=1
    let all_ones = DetectorErrorModel::from_text(
        r#"
        error(1) D0
        error(1) D1
        error(1) D0
        error(1) D1 D2 L0
        error(1) D0
        "#,
    )?;
    let mut replay_sampler = all_ones.compile_sampler(Some(2))?;
    replay_sampler.sample_write(
        1,
        DemSampleWriteOptions {
            det_out_file: Some(dets_path.clone()),
            det_out_format: SampleFormat::Format01,
            obs_out_file: Some(obs_path.clone()),
            obs_out_format: SampleFormat::Format01,
            err_out_file: Some(err2_path.clone()),
            err_out_format: SampleFormat::Format01,
            replay_err_in_file: Some(err_hits_path.clone()),
            replay_err_in_format: SampleFormat::Hits,
        },
    )?;
    assert_eq!(fs::read_to_string(&dets_path).unwrap(), "011\n");
    assert_eq!(fs::read_to_string(&obs_path).unwrap(), "1\n");
    assert_eq!(fs::read_to_string(&err_hits_path).unwrap(), "3\n");
    assert_eq!(fs::read_to_string(&err2_path).unwrap(), "00010\n");

    // Test dets and b8 formats against official Python stim output
    let dets_fmt_path = dir.path().join("dets.dets");
    let obs_b8_path = dir.path().join("obs.b8");
    let err_hits2_path = dir.path().join("err2.hits");
    sampler.sample_write(
        2,
        DemSampleWriteOptions {
            det_out_file: Some(dets_fmt_path.clone()),
            det_out_format: SampleFormat::Dets,
            obs_out_file: Some(obs_b8_path.clone()),
            obs_out_format: SampleFormat::B8,
            err_out_file: Some(err_hits2_path.clone()),
            err_out_format: SampleFormat::Hits,
            ..Default::default()
        },
    )?;
    assert_eq!(
        fs::read_to_string(&dets_fmt_path).unwrap(),
        "shot D1 D2\nshot D1 D2\n"
    );
    assert_eq!(fs::read(&obs_b8_path).unwrap(), vec![1u8, 1u8]);
    assert_eq!(fs::read_to_string(&err_hits2_path).unwrap(), "3\n3\n");

    // Error cases: bad format parse, empty path, missing replay file, short replay file
    assert!("not_a_format".parse::<SampleFormat>().is_err());
    assert!(sampler
        .sample_write(
            1,
            DemSampleWriteOptions {
                det_out_file: Some(PathBuf::from("")),
                ..Default::default()
            }
        )
        .is_err());
    assert!(sampler
        .sample_write(
            1,
            DemSampleWriteOptions {
                replay_err_in_file: Some(dir.path().join("missing.01")),
                ..Default::default()
            }
        )
        .is_err());
    // err_hits_path only has 1 shot; asking for 5 shots must fail.
    assert!(replay_sampler
        .sample_write(
            5,
            DemSampleWriteOptions {
                replay_err_in_file: Some(err_hits_path),
                replay_err_in_format: SampleFormat::Hits,
                ..Default::default()
            }
        )
        .is_err());
    Ok(())
}

#[test]
// The expected bits come from the Linux wheel. Stim draws noise through the C++ standard library's
// random distributions, whose output differs between implementations (libstdc++, libc++, MSVC).
#[cfg_attr(
    not(all(target_os = "linux", target_env = "gnu")),
    ignore = "seeded output depends on the C++ standard library"
)]
fn dem_sampler_seeded_matches_official_python_stim() -> Result<(), StimError> {
    // Expected values generated from official Python stim (,
    // stim 1.17.dev1793079540, matching upstream HEAD ffe0d04).
    // Shot counts are multiples of 256 so padded SIMD stripe counts match across 64/128/256-bit SIMD.
    let dem = DetectorErrorModel::from_text(
        r#"
        error(0.125) D0
        error(0.25) D0 D1 L0
        repeat 3 {
            error(0.375) D1 D2
            shift_detectors 1
        }
        error(0.5) D1 L1
        "#,
    )?;
    assert_eq!(dem.num_detectors(), 5);
    assert_eq!(dem.num_observables(), 2);
    assert_eq!(dem.num_errors(), 6);

    let mut sampler = dem.compile_sampler(Some(123_456_789))?;
    let b1 = sampler.sample(
        256,
        DemSampleOptions {
            return_errors: true,
            recorded_errors_to_replay: None,
        },
    )?;
    let d1 = b1.det_data.as_bytes();
    let o1 = b1.obs_data.as_bytes();
    let e1 = b1.err_data.as_ref().unwrap().as_bytes();
    assert_eq!(
        &d1[..16],
        &[0, 16, 19, 1, 8, 9, 29, 0, 3, 23, 23, 0, 13, 7, 11, 0]
    );
    assert_eq!(
        &d1[240..],
        &[29, 31, 0, 3, 8, 28, 15, 21, 28, 1, 10, 16, 28, 0, 22, 25]
    );
    assert_eq!(&o1[..16], &[0, 2, 3, 3, 2, 1, 2, 0, 1, 2, 1, 0, 3, 0, 3, 0]);
    assert_eq!(
        &e1[..16],
        &[0, 32, 34, 62, 48, 14, 41, 0, 2, 37, 26, 0, 54, 5, 50, 0]
    );
    assert_eq!(d1.iter().map(|&x| u64::from(x)).sum::<u64>(), 3797);
    assert_eq!(o1.iter().map(|&x| u64::from(x)).sum::<u64>(), 355);
    assert_eq!(e1.iter().map(|&x| u64::from(x)).sum::<u64>(), 7496);

    let b2 = sampler.sample(
        512,
        DemSampleOptions {
            return_errors: true,
            recorded_errors_to_replay: None,
        },
    )?;
    let d2 = b2.det_data.as_bytes();
    let o2 = b2.obs_data.as_bytes();
    let e2 = b2.err_data.as_ref().unwrap().as_bytes();
    assert_eq!(
        &d2[..16],
        &[19, 20, 18, 9, 12, 5, 7, 6, 7, 16, 22, 13, 19, 10, 27, 21]
    );
    assert_eq!(
        &d2[496..],
        &[6, 24, 12, 0, 24, 22, 20, 22, 4, 12, 16, 22, 8, 4, 19, 8]
    );
    assert_eq!(&o2[..16], &[3, 0, 3, 1, 0, 2, 3, 0, 3, 1, 2, 3, 3, 0, 1, 3]);
    assert_eq!(
        &e2[..16],
        &[34, 24, 35, 14, 8, 57, 58, 4, 58, 31, 36, 54, 34, 12, 18, 38]
    );
    assert_eq!(d2.iter().map(|&x| u64::from(x)).sum::<u64>(), 8057);
    assert_eq!(o2.iter().map(|&x| u64::from(x)).sum::<u64>(), 650);
    assert_eq!(e2.iter().map(|&x| u64::from(x)).sum::<u64>(), 14247);
    Ok(())
}

#[test]
fn dem_shortest_graphlike_error_surface_code() -> Result<(), StimError> {
    let circuit = Circuit::surface_code(SurfaceCodeConfig {
        rounds: 3,
        distance: 3,
        after_clifford_depolarization: 0.01,
        ..Default::default()
    })?;
    let dem = DetectorErrorModel::from_circuit(
        &circuit,
        DemOptions {
            decompose_errors: true,
        },
    )?;
    assert_eq!(dem.shortest_graphlike_error(true)?.len(), 3);
    Ok(())
}
