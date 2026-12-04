//! A terminal whose shell runs on another machine (1.13): the same grid, fed with the bytes that machine sends.

use std::path::PathBuf;
use std::process::ExitStatus;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use alacritty_terminal::event::EventListener as _;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, Term, test::TermSize};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};

use super::{Event, HISTORY, Io, Listener, Terminal};

/// What a remote terminal asks of the machine its shell runs on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteInput {
    Write(Vec<u8>),
    Resize {
        cols: u16,
        lines: u16,
    },
    /// The view closed it, or it was dropped: end the shell there.
    Close,
}

/// Feeds a remote terminal what its shell wrote there, from any thread, as alacritty's loop does for a local one.
#[derive(Clone)]
pub struct RemoteFeed {
    term: Arc<FairMutex<Term<Listener>>>,
    parser: Arc<FairMutex<alacritty_terminal::vte::ansi::Processor>>,
    listener: Listener,
    /// A thread waits for a synchronized update's deadline (alacritty's loop does that for a local terminal).
    flushing: Arc<AtomicBool>,
}

impl RemoteFeed {
    pub fn output(&self, bytes: &[u8]) {
        // Parser before grid, as alacritty's loop locks them, so two feeds can't interleave mid-sequence.
        let mut parser = self.parser.lock();
        Self::flush_due(&mut parser, &self.term, false);
        parser.advance(&mut *self.term.lock(), bytes);
        // Read and armed under the parser's lock, as the timer reads and disarms it: an update that starts as the
        // timer ends always has one.
        let arm = parser.sync_timeout().sync_timeout().is_some()
            && !self.flushing.swap(true, Ordering::AcqRel);
        drop(parser);
        self.listener.send_event(Event::Wakeup);
        if arm {
            // A program that began an update and died (or a link that dropped) never ends it: draw what it held.
            let feed = self.clone();
            let spawned = std::thread::Builder::new()
                .name("skyelab-remote-sync".into())
                .spawn(move || feed.flush_when_due());
            if spawned.is_err() {
                self.flushing.store(false, Ordering::Release);
            }
        }
    }

    /// Waits for the current update's deadline, ends it if it is still due, and goes on while a later update (one
    /// that started meanwhile, with a later deadline) is still open.
    fn flush_when_due(&self) {
        loop {
            let deadline = self.parser.lock().sync_timeout().sync_timeout();
            if let Some(at) = deadline {
                std::thread::sleep(at.saturating_duration_since(std::time::Instant::now()));
            }
            let mut parser = self.parser.lock();
            if Self::flush_due(&mut parser, &self.term, false) {
                self.listener.send_event(Event::Wakeup);
            }
            if parser.sync_timeout().sync_timeout().is_none() {
                self.flushing.store(false, Ordering::Release);
                return;
            }
        }
    }

    /// Ends a synchronized update whose deadline passed (every one with `now`); whether one was ended.
    fn flush_due(
        parser: &mut alacritty_terminal::vte::ansi::Processor,
        term: &Arc<FairMutex<Term<Listener>>>,
        now: bool,
    ) -> bool {
        let due = parser
            .sync_timeout()
            .sync_timeout()
            .is_some_and(|at| now || at <= std::time::Instant::now());
        if due {
            parser.stop_sync(&mut *term.lock());
        }
        due
    }

    /// Writes `note` dimmed on its own line, after anything an open synchronized update held.
    pub fn note(&self, note: &str) {
        Self::flush_due(&mut self.parser.lock(), &self.term, true);
        self.output(format!("\r\n\x1b[2m[{note}]\x1b[0m\r\n").as_bytes());
    }

    /// The shell there ended, or can't be reached any more: `note` is written into the screen first, so the pane
    /// says why it stopped instead of looking frozen.
    pub fn ended(&self, note: &str) {
        if note.is_empty() {
            Self::flush_due(&mut self.parser.lock(), &self.term, true);
            self.listener.send_event(Event::Wakeup);
        } else {
            self.note(note);
        }
        self.listener
            .send_event(Event::ChildExit(ExitStatus::default()));
    }
}

impl Terminal {
    /// A terminal whose shell runs on another machine: what it writes comes through the returned [`RemoteFeed`], and
    /// what this side types, resizes and closes comes out of the returned receiver, for the caller to send there.
    /// `cwd` is the folder there, for its tab only.
    pub fn remote(
        cols: u16,
        lines: u16,
        cwd: PathBuf,
    ) -> (
        Self,
        UnboundedReceiver<Event>,
        RemoteFeed,
        UnboundedReceiver<RemoteInput>,
    ) {
        let (tx, rx) = unbounded();
        let listener = Listener(tx);
        let (cols, lines) = (cols.max(1), lines.max(1));
        let config = Config {
            scrolling_history: HISTORY,
            // Another machine's output never reaches this machine's clipboard, either way.
            osc52: alacritty_terminal::term::Osc52::Disabled,
            ..Config::default()
        };
        let term = Term::new(
            config,
            &TermSize::new(cols.into(), lines.into()),
            listener.clone(),
        );
        let term = Arc::new(FairMutex::new(term));
        let (input, inputs) = unbounded();
        let feed = RemoteFeed {
            term: term.clone(),
            parser: Arc::new(FairMutex::new(Default::default())),
            flushing: Arc::default(),
            listener,
        };
        let this = Self {
            term,
            pty: Io::Remote(input),
            exit: None,
            size: (cols, lines),
            cwd,
            probe: None,
            _slave: None,
        };
        (this, rx, feed, inputs)
    }

    /// Its shell runs on another machine.
    pub fn is_remote(&self) -> bool {
        matches!(self.pty, Io::Remote(_))
    }
}
