use crate::ffi;
use crate::StimError;
use cxx::UniquePtr;
use std::fmt;
use std::str::FromStr;

/// A signed Pauli product such as `+X_YZ` or `-iZZ`. Mirrors `stim.PauliString`.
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

    /// Creates an identity PauliString over the given number of qubits.
    pub fn new(num_qubits: usize) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::pauli_string_identity(num_qubits)?))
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
