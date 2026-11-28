use std::io::IsTerminal;
use std::process::ExitCode;
use std::time::Duration;
use tachos::http::HttpSource;
use tachos::watch::{self, Options};

const DEFAULT_URL: &str = "http://localhost:18180";

const USAGE: &str =
    "tachos: page speed per arm of a Flagsmith experiment, from a running Tachos guard

Usage:
  tachos watch  [--url URL] [--every SECONDS] [--no-splash]
  tachos doctor [--url URL]

  watch   live dashboard of GET URL/results (q quits, r refreshes, ? shows help)
  doctor  one-shot checks; exit code 0 when all pass, 1 otherwise; plain lines when piped

Options:
  --url URL          guard address [default: http://localhost:18180]
  --every SECONDS    seconds between polls [default: 2]
  --no-splash        start on the dashboard (also skipped when CI is set)
  -h, --help         show this
  -V, --version      show the version";

struct Args {
    command: String,
    url: String,
    every: Duration,
    splash: bool,
}

fn parse(mut it: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut args = Args {
        command: String::new(),
        url: DEFAULT_URL.into(),
        every: Duration::from_secs(2),
        splash: true,
    };
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => args.command = "help".into(),
            "-V" | "--version" => args.command = "version".into(),
            "--url" => args.url = it.next().ok_or("--url needs a value")?,
            "--every" => {
                let v = it.next().ok_or("--every needs a value")?;
                let secs: f64 = v
                    .parse()
                    .map_err(|_| format!("--every: not a number: {v}"))?;
                if !(0.2..=3600.0).contains(&secs) {
                    return Err("--every must be between 0.2 and 3600 seconds".into());
                }
                args.every = Duration::from_secs_f64(secs);
            }
            "--no-splash" => args.splash = false,
            s if s.starts_with("--url=") => args.url = s["--url=".len()..].into(),
            "watch" | "doctor" if args.command.is_empty() => args.command = a,
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(args)
}

fn main() -> ExitCode {
    let args = match parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("tachos: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let source = || HttpSource::new(&args.url).map(Box::new);
    match args.command.as_str() {
        "version" => println!("tachos {}", env!("CARGO_PKG_VERSION")),
        "watch" => {
            if !std::io::stdout().is_terminal() {
                eprintln!("tachos: watch needs a terminal; use `tachos doctor` in scripts");
                return ExitCode::from(2);
            }
            let source = match source() {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("tachos: {e}");
                    return ExitCode::from(2);
                }
            };
            let ci = std::env::var_os("CI").is_some_and(|v| !v.is_empty() && v != "0");
            let opts = Options {
                every: args.every,
                splash: args.splash && !ci,
            };
            if let Err(e) = watch::run(source, opts) {
                eprintln!("tachos: {e}");
                return ExitCode::FAILURE;
            }
        }
        "doctor" => {
            return match source() {
                Ok(s) => ExitCode::from(tachos::doctor::run(s) as u8),
                Err(e) => {
                    eprintln!("tachos: {e}");
                    ExitCode::from(2)
                }
            };
        }
        _ => println!("{USAGE}"),
    }
    ExitCode::SUCCESS
}
