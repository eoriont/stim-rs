use crate::ffi;
use crate::ffi::tableau_sim as sim_ffi;
use crate::gate_target::VALUE_MASK;
use crate::util::{bool_vec_from_u8, parse_endian};
use crate::{
    Circuit, CircuitInstruction, CircuitItem, CircuitRepeatBlock, PauliString, StimError, Tableau,
};
use cxx::UniquePtr;
use std::collections::HashSet;
use std::fmt;
use std::pin::Pin;

fn check_qubit(target: usize) -> Result<u32, StimError> {
    if target > VALUE_MASK as usize {
        return Err(StimError::InvalidArgument(format!(
            "qubit index {target} exceeds the maximum of {VALUE_MASK}"
        )));
    }
    Ok(target as u32)
}

fn check_qubits(targets: &[usize]) -> Result<Vec<u32>, StimError> {
    let mut out = Vec::with_capacity(targets.len());
    for &q in targets {
        out.push(check_qubit(q)?);
    }
    Ok(out)
}

fn check_two_qubit_targets(targets: &[usize]) -> Result<Vec<u32>, StimError> {
    if targets.len() % 2 != 0 {
        return Err(StimError::InvalidArgument(
            "Two qubit operation requires an even number of targets.".into(),
        ));
    }
    let out = check_qubits(targets)?;
    for pair in out.chunks_exact(2) {
        let (q0, q1) = (pair[0], pair[1]);
        if q0 == q1 {
            return Err(StimError::InvalidArgument(format!(
                "Two qubit operation can't target the same target ({q0}) twice."
            )));
        }
    }
    Ok(out)
}

fn check_probability(p: f64, name: &str) -> Result<(), StimError> {
    if !(0.0..=1.0).contains(&p) {
        return Err(StimError::InvalidArgument(format!(
            "Need 0 <= {name} <= 1, got {p}"
        )));
    }
    Ok(())
}

/// An operation that can be applied to a [`TableauSimulator`] via
/// [`TableauSimulator::do_operation`].
pub trait TableauSimOperation {
    /// Applies this operation to the simulator.
    fn apply_to_tableau_simulator(self, sim: &mut TableauSimulator) -> Result<(), StimError>;
}

impl TableauSimOperation for &Circuit {
    fn apply_to_tableau_simulator(self, sim: &mut TableauSimulator) -> Result<(), StimError> {
        sim.do_circuit(self)
    }
}

impl TableauSimOperation for Circuit {
    fn apply_to_tableau_simulator(self, sim: &mut TableauSimulator) -> Result<(), StimError> {
        sim.do_circuit(&self)
    }
}

impl TableauSimOperation for &PauliString {
    fn apply_to_tableau_simulator(self, sim: &mut TableauSimulator) -> Result<(), StimError> {
        sim.do_pauli_string(self)
    }
}

impl TableauSimOperation for PauliString {
    fn apply_to_tableau_simulator(self, sim: &mut TableauSimulator) -> Result<(), StimError> {
        sim.do_pauli_string(&self)
    }
}

impl TableauSimOperation for &CircuitInstruction {
    fn apply_to_tableau_simulator(self, sim: &mut TableauSimulator) -> Result<(), StimError> {
        sim.do_instruction(self)
    }
}

impl TableauSimOperation for CircuitInstruction {
    fn apply_to_tableau_simulator(self, sim: &mut TableauSimulator) -> Result<(), StimError> {
        sim.do_instruction(&self)
    }
}

impl TableauSimOperation for &CircuitRepeatBlock {
    fn apply_to_tableau_simulator(self, sim: &mut TableauSimulator) -> Result<(), StimError> {
        sim.do_repeat_block(self)
    }
}

impl TableauSimOperation for CircuitRepeatBlock {
    fn apply_to_tableau_simulator(self, sim: &mut TableauSimulator) -> Result<(), StimError> {
        sim.do_repeat_block(&self)
    }
}

impl TableauSimOperation for &CircuitItem {
    fn apply_to_tableau_simulator(self, sim: &mut TableauSimulator) -> Result<(), StimError> {
        match self {
            CircuitItem::Instruction(inst) => sim.do_instruction(inst),
            CircuitItem::RepeatBlock(block) => sim.do_repeat_block(block),
        }
    }
}

impl TableauSimOperation for CircuitItem {
    fn apply_to_tableau_simulator(self, sim: &mut TableauSimulator) -> Result<(), StimError> {
        (&self).apply_to_tableau_simulator(sim)
    }
}

/// A stabilizer circuit simulator that tracks an inverse stabilizer tableau.
/// Mirrors `stim.TableauSimulator`.
///
/// Supports interactive usage, where gates, noise channels, postselections, and measurements
/// are applied on demand.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let mut sim = TableauSimulator::new(Some(0));
/// sim.h(&[0]).unwrap();
/// sim.cnot(&[0, 1]).unwrap();
/// assert_eq!(sim.measure(0).unwrap(), sim.measure(1).unwrap());
/// ```
pub struct TableauSimulator {
    pub(crate) inner: UniquePtr<sim_ffi::TableauSimulatorHandle>,
}

impl TableauSimulator {
    #[allow(dead_code)]
    pub(crate) fn from_inner(inner: UniquePtr<sim_ffi::TableauSimulatorHandle>) -> Self {
        assert!(
            !inner.is_null(),
            "TableauSimulator handle unexpectedly null (internal bug)"
        );
        Self { inner }
    }

    #[allow(dead_code)]
    pub(crate) fn as_ref(&self) -> &sim_ffi::TableauSimulatorHandle {
        &self.inner
    }

    fn as_pin_mut(&mut self) -> Pin<&mut sim_ffi::TableauSimulatorHandle> {
        self.inner.pin_mut()
    }

    fn apply_single_qubit_gate(&mut self, gate: &str, targets: &[usize]) -> Result<(), StimError> {
        let qs = check_qubits(targets)?;
        sim_ffi::tableau_sim_do_gate(self.as_pin_mut(), gate, &qs, &[])?;
        Ok(())
    }

    fn apply_two_qubit_gate(&mut self, gate: &str, targets: &[usize]) -> Result<(), StimError> {
        let qs = check_two_qubit_targets(targets)?;
        sim_ffi::tableau_sim_do_gate(self.as_pin_mut(), gate, &qs, &[])?;
        Ok(())
    }

    /// Initializes a `TableauSimulator` in the all-`|0>` state.
    ///
    /// Pass `seed = Some(s)` for deterministic simulation matching Python's
    /// `stim.TableauSimulator(seed=s)` (for the same SIMD width and Stim version), or `None` to
    /// seed from system entropy.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut s1 = TableauSimulator::new(Some(0));
    /// let mut s2 = TableauSimulator::new(Some(0));
    /// s1.h(&[0]).unwrap();
    /// s2.h(&[0]).unwrap();
    /// assert_eq!(s1.measure(0).unwrap(), s2.measure(0).unwrap());
    /// ```
    pub fn new(seed: Option<u64>) -> Self {
        let (seed_value, use_seed) = match seed {
            Some(s) => (s, true),
            None => (0, false),
        };
        let inner = sim_ffi::tableau_sim_new(seed_value, use_seed)
            .expect("failed to initialize TableauSimulator RNG");
        Self::from_inner(inner)
    }

    /// Returns a copy of this simulator with the same internal state and measurement record.
    ///
    /// If `copy_rng` is `true`, the PRNG state is copied as well so both simulators produce the
    /// same random outcomes. Otherwise, the new simulator's PRNG is seeded from `seed` (or from
    /// system entropy when `seed` is `None`). Setting both `copy_rng = true` and `seed = Some(_)`
    /// returns [`StimError::InvalidArgument`].
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut s1 = TableauSimulator::new(Some(42));
    /// let mut s2 = s1.copy(true, None).unwrap();
    /// s1.h(&[0]).unwrap();
    /// s2.h(&[0]).unwrap();
    /// assert_eq!(s1.measure(0).unwrap(), s2.measure(0).unwrap());
    /// ```
    pub fn copy(&self, copy_rng: bool, seed: Option<u64>) -> Result<Self, StimError> {
        if copy_rng && seed.is_some() {
            return Err(StimError::InvalidArgument(
                "seed and copy_rng are incompatible".into(),
            ));
        }
        let (seed_value, use_seed) = match seed {
            Some(s) => (s, true),
            None => (0, false),
        };
        Ok(Self::from_inner(sim_ffi::tableau_sim_copy(
            self.as_ref(),
            copy_rng,
            seed_value,
            use_seed,
        )?))
    }

    /// Returns the number of qubits currently tracked by the simulator.
    ///
    /// Untracked qubits are implicitly in the `|0>` state, and the tracked size expands
    /// automatically when higher-index qubits are operated on.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// assert_eq!(sim.num_qubits(), 0);
    /// sim.h(&[2]).unwrap();
    /// assert_eq!(sim.num_qubits(), 3);
    /// ```
    pub fn num_qubits(&self) -> usize {
        sim_ffi::tableau_sim_num_qubits(self.as_ref())
    }

    /// Resizes the simulator's internal state to track exactly `0..new_num_qubits`.
    ///
    /// Shrinking collapses and discards qubits with index `>= new_num_qubits` (effectively
    /// resetting them to `|0>`).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// sim.x(&[0, 1, 2, 3]).unwrap();
    /// sim.set_num_qubits(2).unwrap();
    /// assert_eq!(sim.measure_many(&[0, 1, 2, 3]).unwrap(), vec![true, true, false, false]);
    /// ```
    pub fn set_num_qubits(&mut self, new_num_qubits: usize) -> Result<(), StimError> {
        let n = check_qubit(new_num_qubits)?;
        sim_ffi::tableau_sim_set_num_qubits(self.as_pin_mut(), n)?;
        Ok(())
    }

    /// Returns a copy of the simulator's internal state as an inverse [`Tableau`].
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// assert_eq!(sim.current_inverse_tableau(), Tableau::new(0).unwrap());
    /// sim.h(&[0]).unwrap();
    /// sim.h(&[0]).unwrap();
    /// assert_eq!(sim.current_inverse_tableau(), Tableau::new(1).unwrap());
    /// ```
    pub fn current_inverse_tableau(&self) -> Tableau {
        Tableau::from_inner(sim_ffi::tableau_sim_current_inverse_tableau(self.as_ref()))
    }

    /// Overwrites the simulator's internal state with the given inverse [`Tableau`].
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// let t = Tableau::new(3).unwrap();
    /// sim.set_inverse_tableau(&t);
    /// assert_eq!(sim.current_inverse_tableau(), t);
    /// ```
    pub fn set_inverse_tableau(&mut self, new_inverse_tableau: &Tableau) {
        sim_ffi::tableau_sim_set_inverse_tableau(self.as_pin_mut(), new_inverse_tableau.as_ref());
    }

    /// Returns a copy of the record of all measurements performed by the simulator so far.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// assert_eq!(sim.current_measurement_record(), Vec::<bool>::new());
    /// sim.measure(0).unwrap();
    /// sim.x(&[0]).unwrap();
    /// sim.measure(0).unwrap();
    /// assert_eq!(sim.current_measurement_record(), vec![false, true]);
    /// ```
    pub fn current_measurement_record(&self) -> Vec<bool> {
        bool_vec_from_u8(sim_ffi::tableau_sim_current_measurement_record(
            self.as_ref(),
        ))
    }

    /// Returns a standardized list of the simulator's current stabilizer generators.
    ///
    /// Two simulators have equal canonical stabilizers if and only if they represent the same
    /// stabilizer state on the same number of tracked qubits.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// sim.h(&[0]).unwrap();
    /// sim.cnot(&[0, 1]).unwrap();
    /// sim.x(&[2]).unwrap();
    /// let stabs = sim.canonical_stabilizers().unwrap();
    /// assert_eq!(
    ///     stabs,
    ///     vec![
    ///         "+XX_".parse::<PauliString>().unwrap(),
    ///         "+ZZ_".parse::<PauliString>().unwrap(),
    ///         "-__Z".parse::<PauliString>().unwrap(),
    ///     ]
    /// );
    /// ```
    pub fn canonical_stabilizers(&self) -> Result<Vec<PauliString>, StimError> {
        let mut list = sim_ffi::tableau_sim_canonical_stabilizers(self.as_ref())?;
        let n = sim_ffi::tableau_sim_pauli_list_len(&list);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let handle = sim_ffi::tableau_sim_pauli_list_take(list.pin_mut(), i)?;
            out.push(PauliString::from_inner(handle));
        }
        Ok(out)
    }

    /// Returns a wavefunction for the simulator's current state as `(re, im)` `f32` pairs.
    ///
    /// `endian` must be `"little"` or `"big"`. Takes `O(n * 2^n)` time and `O(2^n)` space.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// sim.x(&[2]).unwrap();
    /// let sv_little = sim.state_vector("little").unwrap();
    /// assert_eq!(sv_little[4], (1.0, 0.0));
    /// let sv_big = sim.state_vector("big").unwrap();
    /// assert_eq!(sv_big[1], (1.0, 0.0));
    /// ```
    pub fn state_vector(&self, endian: impl AsRef<str>) -> Result<Vec<(f32, f32)>, StimError> {
        let little_endian = parse_endian(endian.as_ref())?;
        let raw = sim_ffi::tableau_sim_state_vector(self.as_ref(), little_endian)?;
        Ok(raw.into_iter().map(|c| (c.re, c.im)).collect())
    }

    /// Sets the simulator's state to the stabilizer state specified by complex amplitudes.
    ///
    /// `endian` must be `"little"` or `"big"` (or [`crate::Endian`]). Returns an error if the
    /// amplitudes do not describe a valid stabilizer state.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// let a = std::f32::consts::FRAC_1_SQRT_2;
    /// sim.set_state_from_state_vector(&[(a, 0.0), (0.0, a)], "little").unwrap();
    /// assert_eq!(sim.peek_bloch(0), "+Y".parse::<PauliString>().unwrap());
    /// ```
    pub fn set_state_from_state_vector(
        &mut self,
        state_vector: &[(f32, f32)],
        endian: impl AsRef<str>,
    ) -> Result<(), StimError> {
        let little_endian = parse_endian(endian.as_ref())?;
        let raw: Vec<sim_ffi::TableauSimComplexF32> = state_vector
            .iter()
            .map(|&(re, im)| sim_ffi::TableauSimComplexF32 { re, im })
            .collect();
        sim_ffi::tableau_sim_set_state_from_state_vector(self.as_pin_mut(), &raw, little_endian)?;
        Ok(())
    }

    /// Sets the simulator's state to a state satisfying the given stabilizer generators.
    ///
    /// Overwrites the previous quantum state and sets `num_qubits` to the length of the longest
    /// given stabilizer.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// let stabs = vec![
    ///     "XX".parse::<PauliString>().unwrap(),
    ///     "ZZ".parse::<PauliString>().unwrap(),
    /// ];
    /// sim.set_state_from_stabilizers(&stabs, false, false).unwrap();
    /// assert_eq!(
    ///     sim.peek_observable_expectation(&"YY".parse::<PauliString>().unwrap()).unwrap(),
    ///     -1
    /// );
    /// ```
    pub fn set_state_from_stabilizers(
        &mut self,
        stabilizers: &[PauliString],
        allow_redundant: bool,
        allow_underconstrained: bool,
    ) -> Result<(), StimError> {
        let mut list = sim_ffi::tableau_sim_pauli_list_new();
        for p in stabilizers {
            sim_ffi::tableau_sim_pauli_list_push(list.pin_mut(), p.as_ref());
        }
        sim_ffi::tableau_sim_set_state_from_stabilizers(
            self.as_pin_mut(),
            &list,
            allow_redundant,
            allow_underconstrained,
        )?;
        Ok(())
    }

    /// Applies a [`Circuit`], [`PauliString`], [`CircuitInstruction`], [`CircuitRepeatBlock`],
    /// or [`CircuitItem`] to the simulator.
    ///
    /// Mirrors Python's `TableauSimulator.do` (renamed because `do` is a keyword in Rust).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// let circuit = Circuit::from_text("X 0\nM 0").unwrap();
    /// sim.do_operation(&circuit).unwrap();
    /// assert_eq!(sim.current_measurement_record(), vec![true]);
    ///
    /// let mut sim2 = TableauSimulator::new(None);
    /// sim2.do_operation(&"IXYZ".parse::<PauliString>().unwrap()).unwrap();
    /// assert_eq!(sim2.measure_many(&[0, 1, 2, 3]).unwrap(), vec![false, true, true, false]);
    /// ```
    pub fn do_operation<T: TableauSimOperation>(&mut self, operation: T) -> Result<(), StimError> {
        operation.apply_to_tableau_simulator(self)
    }

    /// Applies a [`Circuit`] to the simulator's state.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// let circuit = Circuit::from_text("H 0").unwrap();
    /// sim.do_circuit(&circuit).unwrap();
    /// assert_eq!(sim.peek_bloch(0), "+X".parse::<PauliString>().unwrap());
    /// ```
    pub fn do_circuit(&mut self, circuit: &Circuit) -> Result<(), StimError> {
        sim_ffi::tableau_sim_do_circuit(self.as_pin_mut(), circuit.as_ref())?;
        Ok(())
    }

    /// Applies a [`Circuit`] repeatedly (`repetitions` times) to the simulator's state.
    pub fn do_circuit_repeated(
        &mut self,
        circuit: &Circuit,
        repetitions: u64,
    ) -> Result<(), StimError> {
        sim_ffi::tableau_sim_do_circuit_repeated(self.as_pin_mut(), circuit.as_ref(), repetitions)?;
        Ok(())
    }

    /// Applies a [`CircuitRepeatBlock`] to the simulator's state.
    pub fn do_repeat_block(&mut self, block: &CircuitRepeatBlock) -> Result<(), StimError> {
        self.do_circuit_repeated(block.body(), block.repeat_count())
    }

    /// Applies the Pauli gates in a [`PauliString`] to the simulator's state.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// sim.do_pauli_string(&"IXYZ".parse::<PauliString>().unwrap()).unwrap();
    /// assert_eq!(sim.measure_many(&[0, 1, 2, 3]).unwrap(), vec![false, true, true, false]);
    /// ```
    pub fn do_pauli_string(&mut self, pauli_string: &PauliString) -> Result<(), StimError> {
        sim_ffi::tableau_sim_do_pauli_string(self.as_pin_mut(), pauli_string.as_ref())?;
        Ok(())
    }

    /// Applies a single [`CircuitInstruction`] to the simulator's state.
    pub fn do_instruction(&mut self, instruction: &CircuitInstruction) -> Result<(), StimError> {
        let raw = ffi::RawInstruction::from(instruction);
        sim_ffi::tableau_sim_do_instruction(self.as_pin_mut(), &raw)?;
        Ok(())
    }

    /// Applies a custom [`Tableau`] Clifford operation to the specified target qubits.
    ///
    /// Returns [`StimError::InvalidArgument`] if `targets.len() != tableau.len()`, if `targets`
    /// contains duplicate qubit indices, or if any qubit index is out of range.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// let id2 = Tableau::new(2).unwrap();
    /// sim.do_tableau(&id2, &[0, 1]).unwrap();
    /// assert_eq!(sim.num_qubits(), 2);
    /// ```
    pub fn do_tableau(&mut self, tableau: &Tableau, targets: &[usize]) -> Result<(), StimError> {
        if targets.len() != tableau.len() {
            return Err(StimError::InvalidArgument(
                "len(tableau) != len(targets)".into(),
            ));
        }
        let qs = check_qubits(targets)?;
        let mut seen = HashSet::with_capacity(qs.len());
        for &q in &qs {
            if !seen.insert(q) {
                return Err(StimError::InvalidArgument(format!(
                    "targets contains duplicates: {targets:?}"
                )));
            }
        }
        sim_ffi::tableau_sim_do_tableau(self.as_pin_mut(), tableau.as_ref(), &qs)?;
        Ok(())
    }

    /// Applies a Hadamard (`H` / `H_XZ`) gate to each target qubit.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// sim.h(&[0]).unwrap();
    /// assert_eq!(sim.peek_bloch(0), "+X".parse::<PauliString>().unwrap());
    /// ```
    pub fn h(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("H", targets)
    }

    /// Applies a Hadamard (`H_XZ`) gate to each target qubit. Alias for [`Self::h`].
    pub fn h_xz(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("H", targets)
    }

    /// Applies an `H_XY` gate (swapping X and Y axes) to each target qubit.
    pub fn h_xy(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("H_XY", targets)
    }

    /// Applies an `H_YZ` gate (swapping Y and Z axes) to each target qubit.
    pub fn h_yz(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("H_YZ", targets)
    }

    /// Applies a `C_XYZ` gate (`X -> Y -> Z -> X`) to each target qubit.
    pub fn c_xyz(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("C_XYZ", targets)
    }

    /// Applies a `C_ZYX` gate (`Z -> Y -> X -> Z`) to each target qubit.
    pub fn c_zyx(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("C_ZYX", targets)
    }

    /// Applies a Pauli `X` gate to each target qubit.
    pub fn x(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("X", targets)
    }

    /// Applies a Pauli `Y` gate to each target qubit.
    pub fn y(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("Y", targets)
    }

    /// Applies a Pauli `Z` gate to each target qubit.
    pub fn z(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("Z", targets)
    }

    /// Applies a phase (`S` / `SQRT_Z`) gate to each target qubit.
    pub fn s(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("S", targets)
    }

    /// Applies an inverse phase (`S_DAG` / `SQRT_Z_DAG`) gate to each target qubit.
    pub fn s_dag(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("S_DAG", targets)
    }

    /// Applies a `SQRT_X` gate to each target qubit.
    pub fn sqrt_x(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("SQRT_X", targets)
    }

    /// Applies a `SQRT_X_DAG` gate to each target qubit.
    pub fn sqrt_x_dag(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("SQRT_X_DAG", targets)
    }

    /// Applies a `SQRT_Y` gate to each target qubit.
    pub fn sqrt_y(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("SQRT_Y", targets)
    }

    /// Applies a `SQRT_Y_DAG` gate to each target qubit.
    pub fn sqrt_y_dag(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("SQRT_Y_DAG", targets)
    }

    /// Resets each target qubit to the `|0>` state.
    pub fn reset(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("R", targets)
    }

    /// Resets each target qubit to the `|+>` state.
    pub fn reset_x(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("RX", targets)
    }

    /// Resets each target qubit to the `|i>` state.
    pub fn reset_y(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("RY", targets)
    }

    /// Resets each target qubit to the `|0>` state. Alias for [`Self::reset`].
    pub fn reset_z(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_single_qubit_gate("R", targets)
    }

    /// Applies a `SWAP` gate to consecutive pairs of target qubits.
    ///
    /// Returns [`StimError::InvalidArgument`] if `targets.len()` is odd or any pair targets the
    /// same qubit twice.
    pub fn swap(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("SWAP", targets)
    }

    /// Applies an `ISWAP` gate to consecutive pairs of target qubits.
    pub fn iswap(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("ISWAP", targets)
    }

    /// Applies an `ISWAP_DAG` gate to consecutive pairs of target qubits.
    pub fn iswap_dag(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("ISWAP_DAG", targets)
    }

    /// Applies a controlled-X (`CNOT` / `CX` / `ZCX`) gate to consecutive `(control, target)`
    /// pairs of qubits.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// sim.h(&[0]).unwrap();
    /// sim.cnot(&[0, 1]).unwrap();
    /// assert_eq!(
    ///     sim.peek_observable_expectation(&"ZZ".parse::<PauliString>().unwrap()).unwrap(),
    ///     1
    /// );
    /// ```
    pub fn cnot(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("CX", targets)
    }

    /// Applies a controlled-X (`CX`) gate to consecutive pairs of target qubits. Alias for
    /// [`Self::cnot`].
    pub fn cx(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("CX", targets)
    }

    /// Applies a Z-controlled X (`ZCX`) gate to consecutive pairs of target qubits. Alias for
    /// [`Self::cnot`].
    pub fn zcx(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("CX", targets)
    }

    /// Applies a controlled-Y (`CY` / `ZCY`) gate to consecutive pairs of target qubits.
    pub fn cy(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("CY", targets)
    }

    /// Applies a Z-controlled Y (`ZCY`) gate to consecutive pairs of target qubits. Alias for
    /// [`Self::cy`].
    pub fn zcy(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("CY", targets)
    }

    /// Applies a controlled-Z (`CZ` / `ZCZ`) gate to consecutive pairs of target qubits.
    pub fn cz(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("CZ", targets)
    }

    /// Applies a Z-controlled Z (`ZCZ`) gate to consecutive pairs of target qubits. Alias for
    /// [`Self::cz`].
    pub fn zcz(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("CZ", targets)
    }

    /// Applies an X-controlled X (`XCX`) gate to consecutive pairs of target qubits.
    pub fn xcx(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("XCX", targets)
    }

    /// Applies an X-controlled Y (`XCY`) gate to consecutive pairs of target qubits.
    pub fn xcy(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("XCY", targets)
    }

    /// Applies an X-controlled Z (`XCZ`) gate to consecutive pairs of target qubits.
    pub fn xcz(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("XCZ", targets)
    }

    /// Applies a Y-controlled X (`YCX`) gate to consecutive pairs of target qubits.
    pub fn ycx(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("YCX", targets)
    }

    /// Applies a Y-controlled Y (`YCY`) gate to consecutive pairs of target qubits.
    pub fn ycy(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("YCY", targets)
    }

    /// Applies a Y-controlled Z (`YCZ`) gate to consecutive pairs of target qubits.
    pub fn ycz(&mut self, targets: &[usize]) -> Result<(), StimError> {
        self.apply_two_qubit_gate("YCZ", targets)
    }

    /// Probabilistically applies single-qubit depolarization independently to each target qubit.
    ///
    /// Returns [`StimError::InvalidArgument`] if `p` is outside `0.0..=1.0`.
    pub fn depolarize1(&mut self, targets: &[usize], p: f64) -> Result<(), StimError> {
        check_probability(p, "p")?;
        let qs = check_qubits(targets)?;
        sim_ffi::tableau_sim_do_gate(self.as_pin_mut(), "DEPOLARIZE1", &qs, &[p])?;
        Ok(())
    }

    /// Probabilistically applies two-qubit depolarization independently to each pair of target
    /// qubits.
    ///
    /// Returns [`StimError::InvalidArgument`] if `p` is outside `0.0..=1.0`, if `targets.len()`
    /// is odd, or if any pair targets the same qubit twice.
    pub fn depolarize2(&mut self, targets: &[usize], p: f64) -> Result<(), StimError> {
        check_probability(p, "p")?;
        let qs = check_two_qubit_targets(targets)?;
        sim_ffi::tableau_sim_do_gate(self.as_pin_mut(), "DEPOLARIZE2", &qs, &[p])?;
        Ok(())
    }

    /// Probabilistically applies Pauli `X` errors independently to each target qubit.
    pub fn x_error(&mut self, targets: &[usize], p: f64) -> Result<(), StimError> {
        check_probability(p, "p")?;
        let qs = check_qubits(targets)?;
        sim_ffi::tableau_sim_do_gate(self.as_pin_mut(), "X_ERROR", &qs, &[p])?;
        Ok(())
    }

    /// Probabilistically applies Pauli `Y` errors independently to each target qubit.
    pub fn y_error(&mut self, targets: &[usize], p: f64) -> Result<(), StimError> {
        check_probability(p, "p")?;
        let qs = check_qubits(targets)?;
        sim_ffi::tableau_sim_do_gate(self.as_pin_mut(), "Y_ERROR", &qs, &[p])?;
        Ok(())
    }

    /// Probabilistically applies Pauli `Z` errors independently to each target qubit.
    pub fn z_error(&mut self, targets: &[usize], p: f64) -> Result<(), StimError> {
        check_probability(p, "p")?;
        let qs = check_qubits(targets)?;
        sim_ffi::tableau_sim_do_gate(self.as_pin_mut(), "Z_ERROR", &qs, &[p])?;
        Ok(())
    }

    /// Measures a single qubit in the Z basis, recording and returning the result.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// sim.x(&[1]).unwrap();
    /// assert!(!sim.measure(0).unwrap());
    /// assert!(sim.measure(1).unwrap());
    /// ```
    pub fn measure(&mut self, target: usize) -> Result<bool, StimError> {
        let q = check_qubit(target)?;
        Ok(sim_ffi::tableau_sim_measure(self.as_pin_mut(), q)?)
    }

    /// Measures multiple qubits in the Z basis, recording and returning the results.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// sim.x(&[1]).unwrap();
    /// assert_eq!(sim.measure_many(&[0, 1]).unwrap(), vec![false, true]);
    /// ```
    pub fn measure_many(&mut self, targets: &[usize]) -> Result<Vec<bool>, StimError> {
        let qs = check_qubits(targets)?;
        Ok(bool_vec_from_u8(sim_ffi::tableau_sim_measure_many(
            self.as_pin_mut(),
            &qs,
        )?))
    }

    /// Measures a single qubit in the Z basis and returns `(result, kickback)`.
    ///
    /// If the measurement was deterministic, `kickback` is `None`. If the measurement was random,
    /// `kickback` is `Some(pauli_string)` where applying `pauli_string` flips the post-measurement
    /// state between the two possible collapse branches.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(Some(0));
    /// assert_eq!(sim.measure_kickback(0).unwrap(), (false, None));
    /// sim.h(&[0]).unwrap();
    /// let (_m, kick) = sim.measure_kickback(0).unwrap();
    /// assert_eq!(kick, Some("+X".parse::<PauliString>().unwrap()));
    /// ```
    pub fn measure_kickback(
        &mut self,
        target: usize,
    ) -> Result<(bool, Option<PauliString>), StimError> {
        let q = check_qubit(target)?;
        let mut result = false;
        let kickback = sim_ffi::tableau_sim_measure_kickback(self.as_pin_mut(), q, &mut result)?;
        let kickback = if kickback.is_null() {
            None
        } else {
            Some(PauliString::from_inner(kickback))
        };
        Ok((result, kickback))
    }

    /// Measures a Hermitian Pauli-product observable (as if by `MPP`), flipping the recorded
    /// outcome with probability `flip_probability`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// sim.h(&[0]).unwrap();
    /// sim.cnot(&[0, 1]).unwrap();
    /// assert!(!sim.measure_observable(&"XX".parse::<PauliString>().unwrap(), 0.0).unwrap());
    /// assert!(sim.measure_observable(&"YY".parse::<PauliString>().unwrap(), 0.0).unwrap());
    /// assert!(sim.measure_observable(&"-ZZ".parse::<PauliString>().unwrap(), 0.0).unwrap());
    /// ```
    pub fn measure_observable(
        &mut self,
        observable: &PauliString,
        flip_probability: f64,
    ) -> Result<bool, StimError> {
        check_probability(flip_probability, "flip_probability")?;
        Ok(sim_ffi::tableau_sim_measure_observable(
            self.as_pin_mut(),
            observable.as_ref(),
            flip_probability,
        )?)
    }

    /// Returns the expected value (`-1`, `0`, or `+1`) of a qubit's X observable without
    /// disturbing the state.
    pub fn peek_x(&self, target: usize) -> i8 {
        sim_ffi::tableau_sim_peek_x(self.as_ref(), target)
    }

    /// Returns the expected value (`-1`, `0`, or `+1`) of a qubit's Y observable without
    /// disturbing the state.
    pub fn peek_y(&self, target: usize) -> i8 {
        sim_ffi::tableau_sim_peek_y(self.as_ref(), target)
    }

    /// Returns the expected value (`-1`, `0`, or `+1`) of a qubit's Z observable without
    /// disturbing the state.
    pub fn peek_z(&self, target: usize) -> i8 {
        sim_ffi::tableau_sim_peek_z(self.as_ref(), target)
    }

    /// Returns the single-qubit stabilizer of `target` (`+X`, `-X`, `+Y`, `-Y`, `+Z`, `-Z`), or
    /// `+I` if the qubit is entangled with other qubits.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// assert_eq!(sim.peek_bloch(0), "+Z".parse::<PauliString>().unwrap());
    /// sim.h(&[0]).unwrap();
    /// assert_eq!(sim.peek_bloch(0), "+X".parse::<PauliString>().unwrap());
    /// ```
    pub fn peek_bloch(&self, target: usize) -> PauliString {
        PauliString::from_inner(sim_ffi::tableau_sim_peek_bloch(self.as_ref(), target))
    }

    /// Returns the expected value (`-1`, `0`, or `+1`) of a Hermitian Pauli-product observable
    /// without disturbing the state.
    ///
    /// Returns an error if `observable` has an imaginary sign (`+i` or `-i`).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// sim.h(&[0]).unwrap();
    /// sim.cnot(&[0, 1]).unwrap();
    /// assert_eq!(sim.peek_observable_expectation(&"XX".parse::<PauliString>().unwrap()).unwrap(), 1);
    /// assert_eq!(sim.peek_observable_expectation(&"YY".parse::<PauliString>().unwrap()).unwrap(), -1);
    /// assert_eq!(sim.peek_observable_expectation(&"ZI".parse::<PauliString>().unwrap()).unwrap(), 0);
    /// ```
    pub fn peek_observable_expectation(&self, observable: &PauliString) -> Result<i8, StimError> {
        Ok(sim_ffi::tableau_sim_peek_observable_expectation(
            self.as_ref(),
            observable.as_ref(),
        )?)
    }

    /// Postselects target qubits into the X basis (`false` = `|+>`, `true` = `|->`), returning an
    /// error if the requested postselection is impossible.
    pub fn postselect_x(
        &mut self,
        targets: &[usize],
        desired_value: bool,
    ) -> Result<(), StimError> {
        let qs = check_qubits(targets)?;
        sim_ffi::tableau_sim_postselect_x(self.as_pin_mut(), &qs, desired_value)?;
        Ok(())
    }

    /// Postselects target qubits into the Y basis (`false` = `|i>`, `true` = `|-i>`), returning an
    /// error if the requested postselection is impossible.
    pub fn postselect_y(
        &mut self,
        targets: &[usize],
        desired_value: bool,
    ) -> Result<(), StimError> {
        let qs = check_qubits(targets)?;
        sim_ffi::tableau_sim_postselect_y(self.as_pin_mut(), &qs, desired_value)?;
        Ok(())
    }

    /// Postselects target qubits into the Z basis (`false` = `|0>`, `true` = `|1>`), returning an
    /// error if the requested postselection is impossible.
    pub fn postselect_z(
        &mut self,
        targets: &[usize],
        desired_value: bool,
    ) -> Result<(), StimError> {
        let qs = check_qubits(targets)?;
        sim_ffi::tableau_sim_postselect_z(self.as_pin_mut(), &qs, desired_value)?;
        Ok(())
    }

    /// Projects the state into the `+1` (`desired_value = false`) or `-1` (`desired_value = true`)
    /// eigenstate of a Hermitian Pauli-product observable.
    ///
    /// Returns an error if `observable` has an imaginary sign or if the system is
    /// deterministically in the opposite eigenstate.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = TableauSimulator::new(None);
    /// sim.postselect_observable(&"+XX".parse::<PauliString>().unwrap(), false).unwrap();
    /// sim.postselect_observable(&"+ZZ".parse::<PauliString>().unwrap(), false).unwrap();
    /// assert_eq!(
    ///     sim.peek_observable_expectation(&"+YY".parse::<PauliString>().unwrap()).unwrap(),
    ///     -1
    /// );
    /// ```
    pub fn postselect_observable(
        &mut self,
        observable: &PauliString,
        desired_value: bool,
    ) -> Result<(), StimError> {
        sim_ffi::tableau_sim_postselect_observable(
            self.as_pin_mut(),
            observable.as_ref(),
            desired_value,
        )?;
        Ok(())
    }
}

impl Default for TableauSimulator {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Clone for TableauSimulator {
    /// Clones the simulator's state, measurement record, and PRNG state.
    ///
    /// Equivalent to `self.copy(true, None).unwrap()`.
    fn clone(&self) -> Self {
        self.copy(true, None)
            .expect("copying TableauSimulator with copy_rng=true and seed=None cannot fail")
    }
}

impl fmt::Debug for TableauSimulator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TableauSimulator")
            .field("num_qubits", &self.num_qubits())
            .field("num_measurements", &self.current_measurement_record().len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GateTarget;

    #[test]
    fn do_circuit_instruction_and_classical_control() -> Result<(), StimError> {
        let mut sim = TableauSimulator::new(None);
        assert_eq!(sim.peek_z(0), 1);

        let inst_x0 = CircuitInstruction::from(ffi::RawInstruction {
            name: "X".to_string(),
            targets: vec![GateTarget::qubit(0)?.raw()],
            args: vec![],
            tag: String::new(),
        });
        sim.do_operation(&inst_x0)?;
        assert_eq!(sim.peek_z(0), -1);

        let inst_x500 = CircuitInstruction::from(ffi::RawInstruction {
            name: "X".to_string(),
            targets: vec![GateTarget::qubit(500)?.raw()],
            args: vec![],
            tag: String::new(),
        });
        sim.do_operation(inst_x500)?;
        assert_eq!(sim.peek_z(499), 1);
        assert_eq!(sim.peek_z(500), -1);
        assert_eq!(sim.peek_z(501), 1);

        // Classical control via CircuitInstruction: CX rec[-1] 0
        let mut sim2 = TableauSimulator::new(None);
        let cx_rec = CircuitInstruction::from(ffi::RawInstruction {
            name: "CX".to_string(),
            targets: vec![GateTarget::rec(-1)?.raw(), GateTarget::qubit(0)?.raw()],
            args: vec![],
            tag: String::new(),
        });
        assert!(sim2.do_operation(&cx_rec).is_err());

        assert!(!sim2.measure(1)?);
        sim2.do_operation(&cx_rec)?;
        assert!(!sim2.measure(0)?);

        sim2.x(&[1])?;
        assert!(sim2.measure(1)?);
        sim2.do_operation(&cx_rec)?;
        assert!(sim2.measure(0)?);

        // Invalid instruction name is rejected cleanly.
        let bad_inst = CircuitInstruction::from(ffi::RawInstruction {
            name: "NOT_A_GATE".to_string(),
            targets: vec![],
            args: vec![],
            tag: String::new(),
        });
        assert!(sim2.do_operation(&bad_inst).is_err());

        Ok(())
    }
}
