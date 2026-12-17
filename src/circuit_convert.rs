use crate::circuit::Circuit;
use crate::ffi;
use crate::flow::Flow;
use crate::gate_target::{
    GateTarget, COMBINER_BIT, PAULI_X_BIT, PAULI_Z_BIT, RECORD_BIT, SWEEP_BIT,
};
use crate::matched_error::{CircuitErrorLocation, CircuitErrorLocationStackFrame, ExplainedError};
use crate::tableau::{Tableau, ToTableauOptions};
use crate::StimError;
use std::collections::{BTreeMap, HashMap};

/// A stack frame identifying an instruction inside a circuit (and any enclosing
/// `REPEAT` blocks) when marking errors in a Crumble URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CrumbleStackFrame {
    /// Zero-based index of the instruction within the circuit or `REPEAT` body.
    pub instruction_offset: u64,
    /// Zero-based iteration index inside an enclosing `REPEAT` block (`0` at top level).
    pub iteration_index: u64,
}

impl From<CircuitErrorLocationStackFrame> for CrumbleStackFrame {
    fn from(frame: CircuitErrorLocationStackFrame) -> Self {
        Self {
            instruction_offset: frame.instruction_offset(),
            iteration_index: frame.iteration_index(),
        }
    }
}

/// An error location to highlight with `MARK` annotations in [`Circuit::to_crumble_url`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CrumbleMark {
    /// Integer mark index written into `MARKX(k)` / `MARKY(k)` / `MARKZ(k)`.
    pub mark_index: i32,
    /// Pauli targets (`GateTarget::x`, `y`, or `z`) to mark at the instruction location.
    pub flipped_pauli_product: Vec<GateTarget>,
    /// Optional Pauli target(s) describing a flipped measurement's measured observable.
    pub measured_observable: Vec<GateTarget>,
    /// Stack trace of instructions locating where to insert the mark.
    pub stack_frames: Vec<CrumbleStackFrame>,
}

impl CrumbleMark {
    /// Builds a [`CrumbleMark`] from an [`ExplainedError`]'s first [`CircuitErrorLocation`],
    /// matching `stim.Circuit.to_crumble_url`.
    ///
    /// Returns `None` if `error.circuit_error_locations()` is empty.
    pub fn from_explained_error(mark_index: i32, error: &ExplainedError) -> Option<Self> {
        error
            .circuit_error_locations()
            .first()
            .map(|loc| Self::from((mark_index, loc)))
    }

    /// Builds [`CrumbleMark`] entries for every [`ExplainedError`] in `errors` that has at least
    /// one [`CircuitErrorLocation`].
    pub fn from_explained_errors(mark_index: i32, errors: &[ExplainedError]) -> Vec<Self> {
        errors
            .iter()
            .filter_map(|err| Self::from_explained_error(mark_index, err))
            .collect()
    }
}

impl From<(i32, &CircuitErrorLocation)> for CrumbleMark {
    fn from((mark_index, loc): (i32, &CircuitErrorLocation)) -> Self {
        Self {
            mark_index,
            flipped_pauli_product: loc
                .flipped_pauli_product()
                .iter()
                .map(|g| g.gate_target())
                .collect(),
            measured_observable: loc
                .flipped_measurement()
                .map(|m| m.observable().iter().map(|g| g.gate_target()).collect())
                .unwrap_or_default(),
            stack_frames: loc
                .stack_frames()
                .iter()
                .copied()
                .map(CrumbleStackFrame::from)
                .collect(),
        }
    }
}

impl From<(i32, CircuitErrorLocation)> for CrumbleMark {
    fn from((mark_index, loc): (i32, CircuitErrorLocation)) -> Self {
        Self::from((mark_index, &loc))
    }
}

impl From<(i32, &ExplainedError)> for CrumbleMark {
    fn from((mark_index, error): (i32, &ExplainedError)) -> Self {
        Self::from_explained_error(mark_index, error).unwrap_or(Self {
            mark_index,
            ..Default::default()
        })
    }
}

impl From<(i32, ExplainedError)> for CrumbleMark {
    fn from((mark_index, error): (i32, ExplainedError)) -> Self {
        Self::from((mark_index, &error))
    }
}

/// Inputs accepted as the `mark` argument of [`Circuit::to_crumble_url`].
///
/// Accepts both Python-style mappings from mark index to [`ExplainedError`]s
/// (`BTreeMap<i32, Vec<ExplainedError>>`, `HashMap<i32, Vec<ExplainedError>>`,
/// `(i32, &[ExplainedError])`, etc.) and explicit [`CrumbleMark`] collections.
pub trait IntoCrumbleMarks {
    /// Converts `self` into the list of [`CrumbleMark`] entries to embed in the Crumble URL.
    fn into_crumble_marks(self) -> Vec<CrumbleMark>;
}

impl IntoCrumbleMarks for () {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        Vec::new()
    }
}

impl<T: IntoCrumbleMarks> IntoCrumbleMarks for Option<T> {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        match self {
            Some(inner) => inner.into_crumble_marks(),
            None => Vec::new(),
        }
    }
}

impl IntoCrumbleMarks for &[CrumbleMark] {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        self.to_vec()
    }
}

impl<const N: usize> IntoCrumbleMarks for &[CrumbleMark; N] {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        self.to_vec()
    }
}

impl<const N: usize> IntoCrumbleMarks for [CrumbleMark; N] {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        self.into_iter().collect()
    }
}

impl IntoCrumbleMarks for &Vec<CrumbleMark> {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        self.clone()
    }
}

impl IntoCrumbleMarks for Vec<CrumbleMark> {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        self
    }
}

impl IntoCrumbleMarks for (i32, &[ExplainedError]) {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        CrumbleMark::from_explained_errors(self.0, self.1)
    }
}

impl IntoCrumbleMarks for (i32, &Vec<ExplainedError>) {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        CrumbleMark::from_explained_errors(self.0, self.1)
    }
}

impl IntoCrumbleMarks for (i32, Vec<ExplainedError>) {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        CrumbleMark::from_explained_errors(self.0, &self.1)
    }
}

impl IntoCrumbleMarks for (i32, &ExplainedError) {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        CrumbleMark::from_explained_error(self.0, self.1)
            .into_iter()
            .collect()
    }
}

impl IntoCrumbleMarks for (i32, ExplainedError) {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        (self.0, &self.1).into_crumble_marks()
    }
}

impl IntoCrumbleMarks for &BTreeMap<i32, Vec<ExplainedError>> {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        let mut out = Vec::new();
        for (&mark_index, errors) in self {
            out.extend(CrumbleMark::from_explained_errors(mark_index, errors));
        }
        out
    }
}

impl IntoCrumbleMarks for BTreeMap<i32, Vec<ExplainedError>> {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        (&self).into_crumble_marks()
    }
}

impl IntoCrumbleMarks for &BTreeMap<i32, &[ExplainedError]> {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        let mut out = Vec::new();
        for (&mark_index, errors) in self {
            out.extend(CrumbleMark::from_explained_errors(mark_index, errors));
        }
        out
    }
}

impl IntoCrumbleMarks for BTreeMap<i32, &[ExplainedError]> {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        (&self).into_crumble_marks()
    }
}

impl<S> IntoCrumbleMarks for &HashMap<i32, Vec<ExplainedError>, S> {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        let mut out = Vec::new();
        for (&mark_index, errors) in self {
            out.extend(CrumbleMark::from_explained_errors(mark_index, errors));
        }
        out
    }
}

impl<S> IntoCrumbleMarks for HashMap<i32, Vec<ExplainedError>, S> {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        (&self).into_crumble_marks()
    }
}

impl<S> IntoCrumbleMarks for &HashMap<i32, &[ExplainedError], S> {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        let mut out = Vec::new();
        for (&mark_index, errors) in self {
            out.extend(CrumbleMark::from_explained_errors(mark_index, errors));
        }
        out
    }
}

impl<S> IntoCrumbleMarks for HashMap<i32, &[ExplainedError], S> {
    fn into_crumble_marks(self) -> Vec<CrumbleMark> {
        (&self).into_crumble_marks()
    }
}

fn is_valid_pauli_qubit_target(target: GateTarget) -> bool {
    let raw = target.raw();
    let has_pauli = (raw & (PAULI_X_BIT | PAULI_Z_BIT)) != 0;
    let has_non_qubit = (raw & (RECORD_BIT | SWEEP_BIT | COMBINER_BIT)) != 0;
    has_pauli && !has_non_qubit
}

fn flows_to_ffi(
    flows: &[Flow],
) -> Result<cxx::UniquePtr<ffi::circuit_convert::CircuitConvertFlowVec>, StimError> {
    let mut vec = ffi::circuit_convert::circuit_convert_flow_vec_new();
    for flow in flows {
        ffi::circuit_convert::circuit_convert_flow_vec_push(vec.pin_mut(), flow.as_ref())?;
    }
    Ok(vec)
}

fn flows_from_ffi(
    vec: &ffi::circuit_convert::CircuitConvertFlowVec,
) -> Result<Vec<Flow>, StimError> {
    let len = ffi::circuit_convert::circuit_convert_flow_vec_len(vec);
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let handle = ffi::circuit_convert::circuit_convert_flow_vec_get(vec, i)?;
        out.push(Flow::from_inner(handle));
    }
    Ok(out)
}

impl Circuit {
    /// Returns a circuit that applies the same operations inverted and in reverse order.
    ///
    /// Leading `QUBIT_COORDS` instructions are preserved at the start of the returned circuit.
    /// Returns an error if the circuit contains non-invertible operations such as measurements,
    /// resets, noise, detectors, or non-leading `QUBIT_COORDS`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("S 0 1\nISWAP 0 1 1 2")?;
    /// let expected = Circuit::from_text("ISWAP_DAG 1 2 0 1\nS_DAG 1 0")?;
    /// assert_eq!(circuit.inverse()?, expected);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn inverse(&self) -> Result<Circuit, StimError> {
        let inner = ffi::circuit_convert::circuit_convert_inverse(self.as_ref())?;
        Ok(Circuit::from_inner(inner))
    }

    /// Converts the circuit into an equivalent stabilizer [`Tableau`] (up to global phase).
    ///
    /// Returns an error if the circuit contains noise, measurements, or resets unless the
    /// corresponding flag in `options` is enabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("H 0\nCNOT 0 1")?;
    /// let tableau = circuit.to_tableau(ToTableauOptions::default())?;
    /// assert_eq!(tableau.len(), 2);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn to_tableau(&self, options: ToTableauOptions) -> Result<Tableau, StimError> {
        let inner = ffi::circuit_convert::circuit_convert_to_tableau(
            self.as_ref(),
            options.ignore_noise,
            options.ignore_measurement,
            options.ignore_reset,
        )?;
        Ok(Tableau::from_inner(inner))
    }

    /// Exports the circuit to an equivalent OpenQASM 2 or OpenQASM 3 program.
    ///
    /// `open_qasm_version` must be `2` or `3`. When `skip_dets_and_obs` is `false`, `dets`
    /// and `obs` registers are emitted (OpenQASM 3 only) using a reference simulation of the
    /// circuit.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("H 0\nCX 0 1\nM 0 1\nDETECTOR rec[-1] rec[-2]")?;
    /// let qasm = circuit.to_qasm(3, false)?;
    /// assert!(qasm.starts_with("OPENQASM 3.0;"));
    /// assert!(qasm.contains("dets[0]"));
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn to_qasm(
        &self,
        open_qasm_version: u32,
        skip_dets_and_obs: bool,
    ) -> Result<String, StimError> {
        let version = i32::try_from(open_qasm_version).map_err(|_| {
            StimError::InvalidArgument(
                "Only open_qasm_version=2 and open_qasm_version=3 are supported.".to_string(),
            )
        })?;
        Ok(ffi::circuit_convert::circuit_convert_to_qasm(
            self.as_ref(),
            version,
            skip_dets_and_obs,
        )?)
    }

    /// Exports the circuit as a URL that opens it in Quirk (`https://algassert.com/quirk`).
    ///
    /// Unsupported annotations such as noise, detectors, and coordinates are dropped.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("H 0\nCNOT 0 1\nS 1")?;
    /// let url = circuit.to_quirk_url()?;
    /// assert_eq!(
    ///     url,
    ///     r#"https://algassert.com/quirk#circuit={"cols":[["H"],["•","X"],[1,"Z^½"]]}"#
    /// );
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn to_quirk_url(&self) -> Result<String, StimError> {
        Ok(ffi::circuit_convert::circuit_convert_to_quirk_url(
            self.as_ref(),
        )?)
    }

    /// Exports the circuit as a URL that opens it in Crumble (`https://algassert.com/crumble`).
    ///
    /// When `skip_detectors` is `true`, `DETECTOR` instructions are omitted from the URL.
    /// `mark` accepts either Python-style mappings from mark index to [`ExplainedError`] lists
    /// (such as `BTreeMap::from([(1, errors)])`, `HashMap::from([(1, errors)])`, or `(1, &errors)`)
    /// or explicit [`CrumbleMark`] slices/vectors (including `&[]` or `()` for no marks).
    ///
    /// # Examples
    ///
    /// ```
    /// use std::collections::BTreeMap;
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("H 0\nCNOT 0 1\nS 1")?;
    /// assert_eq!(
    ///     circuit.to_crumble_url(false, &[])?,
    ///     "https://algassert.com/crumble#circuit=H_0;CX_0_1;S_1_"
    /// );
    ///
    /// let noisy = Circuit::from_text(
    ///     "M(0.25) 0 1 2\nDETECTOR rec[-1] rec[-2]\nDETECTOR rec[-2] rec[-3]\nOBSERVABLE_INCLUDE(0) rec[-1]"
    /// )?;
    /// let err = noisy.shortest_graphlike_error(true, false)?;
    /// assert_eq!(
    ///     noisy.to_crumble_url(true, BTreeMap::from([(1, err)]))?,
    ///     "https://algassert.com/crumble#circuit=;TICK;MARKX(1)1;MARKX(1)2;MARKX(1)0;TICK;M(0.25)0_1_2;OI(0)rec[-1]_"
    /// );
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn to_crumble_url(
        &self,
        skip_detectors: bool,
        mark: impl IntoCrumbleMarks,
    ) -> Result<String, StimError> {
        let marks = mark.into_crumble_marks();
        let mut ffi_marks = Vec::with_capacity(marks.len());
        for entry in &marks {
            for &t in &entry.flipped_pauli_product {
                if !is_valid_pauli_qubit_target(t) {
                    return Err(StimError::InvalidArgument(
                        "CrumbleMark flipped_pauli_product target must be a Pauli qubit target."
                            .to_string(),
                    ));
                }
            }
            for &t in &entry.measured_observable {
                if !is_valid_pauli_qubit_target(t) {
                    return Err(StimError::InvalidArgument(
                        "CrumbleMark measured_observable target must be a Pauli qubit target."
                            .to_string(),
                    ));
                }
            }
            ffi_marks.push(ffi::circuit_convert::CircuitConvertCrumbleMark {
                mark_index: entry.mark_index,
                flipped_pauli_product: entry
                    .flipped_pauli_product
                    .iter()
                    .map(|t| t.raw())
                    .collect(),
                measured_observable: entry.measured_observable.iter().map(|t| t.raw()).collect(),
                stack_frames: entry
                    .stack_frames
                    .iter()
                    .map(|sf| ffi::circuit_convert::CircuitConvertCrumbleStackFrame {
                        instruction_offset: sf.instruction_offset,
                        iteration_index: sf.iteration_index,
                    })
                    .collect(),
            });
        }
        Ok(ffi::circuit_convert::circuit_convert_to_crumble_url(
            self.as_ref(),
            skip_detectors,
            &ffi_marks,
        )?)
    }

    /// Determines whether the circuit implements the given stabilizer [`Flow`].
    ///
    /// Noise in the circuit is ignored. When `unsigned` is `true`, only the Pauli terms and
    /// measurements must match; signs are allowed to differ. When `unsigned` is `false`, signs
    /// are also checked (using 256 randomized stabilizer tests, matching upstream Stim).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("M 0")?;
    /// assert!(circuit.has_flow(&"Z -> Z".parse()?, false)?);
    /// assert!(!circuit.has_flow(&"X -> X".parse()?, false)?);
    /// assert!(circuit.has_flow(&"Z -> rec[-1]".parse()?, false)?);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn has_flow(&self, flow: &Flow, unsigned: bool) -> Result<bool, StimError> {
        Ok(ffi::circuit_convert::circuit_convert_has_flow(
            self.as_ref(),
            flow.as_ref(),
            unsigned,
        )?)
    }

    /// Determines whether the circuit implements all of the given stabilizer [`Flow`]s.
    ///
    /// Faster than calling [`Circuit::has_flow`] in a loop because the circuit is processed
    /// in a single pass. Noise in the circuit is ignored.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("H 0")?;
    /// let flows: Vec<Flow> = ["X -> Z", "Y -> -Y", "Z -> X"]
    ///     .iter()
    ///     .map(|s| s.parse())
    ///     .collect::<Result<_, _>>()?;
    /// assert!(circuit.has_all_flows(&flows, false)?);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn has_all_flows(&self, flows: &[Flow], unsigned: bool) -> Result<bool, StimError> {
        let ffi_flows = flows_to_ffi(flows)?;
        Ok(ffi::circuit_convert::circuit_convert_has_all_flows(
            self.as_ref(),
            &ffi_flows,
            unsigned,
        )?)
    }

    /// Returns a list of stabilizer [`Flow`]s that generate all of the circuit's flows.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let gens = Circuit::from_text("H 0")?.flow_generators()?;
    /// assert_eq!(gens, vec!["X -> Z".parse()?, "Z -> X".parse()?]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn flow_generators(&self) -> Result<Vec<Flow>, StimError> {
        let ffi_vec = ffi::circuit_convert::circuit_convert_flow_generators(self.as_ref())?;
        flows_from_ffi(&ffi_vec)
    }

    /// Finds measurement indices that explain the input/output Pauli terms of each given [`Flow`],
    /// ignoring signs and existing measurement terms on the input flows.
    ///
    /// Returns one `Option<Vec<i32>>` per input flow: `None` if no solution exists, or
    /// `Some(indices)` with measurement indices solving the flow. Returns an error if any
    /// input flow has an empty (identity) input and empty output.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("M 2")?;
    /// let solved = circuit.solve_flow_measurements(&["Z2 -> 1".parse()?, "X2 -> X2".parse()?])?;
    /// assert_eq!(solved, vec![Some(vec![0]), None]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn solve_flow_measurements(
        &self,
        flows: &[Flow],
    ) -> Result<Vec<Option<Vec<i32>>>, StimError> {
        let ffi_flows = flows_to_ffi(flows)?;
        let raw = ffi::circuit_convert::circuit_convert_solve_flow_measurements(
            self.as_ref(),
            &ffi_flows,
        )?;
        Ok(raw
            .into_iter()
            .map(|entry| {
                if entry.has_solution {
                    Some(entry.measurements)
                } else {
                    None
                }
            })
            .collect())
    }

    /// Time-reverses the circuit while preserving its internal detecting regions and the
    /// specified external stabilizer [`Flow`]s.
    ///
    /// Returns `(inverted_circuit, inverted_flows)` where `inverted_flows` corresponds by index
    /// to `flows`. When `dont_turn_measurements_into_resets` is `true`, measurements always
    /// time-reverse into measurements rather than resets.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("M 0")?;
    /// let (inv_circuit, inv_flows) =
    ///     circuit.time_reversed_for_flows(&["Z -> rec[-1]".parse()?], false)?;
    /// assert_eq!(inv_circuit, Circuit::from_text("R 0")?);
    /// assert_eq!(inv_flows, vec!["1 -> Z".parse()?]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn time_reversed_for_flows(
        &self,
        flows: &[Flow],
        dont_turn_measurements_into_resets: bool,
    ) -> Result<(Circuit, Vec<Flow>), StimError> {
        let ffi_flows = flows_to_ffi(flows)?;
        let mut out_flows = ffi::circuit_convert::circuit_convert_flow_vec_new();
        let inv_circuit = ffi::circuit_convert::circuit_convert_time_reversed_for_flows(
            self.as_ref(),
            &ffi_flows,
            dont_turn_measurements_into_resets,
            out_flows.pin_mut(),
        )?;
        let inv_flows = flows_from_ffi(&out_flows)?;
        Ok((Circuit::from_inner(inv_circuit), inv_flows))
    }
}
