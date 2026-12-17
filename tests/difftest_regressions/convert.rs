use std::str::FromStr;
use stim_rs::*;

#[test]
fn diagram_type_rejects_matchgraph_html_aliases() -> Result<(), StimError> {
    // Verified with `/home/tarr/stim-rs/pyref/bin/python`:
    //   c = stim.Circuit("R 0\nX_ERROR(0.01) 0\nM 0\nDETECTOR(0, 0) rec[-1]")
    //   d = c.detector_error_model()
    //   c.diagram("matchgraph-html")       -> ValueError: Unrecognized diagram type: matchgraph-html
    //   c.diagram("match-graph-html")      -> ValueError: Unrecognized diagram type: match-graph-html
    //   d.diagram("matchgraph-html")       -> ValueError: Unrecognized diagram type: matchgraph-html
    //   d.diagram("match-graph-html")      -> ValueError: Unrecognized diagram type: match-graph-html
    //   c.diagram("matchgraph-svg-html")   -> OK
    //   c.diagram("match-graph-svg-html")  -> OK
    //   d.diagram("matchgraph-svg-html")   -> OK
    //   d.diagram("match-graph-svg-html")  -> OK
    assert!(matches!(
        DiagramType::from_str("matchgraph-html"),
        Err(StimError::InvalidArgument(_))
    ));
    assert!(matches!(
        DiagramType::from_str("match-graph-html"),
        Err(StimError::InvalidArgument(_))
    ));
    assert_eq!(
        DiagramType::from_str("matchgraph-svg-html")?,
        DiagramType::MatchgraphSvgHtml
    );
    assert_eq!(
        DiagramType::from_str("match-graph-svg-html")?,
        DiagramType::MatchgraphSvgHtml
    );

    let c = Circuit::from_text("R 0\nX_ERROR(0.01) 0\nM 0\nDETECTOR(0, 0) rec[-1]")?;
    let dem = DetectorErrorModel::from_circuit(&c, DemOptions::default())?;
    let c_html = c.diagram(DiagramType::MatchgraphSvgHtml, DiagramOptions::default())?;
    let d_html = dem.diagram(DiagramType::MatchgraphSvgHtml)?;
    assert_eq!(c_html, d_html);
    assert!(c_html.as_str().contains("<iframe"));
    Ok(())
}

#[test]
fn slices_past_the_end_are_drawn_blank() -> Result<(), StimError> {
    // Python: str(stim.Circuit("MY(0.0246) 2\nMR(0.06) !2 1\nH_XY 1").diagram("detslice-with-ops-svg", tick=range(2, 5), rows=2))
    // has viewBox="0 0 270.9 270.9" and the labels "Tick 2", "Tick 3" and "Tick 4".
    let c = Circuit::from_text("MY(0.0246) 2\nMR(0.06) !2 1\nH_XY 1")?;
    let svg = c.diagram(
        DiagramType::DetsliceWithOpsSvg,
        DiagramOptions {
            tick: Some(DiagramTick::Range(2, 5)),
            rows: Some(2),
            ..Default::default()
        },
    )?;
    assert!(svg.as_str().contains("viewBox=\"0 0 270.9 270.9\""));
    for label in [">Tick 2<", ">Tick 3<", ">Tick 4<"] {
        assert!(svg.as_str().contains(label), "{label}");
    }
    Ok(())
}

#[test]
fn timeline_of_detectors_without_qubits_is_an_error() -> Result<(), StimError> {
    // Official python stim segfaults on each of these for both timeline types.
    for text in [
        "DETECTOR(1, 0)",
        "TICK\nDETECTOR",
        "OBSERVABLE_INCLUDE(0)",
        "REPEAT 2 {\n    DETECTOR(1)\n}",
    ] {
        let c = Circuit::from_text(text)?;
        for t in [DiagramType::TimelineText, DiagramType::TimelineSvg] {
            assert!(c.diagram(t, DiagramOptions::default()).is_err(), "{text}");
        }
        // These work in python.
        for t in [DiagramType::TimesliceSvg, DiagramType::DetsliceText] {
            assert!(c.diagram(t, DiagramOptions::default()).is_ok(), "{text}");
        }
    }
    // With no detectors there is nothing to misplace, and python draws it.
    assert!(Circuit::from_text("TICK")?
        .diagram(DiagramType::TimelineText, DiagramOptions::default())
        .is_ok());
    Ok(())
}
