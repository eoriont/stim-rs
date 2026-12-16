use crate::ffi;
use crate::StimError;
use cxx::UniquePtr;
use std::fmt;

/// A stabilizer tableau describing a Clifford operation. Mirrors `stim.Tableau`.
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

    /// Returns the number of qubits.
    pub fn len(&self) -> usize {
        ffi::tableau_len(self.as_ref())
    }

    /// Returns true if this acts on zero qubits.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Creates an identity Tableau over the given number of qubits.
    pub fn new(num_qubits: usize) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::tableau_identity(num_qubits)?))
    }

    /// Returns the tableau equivalent to applying `self` and then `second`.
    pub fn then(&self, second: &Self) -> Result<Self, StimError> {
        Ok(Self::from_inner(ffi::tableau::tableau_then(
            self.as_ref(),
            second.as_ref(),
        )?))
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
