use crate::{ffi, Circuit, GateTarget, PauliString, StimError};
use std::fmt;
use std::str::FromStr;

/// A single (non-`REPEAT`) circuit instruction. Mirrors `stim.CircuitInstruction`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let inst = CircuitInstruction::new(
///     "X_ERROR",
///     &[GateTarget::qubit(5)?],
///     &[0.125],
///     "",
/// )?;
/// assert_eq!(inst.name(), "X_ERROR");
/// assert_eq!(inst.to_string(), "X_ERROR(0.125) 5");
/// # Ok::<(), StimError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct CircuitInstruction {
    pub(crate) name: String,
    pub(crate) targets: Vec<GateTarget>,
    pub(crate) args: Vec<f64>,
    pub(crate) tag: String,
}

impl CircuitInstruction {
    /// Creates and validates a `CircuitInstruction` from its gate name, targets, parens arguments, and tag.
    ///
    /// Gate aliases (such as `"CNOT"`) are normalized to their canonical Stim name (such as `"CX"`).
    /// Returns an error if the gate name is unknown, is `"REPEAT"`, or fails Stim validation.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let inst = CircuitInstruction::new(
    ///     "DEPOLARIZE1",
    ///     &[GateTarget::qubit(5)?],
    ///     &[0.25],
    ///     "100ns",
    /// )?;
    /// assert_eq!(inst.to_string(), "DEPOLARIZE1[100ns](0.25) 5");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn new(
        name: &str,
        targets: &[GateTarget],
        gate_args: &[f64],
        tag: &str,
    ) -> Result<Self, StimError> {
        let raw_targets: Vec<u32> = targets.iter().map(|t| t.raw()).collect();
        let raw =
            ffi::circuit_ops::circuit_ops_instruction_new(name, &raw_targets, gate_args, tag)?;
        Ok(Self::from(raw))
    }

    /// Parses a single non-`REPEAT` circuit instruction from STIM text.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let inst = CircuitInstruction::from_text("CX rec[-1] 5 # comment")?;
    /// assert_eq!(inst.name(), "CX");
    /// assert_eq!(inst.targets_copy(), vec![GateTarget::rec(-1)?, GateTarget::qubit(5)?]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn from_text(text: &str) -> Result<Self, StimError> {
        let raw = ffi::circuit_ops::circuit_ops_instruction_from_str(text)?;
        Ok(Self::from(raw))
    }

    /// Returns the canonical name of the instruction (for example `"H"`, `"X_ERROR"`, or `"DETECTOR"`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the custom tag attached to the instruction, or `""` if none was set.
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Returns a slice of the instruction's targets.
    pub fn targets(&self) -> &[GateTarget] {
        &self.targets
    }

    /// Returns a copy of the instruction's targets.
    pub fn targets_copy(&self) -> Vec<GateTarget> {
        self.targets.clone()
    }

    /// Returns a slice of the numeric arguments parameterizing the instruction.
    pub fn gate_args(&self) -> &[f64] {
        &self.args
    }

    /// Returns a copy of the numeric arguments parameterizing the instruction.
    pub fn gate_args_copy(&self) -> Vec<f64> {
        self.args.clone()
    }

    /// Returns the number of measurement bits produced when executing this instruction.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let m = CircuitInstruction::from_text("M 0 1 2")?;
    /// assert_eq!(m.num_measurements(), 3);
    /// let mpp = CircuitInstruction::from_text("MPP X0*X1 X0*Z1*Y2")?;
    /// assert_eq!(mpp.num_measurements(), 2);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn num_measurements(&self) -> u64 {
        let raw: ffi::RawInstruction = self.into();
        ffi::circuit_ops::circuit_ops_instruction_num_measurements(&raw)
            .expect("validated CircuitInstruction always has a measurement count")
    }

    /// Splits the instruction's targets into groups according to the gate type.
    ///
    /// Single-qubit gates yield one target per group, two-qubit gates yield pairs,
    /// Pauli product gates such as `MPP` yield one group per combined product (without combiners),
    /// and correlated errors yield all targets in one group.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let inst = CircuitInstruction::from_text("MPP X0*Y1*Z2 X5*X6")?;
    /// assert_eq!(
    ///     inst.target_groups(),
    ///     vec![
    ///         vec![GateTarget::x(0)?, GateTarget::y(1)?, GateTarget::z(2)?],
    ///         vec![GateTarget::x(5)?, GateTarget::x(6)?],
    ///     ],
    /// );
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn target_groups(&self) -> Vec<Vec<GateTarget>> {
        let raw: ffi::RawInstruction = self.into();
        let groups = ffi::circuit_ops::circuit_ops_instruction_target_groups(&raw)
            .expect("validated CircuitInstruction always has target groups");
        groups
            .into_iter()
            .map(|g| g.targets.into_iter().map(GateTarget::from_raw).collect())
            .collect()
    }

    /// Expands a non-empty [`PauliString`] into combined Pauli [`GateTarget`]s suitable for
    /// gates like `MPP` or `SPP` (for example `X1*Y2*Z3`).
    ///
    /// Returns an error if the Pauli string is identity/empty.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let ps: PauliString = "X1*Y2".parse()?;
    /// let targets = CircuitInstruction::targets_from_pauli_string(&ps)?;
    /// let inst = CircuitInstruction::new("MPP", &targets, &[], "")?;
    /// assert_eq!(inst.to_string(), "MPP X1*Y2");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn targets_from_pauli_string(
        pauli_string: &PauliString,
    ) -> Result<Vec<GateTarget>, StimError> {
        let raw = ffi::circuit_ops::circuit_ops_pauli_string_to_targets(pauli_string.as_ref())?;
        Ok(raw.into_iter().map(GateTarget::from_raw).collect())
    }
}

impl FromStr for CircuitInstruction {
    type Err = StimError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::from_text(text)
    }
}

impl fmt::Display for CircuitInstruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let raw: ffi::RawInstruction = self.into();
        let s = ffi::circuit_ops::circuit_ops_instruction_str(&raw)
            .expect("validated CircuitInstruction always formats to text");
        f.write_str(&s)
    }
}

impl From<&CircuitInstruction> for ffi::RawInstruction {
    fn from(inst: &CircuitInstruction) -> Self {
        Self {
            name: inst.name.clone(),
            targets: inst.targets.iter().map(|t| t.raw()).collect(),
            args: inst.args.clone(),
            tag: inst.tag.clone(),
        }
    }
}

impl From<ffi::RawInstruction> for CircuitInstruction {
    fn from(raw: ffi::RawInstruction) -> Self {
        Self {
            name: raw.name,
            targets: raw.targets.into_iter().map(GateTarget::from_raw).collect(),
            args: raw.args,
            tag: raw.tag,
        }
    }
}

/// A `REPEAT` block from a [`Circuit`]. Mirrors `stim.CircuitRepeatBlock`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let body = Circuit::from_text("M 0")?;
/// let block = CircuitRepeatBlock::new(100, body, "")?;
/// assert_eq!(block.repeat_count(), 100);
/// assert_eq!(block.num_measurements(), 100);
/// # Ok::<(), StimError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CircuitRepeatBlock {
    repeat_count: u64,
    body: Circuit,
    tag: String,
}

impl CircuitRepeatBlock {
    /// Creates a new `CircuitRepeatBlock` with the given repetition count, body circuit, and tag.
    ///
    /// Returns [`StimError::InvalidArgument`] if `repeat_count == 0`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut c = Circuit::new();
    /// let block = CircuitRepeatBlock::new(5, Circuit::from_text("CX 0 1\nCZ 1 2")?, "loop")?;
    /// c.append_repeat_block(&block)?;
    /// assert_eq!(c.len(), 1);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn new(repeat_count: u64, body: Circuit, tag: &str) -> Result<Self, StimError> {
        if repeat_count == 0 {
            return Err(StimError::InvalidArgument("Can't repeat 0 times.".into()));
        }
        Ok(Self {
            repeat_count,
            body,
            tag: tag.to_string(),
        })
    }

    pub(crate) fn from_parts(repeat_count: u64, body: Circuit, tag: String) -> Self {
        Self {
            repeat_count,
            body,
            tag,
        }
    }

    /// Returns the repetition count of the block.
    pub fn repeat_count(&self) -> u64 {
        self.repeat_count
    }

    /// Returns a reference to the body circuit of the repeat block.
    pub fn body(&self) -> &Circuit {
        &self.body
    }

    /// Returns a copy of the body circuit of the repeat block.
    pub fn body_copy(&self) -> Circuit {
        self.body.clone()
    }

    /// Returns `"REPEAT"`.
    pub fn name(&self) -> &'static str {
        "REPEAT"
    }

    /// Returns the total number of measurement bits produced when executing this repeat block.
    pub fn num_measurements(&self) -> u64 {
        self.body
            .num_measurements()
            .saturating_mul(self.repeat_count)
    }

    /// Returns the custom tag attached to the `REPEAT` instruction, or `""` if none was set.
    pub fn tag(&self) -> &str {
        &self.tag
    }
}

impl fmt::Display for CircuitRepeatBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut c = Circuit::new();
        if c.append_repeat_block(self).is_ok() {
            return f.write_str(&c.to_stim_string());
        }
        // The body is already nested as deeply as a `Circuit` allows. Print the block by hand, taking the
        // first line (which escapes the tag) from a block with a trivial body.
        let tick = Circuit::from_text("TICK").map_err(|_| fmt::Error)?;
        c.append_repeat_block(&Self::from_parts(self.repeat_count, tick, self.tag.clone()))
            .map_err(|_| fmt::Error)?;
        let text = c.to_stim_string();
        writeln!(f, "{}", text.lines().next().unwrap_or_default())?;
        for line in self.body.to_stim_string().lines() {
            writeln!(f, "    {line}")?;
        }
        f.write_str("}")
    }
}

/// A top-level item inside a [`Circuit`]: either a single [`CircuitInstruction`]
/// or a [`CircuitRepeatBlock`].
#[derive(Debug, Clone, PartialEq)]
pub enum CircuitItem {
    /// A single non-`REPEAT` instruction.
    Instruction(CircuitInstruction),
    /// A `REPEAT` loop block.
    RepeatBlock(CircuitRepeatBlock),
}

impl CircuitItem {
    /// Returns the item's gate name, or `"REPEAT"` for a repeat block.
    pub fn name(&self) -> &str {
        match self {
            CircuitItem::Instruction(inst) => inst.name(),
            CircuitItem::RepeatBlock(block) => block.name(),
        }
    }

    /// Returns the custom tag attached to the item.
    pub fn tag(&self) -> &str {
        match self {
            CircuitItem::Instruction(inst) => inst.tag(),
            CircuitItem::RepeatBlock(block) => block.tag(),
        }
    }

    /// Returns the number of measurement bits produced by this item.
    pub fn num_measurements(&self) -> u64 {
        match self {
            CircuitItem::Instruction(inst) => inst.num_measurements(),
            CircuitItem::RepeatBlock(block) => block.num_measurements(),
        }
    }

    /// Returns the inner instruction if this item is [`CircuitItem::Instruction`].
    pub fn as_instruction(&self) -> Option<&CircuitInstruction> {
        match self {
            CircuitItem::Instruction(inst) => Some(inst),
            CircuitItem::RepeatBlock(_) => None,
        }
    }

    /// Returns the inner repeat block if this item is [`CircuitItem::RepeatBlock`].
    pub fn as_repeat_block(&self) -> Option<&CircuitRepeatBlock> {
        match self {
            CircuitItem::Instruction(_) => None,
            CircuitItem::RepeatBlock(block) => Some(block),
        }
    }
}

impl From<CircuitInstruction> for CircuitItem {
    fn from(inst: CircuitInstruction) -> Self {
        CircuitItem::Instruction(inst)
    }
}

impl From<CircuitRepeatBlock> for CircuitItem {
    fn from(block: CircuitRepeatBlock) -> Self {
        CircuitItem::RepeatBlock(block)
    }
}

impl fmt::Display for CircuitItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CircuitItem::Instruction(inst) => fmt::Display::fmt(inst, f),
            CircuitItem::RepeatBlock(block) => fmt::Display::fmt(block, f),
        }
    }
}

/// An operation, repeat block, or subcircuit that can be inserted into a [`Circuit`]
/// via [`Circuit::insert`].
#[derive(Debug, Clone, PartialEq)]
pub enum CircuitInsertable {
    /// A single non-`REPEAT` instruction.
    Instruction(CircuitInstruction),
    /// A `REPEAT` loop block.
    RepeatBlock(CircuitRepeatBlock),
    /// An entire circuit whose operations are spliced in.
    Circuit(Circuit),
}

impl From<CircuitInstruction> for CircuitInsertable {
    fn from(inst: CircuitInstruction) -> Self {
        CircuitInsertable::Instruction(inst)
    }
}

impl From<&CircuitInstruction> for CircuitInsertable {
    fn from(inst: &CircuitInstruction) -> Self {
        CircuitInsertable::Instruction(inst.clone())
    }
}

impl From<CircuitRepeatBlock> for CircuitInsertable {
    fn from(block: CircuitRepeatBlock) -> Self {
        CircuitInsertable::RepeatBlock(block)
    }
}

impl From<&CircuitRepeatBlock> for CircuitInsertable {
    fn from(block: &CircuitRepeatBlock) -> Self {
        CircuitInsertable::RepeatBlock(block.clone())
    }
}

impl From<CircuitItem> for CircuitInsertable {
    fn from(item: CircuitItem) -> Self {
        match item {
            CircuitItem::Instruction(inst) => CircuitInsertable::Instruction(inst),
            CircuitItem::RepeatBlock(block) => CircuitInsertable::RepeatBlock(block),
        }
    }
}

impl From<&CircuitItem> for CircuitInsertable {
    fn from(item: &CircuitItem) -> Self {
        match item {
            CircuitItem::Instruction(inst) => CircuitInsertable::Instruction(inst.clone()),
            CircuitItem::RepeatBlock(block) => CircuitInsertable::RepeatBlock(block.clone()),
        }
    }
}

impl From<Circuit> for CircuitInsertable {
    fn from(circuit: Circuit) -> Self {
        CircuitInsertable::Circuit(circuit)
    }
}

impl From<&Circuit> for CircuitInsertable {
    fn from(circuit: &Circuit) -> Self {
        CircuitInsertable::Circuit(circuit.clone())
    }
}
