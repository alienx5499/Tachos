//! `tachos doctor`: one fetch, then the checklist. A live dial on a terminal, plain lines otherwise.

use crate::core::doctor::{Item, NAMES, Verdict, exit_code, items};
use crate::core::splash::header_dial;
use crate::port::ReportSource;
use chrono::Utc;
use std::io::{IsTerminal, Write};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

struct Look {
    live: bool,
    color: bool,
}

impl Look {
    fn paint(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    fn line(&self, item: &Item) -> String {
        if !self.live {
            let tag = match item.verdict {
                Verdict::Pass => "PASS",
                Verdict::Note => "NOTE",
                Verdict::Fail => "FAIL",
            };
            return format!("{tag}  {}: {}", item.name, item.detail);
        }
        let padded = format!("{:<21}", item.name);
        let (mark, name) = match item.verdict {
            Verdict::Pass => (self.paint("1", "✓"), self.paint("1", &padded)),
            Verdict::Note => (self.paint("38;5;244", "◷"), padded),
            Verdict::Fail => (
                self.paint("1;38;5;166", "▶"),
                self.paint("1;38;5;166", &padded),
            ),
        };
        format!("  {mark} {name}  {}", self.paint("38;5;244", &item.detail))
    }
}

pub fn run(source: Box<dyn ReportSource>) -> i32 {
    let out = std::io::stdout();
    let live = out.is_terminal();
    let look = Look {
        live,
        color: live && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty()),
    };
    let mut out = out.lock();
    let origin = source.origin().to_string();
    if live {
        let _ = writeln!(
            out,
            "\n  {}{} tachos doctor  {}\n",
            look.paint("1", "◷"),
            look.paint("38;5;166", "▸"),
            look.paint("38;5;244", &origin)
        );
    }
    let started = Instant::now();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(source.fetch());
    });
    let mut step = 0;
    let fetched = loop {
        match rx.recv_timeout(Duration::from_millis(90)) {
            Ok(r) => break r,
            Err(mpsc::RecvTimeoutError::Timeout) if live => {
                let _ = write!(out, "\r  {} {}", header_dial(step), NAMES[0]);
                let _ = out.flush();
                step += 1;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => unreachable!("fetch thread always sends"),
        }
    };
    let ms = started.elapsed().as_millis();
    let mut all = vec![];
    let reach = match &fetched {
        Ok(_) => Item {
            name: NAMES[0],
            verdict: Verdict::Pass,
            detail: format!("{origin}/results answered in {ms} ms"),
        },
        Err(e) => Item {
            name: NAMES[0],
            verdict: Verdict::Fail,
            detail: e.to_string(),
        },
    };
    let clear = if live { "\r\x1b[2K" } else { "" };
    let _ = writeln!(out, "{clear}{}", look.line(&reach));
    all.push(reach);
    if let Ok(report) = &fetched {
        for item in items(report, Utc::now()) {
            let _ = writeln!(out, "{}", look.line(&item));
            all.push(item);
        }
    }
    let code = exit_code(&all);
    let failed = all.iter().filter(|i| i.verdict == Verdict::Fail).count();
    let summary = match failed {
        0 => "all checks pass".to_string(),
        1 => "1 check failed".to_string(),
        n => format!("{n} checks failed"),
    };
    let _ = if live {
        writeln!(
            out,
            "\n  {}\n",
            look.paint(if code == 0 { "1" } else { "1;38;5;166" }, &summary)
        )
    } else {
        writeln!(
            out,
            "{}  {summary}",
            if code == 0 { "OK" } else { "FAILED" }
        )
    };
    code
}
