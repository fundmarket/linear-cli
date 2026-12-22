use anyhow::Result;
use anyhow::bail;
use std::env::VarError;

const READ_ONLY_VAR: &str = "LINEAR_READONLY";

pub fn read_only_mode() -> Result<bool> {
    parse(std::env::var(READ_ONLY_VAR))
}

fn parse(value: Result<String, VarError>) -> Result<bool> {
    let invalid = match value {
        Ok(value) if value == "1" => return Ok(true),
        Ok(value) if value == "0" => return Ok(false),
        Err(VarError::NotPresent) => return Ok(false),
        Ok(value) => value.into(),
        Err(VarError::NotUnicode(value)) => value,
    };
    bail!("invalid value for {READ_ONLY_VAR}: {invalid:?} (expected \"0\" or \"1\")")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_turns_it_on() {
        assert!(parse(Ok("1".to_owned())).unwrap());
    }

    #[test]
    fn zero_and_unset_leave_it_off() {
        assert!(!parse(Ok("0".to_owned())).unwrap());
        assert!(!parse(Err(VarError::NotPresent)).unwrap());
    }

    #[test]
    fn other_values_are_errors() {
        for value in ["", "true", " 1"] {
            let error = parse(Ok(value.to_owned())).unwrap_err().to_string();
            assert!(error.contains(&format!("{value:?}")), "{error}");
        }
    }

    #[test]
    fn a_value_that_is_not_unicode_is_an_error() {
        let error = parse(Err(VarError::NotUnicode("raw".into()))).unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid value for LINEAR_READONLY: \"raw\" (expected \"0\" or \"1\")"
        );
    }
}
