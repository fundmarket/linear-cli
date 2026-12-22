use anyhow::Context;
use anyhow::Result;
use serde::Serialize;
use std::io;
use std::io::Write;

pub fn print_json<T: Serialize>(value: &T) -> Result<()> {
    print_line(&serde_json::to_string_pretty(value)?)
}

/// Writes `text` and a newline to stdout.
///
/// Succeeds if the reader of stdout has gone away, as in `linear issue list |
/// head -1`: the command did its work, and its exit code should say so.
pub fn print_line(text: &str) -> Result<()> {
    write_line(io::stdout().lock(), text)
}

fn write_line(mut out: impl Write, text: &str) -> Result<()> {
    // An error in the flush at exit would be lost, so flush here.
    match writeln!(out, "{text}").and_then(|()| out.flush()) {
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result.context("failed to write to stdout"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufWriter;
    use std::io::ErrorKind;

    /// Fails every write with an error of the given kind.
    struct Failing(ErrorKind);

    impl Write for Failing {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(self.0.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn writes_the_text_and_a_newline() {
        let mut out = Vec::new();
        write_line(&mut out, "a\nb").unwrap();
        assert_eq!(out, b"a\nb\n");
    }

    #[test]
    fn broken_pipe_is_not_an_error() {
        write_line(Failing(ErrorKind::BrokenPipe), "text").unwrap();
        write_line(BufWriter::new(Failing(ErrorKind::BrokenPipe)), "text").unwrap();
    }

    #[test]
    fn other_errors_are_reported() {
        let error = write_line(Failing(ErrorKind::StorageFull), "text").unwrap_err();
        assert_eq!(error.to_string(), "failed to write to stdout");
    }

    #[test]
    fn errors_in_buffered_output_are_reported() {
        let out = BufWriter::new(Failing(ErrorKind::StorageFull));
        assert!(write_line(out, "text").is_err());
    }
}
