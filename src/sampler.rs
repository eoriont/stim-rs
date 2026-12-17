use crate::circuit::Circuit;
use crate::ffi;
use crate::shot_data::path_to_str;
use crate::util::{matrix_from_flat, to_u64};
use crate::{BitTable, StimError};
use cxx::UniquePtr;
use std::fmt;
use std::path::Path;

/// Options used when constructing a legacy [`Sampler`].
#[derive(Debug, Clone, Default)]
pub struct SamplerOptions {
    /// When true, reference samples are skipped and returned data is measurement flips.
    pub skip_reference_sample: bool,
    /// Optional random seed overriding Stim's default RNG seeding.
    pub seed: Option<u64>,
}

/// A compiled circuit sampler that can generate measurement shots efficiently.
pub struct Sampler {
    inner: UniquePtr<ffi::SamplerHandle>,
    num_measurements: usize,
}

impl Sampler {
    /// Compiles a sampler for the provided circuit using the given options.
    pub fn new(circuit: &Circuit, options: SamplerOptions) -> Result<Self, StimError> {
        let num_measurements = circuit.count_measurements()?;
        let (seed, use_seed) = match options.seed {
            Some(value) => (value, true),
            None => (0, false),
        };
        let inner = ffi::sampler_create(
            circuit.as_ref(),
            options.skip_reference_sample,
            seed,
            use_seed,
        )?;
        Ok(Self {
            inner,
            num_measurements,
        })
    }

    /// Returns the number of measurements produced per shot.
    pub fn num_measurements(&self) -> usize {
        self.num_measurements
    }

    /// Re-seeds the sampler's RNG.
    pub fn reseed(&mut self, seed: u64) {
        ffi::sampler_reseed(self.inner.pin_mut(), seed);
    }

    /// Samples the circuit `shots` times and returns a `shots x num_measurements` boolean matrix.
    pub fn sample(&mut self, shots: usize) -> Result<Vec<Vec<bool>>, StimError> {
        let raw = ffi::sampler_sample(self.inner.pin_mut(), to_u64(shots)?)?;
        Ok(matrix_from_flat(raw, shots, self.num_measurements))
    }

    /// Samples the circuit `shots` times and returns the bit-packed results.
    ///
    /// The output is arranged as `shots` consecutive rows, each containing
    /// `ceil(num_measurements / 8)` bytes in little-endian bit order.
    pub fn sample_bit_packed(&mut self, shots: usize) -> Result<Vec<u8>, StimError> {
        Ok(ffi::sampler_sample_bit_packed(
            self.inner.pin_mut(),
            to_u64(shots)?,
        )?)
    }
}

impl fmt::Debug for Sampler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sampler")
            .field("num_measurements", &self.num_measurements)
            .finish()
    }
}

/// A user-supplied noiseless reference sample for [`CompiledMeasurementSampler`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferenceSample {
    /// Unpacked measurement bits; length must equal `circuit.count_measurements()`.
    Bits(Vec<bool>),
    /// Little-endian bit-packed measurement bits; length must equal
    /// `ceil(circuit.count_measurements() / 8)`.
    BitPacked(Vec<u8>),
}

impl From<Vec<bool>> for ReferenceSample {
    fn from(bits: Vec<bool>) -> Self {
        Self::Bits(bits)
    }
}

impl From<&[bool]> for ReferenceSample {
    fn from(bits: &[bool]) -> Self {
        Self::Bits(bits.to_vec())
    }
}

impl From<Vec<u8>> for ReferenceSample {
    fn from(bytes: Vec<u8>) -> Self {
        Self::BitPacked(bytes)
    }
}

impl From<&[u8]> for ReferenceSample {
    fn from(bytes: &[u8]) -> Self {
        Self::BitPacked(bytes.to_vec())
    }
}

/// Options for [`CompiledMeasurementSampler::new`] and [`Circuit::compile_sampler`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompileSamplerOptions {
    /// If true, initializes the reference sample to all zeros instead of simulating the circuit.
    ///
    /// Mutually exclusive with `reference_sample: Some(_)`.
    pub skip_reference_sample: bool,
    /// Optional 64-bit seed for deterministic RNG initialization. When `None`, seeded from
    /// system entropy.
    pub seed: Option<u64>,
    /// Optional custom reference sample XORed into frame simulator measurement flips.
    ///
    /// Mutually exclusive with `skip_reference_sample: true`.
    pub reference_sample: Option<ReferenceSample>,
}

/// An analyzed stabilizer circuit whose measurements can be batch-sampled quickly.
///
/// Mirrors `stim.CompiledMeasurementSampler`.
pub struct CompiledMeasurementSampler {
    pub(crate) inner: UniquePtr<ffi::sampling::CompiledMeasurementSamplerHandle>,
}

impl CompiledMeasurementSampler {
    #[allow(dead_code)]
    pub(crate) fn from_inner(
        inner: UniquePtr<ffi::sampling::CompiledMeasurementSamplerHandle>,
    ) -> Self {
        assert!(
            !inner.is_null(),
            "CompiledMeasurementSampler handle unexpectedly null (internal bug)"
        );
        Self { inner }
    }

    #[allow(dead_code)]
    pub(crate) fn as_ref(&self) -> &ffi::sampling::CompiledMeasurementSamplerHandle {
        &self.inner
    }

    /// Creates a measurement sampler for the given circuit.
    ///
    /// Mirrors `stim.CompiledMeasurementSampler(circuit, ...)`.
    ///
    /// Returns [`StimError::InvalidArgument`] if both `skip_reference_sample` is true and
    /// `reference_sample` is `Some(_)`, or if the supplied `reference_sample` has the wrong length.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("X 0 2 3\nM 0 1 2 3")?;
    /// let mut sampler = CompiledMeasurementSampler::new(&circuit, CompileSamplerOptions::default())?;
    /// let shots = sampler.sample(1)?;
    /// assert_eq!(shots.to_bools(), vec![vec![true, false, true, true]]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn new(circuit: &Circuit, options: CompileSamplerOptions) -> Result<Self, StimError> {
        let num_measurements = circuit.count_measurements()?;
        let (seed, use_seed) = match options.seed {
            Some(s) => (s, true),
            None => (0, false),
        };
        if options.skip_reference_sample && options.reference_sample.is_some() {
            return Err(StimError::InvalidArgument(
                "skip_reference_sample is true but reference_sample was also provided".into(),
            ));
        }

        let (use_custom_ref, ref_is_packed, ref_bytes): (bool, bool, Vec<u8>) = match options
            .reference_sample
        {
            None => (false, false, Vec::new()),
            Some(ReferenceSample::Bits(bits)) => {
                if bits.len() != num_measurements {
                    return Err(StimError::InvalidArgument(format!(
                        "expected {num_measurements} reference sample bits, got {}",
                        bits.len()
                    )));
                }
                (true, false, bits.into_iter().map(u8::from).collect())
            }
            Some(ReferenceSample::BitPacked(bytes)) => {
                let expected = num_measurements.div_ceil(8);
                if bytes.len() != expected {
                    return Err(StimError::InvalidArgument(format!(
                            "expected {expected} bit-packed reference sample bytes for {num_measurements} measurements, got {}",
                            bytes.len()
                        )));
                }
                (true, true, bytes)
            }
        };

        let inner = ffi::sampling::sampling_measurement_sampler_new(
            circuit.as_ref(),
            options.skip_reference_sample,
            seed,
            use_seed,
            use_custom_ref,
            ref_is_packed,
            &ref_bytes,
        )?;
        Ok(Self::from_inner(inner))
    }

    /// Returns the number of measurements produced per shot.
    pub fn num_measurements(&self) -> usize {
        ffi::sampling::sampling_measurement_sampler_num_measurements(self.as_ref())
    }

    /// Samples a batch of `shots` measurement records into a bit-packed [`BitTable`].
    ///
    /// Mirrors `stim.CompiledMeasurementSampler.sample`. The returned table has
    /// `rows == shots` and `cols == self.num_measurements()`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("X 2\nM 0 1 2")?;
    /// let mut sampler = circuit.compile_sampler(CompileSamplerOptions::default())?;
    /// let table = sampler.sample(2)?;
    /// assert_eq!(table.to_bools(), vec![vec![false, false, true]; 2]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn sample(&mut self, shots: usize) -> Result<BitTable, StimError> {
        let cols = self.num_measurements();
        let total_bytes = shots
            .checked_mul(cols.div_ceil(8))
            .ok_or_else(|| StimError::InvalidArgument("sample buffer size overflowed".into()))?;
        let mut buf = crate::util::zeroed_output(total_bytes)?;
        ffi::sampling::sampling_measurement_sampler_sample_into_packed(
            self.inner.pin_mut(),
            shots,
            &mut buf,
        )?;
        BitTable::from_packed(shots, cols, buf)
    }

    /// Samples a bit-packed batch of `shots` measurement records.
    ///
    /// Mirrors `stim.CompiledMeasurementSampler.sample_bit_packed` (equivalent to [`Self::sample`],
    /// as [`BitTable`] is always bit-packed in memory).
    pub fn sample_bit_packed(&mut self, shots: usize) -> Result<BitTable, StimError> {
        self.sample(shots)
    }

    /// Samples `shots` measurement records and writes them directly to `filepath` in `format`.
    ///
    /// Mirrors `stim.CompiledMeasurementSampler.sample_write`. Supported formats are
    /// `"01"`, `"b8"`, `"r8"`, `"ptb64"`, `"hits"`, and `"dets"` (or [`crate::SampleFormat`]).
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let dir = std::env::temp_dir();
    /// let path = dir.join(format!("stim_rs_doc_msample_write_{}.01", std::process::id()));
    /// let circuit = Circuit::from_text("X 0 2 3\nM 0 1 2 3")?;
    /// let mut sampler = circuit.compile_sampler(CompileSamplerOptions::default())?;
    /// sampler.sample_write(3, &path, "01")?;
    /// let content = std::fs::read_to_string(&path).unwrap();
    /// let _ = std::fs::remove_file(&path);
    /// assert_eq!(content, "1011\n1011\n1011\n");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn sample_write(
        &mut self,
        shots: usize,
        filepath: impl AsRef<Path>,
        format: impl AsRef<str>,
    ) -> Result<(), StimError> {
        let path_str = path_to_str(filepath.as_ref(), "filepath")?;
        ffi::sampling::sampling_measurement_sampler_sample_write(
            self.inner.pin_mut(),
            shots,
            path_str,
            format.as_ref(),
        )?;
        Ok(())
    }
}

impl fmt::Debug for CompiledMeasurementSampler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompiledMeasurementSampler")
            .field(
                "circuit",
                &ffi::sampling::sampling_measurement_sampler_circuit_str(self.as_ref()),
            )
            .field(
                "skip_reference_sample",
                &ffi::sampling::sampling_measurement_sampler_skip_reference_sample(self.as_ref()),
            )
            .finish()
    }
}

impl Circuit {
    /// Compiles a fast batch measurement sampler for this circuit.
    ///
    /// Mirrors `stim.Circuit.compile_sampler`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("X 2\nM 0 1 2")?;
    /// let mut sampler = circuit.compile_sampler(CompileSamplerOptions::default())?;
    /// assert_eq!(sampler.sample(1)?.to_bools(), vec![vec![false, false, true]]);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn compile_sampler(
        &self,
        options: CompileSamplerOptions,
    ) -> Result<CompiledMeasurementSampler, StimError> {
        CompiledMeasurementSampler::new(self, options)
    }
}
