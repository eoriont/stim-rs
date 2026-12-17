use crate::ffi;
use crate::util::{bool_vec_from_u8, to_usize};
use crate::{
    BitTable, Circuit, CircuitInstruction, CircuitItem, CircuitRepeatBlock, PauliString, StimError,
};
use cxx::UniquePtr;
use std::fmt;

/// Conversion trait for single-qubit Pauli flip values accepted by [`FlipSimulator`].
///
/// Mirrors Python's `Union[str, int]` Pauli convention: `0` / `'I'` / `'_'` for identity,
/// `1` / `'X'` for X, `2` / `'Y'` for Y, and `3` / `'Z'` for Z.
pub trait IntoPauliFlip {
    /// Converts this value into Stim's `0=I, 1=X, 2=Y, 3=Z` encoding.
    fn into_pauli_ixyz(self) -> Result<u8, StimError>;
}

impl IntoPauliFlip for u8 {
    fn into_pauli_ixyz(self) -> Result<u8, StimError> {
        if self < 4 {
            Ok(self)
        } else {
            Err(StimError::InvalidArgument(format!(
                "invalid pauli value {self}; expected 0=I, 1=X, 2=Y, or 3=Z"
            )))
        }
    }
}

impl IntoPauliFlip for char {
    fn into_pauli_ixyz(self) -> Result<u8, StimError> {
        match self {
            'I' | '_' => Ok(0),
            'X' => Ok(1),
            'Y' => Ok(2),
            'Z' => Ok(3),
            other => Err(StimError::InvalidArgument(format!(
                "invalid pauli character {other:?}; expected 'I', '_', 'X', 'Y', or 'Z'"
            ))),
        }
    }
}

impl IntoPauliFlip for &str {
    fn into_pauli_ixyz(self) -> Result<u8, StimError> {
        match self {
            "I" | "_" => Ok(0),
            "X" => Ok(1),
            "Y" => Ok(2),
            "Z" => Ok(3),
            other => Err(StimError::InvalidArgument(format!(
                "invalid pauli string {other:?}; expected \"I\", \"_\", \"X\", \"Y\", or \"Z\""
            ))),
        }
    }
}

/// An operation that can be applied to a [`FlipSimulator`] via [`FlipSimulator::do_operation`].
pub trait FlipSimOperation {
    /// Applies this operation to the simulator.
    fn apply_to_flip_simulator(self, sim: &mut FlipSimulator) -> Result<(), StimError>;
}

impl FlipSimOperation for &Circuit {
    fn apply_to_flip_simulator(self, sim: &mut FlipSimulator) -> Result<(), StimError> {
        sim.do_circuit(self)
    }
}

impl FlipSimOperation for Circuit {
    fn apply_to_flip_simulator(self, sim: &mut FlipSimulator) -> Result<(), StimError> {
        sim.do_circuit(&self)
    }
}

impl FlipSimOperation for &CircuitInstruction {
    fn apply_to_flip_simulator(self, sim: &mut FlipSimulator) -> Result<(), StimError> {
        sim.do_instruction(self)
    }
}

impl FlipSimOperation for CircuitInstruction {
    fn apply_to_flip_simulator(self, sim: &mut FlipSimulator) -> Result<(), StimError> {
        sim.do_instruction(&self)
    }
}

impl FlipSimOperation for &CircuitRepeatBlock {
    fn apply_to_flip_simulator(self, sim: &mut FlipSimulator) -> Result<(), StimError> {
        sim.do_repeat_block(self)
    }
}

impl FlipSimOperation for CircuitRepeatBlock {
    fn apply_to_flip_simulator(self, sim: &mut FlipSimulator) -> Result<(), StimError> {
        sim.do_repeat_block(&self)
    }
}

impl FlipSimOperation for &CircuitItem {
    fn apply_to_flip_simulator(self, sim: &mut FlipSimulator) -> Result<(), StimError> {
        match self {
            CircuitItem::Instruction(inst) => sim.do_instruction(inst),
            CircuitItem::RepeatBlock(block) => sim.do_repeat_block(block),
        }
    }
}

impl FlipSimOperation for CircuitItem {
    fn apply_to_flip_simulator(self, sim: &mut FlipSimulator) -> Result<(), StimError> {
        (&self).apply_to_flip_simulator(sim)
    }
}

/// Options for constructing a [`FlipSimulator`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FlipSimulatorOptions {
    /// Disables stabilizer randomization (Heisenberg uncertainty enforcement) when `true`.
    ///
    /// Defaults to `false` (stabilizer randomization enabled).
    pub disable_stabilizer_randomization: bool,
    /// Initial number of qubits tracked by the simulator (defaults to `0`).
    ///
    /// The simulator automatically expands if later operations touch higher qubit indices.
    pub num_qubits: usize,
    /// Optional deterministic seed for the simulator's PRNG.
    ///
    /// When `None`, the PRNG is seeded from system entropy.
    pub seed: Option<u64>,
}

/// Options for exporting internal bit tables from [`FlipSimulator::to_bit_tables`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FlipSimulatorExportOptions {
    /// When `false` (default), rows index qubits/measurements/detectors/observables and columns
    /// index parallel instances. When `true`, rows index instances and columns index items.
    pub transpose: bool,
    /// Export the X Pauli flip table (`num_qubits x batch_size`, or transposed).
    pub output_xs: bool,
    /// Export the Z Pauli flip table (`num_qubits x batch_size`, or transposed).
    pub output_zs: bool,
    /// Export the measurement flip table (`num_measurements x batch_size`, or transposed).
    pub output_measure_flips: bool,
    /// Export the detector flip table (`num_detectors x batch_size`, or transposed).
    pub output_detector_flips: bool,
    /// Export the observable flip table (`num_observables x batch_size`, or transposed).
    pub output_observable_flips: bool,
}

impl FlipSimulatorExportOptions {
    /// Returns options requesting all five tables in default (non-transposed) layout.
    pub fn all() -> Self {
        Self {
            transpose: false,
            output_xs: true,
            output_zs: true,
            output_measure_flips: true,
            output_detector_flips: true,
            output_observable_flips: true,
        }
    }
}

/// Tables exported by [`FlipSimulator::to_bit_tables`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlipSimulatorTables {
    /// X Pauli flip table, if requested.
    pub xs: Option<BitTable>,
    /// Z Pauli flip table, if requested.
    pub zs: Option<BitTable>,
    /// Measurement flip table, if requested.
    pub measure_flips: Option<BitTable>,
    /// Detector flip table, if requested.
    pub detector_flips: Option<BitTable>,
    /// Observable flip table, if requested.
    pub observable_flips: Option<BitTable>,
}

/// A Pauli-frame simulator that tracks flips across many parallel instances.
///
/// Mirrors `stim.FlipSimulator`. Tracking flips takes O(1) work per gate (striped across SIMD
/// words over `batch_size` parallel instances) and supports interactive circuit execution,
/// custom error injection, and inspection of Pauli, measurement, detector, and observable flips.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let mut sim = FlipSimulator::new(
///     4,
///     FlipSimulatorOptions {
///         disable_stabilizer_randomization: true,
///         ..Default::default()
///     },
/// )?;
/// let circuit = Circuit::from_text("X_ERROR(1) 0\nM 0\nDETECTOR rec[-1]")?;
/// sim.do_circuit(&circuit)?;
/// assert_eq!(sim.num_measurements(), 1);
/// assert_eq!(sim.num_detectors(), 1);
/// assert_eq!(sim.get_detector_flips(Some(0), None)?.row_bools(0), vec![true; 4]);
/// # Ok::<(), StimError>(())
/// ```
pub struct FlipSimulator {
    pub(crate) inner: UniquePtr<ffi::flip_sim::FlipSimulatorHandle>,
}

fn validate_probability(p: f64) -> Result<f32, StimError> {
    if !(0.0..=1.0).contains(&p) {
        return Err(StimError::InvalidArgument(format!(
            "invalid probability {p}; expected 0.0 <= p <= 1.0"
        )));
    }
    Ok(p as f32)
}

impl FlipSimulator {
    #[allow(dead_code)]
    pub(crate) fn from_inner(inner: UniquePtr<ffi::flip_sim::FlipSimulatorHandle>) -> Self {
        assert!(
            !inner.is_null(),
            "FlipSimulator handle unexpectedly null (internal bug)"
        );
        Self { inner }
    }

    #[allow(dead_code)]
    pub(crate) fn as_ref(&self) -> &ffi::flip_sim::FlipSimulatorHandle {
        &self.inner
    }

    /// Initializes a new `FlipSimulator` simulating `batch_size` parallel instances.
    ///
    /// Mirrors `stim.FlipSimulator.__init__`. Using a `batch_size` that is a multiple of 256
    /// avoids wasted SIMD lanes.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let sim = FlipSimulator::new(256, FlipSimulatorOptions::default())?;
    /// assert_eq!(sim.batch_size(), 256);
    /// assert_eq!(sim.num_qubits(), 0);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn new(batch_size: usize, options: FlipSimulatorOptions) -> Result<Self, StimError> {
        let num_qubits = u32::try_from(options.num_qubits).map_err(|_| {
            StimError::InvalidArgument(format!(
                "num_qubits {} exceeds maximum u32 value",
                options.num_qubits
            ))
        })?;
        let (seed, use_seed) = match options.seed {
            Some(s) => (s, true),
            None => (0, false),
        };
        let inner = ffi::flip_sim::flip_sim_new(
            batch_size,
            options.disable_stabilizer_randomization,
            num_qubits,
            seed,
            use_seed,
        )?;
        Ok(Self::from_inner(inner))
    }

    /// Returns the number of parallel instances simulated by this simulator.
    pub fn batch_size(&self) -> usize {
        ffi::flip_sim::flip_sim_batch_size(self.as_ref())
    }

    /// Returns the number of qubits currently tracked by the simulator.
    pub fn num_qubits(&self) -> usize {
        ffi::flip_sim::flip_sim_num_qubits(self.as_ref())
    }

    /// Returns the number of observables currently tracked by the simulator.
    pub fn num_observables(&self) -> usize {
        to_usize(ffi::flip_sim::flip_sim_num_observables(self.as_ref()))
            .expect("observable count exceeds platform usize")
    }

    /// Returns the number of measurements that have been simulated and stored.
    pub fn num_measurements(&self) -> usize {
        ffi::flip_sim::flip_sim_num_measurements(self.as_ref())
    }

    /// Returns the number of detectors that have been simulated and stored.
    pub fn num_detectors(&self) -> usize {
        ffi::flip_sim::flip_sim_num_detectors(self.as_ref())
    }

    /// Clears the simulator's measurement, detector, observable, and qubit flip state for reuse.
    ///
    /// Preserves allocated capacity (`num_qubits` is unchanged). If stabilizer randomization is
    /// enabled, qubit flips are re-randomized to `I`/`Z` with 50% probability.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = FlipSimulator::new(16, FlipSimulatorOptions::default())?;
    /// sim.do_circuit(&Circuit::from_text("M(0.1) 9")?)?;
    /// assert_eq!(sim.num_qubits(), 10);
    /// assert_eq!(sim.num_measurements(), 1);
    ///
    /// sim.clear();
    /// assert_eq!(sim.num_qubits(), 10);
    /// assert_eq!(sim.num_measurements(), 0);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn clear(&mut self) {
        ffi::flip_sim::flip_sim_clear(self.inner.pin_mut());
    }

    /// Returns a copy of this simulator with identical state, optionally copying or reseeding its PRNG.
    ///
    /// Mirrors `stim.FlipSimulator.copy`. Passing `copy_rng = true` together with `seed = Some(_)`
    /// returns [`StimError::InvalidArgument`].
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut s1 = FlipSimulator::new(64, FlipSimulatorOptions { seed: Some(7), ..Default::default() })?;
    /// let mut s2 = s1.copy(true, None)?;
    /// let c = Circuit::from_text("X_ERROR(0.25) 0\nM 0")?;
    /// s1.do_circuit(&c)?;
    /// s2.do_circuit(&c)?;
    /// assert_eq!(s1.get_measurement_flips(None, None)?, s2.get_measurement_flips(None, None)?);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn copy(&self, copy_rng: bool, seed: Option<u64>) -> Result<Self, StimError> {
        if copy_rng && seed.is_some() {
            return Err(StimError::InvalidArgument(
                "seed and copy_rng are incompatible".into(),
            ));
        }
        let (seed_val, use_seed) = match seed {
            Some(s) => (s, true),
            None => (0, false),
        };
        Ok(Self::from_inner(ffi::flip_sim::flip_sim_copy(
            self.as_ref(),
            copy_rng,
            seed_val,
            use_seed,
        )?))
    }

    /// Applies a [`Circuit`], [`CircuitInstruction`], [`CircuitRepeatBlock`], or [`CircuitItem`]
    /// to the simulator's state.
    ///
    /// Mirrors Python's `FlipSimulator.do` (renamed because `do` is a keyword in Rust).
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = FlipSimulator::new(
    ///     1,
    ///     FlipSimulatorOptions {
    ///         disable_stabilizer_randomization: true,
    ///         ..Default::default()
    ///     },
    /// )?;
    /// let circuit = Circuit::from_text("X_ERROR(1) 0 1 3\nREPEAT 5 {\n    H 0\n    C_XYZ 1\n}")?;
    /// sim.do_operation(&circuit)?;
    /// assert_eq!(sim.peek_pauli_flip(0)?.to_string(), "+ZZ_X");
    /// sim.do_operation(circuit.get(0).unwrap())?;
    /// assert_eq!(sim.peek_pauli_flip(0)?.to_string(), "+YY__");
    /// sim.do_operation(circuit.get(1).unwrap())?;
    /// assert_eq!(sim.peek_pauli_flip(0)?.to_string(), "+YX__");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn do_operation<T: FlipSimOperation>(&mut self, operation: T) -> Result<(), StimError> {
        operation.apply_to_flip_simulator(self)
    }

    /// Applies a [`Circuit`] to the simulator's state.
    ///
    /// Mirrors `stim.FlipSimulator.do` for circuits.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = FlipSimulator::new(
    ///     1,
    ///     FlipSimulatorOptions {
    ///         disable_stabilizer_randomization: true,
    ///         ..Default::default()
    ///     },
    /// )?;
    /// let circuit = Circuit::from_text("X_ERROR(1) 0 1 3\nREPEAT 5 {\n    H 0\n    C_XYZ 1\n}")?;
    /// sim.do_circuit(&circuit)?;
    /// assert_eq!(sim.peek_pauli_flip(0)?.to_string(), "+ZZ_X");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn do_circuit(&mut self, circuit: &Circuit) -> Result<(), StimError> {
        ffi::flip_sim::flip_sim_do_circuit(self.inner.pin_mut(), circuit.as_ref())?;
        Ok(())
    }

    /// Applies a [`Circuit`] repeatedly (`repetitions` times) to the simulator's state.
    ///
    /// Mirrors `stim.FlipSimulator.do` on a `CircuitRepeatBlock`.
    pub fn do_circuit_repeated(
        &mut self,
        circuit: &Circuit,
        repetitions: u64,
    ) -> Result<(), StimError> {
        ffi::flip_sim::flip_sim_do_circuit_repeated(
            self.inner.pin_mut(),
            circuit.as_ref(),
            repetitions,
        )?;
        Ok(())
    }

    /// Applies a [`CircuitRepeatBlock`] to the simulator's state.
    pub fn do_repeat_block(&mut self, block: &CircuitRepeatBlock) -> Result<(), StimError> {
        self.do_circuit_repeated(block.body(), block.repeat_count())
    }

    /// Applies a single [`CircuitInstruction`] to the simulator's state.
    ///
    /// Mirrors `stim.FlipSimulator.do` for a single instruction.
    pub fn do_instruction(&mut self, instruction: &CircuitInstruction) -> Result<(), StimError> {
        let raw = ffi::RawInstruction::from(instruction);
        ffi::flip_sim::flip_sim_do_instruction(self.inner.pin_mut(), &raw)?;
        Ok(())
    }

    /// Sets the Pauli flip on `qubit_index` in simulation instance `instance_index`.
    ///
    /// The simulator expands `num_qubits` automatically if `qubit_index >= self.num_qubits()`.
    /// Returns an error if `pauli` is invalid or `instance_index >= self.batch_size()`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = FlipSimulator::new(
    ///     2,
    ///     FlipSimulatorOptions {
    ///         num_qubits: 3,
    ///         disable_stabilizer_randomization: true,
    ///         ..Default::default()
    ///     },
    /// )?;
    /// sim.set_pauli_flip('X', 2, 1)?;
    /// assert_eq!(sim.peek_pauli_flip(0)?.to_string(), "+___");
    /// assert_eq!(sim.peek_pauli_flip(1)?.to_string(), "+__X");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn set_pauli_flip<P: IntoPauliFlip>(
        &mut self,
        pauli: P,
        qubit_index: usize,
        instance_index: usize,
    ) -> Result<(), StimError> {
        let pauli_code = pauli.into_pauli_ixyz()?;
        let q = u32::try_from(qubit_index).map_err(|_| {
            StimError::InvalidArgument(format!("qubit_index {qubit_index} exceeds u32 range"))
        })?;
        if q == u32::MAX {
            return Err(StimError::InvalidArgument(
                "qubit_index exceeds maximum supported qubit index".into(),
            ));
        }
        if instance_index >= self.batch_size() {
            return Err(StimError::InvalidArgument(format!(
                "instance_index {instance_index} out of range for batch_size {}",
                self.batch_size()
            )));
        }
        ffi::flip_sim::flip_sim_set_pauli_flip(
            self.inner.pin_mut(),
            pauli_code,
            q,
            instance_index,
        )?;
        Ok(())
    }

    /// Returns the current Pauli flips for a single simulation instance.
    pub fn peek_pauli_flip(&self, instance_index: usize) -> Result<PauliString, StimError> {
        if instance_index >= self.batch_size() {
            return Err(StimError::InvalidArgument(format!(
                "instance_index {instance_index} out of range for batch_size {}",
                self.batch_size()
            )));
        }
        Ok(PauliString::from_inner(
            ffi::flip_sim::flip_sim_peek_pauli_flip(self.as_ref(), instance_index)?,
        ))
    }

    /// Returns the current Pauli flips for all instances (`None`) or a single selected instance (`Some(k)`).
    ///
    /// Mirrors `stim.FlipSimulator.peek_pauli_flips`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = FlipSimulator::new(
    ///     2,
    ///     FlipSimulatorOptions {
    ///         num_qubits: 4,
    ///         disable_stabilizer_randomization: true,
    ///         ..Default::default()
    ///     },
    /// )?;
    /// sim.do_circuit(&Circuit::from_text("X_ERROR(1) 0 3\nZ_ERROR(1) 3")?)?;
    /// let flips = sim.peek_pauli_flips(None)?;
    /// assert_eq!(flips.len(), 2);
    /// assert_eq!(flips[0].to_string(), "+X__Y");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn peek_pauli_flips(
        &self,
        instance_index: Option<usize>,
    ) -> Result<Vec<PauliString>, StimError> {
        match instance_index {
            Some(idx) => Ok(vec![self.peek_pauli_flip(idx)?]),
            None => (0..self.batch_size())
                .map(|idx| self.peek_pauli_flip(idx))
                .collect(),
        }
    }

    /// Applies a Pauli error to all `(qubit, instance)` pairs where `mask.get(qubit, instance)` is `true`,
    /// each independently with probability `p`.
    ///
    /// `mask` has shape `(mask_num_qubits, batch_size)`. If `mask.rows() > self.num_qubits()`, the
    /// simulator expands automatically; fewer rows than `num_qubits` are allowed.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = FlipSimulator::new(
    ///     2,
    ///     FlipSimulatorOptions {
    ///         num_qubits: 3,
    ///         disable_stabilizer_randomization: true,
    ///         ..Default::default()
    ///     },
    /// )?;
    /// let mask = BitTable::from_rows(
    ///     &[[true, false], [false, false], [true, true]],
    ///     2,
    /// )?;
    /// sim.broadcast_pauli_errors('X', &mask, 1.0)?;
    /// assert_eq!(sim.peek_pauli_flip(0)?.to_string(), "+X_X");
    /// assert_eq!(sim.peek_pauli_flip(1)?.to_string(), "+__X");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn broadcast_pauli_errors<P: IntoPauliFlip>(
        &mut self,
        pauli: P,
        mask: &BitTable,
        p: f64,
    ) -> Result<(), StimError> {
        let pauli_code = pauli.into_pauli_ixyz()?;
        let p_f32 = validate_probability(p)?;
        if mask.cols() != self.batch_size() {
            return Err(StimError::InvalidArgument(format!(
                "mask cols ({}) must equal batch_size ({})",
                mask.cols(),
                self.batch_size()
            )));
        }
        if mask.rows() > u32::MAX as usize {
            return Err(StimError::InvalidArgument(
                "mask rows exceed maximum number of simulated qubits".into(),
            ));
        }
        ffi::flip_sim::flip_sim_broadcast_pauli_errors(
            self.inner.pin_mut(),
            pauli_code,
            mask.rows(),
            mask.cols(),
            mask.as_bytes(),
            p_f32,
        )?;
        Ok(())
    }

    /// Appends measurement flip data (`num_measurements x batch_size`) to the measurement record.
    ///
    /// Mirrors `stim.FlipSimulator.append_measurement_flips`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = FlipSimulator::new(4, FlipSimulatorOptions::default())?;
    /// let flips = BitTable::from_rows(&[[true, false, true, false]], 4)?;
    /// sim.append_measurement_flips(&flips)?;
    /// assert_eq!(sim.num_measurements(), 1);
    /// assert_eq!(sim.get_measurement_flips(Some(0), None)?.row_bools(0), vec![true, false, true, false]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn append_measurement_flips(&mut self, flips: &BitTable) -> Result<(), StimError> {
        if flips.cols() != self.batch_size() {
            return Err(StimError::InvalidArgument(format!(
                "measurement flips cols ({}) must equal batch_size ({})",
                flips.cols(),
                self.batch_size()
            )));
        }
        ffi::flip_sim::flip_sim_append_measurement_flips(
            self.inner.pin_mut(),
            flips.rows(),
            flips.as_bytes(),
        )?;
        Ok(())
    }

    /// Appends a single measurement's flips (length `batch_size`) to the measurement record.
    pub fn append_measurement_flip(&mut self, flips: &[bool]) -> Result<(), StimError> {
        let table = BitTable::from_rows(&[flips], self.batch_size())?;
        self.append_measurement_flips(&table)
    }

    fn get_flips_inner(
        &self,
        table_kind: u8,
        num_major: usize,
        major_name: &str,
        major_index: Option<usize>,
        instance_index: Option<usize>,
    ) -> Result<BitTable, StimError> {
        if let Some(m) = major_index {
            if m >= num_major {
                return Err(StimError::InvalidArgument(format!(
                    "{major_name} {m} out of range (len={num_major})"
                )));
            }
        }
        if let Some(k) = instance_index {
            if k >= self.batch_size() {
                return Err(StimError::InvalidArgument(format!(
                    "instance_index {k} out of range (batch_size={})",
                    self.batch_size()
                )));
            }
        }
        let rows = if major_index.is_some() { 1 } else { num_major };
        let cols = if instance_index.is_some() {
            1
        } else {
            self.batch_size()
        };
        let bytes = ffi::flip_sim::flip_sim_get_flips(
            self.as_ref(),
            table_kind,
            major_index.is_some(),
            major_index.unwrap_or(0),
            instance_index.is_some(),
            instance_index.unwrap_or(0),
        )?;
        BitTable::from_packed(rows, cols, bytes)
    }

    /// Retrieves measurement flips from the measurement record.
    ///
    /// Mirrors `stim.FlipSimulator.get_measurement_flips`.
    /// - `(None, None)` returns a `(num_measurements, batch_size)` table.
    /// - `(Some(r), None)` returns a `(1, batch_size)` table for measurement `r`.
    /// - `(None, Some(k))` returns a `(num_measurements, 1)` table for instance `k`.
    /// - `(Some(r), Some(k))` returns a `(1, 1)` table containing the single flip bit.
    pub fn get_measurement_flips(
        &self,
        record_index: Option<usize>,
        instance_index: Option<usize>,
    ) -> Result<BitTable, StimError> {
        self.get_flips_inner(
            0,
            self.num_measurements(),
            "record_index",
            record_index,
            instance_index,
        )
    }

    /// Retrieves detector flips from the detection event record.
    ///
    /// Mirrors `stim.FlipSimulator.get_detector_flips`.
    /// Shape follows the same selector convention as [`Self::get_measurement_flips`].
    pub fn get_detector_flips(
        &self,
        detector_index: Option<usize>,
        instance_index: Option<usize>,
    ) -> Result<BitTable, StimError> {
        self.get_flips_inner(
            1,
            self.num_detectors(),
            "detector_index",
            detector_index,
            instance_index,
        )
    }

    /// Retrieves observable flips from the observable flip record.
    ///
    /// Mirrors `stim.FlipSimulator.get_observable_flips`.
    /// Shape follows the same selector convention as [`Self::get_measurement_flips`].
    pub fn get_observable_flips(
        &self,
        observable_index: Option<usize>,
        instance_index: Option<usize>,
    ) -> Result<BitTable, StimError> {
        self.get_flips_inner(
            2,
            self.num_observables(),
            "observable_index",
            observable_index,
            instance_index,
        )
    }

    /// Exports selected internal simulator state tables as bit-packed [`BitTable`]s.
    ///
    /// Mirrors `stim.FlipSimulator.to_numpy`. Returns [`StimError::InvalidArgument`] if none of the
    /// `output_*` flags in `options` are set.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = FlipSimulator::new(9, FlipSimulatorOptions::default())?;
    /// sim.do_circuit(&Circuit::from_text("M(1) 0 1 2")?)?;
    /// let tables = sim.to_bit_tables(FlipSimulatorExportOptions {
    ///     transpose: true,
    ///     output_xs: true,
    ///     output_measure_flips: true,
    ///     ..Default::default()
    /// })?;
    /// let ms = tables.measure_flips.unwrap();
    /// assert_eq!((ms.rows(), ms.cols()), (9, 3));
    /// assert_eq!(ms.as_bytes(), &[7u8; 9]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn to_bit_tables(
        &self,
        options: FlipSimulatorExportOptions,
    ) -> Result<FlipSimulatorTables, StimError> {
        if !(options.output_xs
            || options.output_zs
            || options.output_measure_flips
            || options.output_detector_flips
            || options.output_observable_flips)
        {
            return Err(StimError::InvalidArgument(
                "No outputs requested! Specify at least one output_* flag.".into(),
            ));
        }

        let batch = self.batch_size();
        let export_one = |kind: u8, major: usize| -> Result<BitTable, StimError> {
            let (rows, cols) = if options.transpose {
                (batch, major)
            } else {
                (major, batch)
            };
            let total = rows
                .checked_mul(cols.div_ceil(8))
                .ok_or_else(|| StimError::Conversion("bit table size overflow".into()))?;
            let mut bytes = crate::util::zeroed_output(total)?;
            ffi::flip_sim::flip_sim_export_table_into(
                self.as_ref(),
                kind,
                options.transpose,
                &mut bytes,
            )?;
            BitTable::from_packed(rows, cols, bytes)
        };

        let xs = if options.output_xs {
            Some(export_one(0, self.num_qubits())?)
        } else {
            None
        };
        let zs = if options.output_zs {
            Some(export_one(1, self.num_qubits())?)
        } else {
            None
        };
        let measure_flips = if options.output_measure_flips {
            Some(export_one(2, self.num_measurements())?)
        } else {
            None
        };
        let detector_flips = if options.output_detector_flips {
            Some(export_one(3, self.num_detectors())?)
        } else {
            None
        };
        let observable_flips = if options.output_observable_flips {
            Some(export_one(4, self.num_observables())?)
        } else {
            None
        };

        Ok(FlipSimulatorTables {
            xs,
            zs,
            measure_flips,
            detector_flips,
            observable_flips,
        })
    }

    /// Uses the simulator's PRNG to generate `num_samples` independent Bernoulli(`p`) samples.
    ///
    /// Mirrors `stim.FlipSimulator.generate_bernoulli_samples(..., bit_packed=False)`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut sim = FlipSimulator::new(16, FlipSimulatorOptions { seed: Some(42), ..Default::default() })?;
    /// let zeros = sim.generate_bernoulli_samples(32, 0.0)?;
    /// assert!(zeros.iter().all(|&b| !b));
    /// let ones = sim.generate_bernoulli_samples(32, 1.0)?;
    /// assert!(ones.iter().all(|&b| b));
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn generate_bernoulli_samples(
        &mut self,
        num_samples: usize,
        p: f64,
    ) -> Result<Vec<bool>, StimError> {
        let p_f32 = validate_probability(p)?;
        let raw = ffi::flip_sim::flip_sim_generate_bernoulli_unpacked(
            self.inner.pin_mut(),
            num_samples,
            p_f32,
        )?;
        Ok(bool_vec_from_u8(raw))
    }

    /// Uses the simulator's PRNG to generate `num_samples` bit-packed Bernoulli(`p`) samples.
    ///
    /// Mirrors `stim.FlipSimulator.generate_bernoulli_samples(..., bit_packed=True)`.
    /// Returns `ceil(num_samples / 8)` bytes in little-endian bit order with trailing padding bits
    /// zeroed.
    pub fn generate_bernoulli_samples_bit_packed(
        &mut self,
        num_samples: usize,
        p: f64,
    ) -> Result<Vec<u8>, StimError> {
        let p_f32 = validate_probability(p)?;
        Ok(ffi::flip_sim::flip_sim_generate_bernoulli_bit_packed(
            self.inner.pin_mut(),
            num_samples,
            p_f32,
        )?)
    }

    /// Writes `num_samples` bit-packed Bernoulli(`p`) samples into the caller-provided buffer `out`.
    ///
    /// `out.len()` must equal `num_samples.div_ceil(8)`. Trailing padding bits in the last byte
    /// are zeroed.
    pub fn generate_bernoulli_samples_bit_packed_into(
        &mut self,
        num_samples: usize,
        p: f64,
        out: &mut [u8],
    ) -> Result<(), StimError> {
        let p_f32 = validate_probability(p)?;
        let expected_bytes = num_samples.div_ceil(8);
        if out.len() != expected_bytes {
            return Err(StimError::InvalidArgument(format!(
                "expected output buffer of length {expected_bytes}, got {}",
                out.len()
            )));
        }
        ffi::flip_sim::flip_sim_generate_bernoulli_bit_packed_into(
            self.inner.pin_mut(),
            num_samples,
            p_f32,
            out,
        )?;
        Ok(())
    }
}

impl fmt::Debug for FlipSimulator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FlipSimulator")
            .field("batch_size", &self.batch_size())
            .field("num_qubits", &self.num_qubits())
            .field("num_measurements", &self.num_measurements())
            .field("num_detectors", &self.num_detectors())
            .field("num_observables", &self.num_observables())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GateTarget;

    #[test]
    fn flip_simulator_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<FlipSimulator>();
    }

    #[test]
    fn do_instruction_valid_and_invalid() -> Result<(), StimError> {
        let mut sim = FlipSimulator::new(
            2,
            FlipSimulatorOptions {
                disable_stabilizer_randomization: true,
                ..Default::default()
            },
        )?;
        let x_err = CircuitInstruction {
            name: "X_ERROR".to_string(),
            targets: vec![GateTarget::qubit(0)?, GateTarget::qubit(2)?],
            args: vec![1.0],
            tag: String::new(),
        };
        sim.do_instruction(&x_err)?;
        let h_gate = CircuitInstruction {
            name: "H".to_string(),
            targets: vec![GateTarget::qubit(0)?],
            args: vec![],
            tag: String::new(),
        };
        sim.do_instruction(&h_gate)?;
        assert_eq!(sim.peek_pauli_flip(0)?.to_string(), "+Z_X");
        assert_eq!(sim.peek_pauli_flip(1)?.to_string(), "+Z_X");

        // Unknown gate must error.
        let bad_gate = CircuitInstruction {
            name: "NOT_A_GATE".to_string(),
            targets: vec![GateTarget::qubit(0)?],
            args: vec![],
            tag: String::new(),
        };
        assert!(sim.do_instruction(&bad_gate).is_err());

        // REPEAT is rejected as a plain instruction.
        let repeat = CircuitInstruction {
            name: "REPEAT".to_string(),
            targets: vec![],
            args: vec![],
            tag: String::new(),
        };
        assert!(sim.do_instruction(&repeat).is_err());

        // Invalid gate probability argument must error.
        let bad_prob = CircuitInstruction {
            name: "X_ERROR".to_string(),
            targets: vec![GateTarget::qubit(0)?],
            args: vec![2.5],
            tag: String::new(),
        };
        assert!(sim.do_instruction(&bad_prob).is_err());

        // Debug representation is informative.
        let dbg = format!("{sim:?}");
        assert!(dbg.contains("FlipSimulator"));
        assert!(dbg.contains("batch_size: 2"));
        Ok(())
    }
}
