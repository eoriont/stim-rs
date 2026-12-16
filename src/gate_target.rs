use crate::StimError;

/// A target of a circuit instruction. Mirrors `stim.GateTarget`.
///
/// Stored in the same packed 32-bit form that Stim uses internally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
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

impl GateTarget {
    fn checked(value: u32, flags: u32) -> Result<Self, StimError> {
        if value > VALUE_MASK {
            return Err(StimError::InvalidArgument(format!(
                "target value {value} exceeds the maximum of {VALUE_MASK}"
            )));
        }
        Ok(Self(value | flags))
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

    #[allow(dead_code)]
    pub(crate) fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    #[allow(dead_code)]
    pub(crate) fn raw(self) -> u32 {
        self.0
    }
}
