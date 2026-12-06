//! Hostile-input JSON helpers: strict typed accessors, unknown-key rejection, bounded strings,
//! and canonical serialization for content hashing (`Phase 5 §7.1`, `§19`).

use std::collections::BTreeMap;

use ravz_doc::{codes, JsonValue};

use crate::diagnostics::ExtDiag;
use crate::limits::ExtensionLimits;

pub(crate) type Map = BTreeMap<String, JsonValue>;

#[derive(Clone)]
pub(crate) struct Ctx<'a> {
    pub ext: &'a str,
    pub path: String,
    pub lim: &'a ExtensionLimits,
}

impl<'a> Ctx<'a> {
    pub fn new(ext: &'a str, lim: &'a ExtensionLimits) -> Self {
        Self {
            ext,
            path: "manifest".to_owned(),
            lim,
        }
    }

    pub fn child(&self, name: &str) -> Ctx<'a> {
        Ctx {
            ext: self.ext,
            path: format!("{}.{name}", self.path),
            lim: self.lim,
        }
    }

    pub fn idx(&self, name: &str, i: usize) -> Ctx<'a> {
        Ctx {
            ext: self.ext,
            path: if name.is_empty() {
                format!("{}[{i}]", self.path)
            } else {
                format!("{}.{name}[{i}]", self.path)
            },
            lim: self.lim,
        }
    }

    pub fn err(&self, msg: impl Into<String>) -> ExtDiag {
        ExtDiag::error(codes::EXT_001, self.ext, format!("{}: {}", self.path, msg.into()))
    }

    pub fn obj<'b>(&self, v: &'b JsonValue) -> Result<&'b Map, ExtDiag> {
        v.as_object().ok_or_else(|| self.err("expected an object"))
    }

    /// Unknown fields are rejected; extensibility is by contribution kind (`§7.1`).
    pub fn known(&self, m: &Map, allowed: &[&str]) -> Result<(), ExtDiag> {
        for k in m.keys() {
            if !allowed.contains(&k.as_str()) {
                return Err(self.err(format!("unknown field '{}'", k.chars().take(32).collect::<String>())));
            }
        }
        Ok(())
    }

    pub fn check_string(&self, s: &str) -> Result<(), ExtDiag> {
        if s.len() > self.lim.max_string_bytes {
            return Err(ExtDiag::error(
                codes::LIM_EXT_STRING,
                self.ext,
                format!("{}: string exceeds {} bytes", self.path, self.lim.max_string_bytes),
            ));
        }
        if s.chars().any(char::is_control) {
            return Err(self.err("control characters are not allowed in strings"));
        }
        Ok(())
    }

    pub fn req_str(&self, m: &Map, key: &str) -> Result<String, ExtDiag> {
        match m.get(key) {
            Some(JsonValue::String(s)) => {
                self.check_string(s)?;
                Ok(s.clone())
            }
            Some(_) => Err(self.err(format!("'{key}' must be a string"))),
            None => Err(self.err(format!("missing required field '{key}'"))),
        }
    }

    pub fn opt_str(&self, m: &Map, key: &str) -> Result<Option<String>, ExtDiag> {
        match m.get(key) {
            None | Some(JsonValue::Null) => Ok(None),
            Some(JsonValue::String(s)) => {
                self.check_string(s)?;
                Ok(Some(s.clone()))
            }
            Some(_) => Err(self.err(format!("'{key}' must be a string"))),
        }
    }

    pub fn opt_bool(&self, m: &Map, key: &str, default: bool) -> Result<bool, ExtDiag> {
        match m.get(key) {
            None => Ok(default),
            Some(JsonValue::Bool(b)) => Ok(*b),
            Some(_) => Err(self.err(format!("'{key}' must be a boolean"))),
        }
    }

    pub fn opt_int(&self, m: &Map, key: &str) -> Result<Option<i64>, ExtDiag> {
        match m.get(key) {
            None | Some(JsonValue::Null) => Ok(None),
            Some(JsonValue::Int(n)) => Ok(Some(*n)),
            Some(_) => Err(self.err(format!("'{key}' must be an integer (floats are rejected)"))),
        }
    }

    pub fn array<'b>(
        &self,
        m: &'b Map,
        key: &str,
        max: usize,
    ) -> Result<Option<&'b [JsonValue]>, ExtDiag> {
        match m.get(key) {
            None => Ok(None),
            Some(JsonValue::Array(a)) => {
                if a.len() > max {
                    return Err(ExtDiag::error(
                        codes::LIM_EXT_CONTRIBUTIONS,
                        self.ext,
                        format!("{}.{key}: {} entries exceeds limit {max}", self.path, a.len()),
                    ));
                }
                Ok(Some(a))
            }
            Some(_) => Err(self.err(format!("'{key}' must be an array"))),
        }
    }

    pub fn str_list(&self, m: &Map, key: &str, max: usize) -> Result<Vec<String>, ExtDiag> {
        let Some(a) = self.array(m, key, max)? else {
            return Ok(Vec::new());
        };
        let c = self.child(key);
        a.iter()
            .map(|v| match v {
                JsonValue::String(s) => {
                    c.check_string(s)?;
                    Ok(s.clone())
                }
                _ => Err(c.err("entries must be strings")),
            })
            .collect()
    }
}

/// Canonical (sorted-key, no whitespace) serialization used for content hashing.
pub(crate) fn canonical_json(v: &JsonValue) -> String {
    let mut out = String::new();
    write_canonical(v, &mut out);
    out
}

fn write_canonical(v: &JsonValue, out: &mut String) {
    match v {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Int(n) => out.push_str(&n.to_string()),
        JsonValue::Float(f) => out.push_str(&format!("{:?}", f.as_f64())),
        JsonValue::String(s) => write_str(s, out),
        JsonValue::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(x, out);
            }
            out.push(']');
        }
        JsonValue::Object(m) => {
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_str(k, out);
                out.push(':');
                write_canonical(x, out);
            }
            out.push('}');
        }
    }
}

fn write_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}
