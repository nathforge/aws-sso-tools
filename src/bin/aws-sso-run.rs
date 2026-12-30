use std::ffi::CString;
use std::process::{Command, Stdio};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.is_empty() {
        eprintln!("usage: aws-sso-run <command> [args...]");
        std::process::exit(1);
    }

    if !skips_login(&args) {
        let status = Command::new(aws_sso_tools::sibling_bin("aws-sso-maybe-login"))
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
            .unwrap_or_else(|e| {
                eprintln!("error: failed to run aws-sso-maybe-login: {e}");
                std::process::exit(1);
            });

        if !status.success() {
            std::process::exit(status.code().unwrap_or(1));
        }
    }

    let prog = CString::new(args[0].as_str()).unwrap();
    let cargs: Vec<CString> = args
        .iter()
        .map(|a| CString::new(a.as_str()).unwrap())
        .collect();

    match nix::unistd::execvp(&prog, &cargs) {
        Ok(_) => unreachable!(),
        Err(e) => {
            eprintln!("error: failed to exec {}: {e}", args[0]);
            std::process::exit(1);
        }
    }
}

/// AWS CLI global options which take their value as a separate argument.
const AWS_VALUE_OPTIONS: &[&str] = &[
    "--ca-bundle",
    "--cli-binary-format",
    "--cli-connect-timeout",
    "--cli-error-format",
    "--cli-read-timeout",
    "--color",
    "--endpoint-url",
    "--output",
    "--profile",
    "--query",
    "--region",
];

/// `aws sso` and `aws configure` manage credentials themselves, so logging in
/// first is unwanted: `aws sso login` would otherwise log in twice.
fn skips_login(args: &[String]) -> bool {
    let mut args = args.iter().map(String::as_str);

    let is_aws = args
        .next()
        .is_some_and(|prog| std::path::Path::new(prog).file_name() == Some("aws".as_ref()));
    if !is_aws {
        return false;
    }

    // The first argument that isn't a global option or its value is the command.
    while let Some(arg) = args.next() {
        if AWS_VALUE_OPTIONS.contains(&arg) {
            args.next();
        } else if !arg.starts_with('-') {
            return matches!(arg, "sso" | "configure");
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skips(command: &str) -> bool {
        let args: Vec<String> = command.split_whitespace().map(str::to_owned).collect();
        skips_login(&args)
    }

    #[test]
    fn skips_sso_and_configure_commands() {
        assert!(skips("aws sso login"));
        assert!(skips("aws sso logout"));
        assert!(skips("aws configure sso"));
        assert!(skips("/opt/homebrew/bin/aws sso login"));
    }

    #[test]
    fn skips_when_global_options_come_first() {
        assert!(skips("aws --profile dev sso login"));
        assert!(skips("aws --profile=dev --debug sso login"));
    }

    #[test]
    fn does_not_skip_other_aws_commands() {
        assert!(!skips("aws sts get-caller-identity"));
        assert!(!skips("aws s3 cp sso configure"));
        assert!(!skips("aws --profile sso s3 ls"));
        assert!(!skips("aws --version"));
    }

    #[test]
    fn does_not_skip_other_programs() {
        assert!(!skips("terraform sso"));
        assert!(!skips("./start-my-service configure"));
    }
}
