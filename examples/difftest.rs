//! Differential-testing backend for `tools/difftest/difftest.py`.
//!
//! Reads one case per stdin line (`op<TAB>arg<TAB>arg...`, with `\\`, `\t`, `\n`, `\r` escaped)
//! and writes one line per case: `OK<TAB>result`, `ERR<TAB>message`, or `PANIC<TAB>message`.
//! Results use the canonical formats of `examples/difftest/common.rs`.

#[path = "difftest/common.rs"]
mod common;

#[path = "difftest/algebra.rs"]
mod algebra;
#[path = "difftest/analysis.rs"]
mod analysis;
#[path = "difftest/circuit.rs"]
mod circuit;
#[path = "difftest/convert.rs"]
mod convert;
#[path = "difftest/dem.rs"]
mod dem;
#[path = "difftest/gates.rs"]
mod gates;
#[path = "difftest/sampling.rs"]
mod sampling;
#[path = "difftest/sim.rs"]
mod sim;

use std::io::{BufRead, Write};

type Dispatch = fn(&str, &[String]) -> Option<common::R>;

const AREAS: &[Dispatch] = &[
    circuit::run,
    analysis::run,
    convert::run,
    dem::run,
    algebra::run,
    gates::run,
    sim::run,
    sampling::run,
];

fn run_case(op: &str, args: &[String]) -> (String, String) {
    for area in AREAS {
        if let Some(result) = area(op, args) {
            return match result {
                Ok(s) => ("OK".into(), s),
                Err(e) => ("ERR".into(), e.to_string()),
            };
        }
    }
    ("UNKNOWN".into(), op.to_string())
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line.expect("stdin");
        let mut fields = line.split('\t').map(common::unesc);
        let op = fields.next().unwrap_or_default();
        let args: Vec<String> = fields.collect();
        let (status, result) = match std::panic::catch_unwind(|| run_case(&op, &args)) {
            Ok(x) => x,
            Err(p) => {
                let msg = p
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                ("PANIC".into(), msg)
            }
        };
        let mut out = stdout.lock();
        writeln!(out, "{}\t{}", status, common::esc(&result)).expect("stdout");
        out.flush().expect("stdout");
    }
}
