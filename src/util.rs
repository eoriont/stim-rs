use crate::StimError;
use std::fmt;
use std::str::FromStr;

/// Bit-ordering convention for multi-qubit state vectors and unitary matrices.
///
/// Mirrors Stim's `"little"` and `"big"` `endian` string arguments. Implements [`AsRef<str>`],
/// so methods accepting `endian: impl AsRef<str>` accept both `Endian::Little` / `Endian::Big`
/// and `"little"` / `"big"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Endian {
    /// Qubit `0` is the least-significant bit of computational basis indices (`"little"`).
    Little,
    /// Qubit `0` is the most-significant bit of computational basis indices (`"big"`).
    Big,
}

impl Endian {
    /// Returns Stim's canonical endianness string (`"little"` or `"big"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Little => "little",
            Self::Big => "big",
        }
    }

    /// Returns `true` for [`Endian::Little`] and `false` for [`Endian::Big`].
    pub const fn is_little(self) -> bool {
        matches!(self, Self::Little)
    }
}

impl AsRef<str> for Endian {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for Endian {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Endian {
    type Err = StimError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "little" => Ok(Self::Little),
            "big" => Ok(Self::Big),
            _ => Err(StimError::InvalidArgument(
                "endian not in ['little', 'big']".into(),
            )),
        }
    }
}

pub(crate) fn parse_endian(endian: &str) -> Result<bool, StimError> {
    endian.parse::<Endian>().map(Endian::is_little)
}

pub(crate) fn to_u64(value: usize) -> Result<u64, StimError> {
    u64::try_from(value).map_err(|_| StimError::Conversion("value exceeds 64-bit range".into()))
}

pub(crate) fn to_usize(value: u64) -> Result<usize, StimError> {
    usize::try_from(value)
        .map_err(|_| StimError::Conversion("value exceeds platform usize range".into()))
}

pub(crate) fn bool_vec_from_u8(values: Vec<u8>) -> Vec<bool> {
    values.into_iter().map(|v| v != 0).collect()
}

pub(crate) fn matrix_from_flat(flat: Vec<u8>, rows: usize, cols: usize) -> Vec<Vec<bool>> {
    debug_assert_eq!(flat.len(), rows.saturating_mul(cols));
    let mut iter = flat.into_iter();
    (0..rows)
        .map(|_| {
            (0..cols)
                .map(|_| iter.next().unwrap_or_default() != 0)
                .collect()
        })
        .collect()
}

pub(crate) fn bytes_to_string(bytes: Vec<u8>) -> String {
    match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(err) => String::from_utf8_lossy(&err.into_bytes()).into_owned(),
    }
}

/// Allocates a zeroed output buffer, returning an error (instead of aborting the process, as `vec!`
/// would) when the size exceeds what this machine or its memory limits can provide.
pub(crate) fn zeroed_output(len: usize) -> Result<Vec<u8>, StimError> {
    if len == 0 {
        return Ok(Vec::new());
    }
    crate::ffi::check_output_bytes(len as u64)?;
    let too_big = || StimError::InvalidArgument(format!("can't allocate {len} bytes of output"));
    let layout = std::alloc::Layout::array::<u8>(len).map_err(|_| too_big())?;
    // SAFETY: `layout` has nonzero size. The pointer is checked for null, is zero-initialized for
    // `len` bytes, and comes from the global allocator with the exact layout of a `Vec<u8>` whose
    // capacity is `len`.
    unsafe {
        let ptr = std::alloc::alloc_zeroed(layout);
        if ptr.is_null() {
            return Err(too_big());
        }
        Ok(Vec::from_raw_parts(ptr, len, len))
    }
}

/// Whether two paths name the same existing regular file, following links.
pub(crate) fn is_same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    let (Ok(meta_a), Ok(meta_b)) = (std::fs::metadata(a), std::fs::metadata(b)) else {
        return false;
    };
    if !meta_a.is_file() || !meta_b.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta_a.dev() == meta_b.dev() && meta_a.ino() == meta_b.ino()
    }
    #[cfg(not(unix))]
    {
        match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
            (Ok(pa), Ok(pb)) => pa == pb,
            _ => false,
        }
    }
}
