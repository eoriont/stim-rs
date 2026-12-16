use crate::circuit::Circuit;
use crate::ffi;
use crate::shot_data::path_to_str;
use crate::{BitTable, StimError};
use cxx::UniquePtr;
use std::fmt;
use std::path::{Path, PathBuf};

/// Options for [`CompiledDetectorSampler::sample`] and [`CompiledDetectorSampler::sample_into`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DetectorSampleOptions {
    /// When true, observables are placed before the detectors in the returned table.
    pub prepend_observables: bool,
    /// When true, observables are placed after the detectors in the returned table.
    pub append_observables: bool,
    /// When true, the returned table has shape `(num_detectors, shots)` instead of
    /// `(shots, num_detectors)`.
    pub transposed: bool,
}

/// Options for [`CompiledDetectorSampler::sample_write`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectorSampleWriteOptions {
    /// Output format for detection events (`"01"`, `"b8"`, `"r8"`, `"ptb64"`, `"hits"`, `"dets"`).
    /// Defaults to `"01"`.
    pub format: String,
    /// Optional separate output file path for observable flips.
    pub obs_out_filepath: Option<PathBuf>,
    /// Output format for `obs_out_filepath`. Defaults to `"01"`.
    pub obs_out_format: String,
    /// When true, prepends observable flips before detection events in the main output file.
    pub prepend_observables: bool,
    /// When true, appends observable flips after detection events in the main output file.
    pub append_observables: bool,
}

impl Default for DetectorSampleWriteOptions {
    fn default() -> Self {
        Self {
            format: "01".to_owned(),
            obs_out_filepath: None,
            obs_out_format: "01".to_owned(),
            prepend_observables: false,
            append_observables: false,
        }
    }
}

/// An analyzed stabilizer circuit whose detection events and observable flips can be
/// batch-sampled quickly.
///
/// Mirrors `stim.CompiledDetectorSampler`.
pub struct CompiledDetectorSampler {
    pub(crate) inner: UniquePtr<ffi::sampling::CompiledDetectorSamplerHandle>,
}

impl CompiledDetectorSampler {
    #[allow(dead_code)]
    pub(crate) fn from_inner(
        inner: UniquePtr<ffi::sampling::CompiledDetectorSamplerHandle>,
    ) -> Self {
        assert!(
            !inner.is_null(),
            "CompiledDetectorSampler handle unexpectedly null (internal bug)"
        );
        Self { inner }
    }

    #[allow(dead_code)]
    pub(crate) fn as_ref(&self) -> &ffi::sampling::CompiledDetectorSamplerHandle {
        &self.inner
    }

    /// Creates a detector sampler for the given circuit with an optional 64-bit RNG seed.
    ///
    /// Mirrors `stim.CompiledDetectorSampler(circuit, seed=...)`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("H 0\nCNOT 0 1\nX_ERROR(1.0) 0\nM 0 1\nDETECTOR rec[-1] rec[-2]")?;
    /// let mut sampler = CompiledDetectorSampler::new(&circuit, None)?;
    /// assert_eq!(sampler.sample(1, DetectorSampleOptions::default())?.to_bools(), vec![vec![true]]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn new(circuit: &Circuit, seed: Option<u64>) -> Result<Self, StimError> {
        let (seed_val, use_seed) = match seed {
            Some(s) => (s, true),
            None => (0, false),
        };
        let inner =
            ffi::sampling::sampling_detector_sampler_new(circuit.as_ref(), seed_val, use_seed)?;
        Ok(Self::from_inner(inner))
    }

    /// Returns the number of detectors declared by the circuit.
    pub fn num_detectors(&self) -> usize {
        ffi::sampling::sampling_detector_sampler_num_detectors(self.as_ref())
    }

    /// Returns the number of logical observables declared by the circuit.
    pub fn num_observables(&self) -> usize {
        ffi::sampling::sampling_detector_sampler_num_observables(self.as_ref())
    }

    fn det_bits_count(&self, options: DetectorSampleOptions) -> Result<usize, StimError> {
        let mut bits = self.num_detectors();
        let obs = self.num_observables();
        if options.prepend_observables {
            bits = bits.checked_add(obs).ok_or_else(|| {
                StimError::InvalidArgument("detector bit count overflowed".into())
            })?;
        }
        if options.append_observables {
            bits = bits.checked_add(obs).ok_or_else(|| {
                StimError::InvalidArgument("detector bit count overflowed".into())
            })?;
        }
        Ok(bits)
    }

    /// Samples a batch of `shots` detection events into a bit-packed [`BitTable`].
    ///
    /// Mirrors `stim.CompiledDetectorSampler.sample(..., separate_observables=False)`.
    ///
    /// When `options.transposed` is false, the table has shape `(shots, num_bits)`; when true,
    /// it has shape `(num_bits, shots)`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("X_ERROR(1) 0\nM 0\nDETECTOR rec[-1]")?;
    /// let mut sampler = circuit.compile_detector_sampler(None)?;
    /// let dets = sampler.sample(2, DetectorSampleOptions::default())?;
    /// assert_eq!(dets.to_bools(), vec![vec![true], vec![true]]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn sample(
        &mut self,
        shots: usize,
        options: DetectorSampleOptions,
    ) -> Result<BitTable, StimError> {
        let det_bits = self.det_bits_count(options)?;
        let (rows, cols) = if options.transposed {
            (det_bits, shots)
        } else {
            (shots, det_bits)
        };
        let total_bytes = rows
            .checked_mul(cols.div_ceil(8))
            .ok_or_else(|| StimError::InvalidArgument("sample buffer size overflowed".into()))?;
        let mut buf = vec![0u8; total_bytes];
        let mut empty_obs = [];
        ffi::sampling::sampling_detector_sampler_sample_into_packed(
            self.inner.pin_mut(),
            shots,
            options.prepend_observables,
            options.append_observables,
            options.transposed,
            &mut buf,
            false,
            &mut empty_obs,
        )?;
        BitTable::from_packed(rows, cols, buf)
    }

    /// Samples detection events and observable flips into two separate [`BitTable`]s.
    ///
    /// Mirrors `stim.CompiledDetectorSampler.sample(..., separate_observables=True)`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text(
    ///     "R 0 1 2\nCX 0 1 2 1\nX_ERROR(1.0) 0\nM 0 1 2\nDETECTOR rec[-2]\nDETECTOR rec[-1] rec[-2] rec[-3]\nOBSERVABLE_INCLUDE(0) rec[-1]"
    /// )?;
    /// let mut sampler = circuit.compile_detector_sampler(None)?;
    /// let (dets, obs) = sampler.sample_separate_observables(2, false)?;
    /// assert_eq!(dets.to_bools(), vec![vec![false, true]; 2]);
    /// assert_eq!(obs.to_bools(), vec![vec![false]; 2]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn sample_separate_observables(
        &mut self,
        shots: usize,
        transposed: bool,
    ) -> Result<(BitTable, BitTable), StimError> {
        let num_det = self.num_detectors();
        let num_obs = self.num_observables();
        let (det_rows, det_cols, obs_rows, obs_cols) = if transposed {
            (num_det, shots, num_obs, shots)
        } else {
            (shots, num_det, shots, num_obs)
        };
        let det_bytes = det_rows
            .checked_mul(det_cols.div_ceil(8))
            .ok_or_else(|| StimError::InvalidArgument("detector buffer size overflowed".into()))?;
        let obs_bytes = obs_rows.checked_mul(obs_cols.div_ceil(8)).ok_or_else(|| {
            StimError::InvalidArgument("observable buffer size overflowed".into())
        })?;
        let mut det_buf = vec![0u8; det_bytes];
        let mut obs_buf = vec![0u8; obs_bytes];
        ffi::sampling::sampling_detector_sampler_sample_into_packed(
            self.inner.pin_mut(),
            shots,
            false,
            false,
            transposed,
            &mut det_buf,
            true,
            &mut obs_buf,
        )?;
        let dets = BitTable::from_packed(det_rows, det_cols, det_buf)?;
        let obs = BitTable::from_packed(obs_rows, obs_cols, obs_buf)?;
        Ok((dets, obs))
    }

    /// Samples detection events (and optionally observable flips) directly into pre-allocated
    /// [`BitTable`] buffers, reusing their backing memory without reallocating.
    ///
    /// Mirrors `stim.CompiledDetectorSampler.sample(..., dets_out=..., obs_out=...)`.
    ///
    /// Returns [`StimError::InvalidArgument`] if `dets_out` or `obs_out` does not have the
    /// exact required `(rows, cols)` dimensions.
    pub fn sample_into(
        &mut self,
        shots: usize,
        options: DetectorSampleOptions,
        dets_out: &mut BitTable,
        obs_out: Option<&mut BitTable>,
    ) -> Result<(), StimError> {
        let det_bits = self.det_bits_count(options)?;
        let num_obs = self.num_observables();
        let (det_rows, det_cols, obs_rows, obs_cols) = if options.transposed {
            (det_bits, shots, num_obs, shots)
        } else {
            (shots, det_bits, shots, num_obs)
        };

        if dets_out.rows() != det_rows || dets_out.cols() != det_cols {
            return Err(StimError::InvalidArgument(format!(
                "expected dets_out to have shape ({det_rows}, {det_cols}), got ({}, {})",
                dets_out.rows(),
                dets_out.cols()
            )));
        }
        if let Some(obs) = obs_out.as_deref() {
            if obs.rows() != obs_rows || obs.cols() != obs_cols {
                return Err(StimError::InvalidArgument(format!(
                    "expected obs_out to have shape ({obs_rows}, {obs_cols}), got ({}, {})",
                    obs.rows(),
                    obs.cols()
                )));
            }
        }

        let mut det_buf = std::mem::replace(dets_out, BitTable::new(0, 0)).into_bytes();
        let res = if let Some(obs) = obs_out {
            let mut obs_buf = std::mem::replace(obs, BitTable::new(0, 0)).into_bytes();
            let r = ffi::sampling::sampling_detector_sampler_sample_into_packed(
                self.inner.pin_mut(),
                shots,
                options.prepend_observables,
                options.append_observables,
                options.transposed,
                &mut det_buf,
                true,
                &mut obs_buf,
            );
            *obs = BitTable::from_packed(obs_rows, obs_cols, obs_buf)?;
            r
        } else {
            let mut empty = [];
            ffi::sampling::sampling_detector_sampler_sample_into_packed(
                self.inner.pin_mut(),
                shots,
                options.prepend_observables,
                options.append_observables,
                options.transposed,
                &mut det_buf,
                false,
                &mut empty,
            )
        };
        *dets_out = BitTable::from_packed(det_rows, det_cols, det_buf)?;
        res?;
        Ok(())
    }

    /// Samples bit-packed detection events from the circuit.
    ///
    /// Mirrors `stim.CompiledDetectorSampler.sample_bit_packed`.
    pub fn sample_bit_packed(
        &mut self,
        shots: usize,
        prepend_observables: bool,
        append_observables: bool,
    ) -> Result<BitTable, StimError> {
        self.sample(
            shots,
            DetectorSampleOptions {
                prepend_observables,
                append_observables,
                transposed: false,
            },
        )
    }

    /// Samples detection events (and optionally observable flips) and writes them directly to disk.
    ///
    /// Mirrors `stim.CompiledDetectorSampler.sample_write`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let dir = std::env::temp_dir();
    /// let path = dir.join(format!("stim_rs_doc_dsample_write_{}.dets", std::process::id()));
    /// let circuit = Circuit::from_text("X_ERROR(1) 0\nM 0 1\nDETECTOR rec[-2]\nDETECTOR rec[-1]")?;
    /// let mut sampler = circuit.compile_detector_sampler(None)?;
    /// sampler.sample_write(
    ///     3,
    ///     &path,
    ///     DetectorSampleWriteOptions {
    ///         format: "dets".into(),
    ///         ..Default::default()
    ///     },
    /// )?;
    /// let content = std::fs::read_to_string(&path).unwrap();
    /// let _ = std::fs::remove_file(&path);
    /// assert_eq!(content, "shot D0\nshot D0\nshot D0\n");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn sample_write(
        &mut self,
        shots: usize,
        filepath: impl AsRef<Path>,
        options: DetectorSampleWriteOptions,
    ) -> Result<(), StimError> {
        let path_str = path_to_str(filepath.as_ref(), "filepath")?;
        let (has_obs_out, obs_path_str) = match options.obs_out_filepath.as_deref() {
            Some(p) => (true, path_to_str(p, "obs_out_filepath")?),
            None => (false, ""),
        };
        ffi::sampling::sampling_detector_sampler_sample_write(
            self.inner.pin_mut(),
            shots,
            path_str,
            &options.format,
            options.prepend_observables,
            options.append_observables,
            has_obs_out,
            obs_path_str,
            &options.obs_out_format,
        )?;
        Ok(())
    }
}

impl fmt::Debug for CompiledDetectorSampler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompiledDetectorSampler")
            .field(
                "circuit",
                &ffi::sampling::sampling_detector_sampler_circuit_str(self.as_ref()),
            )
            .field("num_detectors", &self.num_detectors())
            .field("num_observables", &self.num_observables())
            .finish()
    }
}

impl Circuit {
    /// Compiles a fast batch detector sampler for this circuit.
    ///
    /// Mirrors `stim.Circuit.compile_detector_sampler`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("H 0\nCNOT 0 1\nM 0 1\nDETECTOR rec[-1] rec[-2]")?;
    /// let mut sampler = circuit.compile_detector_sampler(None)?;
    /// assert_eq!(sampler.sample(1, DetectorSampleOptions::default())?.to_bools(), vec![vec![false]]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn compile_detector_sampler(
        &self,
        seed: Option<u64>,
    ) -> Result<CompiledDetectorSampler, StimError> {
        CompiledDetectorSampler::new(self, seed)
    }
}
