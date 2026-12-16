#[cxx::bridge(namespace = "stimrs")]
mod bridge {
    #[allow(dead_code)]
    unsafe extern "C++" {
        include!("stim_rs/circuit_analysis.h");

        type CircuitHandle = crate::ffi::CircuitHandle;
        type DetectorErrorModelHandle = crate::ffi::DetectorErrorModelHandle;
        type PauliStringHandle = crate::ffi::PauliStringHandle;
        type TableauHandle = crate::ffi::TableauHandle;
        type CliffordStringHandle = crate::ffi::CliffordStringHandle;
        type FlowHandle = crate::ffi::FlowHandle;
        type RawInstruction = crate::ffi::RawInstruction;
    }
}

#[allow(unused_imports)]
pub(crate) use bridge::*;
