use crate::ffi;
use crate::StimError;
use cxx::UniquePtr;
use std::fmt;

/// A tensor product of single-qubit Clifford gates. Mirrors `stim.CliffordString`.
pub struct CliffordString {
    pub(crate) inner: UniquePtr<ffi::CliffordStringHandle>,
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
    pub fn len(&self) -> usize {
        ffi::clifford_string_len(self.as_ref())
    }

    /// Returns true if this acts on zero qubits.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Creates an identity CliffordString over the given number of qubits.
    pub fn new(num_qubits: usize) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::clifford_string_identity(num_qubits)?))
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
