use std::io::{self, BufRead, IsTerminal};

use anyhow::{Context, Result, ensure};
use zeroize::Zeroizing;

use super::args::Cli;

impl Cli {
    pub fn read_password(&mut self) -> Result<Zeroizing<String>> {
        if let Some(password) = self.password.take() {
            eprintln!("warning: --password is deprecated, use --password-stdin or --password-env");
            return Ok(Zeroizing::new(password));
        }
        if self.password_stdin {
            return read_line(io::stdin().lock());
        }
        let password = if let Some(name) = &self.password_env {
            ensure!(
                !name.is_empty() && !name.contains('='),
                "invalid password variable name"
            );
            std::env::var(name).map_err(|_| anyhow::anyhow!("password variable unavailable"))?
        } else {
            ensure!(
                io::stdin().is_terminal(),
                "use --password-stdin or --password-env for non-interactive login"
            );
            rpassword::prompt_password("Router password: ").context("could not read password")?
        };
        validate(Zeroizing::new(password))
    }
}

fn read_line(mut input: impl BufRead) -> Result<Zeroizing<String>> {
    let mut password = Zeroizing::new(String::new());
    input
        .read_line(&mut password)
        .context("could not read password")?;
    if password.ends_with('\n') {
        password.pop();
        if password.ends_with('\r') {
            password.pop();
        }
    }
    validate(password)
}

fn validate(password: Zeroizing<String>) -> Result<Zeroizing<String>> {
    ensure!(
        !password.is_empty() && !password.contains(['\0', '\r', '\n']),
        "empty or invalid password"
    );
    Ok(password)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn parse(extra: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(
            ["zte", "--model", "g5ts", "--url", "https://router.invalid"]
                .into_iter()
                .chain(extra.iter().copied())
                .chain(["status"]),
        )
    }

    #[test]
    fn exclusive_sources_and_prompt_default() {
        assert!(parse(&[]).is_ok());
        assert!(parse(&["--password-env", "TEST_VAR"]).is_ok());
        assert!(parse(&["--password-stdin"]).is_ok());
        assert!(parse(&["--password", "test", "--password-stdin"]).is_err());
        assert!(parse(&["--password", "test", "--password-env", "TEST_VAR"]).is_err());
        assert!(parse(&["--password-env", "TEST_VAR", "--password-stdin"]).is_err());
    }

    #[test]
    fn legacy_option_still_works() {
        let mut cli = parse(&["--password", "test"]).unwrap();
        assert_eq!(*cli.read_password().unwrap(), "test");
        assert!(cli.password.is_none());
    }

    #[test]
    fn reads_named_variable() {
        let mut cli = parse(&["--password-env", "CARGO_PKG_NAME"]).unwrap();
        assert_eq!(*cli.read_password().unwrap(), env!("CARGO_PKG_NAME"));
    }

    #[test]
    fn reads_only_one_line() {
        let mut input = &b" test \r\nnext\n"[..];
        assert_eq!(*read_line(&mut input).unwrap(), " test ");
        assert_eq!(input, b"next\n");
        assert_eq!(*read_line(&b"test"[..]).unwrap(), "test");
    }

    #[test]
    fn rejects_invalid_input() {
        for value in ["", "\n", "\r\n", "a\0b", "a\rb"] {
            assert!(read_line(value.as_bytes()).is_err());
        }
        assert!(
            parse(&["--password-env", "INVALID=NAME"])
                .unwrap()
                .read_password()
                .is_err()
        );
    }
}
