use crate::circuit::Circuit;
use crate::dem::{DemOptions, DemTarget, DetectorErrorModel};
use crate::ffi::circuit_analysis as ffi;
use crate::matched_error::{dem_target_from_parts, dem_target_to_parts, ExplainedError};
use crate::pauli_string::PauliString;
use crate::StimError;
use std::collections::BTreeMap;

const FILTER_KIND_TARGET: u8 = 0;
const FILTER_KIND_ALL_DETECTORS: u8 = 1;
const FILTER_KIND_ALL_OBSERVABLES: u8 = 2;
const FILTER_KIND_COORDS_PREFIX: u8 = 3;
const FILTER_KIND_TEXT: u8 = 4;

/// Options controlling [`Circuit::detector_error_model_with`].
///
/// Matches the keyword arguments and defaults of `stim.Circuit.detector_error_model`.
#[derive(Debug, Clone, PartialEq)]
pub struct DetectorErrorModelOptions {
    /// Attempt to decompose composite error mechanisms into graphlike components separated by `^`.
    /// Defaults to `false`.
    pub decompose_errors: bool,
    /// Flatten loops instead of emitting `repeat` blocks in the output model. Defaults to `false`.
    pub flatten_loops: bool,
    /// Treat non-deterministic (gauge) detectors as 50/50 error mechanisms instead of failing.
    /// Defaults to `false`.
    pub allow_gauge_detectors: bool,
    /// Probability threshold in `0.0..=1.0` below which disjoint error components may be
    /// approximated as independent (`0.0` disables approximation, `1.0` allows any probability).
    /// Defaults to `0.0`.
    pub approximate_disjoint_errors: f64,
    /// Keep undecomposed errors instead of failing when `decompose_errors` is `true`.
    /// Defaults to `false`.
    pub ignore_decomposition_failures: bool,
    /// Require both halves of a decomposition to exist elsewhere instead of introducing remnant edges.
    /// Defaults to `false`.
    pub block_decomposition_from_introducing_remnant_edges: bool,
}

impl Default for DetectorErrorModelOptions {
    fn default() -> Self {
        Self {
            decompose_errors: false,
            flatten_loops: false,
            allow_gauge_detectors: false,
            approximate_disjoint_errors: 0.0,
            ignore_decomposition_failures: false,
            block_decomposition_from_introducing_remnant_edges: false,
        }
    }
}

impl From<DemOptions> for DetectorErrorModelOptions {
    fn from(options: DemOptions) -> Self {
        Self {
            decompose_errors: options.decompose_errors,
            ..Self::default()
        }
    }
}

/// A filter selecting detectors or observables for [`Circuit::detecting_regions`].
#[derive(Debug, Clone, PartialEq)]
pub enum DetectingRegionTargetFilter {
    /// Include a specific detector or logical observable target.
    Target(DemTarget),
    /// Include all detectors (equivalent to `"D"` in Python).
    AllDetectors,
    /// Include all logical observables (equivalent to `"L"` in Python).
    AllObservables,
    /// Include detectors whose coordinate prefix matches the given floats.
    CoordsPrefix(Vec<f64>),
    /// Parse a string filter (`"D"`, `"L"`, `"D#"`, or `"L#"`).
    Text(String),
}

impl From<DemTarget> for DetectingRegionTargetFilter {
    fn from(target: DemTarget) -> Self {
        Self::Target(target)
    }
}

impl From<&str> for DetectingRegionTargetFilter {
    fn from(text: &str) -> Self {
        Self::Text(text.to_string())
    }
}

impl From<String> for DetectingRegionTargetFilter {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<Vec<f64>> for DetectingRegionTargetFilter {
    fn from(coords: Vec<f64>) -> Self {
        Self::CoordsPrefix(coords)
    }
}

impl From<&[f64]> for DetectingRegionTargetFilter {
    fn from(coords: &[f64]) -> Self {
        Self::CoordsPrefix(coords.to_vec())
    }
}

impl DetectingRegionTargetFilter {
    fn to_raw(&self) -> ffi::RawDetectingRegionFilter {
        match self {
            Self::Target(target) => {
                let (target_kind, target_value) = dem_target_to_parts(target);
                ffi::RawDetectingRegionFilter {
                    kind: FILTER_KIND_TARGET,
                    target_kind,
                    target_value,
                    coords: Vec::new(),
                    text: String::new(),
                }
            }
            Self::AllDetectors => ffi::RawDetectingRegionFilter {
                kind: FILTER_KIND_ALL_DETECTORS,
                target_kind: 0,
                target_value: 0,
                coords: Vec::new(),
                text: String::new(),
            },
            Self::AllObservables => ffi::RawDetectingRegionFilter {
                kind: FILTER_KIND_ALL_OBSERVABLES,
                target_kind: 0,
                target_value: 0,
                coords: Vec::new(),
                text: String::new(),
            },
            Self::CoordsPrefix(coords) => ffi::RawDetectingRegionFilter {
                kind: FILTER_KIND_COORDS_PREFIX,
                target_kind: 0,
                target_value: 0,
                coords: coords.clone(),
                text: String::new(),
            },
            Self::Text(text) => ffi::RawDetectingRegionFilter {
                kind: FILTER_KIND_TEXT,
                target_kind: 0,
                target_value: 0,
                coords: Vec::new(),
                text: text.clone(),
            },
        }
    }
}

/// Ordered mapping from detector/observable targets to per-tick Pauli error sensitivities.
pub type DetectingRegions = Vec<(DemTarget, BTreeMap<u64, PauliString>)>;

/// Options controlling [`Circuit::detecting_regions`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DetectingRegionsOptions {
    /// Filters selecting which detectors and observables to include (`None` includes all).
    pub targets: Option<Vec<DetectingRegionTargetFilter>>,
    /// Tick indices to report sensitivities for (`None` includes all ticks).
    pub ticks: Option<Vec<u64>>,
    /// When `true`, silently drop anticommuting reset/initialization components instead of returning an error.
    pub ignore_anticommutation_errors: bool,
}

impl Circuit {
    /// Returns a [`DetectorErrorModel`] describing the error processes in the circuit, with full
    /// control over Stim's error analysis options.
    ///
    /// Mirrors `stim.Circuit.detector_error_model`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("
    ///     X_ERROR(0.125) 0
    ///     X_ERROR(0.25) 1
    ///     CORRELATED_ERROR(0.375) X0 X1
    ///     M 0 1
    ///     DETECTOR rec[-2]
    ///     DETECTOR rec[-1]
    /// ")?;
    /// let dem = circuit.detector_error_model_with(DetectorErrorModelOptions::default())?;
    /// assert_eq!(
    ///     dem,
    ///     DetectorErrorModel::from_text("
    ///         error(0.125) D0
    ///         error(0.375) D0 D1
    ///         error(0.25) D1
    ///     ")?,
    /// );
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn detector_error_model_with(
        &self,
        options: DetectorErrorModelOptions,
    ) -> Result<DetectorErrorModel, StimError> {
        if !(0.0..=1.0).contains(&options.approximate_disjoint_errors) {
            return Err(StimError::InvalidArgument(format!(
                "approximate_disjoint_errors must be in 0.0..=1.0, got {}",
                options.approximate_disjoint_errors
            )));
        }
        let inner = ffi::circuit_analysis_detector_error_model(
            self.as_ref(),
            options.decompose_errors,
            options.flatten_loops,
            options.allow_gauge_detectors,
            options.approximate_disjoint_errors,
            options.ignore_decomposition_failures,
            options.block_decomposition_from_introducing_remnant_edges,
        )?;
        Ok(DetectorErrorModel::from_inner(inner))
    }

    /// Explains how detector error model errors are produced by individual circuit errors.
    ///
    /// Mirrors `stim.Circuit.explain_detector_error_model_errors`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("
    ///     H 0
    ///     CNOT 0 1
    ///     DEPOLARIZE1(0.01) 0
    ///     CNOT 0 1
    ///     H 0
    ///     M 0 1
    ///     DETECTOR rec[-1]
    ///     DETECTOR rec[-2]
    /// ")?;
    /// let filter = DetectorErrorModel::from_text("error(1) D0 D1")?;
    /// let explained = circuit.explain_detector_error_model_errors(Some(&filter), true)?;
    /// assert_eq!(explained.len(), 1);
    /// assert_eq!(
    ///     explained[0].circuit_error_locations()[0].flipped_pauli_product()[0].gate_target(),
    ///     GateTarget::y(0)?,
    /// );
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn explain_detector_error_model_errors(
        &self,
        dem_filter: Option<&DetectorErrorModel>,
        reduce_to_one_representative_error: bool,
    ) -> Result<Vec<ExplainedError>, StimError> {
        let raw = match dem_filter {
            Some(filter) => ffi::circuit_analysis_explain_errors_filtered(
                self.as_ref(),
                filter.as_ref(),
                reduce_to_one_representative_error,
            )?,
            None => ffi::circuit_analysis_explain_errors(
                self.as_ref(),
                reduce_to_one_representative_error,
            )?,
        };
        Ok(raw.into_iter().map(ExplainedError::from).collect())
    }

    /// Finds a minimum-size set of graphlike errors that produces an undetectable logical error.
    ///
    /// Mirrors `stim.Circuit.shortest_graphlike_error`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("
    ///     R 0
    ///     TICK
    ///     Y_ERROR(0.125) 0
    ///     M 0
    ///     OBSERVABLE_INCLUDE(0) rec[-1]
    /// ")?;
    /// let errors = circuit.shortest_graphlike_error(true, false)?;
    /// assert_eq!(errors.len(), 1);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn shortest_graphlike_error(
        &self,
        ignore_ungraphlike_errors: bool,
        canonicalize_circuit_errors: bool,
    ) -> Result<Vec<ExplainedError>, StimError> {
        let raw = ffi::circuit_analysis_shortest_graphlike_error(
            self.as_ref(),
            ignore_ungraphlike_errors,
            canonicalize_circuit_errors,
        )?;
        Ok(raw.into_iter().map(ExplainedError::from).collect())
    }

    /// Heuristically searches for a small set of (possibly hypergraph) errors forming an
    /// undetectable logical error.
    ///
    /// Mirrors `stim.Circuit.search_for_undetectable_logical_errors`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::surface_code(SurfaceCodeConfig {
    ///     rounds: 3,
    ///     distance: 3,
    ///     after_clifford_depolarization: 0.001,
    ///     ..Default::default()
    /// })?;
    /// let errors = circuit.search_for_undetectable_logical_errors(4, 4, true, false)?;
    /// assert_eq!(errors.len(), 3);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn search_for_undetectable_logical_errors(
        &self,
        dont_explore_detection_event_sets_with_size_above: usize,
        dont_explore_edges_with_degree_above: usize,
        dont_explore_edges_increasing_symptom_degree: bool,
        canonicalize_circuit_errors: bool,
    ) -> Result<Vec<ExplainedError>, StimError> {
        let raw = ffi::circuit_analysis_search_undetectable_logical_errors(
            self.as_ref(),
            dont_explore_detection_event_sets_with_size_above,
            dont_explore_edges_with_degree_above,
            dont_explore_edges_increasing_symptom_degree,
            canonicalize_circuit_errors,
        )?;
        Ok(raw.into_iter().map(ExplainedError::from).collect())
    }

    /// Generates a MaxSAT problem encoding the circuit's fault distance (default format `"WDIMACS"`).
    ///
    /// Mirrors `stim.Circuit.shortest_error_sat_problem`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("
    ///     X_ERROR(0.1) 0
    ///     M 0
    ///     OBSERVABLE_INCLUDE(0) rec[-1]
    ///     X_ERROR(0.4) 0
    ///     M 0
    ///     DETECTOR rec[-1] rec[-2]
    /// ")?;
    /// let sat = circuit.shortest_error_sat_problem("WDIMACS")?;
    /// assert_eq!(sat, "p wcnf 2 4 5\n1 -1 0\n1 -2 0\n5 -1 0\n5 2 0\n");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn shortest_error_sat_problem(&self, format: &str) -> Result<String, StimError> {
        Ok(ffi::circuit_analysis_shortest_error_sat_problem(
            self.as_ref(),
            format,
        )?)
    }

    /// Generates a weighted MaxSAT problem encoding the circuit's likeliest undetectable logical
    /// error (upstream defaults: `quantization = 100`, `format = "WDIMACS"`).
    ///
    /// Mirrors `stim.Circuit.likeliest_error_sat_problem`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("
    ///     X_ERROR(0.1) 0
    ///     M 0
    ///     OBSERVABLE_INCLUDE(0) rec[-1]
    ///     X_ERROR(0.4) 0
    ///     M 0
    ///     DETECTOR rec[-1] rec[-2]
    /// ")?;
    /// let sat = circuit.likeliest_error_sat_problem(100, "WDIMACS")?;
    /// assert_eq!(sat, "p wcnf 2 4 401\n18 -1 0\n100 -2 0\n401 -1 0\n401 2 0\n");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn likeliest_error_sat_problem(
        &self,
        quantization: i32,
        format: &str,
    ) -> Result<String, StimError> {
        Ok(ffi::circuit_analysis_likeliest_error_sat_problem(
            self.as_ref(),
            quantization,
            format,
        )?)
    }

    /// Records the Pauli sensitivities of detectors and observables at each selected `TICK`.
    ///
    /// Returns entries ordered canonically by target (detectors then observables), each paired with
    /// a `BTreeMap` from tick index to [`PauliString`].
    ///
    /// Mirrors `stim.Circuit.detecting_regions`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("
    ///     R 0
    ///     TICK
    ///     H 0
    ///     TICK
    ///     CX 0 1
    ///     TICK
    ///     MX 0 1
    ///     DETECTOR rec[-1] rec[-2]
    /// ")?;
    /// let regions = circuit.detecting_regions(DetectingRegionsOptions::default())?;
    /// assert_eq!(regions.len(), 1);
    /// assert_eq!(regions[0].0, DemTarget::relative_detector(0));
    /// assert_eq!(regions[0].1[&0], "Z_".parse::<PauliString>()?);
    /// assert_eq!(regions[0].1[&1], "X_".parse::<PauliString>()?);
    /// assert_eq!(regions[0].1[&2], "XX".parse::<PauliString>()?);
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn detecting_regions(
        &self,
        options: DetectingRegionsOptions,
    ) -> Result<DetectingRegions, StimError> {
        let (use_target_filters, raw_filters) = match options.targets {
            Some(filters) => (true, filters.iter().map(|f| f.to_raw()).collect()),
            None => (false, Vec::new()),
        };
        let (use_ticks, ticks) = match options.ticks {
            Some(ticks) => (true, ticks),
            None => (false, Vec::new()),
        };
        let mut handle = ffi::circuit_analysis_detecting_regions(
            self.as_ref(),
            use_target_filters,
            &raw_filters,
            use_ticks,
            &ticks,
            options.ignore_anticommutation_errors,
        )?;
        let len = ffi::circuit_analysis_detecting_regions_len(
            handle
                .as_ref()
                .expect("DetectingRegionsHandle unexpectedly null"),
        );
        let mut out: Vec<(DemTarget, BTreeMap<u64, PauliString>)> = Vec::new();
        for i in 0..len {
            let raw_key = ffi::circuit_analysis_detecting_regions_target(
                handle
                    .as_ref()
                    .expect("DetectingRegionsHandle unexpectedly null"),
                i,
            )?;
            let target = dem_target_from_parts(raw_key.kind, raw_key.value);
            let tick = ffi::circuit_analysis_detecting_regions_tick(
                handle
                    .as_ref()
                    .expect("DetectingRegionsHandle unexpectedly null"),
                i,
            )?;
            let pauli = PauliString::from_inner(
                ffi::circuit_analysis_detecting_regions_take_pauli(handle.pin_mut(), i)?,
            );
            if let Some((last_target, map)) = out.last_mut() {
                if *last_target == target {
                    map.insert(tick, pauli);
                    continue;
                }
            }
            let mut map = BTreeMap::new();
            map.insert(tick, pauli);
            out.push((target, map));
        }
        Ok(out)
    }

    /// Finds deterministic measurement combinations not yet covered by declared detectors or
    /// observables, returning a [`Circuit`] of `DETECTOR` instructions.
    ///
    /// Mirrors `stim.Circuit.missing_detectors`.
    ///
    /// # Examples
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("R 0\nM 0")?;
    /// assert_eq!(
    ///     circuit.missing_detectors(false)?,
    ///     Circuit::from_text("DETECTOR rec[-1]")?,
    /// );
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn missing_detectors(&self, unknown_input: bool) -> Result<Circuit, StimError> {
        let inner = ffi::circuit_analysis_missing_detectors(self.as_ref(), unknown_input)?;
        Ok(Circuit::from_inner(inner))
    }
}
