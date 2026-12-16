use crate::ffi;
use crate::{BitTable, StimError};
use std::fmt;
use std::path::Path;
use std::str::FromStr;

pub(crate) fn path_to_str<'a>(path: &'a Path, label: &str) -> Result<&'a str, StimError> {
    let s = path
        .to_str()
        .ok_or_else(|| StimError::InvalidArgument(format!("{label} must be valid UTF-8")))?;
    if s.is_empty() {
        return Err(StimError::InvalidArgument(format!(
            "{label} must not be empty"
        )));
    }
    if s.contains('\0') {
        return Err(StimError::InvalidArgument(format!(
            "{label} must not contain interior NUL bytes"
        )));
    }
    Ok(s)
}

/// File formats supported by Stim for shot data I/O.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SampleFormat {
    /// One ASCII `'0'` or `'1'` character per bit, newline-terminated per shot (`"01"`).
    #[default]
    Format01,
    /// Little-endian bit-packed raw bytes per shot (`"b8"`).
    B8,
    /// Run-length encoded byte stream (`"r8"`).
    R8,
    /// Partially transposed 64-shot bit-packed blocks (`"ptb64"`).
    Ptb64,
    /// Comma-separated indices of set bits per shot (`"hits"`).
    Hits,
    /// Sparse detector/observable records prefixed with `"shot"` (`"dets"`).
    Dets,
}

impl SampleFormat {
    /// Returns the canonical Stim format string (e.g., `"01"`, `"b8"`, `"dets"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Format01 => "01",
            Self::B8 => "b8",
            Self::R8 => "r8",
            Self::Ptb64 => "ptb64",
            Self::Hits => "hits",
            Self::Dets => "dets",
        }
    }
}

impl AsRef<str> for SampleFormat {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl From<SampleFormat> for String {
    fn from(format: SampleFormat) -> Self {
        format.as_str().to_owned()
    }
}

impl fmt::Display for SampleFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for SampleFormat {
    type Err = StimError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "01" => Ok(Self::Format01),
            "b8" => Ok(Self::B8),
            "r8" => Ok(Self::R8),
            "ptb64" => Ok(Self::Ptb64),
            "hits" => Ok(Self::Hits),
            "dets" => Ok(Self::Dets),
            other => Err(StimError::InvalidArgument(format!(
                "unrecognized sample format '{other}'; expected one of 01, b8, r8, ptb64, hits, dets"
            ))),
        }
    }
}

/// Bit counts per shot for [`read_shot_data_file`], [`read_shot_data_file_separate_observables`],
/// and [`write_shot_data_file`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShotDataCounts {
    /// How many measurement bits per shot are stored in the file.
    pub num_measurements: usize,
    /// How many detector bits per shot are stored in the file.
    pub num_detectors: usize,
    /// How many observable bits per shot are stored in the file.
    pub num_observables: usize,
}

impl ShotDataCounts {
    /// Creates counts for a file storing only measurement bits.
    pub const fn measurements(num_measurements: usize) -> Self {
        Self {
            num_measurements,
            num_detectors: 0,
            num_observables: 0,
        }
    }

    /// Creates counts for a file storing only detector bits.
    pub const fn detectors(num_detectors: usize) -> Self {
        Self {
            num_measurements: 0,
            num_detectors,
            num_observables: 0,
        }
    }

    /// Creates counts for a file storing detector bits followed by observable bits.
    pub const fn detectors_and_observables(num_detectors: usize, num_observables: usize) -> Self {
        Self {
            num_measurements: 0,
            num_detectors,
            num_observables,
        }
    }

    /// Returns the total number of bits per shot (`num_measurements + num_detectors + num_observables`).
    pub fn total_bits(&self) -> Result<usize, StimError> {
        self.num_measurements
            .checked_add(self.num_detectors)
            .and_then(|v| v.checked_add(self.num_observables))
            .ok_or_else(|| StimError::InvalidArgument("total bits per shot overflowed".into()))
    }
}

/// Reads shot data, such as measurement or detection event samples, from a file.
///
/// Mirrors `stim.read_shot_data_file(..., separate_observables=False)`.
///
/// The returned [`BitTable`] has `rows == num_shots` and
/// `cols == counts.num_measurements + counts.num_detectors + counts.num_observables`.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let dir = std::env::temp_dir();
/// let path = dir.join(format!("stim_rs_doc_read_{}.01", std::process::id()));
/// std::fs::write(&path, "0000\n0101\n").unwrap();
/// let table = read_shot_data_file(&path, "01", ShotDataCounts::measurements(4)).unwrap();
/// let _ = std::fs::remove_file(&path);
/// assert_eq!(
///     table.to_bools(),
///     vec![
///         vec![false, false, false, false],
///         vec![false, true, false, true],
///     ]
/// );
/// ```
pub fn read_shot_data_file(
    path: impl AsRef<Path>,
    format: impl AsRef<str>,
    counts: ShotDataCounts,
) -> Result<BitTable, StimError> {
    let path_str = path_to_str(path.as_ref(), "path")?;
    let total_bits = counts.total_bits()?;
    let raw = ffi::sampling::sampling_read_shot_data_file(
        path_str,
        format.as_ref(),
        counts.num_measurements,
        counts.num_detectors,
        counts.num_observables,
    )?;
    BitTable::from_packed(raw.num_shots, total_bits, raw.data)
}

/// Reads shot data from a file, returning detection/measurement bits and observable bits separately.
///
/// Mirrors `stim.read_shot_data_file(..., separate_observables=True)`.
///
/// Returns `(dets, obs)` where `dets` has `cols == counts.num_measurements + counts.num_detectors`
/// and `obs` has `cols == counts.num_observables`.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let dir = std::env::temp_dir();
/// let path = dir.join(format!("stim_rs_doc_read_sep_{}.dets", std::process::id()));
/// std::fs::write(&path, "shot\nshot D0 L0\n").unwrap();
/// let (dets, obs) = read_shot_data_file_separate_observables(
///     &path,
///     SampleFormat::Dets,
///     ShotDataCounts::detectors_and_observables(2, 1),
/// ).unwrap();
/// let _ = std::fs::remove_file(&path);
/// assert_eq!(dets.to_bools(), vec![vec![false, false], vec![true, false]]);
/// assert_eq!(obs.to_bools(), vec![vec![false], vec![true]]);
/// ```
pub fn read_shot_data_file_separate_observables(
    path: impl AsRef<Path>,
    format: impl AsRef<str>,
    counts: ShotDataCounts,
) -> Result<(BitTable, BitTable), StimError> {
    let path_str = path_to_str(path.as_ref(), "path")?;
    let det_bits = counts
        .num_measurements
        .checked_add(counts.num_detectors)
        .ok_or_else(|| StimError::InvalidArgument("detector bit count overflowed".into()))?;
    let _ = counts.total_bits()?;
    let raw = ffi::sampling::sampling_read_shot_data_file_separate(
        path_str,
        format.as_ref(),
        counts.num_measurements,
        counts.num_detectors,
        counts.num_observables,
    )?;
    let dets = BitTable::from_packed(raw.num_shots, det_bits, raw.dets)?;
    let obs = BitTable::from_packed(raw.num_shots, counts.num_observables, raw.obs)?;
    Ok((dets, obs))
}

/// Writes shot data, such as measurement or detection event samples, to a file.
///
/// Mirrors `stim.write_shot_data_file`.
///
/// `data.cols()` must equal `counts.num_measurements + counts.num_detectors + counts.num_observables`.
/// Specifying `num_measurements > 0` together with `num_detectors > 0` or `num_observables > 0`
/// returns [`StimError::InvalidArgument`].
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let dir = std::env::temp_dir();
/// let path = dir.join(format!("stim_rs_doc_write_{}.01", std::process::id()));
/// let table = BitTable::from_rows(&[vec![false, true, false], vec![false, true, true]], 3).unwrap();
/// write_shot_data_file(&table, &path, "01", ShotDataCounts::measurements(3)).unwrap();
/// let text = std::fs::read_to_string(&path).unwrap();
/// let _ = std::fs::remove_file(&path);
/// assert_eq!(text, "010\n011\n");
/// ```
pub fn write_shot_data_file(
    data: &BitTable,
    path: impl AsRef<Path>,
    format: impl AsRef<str>,
    counts: ShotDataCounts,
) -> Result<(), StimError> {
    let path_str = path_to_str(path.as_ref(), "path")?;
    if counts.num_measurements != 0 && (counts.num_detectors != 0 || counts.num_observables != 0) {
        return Err(StimError::InvalidArgument(
            "cannot specify both num_measurements and (num_detectors or num_observables)".into(),
        ));
    }
    let expected_cols = counts.total_bits()?;
    if data.cols() != expected_cols {
        return Err(StimError::InvalidArgument(format!(
            "expected {expected_cols} bits per shot, got {}",
            data.cols()
        )));
    }
    ffi::sampling::sampling_write_shot_data_file(
        data.rows(),
        data.as_bytes(),
        path_str,
        format.as_ref(),
        counts.num_measurements,
        counts.num_detectors,
        counts.num_observables,
    )?;
    Ok(())
}
