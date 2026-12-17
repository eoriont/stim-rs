use crate::ffi;
use crate::StimError;

/// Runs Stim's command-line interface with the given arguments and returns its exit code.
///
/// Mirrors `stim.main(command_line_args=...)`. An exit code of `0` means success and a non-zero
/// exit code means failure. Note that Stim catches many invalid-argument errors internally,
/// prints them to stderr, and returns a non-zero exit code; other errors are returned as `Err`.
///
/// # Known upstream bugs
/// This runs Stim's own command line code. As in official Stim, `diagram` with a slice type such as
/// `timeslice-svg` and a `--tick` range that contains nothing to draw divides by zero, which kills
/// the process. So does a timeline of a circuit that has detectors but no qubits.
/// [`Circuit::diagram`](crate::Circuit::diagram) returns an error for these inputs.
///
/// `explain_errors` and `diagram` read uninitialized memory, and can print garbage coordinates, for a
/// circuit that gives a qubit coordinates more than once inside a `REPEAT` block without shifting
/// enough coordinates. The corresponding [`Circuit`](crate::Circuit) methods return an error.
///
/// `m2d` and `sample_dem --replay_err_in` write out of bounds if given a `hits` file that contains an
/// index which is too large. Only pass `hits` files that you trust. The corresponding methods check.
///
/// # Examples
/// ```
/// use stim_rs::*;
///
/// let dir = std::env::temp_dir();
/// let path = dir.join(format!("stim_rs_doc_cli_{}.stim", std::process::id()));
/// let code = main([
///     "gen",
///     "--code=repetition_code",
///     "--task=memory",
///     "--rounds=2",
///     "--distance=2",
///     "--out",
///     path.to_str().unwrap(),
/// ])?;
/// assert_eq!(code, 0);
/// let generated = std::fs::read_to_string(&path).unwrap();
/// let _ = std::fs::remove_file(&path);
/// assert!(generated.contains("OBSERVABLE_INCLUDE(0)"));
/// # Ok::<(), StimError>(())
/// ```
pub fn main<I, S>(command_line_args: I) -> Result<i32, StimError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut args = Vec::new();
    for arg in command_line_args {
        let s = arg.as_ref();
        if s.contains('\0') {
            return Err(StimError::InvalidArgument(
                "command line argument must not contain interior NUL bytes".into(),
            ));
        }
        args.push(s.to_owned());
    }
    Ok(ffi::sampling::sampling_main(&args)?)
}
