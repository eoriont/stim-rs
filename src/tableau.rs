use crate::bit_table::BitTable;
use crate::circuit::Circuit;
use crate::ffi;
use crate::pauli_string::PauliString;
use crate::util::parse_endian;
use crate::StimError;
use cxx::UniquePtr;
use std::fmt;
use std::ops::{Add, AddAssign, Mul};

/// Options controlling conversion between a [`Circuit`] and a [`Tableau`] via
/// [`Circuit::to_tableau`] or [`Tableau::from_circuit`].
///
/// Mirrors the keyword arguments of `stim.Circuit.to_tableau` and `stim.Tableau.from_circuit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ToTableauOptions {
    /// When true, noise operations in the circuit are skipped instead of returning an error.
    pub ignore_noise: bool,
    /// When true, measurement operations in the circuit are skipped instead of returning an error.
    pub ignore_measurement: bool,
    /// When true, reset operations in the circuit are skipped instead of returning an error.
    pub ignore_reset: bool,
}

/// The six bit tables and sign vectors encoding a [`Tableau`], corresponding to the four
/// Aaronson-Gottesman quadrants (`x2x`, `x2z`, `z2x`, `z2z`) and X/Z sign vectors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableauNumpy {
    /// `n x n` table where entry `(i, j)` is true iff `tableau.x_output_pauli(i, j)` is X or Y.
    pub x2x: BitTable,
    /// `n x n` table where entry `(i, j)` is true iff `tableau.x_output_pauli(i, j)` is Z or Y.
    pub x2z: BitTable,
    /// `n x n` table where entry `(i, j)` is true iff `tableau.z_output_pauli(i, j)` is X or Y.
    pub z2x: BitTable,
    /// `n x n` table where entry `(i, j)` is true iff `tableau.z_output_pauli(i, j)` is Z or Y.
    pub z2z: BitTable,
    /// Sign bits for X generator outputs (`false` for `+1`, `true` for `-1`).
    pub x_signs: Vec<bool>,
    /// Sign bits for Z generator outputs (`false` for `+1`, `true` for `-1`).
    pub z_signs: Vec<bool>,
}

/// Bit-packed form of [`TableauNumpy`], where `x_signs` and `z_signs` are packed in little-endian
/// bit order (8 bits per byte, padded with zero bits).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableauNumpyBitPacked {
    /// `n x n` bit-packed table where entry `(i, j)` is true iff `tableau.x_output_pauli(i, j)` is X or Y.
    pub x2x: BitTable,
    /// `n x n` bit-packed table where entry `(i, j)` is true iff `tableau.x_output_pauli(i, j)` is Z or Y.
    pub x2z: BitTable,
    /// `n x n` bit-packed table where entry `(i, j)` is true iff `tableau.z_output_pauli(i, j)` is X or Y.
    pub z2x: BitTable,
    /// `n x n` bit-packed table where entry `(i, j)` is true iff `tableau.z_output_pauli(i, j)` is Z or Y.
    pub z2z: BitTable,
    /// Little-endian bit-packed sign bits for X generator outputs (`ceil(n / 8)` bytes).
    pub x_signs: Vec<u8>,
    /// Little-endian bit-packed sign bits for Z generator outputs (`ceil(n / 8)` bytes).
    pub z_signs: Vec<u8>,
}

/// Iterates over all stabilizer tableaus of a specified size. Mirrors `stim.TableauIterator`.
///
/// Cloning (or iterating `&TableauIterator` via `IntoIterator`) produces an independent iterator
/// starting at the same position, matching Python's `TableauIterator.__iter__`.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let iter = Tableau::iter_all(1, false).unwrap();
/// assert_eq!(iter.count(), 24);
/// ```
pub struct TableauIterator {
    inner: UniquePtr<ffi::tableau::TableauIteratorHandle>,
}

impl TableauIterator {
    fn from_inner(inner: UniquePtr<ffi::tableau::TableauIteratorHandle>) -> Self {
        assert!(
            !inner.is_null(),
            "TableauIterator handle unexpectedly null (internal bug)"
        );
        Self { inner }
    }
}

impl Clone for TableauIterator {
    fn clone(&self) -> Self {
        Self::from_inner(ffi::tableau::tableau_iter_clone(&self.inner))
    }
}

impl Iterator for TableauIterator {
    type Item = Tableau;

    fn next(&mut self) -> Option<Self::Item> {
        let ptr = ffi::tableau::tableau_iter_next(self.inner.pin_mut());
        if ptr.is_null() {
            None
        } else {
            Some(Tableau::from_inner(ptr))
        }
    }
}

impl IntoIterator for &TableauIterator {
    type Item = Tableau;
    type IntoIter = TableauIterator;

    fn into_iter(self) -> Self::IntoIter {
        self.clone()
    }
}

impl fmt::Debug for TableauIterator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TableauIterator").finish_non_exhaustive()
    }
}

fn pack_bool_slice(bits: &[bool]) -> Vec<u8> {
    let mut out = vec![0u8; bits.len().div_ceil(8)];
    for (i, &b) in bits.iter().enumerate() {
        if b {
            out[i / 8] |= 1u8 << (i % 8);
        }
    }
    out
}

fn unpack_bool_vec(bytes: &[u8], n: usize) -> Vec<bool> {
    (0..n).map(|i| (bytes[i / 8] >> (i % 8)) & 1 != 0).collect()
}

fn build_pauli_list(items: &[PauliString]) -> UniquePtr<ffi::tableau::TableauPauliListHandle> {
    let mut list = ffi::tableau::tableau_pauli_list_new();
    for p in items {
        ffi::tableau::tableau_pauli_list_push(list.pin_mut(), p.as_ref());
    }
    list
}

fn check_quadrant_shape(table: &BitTable, n: usize, name: &str) -> Result<(), StimError> {
    if table.rows() != n || table.cols() != n {
        return Err(StimError::InvalidArgument(format!(
            "{name} had shape ({}, {}) instead of ({n}, {n})",
            table.rows(),
            table.cols()
        )));
    }
    Ok(())
}

/// A stabilizer tableau describing a Clifford operation. Mirrors `stim.Tableau`.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let h = Tableau::from_named_gate("H").unwrap();
/// assert_eq!(h.x_output(0).unwrap(), "+Z".parse().unwrap());
/// assert_eq!(h.z_output(0).unwrap(), "+X".parse().unwrap());
/// ```
pub struct Tableau {
    pub(crate) inner: UniquePtr<ffi::TableauHandle>,
}

impl Tableau {
    #[allow(dead_code)]
    pub(crate) fn from_inner(inner: UniquePtr<ffi::TableauHandle>) -> Self {
        assert!(
            !inner.is_null(),
            "Tableau handle unexpectedly null (internal bug)"
        );
        Self { inner }
    }

    #[allow(dead_code)]
    pub(crate) fn as_ref(&self) -> &ffi::TableauHandle {
        &self.inner
    }

    /// Returns the number of qubits operated on by the tableau.
    pub fn len(&self) -> usize {
        ffi::tableau_len(self.as_ref())
    }

    /// Returns true if this acts on zero qubits.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Creates an identity tableau over the given number of qubits.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let t = Tableau::new(3).unwrap();
    /// assert_eq!(t.len(), 3);
    /// assert_eq!(t.x_output(0).unwrap(), "+X__".parse().unwrap());
    /// ```
    pub fn new(num_qubits: usize) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::tableau_identity(num_qubits)?))
    }

    /// Returns an independent copy of the tableau.
    pub fn copy(&self) -> Self {
        self.clone()
    }

    /// Samples a uniformly random Clifford operation and returns its tableau.
    ///
    /// Pass `Some(seed)` for deterministic sampling (using Stim's salted RNG), or `None` for
    /// system entropy.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let t1 = Tableau::random(4, Some(42)).unwrap();
    /// let t2 = Tableau::random(4, Some(42)).unwrap();
    /// assert_eq!(t1, t2);
    /// assert_eq!(t1.len(), 4);
    /// ```
    pub fn random(num_qubits: usize, seed: Option<u64>) -> Result<Self, StimError> {
        let (seed_value, use_seed) = match seed {
            Some(v) => (v, true),
            None => (0, false),
        };
        Ok(Self::from_inner(ffi::tableau::tableau_random(
            num_qubits, seed_value, use_seed,
        )?))
    }

    /// Returns an iterator that iterates over all tableaus of the given size.
    ///
    /// When `unsigned` is `true`, only tableaus with all-positive column signs are yielded.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// assert_eq!(Tableau::iter_all(1, false).unwrap().count(), 24);
    /// assert_eq!(Tableau::iter_all(1, true).unwrap().count(), 6);
    /// ```
    pub fn iter_all(num_qubits: usize, unsigned: bool) -> Result<TableauIterator, StimError> {
        Ok(TableauIterator::from_inner(ffi::tableau::tableau_iter_all(
            num_qubits, unsigned,
        )?))
    }

    /// Returns the tableau of a named Clifford gate (such as `"H"`, `"S"`, `"CNOT"`).
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let s = Tableau::from_named_gate("S").unwrap();
    /// assert_eq!(s.x_output(0).unwrap(), "+Y".parse().unwrap());
    /// assert_eq!(s.z_output(0).unwrap(), "+Z".parse().unwrap());
    /// ```
    pub fn from_named_gate(name: &str) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::tableau::tableau_from_named_gate(
            name,
        )?))
    }

    /// Compiles a circuit into an equivalent stabilizer tableau.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let c = Circuit::from_text("H 0\nCNOT 0 1").unwrap();
    /// let t = Tableau::from_circuit(&c, ToTableauOptions::default()).unwrap();
    /// assert_eq!(t.z_output(0).unwrap(), "+XX".parse().unwrap());
    /// assert_eq!(t.z_output(1).unwrap(), "+ZZ".parse().unwrap());
    /// ```
    pub fn from_circuit(circuit: &Circuit, options: ToTableauOptions) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::tableau::tableau_from_circuit(
            circuit.as_ref(),
            options.ignore_noise,
            options.ignore_measurement,
            options.ignore_reset,
        )?))
    }

    /// Creates a tableau from the given conjugated outputs for each X and Z generator.
    ///
    /// Verifies that lengths match, signs are real, and commutation relations are preserved.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let t = Tableau::from_conjugated_generators(
    ///     &["+Z".parse().unwrap()],
    ///     &["+X".parse().unwrap()],
    /// ).unwrap();
    /// assert_eq!(t, Tableau::from_named_gate("H").unwrap());
    /// ```
    pub fn from_conjugated_generators(
        xs: &[PauliString],
        zs: &[PauliString],
    ) -> Result<Self, StimError> {
        let xs_list = build_pauli_list(xs);
        let zs_list = build_pauli_list(zs);
        Ok(Self::from_inner(
            ffi::tableau::tableau_from_conjugated_generators(&xs_list, &zs_list)?,
        ))
    }

    /// Creates a tableau representing a state with the given stabilizers.
    ///
    /// Guarantees that `result.z_output(k)` equals the `k`-th independent stabilizer.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let t = Tableau::from_stabilizers(
    ///     &["XX".parse().unwrap(), "ZZ".parse().unwrap()],
    ///     false,
    ///     false,
    /// ).unwrap();
    /// assert_eq!(t.z_output(0).unwrap(), "+XX".parse().unwrap());
    /// assert_eq!(t.z_output(1).unwrap(), "+ZZ".parse().unwrap());
    /// ```
    pub fn from_stabilizers(
        stabilizers: &[PauliString],
        allow_redundant: bool,
        allow_underconstrained: bool,
    ) -> Result<Self, StimError> {
        let list = build_pauli_list(stabilizers);
        Ok(Self::from_inner(ffi::tableau::tableau_from_stabilizers(
            &list,
            allow_redundant,
            allow_underconstrained,
        )?))
    }

    /// Creates a tableau from the unitary matrix of a Clifford operation.
    ///
    /// Each entry is a `(real, imag)` complex amplitude pair. `endian` must be `"little"` or `"big"`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let s = Tableau::from_unitary_matrix(
    ///     &[[(1.0, 0.0), (0.0, 0.0)], [(0.0, 0.0), (0.0, 1.0)]],
    ///     "little",
    /// ).unwrap();
    /// assert_eq!(s, Tableau::from_named_gate("S").unwrap());
    /// ```
    pub fn from_unitary_matrix<R: AsRef<[(f32, f32)]>>(
        matrix: &[R],
        endian: impl AsRef<str>,
    ) -> Result<Self, StimError> {
        let little_endian = parse_endian(endian.as_ref())?;
        let mut row_lengths = Vec::with_capacity(matrix.len());
        let total: usize = matrix.iter().map(|r| r.as_ref().len()).sum();
        let mut entries = Vec::with_capacity(total);
        for row in matrix {
            let slice = row.as_ref();
            row_lengths.push(slice.len());
            for &(re, im) in slice {
                entries.push(ffi::tableau::TableauComplexF32 { re, im });
            }
        }
        Ok(Self::from_inner(ffi::tableau::tableau_from_unitary_matrix(
            &row_lengths,
            &entries,
            little_endian,
        )?))
    }

    /// Creates a tableau representing the stabilizer state of the given state vector.
    ///
    /// Each entry is a `(real, imag)` complex amplitude pair. `endian` must be `"little"` or `"big"`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let s = 0.5_f32.sqrt();
    /// let t = Tableau::from_state_vector(&[(s, 0.0), (0.0, s)], "little").unwrap();
    /// assert_eq!(t.z_output(0).unwrap(), "+Y".parse().unwrap());
    /// ```
    pub fn from_state_vector(
        state_vector: &[(f32, f32)],
        endian: impl AsRef<str>,
    ) -> Result<Self, StimError> {
        let little_endian = parse_endian(endian.as_ref())?;
        let entries: Vec<ffi::tableau::TableauComplexF32> = state_vector
            .iter()
            .map(|&(re, im)| ffi::tableau::TableauComplexF32 { re, im })
            .collect();
        Ok(Self::from_inner(ffi::tableau::tableau_from_state_vector(
            &entries,
            little_endian,
        )?))
    }

    /// Creates a tableau from the four Aaronson-Gottesman quadrant [`BitTable`]s and optional
    /// boolean sign vectors.
    ///
    /// If `x_signs` or `z_signs` is `None`, the corresponding signs default to all-positive (`false`).
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let cnot = Tableau::from_named_gate("CNOT").unwrap();
    /// let np = cnot.to_numpy();
    /// let rebuilt = Tableau::from_numpy(
    ///     &np.x2x,
    ///     &np.x2z,
    ///     &np.z2x,
    ///     &np.z2z,
    ///     Some(&np.x_signs),
    ///     Some(&np.z_signs),
    /// ).unwrap();
    /// assert_eq!(rebuilt, cnot);
    /// ```
    pub fn from_numpy(
        x2x: &BitTable,
        x2z: &BitTable,
        z2x: &BitTable,
        z2z: &BitTable,
        x_signs: Option<&[bool]>,
        z_signs: Option<&[bool]>,
    ) -> Result<Self, StimError> {
        let n = x2x.rows();
        check_quadrant_shape(x2x, n, "x2x")?;
        check_quadrant_shape(x2z, n, "x2z")?;
        check_quadrant_shape(z2x, n, "z2x")?;
        check_quadrant_shape(z2z, n, "z2z")?;

        let packed_x = match x_signs {
            Some(bits) => {
                if bits.len() != n {
                    return Err(StimError::InvalidArgument(format!(
                        "x_signs had length {} instead of {n}",
                        bits.len()
                    )));
                }
                Some(pack_bool_slice(bits))
            }
            None => None,
        };
        let packed_z = match z_signs {
            Some(bits) => {
                if bits.len() != n {
                    return Err(StimError::InvalidArgument(format!(
                        "z_signs had length {} instead of {n}",
                        bits.len()
                    )));
                }
                Some(pack_bool_slice(bits))
            }
            None => None,
        };

        Self::from_numpy_bit_packed(x2x, x2z, z2x, z2z, packed_x.as_deref(), packed_z.as_deref())
    }

    /// Creates a tableau from the four quadrant [`BitTable`]s and optional little-endian bit-packed
    /// sign byte slices (`ceil(n / 8)` bytes each).
    pub fn from_numpy_bit_packed(
        x2x: &BitTable,
        x2z: &BitTable,
        z2x: &BitTable,
        z2z: &BitTable,
        x_signs: Option<&[u8]>,
        z_signs: Option<&[u8]>,
    ) -> Result<Self, StimError> {
        let n = x2x.rows();
        check_quadrant_shape(x2x, n, "x2x")?;
        check_quadrant_shape(x2z, n, "x2z")?;
        check_quadrant_shape(z2x, n, "z2x")?;
        check_quadrant_shape(z2z, n, "z2z")?;

        let expected_sign_bytes = n.div_ceil(8);
        if let Some(xs) = x_signs {
            if xs.len() != expected_sign_bytes {
                return Err(StimError::InvalidArgument(format!(
                    "x_signs had length {} instead of {expected_sign_bytes}",
                    xs.len()
                )));
            }
        }
        if let Some(zs) = z_signs {
            if zs.len() != expected_sign_bytes {
                return Err(StimError::InvalidArgument(format!(
                    "z_signs had length {} instead of {expected_sign_bytes}",
                    zs.len()
                )));
            }
        }

        Ok(Self::from_inner(ffi::tableau::tableau_from_numpy(
            n,
            x2x.as_bytes(),
            x2z.as_bytes(),
            z2x.as_bytes(),
            z2z.as_bytes(),
            x_signs.unwrap_or(&[]),
            x_signs.is_some(),
            z_signs.unwrap_or(&[]),
            z_signs.is_some(),
        )?))
    }

    /// Returns the tableau equivalent to applying `self` and then `second`.
    ///
    /// If `self` has unitary `C1` and `second` has unitary `C2`, then `self.then(second)` has
    /// unitary `C2 * C1`.
    pub fn then(&self, second: &Self) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::tableau::tableau_then(
            self.as_ref(),
            second.as_ref(),
        )?))
    }

    /// Returns the product of two tableaus (`self * rhs`), applying `rhs` and then `self`.
    ///
    /// Fails with [`StimError`] if `self.len() != rhs.len()`.
    pub fn checked_mul(&self, rhs: &Self) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::tableau::tableau_mul(
            self.as_ref(),
            rhs.as_ref(),
        )?))
    }

    /// Returns the direct sum (diagonal concatenation) of two tableaus.
    pub fn checked_add(&self, rhs: &Self) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::tableau::tableau_add(
            self.as_ref(),
            rhs.as_ref(),
        )?))
    }

    /// Performs an in-place direct sum (diagonal concatenation) with `rhs`.
    pub fn checked_add_assign(&mut self, rhs: &Self) -> Result<(), StimError> {
        ffi::tableau::tableau_add_assign(self.inner.pin_mut(), rhs.as_ref())?;
        Ok(())
    }

    /// Raises the tableau to an integer power (negative, zero, or positive) via repeated squaring.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let s = Tableau::from_named_gate("S").unwrap();
    /// assert_eq!(s.pow(0), Tableau::new(1).unwrap());
    /// assert_eq!(s.pow(2), Tableau::from_named_gate("Z").unwrap());
    /// assert_eq!(s.pow(-1), Tableau::from_named_gate("S_DAG").unwrap());
    /// ```
    pub fn pow(&self, exponent: i64) -> Self {
        Self::from_inner(
            ffi::tableau::tableau_pow(self.as_ref(), exponent)
                .expect("Tableau::pow failed unexpectedly"),
        )
    }

    /// Computes the inverse of the tableau.
    ///
    /// When `unsigned` is `true`, skips the `O(n^3)` sign computation and sets all output signs to
    /// positive (`+1`).
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let s = Tableau::from_named_gate("S").unwrap();
    /// assert_eq!(s.inverse(false), Tableau::from_named_gate("S_DAG").unwrap());
    /// ```
    pub fn inverse(&self, unsigned: bool) -> Self {
        Self::from_inner(
            ffi::tableau::tableau_inverse(self.as_ref(), unsigned)
                .expect("Tableau::inverse failed unexpectedly"),
        )
    }

    /// Conjugates `pauli_string` by this tableau (`C * P * C^-1`). Mirrors `Tableau.__call__`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let cnot = Tableau::from_named_gate("CNOT").unwrap();
    /// let p: PauliString = "XX".parse().unwrap();
    /// assert_eq!(cnot.call(&p).unwrap(), "+X_".parse().unwrap());
    /// ```
    pub fn call(&self, pauli_string: &PauliString) -> Result<PauliString, StimError> {
        Ok(PauliString::from_inner(ffi::tableau::tableau_call(
            self.as_ref(),
            pauli_string.as_ref(),
        )?))
    }

    /// Appends `gate`'s effect into this tableau on the given `targets`, mutating `self`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let cnot = Tableau::from_named_gate("CNOT").unwrap();
    /// let mut t = Tableau::new(2).unwrap();
    /// t.append(&cnot, &[0, 1]).unwrap();
    /// t.append(&cnot, &[1, 0]).unwrap();
    /// t.append(&cnot, &[0, 1]).unwrap();
    /// assert_eq!(t, Tableau::from_named_gate("SWAP").unwrap());
    /// ```
    pub fn append(&mut self, gate: &Self, targets: &[usize]) -> Result<(), StimError> {
        ffi::tableau::tableau_append(self.inner.pin_mut(), gate.as_ref(), targets)?;
        Ok(())
    }

    /// Prepends `gate`'s effect into this tableau on the given `targets`, mutating `self`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let mut t = Tableau::from_named_gate("H").unwrap();
    /// t.prepend(&Tableau::from_named_gate("X").unwrap(), &[0]).unwrap();
    /// assert_eq!(t, Tableau::from_named_gate("SQRT_Y_DAG").unwrap());
    /// ```
    pub fn prepend(&mut self, gate: &Self, targets: &[usize]) -> Result<(), StimError> {
        ffi::tableau::tableau_prepend(self.inner.pin_mut(), gate.as_ref(), targets)?;
        Ok(())
    }

    /// Synthesizes a [`Circuit`] implementing this tableau (or preparing its state).
    ///
    /// Supported methods:
    /// - `"elimination"`: implements the full Clifford operation using `H`, `S`, `CX`.
    /// - `"graph_state"`: prepares the tableau's state using `RX`, `CZ`, and single-qubit Cliffords.
    /// - `"mpp_state"`: prepares the tableau's state using `MPP` and Pauli feedback.
    /// - `"mpp_state_unsigned"`: prepares the tableau's state up to sign using `MPP`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let t = Tableau::random(4, Some(7)).unwrap();
    /// let c = t.to_circuit("elimination").unwrap();
    /// assert_eq!(Tableau::from_circuit(&c, ToTableauOptions::default()).unwrap(), t);
    /// ```
    pub fn to_circuit(&self, method: &str) -> Result<Circuit, StimError> {
        Ok(Circuit::from_inner(ffi::tableau::tableau_to_circuit(
            self.as_ref(),
            method,
        )?))
    }

    /// Returns a [`PauliString`] equivalent to this tableau, or an error if the tableau is not
    /// equivalent to a Pauli product.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let t = &Tableau::from_named_gate("Z").unwrap() + &Tableau::from_named_gate("X").unwrap();
    /// assert_eq!(t.to_pauli_string().unwrap(), "+ZX".parse().unwrap());
    /// ```
    pub fn to_pauli_string(&self) -> Result<PauliString, StimError> {
        Ok(PauliString::from_inner(
            ffi::tableau::tableau_to_pauli_string(self.as_ref())?,
        ))
    }

    /// Returns the stabilizer generators of the tableau (its Z outputs), optionally canonicalized.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let cnot = Tableau::from_named_gate("CNOT").unwrap();
    /// assert_eq!(
    ///     cnot.to_stabilizers(true),
    ///     vec!["+Z_".parse().unwrap(), "+_Z".parse().unwrap()],
    /// );
    /// ```
    pub fn to_stabilizers(&self, canonicalize: bool) -> Vec<PauliString> {
        let list = ffi::tableau::tableau_to_stabilizers(self.as_ref(), canonicalize)
            .expect("Tableau::to_stabilizers failed unexpectedly");
        let n = ffi::tableau::tableau_pauli_list_len(&list);
        (0..n)
            .map(|i| {
                PauliString::from_inner(
                    ffi::tableau::tableau_pauli_list_get(&list, i)
                        .expect("stabilizer index in range"),
                )
            })
            .collect()
    }

    /// Converts the tableau into a `2^n x 2^n` unitary matrix of `(real, imag)` complex pairs.
    ///
    /// `endian` must be `"little"` or `"big"`. Global phase is arbitrary.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let swap = Tableau::from_named_gate("SWAP").unwrap();
    /// let u = swap.to_unitary_matrix("big").unwrap();
    /// assert_eq!(u.len(), 4);
    /// assert_eq!(u[1][2], (1.0, 0.0));
    /// ```
    pub fn to_unitary_matrix(
        &self,
        endian: impl AsRef<str>,
    ) -> Result<Vec<Vec<(f32, f32)>>, StimError> {
        let little_endian = parse_endian(endian.as_ref())?;
        let flat = ffi::tableau::tableau_to_unitary_matrix(self.as_ref(), little_endian)?;
        let dim = 1usize << self.len();
        let mut out = Vec::with_capacity(dim);
        for row in 0..dim {
            let start = row * dim;
            out.push(
                flat[start..start + dim]
                    .iter()
                    .map(|c| (c.re, c.im))
                    .collect(),
            );
        }
        Ok(out)
    }

    /// Returns the length-`2^n` state vector produced by applying this tableau to `|0..0>`.
    ///
    /// Each entry is a `(real, imag)` complex pair. `endian` must be `"little"` or `"big"`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let x = Tableau::from_named_gate("X").unwrap();
    /// let i = Tableau::from_named_gate("I").unwrap();
    /// assert_eq!((&x + &i).to_state_vector("little").unwrap(), vec![(0.0, 0.0), (1.0, 0.0), (0.0, 0.0), (0.0, 0.0)]);
    /// ```
    pub fn to_state_vector(&self, endian: impl AsRef<str>) -> Result<Vec<(f32, f32)>, StimError> {
        let little_endian = parse_endian(endian.as_ref())?;
        let raw = ffi::tableau::tableau_to_state_vector(self.as_ref(), little_endian)?;
        Ok(raw.into_iter().map(|c| (c.re, c.im)).collect())
    }

    /// Decomposes the tableau into its four quadrant [`BitTable`]s and boolean sign vectors.
    pub fn to_numpy(&self) -> TableauNumpy {
        let packed = self.to_numpy_bit_packed();
        let n = self.len();
        TableauNumpy {
            x2x: packed.x2x,
            x2z: packed.x2z,
            z2x: packed.z2x,
            z2z: packed.z2z,
            x_signs: unpack_bool_vec(&packed.x_signs, n),
            z_signs: unpack_bool_vec(&packed.z_signs, n),
        }
    }

    /// Decomposes the tableau into its four quadrant [`BitTable`]s and bit-packed sign byte vectors.
    pub fn to_numpy_bit_packed(&self) -> TableauNumpyBitPacked {
        let raw = ffi::tableau::tableau_to_numpy(self.as_ref())
            .expect("Tableau::to_numpy failed unexpectedly");
        let n = raw.num_qubits;
        TableauNumpyBitPacked {
            x2x: BitTable::from_packed(n, n, raw.x2x).expect("valid packed x2x"),
            x2z: BitTable::from_packed(n, n, raw.x2z).expect("valid packed x2z"),
            z2x: BitTable::from_packed(n, n, raw.z2x).expect("valid packed z2x"),
            z2z: BitTable::from_packed(n, n, raw.z2z).expect("valid packed z2z"),
            x_signs: raw.x_signs,
            z_signs: raw.z_signs,
        }
    }

    /// Returns the result of conjugating Pauli `X` on `target` by this tableau.
    pub fn x_output(&self, target: usize) -> Result<PauliString, StimError> {
        Ok(PauliString::from_inner(ffi::tableau::tableau_x_output(
            self.as_ref(),
            target,
        )?))
    }

    /// Returns the result of conjugating Pauli `Y` on `target` by this tableau.
    pub fn y_output(&self, target: usize) -> Result<PauliString, StimError> {
        Ok(PauliString::from_inner(ffi::tableau::tableau_y_output(
            self.as_ref(),
            target,
        )?))
    }

    /// Returns the result of conjugating Pauli `Z` on `target` by this tableau.
    pub fn z_output(&self, target: usize) -> Result<PauliString, StimError> {
        Ok(PauliString::from_inner(ffi::tableau::tableau_z_output(
            self.as_ref(),
            target,
        )?))
    }

    /// Returns the sign (`+1` or `-1`) of conjugating the `X` generator on `target`.
    pub fn x_sign(&self, target: usize) -> Result<i8, StimError> {
        Ok(ffi::tableau::tableau_x_sign(self.as_ref(), target)?)
    }

    /// Returns the sign (`+1` or `-1`) of conjugating the `Y` generator on `target`.
    pub fn y_sign(&self, target: usize) -> Result<i8, StimError> {
        Ok(ffi::tableau::tableau_y_sign(self.as_ref(), target)?)
    }

    /// Returns the sign (`+1` or `-1`) of conjugating the `Z` generator on `target`.
    pub fn z_sign(&self, target: usize) -> Result<i8, StimError> {
        Ok(ffi::tableau::tableau_z_sign(self.as_ref(), target)?)
    }

    /// Constant-time lookup of the Pauli (`0=I, 1=X, 2=Y, 3=Z`) at `output_index` of `x_output(input_index)`.
    pub fn x_output_pauli(&self, input_index: usize, output_index: usize) -> Result<u8, StimError> {
        Ok(ffi::tableau::tableau_x_output_pauli(
            self.as_ref(),
            input_index,
            output_index,
        )?)
    }

    /// Constant-time lookup of the Pauli (`0=I, 1=X, 2=Y, 3=Z`) at `output_index` of `y_output(input_index)`.
    pub fn y_output_pauli(&self, input_index: usize, output_index: usize) -> Result<u8, StimError> {
        Ok(ffi::tableau::tableau_y_output_pauli(
            self.as_ref(),
            input_index,
            output_index,
        )?)
    }

    /// Constant-time lookup of the Pauli (`0=I, 1=X, 2=Y, 3=Z`) at `output_index` of `z_output(input_index)`.
    pub fn z_output_pauli(&self, input_index: usize, output_index: usize) -> Result<u8, StimError> {
        Ok(ffi::tableau::tableau_z_output_pauli(
            self.as_ref(),
            input_index,
            output_index,
        )?)
    }

    /// Constant-time lookup of the Pauli (`0=I, 1=X, 2=Y, 3=Z`) at `output_index` of
    /// `self.inverse(false).x_output(input_index)`.
    pub fn inverse_x_output_pauli(
        &self,
        input_index: usize,
        output_index: usize,
    ) -> Result<u8, StimError> {
        Ok(ffi::tableau::tableau_inverse_x_output_pauli(
            self.as_ref(),
            input_index,
            output_index,
        )?)
    }

    /// Constant-time lookup of the Pauli (`0=I, 1=X, 2=Y, 3=Z`) at `output_index` of
    /// `self.inverse(false).y_output(input_index)`.
    pub fn inverse_y_output_pauli(
        &self,
        input_index: usize,
        output_index: usize,
    ) -> Result<u8, StimError> {
        Ok(ffi::tableau::tableau_inverse_y_output_pauli(
            self.as_ref(),
            input_index,
            output_index,
        )?)
    }

    /// Constant-time lookup of the Pauli (`0=I, 1=X, 2=Y, 3=Z`) at `output_index` of
    /// `self.inverse(false).z_output(input_index)`.
    pub fn inverse_z_output_pauli(
        &self,
        input_index: usize,
        output_index: usize,
    ) -> Result<u8, StimError> {
        Ok(ffi::tableau::tableau_inverse_z_output_pauli(
            self.as_ref(),
            input_index,
            output_index,
        )?)
    }

    /// Conjugates the `X` generator on `input_index` by `self.inverse(unsigned)`.
    pub fn inverse_x_output(
        &self,
        input_index: usize,
        unsigned: bool,
    ) -> Result<PauliString, StimError> {
        Ok(PauliString::from_inner(
            ffi::tableau::tableau_inverse_x_output(self.as_ref(), input_index, unsigned)?,
        ))
    }

    /// Conjugates the `Y` generator on `input_index` by `self.inverse(unsigned)`.
    pub fn inverse_y_output(
        &self,
        input_index: usize,
        unsigned: bool,
    ) -> Result<PauliString, StimError> {
        Ok(PauliString::from_inner(
            ffi::tableau::tableau_inverse_y_output(self.as_ref(), input_index, unsigned)?,
        ))
    }

    /// Conjugates the `Z` generator on `input_index` by `self.inverse(unsigned)`.
    pub fn inverse_z_output(
        &self,
        input_index: usize,
        unsigned: bool,
    ) -> Result<PauliString, StimError> {
        Ok(PauliString::from_inner(
            ffi::tableau::tableau_inverse_z_output(self.as_ref(), input_index, unsigned)?,
        ))
    }
}

impl Clone for Tableau {
    fn clone(&self) -> Self {
        Self::from_inner(ffi::tableau_clone(self.as_ref()))
    }
}

impl PartialEq for Tableau {
    fn eq(&self, other: &Self) -> bool {
        ffi::tableau_eq(self.as_ref(), other.as_ref())
    }
}

impl Eq for Tableau {}

impl fmt::Display for Tableau {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&ffi::tableau_str(self.as_ref()))
    }
}

impl fmt::Debug for Tableau {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tableau({:?})", self.to_string())
    }
}

impl Add<&Tableau> for &Tableau {
    type Output = Tableau;

    fn add(self, rhs: &Tableau) -> Self::Output {
        self.checked_add(rhs)
            .expect("Tableau direct sum failed (qubit count overflow)")
    }
}

impl Add<Tableau> for Tableau {
    type Output = Tableau;

    fn add(self, rhs: Tableau) -> Self::Output {
        &self + &rhs
    }
}

impl Add<&Tableau> for Tableau {
    type Output = Tableau;

    fn add(self, rhs: &Tableau) -> Self::Output {
        &self + rhs
    }
}

impl Add<Tableau> for &Tableau {
    type Output = Tableau;

    fn add(self, rhs: Tableau) -> Self::Output {
        self + &rhs
    }
}

impl AddAssign<&Tableau> for Tableau {
    fn add_assign(&mut self, rhs: &Tableau) {
        self.checked_add_assign(rhs)
            .expect("Tableau in-place direct sum failed (qubit count overflow)");
    }
}

impl AddAssign<Tableau> for Tableau {
    fn add_assign(&mut self, rhs: Tableau) {
        *self += &rhs;
    }
}

impl Mul<&Tableau> for &Tableau {
    type Output = Tableau;

    /// Composes two tableaus (`self * rhs` applies `rhs` then `self`).
    ///
    /// # Panics
    /// Panics if `self.len() != rhs.len()`. Use [`Tableau::checked_mul`] for a fallible version.
    fn mul(self, rhs: &Tableau) -> Self::Output {
        self.checked_mul(rhs)
            .expect("Tableau multiplication failed: mismatched qubit counts")
    }
}

impl Mul<Tableau> for Tableau {
    type Output = Tableau;

    fn mul(self, rhs: Tableau) -> Self::Output {
        &self * &rhs
    }
}

impl Mul<&Tableau> for Tableau {
    type Output = Tableau;

    fn mul(self, rhs: &Tableau) -> Self::Output {
        &self * rhs
    }
}

impl Mul<Tableau> for &Tableau {
    type Output = Tableau;

    fn mul(self, rhs: Tableau) -> Self::Output {
        self * &rhs
    }
}
