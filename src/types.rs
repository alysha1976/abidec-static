//! Static ABI type descriptors.

use std::fmt;

/// A statically sized ABI type accepted by the decoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeSpec {
    Uint(usize),
    Int(usize),
    Address,
    Bool,
    Bytes32,
}

impl TypeSpec {
    /// Parse a canonical ABI type name such as `uint256`, `int8` or `bytes32`.
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "address" => return Ok(TypeSpec::Address),
            "bool" => return Ok(TypeSpec::Bool),
            "bytes32" => return Ok(TypeSpec::Bytes32),
            _ => {}
        }
        if let Some(rest) = name.strip_prefix("uint") {
            return width(rest).map(TypeSpec::Uint);
        }
        if let Some(rest) = name.strip_prefix("int") {
            return width(rest).map(TypeSpec::Int);
        }
        Err(format!("unsupported type {name:?}"))
    }

    /// Canonical name used when printing decoded values.
    pub fn name(self) -> String {
        match self {
            TypeSpec::Uint(bits) => format!("uint{bits}"),
            TypeSpec::Int(bits) => format!("int{bits}"),
            TypeSpec::Address => "address".to_string(),
            TypeSpec::Bool => "bool".to_string(),
            TypeSpec::Bytes32 => "bytes32".to_string(),
        }
    }

    /// Number of bytes a value of this type occupies inside a word.
    pub fn width_bytes(self) -> usize {
        match self {
            TypeSpec::Uint(bits) | TypeSpec::Int(bits) => bits / 8,
            TypeSpec::Address => 20,
            TypeSpec::Bool => 1,
            TypeSpec::Bytes32 => 32,
        }
    }
}

fn width(raw: &str) -> Result<usize, String> {
    if raw.is_empty() {
        return Ok(256);
    }
    let bits: usize = raw.parse().map_err(|_| format!("bad width {raw:?}"))?;
    if bits % 8 != 0 || bits < 8 || bits > 256 {
        return Err(format!("width {bits} is not a multiple of 8 in 8..=256"));
    }
    Ok(bits)
}

impl fmt::Display for TypeSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&(*self).name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bare_widths_as_256() {
        assert_eq!(TypeSpec::parse("uint").unwrap(), TypeSpec::Uint(256));
        assert_eq!(TypeSpec::parse("int").unwrap(), TypeSpec::Int(256));
    }

    #[test]
    fn parses_explicit_widths() {
        assert_eq!(TypeSpec::parse("int8").unwrap(), TypeSpec::Int(8));
        assert_eq!(TypeSpec::parse("uint248").unwrap(), TypeSpec::Uint(248));
    }

    #[test]
    fn rejects_misaligned_widths() {
        assert!(TypeSpec::parse("uint12").is_err());
        assert!(TypeSpec::parse("uint264").is_err());
        assert!(TypeSpec::parse("uint0").is_err());
    }

    #[test]
    fn names_round_trip() {
        for raw in ["uint256", "int8", "address", "bool", "bytes32"] {
            let spec = TypeSpec::parse(raw).unwrap();
            assert_eq!(spec.name(), raw);
        }
    }
}
