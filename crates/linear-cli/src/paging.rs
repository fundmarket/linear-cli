use clap::Arg;
use clap::Args;
use linear_api::PageArgs;

/// Largest page Linear returns.
const MAX_LIMIT: i64 = 250;

/// Paging options shared by list commands.
///
/// `--limit` has no default of its own: each command sets one with
/// `#[command(mut_arg("limit", default_limit("N")))]`, and parsing fails
/// without it.
#[derive(Debug, Args)]
pub struct Paging {
    /// Maximum number of results (1–250)
    #[arg(
        long,
        required = false,
        value_parser = clap::value_parser!(u32).range(1..=MAX_LIMIT),
    )]
    pub limit: u32,
    /// Return the page after this cursor (`pageInfo.endCursor` of the previous page)
    #[arg(long, value_name = "CURSOR")]
    pub after: Option<String>,
    /// Return the page before this cursor, nearest first (`pageInfo.startCursor` of a page read
    /// forward, `pageInfo.endCursor` of one read backward)
    #[arg(long, value_name = "CURSOR", conflicts_with = "after")]
    pub before: Option<String>,
}

impl Paging {
    /// `--limit` counts forward from `--after` (or the start), or backward
    /// from `--before`.
    pub fn page_args(&self) -> PageArgs {
        match &self.before {
            Some(before) => PageArgs {
                last: Some(self.limit),
                before: Some(before.clone()),
                ..PageArgs::default()
            },
            None => PageArgs {
                first: Some(self.limit),
                after: self.after.clone(),
                ..PageArgs::default()
            },
        }
    }
}

/// Sets the default `--limit` of a command that flattens [`Paging`].
pub fn default_limit(limit: &'static str) -> impl FnOnce(Arg) -> Arg {
    move |arg| arg.default_value(limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Debug, Parser)]
    #[command(mut_arg("limit", default_limit("20")))]
    struct Cli {
        #[command(flatten)]
        paging: Paging,
    }

    fn parse(args: &[&str]) -> Result<Paging, clap::Error> {
        Cli::try_parse_from(std::iter::once(&"linear").chain(args)).map(|cli| cli.paging)
    }

    #[test]
    fn limit_defaults_per_command() {
        assert_eq!(
            parse(&[]).unwrap().page_args(),
            PageArgs {
                first: Some(20),
                ..PageArgs::default()
            }
        );
    }

    #[test]
    fn after_pages_forward() {
        assert_eq!(
            parse(&["--limit", "5", "--after", "abc"])
                .unwrap()
                .page_args(),
            PageArgs {
                first: Some(5),
                after: Some("abc".to_owned()),
                ..PageArgs::default()
            }
        );
    }

    #[test]
    fn before_pages_backward() {
        assert_eq!(
            parse(&["--limit", "5", "--before", "abc"])
                .unwrap()
                .page_args(),
            PageArgs {
                last: Some(5),
                before: Some("abc".to_owned()),
                ..PageArgs::default()
            }
        );
        assert_eq!(
            parse(&["--before", "abc"]).unwrap().page_args(),
            PageArgs {
                last: Some(20),
                before: Some("abc".to_owned()),
                ..PageArgs::default()
            }
        );
    }

    #[test]
    fn after_conflicts_with_before() {
        assert!(parse(&["--after", "a", "--before", "b"]).is_err());
    }

    #[test]
    fn limit_must_be_between_1_and_250() {
        assert!(parse(&["--limit", "0"]).is_err());
        assert!(parse(&["--limit", "251"]).is_err());
        assert!(parse(&["--limit", "-1"]).is_err());
        assert_eq!(parse(&["--limit", "1"]).unwrap().limit, 1);
        assert_eq!(parse(&["--limit", "250"]).unwrap().limit, 250);
    }
}
