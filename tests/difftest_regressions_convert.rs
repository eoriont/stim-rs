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
