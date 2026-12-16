use crate::ffi;
use crate::StimError;
use cxx::UniquePtr;
use std::fmt;
use std::str::FromStr;

/// A stabilizer flow such as `X -> Z xor rec[-1]`. Mirrors `stim.Flow`.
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
