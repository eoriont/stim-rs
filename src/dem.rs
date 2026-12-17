use crate::circuit::Circuit;
use crate::dem_sampler::CompiledDemSampler;
use crate::ffi;
use crate::ffi::dem_ops;
use crate::util::{bytes_to_string, to_usize};
use crate::StimError;
use cxx::UniquePtr;
use std::collections::BTreeMap;
use std::convert::TryFrom;
use std::fmt;
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::ops::{Add, AddAssign, Mul, MulAssign};
use std::path::Path;
use std::str::FromStr;

const MAX_DEM_OBS: u64 = 0xFFFF_FFFF;
const MAX_DEM_DET: u64 = (1u64 << 62) - 1;

const KIND_TARGET_RELATIVE_DETECTOR: u8 = 0;
const KIND_TARGET_OBSERVABLE: u8 = 1;
const KIND_TARGET_SEPARATOR: u8 = 2;

const KIND_INST_ERROR: u8 = 0;
const KIND_INST_SHIFT_DETECTORS: u8 = 1;
const KIND_INST_DETECTOR: u8 = 2;
const KIND_INST_LOGICAL_OBSERVABLE: u8 = 3;
const KIND_INST_REPEAT_BLOCK: u8 = 4;

/// The kind of DEM target referenced by an instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DemTargetKind {
    /// A relative detector index target (`D#`).
    RelativeDetectorId,
    /// A logical observable index target (`L#`).
    ObservableId,
    /// A suggested decomposition separator (`^`).
    Separator,
}

/// A target referenced by a detector error model instruction. Mirrors `stim.DemTarget`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let d: DemTarget = "D5".parse().unwrap();
/// assert_eq!(d, DemTarget::relative_detector_id(5).unwrap());
/// assert_eq!(d.val().unwrap(), 5);
/// assert!(d.is_relative_detector_id());
/// assert_eq!(d.to_string(), "D5");
///
/// let l: DemTarget = "L2".parse().unwrap();
/// assert_eq!(l, target_logical_observable_id(2).unwrap());
/// assert!(l.is_logical_observable_id());
///
/// let sep: DemTarget = "^".parse().unwrap();
/// assert!(sep.is_separator());
/// assert!(sep.val().is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DemTarget {
    /// The kind of this target (detector, observable, or separator).
    pub kind: DemTargetKind,
    /// The numeric index for detector and observable targets (`0` for separators).
    pub value: u64,
}

impl DemTarget {
    /// Parses a [`DemTarget`] from text such as `"D5"`, `"L2"`, or `"^"`.
    pub fn from_text(text: &str) -> Result<Self, StimError> {
        let raw = dem_ops::dem_ops_target_from_text(text)?;
        DemTarget::try_from(raw)
    }

    /// Creates a relative detector target (`D#`), returning an error if `index >= 2^62`.
    pub fn relative_detector_id(index: u64) -> Result<Self, StimError> {
        let raw = dem_ops::dem_ops_target_relative_detector_id(index)?;
        DemTarget::try_from(raw)
    }

    /// Creates a logical observable target (`L#`), returning an error if `index > 0xFFFFFFFF`.
    pub fn logical_observable_id(index: u64) -> Result<Self, StimError> {
        let raw = dem_ops::dem_ops_target_logical_observable_id(index)?;
        DemTarget::try_from(raw)
    }

    /// Creates a relative detector target (`D#`). Panics if `id >= 2^62`.
    ///
    /// Prefer [`DemTarget::relative_detector_id`] for fallible construction.
    pub fn relative_detector(id: u64) -> Self {
        Self::relative_detector_id(id).expect("relative detector id exceeds 2^62 - 1")
    }

    /// Creates a logical observable target (`L#`). Panics if `id > 0xFFFFFFFF`.
    ///
    /// Prefer [`DemTarget::logical_observable_id`] for fallible construction.
    pub fn observable(id: u64) -> Self {
        Self::logical_observable_id(id).expect("logical observable id exceeds 0xFFFFFFFF")
    }

    /// Creates a target separator (`^`).
    pub fn separator() -> Self {
        Self {
            kind: DemTargetKind::Separator,
            value: 0,
        }
    }

    /// Returns true if this target is a relative detector id (`D#`).
    pub fn is_relative_detector_id(&self) -> bool {
        matches!(self.kind, DemTargetKind::RelativeDetectorId)
    }

    /// Returns true if this target is a logical observable id (`L#`).
    pub fn is_logical_observable_id(&self) -> bool {
        matches!(self.kind, DemTargetKind::ObservableId)
    }

    /// Alias for [`DemTarget::is_relative_detector_id`].
    pub fn is_relative_detector(&self) -> bool {
        self.is_relative_detector_id()
    }

    /// Alias for [`DemTarget::is_logical_observable_id`].
    pub fn is_observable(&self) -> bool {
        self.is_logical_observable_id()
    }

    /// Returns true if this target is a separator (`^`).
    pub fn is_separator(&self) -> bool {
        matches!(self.kind, DemTargetKind::Separator)
    }

    /// Returns the target's integer value, or an error if this target is a separator.
    pub fn val(&self) -> Result<u64, StimError> {
        if self.is_separator() {
            return Err(StimError::InvalidArgument(
                "Separator doesn't have an integer value.".into(),
            ));
        }
        Ok(self.value)
    }

    /// Shifts a relative detector id by `offset`, returning an error on out-of-range ids or overflow.
    ///
    /// Observable and separator targets are returned unchanged (after validating observable range).
    pub fn checked_shift(&self, offset: i64) -> Result<Self, StimError> {
        match self.kind {
            DemTargetKind::RelativeDetectorId => {
                if self.value > MAX_DEM_DET {
                    return Err(StimError::InvalidArgument(
                        "Relative detector id too large.".into(),
                    ));
                }
                let shifted = i128::from(self.value) + i128::from(offset);
                if shifted < 0 || shifted > i128::from(MAX_DEM_DET) {
                    return Err(StimError::InvalidArgument(format!(
                        "Shifted relative detector id {shifted} is out of valid range [0, {MAX_DEM_DET}]."
                    )));
                }
                Ok(Self {
                    kind: DemTargetKind::RelativeDetectorId,
                    value: shifted as u64,
                })
            }
            DemTargetKind::ObservableId => {
                if self.value > MAX_DEM_OBS {
                    return Err(StimError::InvalidArgument("id > 0xFFFFFFFF".into()));
                }
                Ok(self.clone())
            }
            DemTargetKind::Separator => Ok(self.clone()),
        }
    }

    /// Shifts a relative detector id by `offset`. Panics on out-of-range id or overflow.
    ///
    /// Prefer [`DemTarget::checked_shift`] for fallible shifting.
    pub fn shift(&self, offset: i64) -> Self {
        self.checked_shift(offset)
            .expect("failed to shift DemTarget")
    }
}

impl FromStr for DemTarget {
    type Err = StimError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_text(s)
    }
}

impl fmt::Display for DemTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            DemTargetKind::RelativeDetectorId => write!(f, "D{}", self.value),
            DemTargetKind::ObservableId => write!(f, "L{}", self.value),
            DemTargetKind::Separator => f.write_str("^"),
        }
    }
}

/// Returns a relative detector id target (e.g. `D5`). Mirrors `stim.target_relative_detector_id`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let target = target_relative_detector_id(13).unwrap();
/// assert_eq!(target.to_string(), "D13");
/// ```
pub fn target_relative_detector_id(index: u64) -> Result<DemTarget, StimError> {
    DemTarget::relative_detector_id(index)
}

/// Returns a logical observable id target (e.g. `L5`). Mirrors `stim.target_logical_observable_id`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let target = target_logical_observable_id(13).unwrap();
/// assert_eq!(target.to_string(), "L13");
/// ```
pub fn target_logical_observable_id(index: u64) -> Result<DemTarget, StimError> {
    DemTarget::logical_observable_id(index)
}

/// Returns a target separator (`^`). Mirrors `stim.target_separator`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// assert_eq!(target_separator().to_string(), "^");
/// ```
pub fn target_separator() -> DemTarget {
    DemTarget::separator()
}

/// A target argument for [`DemInstruction`] construction and inspection.
///
/// `error`, `detector`, and `logical_observable` instructions take [`DemTarget`] targets
/// (`DemInstructionTarget::Target`), while `shift_detectors` instructions take an unsigned
/// integer detector index shift (`DemInstructionTarget::Shift`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DemInstructionTarget {
    /// A DEM target (`D#`, `L#`, or `^`).
    Target(DemTarget),
    /// An unsigned integer detector shift for `shift_detectors`.
    Shift(u64),
}

impl From<DemTarget> for DemInstructionTarget {
    fn from(target: DemTarget) -> Self {
        Self::Target(target)
    }
}

impl From<&DemTarget> for DemInstructionTarget {
    fn from(target: &DemTarget) -> Self {
        Self::Target(target.clone())
    }
}

impl From<u64> for DemInstructionTarget {
    fn from(shift: u64) -> Self {
        Self::Shift(shift)
    }
}

/// The different instruction kinds inside a detector error model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DemInstructionKind {
    /// An independent error mechanism (`error(p) ...`).
    Error,
    /// Shifts subsequent detector indices and coordinates (`shift_detectors(...) k`).
    ShiftDetectors,
    /// Declares detector coordinates (`detector(...) D#`).
    Detector,
    /// Declares a logical observable (`logical_observable L#`).
    LogicalObservable,
    /// A repeat loop block (`repeat N { ... }`).
    RepeatBlock,
}

impl DemInstructionKind {
    /// Returns the lowercase Stim instruction type name.
    pub fn as_str(&self) -> &'static str {
        match self {
            DemInstructionKind::Error => "error",
            DemInstructionKind::ShiftDetectors => "shift_detectors",
            DemInstructionKind::Detector => "detector",
            DemInstructionKind::LogicalObservable => "logical_observable",
            DemInstructionKind::RepeatBlock => "repeat",
        }
    }
}

/// Metadata describing a repeat block body as a vector of instructions.
#[derive(Debug, Clone, PartialEq)]
pub struct RepeatBlock {
    /// Number of times the block repeats.
    pub repeat_count: u64,
    /// Instructions inside the repeat block body.
    pub body: Vec<DemInstruction>,
}

/// A repeat block from a detector error model. Mirrors `stim.DemRepeatBlock`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let body = DetectorErrorModel::from_text("error(0.125) D0 D1\nshift_detectors 1").unwrap();
/// let block = DemRepeatBlock::new(100, body.clone());
/// assert_eq!(block.repeat_count(), 100);
/// assert_eq!(block.body_copy(), body);
/// assert_eq!(block.instruction_type(), "repeat");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemRepeatBlock {
    repeat_count: u64,
    body: DetectorErrorModel,
    tag: String,
}

impl DemRepeatBlock {
    /// Creates a new [`DemRepeatBlock`] repeating `block` `repeat_count` times.
    pub fn new(repeat_count: u64, block: DetectorErrorModel) -> Self {
        Self {
            repeat_count,
            body: block,
            tag: String::new(),
        }
    }

    /// Creates a new [`DemRepeatBlock`] with an attached tag.
    pub fn with_tag(repeat_count: u64, block: DetectorErrorModel, tag: impl Into<String>) -> Self {
        Self {
            repeat_count,
            body: block,
            tag: tag.into(),
        }
    }

    /// Returns the number of times the repeat block's body executes.
    pub fn repeat_count(&self) -> u64 {
        self.repeat_count
    }

    /// Returns an independent copy of the repeat block's body as a [`DetectorErrorModel`].
    pub fn body_copy(&self) -> DetectorErrorModel {
        self.body.clone()
    }

    /// Returns the arbitrary text tag attached to the repeat block.
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Returns the type name `"repeat"`. Mirrors `stim.DemRepeatBlock.type`.
    pub fn instruction_type(&self) -> &'static str {
        "repeat"
    }
}

/// A detector error model instruction. Mirrors `stim.DemInstruction`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let inst = DemInstruction::new(
///     "error",
///     &[0.125],
///     &[target_relative_detector_id(5).unwrap()],
///     "test-tag",
/// ).unwrap();
/// assert_eq!(inst.to_string(), "error[test-tag](0.125) D5");
/// assert_eq!(inst.instruction_type(), "error");
/// assert_eq!(inst.args_copy(), vec![0.125]);
/// assert_eq!(inst.tag(), "test-tag");
///
/// let parsed: DemInstruction = "error(0.01) D0 D1 ^ D2".parse().unwrap();
/// assert_eq!(parsed.target_groups().len(), 2);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct DemInstruction {
    /// The instruction kind.
    pub kind: DemInstructionKind,
    /// Numeric arguments parameterizing the instruction (e.g. probability or coordinates).
    pub args: Vec<f64>,
    /// Targets of the instruction.
    pub targets: Vec<DemTarget>,
    /// Arbitrary text tag attached to the instruction.
    pub tag: String,
    /// Optional repeat block payload when `kind == DemInstructionKind::RepeatBlock`.
    pub repeat: Option<RepeatBlock>,
}

impl DemInstruction {
    /// Constructs and validates a [`DemInstruction`] from a type name, arguments, targets, and tag.
    ///
    /// Instruction names are matched case-insensitively (`"error"`, `"shift_detectors"`,
    /// `"detector"`, `"logical_observable"`). Pass [`DemTarget`] values for non-shift
    /// instructions and `u64` values (or [`DemInstructionTarget::Shift`]) for `"shift_detectors"`.
    pub fn new<T: Into<DemInstructionTarget> + Clone>(
        instruction_type: &str,
        args: &[f64],
        targets: &[T],
        tag: &str,
    ) -> Result<Self, StimError> {
        let mut dem_targets = Vec::new();
        let mut shift_targets = Vec::new();
        for t in targets {
            match t.clone().into() {
                DemInstructionTarget::Target(dt) => {
                    dem_targets.push(dem_ops::DemOpsTarget::from(&dt))
                }
                DemInstructionTarget::Shift(s) => shift_targets.push(s),
            }
        }
        let raw = dem_ops::dem_ops_instruction_validate(
            instruction_type,
            args,
            &dem_targets,
            &shift_targets,
            !dem_targets.is_empty(),
            !shift_targets.is_empty(),
            tag,
        )?;
        DemInstruction::try_from(raw)
    }

    /// Parses a single non-repeat [`DemInstruction`] from text (e.g. `"error(0.125) D5 L6 ^ D4"`).
    pub fn from_text(text: &str) -> Result<Self, StimError> {
        let raw = dem_ops::dem_ops_instruction_from_text(text)?;
        DemInstruction::try_from(raw)
    }

    /// Returns a copy of the list of numbers parameterizing the instruction.
    pub fn args_copy(&self) -> Vec<f64> {
        self.args.clone()
    }

    /// Returns the arbitrary text tag attached to the instruction.
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Returns a copy of the instruction's targets.
    ///
    /// For `shift_detectors`, each target is [`DemInstructionTarget::Shift`]; for other
    /// instructions, each target is [`DemInstructionTarget::Target`].
    pub fn targets_copy(&self) -> Vec<DemInstructionTarget> {
        if self.kind == DemInstructionKind::ShiftDetectors {
            self.targets
                .iter()
                .map(|t| DemInstructionTarget::Shift(t.value))
                .collect()
        } else {
            self.targets
                .iter()
                .cloned()
                .map(DemInstructionTarget::Target)
                .collect()
        }
    }

    /// Returns the lowercase name of the instruction type (e.g. `"error"` or `"shift_detectors"`).
    /// Mirrors `stim.DemInstruction.type`.
    pub fn instruction_type(&self) -> &'static str {
        self.kind.as_str()
    }

    /// Returns the instruction's targets split by target separators (`^`).
    ///
    /// Matches `stim.DemInstruction.target_groups`: an instruction with no targets returns `[[]]`.
    pub fn target_groups(&self) -> Vec<Vec<DemTarget>> {
        if self.targets.is_empty() {
            return vec![Vec::new()];
        }
        let mut groups = Vec::new();
        let mut current = Vec::new();
        for target in &self.targets {
            if target.is_separator() {
                groups.push(std::mem::take(&mut current));
            } else {
                current.push(target.clone());
            }
        }
        groups.push(current);
        groups
    }

    /// Returns non-empty target groups separated by `^`.
    ///
    /// Unlike [`DemInstruction::target_groups`], empty groups are omitted (so an instruction with
    /// no targets returns an empty `Vec`).
    pub fn separated_target_groups(&self) -> Vec<Vec<DemTarget>> {
        let mut groups = Vec::new();
        let mut current = Vec::new();
        for target in &self.targets {
            if target.is_separator() {
                if !current.is_empty() {
                    groups.push(std::mem::take(&mut current));
                }
                continue;
            }
            current.push(target.clone());
        }
        if !current.is_empty() {
            groups.push(current);
        }
        groups
    }

    /// Iterates over the relative detector targets in this instruction.
    pub fn detector_targets(&self) -> impl Iterator<Item = &DemTarget> {
        self.targets
            .iter()
            .filter(|t| matches!(t.kind, DemTargetKind::RelativeDetectorId))
    }

    fn to_ffi_parts(&self) -> (u8, Vec<dem_ops::DemOpsTarget>, Vec<u64>) {
        let kind = dem_instruction_kind_to_u8(self.kind);
        if self.kind == DemInstructionKind::ShiftDetectors {
            let shifts = self.targets.iter().map(|t| t.value).collect();
            (kind, Vec::new(), shifts)
        } else {
            let targets = self
                .targets
                .iter()
                .map(dem_ops::DemOpsTarget::from)
                .collect();
            (kind, targets, Vec::new())
        }
    }
}

impl FromStr for DemInstruction {
    type Err = StimError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_text(s)
    }
}

impl fmt::Display for DemInstruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.kind == DemInstructionKind::RepeatBlock {
            if let Some(ref rep) = self.repeat {
                let mut body = DetectorErrorModel::new();
                if append_instructions_into_model(&mut body, &rep.body).is_ok() {
                    let mut host = DetectorErrorModel::new();
                    if host
                        .append_repeat_block(rep.repeat_count, &body, &self.tag)
                        .is_ok()
                    {
                        return f.write_str(&host.to_stim_string());
                    }
                }
            }
            return write!(f, "repeat");
        }
        let (kind, targets, shifts) = self.to_ffi_parts();
        match dem_ops::dem_ops_instruction_str(kind, &self.args, &targets, &shifts, &self.tag) {
            Ok(s) => f.write_str(&s),
            Err(_) => write!(f, "{}", self.instruction_type()),
        }
    }
}

/// A top-level entry in a [`DetectorErrorModel`]: either a [`DemInstruction`] or a [`DemRepeatBlock`].
#[derive(Debug, Clone, PartialEq)]
pub enum DemItem {
    /// A non-repeat instruction (`error`, `detector`, `logical_observable`, or `shift_detectors`).
    Instruction(DemInstruction),
    /// A repeat block containing a nested [`DetectorErrorModel`].
    RepeatBlock(DemRepeatBlock),
}

impl DemItem {
    /// Returns the instruction type name (`"error"`, `"detector"`, `"logical_observable"`,
    /// `"shift_detectors"`, or `"repeat"`).
    pub fn instruction_type(&self) -> &'static str {
        match self {
            DemItem::Instruction(inst) => inst.instruction_type(),
            DemItem::RepeatBlock(block) => block.instruction_type(),
        }
    }

    /// Returns a reference to the inner [`DemInstruction`] if this item is one.
    pub fn as_instruction(&self) -> Option<&DemInstruction> {
        match self {
            DemItem::Instruction(inst) => Some(inst),
            DemItem::RepeatBlock(_) => None,
        }
    }

    /// Returns a reference to the inner [`DemRepeatBlock`] if this item is one.
    pub fn as_repeat_block(&self) -> Option<&DemRepeatBlock> {
        match self {
            DemItem::Instruction(_) => None,
            DemItem::RepeatBlock(block) => Some(block),
        }
    }
}

impl From<DemInstruction> for DemItem {
    fn from(inst: DemInstruction) -> Self {
        DemItem::Instruction(inst)
    }
}

impl From<DemRepeatBlock> for DemItem {
    fn from(block: DemRepeatBlock) -> Self {
        DemItem::RepeatBlock(block)
    }
}

/// Something that can be appended to a [`DetectorErrorModel`] via [`DetectorErrorModel::append`].
#[derive(Debug, Clone)]
pub enum DemAppendable<'a> {
    /// A single DEM instruction.
    Instruction(&'a DemInstruction),
    /// A repeat block.
    RepeatBlock(&'a DemRepeatBlock),
    /// Another detector error model whose instructions will be appended.
    Model(&'a DetectorErrorModel),
    /// A top-level item returned by [`DetectorErrorModel::get`] or iteration.
    Item(&'a DemItem),
}

impl<'a> From<&'a DemInstruction> for DemAppendable<'a> {
    fn from(value: &'a DemInstruction) -> Self {
        Self::Instruction(value)
    }
}

impl<'a> From<&'a DemRepeatBlock> for DemAppendable<'a> {
    fn from(value: &'a DemRepeatBlock) -> Self {
        Self::RepeatBlock(value)
    }
}

impl<'a> From<&'a DetectorErrorModel> for DemAppendable<'a> {
    fn from(value: &'a DetectorErrorModel) -> Self {
        Self::Model(value)
    }
}

impl<'a> From<&'a DemItem> for DemAppendable<'a> {
    fn from(value: &'a DemItem) -> Self {
        Self::Item(value)
    }
}

/// A single error mechanism from the detector error model.
#[derive(Debug, Clone)]
pub struct DemError {
    /// Error probability in `[0, 1]`.
    pub probability: f64,
    /// Absolute detector indices flipped by this error.
    pub detectors: Vec<u64>,
    /// Logical observable indices flipped by this error.
    pub observables: Vec<u64>,
}

/// Flattened detector error model information.
#[derive(Debug, Clone)]
pub struct DetectorErrorModelFlat {
    /// Flattened error mechanisms.
    pub errors: Vec<DemError>,
    /// Total number of detectors.
    pub num_detectors: u64,
    /// Total number of logical observables.
    pub num_observables: u64,
}

/// Options controlling detector error model extraction.
#[derive(Debug, Clone)]
pub struct DemOptions {
    /// Whether to decompose hypergraph errors into graphlike components.
    pub decompose_errors: bool,
}

impl Default for DemOptions {
    fn default() -> Self {
        Self {
            decompose_errors: true,
        }
    }
}

/// A detector error model that can be inspected, mutated, analyzed, and sampled.
/// Mirrors `stim.DetectorErrorModel`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let dem = DetectorErrorModel::from_text(
///     "error(0.125) D0\nerror(0.125) D0 D1 L0\nerror(0.125) D1\n"
/// ).unwrap();
/// assert_eq!(dem.len(), 3);
/// assert_eq!(dem.num_detectors(), 2);
/// assert_eq!(dem.num_observables(), 1);
/// assert_eq!(dem.num_errors(), 3);
///
/// let shortest = dem.shortest_graphlike_error(true).unwrap();
/// assert_eq!(shortest.len(), 3);
/// ```
pub struct DetectorErrorModel {
    pub(crate) inner: UniquePtr<ffi::DetectorErrorModelHandle>,
}

impl DetectorErrorModel {
    #[allow(dead_code)]
    pub(crate) fn from_inner(inner: UniquePtr<ffi::DetectorErrorModelHandle>) -> Self {
        assert!(
            !inner.is_null(),
            "DetectorErrorModel handle unexpectedly null (internal bug)"
        );
        Self { inner }
    }

    /// Parses a detector error model from text.
    pub fn from_text(src: &str) -> Result<Self, StimError> {
        let inner = ffi::detector_error_model_from_text(src)?;
        Ok(Self::from_inner(inner))
    }

    /// Creates an empty detector error model that can be mutated.
    pub fn new() -> Self {
        Self::from_inner(ffi::detector_error_model_empty())
    }

    /// Generates the detector error model for the provided circuit.
    pub fn from_circuit(circuit: &Circuit, options: DemOptions) -> Result<Self, StimError> {
        let inner =
            ffi::detector_error_model_from_circuit(circuit.as_ref(), options.decompose_errors)?;
        Ok(Self::from_inner(inner))
    }

    /// Reads a detector error model from a file path. Mirrors `stim.DetectorErrorModel.from_file`.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, StimError> {
        // Read on the Rust side so the text is checked to be UTF-8: Stim keeps tag bytes verbatim, and
        // a non-UTF-8 tag would later make `to_string` abort inside the bridge.
        Self::from_text(&read_dem_file(path.as_ref())?)
    }

    /// Reads a detector error model from any [`Read`] stream.
    pub fn from_reader<R: Read>(mut reader: R) -> Result<Self, StimError> {
        let mut text = String::new();
        reader
            .read_to_string(&mut text)
            .map_err(|e| StimError::InvalidArgument(format!("Failed to read DEM: {e}")))?;
        Self::from_text(&text)
    }

    /// Writes this detector error model to a file path (with a trailing newline, matching Stim).
    /// Mirrors `stim.DetectorErrorModel.to_file`.
    pub fn to_file(&self, path: impl AsRef<Path>) -> Result<(), StimError> {
        let path = path.as_ref();
        let file = File::create(path).map_err(|e| {
            StimError::InvalidArgument(format!("Failed to open '{}': {e}", path.display()))
        })?;
        self.to_writer(BufWriter::new(file))
    }

    /// Writes this detector error model to any [`Write`] stream (with a trailing newline).
    pub fn to_writer<W: Write>(&self, mut writer: W) -> Result<(), StimError> {
        writer
            .write_all(self.to_stim_string().as_bytes())
            .and_then(|()| writer.write_all(b"\n"))
            .and_then(|()| writer.flush())
            .map_err(|e| StimError::InvalidArgument(format!("Failed to write DEM: {e}")))
    }

    /// Returns the number of top-level instructions and repeat blocks in the model.
    ///
    /// Instructions nested inside repeat blocks are not included. Mirrors `len(dem)`.
    pub fn len(&self) -> usize {
        dem_ops::dem_ops_len(self.as_ref())
    }

    /// Returns true if the detector error model has no top-level instructions.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns a copy of the top-level instruction or repeat block at `index`.
    /// Mirrors `dem[index]`.
    pub fn get(&self, index: usize) -> Result<DemItem, StimError> {
        if dem_ops::dem_ops_item_is_repeat(self.as_ref(), index)? {
            let meta = dem_ops::dem_ops_get_repeat_meta(self.as_ref(), index)?;
            let body = dem_ops::dem_ops_get_repeat_body(self.as_ref(), index)?;
            Ok(DemItem::RepeatBlock(DemRepeatBlock::with_tag(
                meta.repeat_count,
                Self::from_inner(body),
                bytes_to_string(meta.tag),
            )))
        } else {
            let raw = dem_ops::dem_ops_get_instruction(self.as_ref(), index)?;
            Ok(DemItem::Instruction(DemInstruction::try_from(raw)?))
        }
    }

    /// Returns a sliced copy of the model's top-level instructions, following Python slice rules.
    /// Mirrors `dem[start:stop:step]`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let dem = DetectorErrorModel::from_text(
    ///     "error(0.1) D0\nerror(0.2) D1\nerror(0.3) D2\nerror(0.4) D3\n"
    /// ).unwrap();
    /// let odd = dem.slice(Some(1), None, Some(2)).unwrap();
    /// assert_eq!(odd, DetectorErrorModel::from_text("error(0.2) D1\nerror(0.4) D3").unwrap());
    /// ```
    pub fn slice(
        &self,
        start: Option<isize>,
        stop: Option<isize>,
        step: Option<isize>,
    ) -> Result<Self, StimError> {
        let step_val = step.unwrap_or(1);
        if step_val == 0 {
            return Err(StimError::InvalidArgument(
                "slice step cannot be zero".into(),
            ));
        }
        let len = self.len() as i128;
        let step_128 = step_val as i128;
        let (start_128, slice_len_128) = if step_128 > 0 {
            let s = match start {
                None => 0,
                Some(v) => {
                    let v = v as i128;
                    let v = if v < 0 { v + len } else { v };
                    v.clamp(0, len)
                }
            };
            let e = match stop {
                None => len,
                Some(v) => {
                    let v = v as i128;
                    let v = if v < 0 { v + len } else { v };
                    v.clamp(0, len)
                }
            };
            let count = if e <= s {
                0
            } else {
                (e - s + step_128 - 1) / step_128
            };
            (s, count)
        } else {
            let s = match start {
                None => len - 1,
                Some(v) => {
                    let v = v as i128;
                    let v = if v < 0 { v + len } else { v };
                    v.clamp(-1, len - 1)
                }
            };
            let e = match stop {
                None => -1,
                Some(v) => {
                    let v = v as i128;
                    let v = if v < 0 { v + len } else { v };
                    v.clamp(-1, len - 1)
                }
            };
            let abs_step = -step_128;
            let count = if e >= s {
                0
            } else {
                (s - e + abs_step - 1) / abs_step
            };
            (s, count)
        };

        let start_i64 = i64::try_from(start_128)
            .map_err(|_| StimError::Conversion("slice start exceeds i64".into()))?;
        let step_i64 = i64::try_from(step_128)
            .map_err(|_| StimError::Conversion("slice step exceeds i64".into()))?;
        let slice_len_i64 = i64::try_from(slice_len_128)
            .map_err(|_| StimError::Conversion("slice length exceeds i64".into()))?;
        let inner = dem_ops::dem_ops_slice(self.as_ref(), start_i64, step_i64, slice_len_i64)?;
        Ok(Self::from_inner(inner))
    }

    /// Iterates over copies of the top-level items in this detector error model.
    pub fn iter(&self) -> DemIter<'_> {
        DemIter {
            model: self,
            index: 0,
            len: self.len(),
        }
    }

    /// Clears all instructions and repeat blocks from this detector error model.
    pub fn clear(&mut self) {
        dem_ops::dem_ops_clear(self.inner.pin_mut());
    }

    /// Returns an independent copy of this detector error model. Mirrors `stim.DetectorErrorModel.copy`.
    pub fn copy(&self) -> Self {
        self.clone()
    }

    /// Returns a copy of the detector error model with all tags removed.
    pub fn without_tags(&self) -> Self {
        Self::from_inner(
            dem_ops::dem_ops_without_tags(self.as_ref())
                .expect("failed to strip tags from DetectorErrorModel"),
        )
    }

    /// Fallible version of [`DetectorErrorModel::flattened`].
    pub fn try_flattened(&self) -> Result<Self, StimError> {
        Ok(Self::from_inner(dem_ops::dem_ops_flattened(self.as_ref())?))
    }

    /// Returns a flattened version with repeat blocks and detector shifts removed.
    ///
    /// Panics if flattening overflows detector indices (`>= 2^62`). Use
    /// [`DetectorErrorModel::try_flattened`] to handle errors fallibly.
    pub fn flattened(&self) -> Self {
        self.try_flattened()
            .expect("failed to flatten DetectorErrorModel")
    }

    /// Fallible version of [`DetectorErrorModel::rounded`].
    pub fn try_rounded(&self, digits: u8) -> Result<Self, StimError> {
        Ok(Self::from_inner(dem_ops::dem_ops_rounded(
            self.as_ref(),
            digits,
        )?))
    }

    /// Returns a copy with all error probabilities rounded to `digits` decimal places.
    pub fn rounded(&self, digits: u8) -> Self {
        self.try_rounded(digits)
            .expect("failed to round DetectorErrorModel")
    }

    /// Fallible version of [`DetectorErrorModel::repeated`].
    pub fn try_repeated(&self, reps: u64) -> Result<Self, StimError> {
        Ok(Self::from_inner(dem_ops::dem_ops_mul(self.as_ref(), reps)?))
    }

    /// Multiplies the detector error model by repeating it `reps` times.
    pub fn repeated(&self, reps: u64) -> Self {
        self.try_repeated(reps)
            .expect("failed to repeat DetectorErrorModel")
    }

    /// Mutates this detector error model in place by wrapping its contents in a repeat block.
    ///
    /// Mirrors `dem *= repetitions`: `0` clears the model, `1` leaves it unchanged, `>= 2` wraps
    /// it in a repeat block.
    pub fn repeat_in_place(&mut self, repetitions: u64) -> Result<(), StimError> {
        dem_ops::dem_ops_imul(self.inner.pin_mut(), repetitions)?;
        Ok(())
    }

    /// Fallible version of [`DetectorErrorModel::add`].
    pub fn try_add(&self, other: &Self) -> Result<Self, StimError> {
        Ok(Self::from_inner(dem_ops::dem_ops_add(
            self.as_ref(),
            other.as_ref(),
        )?))
    }

    /// Concatenates two detector error models together.
    pub fn add(&self, other: &Self) -> Self {
        self.try_add(other)
            .expect("failed to add DetectorErrorModels")
    }

    /// Appends all instructions from `other` into `self` in place. Mirrors `dem += other`.
    pub fn add_assign_model(&mut self, other: &Self) -> Result<(), StimError> {
        dem_ops::dem_ops_iadd(self.inner.pin_mut(), other.as_ref())?;
        Ok(())
    }

    /// Returns true if the models are approximately equal within absolute tolerance `atol`.
    pub fn approx_equals(&self, other: &Self, atol: f64) -> bool {
        ffi::detector_error_model_approx_eq(self.as_ref(), other.as_ref(), atol)
    }

    /// Returns the number of detectors (`D#`) in the error model.
    /// Mirrors `stim.DetectorErrorModel.num_detectors`.
    pub fn num_detectors(&self) -> u64 {
        dem_ops::dem_ops_num_detectors(self.as_ref()).expect("failed to count DEM detectors")
    }

    /// Returns the number of logical observables (`L#`) in the error model.
    /// Mirrors `stim.DetectorErrorModel.num_observables`.
    pub fn num_observables(&self) -> u64 {
        dem_ops::dem_ops_num_observables(self.as_ref()).expect("failed to count DEM observables")
    }

    /// Returns the total number of error instructions in the error model (counting errors inside
    /// repeat blocks once per repetition). Mirrors `stim.DetectorErrorModel.num_errors`.
    pub fn num_errors(&self) -> u64 {
        dem_ops::dem_ops_num_errors(self.as_ref()).expect("failed to count DEM errors")
    }

    /// Returns the number of detectors as `usize`.
    pub fn count_detectors(&self) -> Result<usize, StimError> {
        to_usize(dem_ops::dem_ops_num_detectors(self.as_ref())?)
    }

    /// Returns the number of observables as `usize`.
    pub fn count_observables(&self) -> Result<usize, StimError> {
        to_usize(dem_ops::dem_ops_num_observables(self.as_ref())?)
    }

    /// Returns the total detector index shift accumulated across the model.
    pub fn total_detector_shift(&self) -> u64 {
        dem_ops::dem_ops_total_detector_shift(self.as_ref())
            .expect("failed to compute total detector shift")
    }

    /// Returns all top-level instructions (including repeat blocks with nested instruction vectors).
    pub fn instructions(&self) -> Result<Vec<DemInstruction>, StimError> {
        let raw = dem_ops::dem_ops_instructions(self.as_ref())?;
        raw.into_iter().map(DemInstruction::try_from).collect()
    }

    /// Returns all flattened error instructions with repeat loops expanded and detector shifts applied.
    pub fn flattened_error_instructions(&self) -> Result<Vec<DemInstruction>, StimError> {
        let raw = dem_ops::dem_ops_flattened_instructions(self.as_ref())?;
        raw.into_iter().map(DemInstruction::try_from).collect()
    }

    /// Returns the coordinate metadata of detectors in the detector error model.
    ///
    /// When `only` is `None`, coordinates for all detectors `0..num_detectors()` are returned.
    /// When `only` is `Some(indices)`, only those detector indices are returned; indices
    /// `>= num_detectors()` return an error. Mirrors `stim.DetectorErrorModel.get_detector_coordinates`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let dem = DetectorErrorModel::from_text(
    ///     "error(0.25) D0 D1\ndetector(1, 2, 3) D1\nshift_detectors(5) 1\ndetector(1, 2) D2\n"
    /// ).unwrap();
    /// let all = dem.get_detector_coordinates(None).unwrap();
    /// assert_eq!(all[&1], vec![1.0, 2.0, 3.0]);
    /// assert_eq!(all[&3], vec![6.0, 2.0]);
    ///
    /// let subset = dem.get_detector_coordinates(Some(&[1])).unwrap();
    /// assert_eq!(subset.len(), 1);
    /// assert!(dem.get_detector_coordinates(Some(&[500])).is_err());
    /// ```
    pub fn get_detector_coordinates(
        &self,
        only: Option<&[u64]>,
    ) -> Result<BTreeMap<u64, Vec<f64>>, StimError> {
        let (slice, has_only) = match only {
            Some(ids) => (ids, true),
            None => (&[][..], false),
        };
        let data = dem_ops::dem_ops_get_detector_coordinates(self.as_ref(), slice, has_only)?;
        let mut map = BTreeMap::new();
        for entry in data {
            map.insert(entry.detector, entry.coords);
        }
        Ok(map)
    }

    /// Returns detector coordinates for `included` (or all detectors when `included` is empty).
    ///
    /// Panics if any index in `included` is `>= num_detectors()`. Prefer
    /// [`DetectorErrorModel::get_detector_coordinates`] for fallible lookup and empty-subset support.
    pub fn detector_coordinates(&self, included: &[u64]) -> BTreeMap<u64, Vec<f64>> {
        let only = if included.is_empty() {
            None
        } else {
            Some(included)
        };
        self.get_detector_coordinates(only)
            .expect("detector index out of range")
    }

    /// Returns the final accumulated `(detector_shift, coord_shift)` at the end of the model.
    pub fn final_detector_and_coord_shift(&self) -> (u64, Vec<f64>) {
        let raw = dem_ops::dem_ops_final_detector_and_coord_shift(self.as_ref())
            .expect("failed to compute final detector and coordinate shift");
        (raw.detector_shift, raw.coord_shift)
    }

    /// Returns a human-readable summary of detector coordinates.
    pub fn layout_str(&self) -> String {
        dem_ops::dem_ops_layout_str(self.as_ref()).expect("failed to build DEM layout string")
    }

    /// Returns a human-readable summary of detector counts and final shifts.
    pub fn hint_str(&self) -> String {
        dem_ops::dem_ops_hint_str(self.as_ref()).expect("failed to build DEM hint string")
    }

    /// Formats this detector error model in Stim's `.dem` text format.
    pub fn to_stim_string(&self) -> String {
        ffi::detector_error_model_str(self.as_ref())
    }

    /// Finds a minimum-weight set of graphlike errors producing an undetectable logical error.
    ///
    /// When `ignore_ungraphlike_errors` is `true`, errors with more than two detector symptoms
    /// (that are not decomposed into graphlike components) are skipped; when `false`, such
    /// errors cause an error. Mirrors `stim.DetectorErrorModel.shortest_graphlike_error`.
    pub fn shortest_graphlike_error(
        &self,
        ignore_ungraphlike_errors: bool,
    ) -> Result<Self, StimError> {
        let inner =
            dem_ops::dem_ops_shortest_graphlike_error(self.as_ref(), ignore_ungraphlike_errors)?;
        Ok(Self::from_inner(inner))
    }

    /// Compiles a [`CompiledDemSampler`] for batch sampling from this detector error model.
    ///
    /// When `seed` is `Some(s)`, the sampler's PRNG is seeded deterministically with the same
    /// salting as Python `stim`; when `None`, it is seeded from system entropy.
    /// Mirrors `stim.DetectorErrorModel.compile_sampler`.
    pub fn compile_sampler(&self, seed: Option<u64>) -> Result<CompiledDemSampler, StimError> {
        CompiledDemSampler::new(self, seed)
    }

    /// Appends a [`DemInstruction`], [`DemRepeatBlock`], [`DemItem`], or another
    /// [`DetectorErrorModel`] to this model. Mirrors `stim.DetectorErrorModel.append`.
    ///
    /// To append an instruction by name, arguments, and targets, see
    /// [`DetectorErrorModel::append_instruction`].
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut m = DetectorErrorModel::new();
    /// let inst = DemInstruction::new("error", &[0.125], &[DemTarget::relative_detector_id(1).unwrap()], "").unwrap();
    /// m.append(&inst).unwrap();
    /// m.append(&DemRepeatBlock::new(2, m.copy())).unwrap();
    /// assert_eq!(m.len(), 2);
    /// ```
    pub fn append<'a>(&mut self, item: impl Into<DemAppendable<'a>>) -> Result<(), StimError> {
        match item.into() {
            DemAppendable::Instruction(inst) => {
                if inst.kind == DemInstructionKind::RepeatBlock {
                    let rep = inst.repeat.as_ref().ok_or_else(|| {
                        StimError::InvalidArgument(
                            "RepeatBlock DemInstruction is missing its repeat payload.".into(),
                        )
                    })?;
                    let mut body = DetectorErrorModel::new();
                    append_instructions_into_model(&mut body, &rep.body)?;
                    self.append_repeat_block(rep.repeat_count, &body, &inst.tag)
                } else {
                    let (kind, targets, shifts) = inst.to_ffi_parts();
                    dem_ops::dem_ops_append_instruction(
                        self.inner.pin_mut(),
                        kind,
                        &inst.args,
                        &targets,
                        &shifts,
                        &inst.tag,
                    )?;
                    Ok(())
                }
            }
            DemAppendable::RepeatBlock(block) => {
                self.append_repeat_block(block.repeat_count(), &block.body, block.tag())
            }
            DemAppendable::Model(other) => self.add_assign_model(other),
            DemAppendable::Item(DemItem::Instruction(inst)) => self.append(inst),
            DemAppendable::Item(DemItem::RepeatBlock(block)) => self.append(block),
        }
    }

    /// Appends a validated instruction by name, parenthesized arguments, targets, and tag.
    ///
    /// Mirrors `stim.DetectorErrorModel.append(name, parens_arguments, targets, tag=...)`.
    pub fn append_instruction<T: Into<DemInstructionTarget> + Clone>(
        &mut self,
        name: &str,
        parens_arguments: &[f64],
        targets: &[T],
        tag: &str,
    ) -> Result<(), StimError> {
        let inst = DemInstruction::new(name, parens_arguments, targets, tag)?;
        self.append(&inst)
    }

    /// Appends an `error(probability) targets...` instruction.
    pub fn append_error(
        &mut self,
        probability: f64,
        targets: &[DemTarget],
        tag: &str,
    ) -> Result<(), StimError> {
        if !(0.0..=1.0).contains(&probability) {
            return Err(StimError::InvalidArgument(format!(
                "'error' instruction argument must be a probability (0 to 1) but got {probability}"
            )));
        }
        let owned: Vec<_> = targets.iter().map(ffi::DemTargetOwned::from).collect();
        ffi::detector_error_model_append_error(self.inner.pin_mut(), probability, &owned, tag)?;
        Ok(())
    }

    /// Appends a `shift_detectors(coord_shift...) detector_shift` instruction.
    pub fn append_shift_detectors(
        &mut self,
        coord_shift: &[f64],
        detector_shift: u64,
        tag: &str,
    ) -> Result<(), StimError> {
        ffi::detector_error_model_append_shift_detectors(
            self.inner.pin_mut(),
            coord_shift,
            detector_shift,
            tag,
        )?;
        Ok(())
    }

    /// Appends a `detector(coords...) target` instruction.
    pub fn append_detector(
        &mut self,
        coords: &[f64],
        target: &DemTarget,
        tag: &str,
    ) -> Result<(), StimError> {
        ffi::detector_error_model_append_detector(
            self.inner.pin_mut(),
            coords,
            &ffi::DemTargetOwned::from(target),
            tag,
        )?;
        Ok(())
    }

    /// Appends a `logical_observable target` instruction.
    pub fn append_logical_observable(
        &mut self,
        target: &DemTarget,
        tag: &str,
    ) -> Result<(), StimError> {
        ffi::detector_error_model_append_logical_observable(
            self.inner.pin_mut(),
            &ffi::DemTargetOwned::from(target),
            tag,
        )?;
        Ok(())
    }

    /// Appends a `repeat repeat_count { body }` block.
    pub fn append_repeat_block(
        &mut self,
        repeat_count: u64,
        body: &DetectorErrorModel,
        tag: &str,
    ) -> Result<(), StimError> {
        ffi::detector_error_model_append_repeat_block(
            self.inner.pin_mut(),
            repeat_count,
            body.as_ref(),
            tag,
        )?;
        Ok(())
    }

    /// Parses and appends instructions from `.dem` text.
    pub fn append_from_text(&mut self, text: &str) -> Result<(), StimError> {
        ffi::detector_error_model_append_from_text(self.inner.pin_mut(), text)?;
        Ok(())
    }

    /// Parses and appends instructions from a `.dem` file at `path`.
    pub fn append_from_file(&mut self, path: &str) -> Result<(), StimError> {
        let text = read_dem_file(Path::new(path))?;
        self.append_from_text(&text)
    }

    #[allow(dead_code)]
    pub(crate) fn as_ref(&self) -> &ffi::DetectorErrorModelHandle {
        self.inner
            .as_ref()
            .expect("DetectorErrorModel handle unexpectedly null (internal bug)")
    }
}

fn read_dem_file(path: &Path) -> Result<String, StimError> {
    std::fs::read_to_string(path).map_err(|e| {
        StimError::InvalidArgument(format!("Failed to read '{}': {e}", path.display()))
    })
}

/// Iterator over top-level items of a [`DetectorErrorModel`].
#[derive(Debug)]
pub struct DemIter<'a> {
    model: &'a DetectorErrorModel,
    index: usize,
    len: usize,
}

impl Iterator for DemIter<'_> {
    type Item = DemItem;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.len {
            return None;
        }
        let item = self
            .model
            .get(self.index)
            .expect("DEM iterator index unexpectedly out of bounds");
        self.index += 1;
        Some(item)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.len.saturating_sub(self.index);
        (rem, Some(rem))
    }
}

impl ExactSizeIterator for DemIter<'_> {}

impl<'a> IntoIterator for &'a DetectorErrorModel {
    type Item = DemItem;
    type IntoIter = DemIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl Default for DetectorErrorModel {
    fn default() -> Self {
        Self::new()
    }
}

impl FromStr for DetectorErrorModel {
    type Err = StimError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_text(s)
    }
}

impl Clone for DetectorErrorModel {
    fn clone(&self) -> Self {
        Self::from_inner(ffi::detector_error_model_clone(self.as_ref()))
    }
}

impl fmt::Debug for DetectorErrorModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DetectorErrorModel")
            .field("num_detectors", &self.count_detectors().ok())
            .field("num_observables", &self.count_observables().ok())
            .finish()
    }
}

impl PartialEq for DetectorErrorModel {
    fn eq(&self, other: &Self) -> bool {
        ffi::detector_error_model_eq(self.as_ref(), other.as_ref())
    }
}

impl Eq for DetectorErrorModel {}

impl Add for &DetectorErrorModel {
    type Output = DetectorErrorModel;

    fn add(self, rhs: Self) -> Self::Output {
        self.add(rhs)
    }
}

impl AddAssign<&DetectorErrorModel> for DetectorErrorModel {
    fn add_assign(&mut self, rhs: &DetectorErrorModel) {
        self.add_assign_model(rhs)
            .expect("failed to append DetectorErrorModel");
    }
}

impl Mul<u64> for &DetectorErrorModel {
    type Output = DetectorErrorModel;

    fn mul(self, rhs: u64) -> Self::Output {
        self.repeated(rhs)
    }
}

impl Mul<&DetectorErrorModel> for u64 {
    type Output = DetectorErrorModel;

    fn mul(self, rhs: &DetectorErrorModel) -> Self::Output {
        rhs.repeated(self)
    }
}

impl MulAssign<u64> for DetectorErrorModel {
    fn mul_assign(&mut self, rhs: u64) {
        self.repeat_in_place(rhs)
            .expect("failed to repeat DetectorErrorModel in place");
    }
}

impl fmt::Display for DetectorErrorModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_stim_string())
    }
}

fn append_instructions_into_model(
    model: &mut DetectorErrorModel,
    instructions: &[DemInstruction],
) -> Result<(), StimError> {
    for inst in instructions {
        model.append(inst)?;
    }
    Ok(())
}

fn dem_instruction_kind_to_u8(kind: DemInstructionKind) -> u8 {
    match kind {
        DemInstructionKind::Error => KIND_INST_ERROR,
        DemInstructionKind::ShiftDetectors => KIND_INST_SHIFT_DETECTORS,
        DemInstructionKind::Detector => KIND_INST_DETECTOR,
        DemInstructionKind::LogicalObservable => KIND_INST_LOGICAL_OBSERVABLE,
        DemInstructionKind::RepeatBlock => KIND_INST_REPEAT_BLOCK,
    }
}

impl From<&DemTarget> for dem_ops::DemOpsTarget {
    fn from(target: &DemTarget) -> Self {
        Self {
            kind: match target.kind {
                DemTargetKind::RelativeDetectorId => KIND_TARGET_RELATIVE_DETECTOR,
                DemTargetKind::ObservableId => KIND_TARGET_OBSERVABLE,
                DemTargetKind::Separator => KIND_TARGET_SEPARATOR,
            },
            value: target.value,
        }
    }
}

impl TryFrom<dem_ops::DemOpsTarget> for DemTarget {
    type Error = StimError;

    fn try_from(raw: dem_ops::DemOpsTarget) -> Result<Self, Self::Error> {
        let kind = match raw.kind {
            KIND_TARGET_RELATIVE_DETECTOR => DemTargetKind::RelativeDetectorId,
            KIND_TARGET_OBSERVABLE => DemTargetKind::ObservableId,
            KIND_TARGET_SEPARATOR => DemTargetKind::Separator,
            other => {
                return Err(StimError::InvalidArgument(format!(
                    "unknown DemOpsTarget kind {other}"
                )))
            }
        };
        Ok(Self {
            kind,
            value: raw.value,
        })
    }
}

impl TryFrom<dem_ops::DemOpsInstruction> for DemInstruction {
    type Error = StimError;

    fn try_from(raw: dem_ops::DemOpsInstruction) -> Result<Self, Self::Error> {
        let kind = match raw.kind {
            KIND_INST_ERROR => DemInstructionKind::Error,
            KIND_INST_SHIFT_DETECTORS => DemInstructionKind::ShiftDetectors,
            KIND_INST_DETECTOR => DemInstructionKind::Detector,
            KIND_INST_LOGICAL_OBSERVABLE => DemInstructionKind::LogicalObservable,
            KIND_INST_REPEAT_BLOCK => DemInstructionKind::RepeatBlock,
            other => {
                return Err(StimError::InvalidArgument(format!(
                    "unknown DemOpsInstruction kind {other}"
                )))
            }
        };
        let targets = if kind == DemInstructionKind::ShiftDetectors {
            raw.shift_targets
                .into_iter()
                .map(|v| DemTarget {
                    kind: DemTargetKind::RelativeDetectorId,
                    value: v,
                })
                .collect()
        } else {
            raw.targets
                .into_iter()
                .map(DemTarget::try_from)
                .collect::<Result<Vec<_>, _>>()?
        };
        let repeat = if kind == DemInstructionKind::RepeatBlock {
            let body = raw
                .body
                .into_iter()
                .map(DemInstruction::try_from)
                .collect::<Result<Vec<_>, _>>()?;
            Some(RepeatBlock {
                repeat_count: raw.repeat_count,
                body,
            })
        } else {
            None
        };
        Ok(Self {
            kind,
            args: raw.args,
            targets,
            tag: bytes_to_string(raw.tag),
            repeat,
        })
    }
}

impl From<ffi::DemTargetKind> for DemTargetKind {
    fn from(kind: ffi::DemTargetKind) -> Self {
        match kind {
            ffi::DemTargetKind::RELATIVE_DETECTOR_ID => DemTargetKind::RelativeDetectorId,
            ffi::DemTargetKind::OBSERVABLE_ID => DemTargetKind::ObservableId,
            ffi::DemTargetKind::SEPARATOR => DemTargetKind::Separator,
            _ => panic!("unknown DemTargetKind value"),
        }
    }
}

impl From<ffi::DemTargetOwned> for DemTarget {
    fn from(raw: ffi::DemTargetOwned) -> Self {
        Self {
            kind: raw.kind.into(),
            value: raw.value,
        }
    }
}

impl From<DemTarget> for ffi::DemTargetOwned {
    fn from(target: DemTarget) -> Self {
        (&target).into()
    }
}

impl From<&DemTarget> for ffi::DemTargetOwned {
    fn from(target: &DemTarget) -> Self {
        Self {
            kind: match target.kind {
                DemTargetKind::RelativeDetectorId => ffi::DemTargetKind::RELATIVE_DETECTOR_ID,
                DemTargetKind::ObservableId => ffi::DemTargetKind::OBSERVABLE_ID,
                DemTargetKind::Separator => ffi::DemTargetKind::SEPARATOR,
            },
            value: target.value,
        }
    }
}

impl From<ffi::DemInstructionKind> for DemInstructionKind {
    fn from(kind: ffi::DemInstructionKind) -> Self {
        match kind {
            ffi::DemInstructionKind::ERROR => DemInstructionKind::Error,
            ffi::DemInstructionKind::SHIFT_DETECTORS => DemInstructionKind::ShiftDetectors,
            ffi::DemInstructionKind::DETECTOR => DemInstructionKind::Detector,
            ffi::DemInstructionKind::LOGICAL_OBSERVABLE => DemInstructionKind::LogicalObservable,
            ffi::DemInstructionKind::REPEAT_BLOCK => DemInstructionKind::RepeatBlock,
            _ => panic!("unknown DemInstructionKind value"),
        }
    }
}

impl TryFrom<ffi::DemInstructionOwned> for DemInstruction {
    type Error = StimError;

    fn try_from(raw: ffi::DemInstructionOwned) -> Result<Self, Self::Error> {
        let targets = raw.targets.into_iter().map(DemTarget::from).collect();
        let repeat = if raw.kind == ffi::DemInstructionKind::REPEAT_BLOCK {
            let body = raw
                .body
                .into_iter()
                .map(DemInstruction::try_from)
                .collect::<Result<Vec<_>, _>>()?;
            Some(RepeatBlock {
                repeat_count: raw.repeat_count,
                body,
            })
        } else {
            None
        };
        Ok(Self {
            kind: raw.kind.into(),
            args: raw.args,
            targets,
            tag: bytes_to_string(raw.tag),
            repeat,
        })
    }
}

impl From<ffi::DemError> for DemError {
    fn from(raw: ffi::DemError) -> Self {
        Self {
            probability: raw.probability,
            detectors: raw.detectors,
            observables: raw.observables,
        }
    }
}

impl From<ffi::DetectorErrorModelFlat> for DetectorErrorModelFlat {
    fn from(raw: ffi::DetectorErrorModelFlat) -> Self {
        Self {
            errors: raw.errors.into_iter().map(DemError::from).collect(),
            num_detectors: raw.num_detectors,
            num_observables: raw.num_observables,
        }
    }
}
