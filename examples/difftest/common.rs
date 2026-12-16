//! Canonical result formatting; mirrors `tools/difftest/common.py` exactly.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::error::Error;

pub type R = Result<String, Box<dyn Error>>;

/// Convenience for producing an error from a message.
pub fn fail<T>(msg: impl Into<String>) -> Result<T, Box<dyn Error>> {
    Err(msg.into().into())
}

pub fn b(x: bool) -> String {
    if x { "1" } else { "0" }.to_string()
}

pub fn bits<I: IntoIterator<Item = B>, B: std::borrow::Borrow<bool>>(xs: I) -> String {
    xs.into_iter()
        .map(|x| if *x.borrow() { '1' } else { '0' })
        .collect()
}

pub fn f(x: f64) -> String {
    format!("{:016x}", x.to_bits())
}

pub fn fl<I: IntoIterator<Item = F>, F: Into<f64>>(xs: I) -> String {
    l(xs.into_iter().map(|x| f(x.into())))
}

pub fn c(re: f64, im: f64) -> String {
    format!("{}+{}", f(re), f(im))
}

pub fn l<I: IntoIterator<Item = S>, S: AsRef<str>>(xs: I) -> String {
    let parts: Vec<String> = xs.into_iter().map(|s| s.as_ref().to_string()).collect();
    format!("[{}]", parts.join(","))
}

pub fn ints<I: IntoIterator<Item = T>, T: std::fmt::Display>(xs: I) -> String {
    l(xs.into_iter().map(|x| x.to_string()))
}

pub fn coords<V: AsRef<[f64]>>(d: &BTreeMap<u64, V>) -> String {
    let parts: Vec<String> = d
        .iter()
        .map(|(k, v)| format!("{}:{}", k, fl(v.as_ref().iter().copied())))
        .collect();
    format!("{{{}}}", parts.join(","))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|x| format!("{:02x}", x)).collect()
}

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn unesc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(ch) = it.next() {
        if ch == '\\' {
            match it.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

// ---- argument parsing helpers (python sends `str(x)` of ints/floats/bools) ----

pub fn arg<'a>(a: &'a [String], i: usize) -> Result<&'a str, Box<dyn Error>> {
    a.get(i)
        .map(|s| s.as_str())
        .ok_or_else(|| format!("missing arg {i}").into())
}

pub fn a_u64(a: &[String], i: usize) -> Result<u64, Box<dyn Error>> {
    Ok(arg(a, i)?.parse()?)
}

pub fn a_i64(a: &[String], i: usize) -> Result<i64, Box<dyn Error>> {
    Ok(arg(a, i)?.parse()?)
}

pub fn a_usize(a: &[String], i: usize) -> Result<usize, Box<dyn Error>> {
    Ok(arg(a, i)?.parse()?)
}

pub fn a_f64(a: &[String], i: usize) -> Result<f64, Box<dyn Error>> {
    Ok(arg(a, i)?.parse()?)
}

pub fn a_bool(a: &[String], i: usize) -> Result<bool, Box<dyn Error>> {
    match arg(a, i)? {
        "True" | "1" | "true" => Ok(true),
        "False" | "0" | "false" => Ok(false),
        other => fail(format!("bad bool {other:?}")),
    }
}

/// `None` (python) -> None, otherwise parsed.
pub fn a_opt_i64(a: &[String], i: usize) -> Result<Option<i64>, Box<dyn Error>> {
    match arg(a, i)? {
        "None" => Ok(None),
        s => Ok(Some(s.parse()?)),
    }
}

/// Whitespace/comma separated list of values (python side sends `" ".join(...)`).
pub fn split_list<T: std::str::FromStr>(s: &str) -> Result<Vec<T>, Box<dyn Error>>
where
    T::Err: Error + 'static,
{
    let mut out = Vec::new();
    for tok in s.split(|c: char| c == ',' || c.is_whitespace()) {
        if !tok.is_empty() {
            out.push(tok.parse()?);
        }
    }
    Ok(out)
}
