use crate::bit_table::BitTable;
use crate::dem::DetectorErrorModel;
use crate::ffi::dem_ops;
use crate::util::to_usize;
use crate::StimError;
use cxx::UniquePtr;
use std::fmt;
use std::path::Path;

/// Options controlling [`CompiledDemSampler::sample`].
#[derive(Debug, Clone, Default)]
pub struct DemSampleOptions<'a> {
    /// When `true`, the returned [`DemSampleBatch::err_data`] contains a `shots x num_errors`
    /// [`BitTable`] recording which errors fired in each shot.
    pub return_errors: bool,
    /// When `Some`, replays the given `shots x num_errors` error table instead of sampling
    /// errors randomly.
    pub recorded_errors_to_replay: Option<&'a BitTable>,
}

/// Output of [`CompiledDemSampler::sample`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemSampleBatch {
    /// Detection events as a `shots x num_detectors` [`BitTable`].
    pub det_data: BitTable,
    /// Observable flips as a `shots x num_observables` [`BitTable`].
    pub obs_data: BitTable,
    /// Recorded error occurrences (`shots x num_errors`), present when `return_errors` was `true`.
    pub err_data: Option<BitTable>,
}

/// Options controlling [`CompiledDemSampler::sample_write`].
#[derive(Debug, Clone)]
pub struct DemSampleWriteOptions<'a> {
    /// Output path for detection event data (`None` to skip writing).
    pub det_out_file: Option<&'a Path>,
    /// Output format for detection event data (`"01"`, `"b8"`, `"r8"`, `"ptb64"`, `"hits"`, `"dets"`).
    pub det_out_format: &'a str,
    /// Output path for observable flip data (`None` to skip writing).
    pub obs_out_file: Option<&'a Path>,
    /// Output format for observable flip data.
    pub obs_out_format: &'a str,
    /// Output path for recorded error data (`None` to skip writing).
    pub err_out_file: Option<&'a Path>,
    /// Output format for recorded error data.
    pub err_out_format: &'a str,
    /// Input path for recorded error data to replay instead of sampling randomly (`None` to sample).
    pub replay_err_in_file: Option<&'a Path>,
    /// Input format for recorded error data to replay.
    pub replay_err_in_format: &'a str,
}

impl Default for DemSampleWriteOptions<'_> {
    fn default() -> Self {
        Self {
            det_out_file: None,
            det_out_format: "01",
            obs_out_file: None,
            obs_out_format: "01",
            err_out_file: None,
            err_out_format: "01",
            replay_err_in_file: None,
            replay_err_in_format: "01",
        }
    }
}

/// A compiled sampler for efficiently batch-sampling a [`DetectorErrorModel`].
/// Mirrors `stim.CompiledDemSampler`.
///
/// # Examples
///
/// ```
/// use stim_rs::*;
///
/// let dem = DetectorErrorModel::from_text("error(0) D0\nerror(1) D1 D2 L0\n").unwrap();
/// let mut sampler = dem.compile_sampler(Some(42)).unwrap();
/// let batch = sampler.sample(4, DemSampleOptions { return_errors: true, ..Default::default() }).unwrap();
/// assert_eq!(batch.det_data.to_bools(), vec![vec![false, true, true]; 4]);
/// assert_eq!(batch.obs_data.to_bools(), vec![vec![true]; 4]);
/// assert_eq!(batch.err_data.unwrap().to_bools(), vec![vec![false, true]; 4]);
/// ```
pub struct CompiledDemSampler {
    inner: UniquePtr<dem_ops::DemSamplerHandle>,
    num_detectors: usize,
    num_observables: usize,
    num_errors: usize,
}

impl CompiledDemSampler {
    /// Compiles a sampler for `dem`.
    ///
    /// When `seed` is `Some(s)`, the PRNG is seeded deterministically using Stim's standard
    /// version-salted seeding; when `None`, it is seeded from system entropy.
    pub fn new(dem: &DetectorErrorModel, seed: Option<u64>) -> Result<Self, StimError> {
        let (seed_val, use_seed) = match seed {
            Some(s) => (s, true),
            None => (0, false),
        };
        let inner = dem_ops::dem_ops_sampler_create(dem.as_ref(), seed_val, use_seed)?;
        let num_detectors = to_usize(dem_ops::dem_ops_sampler_num_detectors(&inner))?;
        let num_observables = to_usize(dem_ops::dem_ops_sampler_num_observables(&inner))?;
        let num_errors = to_usize(dem_ops::dem_ops_sampler_num_errors(&inner))?;
        Ok(Self {
            inner,
            num_detectors,
            num_observables,
            num_errors,
        })
    }

    /// Returns the number of detectors in the sampled error model.
    pub fn num_detectors(&self) -> usize {
        self.num_detectors
    }

    /// Returns the number of logical observables in the sampled error model.
    pub fn num_observables(&self) -> usize {
        self.num_observables
    }

    /// Returns the number of error mechanisms in the sampled error model.
    pub fn num_errors(&self) -> usize {
        self.num_errors
    }

    /// Samples `shots` from the detector error model.
    ///
    /// Mirrors `stim.CompiledDemSampler.sample`. Results are returned as bit-packed [`BitTable`]s
    /// inside [`DemSampleBatch`].
    pub fn sample(
        &mut self,
        shots: usize,
        options: DemSampleOptions<'_>,
    ) -> Result<DemSampleBatch, StimError> {
        let (has_replay, replay_bytes, replay_rows, replay_cols) =
            match options.recorded_errors_to_replay {
                Some(table) => (true, table.as_bytes(), table.rows(), table.cols()),
                None => (false, &[][..], 0, 0),
            };
        let det_bytes = shots
            .checked_mul(self.num_detectors.div_ceil(8))
            .ok_or_else(|| StimError::InvalidArgument("detector buffer size overflowed".into()))?;
        let obs_bytes = shots
            .checked_mul(self.num_observables.div_ceil(8))
            .ok_or_else(|| {
                StimError::InvalidArgument("observable buffer size overflowed".into())
            })?;
        let err_bytes = if options.return_errors {
            shots
                .checked_mul(self.num_errors.div_ceil(8))
                .ok_or_else(|| StimError::InvalidArgument("error buffer size overflowed".into()))?
        } else {
            0
        };
        let mut det_buf = vec![0u8; det_bytes];
        let mut obs_buf = vec![0u8; obs_bytes];
        let mut err_buf = vec![0u8; err_bytes];
        dem_ops::dem_ops_sampler_sample_into_packed(
            self.inner.pin_mut(),
            shots,
            options.return_errors,
            has_replay,
            replay_bytes,
            replay_rows,
            replay_cols,
            &mut det_buf,
            &mut obs_buf,
            &mut err_buf,
        )?;
        let det_data = BitTable::from_packed(shots, self.num_detectors, det_buf)?;
        let obs_data = BitTable::from_packed(shots, self.num_observables, obs_buf)?;
        let err_data = if options.return_errors {
            Some(BitTable::from_packed(shots, self.num_errors, err_buf)?)
        } else {
            None
        };
        Ok(DemSampleBatch {
            det_data,
            obs_data,
            err_data,
        })
    }

    /// Samples `shots` from the detector error model and writes results directly to files on disk.
    ///
    /// Mirrors `stim.CompiledDemSampler.sample_write`.
    pub fn sample_write(
        &mut self,
        shots: usize,
        options: DemSampleWriteOptions<'_>,
    ) -> Result<(), StimError> {
        let (det_str, has_det) = path_to_str(options.det_out_file, "det_out_file")?;
        let (obs_str, has_obs) = path_to_str(options.obs_out_file, "obs_out_file")?;
        let (err_str, has_err) = path_to_str(options.err_out_file, "err_out_file")?;
        let (rep_str, has_rep) = path_to_str(options.replay_err_in_file, "replay_err_in_file")?;
        dem_ops::dem_ops_sampler_sample_write(
            self.inner.pin_mut(),
            shots,
            det_str,
            has_det,
            options.det_out_format,
            obs_str,
            has_obs,
            options.obs_out_format,
            err_str,
            has_err,
            options.err_out_format,
            rep_str,
            has_rep,
            options.replay_err_in_format,
        )?;
        Ok(())
    }
}

fn path_to_str<'a>(path: Option<&'a Path>, role: &str) -> Result<(&'a str, bool), StimError> {
    match path {
        None => Ok(("", false)),
        Some(p) => {
            let s = p.to_str().ok_or_else(|| {
                StimError::InvalidArgument(format!("{role} path is not valid UTF-8"))
            })?;
            Ok((s, true))
        }
    }
}

impl fmt::Debug for CompiledDemSampler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompiledDemSampler")
            .field("num_detectors", &self.num_detectors)
            .field("num_observables", &self.num_observables)
            .field("num_errors", &self.num_errors)
            .finish()
    }
}
