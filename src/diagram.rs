use crate::circuit::Circuit;
use crate::dem::{DemTarget, DemTargetKind, DetectorErrorModel};
use crate::ffi;
use crate::StimError;
use std::fmt;
use std::ops::Range;
use std::path::Path;
use std::str::FromStr;

/// The diagram format produced by [`Circuit::diagram`] and [`DetectorErrorModel::diagram`].
///
/// Covers every diagram type supported by upstream Stim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DiagramType {
    /// ASCII timeline diagram of circuit operations (`"timeline-text"`).
    #[default]
    TimelineText,
    /// SVG timeline diagram of circuit operations (`"timeline-svg"`).
    TimelineSvg,
    /// SVG timeline diagram wrapped in a resizable HTML `<iframe>` (`"timeline-svg-html"`).
    TimelineSvgHtml,
    /// GLTF 3D model of circuit operations over time (`"timeline-3d"`).
    Timeline3d,
    /// Interactive HTML THREE.js viewer embedding the 3D timeline model (`"timeline-3d-html"`).
    Timeline3dHtml,
    /// ASCII detector slice diagram at the selected tick(s) (`"detslice-text"`).
    DetsliceText,
    /// SVG detector slice diagram at the selected tick(s) (`"detslice-svg"`).
    DetsliceSvg,
    /// SVG detector slice diagram wrapped in a resizable HTML `<iframe>` (`"detslice-svg-html"`).
    DetsliceSvgHtml,
    /// 2D SVG diagram of operations applied between ticks (`"timeslice-svg"`).
    TimesliceSvg,
    /// 2D SVG time-slice diagram wrapped in a resizable HTML `<iframe>` (`"timeslice-svg-html"`).
    TimesliceSvgHtml,
    /// 2D SVG combining operations and detector slices (`"detslice-with-ops-svg"`).
    DetsliceWithOpsSvg,
    /// Combined operations + detector slice SVG wrapped in an HTML `<iframe>`
    /// (`"detslice-with-ops-svg-html"`).
    DetsliceWithOpsSvgHtml,
    /// SVG diagram of the decoding match graph (`"matchgraph-svg"`).
    MatchgraphSvg,
    /// Match graph SVG wrapped in a resizable HTML `<iframe>` (`"matchgraph-svg-html"`).
    MatchgraphSvgHtml,
    /// GLTF 3D model of the decoding match graph (`"matchgraph-3d"`).
    Matchgraph3d,
    /// Interactive HTML THREE.js viewer embedding the 3D match graph (`"matchgraph-3d-html"`).
    Matchgraph3dHtml,
    /// Interactive Crumble HTML web page preloaded with the circuit
    /// (`"interactive"` / `"interactive-html"`).
    InteractiveHtml,
}

impl DiagramType {
    /// Returns Stim's canonical string name for this diagram type.
    pub const fn as_str(self) -> &'static str {
        match self {
            DiagramType::TimelineText => "timeline-text",
            DiagramType::TimelineSvg => "timeline-svg",
            DiagramType::TimelineSvgHtml => "timeline-svg-html",
            DiagramType::Timeline3d => "timeline-3d",
            DiagramType::Timeline3dHtml => "timeline-3d-html",
            DiagramType::DetsliceText => "detslice-text",
            DiagramType::DetsliceSvg => "detslice-svg",
            DiagramType::DetsliceSvgHtml => "detslice-svg-html",
            DiagramType::TimesliceSvg => "timeslice-svg",
            DiagramType::TimesliceSvgHtml => "timeslice-svg-html",
            DiagramType::DetsliceWithOpsSvg => "detslice-with-ops-svg",
            DiagramType::DetsliceWithOpsSvgHtml => "detslice-with-ops-svg-html",
            DiagramType::MatchgraphSvg => "matchgraph-svg",
            DiagramType::MatchgraphSvgHtml => "matchgraph-svg-html",
            DiagramType::Matchgraph3d => "matchgraph-3d",
            DiagramType::Matchgraph3dHtml => "matchgraph-3d-html",
            DiagramType::InteractiveHtml => "interactive-html",
        }
    }

    /// Returns `true` if this diagram type is supported by [`DetectorErrorModel::diagram`].
    pub const fn is_dem_supported(self) -> bool {
        matches!(
            self,
            DiagramType::MatchgraphSvg
                | DiagramType::MatchgraphSvgHtml
                | DiagramType::Matchgraph3d
                | DiagramType::Matchgraph3dHtml
        )
    }
}

impl fmt::Display for DiagramType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for DiagramType {
    type Err = StimError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "timeline-text" => Ok(DiagramType::TimelineText),
            "timeline-svg" | "timeline" => Ok(DiagramType::TimelineSvg),
            "timeline-svg-html" | "timeline-html" => Ok(DiagramType::TimelineSvgHtml),
            "timeline-3d" => Ok(DiagramType::Timeline3d),
            "timeline-3d-html" => Ok(DiagramType::Timeline3dHtml),
            "detslice-text" | "detector-slice-text" => Ok(DiagramType::DetsliceText),
            "detslice-svg" | "detslice" | "detector-slice-svg" | "detector-slice" => {
                Ok(DiagramType::DetsliceSvg)
            }
            "detslice-svg-html" | "detslice-html" => Ok(DiagramType::DetsliceSvgHtml),
            "timeslice-svg" | "time-slice-svg" | "timeslice" | "time-slice" => {
                Ok(DiagramType::TimesliceSvg)
            }
            "timeslice-svg-html" | "timeslice-html" | "time-slice-html" | "time-slice-svg-html" => {
                Ok(DiagramType::TimesliceSvgHtml)
            }
            "detslice-with-ops-svg" | "detslice-with-ops" | "time+detector-slice-svg" => {
                Ok(DiagramType::DetsliceWithOpsSvg)
            }
            "detslice-with-ops-svg-html" | "detslice-with-ops-html" => {
                Ok(DiagramType::DetsliceWithOpsSvgHtml)
            }
            "matchgraph-svg" | "match-graph-svg" => Ok(DiagramType::MatchgraphSvg),
            "matchgraph-svg-html"
            | "match-graph-svg-html"
            | "matchgraph-html"
            | "match-graph-html" => Ok(DiagramType::MatchgraphSvgHtml),
            "matchgraph-3d" | "match-graph-3d" => Ok(DiagramType::Matchgraph3d),
            "matchgraph-3d-html" | "match-graph-3d-html" => Ok(DiagramType::Matchgraph3dHtml),
            "interactive" | "interactive-html" => Ok(DiagramType::InteractiveHtml),
            _ => Err(StimError::InvalidArgument(format!(
                "Unrecognized diagram type: '{s}'"
            ))),
        }
    }
}

/// Which `TICK` instruction(s) to slice at in a [`Circuit::diagram`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramTick {
    /// A single tick index (`0` is the start of the circuit, `1` is the first `TICK`).
    Single(u64),
    /// A half-open range of ticks `[start, stop)` where `start < stop`.
    Range(u64, u64),
}

impl From<u64> for DiagramTick {
    fn from(tick: u64) -> Self {
        DiagramTick::Single(tick)
    }
}

impl From<Range<u64>> for DiagramTick {
    fn from(range: Range<u64>) -> Self {
        DiagramTick::Range(range.start, range.end)
    }
}

/// A filter selecting which detectors or logical observables appear in a diagram.
#[derive(Debug, Clone, PartialEq)]
pub enum CoordFilter {
    /// Includes detectors whose coordinates start with the given prefix.
    ///
    /// An empty coordinate list matches all detectors (and no logical observables).
    /// `f64::NAN` acts as a wildcard matching any coordinate value at that position.
    Coordinates(Vec<f64>),
    /// Includes a specific detector or logical observable target (such as `D0` or `L0`).
    Target(DemTarget),
}

impl CoordFilter {
    /// A filter matching all detectors and no logical observables.
    pub fn all_detectors() -> Self {
        CoordFilter::Coordinates(Vec::new())
    }

    /// A filter matching detectors whose coordinates start with `coords`.
    pub fn coordinates(coords: impl Into<Vec<f64>>) -> Self {
        CoordFilter::Coordinates(coords.into())
    }

    /// A filter matching a single detector by index (`D<id>`).
    pub fn detector(id: u64) -> Self {
        CoordFilter::Target(DemTarget::relative_detector(id))
    }

    /// A filter matching a single logical observable by index (`L<id>`).
    pub fn observable(id: u64) -> Self {
        CoordFilter::Target(DemTarget::observable(id))
    }
}

impl From<DemTarget> for CoordFilter {
    fn from(target: DemTarget) -> Self {
        CoordFilter::Target(target)
    }
}

impl From<Vec<f64>> for CoordFilter {
    fn from(coords: Vec<f64>) -> Self {
        CoordFilter::Coordinates(coords)
    }
}

impl From<&[f64]> for CoordFilter {
    fn from(coords: &[f64]) -> Self {
        CoordFilter::Coordinates(coords.to_vec())
    }
}

impl FromStr for CoordFilter {
    type Err = StimError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.is_empty() {
            return Ok(CoordFilter::all_detectors());
        }
        if let Some(rest) = s.strip_prefix('D') {
            if let Ok(id) = rest.parse::<u64>() {
                return Ok(CoordFilter::detector(id));
            }
        }
        if let Some(rest) = s.strip_prefix('L') {
            if let Ok(id) = rest.parse::<u64>() {
                return Ok(CoordFilter::observable(id));
            }
        }
        let mut coords = Vec::new();
        for part in s.split(',') {
            let trimmed = part.trim();
            if trimmed == "*" {
                coords.push(f64::NAN);
            } else {
                let value = trimmed.parse::<f64>().map_err(|_| {
                    StimError::InvalidArgument(format!("Invalid coordinate filter: '{s}'"))
                })?;
                coords.push(value);
            }
        }
        Ok(CoordFilter::Coordinates(coords))
    }
}

/// Options controlling how [`Circuit::diagram`] renders a circuit.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DiagramOptions {
    /// Which `TICK` instruction(s) to slice at.
    ///
    /// Must be `None` for [`DiagramType::TimelineText`].
    pub tick: Option<DiagramTick>,
    /// Number of rows for multi-panel diagrams (`detslice`, `timeslice`, `detslice-with-ops`).
    ///
    /// When `None`, Stim chooses a roughly square layout automatically.
    pub rows: Option<usize>,
    /// Filters selecting which detectors or logical observables to include.
    ///
    /// When empty (the default), all detectors and no logical observables are included.
    pub filter_coords: Vec<CoordFilter>,
}

/// A rendered circuit or detector error model diagram.
///
/// Implements [`fmt::Display`] to expose the rendered diagram text (ASCII art, SVG,
/// HTML, or GLTF JSON) and [`Diagram::write_to_file`] to save it directly to disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagram {
    diagram_type: DiagramType,
    content: String,
}

impl Diagram {
    /// Returns the [`DiagramType`] that produced this diagram.
    pub fn diagram_type(&self) -> DiagramType {
        self.diagram_type
    }

    /// Returns the rendered diagram contents as a string slice.
    pub fn as_str(&self) -> &str {
        &self.content
    }

    /// Consumes the diagram and returns its rendered contents as a `String`.
    pub fn into_string(self) -> String {
        self.content
    }

    /// Writes the rendered diagram contents to a file at `path`.
    pub fn write_to_file(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        std::fs::write(path, &self.content)
    }
}

impl fmt::Display for Diagram {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.content)
    }
}

impl AsRef<str> for Diagram {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl From<Diagram> for String {
    fn from(diagram: Diagram) -> Self {
        diagram.content
    }
}

fn coord_filters_to_ffi(
    filters: &[CoordFilter],
) -> Vec<ffi::circuit_convert::CircuitConvertCoordFilter> {
    filters
        .iter()
        .map(|f| match f {
            CoordFilter::Coordinates(coords) => ffi::circuit_convert::CircuitConvertCoordFilter {
                use_target: false,
                target_kind: 0,
                target_value: 0,
                coordinates: coords.clone(),
            },
            CoordFilter::Target(target) => ffi::circuit_convert::CircuitConvertCoordFilter {
                use_target: true,
                target_kind: match target.kind {
                    DemTargetKind::RelativeDetectorId => 0,
                    DemTargetKind::ObservableId => 1,
                    DemTargetKind::Separator => 2,
                },
                target_value: target.value,
                coordinates: Vec::new(),
            },
        })
        .collect()
}

impl Circuit {
    /// Renders a [`Diagram`] of the circuit in the requested [`DiagramType`].
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let circuit = Circuit::from_text("H 0\nCNOT 0 1 1 2")?;
    /// let diagram = circuit.diagram(DiagramType::TimelineText, DiagramOptions::default())?;
    /// assert!(diagram.as_str().contains("q0: -H-@-"));
    ///
    /// let sliced = Circuit::from_text("H 0\nCNOT 0 1\nTICK\nM 0 1\nDETECTOR rec[-1] rec[-2]")?;
    /// let detslice = sliced.diagram(
    ///     DiagramType::DetsliceText,
    ///     DiagramOptions {
    ///         tick: Some(DiagramTick::Single(1)),
    ///         ..Default::default()
    ///     },
    /// )?;
    /// assert_eq!(detslice.to_string(), "q0: -Z:D0-\n     |\nq1: -Z:D0-");
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn diagram(
        &self,
        diagram_type: DiagramType,
        options: DiagramOptions,
    ) -> Result<Diagram, StimError> {
        let (has_tick, tick_min, num_ticks) = match options.tick {
            None => (false, 0, u64::MAX),
            Some(DiagramTick::Single(t)) => (true, t, 1),
            Some(DiagramTick::Range(start, stop)) => {
                if stop <= start {
                    return Err(StimError::InvalidArgument(
                        "tick.stop <= tick.start".to_string(),
                    ));
                }
                (true, start, stop - start)
            }
        };
        let num_rows = options.rows.unwrap_or(0);
        let ffi_filters = coord_filters_to_ffi(&options.filter_coords);
        let content = ffi::circuit_convert::circuit_convert_circuit_diagram(
            self.as_ref(),
            diagram_type.as_str(),
            has_tick,
            tick_min,
            num_ticks,
            num_rows,
            &ffi_filters,
        )?;
        Ok(Diagram {
            diagram_type,
            content,
        })
    }
}

impl DetectorErrorModel {
    /// Renders a [`Diagram`] of the detector error model's match graph.
    ///
    /// Supports [`DiagramType::MatchgraphSvg`], [`DiagramType::MatchgraphSvgHtml`],
    /// [`DiagramType::Matchgraph3d`], and [`DiagramType::Matchgraph3dHtml`].
    /// Returns [`StimError::InvalidArgument`] for any other diagram type.
    ///
    /// # Examples
    ///
    /// ```
    /// use stim_rs::*;
    ///
    /// let dem = DetectorErrorModel::from_text("error(0.1) D0 D1\ndetector(0, 0) D0\ndetector(1, 0) D1")?;
    /// let svg = dem.diagram(DiagramType::MatchgraphSvg)?;
    /// assert!(svg.as_str().contains("<svg"));
    /// # Ok::<(), StimError>(())
    /// ```
    pub fn diagram(&self, diagram_type: DiagramType) -> Result<Diagram, StimError> {
        if !diagram_type.is_dem_supported() {
            return Err(StimError::InvalidArgument(format!(
                "Unrecognized diagram type: {}",
                diagram_type.as_str()
            )));
        }
        let content = ffi::circuit_convert::circuit_convert_dem_diagram(
            self.as_ref(),
            diagram_type.as_str(),
        )?;
        Ok(Diagram {
            diagram_type,
            content,
        })
    }
}
