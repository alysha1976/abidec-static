//! Command line front end for the static ABI decoder.

mod decode;
mod types;

use std::env;
use std::process::ExitCode;

use decode::{decode_words, parse_words};
use types::TypeSpec;

const USAGE: &str = "usage: abidec <types> <hex-data>  (comma separated types, 0x-prefixed or bare payload)";

#[derive(Debug)]
enum Failure {
    Usage(String),
    Decode(String),
}

impl Failure {
    fn code(&self) -> u8 {
        match self {
            Failure::Usage(_) => 2,
            Failure::Decode(_) => 1,
        }
    }

    fn message(&self) -> &str {
        match self {
            Failure::Usage(message) | Failure::Decode(message) => message,
        }
    }
}

fn parse_type_list(raw: &str) -> Result<Vec<TypeSpec>, Failure> {
    let mut specs = Vec::new();
    for item in raw.split(',') {
        let name = item.trim();
        if name.is_empty() {
            return Err(Failure::Usage("empty type name in list".to_string()));
        }
        specs.push(TypeSpec::parse(name).map_err(Failure::Usage)?);
    }
    Ok(specs)
}

fn run(args: &[String]) -> Result<Vec<String>, Failure> {
    if args.len() == 1 {
        match args[0].as_str() {
            "-h" | "--help" => return Ok(vec![USAGE.to_string()]),
            "-V" | "--version" => {
                return Ok(vec![format!("abidec {}", env!("CARGO_PKG_VERSION"))]);
            }
            _ => {}
        }
    }
    if args.len() != 2 {
        return Err(Failure::Usage(format!(
            "expected 2 arguments, got {} ({USAGE})",
            args.len()
        )));
    }
    let specs = parse_type_list(&args[0])?;
    let words = parse_words(&args[1]).map_err(|err| Failure::Decode(err.to_string()))?;
    decode_words(&specs, &words).map_err(|err| Failure::Decode(err.to_string()))
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(failure) => {
            eprintln!("{}", failure.message());
            ExitCode::from(failure.code())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_prints_usage() {
        let lines = run(&["--help".to_string()]).expect("help runs");
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("usage:"));
    }

    #[test]
    fn version_prints_crate_version() {
        let lines = run(&["--version".to_string()]).expect("version runs");
        assert_eq!(lines, vec![format!("abidec {}", env!("CARGO_PKG_VERSION"))]);
    }

    #[test]
    fn missing_arguments_are_usage_errors() {
        let failure = run(&["uint256".to_string()]).expect_err("should fail");
        assert_eq!(failure.code(), 2);
    }

    #[test]
    fn decodes_two_words() {
        let uint_word = format!("{}1f", "00".repeat(31));
        let address_word = format!("{}{}", "00".repeat(12), "11".repeat(20));
        let payload = format!("0x{uint_word}{address_word}");
        let lines = run(&["uint256,address".to_string(), payload]).expect("decodes");
        assert_eq!(lines[0], "uint256 31");
        assert_eq!(lines[1], format!("address 0x{}", "11".repeat(20)));
    }
}
