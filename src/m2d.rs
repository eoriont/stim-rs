use crate::circuit::Circuit;
use crate::ffi;
use crate::shot_data::{path_to_str, SampleFormat};
use crate::{BitTable, StimError};
use cxx::UniquePtr;
use std::fmt;
use std::path::{Path, PathBuf};

/// Options for [`CompiledMeasurementsToDetectionEventsConverter::convert_file`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConvertFileOptions {
    /// Format of the input measurements file. Defaults to [`SampleFormat::Format01`].
    pub measurements_format: SampleFormat,
    /// Optional path to a file containing `sweep[k]` control bits per shot.
    pub sweep_bits_filepath: Option<PathBuf>,
    /// Format of `sweep_bits_filepath`. Defaults to [`SampleFormat::Format01`].
    pub sweep_bits_format: SampleFormat,
    /// Format of the output detection events file. Defaults to [`SampleFormat::Format01`].
    pub detection_events_format: SampleFormat,
    /// When true, observable flips are appended after detection events in the detection events file.
    pub append_observables: bool,
    /// Optional path to write observable flips separately.
    pub obs_out_filepath: Option<PathBuf>,
    /// Format of `obs_out_filepath`. Defaults to [`SampleFormat::Format01`].
    pub obs_out_format: SampleFormat,
}

/// Converts raw measurement data from an analyzed stabilizer circuit into detection events
/// and logical observable flips.
///
/// Mirrors `stim.CompiledMeasurementsToDetectionEventsConverter`.
pub struct CompiledMeasurementsToDetectionEventsConverter {
    pub(crate) inner: UniquePtr<ffi::sampling::CompiledM2dConverterHandle>,
}

impl CompiledMeasurementsToDetectionEventsConverter {
    #[allow(dead_code)]
    pub(crate) fn from_inner(inner: UniquePtr<ffi::sampling::CompiledM2dConverterHandle>) -> Self {
        assert!(
            !inner.is_null(),
            "CompiledMeasurementsToDetectionEventsConverter handle unexpectedly null (internal bug)"
        );
        Self { inner }
    }

    #[allow(dead_code)]
    pub(crate) fn as_ref(&self) -> &ffi::sampling::CompiledM2dConverterHandle {
        &self.inner
    }

    /// Creates a measurement-to-detection-events converter for the given circuit.
    ///
    /// Mirrors `stim.CompiledMeasurementsToDetectionEventsConverter(circuit, skip_reference_sample=...)`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("X 0\nM 0\nDETECTOR rec[-1]")?;
    /// let converter = CompiledMeasurementsToDetectionEventsConverter::new(&circuit, false)?;
    /// let meas = BitTable::from_rows(&[vec![false], vec![true]], 1)?;
    /// let dets = converter.convert(&meas, None, false)?;
    /// assert_eq!(dets.to_bools(), vec![vec![true], vec![false]]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn new(circuit: &Circuit, skip_reference_sample: bool) -> Result<Self, StimError> {
        let inner = ffi::sampling::sampling_m2d_new(circuit.as_ref(), skip_reference_sample)?;
        Ok(Self::from_inner(inner))
    }

    /// Returns the number of measurements expected per shot.
    pub fn num_measurements(&self) -> usize {
        ffi::sampling::sampling_m2d_num_measurements(self.as_ref())
    }

    /// Returns the number of detectors produced per shot.
    pub fn num_detectors(&self) -> usize {
        ffi::sampling::sampling_m2d_num_detectors(self.as_ref())
    }

    /// Returns the number of logical observables declared by the circuit.
    pub fn num_observables(&self) -> usize {
        ffi::sampling::sampling_m2d_num_observables(self.as_ref())
    }

    /// Returns the number of sweep bits referenced by the circuit.
    pub fn num_sweep_bits(&self) -> usize {
        ffi::sampling::sampling_m2d_num_sweep_bits(self.as_ref())
    }

    fn validate_inputs(
        &self,
        measurements: &BitTable,
        sweep_bits: Option<&BitTable>,
    ) -> Result<(), StimError> {
        let expected_m = self.num_measurements();
        if measurements.cols() != expected_m {
            return Err(StimError::InvalidArgument(format!(
                "expected {expected_m} measurement bits per shot, got {}",
                measurements.cols()
            )));
        }
        if let Some(sweep) = sweep_bits {
            if sweep.rows() != measurements.rows() {
                return Err(StimError::InvalidArgument(format!(
                    "sweep_bits shot count ({}) must equal measurements shot count ({})",
                    sweep.rows(),
                    measurements.rows()
                )));
            }
            let expected_s = self.num_sweep_bits();
            if sweep.cols() != expected_s {
                return Err(StimError::InvalidArgument(format!(
                    "expected {expected_s} sweep bits per shot, got {}",
                    sweep.cols()
                )));
            }
        }
        Ok(())
    }

    /// Converts measurement records into detection events (optionally appending observable flips).
    ///
    /// Mirrors `stim.CompiledMeasurementsToDetectionEventsConverter.convert(..., separate_observables=False)`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let converter = Circuit::from_text("X 0\nM 0\nDETECTOR rec[-1]")?.compile_m2d_converter(false)?;
    /// let meas = BitTable::from_rows(&[vec![false], vec![true]], 1)?;
    /// let dets = converter.convert(&meas, None, false)?;
    /// assert_eq!(dets.to_bools(), vec![vec![true], vec![false]]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn convert(
        &self,
        measurements: &BitTable,
        sweep_bits: Option<&BitTable>,
        append_observables: bool,
    ) -> Result<BitTable, StimError> {
        self.validate_inputs(measurements, sweep_bits)?;
        let num_shots = measurements.rows();
        let det_cols = if append_observables {
            self.num_detectors()
                .checked_add(self.num_observables())
                .ok_or_else(|| StimError::InvalidArgument("output bit count overflowed".into()))?
        } else {
            self.num_detectors()
        };
        let det_bytes = num_shots
            .checked_mul(det_cols.div_ceil(8))
            .ok_or_else(|| StimError::InvalidArgument("output buffer size overflowed".into()))?;
        let mut det_buf = crate::util::zeroed_output(det_bytes)?;
        let mut empty_obs = [];
        let (has_sweep, sweep_slice) = match sweep_bits {
            Some(s) => (true, s.as_bytes()),
            None => (false, &[][..]),
        };
        ffi::sampling::sampling_m2d_convert_into_packed(
            self.as_ref(),
            num_shots,
            measurements.as_bytes(),
            has_sweep,
            sweep_slice,
            append_observables,
            &mut det_buf,
            false,
            &mut empty_obs,
        )?;
        BitTable::from_packed(num_shots, det_cols, det_buf)
    }

    /// Converts measurement records into separate detection events and observable flips tables.
    ///
    /// Mirrors `stim.CompiledMeasurementsToDetectionEventsConverter.convert(..., separate_observables=True)`.
    ///
    /// If `append_observables` is true, observable flips are also appended to the first table,
    /// matching upstream Stim behavior.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let converter = Circuit::from_text(
    ///     "X 0\nM 0 1\nDETECTOR rec[-1]\nDETECTOR rec[-2]\nOBSERVABLE_INCLUDE(0) rec[-2]"
    /// )?.compile_m2d_converter(false)?;
    /// let meas = BitTable::from_rows(&[vec![true, false], vec![false, false]], 2)?;
    /// let (dets, obs) = converter.convert_separate_observables(&meas, None, false)?;
    /// assert_eq!(dets.to_bools(), vec![vec![false, false], vec![false, true]]);
    /// assert_eq!(obs.to_bools(), vec![vec![false], vec![true]]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn convert_separate_observables(
        &self,
        measurements: &BitTable,
        sweep_bits: Option<&BitTable>,
        append_observables: bool,
    ) -> Result<(BitTable, BitTable), StimError> {
        self.validate_inputs(measurements, sweep_bits)?;
        let num_shots = measurements.rows();
        let num_obs = self.num_observables();
        let det_cols = if append_observables {
            self.num_detectors()
                .checked_add(num_obs)
                .ok_or_else(|| StimError::InvalidArgument("output bit count overflowed".into()))?
        } else {
            self.num_detectors()
        };
        let det_bytes = num_shots
            .checked_mul(det_cols.div_ceil(8))
            .ok_or_else(|| StimError::InvalidArgument("detector buffer size overflowed".into()))?;
        let obs_bytes = num_shots.checked_mul(num_obs.div_ceil(8)).ok_or_else(|| {
            StimError::InvalidArgument("observable buffer size overflowed".into())
        })?;
        let mut det_buf = crate::util::zeroed_output(det_bytes)?;
        let mut obs_buf = crate::util::zeroed_output(obs_bytes)?;
        let (has_sweep, sweep_slice) = match sweep_bits {
            Some(s) => (true, s.as_bytes()),
            None => (false, &[][..]),
        };
        ffi::sampling::sampling_m2d_convert_into_packed(
            self.as_ref(),
            num_shots,
            measurements.as_bytes(),
            has_sweep,
            sweep_slice,
            append_observables,
            &mut det_buf,
            true,
            &mut obs_buf,
        )?;
        let dets = BitTable::from_packed(num_shots, det_cols, det_buf)?;
        let obs = BitTable::from_packed(num_shots, num_obs, obs_buf)?;
        Ok((dets, obs))
    }

    /// Reads measurement records from a file, converts them to detection events, and writes them
    /// to another file.
    ///
    /// Mirrors `stim.CompiledMeasurementsToDetectionEventsConverter.convert_file`.
    ///
    /// Returns an error if an output path names the same file as an input, because the outputs are
    /// emptied before the inputs are read.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let dir = std::env::temp_dir();
    /// let m_path = dir.join(format!("stim_rs_doc_m2d_m_{}.01", std::process::id()));
    /// let d_path = dir.join(format!("stim_rs_doc_m2d_d_{}.01", std::process::id()));
    /// std::fs::write(&m_path, "0\n1\n").unwrap();
    /// let converter = Circuit::from_text("X 0\nM 0\nDETECTOR rec[-1]")?.compile_m2d_converter(false)?;
    /// converter.convert_file(&m_path, &d_path, ConvertFileOptions::default())?;
    /// let out = std::fs::read_to_string(&d_path).unwrap();
    /// let _ = std::fs::remove_file(&m_path);
    /// let _ = std::fs::remove_file(&d_path);
    /// assert_eq!(out, "1\n0\n");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn convert_file(
        &self,
        measurements_filepath: impl AsRef<Path>,
        detection_events_filepath: impl AsRef<Path>,
        options: ConvertFileOptions,
    ) -> Result<(), StimError> {
        let meas_path = path_to_str(measurements_filepath.as_ref(), "measurements_filepath")?;
        let det_path = path_to_str(
            detection_events_filepath.as_ref(),
            "detection_events_filepath",
        )?;
        let (has_sweep, sweep_path) = match options.sweep_bits_filepath.as_deref() {
            Some(p) => (true, path_to_str(p, "sweep_bits_filepath")?),
            None => (false, ""),
        };
        let (has_obs, obs_path) = match options.obs_out_filepath.as_deref() {
            Some(p) => (true, path_to_str(p, "obs_out_filepath")?),
            None => (false, ""),
        };
        // The outputs are opened for writing, which empties them, before the inputs are read.
        let mut inputs = vec![(measurements_filepath.as_ref(), "measurements_filepath")];
        if let Some(p) = options.sweep_bits_filepath.as_deref() {
            inputs.push((p, "sweep_bits_filepath"));
        }
        let mut outputs = vec![(
            detection_events_filepath.as_ref(),
            "detection_events_filepath",
        )];
        if let Some(p) = options.obs_out_filepath.as_deref() {
            outputs.push((p, "obs_out_filepath"));
        }
        for (input, input_name) in &inputs {
            for (output, output_name) in &outputs {
                if crate::util::is_same_file(input, output) {
                    return Err(StimError::InvalidArgument(format!(
                        "{input_name} and {output_name} are the same file; converting in place would destroy the input"
                    )));
                }
            }
        }
        ffi::sampling::sampling_m2d_convert_file(
            self.as_ref(),
            meas_path,
            options.measurements_format.as_str(),
            has_sweep,
            sweep_path,
            options.sweep_bits_format.as_str(),
            det_path,
            options.detection_events_format.as_str(),
            options.append_observables,
            has_obs,
            obs_path,
            options.obs_out_format.as_str(),
        )?;
        Ok(())
    }
}

impl fmt::Debug for CompiledMeasurementsToDetectionEventsConverter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompiledMeasurementsToDetectionEventsConverter")
            .field(
                "circuit",
                &ffi::sampling::sampling_m2d_circuit_str(self.as_ref()),
            )
            .field(
                "skip_reference_sample",
                &ffi::sampling::sampling_m2d_skip_reference_sample(self.as_ref()),
            )
            .finish()
    }
}

impl Circuit {
    /// Creates a measurement-to-detection-events converter for this circuit.
    ///
    /// Mirrors `stim.Circuit.compile_m2d_converter`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let converter = Circuit::from_text("X 0\nM 0\nDETECTOR rec[-1]")?.compile_m2d_converter(false)?;
    /// let meas = BitTable::from_rows(&[vec![false], vec![true]], 1)?;
    /// assert_eq!(converter.convert(&meas, None, false)?.to_bools(), vec![vec![true], vec![false]]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn compile_m2d_converter(
        &self,
        skip_reference_sample: bool,
    ) -> Result<CompiledMeasurementsToDetectionEventsConverter, StimError> {
        CompiledMeasurementsToDetectionEventsConverter::new(self, skip_reference_sample)
    }
}
