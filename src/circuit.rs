use crate::circuit_instruction::{
    CircuitInsertable, CircuitInstruction, CircuitItem, CircuitRepeatBlock,
};
use crate::dem::{DemOptions, DetectorErrorModelFlat};
use crate::ffi;
use crate::util::{bool_vec_from_u8, to_u64, to_usize};
use crate::{GateTarget, StimError};
use cxx::UniquePtr;
use std::collections::BTreeMap;
use std::fmt;
use std::io::{Read, Write};
use std::ops::{Add, AddAssign, Mul, MulAssign};
use std::path::Path;

/// A mutable Stim stabilizer circuit. Mirrors `stim.Circuit`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let mut c = Circuit::new();
/// c.append("X", &[GateTarget::qubit(0)?], &[], "")?;
/// c.append("M", &[GateTarget::qubit(0)?], &[], "")?;
/// assert_eq!(c.reference_sample()?, vec![true]);
/// # Ok::<(), StimError>(())
/// ```
pub struct Circuit {
    pub(crate) inner: UniquePtr<ffi::CircuitHandle>,
}

impl Circuit {
    /// Creates an empty circuit.
    pub fn new() -> Self {
        Self::from_inner(ffi::circuit_empty())
    }

    #[allow(dead_code)]
    pub(crate) fn from_inner(inner: UniquePtr<ffi::CircuitHandle>) -> Self {
        assert!(
            !inner.is_null(),
            "Circuit handle unexpectedly null (internal bug)"
        );
        Self { inner }
    }

    /// Parses a circuit from the provided STIM program text.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("H 0\nCNOT 0 1\nM 0 1")?;
    /// assert_eq!(c.num_qubits(), 2);
    /// assert_eq!(c.num_measurements(), 2);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn from_text(src: &str) -> Result<Self, StimError> {
        let inner = ffi::circuit_from_text(src)?;
        Ok(Self { inner })
    }

    /// Reads and parses a Stim circuit from a file path.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_file("example.stim")?;
    /// println!("{c}");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, StimError> {
        let path = path.as_ref();
        let contents = std::fs::read_to_string(path).map_err(|err| {
            StimError::InvalidArgument(format!("Failed to read '{}': {err}", path.display()))
        })?;
        Self::from_text(&contents)
    }

    /// Reads and parses a Stim circuit from any [`Read`] source.
    pub fn from_reader(mut reader: impl Read) -> Result<Self, StimError> {
        let mut contents = String::new();
        reader.read_to_string(&mut contents).map_err(|err| {
            StimError::InvalidArgument(format!("Failed to read circuit stream: {err}"))
        })?;
        Self::from_text(&contents)
    }

    /// Writes the circuit in STIM format (terminated by a trailing newline) to a file path.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("H 0\nM 0")?;
    /// c.to_file("example.stim")?;
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn to_file(&self, path: impl AsRef<Path>) -> Result<(), StimError> {
        let path = path.as_ref();
        let mut text = self.to_stim_string();
        text.push('\n');
        std::fs::write(path, text).map_err(|err| {
            StimError::InvalidArgument(format!("Failed to write '{}': {err}", path.display()))
        })
    }

    /// Writes the circuit in STIM format (terminated by a trailing newline) to any [`Write`] sink.
    pub fn to_writer(&self, mut writer: impl Write) -> Result<(), StimError> {
        writeln!(writer, "{}", self.to_stim_string()).map_err(|err| {
            StimError::InvalidArgument(format!("Failed to write circuit stream: {err}"))
        })
    }

    /// Generates a common error-correcting code circuit using Stim's built-in templates.
    ///
    /// Supported `code_task` values:
    /// - `"repetition_code:memory"`
    /// - `"surface_code:rotated_memory_x"`
    /// - `"surface_code:rotated_memory_z"`
    /// - `"surface_code:unrotated_memory_x"`
    /// - `"surface_code:unrotated_memory_z"`
    /// - `"color_code:memory_xyz"`
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::generated(
    ///     "repetition_code:memory",
    ///     3,
    ///     5,
    ///     CircuitGeneratedOptions {
    ///         after_clifford_depolarization: 0.01,
    ///         ..Default::default()
    ///     },
    /// )?;
    /// assert!(c.num_detectors() > 0);
    /// assert_eq!(c.num_observables(), 1);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn generated(
        code_task: &str,
        distance: u32,
        rounds: u64,
        options: CircuitGeneratedOptions,
    ) -> Result<Self, StimError> {
        let inner = ffi::circuit_ops::circuit_ops_generated(
            code_task,
            distance,
            rounds,
            options.after_clifford_depolarization,
            options.before_round_data_depolarization,
            options.before_measure_flip_probability,
            options.after_reset_flip_probability,
        )?;
        Ok(Self::from_inner(inner))
    }

    /// Generates a surface code memory circuit using Stim's built-in templates.
    pub fn surface_code(config: SurfaceCodeConfig) -> Result<Self, StimError> {
        let inner = ffi::circuit_surface_code(
            config.rounds,
            config.distance,
            &config.task,
            config.after_clifford_depolarization,
            config.before_round_data_depolarization,
            config.before_measure_flip_probability,
            config.after_reset_flip_probability,
        )?;
        Ok(Self { inner })
    }

    /// Returns the number of top-level instructions and repeat blocks in the circuit.
    ///
    /// Instructions nested inside `REPEAT` blocks are not counted separately.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("X 0\nREPEAT 10 {\n H 0\n M 0\n}")?;
    /// assert_eq!(c.len(), 2);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn len(&self) -> usize {
        ffi::circuit_ops::circuit_ops_len(self.as_ref())
    }

    /// Returns `true` if the circuit contains no top-level operations.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns a copy of the top-level instruction or repeat block at `index`,
    /// or `None` if `index >= self.len()`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("X 0\nREPEAT 3 {\n H 1\n}")?;
    /// assert_eq!(c.get(0).unwrap().name(), "X");
    /// assert_eq!(c.get(1).unwrap().name(), "REPEAT");
    /// assert!(c.get(2).is_none());
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn get(&self, index: usize) -> Option<CircuitItem> {
        if index >= self.len() {
            return None;
        }
        let is_repeat = ffi::circuit_ops::circuit_ops_item_is_repeat(self.as_ref(), index)
            .expect("index already bounds-checked");
        if is_repeat {
            let meta = ffi::circuit_ops::circuit_ops_get_repeat_meta(self.as_ref(), index)
                .expect("checked REPEAT item");
            let body = ffi::circuit_ops::circuit_ops_get_repeat_body(self.as_ref(), index)
                .expect("checked REPEAT item");
            Some(CircuitItem::RepeatBlock(CircuitRepeatBlock::from_parts(
                meta.repeat_count,
                Circuit::from_inner(body),
                meta.tag,
            )))
        } else {
            let raw = ffi::circuit_ops::circuit_ops_get_instruction(self.as_ref(), index)
                .expect("checked non-REPEAT item");
            Some(CircuitItem::Instruction(CircuitInstruction::from(raw)))
        }
    }

    /// Returns a sub-circuit formed by Python-style slicing `self[start:stop:step]`.
    ///
    /// Negative `start`, `stop`, and `step` values follow Python slice semantics.
    /// Returns [`StimError::InvalidArgument`] if `step == Some(0)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("X 1\nY 2\nZ 3")?;
    /// assert_eq!(c.slice(None, None, Some(-1))?, Circuit::from_text("Z 3\nY 2\nX 1")?);
    /// assert_eq!(c.slice(Some(0), None, Some(2))?, Circuit::from_text("X 1\nZ 3")?);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn slice(
        &self,
        start: Option<isize>,
        stop: Option<isize>,
        step: Option<isize>,
    ) -> Result<Self, StimError> {
        let step_val = step.unwrap_or(1) as i128;
        if step_val == 0 {
            return Err(StimError::InvalidArgument(
                "slice step cannot be zero".into(),
            ));
        }
        let len = self.len() as i128;
        let (s, slice_len) = if step_val > 0 {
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
            let slice_len = if s < e { (e - s - 1) / step_val + 1 } else { 0 };
            (s, slice_len)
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
            let slice_len = if s > e {
                (s - e - 1) / (-step_val) + 1
            } else {
                0
            };
            (s, slice_len)
        };

        if slice_len == 0 {
            return Ok(Self::new());
        }
        let start_i64 = i64::try_from(s)
            .map_err(|_| StimError::Conversion("slice start exceeds i64".into()))?;
        let step_i64 = i64::try_from(step_val)
            .map_err(|_| StimError::Conversion("slice step exceeds i64".into()))?;
        let len_i64 = i64::try_from(slice_len)
            .map_err(|_| StimError::Conversion("slice length exceeds i64".into()))?;
        let inner =
            ffi::circuit_ops::circuit_ops_slice(self.as_ref(), start_i64, step_i64, len_i64)?;
        Ok(Self::from_inner(inner))
    }

    /// Returns an iterator over the top-level [`CircuitItem`]s in the circuit.
    pub fn iter(&self) -> CircuitIter<'_> {
        CircuitIter {
            circuit: self,
            front: 0,
            back: self.len(),
        }
    }

    /// Returns the number of qubits used when simulating the circuit
    /// (one more than the largest referenced qubit index, or `0` if none).
    pub fn num_qubits(&self) -> usize {
        ffi::circuit_ops::circuit_ops_num_qubits(self.as_ref())
    }

    /// Returns the number of measurement bits produced when executing the circuit.
    pub fn num_measurements(&self) -> u64 {
        ffi::circuit_count_measurements(self.as_ref())
    }

    /// Returns the number of detector bits produced when executing the circuit.
    pub fn num_detectors(&self) -> u64 {
        ffi::circuit_count_detectors(self.as_ref())
    }

    /// Returns the number of logical observables defined by the circuit
    /// (one more than the largest observable index, or `0` if none).
    pub fn num_observables(&self) -> u64 {
        ffi::circuit_count_observables(self.as_ref())
    }

    /// Returns the number of sweep bits required to configure the circuit
    /// (one more than the largest referenced sweep bit index, or `0` if none).
    pub fn num_sweep_bits(&self) -> usize {
        ffi::circuit_ops::circuit_ops_num_sweep_bits(self.as_ref())
    }

    /// Returns the number of `TICK` instructions executed when running the circuit
    /// (counting `TICK`s inside loops once per iteration).
    pub fn num_ticks(&self) -> u64 {
        ffi::circuit_ops::circuit_ops_num_ticks(self.as_ref())
    }

    /// Returns the number of qubits referenced by the circuit.
    pub fn count_qubits(&self) -> Result<usize, StimError> {
        to_usize(ffi::circuit_count_qubits(self.as_ref()))
    }

    /// Returns the number of measurement results produced by the circuit.
    pub fn count_measurements(&self) -> Result<usize, StimError> {
        to_usize(ffi::circuit_count_measurements(self.as_ref()))
    }

    /// Returns the number of detectors declared by the circuit.
    pub fn count_detectors(&self) -> Result<usize, StimError> {
        to_usize(ffi::circuit_count_detectors(self.as_ref()))
    }

    /// Returns the number of observables declared by the circuit.
    pub fn count_observables(&self) -> Result<usize, StimError> {
        to_usize(ffi::circuit_count_observables(self.as_ref()))
    }

    /// Clears all operations and repeat blocks from the circuit.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut c = Circuit::from_text("X 0\nM 0")?;
    /// c.clear();
    /// assert!(c.is_empty());
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn clear(&mut self) {
        ffi::circuit_ops::circuit_ops_clear(self.inner.pin_mut());
    }

    /// Returns an independent copy of the circuit.
    pub fn copy(&self) -> Self {
        self.clone()
    }

    /// Returns `true` if `self` and `other` have identical structure and all instruction
    /// numeric arguments are within absolute tolerance `atol`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let a = Circuit::from_text("X_ERROR(0.099) 0")?;
    /// let b = Circuit::from_text("X_ERROR(0.101) 0")?;
    /// assert!(!a.approx_equals(&b, 0.0001));
    /// assert!(a.approx_equals(&b, 0.01));
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn approx_equals(&self, other: &Self, atol: f64) -> bool {
        ffi::circuit_ops::circuit_ops_approx_equals(self.as_ref(), other.as_ref(), atol)
    }

    /// Appends a single gate operation to the circuit, validating and fusing with the
    /// previous instruction when possible.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut c = Circuit::new();
    /// c.append("H", &[GateTarget::qubit(0)?], &[], "")?;
    /// c.append("X_ERROR", &[GateTarget::qubit(0)?], &[0.125], "noise")?;
    /// assert_eq!(c.to_stim_string(), "H 0\nX_ERROR[noise](0.125) 0");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn append(
        &mut self,
        name: &str,
        targets: &[GateTarget],
        args: &[f64],
        tag: &str,
    ) -> Result<(), StimError> {
        let raw_targets: Vec<u32> = targets.iter().map(|t| t.raw()).collect();
        ffi::circuit_ops::circuit_ops_append(self.inner.pin_mut(), name, &raw_targets, args, tag)?;
        Ok(())
    }

    /// Appends a [`CircuitInstruction`] to the circuit, fusing when possible.
    pub fn append_instruction(
        &mut self,
        instruction: &CircuitInstruction,
    ) -> Result<(), StimError> {
        let raw: ffi::RawInstruction = instruction.into();
        ffi::circuit_append_raw(self.inner.pin_mut(), &raw)?;
        Ok(())
    }

    /// Appends a [`CircuitRepeatBlock`] to the circuit.
    pub fn append_repeat_block(&mut self, block: &CircuitRepeatBlock) -> Result<(), StimError> {
        ffi::circuit_ops::circuit_ops_append_repeat_block(
            self.inner.pin_mut(),
            block.repeat_count(),
            block.body().as_ref(),
            block.tag(),
        )?;
        Ok(())
    }

    /// Appends a [`CircuitItem`] (either an instruction or a repeat block) to the circuit.
    pub fn append_item(&mut self, item: &CircuitItem) -> Result<(), StimError> {
        match item {
            CircuitItem::Instruction(inst) => self.append_instruction(inst),
            CircuitItem::RepeatBlock(block) => self.append_repeat_block(block),
        }
    }

    /// Appends all operations from another circuit into `self`, fusing at the boundary if possible.
    pub fn append_circuit(&mut self, other: &Self) {
        ffi::circuit_ops::circuit_ops_iadd(self.inner.pin_mut(), other.as_ref());
    }

    /// Parses STIM program text and appends its operations into `self`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut c = Circuit::new();
    /// c.append_from_stim_program_text("H 0\nCNOT 0 1")?;
    /// assert_eq!(c.to_stim_string(), "H 0\nCX 0 1");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn append_from_stim_program_text(
        &mut self,
        stim_program_text: &str,
    ) -> Result<(), StimError> {
        ffi::circuit_ops::circuit_ops_append_from_text(self.inner.pin_mut(), stim_program_text)?;
        Ok(())
    }

    /// Inserts an instruction, repeat block, or sub-circuit at `index`, fusing at boundaries
    /// when possible.
    ///
    /// `index` must satisfy `-len <= index <= len`. Negative indices are resolved relative to
    /// the end of the circuit (`index + len`).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut c = Circuit::from_text("H 0\nS 1\nX 2")?;
    /// c.insert(1, CircuitInstruction::from_text("Y 3 4 5")?)?;
    /// assert_eq!(c, Circuit::from_text("H 0\nY 3 4 5\nS 1\nX 2")?);
    /// c.insert(-1, Circuit::from_text("S 999\nCX 0 1")?)?;
    /// assert_eq!(c, Circuit::from_text("H 0\nY 3 4 5\nS 1 999\nCX 0 1\nX 2")?);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn insert(
        &mut self,
        index: isize,
        operation: impl Into<CircuitInsertable>,
    ) -> Result<(), StimError> {
        let len = self.len() as i128;
        let resolved = if index < 0 {
            index as i128 + len
        } else {
            index as i128
        };
        if resolved < 0 || resolved > len {
            return Err(StimError::InvalidArgument(format!(
                "Index is out of range. Need -{len} <= index <= {len}, got {index}."
            )));
        }
        let idx = resolved as usize;
        match operation.into() {
            CircuitInsertable::Instruction(inst) => {
                let raw: ffi::RawInstruction = (&inst).into();
                ffi::circuit_ops::circuit_ops_insert_instruction(self.inner.pin_mut(), idx, &raw)?;
            }
            CircuitInsertable::RepeatBlock(block) => {
                ffi::circuit_ops::circuit_ops_insert_repeat_block(
                    self.inner.pin_mut(),
                    idx,
                    block.repeat_count(),
                    block.body().as_ref(),
                    block.tag(),
                )?;
            }
            CircuitInsertable::Circuit(other) => {
                ffi::circuit_ops::circuit_ops_insert_circuit(
                    self.inner.pin_mut(),
                    idx,
                    other.as_ref(),
                )?;
            }
        }
        Ok(())
    }

    /// Removes and returns the operation at `index`, defaulting to `-1` (the last operation)
    /// when `index` is `None`.
    ///
    /// Negative indices count from the end of the circuit. Returns [`StimError::InvalidArgument`]
    /// if the index is outside `[-len, len)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut c = Circuit::from_text("H 0\nS 1\nX 2")?;
    /// assert_eq!(c.pop(None)?, CircuitItem::Instruction(CircuitInstruction::from_text("X 2")?));
    /// assert_eq!(c.pop(Some(0))?, CircuitItem::Instruction(CircuitInstruction::from_text("H 0")?));
    /// assert_eq!(c, Circuit::from_text("S 1")?);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn pop(&mut self, index: Option<isize>) -> Result<CircuitItem, StimError> {
        let len = self.len() as i128;
        let raw_index = index.unwrap_or(-1) as i128;
        if raw_index < -len || raw_index >= len {
            return Err(StimError::InvalidArgument(format!(
                "Index out of range: not -{len} <= index={raw_index} < {len}."
            )));
        }
        let idx = if raw_index < 0 {
            (raw_index + len) as usize
        } else {
            raw_index as usize
        };
        let item = self.get(idx).expect("index already bounds-checked");
        ffi::circuit_ops::circuit_ops_erase(self.inner.pin_mut(), idx)?;
        Ok(item)
    }

    /// Returns a circuit repeating `self` `repetitions` times (inside a `REPEAT` block for `>= 2`).
    ///
    /// Returns an error if `self` is a single `REPEAT` block whose fused repetition count overflows `u64`.
    pub fn repeated(&self, repetitions: u64) -> Result<Self, StimError> {
        let inner = ffi::circuit_ops::circuit_ops_mul(self.as_ref(), repetitions)?;
        Ok(Self::from_inner(inner))
    }

    /// Mutates `self` in place to repeat `repetitions` times (clearing on `0`, no-op on `1`).
    ///
    /// Returns an error if `self` is a single `REPEAT` block whose fused repetition count overflows `u64`.
    pub fn repeat_in_place(&mut self, repetitions: u64) -> Result<(), StimError> {
        ffi::circuit_ops::circuit_ops_imul(self.inner.pin_mut(), repetitions)?;
        Ok(())
    }

    /// Counts the number of predictable (deterministic) measurements under noiseless execution.
    ///
    /// When `unknown_input` is `false`, qubits start in `|0>`. When `true`, inputs are treated
    /// as unknown states.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("M 0")?;
    /// assert_eq!(c.count_determined_measurements(false)?, 1);
    /// assert_eq!(c.count_determined_measurements(true)?, 0);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn count_determined_measurements(&self, unknown_input: bool) -> Result<u64, StimError> {
        Ok(ffi::circuit_ops::circuit_ops_count_determined_measurements(
            self.as_ref(),
            unknown_input,
        )?)
    }

    /// Recreates the circuit decomposed primarily into the `{H, S, CX, M, R}` gate set.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("SWAP 0 1")?;
    /// assert_eq!(c.decomposed()?, Circuit::from_text("CX 0 1 1 0 0 1")?);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn decomposed(&self) -> Result<Self, StimError> {
        let inner = ffi::circuit_ops::circuit_ops_decomposed(self.as_ref())?;
        Ok(Self::from_inner(inner))
    }

    /// Returns an equivalent circuit with all `REPEAT` blocks unrolled and `SHIFT_COORDS` inlined.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("REPEAT 2 {\n H 0\n}")?;
    /// assert_eq!(c.flattened(), Circuit::from_text("H 0 0")?);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn flattened(&self) -> Self {
        let inner = ffi::circuit_ops::circuit_ops_flattened(self.as_ref())
            .expect("flattening a valid circuit succeeds");
        Self::from_inner(inner)
    }

    /// Returns an equivalent circuit with classical feedback operations removed by rewriting
    /// `DETECTOR` and `OBSERVABLE_INCLUDE` instructions.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text(
    ///     "CX 0 1\nM 1\nCX rec[-1] 1\nCX 0 1\nM 1\nDETECTOR rec[-1] rec[-2]\nOBSERVABLE_INCLUDE(0) rec[-1]"
    /// )?;
    /// let inlined = c.with_inlined_feedback()?;
    /// assert!(!inlined.to_stim_string().contains("CX rec"));
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn with_inlined_feedback(&self) -> Result<Self, StimError> {
        let inner = ffi::circuit_ops::circuit_ops_with_inlined_feedback(self.as_ref())?;
        Ok(Self::from_inner(inner))
    }

    /// Returns a copy of the circuit with all noise processes removed.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("X_ERROR(0.25) 0\nCNOT 0 1\nM(0.125) 0")?;
    /// assert_eq!(c.without_noise(), Circuit::from_text("CX 0 1\nM 0")?);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn without_noise(&self) -> Self {
        let inner = ffi::circuit_ops::circuit_ops_without_noise(self.as_ref())
            .expect("removing noise from a valid circuit succeeds");
        Self::from_inner(inner)
    }

    /// Returns a copy of the circuit with all instruction and repeat-block tags removed.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("X[tag] 0\nM[tag2](0.125) 0")?;
    /// assert_eq!(c.without_tags(), Circuit::from_text("X 0\nM(0.125) 0")?);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn without_tags(&self) -> Self {
        let inner = ffi::circuit_ops::circuit_ops_without_tags(self.as_ref())
            .expect("removing tags from a valid circuit succeeds");
        Self::from_inner(inner)
    }

    /// Returns the coordinate metadata of detectors in the circuit.
    ///
    /// When `only` is `None`, returns coordinates for all detectors `0..self.num_detectors()`.
    /// When `only` is `Some(indices)`, returns coordinates only for the specified detector
    /// indices. Returns an error if any requested index is `>= self.num_detectors()`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("M 0\nDETECTOR rec[-1]\nDETECTOR(1, 2, 3) rec[-1]")?;
    /// let coords = c.get_detector_coordinates(None)?;
    /// assert_eq!(coords[&0], vec![]);
    /// assert_eq!(coords[&1], vec![1.0, 2.0, 3.0]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn get_detector_coordinates(
        &self,
        only: Option<&[u64]>,
    ) -> Result<BTreeMap<u64, Vec<f64>>, StimError> {
        let (slice, use_only) = match only {
            Some(ids) => (ids, true),
            None => (&[][..], false),
        };
        let entries =
            ffi::circuit_ops::circuit_ops_get_detector_coordinates(self.as_ref(), slice, use_only)?;
        Ok(entries.into_iter().map(|e| (e.index, e.coords)).collect())
    }

    /// Returns the final coordinate metadata of every qubit that had `QUBIT_COORDS` specified.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("QUBIT_COORDS(1, 2, 3) 1")?;
    /// let coords = c.get_final_qubit_coordinates();
    /// assert_eq!(coords[&1], vec![1.0, 2.0, 3.0]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn get_final_qubit_coordinates(&self) -> BTreeMap<u64, Vec<f64>> {
        let entries = ffi::circuit_ops::circuit_ops_get_final_qubit_coordinates(self.as_ref());
        entries.into_iter().map(|e| (e.index, e.coords)).collect()
    }

    /// Renders the circuit back to text using Stim's canonical formatting.
    pub fn to_stim_string(&self) -> String {
        ffi::circuit_to_string(self.as_ref())
    }

    /// Computes a deterministic noiseless measurement sample.
    pub fn reference_sample(&self) -> Result<Vec<bool>, StimError> {
        Ok(bool_vec_from_u8(ffi::circuit_reference_sample(
            self.as_ref(),
            false,
        )?))
    }

    /// Returns the packed noiseless measurement sample (little endian, 8 bits per byte).
    pub fn reference_sample_bit_packed(&self) -> Result<Vec<u8>, StimError> {
        Ok(ffi::circuit_reference_sample(self.as_ref(), true)?)
    }

    /// Returns the deterministic noiseless detector and observable parities as `(detectors, observables)`.
    ///
    /// Mirrors `stim.Circuit.reference_detector_and_observable_signs(bit_packed=False)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text(
    ///     "X 1\nM 0 1\nDETECTOR rec[-1]\nDETECTOR rec[-2]\nOBSERVABLE_INCLUDE(3) rec[-1] rec[-2]"
    /// )?;
    /// let (det, obs) = c.reference_detector_and_observable_signs()?;
    /// assert_eq!(det, vec![true, false]);
    /// assert_eq!(obs, vec![false, false, false, true]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn reference_detector_and_observable_signs(
        &self,
    ) -> Result<(Vec<bool>, Vec<bool>), StimError> {
        let raw = ffi::circuit_ops::circuit_ops_reference_signs(self.as_ref(), false)?;
        Ok((
            bool_vec_from_u8(raw.detectors),
            bool_vec_from_u8(raw.observables),
        ))
    }

    /// Returns bit-packed (little endian) deterministic noiseless detector and observable parities
    /// as `(detectors, observables)`.
    ///
    /// Mirrors `stim.Circuit.reference_detector_and_observable_signs(bit_packed=True)`.
    pub fn reference_detector_and_observable_signs_bit_packed(
        &self,
    ) -> Result<(Vec<u8>, Vec<u8>), StimError> {
        let raw = ffi::circuit_ops::circuit_ops_reference_signs(self.as_ref(), true)?;
        Ok((raw.detectors, raw.observables))
    }

    /// Returns the deterministic detector and observable signs for the circuit.
    pub fn reference_signs(&self) -> Result<ReferenceSigns, StimError> {
        let (detectors, observables) = self.reference_detector_and_observable_signs()?;
        Ok(ReferenceSigns {
            detectors,
            observables,
        })
    }

    /// Returns bit-packed detector and observable signs (little endian).
    pub fn reference_signs_bit_packed(&self) -> Result<ReferenceSignsPacked, StimError> {
        let (detectors, observables) = self.reference_detector_and_observable_signs_bit_packed()?;
        Ok(ReferenceSignsPacked {
            detectors,
            observables,
        })
    }

    /// Returns a flattened detector error model describing how errors create detection events.
    pub fn detector_error_model(
        &self,
        options: DemOptions,
    ) -> Result<DetectorErrorModelFlat, StimError> {
        Ok(ffi::circuit_detector_error_model(self.as_ref(), options.decompose_errors)?.into())
    }

    /// Samples detection events and observable flips produced by running the circuit.
    pub fn sample_detection_events(
        &self,
        shots: usize,
        seed: Option<u64>,
    ) -> Result<DetectionEventBatch, StimError> {
        let (seed_value, use_seed) = match seed {
            Some(value) => (value, true),
            None => (0, false),
        };
        let raw = ffi::circuit_sample_detection_events(
            self.as_ref(),
            to_u64(shots)?,
            seed_value,
            use_seed,
        )?;
        DetectionEventBatch::try_from(raw)
    }

    #[allow(dead_code)]
    pub(crate) fn as_ref(&self) -> &ffi::CircuitHandle {
        self.inner
            .as_ref()
            .expect("Circuit handle unexpectedly null (internal bug)")
    }
}

/// Borrowing iterator over the top-level [`CircuitItem`]s of a [`Circuit`].
pub struct CircuitIter<'a> {
    circuit: &'a Circuit,
    front: usize,
    back: usize,
}

impl Iterator for CircuitIter<'_> {
    type Item = CircuitItem;

    fn next(&mut self) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }
        let item = self.circuit.get(self.front);
        self.front += 1;
        item
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.back - self.front;
        (remaining, Some(remaining))
    }
}

impl DoubleEndedIterator for CircuitIter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }
        self.back -= 1;
        self.circuit.get(self.back)
    }
}

impl ExactSizeIterator for CircuitIter<'_> {}

/// Owning iterator over the top-level [`CircuitItem`]s of a [`Circuit`].
pub struct CircuitIntoIter {
    circuit: Circuit,
    front: usize,
    back: usize,
}

impl Iterator for CircuitIntoIter {
    type Item = CircuitItem;

    fn next(&mut self) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }
        let item = self.circuit.get(self.front);
        self.front += 1;
        item
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.back - self.front;
        (remaining, Some(remaining))
    }
}

impl DoubleEndedIterator for CircuitIntoIter {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }
        self.back -= 1;
        self.circuit.get(self.back)
    }
}

impl ExactSizeIterator for CircuitIntoIter {}

impl<'a> IntoIterator for &'a Circuit {
    type Item = CircuitItem;
    type IntoIter = CircuitIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl IntoIterator for Circuit {
    type Item = CircuitItem;
    type IntoIter = CircuitIntoIter;

    fn into_iter(self) -> Self::IntoIter {
        let back = self.len();
        CircuitIntoIter {
            circuit: self,
            front: 0,
            back,
        }
    }
}

impl Clone for Circuit {
    fn clone(&self) -> Self {
        Self {
            inner: ffi::circuit_clone(self.as_ref()),
        }
    }
}

impl fmt::Debug for Circuit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Circuit")
            .field(&self.to_stim_string())
            .finish()
    }
}

impl Add<&Circuit> for &Circuit {
    type Output = Circuit;

    fn add(self, rhs: &Circuit) -> Self::Output {
        Circuit::from_inner(ffi::circuit_ops::circuit_ops_add(
            self.as_ref(),
            rhs.as_ref(),
        ))
    }
}

impl Add<Circuit> for Circuit {
    type Output = Circuit;

    fn add(mut self, rhs: Circuit) -> Self::Output {
        self += &rhs;
        self
    }
}

impl Add<&Circuit> for Circuit {
    type Output = Circuit;

    fn add(mut self, rhs: &Circuit) -> Self::Output {
        self += rhs;
        self
    }
}

impl Add<Circuit> for &Circuit {
    type Output = Circuit;

    fn add(self, rhs: Circuit) -> Self::Output {
        self + &rhs
    }
}

impl AddAssign<&Circuit> for Circuit {
    fn add_assign(&mut self, rhs: &Circuit) {
        self.append_circuit(rhs);
    }
}

impl AddAssign<Circuit> for Circuit {
    fn add_assign(&mut self, rhs: Circuit) {
        self.append_circuit(&rhs);
    }
}

impl Mul<u64> for &Circuit {
    type Output = Circuit;

    /// Repeats the circuit `rhs` times. Panics if a fused repetition count overflows `u64` or the
    /// result would nest REPEAT blocks too deeply; use [`Circuit::repeated`] for a fallible version.
    fn mul(self, rhs: u64) -> Self::Output {
        self.repeated(rhs)
            .expect("circuit repetition count overflow")
    }
}

impl Mul<u64> for Circuit {
    type Output = Circuit;

    /// Repeats the circuit `rhs` times. Panics if a fused repetition count overflows `u64` or the
    /// result would nest REPEAT blocks too deeply; use [`Circuit::repeated`] for a fallible version.
    fn mul(self, rhs: u64) -> Self::Output {
        (&self).mul(rhs)
    }
}

impl Mul<&Circuit> for u64 {
    type Output = Circuit;

    /// Repeats `rhs` `self` times. Panics if a fused repetition count overflows `u64` or the
    /// result would nest REPEAT blocks too deeply; use [`Circuit::repeated`] for a fallible version.
    fn mul(self, rhs: &Circuit) -> Self::Output {
        rhs.repeated(self)
            .expect("circuit repetition count overflow")
    }
}

impl Mul<Circuit> for u64 {
    type Output = Circuit;

    /// Repeats `rhs` `self` times. Panics if a fused repetition count overflows `u64` or the
    /// result would nest REPEAT blocks too deeply; use [`Circuit::repeated`] for a fallible version.
    fn mul(self, rhs: Circuit) -> Self::Output {
        self * &rhs
    }
}

impl MulAssign<u64> for Circuit {
    /// Repeats the circuit in place `rhs` times. Panics if a fused repetition count overflows `u64`
    /// or the result would nest REPEAT blocks too deeply; use [`Circuit::repeat_in_place`] for a
    /// fallible version.
    fn mul_assign(&mut self, rhs: u64) {
        self.repeat_in_place(rhs)
            .expect("circuit repetition count overflow");
    }
}

/// Optional noise parameters for [`Circuit::generated`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CircuitGeneratedOptions {
    /// Probability of `DEPOLARIZE1`/`DEPOLARIZE2` added after each Clifford gate.
    pub after_clifford_depolarization: f64,
    /// Probability of `DEPOLARIZE1` applied to data qubits at the start of each round.
    pub before_round_data_depolarization: f64,
    /// Probability of `X_ERROR`/`Z_ERROR` applied before each measurement.
    pub before_measure_flip_probability: f64,
    /// Probability of `X_ERROR`/`Z_ERROR` applied after each reset.
    pub after_reset_flip_probability: f64,
}

/// Reference detector and observable parities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceSigns {
    /// Expected noiseless parities for each detector.
    pub detectors: Vec<bool>,
    /// Expected noiseless parities for each logical observable.
    pub observables: Vec<bool>,
}

/// Bit-packed reference detector and observable parities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceSignsPacked {
    /// Little-endian bit-packed expected noiseless parities for each detector.
    pub detectors: Vec<u8>,
    /// Little-endian bit-packed expected noiseless parities for each logical observable.
    pub observables: Vec<u8>,
}

/// A batch of sampled detection events from running a circuit.
#[derive(Debug)]
pub struct DetectionEventBatch {
    detector_data: Vec<u8>,
    observable_data: Vec<u8>,
    num_detectors: usize,
    num_observables: usize,
    shots: usize,
    det_row_bytes: usize,
    obs_row_bytes: usize,
}

impl TryFrom<ffi::SampledDetectionEvents> for DetectionEventBatch {
    type Error = StimError;

    fn try_from(raw: ffi::SampledDetectionEvents) -> Result<Self, Self::Error> {
        let num_detectors = to_usize(raw.num_detectors)?;
        let num_observables = to_usize(raw.num_observables)?;
        let shots = to_usize(raw.shots)?;
        let det_row_bytes = num_detectors.div_ceil(8);
        let obs_row_bytes = num_observables.div_ceil(8);
        if det_row_bytes.saturating_mul(shots) != raw.detector_data.len() {
            return Err(StimError::Conversion("detector data size mismatch".into()));
        }
        if obs_row_bytes.saturating_mul(shots) != raw.observable_data.len() {
            return Err(StimError::Conversion(
                "observable data size mismatch".into(),
            ));
        }
        Ok(Self {
            detector_data: raw.detector_data,
            observable_data: raw.observable_data,
            num_detectors,
            num_observables,
            shots,
            det_row_bytes,
            obs_row_bytes,
        })
    }
}

impl DetectionEventBatch {
    /// Returns the number of shots in this batch.
    pub fn shots(&self) -> usize {
        self.shots
    }

    fn assert_shot(&self, shot: usize) {
        assert!(
            shot < self.shots,
            "shot index {shot} out of range {}",
            self.shots
        );
    }

    fn detector_row(&self, shot: usize) -> &[u8] {
        if self.det_row_bytes == 0 {
            return &[];
        }
        let start = shot * self.det_row_bytes;
        &self.detector_data[start..start + self.det_row_bytes]
    }

    fn observable_row(&self, shot: usize) -> &[u8] {
        if self.obs_row_bytes == 0 {
            return &[];
        }
        let start = shot * self.obs_row_bytes;
        &self.observable_data[start..start + self.obs_row_bytes]
    }

    /// Collects detector indices that fired for the given shot.
    pub fn collect_defects(&self, shot: usize, out: &mut Vec<usize>) {
        self.assert_shot(shot);
        out.clear();
        for (byte_index, &byte) in self.detector_row(shot).iter().enumerate() {
            if byte == 0 {
                continue;
            }
            for bit in 0..8 {
                let detector = byte_index * 8 + bit;
                if detector >= self.num_detectors {
                    break;
                }
                if (byte >> bit) & 1 == 1 {
                    out.push(detector);
                }
            }
        }
    }

    /// Returns the observable flip mask for a shot (supports up to 64 observables).
    pub fn observable_mask_u64(&self, shot: usize) -> Result<u64, StimError> {
        self.assert_shot(shot);
        if self.num_observables > 64 {
            return Err(StimError::Conversion(
                "observable mask exceeds 64 bits; use observable_row() instead".into(),
            ));
        }
        let mut mask = 0u64;
        for (byte_index, &byte) in self.observable_row(shot).iter().enumerate() {
            if byte == 0 {
                continue;
            }
            for bit in 0..8 {
                let obs = byte_index * 8 + bit;
                if obs >= self.num_observables {
                    break;
                }
                if (byte >> bit) & 1 == 1 {
                    mask |= 1u64 << obs;
                }
            }
        }
        Ok(mask)
    }
}

/// Parameters used to generate a surface code circuit.
#[derive(Debug, Clone)]
pub struct SurfaceCodeConfig {
    /// Number of syndrome measurement rounds.
    pub rounds: u64,
    /// Code distance.
    pub distance: u32,
    /// Surface code task name (for example `"rotated_memory_x"`).
    pub task: String,
    /// Depolarizing probability after Clifford gates.
    pub after_clifford_depolarization: f64,
    /// Depolarizing probability on data qubits before each round.
    pub before_round_data_depolarization: f64,
    /// Flip probability before each measurement.
    pub before_measure_flip_probability: f64,
    /// Flip probability after each reset.
    pub after_reset_flip_probability: f64,
}

impl Default for SurfaceCodeConfig {
    fn default() -> Self {
        Self {
            rounds: 3,
            distance: 3,
            task: "rotated_memory_x".to_string(),
            after_clifford_depolarization: 0.0,
            before_round_data_depolarization: 0.0,
            before_measure_flip_probability: 0.0,
            after_reset_flip_probability: 0.0,
        }
    }
}

impl Default for Circuit {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for Circuit {
    fn eq(&self, other: &Self) -> bool {
        ffi::circuit_eq(self.as_ref(), other.as_ref())
    }
}

impl Eq for Circuit {}

impl fmt::Display for Circuit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_stim_string())
    }
}

impl std::str::FromStr for Circuit {
    type Err = StimError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::from_text(text)
    }
}
