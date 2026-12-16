use crate::dem::{DemTarget, DemTargetKind};
use crate::ffi::circuit_analysis as ffi;
use crate::gate_target::GateTarget;
use crate::StimError;
use std::fmt;

pub(crate) const DEM_KIND_DETECTOR: u8 = 0;
pub(crate) const DEM_KIND_OBSERVABLE: u8 = 1;
pub(crate) const DEM_KIND_SEPARATOR: u8 = 2;

pub(crate) fn dem_target_from_parts(kind: u8, value: u64) -> DemTarget {
    match kind {
        DEM_KIND_DETECTOR => DemTarget {
            kind: DemTargetKind::RelativeDetectorId,
            value,
        },
        DEM_KIND_OBSERVABLE => DemTarget {
            kind: DemTargetKind::ObservableId,
            value,
        },
        DEM_KIND_SEPARATOR => DemTarget {
            kind: DemTargetKind::Separator,
            value: 0,
        },
        other => panic!("unknown DemTargetKind value {other}"),
    }
}

pub(crate) fn dem_target_to_parts(target: &DemTarget) -> (u8, u64) {
    match target.kind {
        DemTargetKind::RelativeDetectorId => (DEM_KIND_DETECTOR, target.value),
        DemTargetKind::ObservableId => (DEM_KIND_OBSERVABLE, target.value),
        DemTargetKind::Separator => (DEM_KIND_SEPARATOR, 0),
    }
}

/// Describes the location of an instruction being executed within a circuit or `REPEAT` block,
/// distinguishing between separate loop iterations.
///
/// Mirrors `stim.CircuitErrorLocationStackFrame`.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let frame = CircuitErrorLocationStackFrame::new(1, 2, 3);
/// assert_eq!(frame.instruction_offset(), 1);
/// assert_eq!(frame.iteration_index(), 2);
/// assert_eq!(frame.instruction_repetitions_arg(), 3);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CircuitErrorLocationStackFrame {
    instruction_offset: u64,
    iteration_index: u64,
    instruction_repetitions_arg: u64,
}

impl CircuitErrorLocationStackFrame {
    /// Creates a new [`CircuitErrorLocationStackFrame`].
    pub fn new(
        instruction_offset: u64,
        iteration_index: u64,
        instruction_repetitions_arg: u64,
    ) -> Self {
        Self {
            instruction_offset,
            iteration_index,
            instruction_repetitions_arg,
        }
    }

    /// Returns the index of the instruction within the circuit or parent `REPEAT` block.
    pub fn instruction_offset(&self) -> u64 {
        self.instruction_offset
    }

    /// Returns the 0-based loop iteration index containing this instruction (or `0` outside loops).
    pub fn iteration_index(&self) -> u64 {
        self.iteration_index
    }

    /// Returns the repetition count if this frame refers to a `REPEAT` block (or `0` otherwise).
    pub fn instruction_repetitions_arg(&self) -> u64 {
        self.instruction_repetitions_arg
    }

    pub(crate) fn to_raw(self) -> ffi::RawStackFrame {
        ffi::RawStackFrame {
            instruction_offset: self.instruction_offset,
            iteration_index: self.iteration_index,
            instruction_repetitions_arg: self.instruction_repetitions_arg,
        }
    }
}

impl From<ffi::RawStackFrame> for CircuitErrorLocationStackFrame {
    fn from(raw: ffi::RawStackFrame) -> Self {
        Self {
            instruction_offset: raw.instruction_offset,
            iteration_index: raw.iteration_index,
            instruction_repetitions_arg: raw.instruction_repetitions_arg,
        }
    }
}

impl fmt::Display for CircuitErrorLocationStackFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match ffi::circuit_analysis_stack_frame_str(&self.to_raw()) {
            Ok(s) => f.write_str(&s),
            Err(_) => fmt::Debug::fmt(self, f),
        }
    }
}

/// A [`GateTarget`] paired with associated qubit coordinate metadata.
///
/// Mirrors `stim.GateTargetWithCoords`.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let target = GateTargetWithCoords::new(GateTarget::x(5)?, vec![1.0, 2.0, 3.0]);
/// assert_eq!(target.gate_target(), GateTarget::x(5)?);
/// assert_eq!(target.coords(), &[1.0, 2.0, 3.0]);
/// assert_eq!(target.to_string(), "X5[coords 1,2,3]");
/// # Ok::<(), StimError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct GateTargetWithCoords {
    gate_target: GateTarget,
    coords: Vec<f64>,
}

impl GateTargetWithCoords {
    /// Creates a new [`GateTargetWithCoords`].
    pub fn new(gate_target: GateTarget, coords: Vec<f64>) -> Self {
        Self {
            gate_target,
            coords,
        }
    }

    /// Returns the underlying [`GateTarget`].
    pub fn gate_target(&self) -> GateTarget {
        self.gate_target
    }

    /// Returns the coordinate metadata associated with this gate target.
    pub fn coords(&self) -> &[f64] {
        &self.coords
    }

    pub(crate) fn to_raw(&self) -> ffi::RawGateTargetWithCoords {
        ffi::RawGateTargetWithCoords {
            gate_target: self.gate_target.raw(),
            coords: self.coords.clone(),
        }
    }
}

impl From<ffi::RawGateTargetWithCoords> for GateTargetWithCoords {
    fn from(raw: ffi::RawGateTargetWithCoords) -> Self {
        Self {
            gate_target: GateTarget::from_raw(raw.gate_target),
            coords: raw.coords,
        }
    }
}

impl fmt::Display for GateTargetWithCoords {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match ffi::circuit_analysis_gate_target_with_coords_str(&self.to_raw()) {
            Ok(s) => f.write_str(&s),
            Err(_) => fmt::Debug::fmt(self, f),
        }
    }
}

/// A [`DemTarget`] paired with associated detector coordinate metadata.
///
/// Mirrors `stim.DemTargetWithCoords`.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let target = DemTargetWithCoords::new(DemTarget::relative_detector(5), vec![1.0, 2.0, 3.0]);
/// assert_eq!(target.dem_target(), &DemTarget::relative_detector(5));
/// assert_eq!(target.coords(), &[1.0, 2.0, 3.0]);
/// assert_eq!(target.to_string(), "D5[coords 1,2,3]");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct DemTargetWithCoords {
    dem_target: DemTarget,
    coords: Vec<f64>,
}

impl DemTargetWithCoords {
    /// Creates a new [`DemTargetWithCoords`].
    pub fn new(dem_target: DemTarget, coords: Vec<f64>) -> Self {
        Self { dem_target, coords }
    }

    /// Returns the underlying [`DemTarget`].
    pub fn dem_target(&self) -> &DemTarget {
        &self.dem_target
    }

    /// Returns the coordinate metadata associated with this DEM target.
    pub fn coords(&self) -> &[f64] {
        &self.coords
    }

    pub(crate) fn to_raw(&self) -> ffi::RawDemTargetWithCoords {
        let (dem_target_kind, dem_target_value) = dem_target_to_parts(&self.dem_target);
        ffi::RawDemTargetWithCoords {
            dem_target_kind,
            dem_target_value,
            coords: self.coords.clone(),
        }
    }
}

impl From<ffi::RawDemTargetWithCoords> for DemTargetWithCoords {
    fn from(raw: ffi::RawDemTargetWithCoords) -> Self {
        Self {
            dem_target: dem_target_from_parts(raw.dem_target_kind, raw.dem_target_value),
            coords: raw.coords,
        }
    }
}

impl fmt::Display for DemTargetWithCoords {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match ffi::circuit_analysis_dem_target_with_coords_str(&self.to_raw()) {
            Ok(s) => f.write_str(&s),
            Err(_) => fmt::Debug::fmt(self, f),
        }
    }
}

/// Describes a measurement flipped by an error mechanism, including its record index and observable.
///
/// Mirrors `stim.FlippedMeasurement`.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let flipped = FlippedMeasurement::new(
///     Some(1),
///     vec![GateTargetWithCoords::new(GateTarget::z(10)?, vec![])],
/// );
/// assert_eq!(flipped.record_index(), Some(1));
/// assert_eq!(flipped.observable().len(), 1);
/// # Ok::<(), StimError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct FlippedMeasurement {
    record_index: Option<u64>,
    observable: Vec<GateTargetWithCoords>,
}

impl FlippedMeasurement {
    /// Creates a new [`FlippedMeasurement`].
    ///
    /// Pass `None` for `record_index` if no measurement record index is associated.
    pub fn new(record_index: Option<u64>, observable: Vec<GateTargetWithCoords>) -> Self {
        Self {
            record_index,
            observable,
        }
    }

    /// Returns the measurement record index of the flipped measurement, if present.
    pub fn record_index(&self) -> Option<u64> {
        self.record_index
    }

    /// Returns the Pauli observable terms of the flipped measurement.
    pub fn observable(&self) -> &[GateTargetWithCoords] {
        &self.observable
    }

    pub(crate) fn to_raw(&self) -> ffi::RawFlippedMeasurement {
        ffi::RawFlippedMeasurement {
            record_index: self.record_index.unwrap_or(u64::MAX),
            observable: self.observable.iter().map(|g| g.to_raw()).collect(),
        }
    }
}

impl From<ffi::RawFlippedMeasurement> for FlippedMeasurement {
    fn from(raw: ffi::RawFlippedMeasurement) -> Self {
        Self {
            record_index: if raw.record_index == u64::MAX {
                None
            } else {
                Some(raw.record_index)
            },
            observable: raw
                .observable
                .into_iter()
                .map(GateTargetWithCoords::from)
                .collect(),
        }
    }
}

impl fmt::Display for FlippedMeasurement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match ffi::circuit_analysis_flipped_measurement_str(&self.to_raw()) {
            Ok(s) => f.write_str(&s),
            Err(_) => fmt::Debug::fmt(self, f),
        }
    }
}

/// Describes a specific range of targets within a circuit instruction.
///
/// Mirrors `stim.CircuitTargetsInsideInstruction`.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let targets = CircuitTargetsInsideInstruction::new(
///     "X_ERROR",
///     "",
///     vec![0.25],
///     0,
///     1,
///     vec![GateTargetWithCoords::new(GateTarget::qubit(0)?, vec![])],
/// )?;
/// assert_eq!(targets.gate(), Some("X_ERROR"));
/// assert_eq!(targets.args(), &[0.25]);
/// assert_eq!(targets.to_string(), "X_ERROR(0.25) 0");
/// # Ok::<(), StimError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct CircuitTargetsInsideInstruction {
    gate: Option<String>,
    tag: String,
    args: Vec<f64>,
    target_range_start: usize,
    target_range_end: usize,
    targets_in_range: Vec<GateTargetWithCoords>,
}

impl CircuitTargetsInsideInstruction {
    /// Creates a new [`CircuitTargetsInsideInstruction`], validating and canonicalizing `gate`.
    ///
    /// Returns an error if `gate` is not a recognized Stim gate name (an empty string represents
    /// no gate, in which case [`Self::gate`] returns `None`).
    pub fn new(
        gate: &str,
        tag: impl Into<String>,
        args: Vec<f64>,
        target_range_start: usize,
        target_range_end: usize,
        targets_in_range: Vec<GateTargetWithCoords>,
    ) -> Result<Self, StimError> {
        let canonical = ffi::circuit_analysis_canonical_gate_name(gate)?;
        let gate = if canonical.is_empty() {
            None
        } else {
            Some(canonical)
        };
        Ok(Self {
            gate,
            tag: tag.into(),
            args,
            target_range_start,
            target_range_end,
            targets_in_range,
        })
    }

    /// Returns the canonical name of the gate/instruction, or `None` if unset.
    pub fn gate(&self) -> Option<&str> {
        self.gate.as_deref()
    }

    /// Returns the tag attached to the instruction.
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Returns the parenthesized arguments of the instruction.
    pub fn args(&self) -> &[f64] {
        &self.args
    }

    /// Returns the inclusive start index of the target slice inside the instruction.
    pub fn target_range_start(&self) -> usize {
        self.target_range_start
    }

    /// Returns the exclusive end index of the target slice inside the instruction.
    pub fn target_range_end(&self) -> usize {
        self.target_range_end
    }

    /// Returns the targets in the executing range, with coordinate metadata.
    pub fn targets_in_range(&self) -> &[GateTargetWithCoords] {
        &self.targets_in_range
    }

    pub(crate) fn to_raw(&self) -> ffi::RawCircuitTargetsInsideInstruction {
        ffi::RawCircuitTargetsInsideInstruction {
            gate: self.gate.clone().unwrap_or_default(),
            tag: self.tag.clone(),
            args: self.args.clone(),
            target_range_start: self.target_range_start,
            target_range_end: self.target_range_end,
            targets_in_range: self.targets_in_range.iter().map(|t| t.to_raw()).collect(),
        }
    }
}

impl From<ffi::RawCircuitTargetsInsideInstruction> for CircuitTargetsInsideInstruction {
    fn from(raw: ffi::RawCircuitTargetsInsideInstruction) -> Self {
        Self {
            gate: if raw.gate.is_empty() {
                None
            } else {
                Some(raw.gate)
            },
            tag: raw.tag,
            args: raw.args,
            target_range_start: raw.target_range_start,
            target_range_end: raw.target_range_end,
            targets_in_range: raw
                .targets_in_range
                .into_iter()
                .map(GateTargetWithCoords::from)
                .collect(),
        }
    }
}

impl fmt::Display for CircuitTargetsInsideInstruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match ffi::circuit_analysis_targets_inside_instruction_str(&self.to_raw()) {
            Ok(s) => f.write_str(&s),
            Err(_) => fmt::Debug::fmt(self, f),
        }
    }
}

/// Describes the location and effect of an error mechanism inside a [`crate::Circuit`].
///
/// Mirrors `stim.CircuitErrorLocation`.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let circuit = Circuit::from_text("
///     R 0
///     TICK
///     Y_ERROR[tag1](0.125) 0
///     M 0
///     OBSERVABLE_INCLUDE(0) rec[-1]
/// ")?;
/// let errors = circuit.shortest_graphlike_error(true, false)?;
/// let loc = &errors[0].circuit_error_locations()[0];
/// assert_eq!(loc.tick_offset(), 1);
/// assert_eq!(loc.noise_tag(), "tag1");
/// assert!(loc.flipped_measurement().is_none());
/// assert_eq!(loc.flipped_pauli_product()[0].gate_target(), GateTarget::y(0)?);
/// # Ok::<(), StimError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct CircuitErrorLocation {
    noise_tag: String,
    tick_offset: u64,
    flipped_pauli_product: Vec<GateTargetWithCoords>,
    flipped_measurement: Option<FlippedMeasurement>,
    instruction_targets: CircuitTargetsInsideInstruction,
    stack_frames: Vec<CircuitErrorLocationStackFrame>,
}

impl CircuitErrorLocation {
    /// Creates a new [`CircuitErrorLocation`].
    pub fn new(
        tick_offset: u64,
        flipped_pauli_product: Vec<GateTargetWithCoords>,
        flipped_measurement: Option<FlippedMeasurement>,
        instruction_targets: CircuitTargetsInsideInstruction,
        stack_frames: Vec<CircuitErrorLocationStackFrame>,
        noise_tag: impl Into<String>,
    ) -> Self {
        let flipped_measurement =
            flipped_measurement.filter(|m| m.record_index.is_some() || !m.observable.is_empty());
        Self {
            noise_tag: noise_tag.into(),
            tick_offset,
            flipped_pauli_product,
            flipped_measurement,
            instruction_targets,
            stack_frames,
        }
    }

    /// Returns the number of `TICK` instructions executed before this error occurred.
    pub fn tick_offset(&self) -> u64 {
        self.tick_offset
    }

    /// Returns the tag on the noise instruction that caused this error.
    pub fn noise_tag(&self) -> &str {
        &self.noise_tag
    }

    /// Returns the Pauli errors applied to qubits by this error mechanism.
    pub fn flipped_pauli_product(&self) -> &[GateTargetWithCoords] {
        &self.flipped_pauli_product
    }

    /// Returns the measurement flipped by this error mechanism, or `None` if it is not a measurement error.
    pub fn flipped_measurement(&self) -> Option<&FlippedMeasurement> {
        self.flipped_measurement.as_ref()
    }

    /// Returns the specific instruction and target range that produced this error.
    pub fn instruction_targets(&self) -> &CircuitTargetsInsideInstruction {
        &self.instruction_targets
    }

    /// Returns the stack trace locating this error within the circuit and any enclosing `REPEAT` blocks.
    pub fn stack_frames(&self) -> &[CircuitErrorLocationStackFrame] {
        &self.stack_frames
    }

    pub(crate) fn to_raw(&self) -> ffi::RawCircuitErrorLocation {
        let flipped_measurement = match &self.flipped_measurement {
            Some(m) => m.to_raw(),
            None => ffi::RawFlippedMeasurement {
                record_index: u64::MAX,
                observable: Vec::new(),
            },
        };
        ffi::RawCircuitErrorLocation {
            noise_tag: self.noise_tag.clone(),
            tick_offset: self.tick_offset,
            flipped_pauli_product: self
                .flipped_pauli_product
                .iter()
                .map(|p| p.to_raw())
                .collect(),
            flipped_measurement,
            instruction_targets: self.instruction_targets.to_raw(),
            stack_frames: self.stack_frames.iter().map(|f| f.to_raw()).collect(),
        }
    }
}

impl From<ffi::RawCircuitErrorLocation> for CircuitErrorLocation {
    fn from(raw: ffi::RawCircuitErrorLocation) -> Self {
        let flipped_measurement = if raw.flipped_measurement.observable.is_empty()
            && raw.flipped_measurement.record_index == u64::MAX
        {
            None
        } else {
            Some(FlippedMeasurement::from(raw.flipped_measurement))
        };
        Self {
            noise_tag: raw.noise_tag,
            tick_offset: raw.tick_offset,
            flipped_pauli_product: raw
                .flipped_pauli_product
                .into_iter()
                .map(GateTargetWithCoords::from)
                .collect(),
            flipped_measurement,
            instruction_targets: CircuitTargetsInsideInstruction::from(raw.instruction_targets),
            stack_frames: raw
                .stack_frames
                .into_iter()
                .map(CircuitErrorLocationStackFrame::from)
                .collect(),
        }
    }
}

impl fmt::Display for CircuitErrorLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match ffi::circuit_analysis_error_location_str(&self.to_raw()) {
            Ok(s) => f.write_str(&s),
            Err(_) => fmt::Debug::fmt(self, f),
        }
    }
}

/// Explains how a detector error model error corresponds to physical error location(s) in a circuit.
///
/// Mirrors `stim.ExplainedError`.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let circuit = Circuit::from_text("
///     R 0
///     TICK
///     Y_ERROR(0.125) 0
///     M 0
///     OBSERVABLE_INCLUDE(0) rec[-1]
/// ")?;
/// let errors = circuit.shortest_graphlike_error(true, false)?;
/// assert_eq!(errors.len(), 1);
/// assert_eq!(errors[0].dem_error_terms()[0].dem_target(), &DemTarget::observable(0));
/// # Ok::<(), StimError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ExplainedError {
    dem_error_terms: Vec<DemTargetWithCoords>,
    circuit_error_locations: Vec<CircuitErrorLocation>,
}

impl ExplainedError {
    /// Creates a new [`ExplainedError`].
    pub fn new(
        dem_error_terms: Vec<DemTargetWithCoords>,
        circuit_error_locations: Vec<CircuitErrorLocation>,
    ) -> Self {
        Self {
            dem_error_terms,
            circuit_error_locations,
        }
    }

    /// Returns the detector and observable targets flipped by this error mechanism.
    pub fn dem_error_terms(&self) -> &[DemTargetWithCoords] {
        &self.dem_error_terms
    }

    /// Returns the circuit error locations that produce the symptoms in [`Self::dem_error_terms`].
    pub fn circuit_error_locations(&self) -> &[CircuitErrorLocation] {
        &self.circuit_error_locations
    }

    pub(crate) fn to_raw(&self) -> ffi::RawExplainedError {
        ffi::RawExplainedError {
            dem_error_terms: self.dem_error_terms.iter().map(|t| t.to_raw()).collect(),
            circuit_error_locations: self
                .circuit_error_locations
                .iter()
                .map(|l| l.to_raw())
                .collect(),
        }
    }
}

impl From<ffi::RawExplainedError> for ExplainedError {
    fn from(raw: ffi::RawExplainedError) -> Self {
        Self {
            dem_error_terms: raw
                .dem_error_terms
                .into_iter()
                .map(DemTargetWithCoords::from)
                .collect(),
            circuit_error_locations: raw
                .circuit_error_locations
                .into_iter()
                .map(CircuitErrorLocation::from)
                .collect(),
        }
    }
}

impl fmt::Display for ExplainedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match ffi::circuit_analysis_explained_error_str(&self.to_raw()) {
            Ok(s) => f.write_str(&s),
            Err(_) => fmt::Debug::fmt(self, f),
        }
    }
}
