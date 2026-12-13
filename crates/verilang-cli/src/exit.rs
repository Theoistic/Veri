//! The exit codes of output.md section 7, "Command-line behaviour".

use std::process::ExitCode;

/// How a `veri` command ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// 0: the program ran, `veri check` found no error, or a format command
    /// succeeded. A `check` that is false still exits with 0.
    Success,
    /// 1: the program has an error, `veri format` met a parse error, or
    /// `veri format --check` found a file that is not canonical.
    Failure,
    /// 2: the command was used wrongly, or a file cannot be read.
    UsedWrongly,
}

impl Exit {
    /// The number the process exits with.
    pub fn code(self) -> u8 {
        match self {
            Exit::Success => 0,
            Exit::Failure => 1,
            Exit::UsedWrongly => 2,
        }
    }
}

impl From<Exit> for ExitCode {
    fn from(exit: Exit) -> ExitCode {
        ExitCode::from(exit.code())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_those_of_output_md() {
        assert_eq!(Exit::Success.code(), 0);
        assert_eq!(Exit::Failure.code(), 1);
        assert_eq!(Exit::UsedWrongly.code(), 2);
        assert_eq!(ExitCode::from(Exit::UsedWrongly), ExitCode::from(2));
    }
}
