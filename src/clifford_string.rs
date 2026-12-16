use crate::ffi;
use crate::util::bool_vec_from_u8;
use crate::{Circuit, GateData, PauliString, StimError, Tableau};
use cxx::UniquePtr;
use std::fmt;
use std::ops::{Add, AddAssign, Mul, MulAssign};
use std::str::FromStr;

/// A tensor product of single-qubit Clifford gates (e.g. `"H,X,S"`).
///
/// Mirrors `stim.CliffordString`. Ignores global phase.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let a: CliffordString = "H,S,C_XYZ".parse()?;
/// let b: CliffordString = "H,H,H".parse()?;
/// assert_eq!(&a * &b, "I,C_ZYX,SQRT_X_DAG".parse()?);
/// # Ok::<(), StimError>(())
/// ```
pub struct CliffordString {
    pub(crate) inner: UniquePtr<ffi::CliffordStringHandle>,
}

/// Values that represent a single-qubit Clifford gate for [`CliffordString::from_gates`]
/// and [`CliffordString::set`]: a [`GateData`], gate name (`&str` / `String`), or 1-qubit [`Tableau`].
pub trait IntoCliffordGate {
    /// Resolves `self` to a Stim gate type id.
    fn into_clifford_gate_type(self) -> Result<u8, StimError>;
}

impl IntoCliffordGate for GateData {
    fn into_clifford_gate_type(self) -> Result<u8, StimError> {
        Ok(self.gate_type)
    }
}

impl IntoCliffordGate for &GateData {
    fn into_clifford_gate_type(self) -> Result<u8, StimError> {
        Ok(self.gate_type)
    }
}

impl IntoCliffordGate for &str {
    fn into_clifford_gate_type(self) -> Result<u8, StimError> {
        Ok(ffi::gates::gates_gate_from_name(self)?)
    }
}

impl IntoCliffordGate for &String {
    fn into_clifford_gate_type(self) -> Result<u8, StimError> {
        Ok(ffi::gates::gates_gate_from_name(self.as_str())?)
    }
}

impl IntoCliffordGate for String {
    fn into_clifford_gate_type(self) -> Result<u8, StimError> {
        Ok(ffi::gates::gates_gate_from_name(self.as_str())?)
    }
}

impl IntoCliffordGate for &Tableau {
    fn into_clifford_gate_type(self) -> Result<u8, StimError> {
        Ok(ffi::gates::gates_single_qubit_tableau_to_gate_type(
            self.as_ref(),
        )?)
    }
}

impl IntoCliffordGate for Tableau {
    fn into_clifford_gate_type(self) -> Result<u8, StimError> {
        (&self).into_clifford_gate_type()
    }
}

/// Values that can be assigned into a slice of a [`CliffordString`] via [`CliffordString::set_slice`].
///
/// Single-gate values ([`GateData`], gate name `&str`/`String`, or 1-qubit [`Tableau`]) are
/// broadcast over every element of the slice. Multi-qubit values ([`CliffordString`] or
/// [`PauliString`]) must have the same length as the target slice.
pub trait CliffordSliceValue {
    /// Applies `self` to the normalized slice `(start, step, slice_len)` of `target`.
    fn write_to_slice(
        self,
        target: &mut CliffordString,
        start: i64,
        step: i64,
        slice_len: usize,
    ) -> Result<(), StimError>;
}

impl CliffordSliceValue for GateData {
    fn write_to_slice(
        self,
        target: &mut CliffordString,
        start: i64,
        step: i64,
        slice_len: usize,
    ) -> Result<(), StimError> {
        ffi::gates::gates_clifford_string_set_slice_gate(
            target.inner.pin_mut(),
            start,
            step,
            slice_len,
            self.gate_type,
        )?;
        Ok(())
    }
}

impl CliffordSliceValue for &GateData {
    fn write_to_slice(
        self,
        target: &mut CliffordString,
        start: i64,
        step: i64,
        slice_len: usize,
    ) -> Result<(), StimError> {
        (*self).write_to_slice(target, start, step, slice_len)
    }
}

impl CliffordSliceValue for &str {
    fn write_to_slice(
        self,
        target: &mut CliffordString,
        start: i64,
        step: i64,
        slice_len: usize,
    ) -> Result<(), StimError> {
        let gate_type = ffi::gates::gates_gate_from_name(self)?;
        ffi::gates::gates_clifford_string_set_slice_gate(
            target.inner.pin_mut(),
            start,
            step,
            slice_len,
            gate_type,
        )?;
        Ok(())
    }
}

impl CliffordSliceValue for &String {
    fn write_to_slice(
        self,
        target: &mut CliffordString,
        start: i64,
        step: i64,
        slice_len: usize,
    ) -> Result<(), StimError> {
        self.as_str().write_to_slice(target, start, step, slice_len)
    }
}

impl CliffordSliceValue for String {
    fn write_to_slice(
        self,
        target: &mut CliffordString,
        start: i64,
        step: i64,
        slice_len: usize,
    ) -> Result<(), StimError> {
        self.as_str().write_to_slice(target, start, step, slice_len)
    }
}

impl CliffordSliceValue for &Tableau {
    fn write_to_slice(
        self,
        target: &mut CliffordString,
        start: i64,
        step: i64,
        slice_len: usize,
    ) -> Result<(), StimError> {
        let gate_type = ffi::gates::gates_single_qubit_tableau_to_gate_type(self.as_ref())?;
        ffi::gates::gates_clifford_string_set_slice_gate(
            target.inner.pin_mut(),
            start,
            step,
            slice_len,
            gate_type,
        )?;
        Ok(())
    }
}

impl CliffordSliceValue for Tableau {
    fn write_to_slice(
        self,
        target: &mut CliffordString,
        start: i64,
        step: i64,
        slice_len: usize,
    ) -> Result<(), StimError> {
        (&self).write_to_slice(target, start, step, slice_len)
    }
}

impl CliffordSliceValue for &CliffordString {
    fn write_to_slice(
        self,
        target: &mut CliffordString,
        start: i64,
        step: i64,
        slice_len: usize,
    ) -> Result<(), StimError> {
        ffi::gates::gates_clifford_string_set_slice_clifford(
            target.inner.pin_mut(),
            start,
            step,
            slice_len,
            self.as_ref(),
        )?;
        Ok(())
    }
}

impl CliffordSliceValue for CliffordString {
    fn write_to_slice(
        self,
        target: &mut CliffordString,
        start: i64,
        step: i64,
        slice_len: usize,
    ) -> Result<(), StimError> {
        (&self).write_to_slice(target, start, step, slice_len)
    }
}

impl CliffordSliceValue for &PauliString {
    fn write_to_slice(
        self,
        target: &mut CliffordString,
        start: i64,
        step: i64,
        slice_len: usize,
    ) -> Result<(), StimError> {
        ffi::gates::gates_clifford_string_set_slice_pauli(
            target.inner.pin_mut(),
            start,
            step,
            slice_len,
            self.as_ref(),
        )?;
        Ok(())
    }
}

impl CliffordSliceValue for PauliString {
    fn write_to_slice(
        self,
        target: &mut CliffordString,
        start: i64,
        step: i64,
        slice_len: usize,
    ) -> Result<(), StimError> {
        (&self).write_to_slice(target, start, step, slice_len)
    }
}

fn normalize_index(index: isize, len: usize) -> Result<usize, StimError> {
    let resolved = if index < 0 {
        (len as i128) + (index as i128)
    } else {
        index as i128
    };
    if resolved < 0 || resolved >= len as i128 {
        return Err(StimError::InvalidArgument(format!(
            "Index {index} not in range for sequence of length {len}."
        )));
    }
    Ok(resolved as usize)
}

fn normalize_slice(
    start: Option<isize>,
    stop: Option<isize>,
    step: Option<isize>,
    len: usize,
) -> Result<(i64, i64, usize), StimError> {
    let step = step.unwrap_or(1) as i128;
    if step == 0 {
        return Err(StimError::InvalidArgument(
            "slice step cannot be zero".into(),
        ));
    }
    let length = len as i128;
    let (start_val, slice_len) = if step > 0 {
        let start = match start {
            None => 0,
            Some(v) => {
                let v = v as i128;
                if v < 0 {
                    (v + length).max(0)
                } else {
                    v.min(length)
                }
            }
        };
        let stop = match stop {
            None => length,
            Some(v) => {
                let v = v as i128;
                if v < 0 {
                    (v + length).max(0)
                } else {
                    v.min(length)
                }
            }
        };
        let n = if stop <= start {
            0
        } else {
            (stop - start - 1) / step + 1
        };
        (start, n)
    } else {
        let start = match start {
            None => length - 1,
            Some(v) => {
                let v = v as i128;
                if v < 0 {
                    (v + length).max(-1)
                } else {
                    v.min(length - 1)
                }
            }
        };
        let stop = match stop {
            None => -1,
            Some(v) => {
                let v = v as i128;
                if v < 0 {
                    (v + length).max(-1)
                } else {
                    v.min(length - 1)
                }
            }
        };
        let n = if stop >= start {
            0
        } else {
            (start - stop - 1) / (-step) + 1
        };
        (start, n)
    };
    let start_i64 = if slice_len == 0 {
        0
    } else {
        i64::try_from(start_val)
            .map_err(|_| StimError::Conversion("slice start exceeds i64".into()))?
    };
    let step_i64 = if slice_len <= 1 {
        1
    } else {
        i64::try_from(step).map_err(|_| StimError::Conversion("slice step exceeds i64".into()))?
    };
    let len_usize = usize::try_from(slice_len)
        .map_err(|_| StimError::Conversion("slice length exceeds usize".into()))?;
    Ok((start_i64, step_i64, len_usize))
}

impl CliffordString {
    #[allow(dead_code)]
    pub(crate) fn from_inner(inner: UniquePtr<ffi::CliffordStringHandle>) -> Self {
        assert!(
            !inner.is_null(),
            "CliffordString handle unexpectedly null (internal bug)"
        );
        Self { inner }
    }

    #[allow(dead_code)]
    pub(crate) fn as_ref(&self) -> &ffi::CliffordStringHandle {
        &self.inner
    }

    /// Returns the number of qubits.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let s: CliffordString = "I,X,Y,Z,H".parse()?;
    /// assert_eq!(s.len(), 5);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn len(&self) -> usize {
        ffi::clifford_string_len(self.as_ref())
    }

    /// Returns true if this acts on zero qubits.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Creates an identity [`CliffordString`] over the given number of qubits.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// assert_eq!(CliffordString::new(3)?.to_string(), "I,I,I");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn new(num_qubits: usize) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::clifford_string_identity(num_qubits)?))
    }

    /// Parses a comma-separated list of single-qubit Clifford gate names.
    ///
    /// Whitespace around gate names and a single trailing comma are ignored.
    /// An empty or whitespace-only string produces an empty `CliffordString`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let s = CliffordString::from_text("X, Y, Z, SQRT_X")?;
    /// assert_eq!(s.to_string(), "X,Y,Z,SQRT_X");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn from_text(text: &str) -> Result<Self, StimError> {
        Ok(Self::from_inner(
            ffi::gates::gates_clifford_string_from_text(text)?,
        ))
    }

    /// Initializes a [`CliffordString`] from a [`PauliString`], ignoring its overall sign.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let ps: PauliString = "-XYZ_".parse()?;
    /// assert_eq!(CliffordString::from_pauli_string(&ps).to_string(), "X,Y,Z,I");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn from_pauli_string(pauli_string: &PauliString) -> Self {
        Self::from_inner(
            ffi::gates::gates_clifford_string_from_pauli_string(pauli_string.as_ref())
                .expect("converting PauliString to CliffordString cannot fail"),
        )
    }

    /// Initializes a [`CliffordString`] equivalent to the action of a [`Circuit`] containing
    /// only single-qubit unitary Clifford gates and annotations.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("H 0 1 2\nS 2 3\nTICK\nS 3\nI 6")?;
    /// assert_eq!(CliffordString::from_circuit(&c)?.to_string(), "H,H,C_ZYX,Z,I,I,I");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn from_circuit(circuit: &Circuit) -> Result<Self, StimError> {
        Ok(Self::from_inner(
            ffi::gates::gates_clifford_string_from_circuit(circuit.as_ref())?,
        ))
    }

    /// Initializes a [`CliffordString`] from an iterator of single-qubit Clifford gates
    /// ([`GateData`], gate name strings, or 1-qubit [`Tableau`]s).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let s = CliffordString::from_gates(["H", "S", "SQRT_X"])?;
    /// assert_eq!(s.to_string(), "H,S,SQRT_X");
    /// let s2 = CliffordString::from_gates([gate_data("H")?, gate_data("S")?])?;
    /// assert_eq!(s2.to_string(), "H,S");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn from_gates<I, G>(gates: I) -> Result<Self, StimError>
    where
        I: IntoIterator<Item = G>,
        G: IntoCliffordGate,
    {
        let mut ids = Vec::new();
        for g in gates {
            ids.push(g.into_clifford_gate_type()?);
        }
        Ok(Self::from_inner(
            ffi::gates::gates_clifford_string_from_gates(&ids)?,
        ))
    }

    /// Samples a uniformly random [`CliffordString`] of length `num_qubits`.
    ///
    /// Pass `Some(seed)` for deterministic sampling (using Stim's standard seed salting)
    /// or `None` for system entropy.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let a = CliffordString::random(5, Some(42))?;
    /// let b = CliffordString::random(5, Some(42))?;
    /// assert_eq!(a.len(), 5);
    /// assert_eq!(a, b);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn random(num_qubits: usize, seed: Option<u64>) -> Result<Self, StimError> {
        let (seed_val, use_seed) = match seed {
            Some(s) => (s, true),
            None => (0, false),
        };
        Ok(Self::from_inner(ffi::gates::gates_clifford_string_random(
            num_qubits, seed_val, use_seed,
        )?))
    }

    /// Returns a 24-qubit [`CliffordString`] containing each of the 24 single-qubit
    /// Clifford gates exactly once in Stim's canonical order.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let all = CliffordString::all_cliffords_string();
    /// assert_eq!(all.len(), 24);
    /// assert_eq!(all.slice(None, Some(8), None)?.to_string(), "I,X,Y,Z,H_XY,S,S_DAG,H_NXY");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn all_cliffords_string() -> Self {
        Self::from_inner(ffi::gates::gates_clifford_string_all_cliffords())
    }

    /// Returns an independent copy of this [`CliffordString`].
    pub fn copy(&self) -> Self {
        self.clone()
    }

    /// Returns the single-qubit Clifford gate at `index` (supports negative indices from the end).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let s: CliffordString = "I,X,Y,Z,H".parse()?;
    /// assert_eq!(s.get(2)?, gate_data("Y")?);
    /// assert_eq!(s.get(-1)?, gate_data("H")?);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn get(&self, index: isize) -> Result<GateData, StimError> {
        let idx = normalize_index(index, self.len())?;
        let gate_type = ffi::gates::gates_clifford_string_gate_at(self.as_ref(), idx)?;
        Ok(GateData::from_gate_type(gate_type))
    }

    /// Returns a substring specified with Python slice semantics (`start`, `stop`, `step`).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let s: CliffordString = "I,X,Y,Z,H".parse()?;
    /// assert_eq!(s.slice(None, Some(-1), None)?.to_string(), "I,X,Y,Z");
    /// assert_eq!(s.slice(None, None, Some(2))?.to_string(), "I,Y,H");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn slice(
        &self,
        start: Option<isize>,
        stop: Option<isize>,
        step: Option<isize>,
    ) -> Result<Self, StimError> {
        let (s, st, n) = normalize_slice(start, stop, step, self.len())?;
        Ok(Self::from_inner(ffi::gates::gates_clifford_string_slice(
            self.as_ref(),
            s,
            st,
            n,
        )?))
    }

    /// Overwrites the Clifford gate at `index` (supports negative indices from the end).
    ///
    /// Accepts a gate name (`&str`), [`GateData`], or 1-qubit [`Tableau`].
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut s = CliffordString::new(3)?;
    /// s.set(1, "H")?;
    /// s.set(-1, gate_data("S")?)?;
    /// assert_eq!(s.to_string(), "I,H,S");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn set<V: IntoCliffordGate>(&mut self, index: isize, value: V) -> Result<(), StimError> {
        let idx = normalize_index(index, self.len())?;
        let gate_type = value.into_clifford_gate_type()?;
        ffi::gates::gates_clifford_string_set_gate_at(self.inner.pin_mut(), idx, gate_type)?;
        Ok(())
    }

    /// Overwrites a slice of Cliffords specified with Python slice semantics.
    ///
    /// Single-gate values (`&str`, [`GateData`], 1-qubit [`Tableau`]) are broadcast over the
    /// slice; [`CliffordString`] and [`PauliString`] values must match the slice length.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut s = CliffordString::new(5)?;
    /// s.set_slice(None, None, Some(2), &CliffordString::from_text("X,Y,Z")?)?;
    /// assert_eq!(s.to_string(), "X,I,Y,I,Z");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn set_slice<V: CliffordSliceValue>(
        &mut self,
        start: Option<isize>,
        stop: Option<isize>,
        step: Option<isize>,
        value: V,
    ) -> Result<(), StimError> {
        let (s, st, n) = normalize_slice(start, stop, step, self.len())?;
        value.write_to_slice(self, s, st, n)
    }

    /// Returns an iterator over the [`GateData`] of each qubit in order.
    pub fn iter(&self) -> CliffordStringIter<'_> {
        CliffordStringIter {
            source: self,
            index: 0,
            len: self.len(),
        }
    }

    /// Returns this [`CliffordString`] raised to an integer power (negative powers invert).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let p: CliffordString = "I,X,H,S,C_XYZ".parse()?;
    /// assert_eq!(p.pow(2).to_string(), "I,I,I,Z,C_ZYX");
    /// assert_eq!(p.pow(-1).to_string(), "I,X,H,S_DAG,C_ZYX");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn pow(&self, power: i64) -> Self {
        Self::from_inner(ffi::gates::gates_clifford_string_pow(self.as_ref(), power))
    }

    /// Mutates this [`CliffordString`] into itself raised to an integer power.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut p: CliffordString = "I,X,H,S,C_XYZ".parse()?;
    /// p.ipow(3);
    /// assert_eq!(p.to_string(), "I,X,H,S_DAG,I");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn ipow(&mut self, power: i64) {
        ffi::gates::gates_clifford_string_ipow(self.inner.pin_mut(), power);
    }

    /// Concatenates `self` and `rhs` (tensor product).
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let a: CliffordString = "I,X,H".parse()?;
    /// let b: CliffordString = "Y,S".parse()?;
    /// assert_eq!(a.concat(&b)?.to_string(), "I,X,H,Y,S");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn concat(&self, rhs: &Self) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::gates::gates_clifford_string_add(
            self.as_ref(),
            rhs.as_ref(),
        )?))
    }

    /// Mutates `self` by concatenating `rhs` onto the end.
    pub fn concat_assign(&mut self, rhs: &Self) -> Result<(), StimError> {
        ffi::gates::gates_clifford_string_iadd(self.inner.pin_mut(), rhs.as_ref())?;
        Ok(())
    }

    /// Pairwise multiplies two [`CliffordString`]s, padding the shorter one with identities.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let a: CliffordString = "S,X,X".parse()?;
    /// let b: CliffordString = "S,Z,H,Z".parse()?;
    /// assert_eq!(a.checked_mul(&b)?.to_string(), "Z,Y,SQRT_Y,Z");
    /// assert_eq!((&a * &b).to_string(), "Z,Y,SQRT_Y,Z");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn checked_mul(&self, rhs: &Self) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::gates::gates_clifford_string_mul(
            self.as_ref(),
            rhs.as_ref(),
        )?))
    }

    /// In-place pairwise multiplication with `rhs`, extending with identities if `rhs` is longer.
    pub fn checked_mul_assign(&mut self, rhs: &Self) -> Result<(), StimError> {
        ffi::gates::gates_clifford_string_imul(self.inner.pin_mut(), rhs.as_ref())?;
        Ok(())
    }

    /// Repeats this [`CliffordString`] `repetitions` times.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let c: CliffordString = "I,X,H".parse()?;
    /// assert_eq!(c.repeat(2)?.to_string(), "I,X,H,I,X,H");
    /// assert_eq!(c.repeat(0)?.to_string(), "");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn repeat(&self, repetitions: usize) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::gates::gates_clifford_string_repeat(
            self.as_ref(),
            repetitions,
        )?))
    }

    /// Mutates `self` by repeating its contents `repetitions` times.
    pub fn repeat_assign(&mut self, repetitions: usize) -> Result<(), StimError> {
        ffi::gates::gates_clifford_string_irepeat(self.inner.pin_mut(), repetitions)?;
        Ok(())
    }

    /// Returns what each Clifford in the string conjugates an `X` input into: `(paulis, signs)`.
    ///
    /// `paulis` always has positive sign; `signs[k]` is `true` iff qubit `k` maps `X` to a
    /// negated Pauli.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let (paulis, signs) = CliffordString::from_text("I,Y,H,S")?.x_outputs();
    /// assert_eq!(paulis, "+XXZY".parse()?);
    /// assert_eq!(signs, vec![false, true, false, false]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn x_outputs(&self) -> (PauliString, Vec<bool>) {
        let mut raw_signs = Vec::new();
        let paulis = PauliString::from_inner(ffi::gates::gates_clifford_string_x_outputs(
            self.as_ref(),
            false,
            &mut raw_signs,
        ));
        (paulis, bool_vec_from_u8(raw_signs))
    }

    /// Like [`CliffordString::x_outputs`], but returns the sign bits little-endian bit-packed
    /// into bytes (length `ceil(len / 8)`).
    pub fn x_outputs_bit_packed(&self) -> (PauliString, Vec<u8>) {
        let mut raw_signs = Vec::new();
        let paulis = PauliString::from_inner(ffi::gates::gates_clifford_string_x_outputs(
            self.as_ref(),
            true,
            &mut raw_signs,
        ));
        (paulis, raw_signs)
    }

    /// Returns what each Clifford in the string conjugates a `Y` input into: `(paulis, signs)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let (paulis, signs) = CliffordString::from_text("I,X,H,S")?.y_outputs();
    /// assert_eq!(paulis, "+YYYX".parse()?);
    /// assert_eq!(signs, vec![false, true, true, true]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn y_outputs(&self) -> (PauliString, Vec<bool>) {
        let mut raw_signs = Vec::new();
        let paulis = PauliString::from_inner(ffi::gates::gates_clifford_string_y_outputs(
            self.as_ref(),
            false,
            &mut raw_signs,
        ));
        (paulis, bool_vec_from_u8(raw_signs))
    }

    /// Like [`CliffordString::y_outputs`], but returns the sign bits little-endian bit-packed
    /// into bytes (length `ceil(len / 8)`).
    pub fn y_outputs_bit_packed(&self) -> (PauliString, Vec<u8>) {
        let mut raw_signs = Vec::new();
        let paulis = PauliString::from_inner(ffi::gates::gates_clifford_string_y_outputs(
            self.as_ref(),
            true,
            &mut raw_signs,
        ));
        (paulis, raw_signs)
    }

    /// Returns what each Clifford in the string conjugates a `Z` input into: `(paulis, signs)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let (paulis, signs) = CliffordString::from_text("I,Y,H,S")?.z_outputs();
    /// assert_eq!(paulis, "+ZZXZ".parse()?);
    /// assert_eq!(signs, vec![false, true, false, false]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn z_outputs(&self) -> (PauliString, Vec<bool>) {
        let mut raw_signs = Vec::new();
        let paulis = PauliString::from_inner(ffi::gates::gates_clifford_string_z_outputs(
            self.as_ref(),
            false,
            &mut raw_signs,
        ));
        (paulis, bool_vec_from_u8(raw_signs))
    }

    /// Like [`CliffordString::z_outputs`], but returns the sign bits little-endian bit-packed
    /// into bytes (length `ceil(len / 8)`).
    pub fn z_outputs_bit_packed(&self) -> (PauliString, Vec<u8>) {
        let mut raw_signs = Vec::new();
        let paulis = PauliString::from_inner(ffi::gates::gates_clifford_string_z_outputs(
            self.as_ref(),
            true,
            &mut raw_signs,
        ));
        (paulis, raw_signs)
    }
}

/// Iterator over the single-qubit [`GateData`] entries of a [`CliffordString`].
pub struct CliffordStringIter<'a> {
    source: &'a CliffordString,
    index: usize,
    len: usize,
}

impl Iterator for CliffordStringIter<'_> {
    type Item = GateData;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.len {
            return None;
        }
        let gate_type = ffi::gates::gates_clifford_string_gate_at(self.source.as_ref(), self.index)
            .expect("iterator index is in bounds");
        self.index += 1;
        Some(GateData::from_gate_type(gate_type))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.len - self.index;
        (rem, Some(rem))
    }
}

impl ExactSizeIterator for CliffordStringIter<'_> {}

impl<'a> IntoIterator for &'a CliffordString {
    type Item = GateData;
    type IntoIter = CliffordStringIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl FromStr for CliffordString {
    type Err = StimError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::from_text(text)
    }
}

impl From<&PauliString> for CliffordString {
    fn from(pauli_string: &PauliString) -> Self {
        Self::from_pauli_string(pauli_string)
    }
}

impl TryFrom<&Circuit> for CliffordString {
    type Error = StimError;

    fn try_from(circuit: &Circuit) -> Result<Self, Self::Error> {
        Self::from_circuit(circuit)
    }
}

impl Add<&CliffordString> for &CliffordString {
    type Output = CliffordString;

    fn add(self, rhs: &CliffordString) -> CliffordString {
        self.concat(rhs)
            .expect("CliffordString concatenation failed")
    }
}

impl Add<CliffordString> for CliffordString {
    type Output = CliffordString;

    fn add(self, rhs: CliffordString) -> CliffordString {
        (&self).add(&rhs)
    }
}

impl Add<&CliffordString> for CliffordString {
    type Output = CliffordString;

    fn add(self, rhs: &CliffordString) -> CliffordString {
        (&self).add(rhs)
    }
}

impl Add<CliffordString> for &CliffordString {
    type Output = CliffordString;

    fn add(self, rhs: CliffordString) -> CliffordString {
        self.add(&rhs)
    }
}

impl AddAssign<&CliffordString> for CliffordString {
    fn add_assign(&mut self, rhs: &CliffordString) {
        self.concat_assign(rhs)
            .expect("CliffordString concatenation failed");
    }
}

impl AddAssign<CliffordString> for CliffordString {
    fn add_assign(&mut self, rhs: CliffordString) {
        *self += &rhs;
    }
}

impl Mul<&CliffordString> for &CliffordString {
    type Output = CliffordString;

    fn mul(self, rhs: &CliffordString) -> CliffordString {
        self.checked_mul(rhs)
            .expect("CliffordString multiplication failed")
    }
}

impl Mul<CliffordString> for CliffordString {
    type Output = CliffordString;

    fn mul(self, rhs: CliffordString) -> CliffordString {
        self.checked_mul(&rhs)
            .expect("CliffordString multiplication failed")
    }
}

impl Mul<&CliffordString> for CliffordString {
    type Output = CliffordString;

    fn mul(self, rhs: &CliffordString) -> CliffordString {
        self.checked_mul(rhs)
            .expect("CliffordString multiplication failed")
    }
}

impl Mul<CliffordString> for &CliffordString {
    type Output = CliffordString;

    fn mul(self, rhs: CliffordString) -> CliffordString {
        self.checked_mul(&rhs)
            .expect("CliffordString multiplication failed")
    }
}

impl MulAssign<&CliffordString> for CliffordString {
    fn mul_assign(&mut self, rhs: &CliffordString) {
        self.checked_mul_assign(rhs)
            .expect("CliffordString multiplication failed");
    }
}

impl MulAssign<CliffordString> for CliffordString {
    fn mul_assign(&mut self, rhs: CliffordString) {
        *self *= &rhs;
    }
}

impl Mul<usize> for &CliffordString {
    type Output = CliffordString;

    fn mul(self, repetitions: usize) -> CliffordString {
        self.repeat(repetitions)
            .expect("CliffordString repetition failed")
    }
}

impl Mul<usize> for CliffordString {
    type Output = CliffordString;

    fn mul(self, repetitions: usize) -> CliffordString {
        self.repeat(repetitions)
            .expect("CliffordString repetition failed")
    }
}

impl Mul<&CliffordString> for usize {
    type Output = CliffordString;

    fn mul(self, rhs: &CliffordString) -> CliffordString {
        rhs.repeat(self).expect("CliffordString repetition failed")
    }
}

impl Mul<CliffordString> for usize {
    type Output = CliffordString;

    fn mul(self, rhs: CliffordString) -> CliffordString {
        rhs.repeat(self).expect("CliffordString repetition failed")
    }
}

impl MulAssign<usize> for CliffordString {
    fn mul_assign(&mut self, repetitions: usize) {
        self.repeat_assign(repetitions)
            .expect("CliffordString repetition failed");
    }
}

impl Clone for CliffordString {
    fn clone(&self) -> Self {
        Self::from_inner(ffi::clifford_string_clone(self.as_ref()))
    }
}

impl PartialEq for CliffordString {
    fn eq(&self, other: &Self) -> bool {
        ffi::clifford_string_eq(self.as_ref(), other.as_ref())
    }
}

impl Eq for CliffordString {}

impl fmt::Display for CliffordString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&ffi::clifford_string_str(self.as_ref()))
    }
}

impl fmt::Debug for CliffordString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CliffordString({:?})", self.to_string())
    }
}
