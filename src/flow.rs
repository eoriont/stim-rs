use crate::ffi;
use crate::ffi::pauli as pffi;
use crate::{GateTarget, PauliString, StimError, RECORD_BIT, VALUE_MASK};
use cxx::UniquePtr;
use std::fmt;
use std::ops::Mul;
use std::str::FromStr;

/// Options for constructing a [`Flow`] from its components via [`Flow::new`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FlowOptions {
    /// The input stabilizer at the start of the circuit (defaults to identity).
    pub input: Option<PauliString>,
    /// The output stabilizer at the end of the circuit (defaults to identity).
    pub output: Option<PauliString>,
    /// Measurement indices mediating the flow (`-1` is the last measurement, `0` is the first).
    pub measurements: Vec<i32>,
    /// Observable indices implicitly included in the flow.
    pub included_observables: Vec<u32>,
}

impl FlowOptions {
    /// Appends a measurement record [`GateTarget`] (e.g. `GateTarget::rec(-1)`) to `measurements`.
    ///
    /// Returns [`StimError::InvalidArgument`] if `target` is not a measurement record target.
    pub fn push_measurement_target(&mut self, target: GateTarget) -> Result<(), StimError> {
        let raw = target.raw();
        if (raw & RECORD_BIT) == 0 {
            return Err(StimError::InvalidArgument(
                "Not a measurement record target".into(),
            ));
        }
        let lookback = (raw & VALUE_MASK) as i32;
        self.measurements.push(-lookback);
        Ok(())
    }
}

/// A stabilizer flow such as `X -> Z xor rec[-1]`. Mirrors `stim.Flow`.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let f: Flow = "X2 -> -Y2*Z4 xor rec[-1]".parse().unwrap();
/// assert_eq!(f.to_string(), "__X -> -__Y_Z xor rec[-1]");
/// assert_eq!(f.input_copy(), "__X".parse().unwrap());
/// assert_eq!(f.output_copy(), "-__Y_Z".parse().unwrap());
/// assert_eq!(f.measurements_copy(), vec![-1]);
/// ```
pub struct Flow {
    pub(crate) inner: UniquePtr<ffi::FlowHandle>,
}

impl Flow {
    #[allow(dead_code)]
    pub(crate) fn from_inner(inner: UniquePtr<ffi::FlowHandle>) -> Self {
        assert!(
            !inner.is_null(),
            "Flow handle unexpectedly null (internal bug)"
        );
        Self { inner }
    }

    #[allow(dead_code)]
    pub(crate) fn as_ref(&self) -> &ffi::FlowHandle {
        &self.inner
    }

    /// Creates the trivial empty flow `1 -> 1`.
    pub fn empty() -> Self {
        Self::from_inner(pffi::pauli_flow_empty())
    }

    /// Creates a `Flow` from its components, canonicalizing measurements and observables.
    ///
    /// Returns an error if the flow is anti-Hermitian (exactly one of `input` or `output` has an
    /// imaginary sign).
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let f = Flow::new(FlowOptions {
    ///     input: Some("XX".parse().unwrap()),
    ///     output: Some("_X".parse().unwrap()),
    ///     measurements: vec![-1, 2],
    ///     included_observables: vec![3, 2],
    /// })
    /// .unwrap();
    /// assert_eq!(f.measurements_copy(), vec![-1, 2]);
    /// assert_eq!(f.included_observables_copy(), vec![2, 3]);
    /// ```
    pub fn new(options: FlowOptions) -> Result<Self, StimError> {
        let empty = PauliString::empty();
        let inp = options.input.as_ref().unwrap_or(&empty);
        let out = options.output.as_ref().unwrap_or(&empty);
        Ok(Self::from_inner(pffi::pauli_flow_from_parts(
            inp.as_ref(),
            out.as_ref(),
            &options.measurements,
            &options.included_observables,
        )?))
    }

    /// Parses a `Flow` from shorthand text such as `"X_ -> ZZ xor rec[-1]"`.
    pub fn from_text(text: &str) -> Result<Self, StimError> {
        text.parse()
    }

    /// Returns a copy of the flow's input stabilizer.
    pub fn input_copy(&self) -> PauliString {
        PauliString::from_inner(pffi::pauli_flow_input_copy(self.as_ref()))
    }

    /// Returns a copy of the flow's output stabilizer.
    pub fn output_copy(&self) -> PauliString {
        PauliString::from_inner(pffi::pauli_flow_output_copy(self.as_ref()))
    }

    /// Returns a copy of the flow's canonicalized measurement indices.
    pub fn measurements_copy(&self) -> Vec<i32> {
        pffi::pauli_flow_measurements_copy(self.as_ref())
    }

    /// Returns a copy of the flow's canonicalized included observable indices.
    pub fn included_observables_copy(&self) -> Vec<u32> {
        pffi::pauli_flow_included_observables_copy(self.as_ref())
    }

    /// Computes the product of two flows.
    ///
    /// Returns an error if the flows anticommute (their product would be anti-Hermitian).
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let a: Flow = "X -> X".parse().unwrap();
    /// let b: Flow = "Z -> Z".parse().unwrap();
    /// assert_eq!(a.mul(&b).unwrap(), "Y -> Y".parse().unwrap());
    /// ```
    pub fn mul(&self, rhs: &Self) -> Result<Self, StimError> {
        Ok(Self::from_inner(pffi::pauli_flow_mul(
            self.as_ref(),
            rhs.as_ref(),
        )?))
    }
}

impl Default for Flow {
    fn default() -> Self {
        Self::empty()
    }
}

impl Clone for Flow {
    fn clone(&self) -> Self {
        Self::from_inner(ffi::flow_clone(self.as_ref()))
    }
}

impl PartialEq for Flow {
    fn eq(&self, other: &Self) -> bool {
        ffi::flow_eq(self.as_ref(), other.as_ref())
    }
}

impl Eq for Flow {}

impl fmt::Display for Flow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&ffi::flow_str(self.as_ref()))
    }
}

impl fmt::Debug for Flow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Flow({:?})", self.to_string())
    }
}

impl FromStr for Flow {
    type Err = StimError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self::from_inner(ffi::flow_from_text(text)?))
    }
}

impl Mul<&Flow> for &Flow {
    type Output = Flow;

    fn mul(self, rhs: &Flow) -> Flow {
        Flow::mul(self, rhs).unwrap_or_else(|e| panic!("Flow multiplication failed: {e}"))
    }
}

impl Mul<Flow> for Flow {
    type Output = Flow;

    fn mul(self, rhs: Flow) -> Flow {
        &self * &rhs
    }
}

impl Mul<&Flow> for Flow {
    type Output = Flow;

    fn mul(self, rhs: &Flow) -> Flow {
        &self * rhs
    }
}

impl Mul<Flow> for &Flow {
    type Output = Flow;

    fn mul(self, rhs: Flow) -> Flow {
        self * &rhs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Circuit;

    #[test]
    fn obs_flows_match_upstream() -> Result<(), StimError> {
        let c1 = Circuit::from_text("OBSERVABLE_INCLUDE(1) X2")?;
        let c2 = Circuit::from_text("OBSERVABLE_INCLUDE(1) !X2")?;
        let fx: Flow = "X2 -> obs[1]".parse()?;
        let fnx: Flow = "-X2 -> obs[1]".parse()?;
        let fy: Flow = "Y2 -> obs[1]".parse()?;

        assert!(pffi::pauli_test_circuit_has_flow(
            c1.as_ref(),
            fx.as_ref(),
            false
        )?);
        assert!(!pffi::pauli_test_circuit_has_flow(
            c2.as_ref(),
            fx.as_ref(),
            false
        )?);
        assert!(pffi::pauli_test_circuit_has_flow(
            c2.as_ref(),
            fx.as_ref(),
            true
        )?);
        assert!(pffi::pauli_test_circuit_has_flow(
            c2.as_ref(),
            fnx.as_ref(),
            false
        )?);
        assert!(!pffi::pauli_test_circuit_has_flow(
            c1.as_ref(),
            fy.as_ref(),
            false
        )?);
        assert!(!pffi::pauli_test_circuit_has_flow(
            c1.as_ref(),
            fy.as_ref(),
            true
        )?);

        // Examples from stim.pyi Flow class docstring
        let cnot = Circuit::from_text("CNOT 2 4")?;
        assert!(pffi::pauli_test_circuit_has_flow(
            cnot.as_ref(),
            Flow::from_text("__X__ -> __X_X")?.as_ref(),
            false
        )?);
        assert!(pffi::pauli_test_circuit_has_flow(
            cnot.as_ref(),
            Flow::from_text("X2*X4 -> X2")?.as_ref(),
            false
        )?);
        assert!(!pffi::pauli_test_circuit_has_flow(
            cnot.as_ref(),
            Flow::from_text("Z4 -> Z4")?.as_ref(),
            false
        )?);
        Ok(())
    }
}
