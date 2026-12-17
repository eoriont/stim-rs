use crate::ffi;
use crate::ffi::pauli as pffi;
use crate::util::{bool_vec_from_u8, to_usize};
use crate::{Circuit, CircuitInstruction, StimError, Tableau};
use cxx::UniquePtr;
use std::collections::HashMap;
use std::fmt;
use std::ops::{Add, AddAssign, Bound, Div, DivAssign, Mul, MulAssign, Neg, RangeBounds};
use std::str::FromStr;

/// The phase/sign of a [`PauliString`]: `+1`, `-1`, `+i`, or `-i`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PauliSign {
    /// `+1` (`(1.0, 0.0)`).
    #[default]
    PlusOne,
    /// `-1` (`(-1.0, 0.0)`).
    MinusOne,
    /// `+i` (`(0.0, 1.0)`).
    PlusI,
    /// `-i` (`(0.0, -1.0)`).
    MinusI,
}

impl PauliSign {
    /// Constructs a `PauliSign` from `(negative, imaginary)` sign bits.
    pub const fn from_bits(negative: bool, imag: bool) -> Self {
        match (negative, imag) {
            (false, false) => Self::PlusOne,
            (true, false) => Self::MinusOne,
            (false, true) => Self::PlusI,
            (true, true) => Self::MinusI,
        }
    }

    /// Returns `true` if the sign has a negative factor (`-1` or `-i`).
    pub const fn is_negative(self) -> bool {
        matches!(self, Self::MinusOne | Self::MinusI)
    }

    /// Returns `true` if the sign is imaginary (`+i` or `-i`).
    pub const fn is_imaginary(self) -> bool {
        matches!(self, Self::PlusI | Self::MinusI)
    }

    /// Returns the sign as a `(real, imag)` complex pair.
    pub const fn to_complex(self) -> (f32, f32) {
        match self {
            Self::PlusOne => (1.0, 0.0),
            Self::MinusOne => (-1.0, 0.0),
            Self::PlusI => (0.0, 1.0),
            Self::MinusI => (0.0, -1.0),
        }
    }

    /// Parses a `(real, imag)` complex unit (`+1`, `-1`, `+i`, `-i`) into a `PauliSign`.
    ///
    /// Returns [`StimError::InvalidArgument`] for any other complex value.
    pub fn from_complex(re: f32, im: f32) -> Result<Self, StimError> {
        if re == 1.0 && im == 0.0 {
            Ok(Self::PlusOne)
        } else if re == -1.0 && im == 0.0 {
            Ok(Self::MinusOne)
        } else if re == 0.0 && im == 1.0 {
            Ok(Self::PlusI)
        } else if re == 0.0 && im == -1.0 {
            Ok(Self::MinusI)
        } else {
            Err(StimError::InvalidArgument(format!(
                "phase ({re}, {im}) not in [(1, 0), (-1, 0), (0, 1), (0, -1)]"
            )))
        }
    }

    const fn quarter_turns(self) -> u8 {
        match self {
            Self::PlusOne => 0,
            Self::PlusI => 1,
            Self::MinusOne => 2,
            Self::MinusI => 3,
        }
    }

    const fn from_quarter_turns(q: u8) -> Self {
        match q & 3 {
            0 => Self::PlusOne,
            1 => Self::PlusI,
            2 => Self::MinusOne,
            _ => Self::MinusI,
        }
    }
}

impl fmt::Display for PauliSign {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PlusOne => f.write_str("+1"),
            Self::MinusOne => f.write_str("-1"),
            Self::PlusI => f.write_str("+i"),
            Self::MinusI => f.write_str("-i"),
        }
    }
}

impl Neg for PauliSign {
    type Output = Self;

    fn neg(self) -> Self {
        Self::from_bits(!self.is_negative(), self.is_imaginary())
    }
}

impl Mul for PauliSign {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self {
        Self::from_quarter_turns(self.quarter_turns().wrapping_add(rhs.quarter_turns()))
    }
}

impl Div for PauliSign {
    type Output = Self;

    fn div(self, rhs: Self) -> Self {
        Self::from_quarter_turns(self.quarter_turns().wrapping_sub(rhs.quarter_turns()))
    }
}

impl From<PauliSign> for (f32, f32) {
    fn from(sign: PauliSign) -> Self {
        sign.to_complex()
    }
}

impl TryFrom<(f32, f32)> for PauliSign {
    type Error = StimError;

    fn try_from((re, im): (f32, f32)) -> Result<Self, Self::Error> {
        Self::from_complex(re, im)
    }
}

impl TryFrom<i32> for PauliSign {
    type Error = StimError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::PlusOne),
            -1 => Ok(Self::MinusOne),
            _ => Err(StimError::InvalidArgument(format!(
                "integer sign must be 1 or -1, got {value}"
            ))),
        }
    }
}

/// Options for [`PauliString::iter_all`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PauliStringIterOptions {
    /// Minimum number of non-identity terms in each yielded Pauli string (default `0`).
    pub min_weight: usize,
    /// Optional maximum number of non-identity terms (default `None`, meaning `num_qubits`).
    ///
    /// A negative value produces an empty iterator, matching `stim.PauliString.iter_all`.
    pub max_weight: Option<isize>,
    /// String containing the non-identity Paulis allowed (`'X'`, `'Y'`, `'Z'`; default `"XYZ"`).
    pub allowed_paulis: String,
}

impl Default for PauliStringIterOptions {
    fn default() -> Self {
        Self {
            min_weight: 0,
            max_weight: None,
            allowed_paulis: "XYZ".to_string(),
        }
    }
}

/// Iterates over all [`PauliString`]s matching specified weight and Pauli-type constraints.
///
/// Mirrors `stim.PauliStringIterator`. Created via [`PauliString::iter_all`].
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let iter = PauliString::iter_all(
///     2,
///     PauliStringIterOptions {
///         min_weight: 1,
///         max_weight: Some(1),
///         allowed_paulis: "XZ".to_string(),
///     },
/// )
/// .unwrap();
/// let strings: Vec<String> = iter.map(|p| p.to_string()).collect();
/// assert_eq!(strings, vec!["+X_", "+Z_", "+_X", "+_Z"]);
/// ```
pub struct PauliStringIterator {
    inner: UniquePtr<pffi::PauliStringIteratorHandle>,
}

impl PauliStringIterator {
    fn from_inner(inner: UniquePtr<pffi::PauliStringIteratorHandle>) -> Self {
        assert!(
            !inner.is_null(),
            "PauliStringIterator handle unexpectedly null (internal bug)"
        );
        Self { inner }
    }

    /// Resets the iterator back to the beginning.
    pub fn restart(&mut self) {
        pffi::pauli_iter_restart(self.inner.pin_mut());
    }
}

impl Clone for PauliStringIterator {
    fn clone(&self) -> Self {
        Self::from_inner(pffi::pauli_iter_clone(&self.inner))
    }
}

impl fmt::Debug for PauliStringIterator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PauliStringIterator")
            .finish_non_exhaustive()
    }
}

impl Iterator for PauliStringIterator {
    type Item = PauliString;

    fn next(&mut self) -> Option<Self::Item> {
        let ptr = pffi::pauli_iter_next(self.inner.pin_mut());
        if ptr.is_null() {
            None
        } else {
            Some(PauliString::from_inner(ptr))
        }
    }
}

fn char_to_pauli_init(c: char) -> Result<u8, StimError> {
    match c {
        '_' | 'I' => Ok(0),
        'X' | 'x' => Ok(1),
        'Y' | 'y' => Ok(2),
        'Z' | 'z' => Ok(3),
        _ => Err(StimError::InvalidArgument(format!(
            "Don't know how to convert {c:?} into a pauli. Expected one of '_', 'I', 'X', 'Y', 'Z'."
        ))),
    }
}

fn char_to_pauli_set(c: char) -> Result<u8, StimError> {
    match c {
        '_' | 'I' => Ok(0),
        'X' => Ok(1),
        'Y' => Ok(2),
        'Z' => Ok(3),
        _ => Err(StimError::InvalidArgument(format!(
            "Expected new_pauli in [0, 1, 2, 3, '_', 'I', 'X', 'Y', 'Z'], got {c:?}"
        ))),
    }
}

fn normalize_python_slice(
    len: usize,
    start: Option<isize>,
    stop: Option<isize>,
    step: Option<isize>,
) -> Result<(i64, i64, usize), StimError> {
    let step_val = step.unwrap_or(1) as i128;
    if step_val == 0 {
        return Err(StimError::InvalidArgument(
            "slice step cannot be zero".into(),
        ));
    }
    let len_i = len as i128;
    if step_val > 0 {
        let s = match start {
            None => 0,
            Some(v) => {
                let mut x = v as i128;
                if x < 0 {
                    x += len_i;
                }
                x.clamp(0, len_i)
            }
        };
        let e = match stop {
            None => len_i,
            Some(v) => {
                let mut x = v as i128;
                if x < 0 {
                    x += len_i;
                }
                x.clamp(0, len_i)
            }
        };
        if e <= s {
            Ok((0, 1, 0))
        } else {
            let slice_len = ((e - s - 1) / step_val + 1) as usize;
            let eff_step = if slice_len <= 1 { 1 } else { step_val as i64 };
            Ok((s as i64, eff_step, slice_len))
        }
    } else {
        let s = match start {
            None => len_i - 1,
            Some(v) => {
                let mut x = v as i128;
                if x < 0 {
                    x += len_i;
                }
                x.clamp(-1, len_i - 1)
            }
        };
        let e = match stop {
            None => -1,
            Some(v) => {
                let mut x = v as i128;
                if x < 0 {
                    x += len_i;
                }
                x.clamp(-1, len_i - 1)
            }
        };
        if e >= s {
            Ok((0, -1, 0))
        } else {
            let slice_len = ((s - e - 1) / (-step_val) + 1) as usize;
            let eff_step = if slice_len <= 1 { -1 } else { step_val as i64 };
            Ok((s as i64, eff_step, slice_len))
        }
    }
}

/// A signed Pauli product such as `+X_YZ` or `-iZZ`. Mirrors `stim.PauliString`.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let xx: PauliString = "XX".parse().unwrap();
/// let yy: PauliString = "YY".parse().unwrap();
/// assert_eq!(&xx * &yy, "-ZZ".parse().unwrap());
/// assert_eq!(PauliString::new(5).unwrap().to_string(), "+_____");
/// ```
pub struct PauliString {
    pub(crate) inner: UniquePtr<ffi::PauliStringHandle>,
}

impl PauliString {
    #[allow(dead_code)]
    pub(crate) fn from_inner(inner: UniquePtr<ffi::PauliStringHandle>) -> Self {
        assert!(
            !inner.is_null(),
            "PauliString handle unexpectedly null (internal bug)"
        );
        Self { inner }
    }

    #[allow(dead_code)]
    pub(crate) fn as_ref(&self) -> &ffi::PauliStringHandle {
        &self.inner
    }

    /// Returns the number of qubits.
    pub fn len(&self) -> usize {
        ffi::pauli_string_len(self.as_ref())
    }

    /// Returns true if this acts on zero qubits.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Creates an empty (0-qubit, `+1` sign) Pauli string.
    pub fn empty() -> Self {
        Self::new(0).expect("allocating empty PauliString cannot fail")
    }

    /// Creates an identity `PauliString` over the given number of qubits.
    pub fn new(num_qubits: usize) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::pauli_string_identity(num_qubits)?))
    }

    /// Parses a `PauliString` from dense (e.g. `"-iX_YZ"`) or sparse (e.g. `"-X2*Y6"`) text.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let p = PauliString::from_text("-X2*Y6").unwrap();
    /// assert_eq!(p.to_string(), "-__X___Y");
    /// ```
    pub fn from_text(text: &str) -> Result<Self, StimError> {
        text.parse()
    }

    /// Creates a `PauliString` from a slice of Pauli integers using the encoding `0=I, 1=X, 2=Y, 3=Z`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let p = PauliString::from_paulis(&[0, 1, 3, 2]).unwrap();
    /// assert_eq!(p.to_string(), "+_XZY");
    /// ```
    pub fn from_paulis(paulis: &[u8]) -> Result<Self, StimError> {
        Ok(Self::from_inner(pffi::pauli_from_paulis(paulis)?))
    }

    /// Creates a `PauliString` from single-qubit Pauli characters (`'_'`, `'I'`, `'X'`, `'Y'`, `'Z'`).
    pub fn from_chars(paulis: &[char]) -> Result<Self, StimError> {
        let mut encoded = Vec::with_capacity(paulis.len());
        for &c in paulis {
            encoded.push(char_to_pauli_init(c)?);
        }
        Self::from_paulis(&encoded)
    }

    /// Creates a `PauliString` from `(qubit_index, pauli)` entries where `pauli` is `0=I, 1=X, 2=Y, 3=Z`.
    ///
    /// Mirrors `stim.PauliString({0: "X", 2: "Y"})`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let p = PauliString::from_qubit_map([(0, 1), (2, 2), (3, 1)]).unwrap();
    /// assert_eq!(p.to_string(), "+X_YX");
    /// ```
    pub fn from_qubit_map<I>(entries: I) -> Result<Self, StimError>
    where
        I: IntoIterator<Item = (usize, u8)>,
    {
        let mut items = Vec::new();
        let mut max_index: Option<usize> = None;
        for (idx, pauli) in entries {
            if pauli > 3 {
                return Err(StimError::InvalidArgument(format!(
                    "Don't know how to convert {pauli} into a pauli. Expected 0, 1, 2, or 3."
                )));
            }
            max_index = Some(max_index.map_or(idx, |m| m.max(idx)));
            items.push((idx, pauli));
        }
        let Some(max_idx) = max_index else {
            return Ok(Self::empty());
        };
        let len = max_idx
            .checked_add(1)
            .ok_or_else(|| StimError::InvalidArgument("qubit index overflow".into()))?;
        let mut dense = vec![0u8; len];
        for (idx, pauli) in items {
            dense[idx] = pauli;
        }
        Self::from_paulis(&dense)
    }

    /// Creates a `PauliString` from `(pauli, qubit_indices)` groups where `pauli` is `0=I, 1=X, 2=Y, 3=Z`.
    ///
    /// Mirrors `stim.PauliString({"X": [1], "Y": [4], "Z": [0, 3]})`. Returns an error if two
    /// different non-identity Paulis target the same qubit index.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let p = PauliString::from_pauli_groups([
    ///     (1, vec![1]),
    ///     (2, vec![4]),
    ///     (3, vec![0, 3]),
    /// ])
    /// .unwrap();
    /// assert_eq!(p.to_string(), "+ZX_ZY");
    /// ```
    pub fn from_pauli_groups<I, J>(groups: I) -> Result<Self, StimError>
    where
        I: IntoIterator<Item = (u8, J)>,
        J: IntoIterator<Item = usize>,
    {
        let mut used_non_identity: HashMap<usize, u8> = HashMap::new();
        let mut items: Vec<(usize, u8)> = Vec::new();
        let mut max_index: Option<usize> = None;

        for (pauli, indices) in groups {
            for idx in indices {
                if pauli > 3 {
                    return Err(StimError::InvalidArgument(format!(
                        "Don't know how to convert {pauli} into a pauli. Expected 0, 1, 2, or 3."
                    )));
                }
                max_index = Some(max_index.map_or(idx, |m| m.max(idx)));
                if pauli == 0 {
                    if !used_non_identity.contains_key(&idx) {
                        items.push((idx, 0));
                    }
                } else if let Some(&prev) = used_non_identity.get(&idx) {
                    if prev != pauli {
                        return Err(StimError::InvalidArgument(format!(
                            "More than one Pauli definition uses the same qubit index: {idx}"
                        )));
                    }
                } else {
                    used_non_identity.insert(idx, pauli);
                    items.push((idx, pauli));
                }
            }
        }
        let Some(max_idx) = max_index else {
            return Ok(Self::empty());
        };
        let len = max_idx
            .checked_add(1)
            .ok_or_else(|| StimError::InvalidArgument("qubit index overflow".into()))?;
        let mut dense = vec![0u8; len];
        for (idx, pauli) in items {
            dense[idx] = pauli;
        }
        Self::from_paulis(&dense)
    }

    /// Samples a uniformly random Pauli string over `num_qubits` qubits.
    ///
    /// If `allow_imaginary` is `false`, the sign is chosen uniformly from `{+1, -1}`.
    /// If `allow_imaginary` is `true`, the sign is chosen uniformly from `{+1, -1, +i, -i}`.
    /// Pass `seed: Some(s)` for reproducible sampling.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let p = PauliString::random(5, false, Some(42)).unwrap();
    /// assert_eq!(p.len(), 5);
    /// assert!(!p.sign().is_imaginary());
    /// ```
    pub fn random(
        num_qubits: usize,
        allow_imaginary: bool,
        seed: Option<u64>,
    ) -> Result<Self, StimError> {
        let (seed_val, use_seed) = match seed {
            Some(s) => (s, true),
            None => (0, false),
        };
        Ok(Self::from_inner(pffi::pauli_random(
            num_qubits,
            allow_imaginary,
            seed_val,
            use_seed,
        )?))
    }

    /// Returns an independent copy of this `PauliString`.
    pub fn copy(&self) -> Self {
        self.clone()
    }

    /// Returns the sign/phase of this `PauliString` (`+1`, `-1`, `+i`, or `-i`).
    pub fn sign(&self) -> PauliSign {
        let bits = pffi::pauli_sign(self.as_ref());
        PauliSign::from_bits(bits.negative, bits.imag)
    }

    /// Returns the sign/phase as a `(real, imag)` complex pair.
    pub fn sign_complex(&self) -> (f32, f32) {
        self.sign().to_complex()
    }

    /// Sets the sign/phase of this `PauliString`.
    pub fn set_sign(&mut self, sign: PauliSign) {
        pffi::pauli_set_sign(
            self.inner.pin_mut(),
            sign.is_negative(),
            sign.is_imaginary(),
        );
    }

    /// Sets the sign/phase from a `(real, imag)` complex unit (`+1`, `-1`, `+i`, or `-i`).
    pub fn set_sign_complex(&mut self, re: f32, im: f32) -> Result<(), StimError> {
        let sign = PauliSign::from_complex(re, im)?;
        self.set_sign(sign);
        Ok(())
    }

    /// Returns the number of non-identity Pauli terms in this `PauliString`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let p: PauliString = "-XXX___XXYZ".parse().unwrap();
    /// assert_eq!(p.weight(), 7);
    /// ```
    pub fn weight(&self) -> usize {
        pffi::pauli_weight(self.as_ref())
    }

    /// Returns the Pauli at `index` using the encoding `0=I, 1=X, 2=Y, 3=Z`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let p: PauliString = "_XYZ".parse().unwrap();
    /// assert_eq!(p.get(0).unwrap(), 0);
    /// assert_eq!(p.get(1).unwrap(), 1);
    /// assert_eq!(p.get(2).unwrap(), 2);
    /// assert_eq!(p.get(3).unwrap(), 3);
    /// ```
    pub fn get(&self, index: usize) -> Result<u8, StimError> {
        let idx = i64::try_from(index)
            .map_err(|_| StimError::InvalidArgument("index out of range".into()))?;
        Ok(pffi::pauli_get_item(self.as_ref(), idx)?)
    }

    /// Returns the Pauli at `index`, supporting Python-style negative indexing (e.g. `-1` for the last qubit).
    pub fn get_signed(&self, index: isize) -> Result<u8, StimError> {
        Ok(pffi::pauli_get_item(self.as_ref(), index as i64)?)
    }

    /// Sets the Pauli at `index` using the encoding `0=I, 1=X, 2=Y, 3=Z`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut p = PauliString::new(4).unwrap();
    /// p.set(2, 1).unwrap();
    /// assert_eq!(p.to_string(), "+__X_");
    /// ```
    pub fn set(&mut self, index: usize, pauli: u8) -> Result<(), StimError> {
        let idx = i64::try_from(index)
            .map_err(|_| StimError::InvalidArgument("index out of range".into()))?;
        pffi::pauli_set_item(self.inner.pin_mut(), idx, pauli)?;
        Ok(())
    }

    /// Sets the Pauli at `index` (supporting negative indexing) using `0=I, 1=X, 2=Y, 3=Z`.
    pub fn set_signed(&mut self, index: isize, pauli: u8) -> Result<(), StimError> {
        pffi::pauli_set_item(self.inner.pin_mut(), index as i64, pauli)?;
        Ok(())
    }

    /// Sets the Pauli at `index` using a character from `{'_', 'I', 'X', 'Y', 'Z'}`.
    pub fn set_char(&mut self, index: usize, pauli: char) -> Result<(), StimError> {
        let code = char_to_pauli_set(pauli)?;
        self.set(index, code)
    }

    /// Sets the Pauli at `index` (supporting negative indexing) using a character from `{'_', 'I', 'X', 'Y', 'Z'}`.
    pub fn set_char_signed(&mut self, index: isize, pauli: char) -> Result<(), StimError> {
        let code = char_to_pauli_set(pauli)?;
        self.set_signed(index, code)
    }

    /// Returns a slice of this `PauliString` using Python slice semantics `(start, stop, step)`.
    ///
    /// The returned `PauliString` always has positive sign (`+1`).
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let p: PauliString = "_XYZ".parse().unwrap();
    /// assert_eq!(p.slice(None, Some(2), None).unwrap().to_string(), "+_X");
    /// assert_eq!(p.slice(None, None, Some(-1)).unwrap().to_string(), "+ZYX_");
    /// ```
    pub fn slice(
        &self,
        start: Option<isize>,
        stop: Option<isize>,
        step: Option<isize>,
    ) -> Result<Self, StimError> {
        let (s, st, slen) = normalize_python_slice(self.len(), start, stop, step)?;
        Ok(Self::from_inner(pffi::pauli_get_slice(
            self.as_ref(),
            s,
            st,
            slen,
        )?))
    }

    /// Returns a contiguous sub-slice of this `PauliString` for a Rust range (e.g. `1..3` or `..2`).
    ///
    /// The returned `PauliString` always has positive sign (`+1`).
    pub fn slice_range<R: RangeBounds<usize>>(&self, range: R) -> Result<Self, StimError> {
        let len = self.len();
        let start = match range.start_bound() {
            Bound::Included(&s) => s,
            Bound::Excluded(&s) => s
                .checked_add(1)
                .ok_or_else(|| StimError::InvalidArgument("slice start overflow".into()))?,
            Bound::Unbounded => 0,
        };
        let end = match range.end_bound() {
            Bound::Included(&e) => e
                .checked_add(1)
                .ok_or_else(|| StimError::InvalidArgument("slice end overflow".into()))?,
            Bound::Excluded(&e) => e,
            Bound::Unbounded => len,
        };
        if start > end || end > len {
            return Err(StimError::InvalidArgument(format!(
                "slice range {start}..{end} out of bounds for length {len}"
            )));
        }
        let slice_len = end - start;
        let start_i64 = i64::try_from(start)
            .map_err(|_| StimError::InvalidArgument("slice start out of range".into()))?;
        Ok(Self::from_inner(pffi::pauli_get_slice(
            self.as_ref(),
            start_i64,
            1,
            slice_len,
        )?))
    }

    /// Returns ascending qubit indices whose Pauli term is in `included_paulis`.
    ///
    /// `included_paulis` may contain any combination of `'I'`, `'_'`, `'X'`, `'x'`, `'Y'`, `'y'`, `'Z'`, `'z'`.
    /// Pass `"XYZ"` to get all non-identity Pauli indices.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let p: PauliString = "_____X___Y____Z___".parse().unwrap();
    /// assert_eq!(p.pauli_indices("XYZ").unwrap(), vec![5, 9, 14]);
    /// assert_eq!(p.pauli_indices("XZ").unwrap(), vec![5, 14]);
    /// ```
    pub fn pauli_indices(&self, included_paulis: &str) -> Result<Vec<usize>, StimError> {
        let raw = pffi::pauli_indices(self.as_ref(), included_paulis)?;
        let mut out = Vec::with_capacity(raw.len());
        for q in raw {
            out.push(to_usize(q)?);
        }
        Ok(out)
    }

    /// Returns `true` if `self` and `other` commute, or `false` if they anticommute.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let xx: PauliString = "XX".parse().unwrap();
    /// assert!(xx.commutes(&"ZZ".parse().unwrap()));
    /// assert!(!xx.commutes(&"XZ".parse().unwrap()));
    /// ```
    pub fn commutes(&self, other: &Self) -> bool {
        pffi::pauli_commutes(self.as_ref(), other.as_ref())
    }

    /// Deprecated in upstream Stim in favor of `*`; returns `(PauliSign::PlusOne, self * other)`.
    pub fn extended_product(&self, other: &Self) -> (PauliSign, Self) {
        (PauliSign::PlusOne, self.mul_pauli_string(other))
    }

    /// Returns the tensor product (concatenation) of `self` and `rhs`, multiplying their signs.
    pub fn tensor(&self, rhs: &Self) -> Result<Self, StimError> {
        Ok(Self::from_inner(pffi::pauli_add(
            self.as_ref(),
            rhs.as_ref(),
        )?))
    }

    /// Appends `rhs` onto `self` in place (in-place tensor product).
    pub fn tensor_assign(&mut self, rhs: &Self) -> Result<(), StimError> {
        pffi::pauli_iadd(self.inner.pin_mut(), rhs.as_ref())?;
        Ok(())
    }

    /// Right-multiplies `self` by `rhs` term-by-term, extending the shorter string with identities.
    pub fn mul_pauli_string(&self, rhs: &Self) -> Self {
        Self::from_inner(pffi::pauli_mul(self.as_ref(), rhs.as_ref()))
    }

    /// In-place right-multiplies `self` by `rhs` term-by-term.
    pub fn mul_pauli_string_assign(&mut self, rhs: &Self) {
        pffi::pauli_imul(self.inner.pin_mut(), rhs.as_ref());
    }

    /// Multiplies the sign of `self` by `sign`.
    pub fn mul_sign(&self, sign: PauliSign) -> Self {
        let (re, im) = sign.to_complex();
        Self::from_inner(
            pffi::pauli_mul_phase(self.as_ref(), re, im)
                .expect("PauliSign is always a valid complex unit"),
        )
    }

    /// In-place multiplies the sign of `self` by `sign`.
    pub fn mul_sign_assign(&mut self, sign: PauliSign) {
        let (re, im) = sign.to_complex();
        pffi::pauli_imul_phase(self.inner.pin_mut(), re, im)
            .expect("PauliSign is always a valid complex unit");
    }

    /// Multiplies the sign of `self` by a complex unit `(re, im)` in `{+1, -1, +i, -i}`.
    pub fn mul_complex(&self, re: f32, im: f32) -> Result<Self, StimError> {
        Ok(Self::from_inner(pffi::pauli_mul_phase(
            self.as_ref(),
            re,
            im,
        )?))
    }

    /// In-place multiplies the sign of `self` by a complex unit `(re, im)` in `{+1, -1, +i, -i}`.
    pub fn mul_complex_assign(&mut self, re: f32, im: f32) -> Result<(), StimError> {
        pffi::pauli_imul_phase(self.inner.pin_mut(), re, im)?;
        Ok(())
    }

    /// Divides the sign of `self` by `sign`.
    pub fn div_sign(&self, sign: PauliSign) -> Self {
        let (re, im) = sign.to_complex();
        Self::from_inner(
            pffi::pauli_div_phase(self.as_ref(), re, im)
                .expect("PauliSign is always a valid complex unit"),
        )
    }

    /// In-place divides the sign of `self` by `sign`.
    pub fn div_sign_assign(&mut self, sign: PauliSign) {
        let (re, im) = sign.to_complex();
        pffi::pauli_idiv_phase(self.inner.pin_mut(), re, im)
            .expect("PauliSign is always a valid complex unit");
    }

    /// Divides the sign of `self` by a complex unit `(re, im)` in `{+1, -1, +i, -i}`.
    pub fn div_complex(&self, re: f32, im: f32) -> Result<Self, StimError> {
        Ok(Self::from_inner(pffi::pauli_div_phase(
            self.as_ref(),
            re,
            im,
        )?))
    }

    /// In-place divides the sign of `self` by a complex unit `(re, im)` in `{+1, -1, +i, -i}`.
    pub fn div_complex_assign(&mut self, re: f32, im: f32) -> Result<(), StimError> {
        pffi::pauli_idiv_phase(self.inner.pin_mut(), re, im)?;
        Ok(())
    }

    /// Raises `self` to the `count`-th tensor power (repeats the Pauli string `count` times,
    /// raising its sign to the `count`-th power).
    pub fn repeat(&self, count: usize) -> Result<Self, StimError> {
        Ok(Self::from_inner(pffi::pauli_mul_repeat(
            self.as_ref(),
            count,
        )?))
    }

    /// In-place raises `self` to the `count`-th tensor power.
    pub fn repeat_assign(&mut self, count: usize) -> Result<(), StimError> {
        pffi::pauli_imul_repeat(self.inner.pin_mut(), count)?;
        Ok(())
    }

    /// Converts this `PauliString` into an equivalent [`Tableau`] (global phase is discarded).
    ///
    /// # Panics
    /// Panics if the tableau (quadratic in the length) can't fit in memory; use
    /// [`PauliString::try_to_tableau`] to get an error instead.
    pub fn to_tableau(&self) -> Tableau {
        self.try_to_tableau()
            .unwrap_or_else(|e| panic!("PauliString::to_tableau: {e}"))
    }

    /// Converts this `PauliString` into an equivalent [`Tableau`], returning an error if the
    /// tableau would be too large to allocate.
    pub fn try_to_tableau(&self) -> Result<Tableau, StimError> {
        Ok(Tableau::from_inner(pffi::pauli_to_tableau(self.as_ref())?))
    }

    /// Decomposes this `PauliString` into unpacked `(xs, zs)` boolean vectors (`I=00, X=10, Y=11, Z=01`).
    ///
    /// Mirrors `stim.PauliString.to_numpy(bit_packed=False)`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let (xs, zs) = PauliString::from_text("_XYZ").unwrap().to_numpy();
    /// assert_eq!(xs, vec![false, true, true, false]);
    /// assert_eq!(zs, vec![false, false, true, true]);
    /// ```
    pub fn to_numpy(&self) -> (Vec<bool>, Vec<bool>) {
        let bits = pffi::pauli_to_numpy(self.as_ref(), false);
        (bool_vec_from_u8(bits.xs), bool_vec_from_u8(bits.zs))
    }

    /// Decomposes this `PauliString` into little-endian bit-packed `(xs, zs)` byte vectors.
    ///
    /// Mirrors `stim.PauliString.to_numpy(bit_packed=True)`.
    pub fn to_numpy_bit_packed(&self) -> (Vec<u8>, Vec<u8>) {
        let bits = pffi::pauli_to_numpy(self.as_ref(), true);
        (bits.xs, bits.zs)
    }

    /// Creates a `PauliString` from unpacked `(xs, zs)` boolean bit vectors and a sign.
    ///
    /// Mirrors `stim.PauliString.from_numpy(xs=..., zs=..., sign=...)`.
    pub fn from_numpy(xs: &[bool], zs: &[bool], sign: PauliSign) -> Result<Self, StimError> {
        let xs_u8: Vec<u8> = xs.iter().map(|&b| u8::from(b)).collect();
        let zs_u8: Vec<u8> = zs.iter().map(|&b| u8::from(b)).collect();
        Ok(Self::from_inner(pffi::pauli_from_numpy_bool(
            &xs_u8,
            &zs_u8,
            sign.is_negative(),
            sign.is_imaginary(),
        )?))
    }

    /// Creates a `PauliString` from little-endian bit-packed `(xs, zs)` byte slices, qubit count, and sign.
    ///
    /// Mirrors `stim.PauliString.from_numpy(xs=..., zs=..., num_qubits=..., sign=...)`.
    pub fn from_numpy_bit_packed(
        xs: &[u8],
        zs: &[u8],
        num_qubits: usize,
        sign: PauliSign,
    ) -> Result<Self, StimError> {
        Ok(Self::from_inner(pffi::pauli_from_numpy_packed(
            xs,
            zs,
            num_qubits,
            sign.is_negative(),
            sign.is_imaginary(),
        )?))
    }

    /// Converts this `PauliString` into its `2^n x 2^n` unitary matrix of `(real, imag)` complex entries.
    ///
    /// `endian` must be `"little"` or `"big"`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let m = PauliString::from_text("Z").unwrap().to_unitary_matrix("little").unwrap();
    /// assert_eq!(m, vec![vec![(1.0, 0.0), (0.0, 0.0)], vec![(0.0, 0.0), (-1.0, 0.0)]]);
    /// ```
    pub fn to_unitary_matrix(
        &self,
        endian: impl AsRef<str>,
    ) -> Result<Vec<Vec<(f32, f32)>>, StimError> {
        let flat = pffi::pauli_to_unitary_matrix(self.as_ref(), endian.as_ref())?;
        let n = 1usize << self.len();
        let mut matrix = Vec::with_capacity(n);
        for row in 0..n {
            let mut row_vec = Vec::with_capacity(n);
            let base = row * n;
            for col in 0..n {
                let c = flat[base + col];
                row_vec.push((c.re, c.im));
            }
            matrix.push(row_vec);
        }
        Ok(matrix)
    }

    /// Creates a `PauliString` from a unitary matrix of `(real, imag)` complex entries.
    ///
    /// `endian` must be `"little"` or `"big"`. When `unsigned` is `true`, an arbitrary global unit
    /// phase is accepted and the resulting `PauliString` has `+1` sign.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let m = [
    ///     [(0.0, 1.0), (0.0, 0.0)],
    ///     [(0.0, 0.0), (0.0, -1.0)],
    /// ];
    /// let p = PauliString::from_unitary_matrix(&m, "little", false).unwrap();
    /// assert_eq!(p.to_string(), "+iZ");
    /// ```
    pub fn from_unitary_matrix<R: AsRef<[(f32, f32)]>>(
        matrix: &[R],
        endian: impl AsRef<str>,
        unsigned: bool,
    ) -> Result<Self, StimError> {
        let mut row_lengths = Vec::with_capacity(matrix.len());
        let mut total = 0usize;
        for row in matrix {
            let rlen = row.as_ref().len();
            total = total
                .checked_add(rlen)
                .ok_or_else(|| StimError::InvalidArgument("matrix size overflow".into()))?;
            row_lengths.push(rlen);
        }
        let mut data = Vec::with_capacity(total);
        for row in matrix {
            for &(re, im) in row.as_ref() {
                data.push(pffi::PauliComplexF32 { re, im });
            }
        }
        Ok(Self::from_inner(pffi::pauli_from_unitary_matrix(
            &data,
            &row_lengths,
            endian.as_ref(),
            unsigned,
        )?))
    }

    /// Returns the result of conjugating `self` by a Clifford `circuit` (forward in time).
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let p: PauliString = "_XYZ".parse().unwrap();
    /// let c = Circuit::from_text("C_XYZ 1 2 3").unwrap();
    /// assert_eq!(p.after(&c).unwrap().to_string(), "+_YZX");
    /// ```
    pub fn after(&self, circuit: &Circuit) -> Result<Self, StimError> {
        Ok(Self::from_inner(pffi::pauli_after_circuit(
            self.as_ref(),
            circuit.as_ref(),
        )?))
    }

    /// Returns the result of conjugating `self` by a single [`CircuitInstruction`] (forward in time).
    pub fn after_instruction(&self, instruction: &CircuitInstruction) -> Result<Self, StimError> {
        let raw = ffi::RawInstruction::from(instruction);
        Ok(Self::from_inner(pffi::pauli_after_instruction(
            self.as_ref(),
            &raw,
        )?))
    }

    /// Returns the result of conjugating `self` by a [`Tableau`] applied to `targets` (forward in time).
    pub fn after_tableau(&self, tableau: &Tableau, targets: &[usize]) -> Result<Self, StimError> {
        Ok(Self::from_inner(pffi::pauli_after_tableau(
            self.as_ref(),
            tableau.as_ref(),
            targets,
        )?))
    }

    /// Returns the result of anti-conjugating `self` by a Clifford `circuit` (backward in time).
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let p: PauliString = "_XYZ".parse().unwrap();
    /// let c = Circuit::from_text("C_XYZ 1 2 3").unwrap();
    /// assert_eq!(p.before(&c).unwrap().to_string(), "+_ZXY");
    /// ```
    pub fn before(&self, circuit: &Circuit) -> Result<Self, StimError> {
        Ok(Self::from_inner(pffi::pauli_before_circuit(
            self.as_ref(),
            circuit.as_ref(),
        )?))
    }

    /// Returns the result of anti-conjugating `self` by a single [`CircuitInstruction`] (backward in time).
    pub fn before_instruction(&self, instruction: &CircuitInstruction) -> Result<Self, StimError> {
        let raw = ffi::RawInstruction::from(instruction);
        Ok(Self::from_inner(pffi::pauli_before_instruction(
            self.as_ref(),
            &raw,
        )?))
    }

    /// Returns the result of anti-conjugating `self` by a [`Tableau`] applied to `targets` (backward in time).
    pub fn before_tableau(&self, tableau: &Tableau, targets: &[usize]) -> Result<Self, StimError> {
        Ok(Self::from_inner(pffi::pauli_before_tableau(
            self.as_ref(),
            tableau.as_ref(),
            targets,
        )?))
    }

    /// Returns a [`PauliStringIterator`] over all matching Pauli strings of length `num_qubits`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let all: Vec<PauliString> = PauliString::iter_all(1, PauliStringIterOptions::default())
    ///     .unwrap()
    ///     .collect();
    /// assert_eq!(all.len(), 4);
    /// ```
    pub fn iter_all(
        num_qubits: usize,
        options: PauliStringIterOptions,
    ) -> Result<PauliStringIterator, StimError> {
        let (has_max, max_val) = match options.max_weight {
            Some(v) => (true, v as i64),
            None => (false, 0),
        };
        Ok(PauliStringIterator::from_inner(pffi::pauli_iter_all(
            num_qubits,
            options.min_weight,
            has_max,
            max_val,
            &options.allowed_paulis,
        )?))
    }
}

impl Default for PauliString {
    fn default() -> Self {
        Self::empty()
    }
}

impl Clone for PauliString {
    fn clone(&self) -> Self {
        Self::from_inner(ffi::pauli_string_clone(self.as_ref()))
    }
}

impl PartialEq for PauliString {
    fn eq(&self, other: &Self) -> bool {
        ffi::pauli_string_eq(self.as_ref(), other.as_ref())
    }
}

impl Eq for PauliString {}

impl fmt::Display for PauliString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&ffi::pauli_string_str(self.as_ref()))
    }
}

impl fmt::Debug for PauliString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PauliString({:?})", self.to_string())
    }
}

impl FromStr for PauliString {
    type Err = StimError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self::from_inner(ffi::pauli_string_from_text(text)?))
    }
}

impl Neg for &PauliString {
    type Output = PauliString;

    fn neg(self) -> PauliString {
        PauliString::from_inner(pffi::pauli_neg(self.as_ref()))
    }
}

impl Neg for PauliString {
    type Output = PauliString;

    fn neg(self) -> PauliString {
        -&self
    }
}

impl Add<&PauliString> for &PauliString {
    type Output = PauliString;

    fn add(self, rhs: &PauliString) -> PauliString {
        self.tensor(rhs)
            .unwrap_or_else(|e| panic!("PauliString tensor product failed: {e}"))
    }
}

impl Add<PauliString> for PauliString {
    type Output = PauliString;

    fn add(self, rhs: PauliString) -> PauliString {
        &self + &rhs
    }
}

impl Add<&PauliString> for PauliString {
    type Output = PauliString;

    fn add(self, rhs: &PauliString) -> PauliString {
        &self + rhs
    }
}

impl Add<PauliString> for &PauliString {
    type Output = PauliString;

    fn add(self, rhs: PauliString) -> PauliString {
        self + &rhs
    }
}

impl AddAssign<&PauliString> for PauliString {
    fn add_assign(&mut self, rhs: &PauliString) {
        self.tensor_assign(rhs)
            .unwrap_or_else(|e| panic!("PauliString in-place tensor product failed: {e}"));
    }
}

impl AddAssign<PauliString> for PauliString {
    fn add_assign(&mut self, rhs: PauliString) {
        *self += &rhs;
    }
}

impl Mul<&PauliString> for &PauliString {
    type Output = PauliString;

    fn mul(self, rhs: &PauliString) -> PauliString {
        self.mul_pauli_string(rhs)
    }
}

impl Mul<PauliString> for PauliString {
    type Output = PauliString;

    fn mul(self, rhs: PauliString) -> PauliString {
        self.mul_pauli_string(&rhs)
    }
}

impl Mul<&PauliString> for PauliString {
    type Output = PauliString;

    fn mul(self, rhs: &PauliString) -> PauliString {
        self.mul_pauli_string(rhs)
    }
}

impl Mul<PauliString> for &PauliString {
    type Output = PauliString;

    fn mul(self, rhs: PauliString) -> PauliString {
        self.mul_pauli_string(&rhs)
    }
}

impl MulAssign<&PauliString> for PauliString {
    fn mul_assign(&mut self, rhs: &PauliString) {
        self.mul_pauli_string_assign(rhs);
    }
}

impl MulAssign<PauliString> for PauliString {
    fn mul_assign(&mut self, rhs: PauliString) {
        self.mul_pauli_string_assign(&rhs);
    }
}

impl Mul<PauliSign> for &PauliString {
    type Output = PauliString;

    fn mul(self, rhs: PauliSign) -> PauliString {
        self.mul_sign(rhs)
    }
}

impl Mul<PauliSign> for PauliString {
    type Output = PauliString;

    fn mul(self, rhs: PauliSign) -> PauliString {
        self.mul_sign(rhs)
    }
}

impl Mul<&PauliString> for PauliSign {
    type Output = PauliString;

    fn mul(self, rhs: &PauliString) -> PauliString {
        rhs.mul_sign(self)
    }
}

impl Mul<PauliString> for PauliSign {
    type Output = PauliString;

    fn mul(self, rhs: PauliString) -> PauliString {
        rhs.mul_sign(self)
    }
}

impl MulAssign<PauliSign> for PauliString {
    fn mul_assign(&mut self, rhs: PauliSign) {
        self.mul_sign_assign(rhs);
    }
}

impl Mul<usize> for &PauliString {
    type Output = PauliString;

    fn mul(self, rhs: usize) -> PauliString {
        self.repeat(rhs)
            .unwrap_or_else(|e| panic!("PauliString tensor power failed: {e}"))
    }
}

impl Mul<usize> for PauliString {
    type Output = PauliString;

    fn mul(self, rhs: usize) -> PauliString {
        self.repeat(rhs)
            .unwrap_or_else(|e| panic!("PauliString tensor power failed: {e}"))
    }
}

impl Mul<&PauliString> for usize {
    type Output = PauliString;

    fn mul(self, rhs: &PauliString) -> PauliString {
        rhs * self
    }
}

impl Mul<PauliString> for usize {
    type Output = PauliString;

    fn mul(self, rhs: PauliString) -> PauliString {
        rhs * self
    }
}

impl MulAssign<usize> for PauliString {
    fn mul_assign(&mut self, rhs: usize) {
        self.repeat_assign(rhs)
            .unwrap_or_else(|e| panic!("PauliString in-place tensor power failed: {e}"));
    }
}

impl Div<PauliSign> for &PauliString {
    type Output = PauliString;

    fn div(self, rhs: PauliSign) -> PauliString {
        self.div_sign(rhs)
    }
}

impl Div<PauliSign> for PauliString {
    type Output = PauliString;

    fn div(self, rhs: PauliSign) -> PauliString {
        self.div_sign(rhs)
    }
}

impl DivAssign<PauliSign> for PauliString {
    fn div_assign(&mut self, rhs: PauliSign) {
        self.div_sign_assign(rhs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GateTarget;

    #[test]
    fn to_tableau_outputs_and_roundtrip() -> Result<(), StimError> {
        let p: PauliString = "XZ_Y".parse()?;
        let t = p.to_tableau();
        assert_eq!(
            PauliString::from_inner(pffi::pauli_test_tableau_x_output(t.as_ref(), 0)?),
            "+X___".parse()?
        );
        assert_eq!(
            PauliString::from_inner(pffi::pauli_test_tableau_x_output(t.as_ref(), 1)?),
            "-_X__".parse()?
        );
        assert_eq!(
            PauliString::from_inner(pffi::pauli_test_tableau_x_output(t.as_ref(), 2)?),
            "+__X_".parse()?
        );
        assert_eq!(
            PauliString::from_inner(pffi::pauli_test_tableau_x_output(t.as_ref(), 3)?),
            "-___X".parse()?
        );
        assert_eq!(
            PauliString::from_inner(pffi::pauli_test_tableau_z_output(t.as_ref(), 0)?),
            "-Z___".parse()?
        );
        assert_eq!(
            PauliString::from_inner(pffi::pauli_test_tableau_z_output(t.as_ref(), 1)?),
            "+_Z__".parse()?
        );
        assert_eq!(
            PauliString::from_inner(pffi::pauli_test_tableau_z_output(t.as_ref(), 2)?),
            "+__Z_".parse()?
        );
        assert_eq!(
            PauliString::from_inner(pffi::pauli_test_tableau_z_output(t.as_ref(), 3)?),
            "-___Z".parse()?
        );

        let mut p_rand = PauliString::random(32, false, Some(12345))?;
        p_rand.set_sign(PauliSign::PlusOne);
        let rt = PauliString::from_inner(pffi::pauli_test_tableau_to_pauli_string(
            p_rand.to_tableau().as_ref(),
        )?);
        assert_eq!(p_rand, rt);
        Ok(())
    }

    #[test]
    fn before_after_instruction_and_tableau() -> Result<(), StimError> {
        let before: PauliString = "XXXYYYZZZ".parse()?;
        let after: PauliString = "XYXYZYXZZ".parse()?;

        let inst = CircuitInstruction {
            name: "C_XYZ".to_string(),
            targets: vec![
                GateTarget::qubit(1)?,
                GateTarget::qubit(4)?,
                GateTarget::qubit(6)?,
            ],
            args: vec![],
            tag: String::new(),
        };
        let tab = Tableau::from_inner(pffi::pauli_test_tableau_from_named_gate("C_XYZ")?);

        assert_eq!(before.after_instruction(&inst)?, after);
        assert_eq!(before.after_tableau(&tab, &[1, 4, 6])?, after);
        assert_eq!(after.before_instruction(&inst)?, before);
        assert_eq!(after.before_tableau(&tab, &[1, 4, 6])?, before);

        // Examples from stim.pyi docstrings
        let p: PauliString = "_XYZ".parse()?;
        let h1 = CircuitInstruction {
            name: "H".to_string(),
            targets: vec![GateTarget::qubit(1)?],
            args: vec![],
            tag: String::new(),
        };
        assert_eq!(p.after_instruction(&h1)?, "+_ZYZ".parse()?);
        assert_eq!(p.before_instruction(&h1)?, "+_ZYZ".parse()?);

        let cz = Tableau::from_inner(pffi::pauli_test_tableau_from_named_gate("CZ")?);
        assert_eq!(p.after_tableau(&cz, &[0, 1])?, "+ZXYZ".parse()?);
        assert_eq!(p.before_tableau(&cz, &[0, 1])?, "+ZXYZ".parse()?);

        // Imaginary sign is preserved across instruction and tableau conjugation.
        let ip: PauliString = "i_XYZ".parse()?;
        assert_eq!(ip.after_instruction(&h1)?, "+i_ZYZ".parse()?);
        assert_eq!(ip.before_tableau(&cz, &[0, 1])?, "+iZXYZ".parse()?);

        // Invalid tableau targets and invalid instruction must return Err.
        assert!(p.after_tableau(&cz, &[0]).is_err());
        assert!(p.after_tableau(&cz, &[0, 10]).is_err());
        assert!(p.before_tableau(&Tableau::new(0)?, &[]).is_err());

        let bad_inst = CircuitInstruction {
            name: "X_ERROR".to_string(),
            targets: vec![GateTarget::qubit(0)?],
            args: vec![0.1],
            tag: String::new(),
        };
        assert!(p.after_instruction(&bad_inst).is_err());
        assert!(p.before_instruction(&bad_inst).is_err());

        let bad_gate = CircuitInstruction {
            name: "NOT_A_GATE".to_string(),
            targets: vec![GateTarget::qubit(0)?],
            args: vec![],
            tag: String::new(),
        };
        assert!(p.after_instruction(&bad_gate).is_err());
        Ok(())
    }
}
