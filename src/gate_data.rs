use crate::ffi;
use crate::{Flow, StimError, Tableau};
use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;
use std::str::FromStr;

/// Details about a gate supported by Stim. Mirrors `stim.GateData`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let h = gate_data("h")?;
/// assert_eq!(h.name(), "H");
/// assert!(h.is_unitary());
/// assert_eq!(h.aliases(), vec!["H", "H_XZ"]);
/// assert!(h.tableau().is_some());
/// # Ok::<(), StimError>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct GateData {
    pub(crate) gate_type: u8,
}

impl GateData {
    pub(crate) fn from_gate_type(gate_type: u8) -> Self {
        debug_assert!(gate_type != 0, "GateData cannot hold NOT_A_GATE");
        Self { gate_type }
    }

    /// Finds gate data for the named gate (case-insensitive, aliases accepted).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let g = GateData::new("H")?;
    /// assert!(g.is_unitary());
    /// assert_eq!(GateData::new("cnot")?.name(), "CX");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn new(name: &str) -> Result<Self, StimError> {
        let gate_type = ffi::gates::gates_gate_from_name(name)?;
        Ok(Self::from_gate_type(gate_type))
    }

    /// Returns a map from canonical gate name to [`GateData`] for every gate supported by Stim.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let gates = GateData::all();
    /// assert!(gates.len() > 50);
    /// assert!(gates["MX"].produces_measurements());
    /// ```
    pub fn all() -> BTreeMap<String, Self> {
        ffi::gates::gates_all_gates()
            .into_iter()
            .map(|entry| (entry.name, Self::from_gate_type(entry.gate_type)))
            .collect()
    }

    /// Returns the canonical name of the gate.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert_eq!(gate_data("H")?.name(), "H");
    /// assert_eq!(gate_data("cnot")?.name(), "CX");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn name(&self) -> String {
        ffi::gates::gates_gate_name(self.gate_type)
            .expect("valid GateData always has a canonical name")
    }

    /// Returns all upper-cased aliases that can be used to name the gate, sorted alphabetically.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert_eq!(gate_data("H")?.aliases(), vec!["H", "H_XZ"]);
    /// assert_eq!(gate_data("cnot")?.aliases(), vec!["CNOT", "CX", "ZCX"]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn aliases(&self) -> Vec<String> {
        ffi::gates::gates_gate_aliases(self.gate_type).expect("valid GateData always has aliases")
    }

    fn flags(&self) -> ffi::gates::GatesGateFlags {
        ffi::gates::gates_gate_flags(self.gate_type).expect("valid GateData always has flags")
    }

    /// Returns whether or not the gate is a unitary gate.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert!(gate_data("H")?.is_unitary());
    /// assert!(gate_data("CX")?.is_unitary());
    /// assert!(!gate_data("M")?.is_unitary());
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn is_unitary(&self) -> bool {
        self.flags().is_unitary
    }

    /// Returns whether or not the gate can produce noise.
    ///
    /// Measurement gates are considered noisy because they accept an optional
    /// measurement-flip probability argument.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert!(gate_data("X_ERROR")?.is_noisy_gate());
    /// assert!(gate_data("M")?.is_noisy_gate());
    /// assert!(!gate_data("H")?.is_noisy_gate());
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn is_noisy_gate(&self) -> bool {
        self.flags().is_noisy_gate
    }

    /// Returns whether or not the gate resets qubits in any basis.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert!(gate_data("R")?.is_reset());
    /// assert!(gate_data("MR")?.is_reset());
    /// assert!(!gate_data("M")?.is_reset());
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn is_reset(&self) -> bool {
        self.flags().is_reset
    }

    /// Returns whether or not the gate is a single-qubit gate.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert!(gate_data("H")?.is_single_qubit_gate());
    /// assert!(!gate_data("CX")?.is_single_qubit_gate());
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn is_single_qubit_gate(&self) -> bool {
        self.flags().is_single_qubit_gate
    }

    /// Returns whether or not the gate is a two-qubit gate.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert!(gate_data("CX")?.is_two_qubit_gate());
    /// assert!(!gate_data("H")?.is_two_qubit_gate());
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn is_two_qubit_gate(&self) -> bool {
        self.flags().is_two_qubit_gate
    }

    /// Returns whether or not the gate is unchanged when its targets are swapped.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert!(gate_data("CZ")?.is_symmetric_gate());
    /// assert!(!gate_data("CX")?.is_symmetric_gate());
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn is_symmetric_gate(&self) -> bool {
        self.flags().is_symmetric_gate
    }

    /// Returns whether or not the gate produces measurement results.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert!(gate_data("M")?.produces_measurements());
    /// assert!(!gate_data("R")?.produces_measurements());
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn produces_measurements(&self) -> bool {
        self.flags().produces_measurements
    }

    /// Returns whether or not the gate can accept measurement record (`rec[-k]`) targets.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert!(gate_data("CX")?.takes_measurement_record_targets());
    /// assert!(gate_data("DETECTOR")?.takes_measurement_record_targets());
    /// assert!(!gate_data("H")?.takes_measurement_record_targets());
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn takes_measurement_record_targets(&self) -> bool {
        self.flags().takes_measurement_record_targets
    }

    /// Returns whether or not the gate expects Pauli targets (like `X0`, `Y1`).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert!(gate_data("MPP")?.takes_pauli_targets());
    /// assert!(!gate_data("MXX")?.takes_pauli_targets());
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn takes_pauli_targets(&self) -> bool {
        self.flags().takes_pauli_targets
    }

    /// Returns the half-open range of valid parenthesized argument counts accepted by the gate.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert_eq!(gate_data("H")?.num_parens_arguments_range(), 0..1);
    /// assert_eq!(gate_data("M")?.num_parens_arguments_range(), 0..2);
    /// assert_eq!(gate_data("DETECTOR")?.num_parens_arguments_range(), 0..256);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn num_parens_arguments_range(&self) -> Range<usize> {
        let r = ffi::gates::gates_gate_num_parens_arguments_range(self.gate_type)
            .expect("valid GateData always has a parens argument range");
        r.start..r.end
    }

    /// Returns the inverse of the gate, or `None` if the gate is not unitary.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert_eq!(gate_data("S")?.inverse(), Some(gate_data("S_DAG")?));
    /// assert_eq!(gate_data("M")?.inverse(), None);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn inverse(&self) -> Option<Self> {
        let id = ffi::gates::gates_gate_inverse(self.gate_type)
            .expect("valid GateData always supports inverse query");
        if id == 0 {
            None
        } else {
            Some(Self::from_gate_type(id))
        }
    }

    /// Returns the closest-thing-to-an-inverse for the gate (its exact inverse if unitary,
    /// its time-reversed flow counterpart for resets/measurements, or itself for noise/annotations).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert_eq!(gate_data("S")?.generalized_inverse(), gate_data("S_DAG")?);
    /// assert_eq!(gate_data("R")?.generalized_inverse(), gate_data("M")?);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn generalized_inverse(&self) -> Self {
        let id = ffi::gates::gates_gate_generalized_inverse(self.gate_type)
            .expect("valid GateData always has a generalized inverse");
        Self::from_gate_type(id)
    }

    /// Returns a Stim gate equivalent to conjugating this gate by Hadamard gates, or `None`
    /// if Stim does not define one.
    ///
    /// When `unsigned` is `true`, the returned gate only needs to match up to Pauli gate
    /// differences (flow signs may differ).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert_eq!(gate_data("CX")?.hadamard_conjugated(false), Some(gate_data("XCZ")?));
    /// assert_eq!(gate_data("RY")?.hadamard_conjugated(false), None);
    /// assert_eq!(gate_data("RY")?.hadamard_conjugated(true), Some(gate_data("RY")?));
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn hadamard_conjugated(&self, unsigned: bool) -> Option<Self> {
        let id = ffi::gates::gates_gate_hadamard_conjugated(self.gate_type, unsigned)
            .expect("valid GateData always supports hadamard_conjugated");
        if id == 0 {
            None
        } else {
            Some(Self::from_gate_type(id))
        }
    }

    /// Returns the gate's stabilizer [`Tableau`], or `None` if the gate does not have a
    /// fixed 1-qubit or 2-qubit tableau.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert!(gate_data("M")?.tableau().is_none());
    /// assert_eq!(gate_data("H")?.tableau().unwrap().len(), 1);
    /// assert_eq!(gate_data("ISWAP")?.tableau().unwrap().len(), 2);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn tableau(&self) -> Option<Tableau> {
        let ptr = ffi::gates::gates_gate_tableau(self.gate_type)
            .expect("valid GateData always supports tableau query");
        if ptr.is_null() {
            None
        } else {
            Some(Tableau::from_inner(ptr))
        }
    }

    /// Returns the gate's unitary matrix as a row-major 2D `Vec` of `(real, imag)` `f32` pairs,
    /// or `None` if the gate does not have a fixed 1-qubit or 2-qubit unitary matrix.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert!(gate_data("M")?.unitary_matrix().is_none());
    /// let x = gate_data("X")?.unitary_matrix().unwrap();
    /// assert_eq!(x, vec![
    ///     vec![(0.0, 0.0), (1.0, 0.0)],
    ///     vec![(1.0, 0.0), (0.0, 0.0)],
    /// ]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn unitary_matrix(&self) -> Option<Vec<Vec<(f32, f32)>>> {
        let mat = ffi::gates::gates_gate_unitary_matrix(self.gate_type)
            .expect("valid GateData always supports unitary_matrix query");
        if !mat.has_matrix {
            return None;
        }
        let dim = mat.dim;
        let mut rows = Vec::with_capacity(dim);
        for r in 0..dim {
            let mut row = Vec::with_capacity(dim);
            for c in 0..dim {
                let v = mat.entries[r * dim + c];
                row.push((v.re, v.im));
            }
            rows.push(row);
        }
        Some(rows)
    }

    /// Returns stabilizer flow generators for the gate, or `None` if the gate has no flows.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let flows = gate_data("H")?.flows().unwrap();
    /// assert_eq!(flows, vec!["X -> Z".parse()?, "Z -> X".parse()?]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn flows(&self) -> Option<Vec<Flow>> {
        let mut handle = ffi::gates::gates_gate_flows_create(self.gate_type)
            .expect("valid GateData always supports flows query");
        let n = ffi::gates::gates_flow_vec_len(&handle);
        if n == 0 {
            return None;
        }
        let mut out = Vec::with_capacity(n);
        for idx in 0..n {
            let flow = ffi::gates::gates_flow_vec_take(handle.pin_mut(), idx)
                .expect("flow index is within bounds");
            out.push(Flow::from_inner(flow));
        }
        Some(out)
    }
}

/// Returns [`GateData`] for the given named gate (case-insensitive, aliases accepted).
///
/// To retrieve a map of all gates (like Python's `stim.gate_data()` with no argument),
/// call [`all_gate_data`] or [`GateData::all`].
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// assert_eq!(gate_data("cnot")?.aliases(), vec!["CNOT", "CX", "ZCX"]);
/// assert!(gate_data("cnot")?.is_two_qubit_gate());
/// # Ok::<(), StimError>(())
/// ```
pub fn gate_data(name: &str) -> Result<GateData, StimError> {
    GateData::new(name)
}

/// Returns a map from canonical gate name to [`GateData`] for every gate supported by Stim.
///
/// Mirrors Python's `stim.gate_data()` (called with no arguments).
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let gate_dict = all_gate_data();
/// assert!(gate_dict.len() > 50);
/// assert!(gate_dict["MX"].produces_measurements());
/// ```
pub fn all_gate_data() -> BTreeMap<String, GateData> {
    GateData::all()
}

impl FromStr for GateData {
    type Err = StimError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl fmt::Debug for GateData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "GateData({:?})", self.name())
    }
}

impl fmt::Display for GateData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let flags = self.flags();
        let range = self.num_parens_arguments_range();
        writeln!(f, "GateData {{")?;
        writeln!(f, "    .name = {:?}", self.name())?;
        writeln!(f, "    .aliases = {:?}", self.aliases())?;
        writeln!(f, "    .is_noisy_gate = {}", flags.is_noisy_gate)?;
        writeln!(f, "    .is_reset = {}", flags.is_reset)?;
        writeln!(
            f,
            "    .is_single_qubit_gate = {}",
            flags.is_single_qubit_gate
        )?;
        writeln!(f, "    .is_two_qubit_gate = {}", flags.is_two_qubit_gate)?;
        writeln!(f, "    .is_unitary = {}", flags.is_unitary)?;
        writeln!(
            f,
            "    .num_parens_arguments_range = {}..{}",
            range.start, range.end
        )?;
        writeln!(
            f,
            "    .produces_measurements = {}",
            flags.produces_measurements
        )?;
        writeln!(
            f,
            "    .takes_measurement_record_targets = {}",
            flags.takes_measurement_record_targets
        )?;
        writeln!(
            f,
            "    .takes_pauli_targets = {}",
            flags.takes_pauli_targets
        )?;
        if let Some(tableau) = self.tableau() {
            let indented = tableau.to_string().replace('\n', "\n    ");
            writeln!(f, "    .tableau = {indented}")?;
        }
        if let Some(matrix) = self.unitary_matrix() {
            writeln!(f, "    .unitary_matrix = {matrix:?}")?;
        }
        write!(f, "}}")
    }
}
