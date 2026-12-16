use crate::{ffi, GateTarget};

/// A single (non-`REPEAT`) circuit instruction. Mirrors `stim.CircuitInstruction`.
#[derive(Debug, Clone, PartialEq)]
pub struct CircuitInstruction {
    pub(crate) name: String,
    pub(crate) targets: Vec<GateTarget>,
    pub(crate) args: Vec<f64>,
    pub(crate) tag: String,
}

impl From<&CircuitInstruction> for ffi::RawInstruction {
    fn from(inst: &CircuitInstruction) -> Self {
        Self {
            name: inst.name.clone(),
            targets: inst.targets.iter().map(|t| t.raw()).collect(),
            args: inst.args.clone(),
            tag: inst.tag.clone(),
        }
    }
}

impl From<ffi::RawInstruction> for CircuitInstruction {
    fn from(raw: ffi::RawInstruction) -> Self {
        Self {
            name: raw.name,
            targets: raw.targets.into_iter().map(GateTarget::from_raw).collect(),
            args: raw.args,
            tag: raw.tag,
        }
    }
}
