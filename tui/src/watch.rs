//! `tachos watch`: the splash, then the live dashboard. One channel carries keys, resizes and
//! fetch results, so the loop sleeps until something happens or the next animation tick.

use crate::core::dashboard::dashboard;
use crate::core::report::Report;
use crate::core::schedule::next_poll;
use crate::core::splash;
use crate::port::{FetchError, ReportSource};
use crate::ui::Theme;
use crate::ui::splash as splash_ui;
use crate::ui::watch::{Screen, draw};
use chrono::Utc;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

pub struct Options {
    pub every: Duration,
    pub splash: bool,
}

enum Msg {
    Key(KeyCode, KeyModifiers),
    Resize,
    Fetched(Box<Result<Report, FetchError>>, Duration),
}

/// The dashboard ticks twice a second: one dial step per tick, and "12 s ago" stays current.
const TICK: Duration = Duration::from_millis(500);
/// Longest the splash waits for the first report before showing the waiting screen.
const SPLASH_WAIT: Duration = Duration::from_secs(3);

pub fn run(source: Box<dyn ReportSource>, opts: Options) -> std::io::Result<()> {
    let origin = source.origin().to_string();
    let (tx, rx) = mpsc::channel();
    let refresh = spawn_fetcher(source, opts.every, tx.clone());
    spawn_input(tx);
    let theme = Theme::from_env();
    let mut terminal = ratatui::init();
    let result = (|| {
        let mut state = State::default();
        if opts.splash {
            play_splash(&mut terminal, &rx, &mut state, &origin, &theme)?;
        }
        if state.quit {
            return Ok(());
        }
        dashboard_loop(
            &mut terminal,
            &rx,
            &refresh,
            &mut state,
            &origin,
            &opts,
            &theme,
        )
    })();
    ratatui::restore();
    result
}

#[derive(Default)]
struct State {
    report: Option<Report>,
    /// What failed and when the next try is.
    problem: Option<(String, Instant)>,
    help: bool,
    quit: bool,
    step: usize,
}

impl State {
    fn take(&mut self, msg: Msg, refresh: Option<&Sender<()>>) {
        match msg {
            Msg::Fetched(r, wait) => match *r {
                Ok(r) => {
                    self.report = Some(r);
                    self.problem = None;
                }
                Err(e) => self.problem = Some((e.to_string(), Instant::now() + wait)),
            },
            Msg::Key(code, mods) => match code {
                KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => self.quit = true,
                KeyCode::Char('q') => self.quit = true,
                KeyCode::Esc if self.help => self.help = false,
                KeyCode::Esc => self.quit = true,
                KeyCode::Char('?') => self.help = !self.help,
                KeyCode::Char('r') => {
                    if let Some(tx) = refresh {
                        let _ = tx.send(());
                    }
                }
                _ => {}
            },
            Msg::Resize => {}
        }
    }
}

fn play_splash(
    terminal: &mut ratatui::DefaultTerminal,
    rx: &Receiver<Msg>,
    state: &mut State,
    origin: &str,
    theme: &Theme,
) -> std::io::Result<()> {
    let size = terminal.size()?;
    if splash_ui::fits(size.width, size.height).is_none() {
        return Ok(());
    }
    let start = Instant::now();
    let frame = Duration::from_millis(splash::FRAME_MS);
    let caption = format!("page speed per arm of a Flagsmith experiment · {origin}");
    loop {
        let ms = start.elapsed().as_millis() as u64;
        let ready = state.report.is_some() || state.problem.is_some();
        if splash::finished(ms) && (ready || start.elapsed() >= SPLASH_WAIT) {
            return Ok(());
        }
        let shown = splash::at(ms);
        terminal.draw(|f| splash_ui::draw(f, &shown, &caption, theme))?;
        match rx.recv_timeout(frame) {
            // any key skips; the key itself is spent on skipping (Ctrl-C still quits)
            Ok(Msg::Key(code, mods)) => {
                if code == KeyCode::Char('c') && mods.contains(KeyModifiers::CONTROL) {
                    state.quit = true;
                }
                return Ok(());
            }
            Ok(msg) => state.take(msg, None),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

fn dashboard_loop(
    terminal: &mut ratatui::DefaultTerminal,
    rx: &Receiver<Msg>,
    refresh: &Sender<()>,
    state: &mut State,
    origin: &str,
    opts: &Options,
    theme: &Theme,
) -> std::io::Result<()> {
    let mut next_tick = Instant::now() + TICK;
    while !state.quit {
        let view = state.report.as_ref().map(|r| dashboard(r, Utc::now()));
        let problem = state.problem.as_ref().map(|(why, at)| {
            let secs = at
                .saturating_duration_since(Instant::now())
                .as_secs_f64()
                .ceil();
            (why.clone(), secs as u64)
        });
        let screen = Screen {
            dashboard: view.as_ref(),
            origin,
            step: state.step,
            problem,
            every_seconds: opts.every.as_secs().max(1),
            help: state.help,
        };
        terminal.draw(|f| draw(f, &screen, theme))?;
        match rx.recv_timeout(next_tick.saturating_duration_since(Instant::now())) {
            Ok(msg) => state.take(msg, Some(refresh)),
            Err(RecvTimeoutError::Timeout) => {
                state.step = state.step.wrapping_add(1);
                next_tick += TICK;
                // after a stall (laptop sleep) start ticking from now instead of catching up
                if next_tick < Instant::now() {
                    next_tick = Instant::now() + TICK;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    Ok(())
}

/// Fetches now, then every `every`, backing off while the guard fails; a message on the
/// returned channel fetches at once.
fn spawn_fetcher(source: Box<dyn ReportSource>, every: Duration, tx: Sender<Msg>) -> Sender<()> {
    let (refresh_tx, refresh_rx) = mpsc::channel::<()>();
    thread::spawn(move || {
        let mut failures = 0u32;
        loop {
            let result = source.fetch();
            failures = if result.is_ok() { 0 } else { failures + 1 };
            let wait = next_poll(every, failures);
            if tx.send(Msg::Fetched(Box::new(result), wait)).is_err() {
                return;
            }
            match refresh_rx.recv_timeout(wait) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    refresh_tx
}

fn spawn_input(tx: Sender<Msg>) {
    thread::spawn(move || {
        while let Ok(ev) = event::read() {
            let msg = match ev {
                Event::Key(k) if k.kind == KeyEventKind::Press => Msg::Key(k.code, k.modifiers),
                Event::Resize(..) => Msg::Resize,
                _ => continue,
            };
            if tx.send(msg).is_err() {
                return;
            }
        }
    });
}
