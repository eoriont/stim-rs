use crate::ffi;
use crate::{PauliString, StimError};
use std::fmt;
use std::str::FromStr;

/// A target of a circuit instruction. Mirrors `stim.GateTarget`.
///
/// Stored in the same packed 32-bit form that Stim uses internally.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let t = GateTarget::new("X7")?;
/// assert!(t.is_x_target());
/// assert_eq!(t.value(), 7);
/// assert_eq!(t.pauli_type(), 'X');
/// assert_eq!(t, target_x(7, false)?);
/// # Ok::<(), StimError>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GateTarget(u32);

#[allow(dead_code)]
pub(crate) const VALUE_MASK: u32 = (1 << 24) - 1;
#[allow(dead_code)]
pub(crate) const INVERTED_BIT: u32 = 1 << 31;
#[allow(dead_code)]
pub(crate) const PAULI_X_BIT: u32 = 1 << 30;
#[allow(dead_code)]
pub(crate) const PAULI_Z_BIT: u32 = 1 << 29;
#[allow(dead_code)]
pub(crate) const RECORD_BIT: u32 = 1 << 28;
#[allow(dead_code)]
pub(crate) const COMBINER_BIT: u32 = 1 << 27;
#[allow(dead_code)]
pub(crate) const SWEEP_BIT: u32 = 1 << 26;

/// Values accepted by [`GateTarget::new`]: a qubit index (`u32`), a target string
/// (`&str` / `String`), or an existing [`GateTarget`].
pub trait IntoGateTarget {
    /// Converts `self` into a [`GateTarget`].
    fn into_gate_target(self) -> Result<GateTarget, StimError>;
}

impl IntoGateTarget for u32 {
    fn into_gate_target(self) -> Result<GateTarget, StimError> {
        GateTarget::qubit(self)
    }
}

impl IntoGateTarget for GateTarget {
    fn into_gate_target(self) -> Result<GateTarget, StimError> {
        Ok(self)
    }
}

impl IntoGateTarget for &GateTarget {
    fn into_gate_target(self) -> Result<GateTarget, StimError> {
        Ok(*self)
    }
}

impl IntoGateTarget for &str {
    fn into_gate_target(self) -> Result<GateTarget, StimError> {
        GateTarget::from_str(self)
    }
}

impl IntoGateTarget for &String {
    fn into_gate_target(self) -> Result<GateTarget, StimError> {
        GateTarget::from_str(self.as_str())
    }
}

impl IntoGateTarget for String {
    fn into_gate_target(self) -> Result<GateTarget, StimError> {
        GateTarget::from_str(self.as_str())
    }
}

/// Values accepted as the first argument of [`target_inv`], [`target_x`], [`target_y`],
/// and [`target_z`]: either a qubit index (`u32`) or an existing [`GateTarget`].
pub trait QubitOrTarget {
    /// Converts `self` into a [`GateTarget`].
    fn into_qubit_or_target(self) -> Result<GateTarget, StimError>;
}

impl QubitOrTarget for u32 {
    fn into_qubit_or_target(self) -> Result<GateTarget, StimError> {
        GateTarget::qubit(self)
    }
}

impl QubitOrTarget for GateTarget {
    fn into_qubit_or_target(self) -> Result<GateTarget, StimError> {
        Ok(self)
    }
}

impl QubitOrTarget for &GateTarget {
    fn into_qubit_or_target(self) -> Result<GateTarget, StimError> {
        Ok(*self)
    }
}

/// Pauli basis specifier accepted by [`target_pauli`]: an integer (`0`=I, `1`=X, `2`=Y, `3`=Z),
/// a character (`'I'`, `'X'`, `'x'`, `'Y'`, `'y'`, `'Z'`, `'z'`), or a string slice.
pub trait PauliTargetArg {
    /// Converts `self` into a normalized Pauli code (`0`=I, `1`=X, `2`=Y, `3`=Z).
    fn into_pauli_code(self) -> Result<u8, StimError>;
}

impl PauliTargetArg for i32 {
    fn into_pauli_code(self) -> Result<u8, StimError> {
        match self {
            0..=3 => Ok(self as u8),
            _ => Err(StimError::InvalidArgument(format!(
                "Expected pauli in [0, 1, 2, 3, *'IXYZxyz'] but got pauli={self}"
            ))),
        }
    }
}

impl PauliTargetArg for char {
    fn into_pauli_code(self) -> Result<u8, StimError> {
        match self {
            'I' => Ok(0),
            'X' | 'x' => Ok(1),
            'Y' | 'y' => Ok(2),
            'Z' | 'z' => Ok(3),
            _ => Err(StimError::InvalidArgument(format!(
                "Expected pauli in [0, 1, 2, 3, *'IXYZxyz'] but got pauli={self:?}"
            ))),
        }
    }
}

impl PauliTargetArg for &str {
    fn into_pauli_code(self) -> Result<u8, StimError> {
        match self {
            "I" => Ok(0),
            "X" | "x" => Ok(1),
            "Y" | "y" => Ok(2),
            "Z" | "z" => Ok(3),
            _ => Err(StimError::InvalidArgument(format!(
                "Expected pauli in [0, 1, 2, 3, *'IXYZxyz'] but got pauli={self:?}"
            ))),
        }
    }
}

impl PauliTargetArg for &String {
    fn into_pauli_code(self) -> Result<u8, StimError> {
        self.as_str().into_pauli_code()
    }
}

impl PauliTargetArg for String {
    fn into_pauli_code(self) -> Result<u8, StimError> {
        self.as_str().into_pauli_code()
    }
}

/// Inputs accepted by [`target_combined_paulis`]: either a [`PauliString`] or a sequence
/// of Pauli [`GateTarget`]s.
pub trait CombinedPaulisInput {
    /// Builds the combined Pauli product target sequence with optional sign inversion.
    fn to_combined_paulis(self, invert: bool) -> Result<Vec<GateTarget>, StimError>;
}

impl CombinedPaulisInput for &PauliString {
    fn to_combined_paulis(self, invert: bool) -> Result<Vec<GateTarget>, StimError> {
        let raw =
            ffi::gates::gates_target_combined_paulis_from_pauli_string(self.as_ref(), invert)?;
        Ok(raw.into_iter().map(GateTarget::from_raw).collect())
    }
}

impl CombinedPaulisInput for PauliString {
    fn to_combined_paulis(self, invert: bool) -> Result<Vec<GateTarget>, StimError> {
        (&self).to_combined_paulis(invert)
    }
}

fn combine_gate_targets(
    targets: &[GateTarget],
    mut invert: bool,
) -> Result<Vec<GateTarget>, StimError> {
    let mut result = Vec::with_capacity(targets.len().saturating_mul(2));
    for &t in targets {
        if t.pauli_type() == 'I' {
            return Err(StimError::InvalidArgument(format!(
                "Expected a pauli string or sequence of Pauli GateTargets, got {t}"
            )));
        }
        let mut g = t;
        if g.is_inverted_result_target() {
            invert = !invert;
            g = GateTarget(g.0 ^ INVERTED_BIT);
        }
        result.push(g);
        result.push(GateTarget::combiner());
    }
    if result.is_empty() {
        return Err(StimError::InvalidArgument(
            "Identity pauli product: cannot combine an empty list of Pauli targets.".into(),
        ));
    }
    result.pop();
    if invert {
        result[0] = GateTarget(result[0].0 ^ INVERTED_BIT);
    }
    Ok(result)
}

impl CombinedPaulisInput for &[GateTarget] {
    fn to_combined_paulis(self, invert: bool) -> Result<Vec<GateTarget>, StimError> {
        combine_gate_targets(self, invert)
    }
}

impl CombinedPaulisInput for &Vec<GateTarget> {
    fn to_combined_paulis(self, invert: bool) -> Result<Vec<GateTarget>, StimError> {
        combine_gate_targets(self.as_slice(), invert)
    }
}

impl CombinedPaulisInput for Vec<GateTarget> {
    fn to_combined_paulis(self, invert: bool) -> Result<Vec<GateTarget>, StimError> {
        combine_gate_targets(self.as_slice(), invert)
    }
}

impl<const N: usize> CombinedPaulisInput for &[GateTarget; N] {
    fn to_combined_paulis(self, invert: bool) -> Result<Vec<GateTarget>, StimError> {
        combine_gate_targets(self.as_slice(), invert)
    }
}

impl<const N: usize> CombinedPaulisInput for [GateTarget; N] {
    fn to_combined_paulis(self, invert: bool) -> Result<Vec<GateTarget>, StimError> {
        combine_gate_targets(self.as_slice(), invert)
    }
}

impl GateTarget {
    fn checked(value: u32, flags: u32) -> Result<Self, StimError> {
        if value > VALUE_MASK {
            return Err(StimError::InvalidArgument(format!(
                "target value {value} exceeds the maximum of {VALUE_MASK}"
            )));
        }
        Ok(Self(value | flags))
    }

    /// Initializes a [`GateTarget`] from a qubit index (`u32`), a target string
    /// (such as `"X7"`, `"rec[-3]"`, `"!Z7"`, `"*"`), or an existing [`GateTarget`].
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert_eq!(GateTarget::new(5)?, GateTarget::qubit(5)?);
    /// assert_eq!(GateTarget::new("X7")?, target_x(7, false)?);
    /// assert_eq!(GateTarget::new("rec[-3]")?, target_rec(-3)?);
    /// assert_eq!(GateTarget::new("!Z7")?, target_z(7, true)?);
    /// assert_eq!(GateTarget::new("*")?, target_combiner());
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn new(value: impl IntoGateTarget) -> Result<Self, StimError> {
        value.into_gate_target()
    }

    /// A plain qubit target such as `5`.
    pub fn qubit(qubit: u32) -> Result<Self, StimError> {
        Self::checked(qubit, 0)
    }

    /// A Pauli X target such as `X5`.
    pub fn x(qubit: u32) -> Result<Self, StimError> {
        Self::checked(qubit, PAULI_X_BIT)
    }

    /// A Pauli Y target such as `Y5`.
    pub fn y(qubit: u32) -> Result<Self, StimError> {
        Self::checked(qubit, PAULI_X_BIT | PAULI_Z_BIT)
    }

    /// A Pauli Z target such as `Z5`.
    pub fn z(qubit: u32) -> Result<Self, StimError> {
        Self::checked(qubit, PAULI_Z_BIT)
    }

    /// A measurement record target such as `rec[-1]`. The lookback must be negative.
    pub fn rec(lookback: i32) -> Result<Self, StimError> {
        if lookback >= 0 {
            return Err(StimError::InvalidArgument(format!(
                "measurement record lookback must be negative, got {lookback}"
            )));
        }
        Self::checked(lookback.unsigned_abs(), RECORD_BIT)
    }

    /// A sweep bit target such as `sweep[5]`.
    pub fn sweep_bit(index: u32) -> Result<Self, StimError> {
        Self::checked(index, SWEEP_BIT)
    }

    /// The `*` combiner target.
    pub fn combiner() -> Self {
        Self(COMBINER_BIT)
    }

    /// Returns the numeric part of the target.
    ///
    /// This is non-negative for qubit, Pauli, and sweep bit targets, and negative for
    /// measurement record targets.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert_eq!(GateTarget::qubit(6)?.value(), 6);
    /// assert_eq!(target_rec(-5)?.value(), -5);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn value(&self) -> i32 {
        let v = (self.0 & VALUE_MASK) as i32;
        if self.is_measurement_record_target() {
            -v
        } else {
            v
        }
    }

    /// Returns the targeted qubit index, or `None` for non-qubit targets
    /// (measurement records, sweep bits, and combiners).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert_eq!(target_x(8, false)?.qubit_value(), Some(8));
    /// assert_eq!(target_rec(-5)?.qubit_value(), None);
    /// assert_eq!(target_sweep_bit(9)?.qubit_value(), None);
    /// assert_eq!(target_combiner().qubit_value(), None);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn qubit_value(&self) -> Option<u32> {
        if (self.0 & (RECORD_BIT | SWEEP_BIT | COMBINER_BIT)) != 0 {
            None
        } else {
            Some(self.0 & VALUE_MASK)
        }
    }

    /// Returns whether or not this is a plain or inverted qubit target like `5` or `!6`.
    pub fn is_qubit_target(&self) -> bool {
        (self.0 & (PAULI_X_BIT | PAULI_Z_BIT | RECORD_BIT | SWEEP_BIT | COMBINER_BIT)) == 0
    }

    /// Returns whether or not this is an X Pauli target like `X2` or `!X7`.
    pub fn is_x_target(&self) -> bool {
        (self.0 & PAULI_X_BIT) != 0 && (self.0 & PAULI_Z_BIT) == 0
    }

    /// Returns whether or not this is a Y Pauli target like `Y2` or `!Y7`.
    pub fn is_y_target(&self) -> bool {
        (self.0 & PAULI_X_BIT) != 0 && (self.0 & PAULI_Z_BIT) != 0
    }

    /// Returns whether or not this is a Z Pauli target like `Z2` or `!Z7`.
    pub fn is_z_target(&self) -> bool {
        (self.0 & PAULI_X_BIT) == 0 && (self.0 & PAULI_Z_BIT) != 0
    }

    /// Returns `'X'`, `'Y'`, or `'Z'` for Pauli targets, and `'I'` for non-Pauli targets.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert_eq!(GateTarget::qubit(6)?.pauli_type(), 'I');
    /// assert_eq!(target_x(8, false)?.pauli_type(), 'X');
    /// assert_eq!(target_y(2, true)?.pauli_type(), 'Y');
    /// assert_eq!(target_z(3, false)?.pauli_type(), 'Z');
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn pauli_type(&self) -> char {
        match (self.0 >> 29) & 3 {
            0 => 'I',
            1 => 'Z',
            2 => 'X',
            3 => 'Y',
            _ => unreachable!(),
        }
    }

    /// Returns whether or not this is an inverted target like `!5` or `!X4`.
    pub fn is_inverted_result_target(&self) -> bool {
        (self.0 & INVERTED_BIT) != 0
    }

    /// Returns whether or not this is a measurement record target like `rec[-5]`.
    pub fn is_measurement_record_target(&self) -> bool {
        (self.0 & RECORD_BIT) != 0
    }

    /// Returns whether or not this is a combiner target (`*`).
    pub fn is_combiner(&self) -> bool {
        self.0 == COMBINER_BIT
    }

    /// Returns whether or not this is a sweep bit target like `sweep[4]`.
    pub fn is_sweep_bit_target(&self) -> bool {
        (self.0 & SWEEP_BIT) != 0
    }

    #[allow(dead_code)]
    pub(crate) fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    #[allow(dead_code)]
    pub(crate) fn raw(self) -> u32 {
        self.0
    }
}

impl FromStr for GateTarget {
    type Err = StimError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let raw = ffi::gates::gates_gate_target_from_str(text)?;
        Ok(Self::from_raw(raw))
    }
}

impl fmt::Display for GateTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match ffi::gates::gates_gate_target_str(self.0) {
            Ok(s) => f.write_str(&s),
            Err(_) => write!(f, "GateTarget(raw={:#x})", self.0),
        }
    }
}

impl fmt::Debug for GateTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match ffi::gates::gates_gate_target_repr(self.0) {
            Ok(s) => f.write_str(&s),
            Err(_) => write!(f, "GateTarget(raw={:#x})", self.0),
        }
    }
}

/// Returns a measurement record target with the given negative lookback.
///
/// Mirrors `stim.target_rec`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let t = target_rec(-2)?;
/// assert!(t.is_measurement_record_target());
/// assert_eq!(t.value(), -2);
/// # Ok::<(), StimError>(())
/// ```
pub fn target_rec(lookback_index: i32) -> Result<GateTarget, StimError> {
    GateTarget::rec(lookback_index)
}

/// Returns a target with its inversion flag toggled (or an inverted qubit target if given a `u32`).
///
/// Mirrors `stim.target_inv`. Fails if given a measurement record, sweep bit, or combiner target.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let t = target_inv(3)?;
/// assert!(t.is_qubit_target());
/// assert!(t.is_inverted_result_target());
/// assert_eq!(target_inv(t)?, GateTarget::qubit(3)?);
/// # Ok::<(), StimError>(())
/// ```
pub fn target_inv(qubit_index: impl QubitOrTarget) -> Result<GateTarget, StimError> {
    let t = qubit_index.into_qubit_or_target()?;
    if (t.0 & (COMBINER_BIT | RECORD_BIT | SWEEP_BIT)) != 0 {
        return Err(StimError::InvalidArgument(format!(
            "Target '{t}' doesn't have a defined inverse."
        )));
    }
    Ok(GateTarget(t.0 ^ INVERTED_BIT))
}

/// Returns a target combiner (`*`) used to build Pauli products in instructions like `MPP`.
///
/// Mirrors `stim.target_combiner`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// assert!(target_combiner().is_combiner());
/// ```
pub fn target_combiner() -> GateTarget {
    GateTarget::combiner()
}

/// Returns a Pauli X target for the given qubit index or qubit [`GateTarget`].
///
/// Mirrors `stim.target_x`. If given an inverted qubit target, its inversion is XORed with `invert`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let t = target_x(2, false)?;
/// assert!(t.is_x_target());
/// assert!(!t.is_inverted_result_target());
/// assert_eq!(target_x(target_inv(2)?, false)?, target_x(2, true)?);
/// # Ok::<(), StimError>(())
/// ```
pub fn target_x(qubit_index: impl QubitOrTarget, invert: bool) -> Result<GateTarget, StimError> {
    let t = qubit_index.into_qubit_or_target()?;
    if !t.is_qubit_target() {
        return Err(StimError::InvalidArgument(format!(
            "result of target_x({t}) is not defined"
        )));
    }
    let flags = PAULI_X_BIT
        | if t.is_inverted_result_target() ^ invert {
            INVERTED_BIT
        } else {
            0
        };
    GateTarget::checked(t.0 & VALUE_MASK, flags)
}

/// Returns a Pauli Y target for the given qubit index or qubit [`GateTarget`].
///
/// Mirrors `stim.target_y`. If given an inverted qubit target, its inversion is XORed with `invert`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let t = target_y(3, true)?;
/// assert!(t.is_y_target());
/// assert!(t.is_inverted_result_target());
/// # Ok::<(), StimError>(())
/// ```
pub fn target_y(qubit_index: impl QubitOrTarget, invert: bool) -> Result<GateTarget, StimError> {
    let t = qubit_index.into_qubit_or_target()?;
    if !t.is_qubit_target() {
        return Err(StimError::InvalidArgument(format!(
            "result of target_y({t}) is not defined"
        )));
    }
    let flags = PAULI_X_BIT
        | PAULI_Z_BIT
        | if t.is_inverted_result_target() ^ invert {
            INVERTED_BIT
        } else {
            0
        };
    GateTarget::checked(t.0 & VALUE_MASK, flags)
}

/// Returns a Pauli Z target for the given qubit index or qubit [`GateTarget`].
///
/// Mirrors `stim.target_z`. If given an inverted qubit target, its inversion is XORed with `invert`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let t = target_z(5, false)?;
/// assert!(t.is_z_target());
/// assert_eq!(t.value(), 5);
/// # Ok::<(), StimError>(())
/// ```
pub fn target_z(qubit_index: impl QubitOrTarget, invert: bool) -> Result<GateTarget, StimError> {
    let t = qubit_index.into_qubit_or_target()?;
    if !t.is_qubit_target() {
        return Err(StimError::InvalidArgument(format!(
            "result of target_z({t}) is not defined"
        )));
    }
    let flags = PAULI_Z_BIT
        | if t.is_inverted_result_target() ^ invert {
            INVERTED_BIT
        } else {
            0
        };
    GateTarget::checked(t.0 & VALUE_MASK, flags)
}

/// Returns a Pauli target (or qubit target if Pauli is `0` / `"I"`) for `qubit_index`.
///
/// Mirrors `stim.target_pauli`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// assert_eq!(target_pauli(2, "X", false)?, target_x(2, false)?);
/// assert_eq!(target_pauli(3, "y", true)?, target_y(3, true)?);
/// assert_eq!(target_pauli(5, 3, false)?, target_z(5, false)?);
/// assert_eq!(target_pauli(7, "I", false)?, GateTarget::qubit(7)?);
/// # Ok::<(), StimError>(())
/// ```
pub fn target_pauli(
    qubit_index: u32,
    pauli: impl PauliTargetArg,
    invert: bool,
) -> Result<GateTarget, StimError> {
    if qubit_index > VALUE_MASK {
        return Err(StimError::InvalidArgument(format!(
            "qubit_index={qubit_index} is too large. Maximum qubit index is {VALUE_MASK}."
        )));
    }
    let code = pauli.into_pauli_code()?;
    let inv_flag = if invert { INVERTED_BIT } else { 0 };
    let pauli_flags = match code {
        0 => 0,
        1 => PAULI_X_BIT,
        2 => PAULI_X_BIT | PAULI_Z_BIT,
        3 => PAULI_Z_BIT,
        _ => unreachable!(),
    };
    Ok(GateTarget(qubit_index | pauli_flags | inv_flag))
}

/// Returns a list of [`GateTarget`]s encoding a Pauli product separated by combiners (`*`),
/// suitable for instructions like `MPP` and `SPP`.
///
/// Mirrors `stim.target_combined_paulis`. Accepts either a [`PauliString`] or a slice/vec
/// of Pauli [`GateTarget`]s.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let ps: PauliString = "-XY_Z".parse()?;
/// let targets = target_combined_paulis(&ps, false)?;
/// assert_eq!(
///     targets,
///     vec![
///         target_x(0, true)?,
///         target_combiner(),
///         target_y(1, false)?,
///         target_combiner(),
///         target_z(3, false)?,
///     ]
/// );
/// # Ok::<(), StimError>(())
/// ```
pub fn target_combined_paulis(
    paulis: impl CombinedPaulisInput,
    invert: bool,
) -> Result<Vec<GateTarget>, StimError> {
    paulis.to_combined_paulis(invert)
}

/// Returns a sweep bit target (`sweep[index]`).
///
/// Mirrors `stim.target_sweep_bit`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let t = target_sweep_bit(2)?;
/// assert!(t.is_sweep_bit_target());
/// assert_eq!(t.value(), 2);
/// # Ok::<(), StimError>(())
/// ```
pub fn target_sweep_bit(sweep_bit_index: u32) -> Result<GateTarget, StimError> {
    GateTarget::sweep_bit(sweep_bit_index)
}
