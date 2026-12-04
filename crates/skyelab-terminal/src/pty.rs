//! A shell on a PTY with no grid: its raw bytes go to a callback and input comes from the caller. A terminal another
//! device opens on this machine (1.13) runs on this, launched exactly as a local [`crate::Terminal`] is (the same
//! env filter and shell), so only where its bytes go differs.

use crate::SpawnOptions;

/// What the shell did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtyEvent {
    Output(Vec<u8>),
    /// The shell closed its terminal (it exited, or was killed). Nothing follows.
    Exited,
}

/// Tests: every `RawPty` drop ends its shell inline, as when no thread can start (`end_inline_for_test`).
#[cfg(all(unix, feature = "test-support"))]
static NO_END_THREAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Makes every later `RawPty` drop in this process end its shell on the dropping thread, as it does when the end
/// thread can't start. Tests only.
#[cfg(all(unix, feature = "test-support"))]
pub fn end_inline_for_test() {
    NO_END_THREAD.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Tests: while set, a dropped `RawPty` ends its shell but doesn't report it reaped (`hold_ends_for_test`).
#[cfg(all(unix, feature = "test-support"))]
static HELD: (std::sync::Mutex<bool>, std::sync::Condvar) =
    (std::sync::Mutex::new(false), std::sync::Condvar::new());

/// While `hold` is set, every dropped `RawPty` in this process ends its shell but waits to call its `on_reaped`, so a
/// test can check what a terminal still holds until it lets go. Tests only.
#[cfg(all(unix, feature = "test-support"))]
pub fn hold_ends_for_test(hold: bool) {
    *HELD.0.lock().unwrap_or_else(|e| e.into_inner()) = hold;
    HELD.1.notify_all();
}

/// The write was refused: the shell isn't reading its input, or it has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Busy;

#[cfg(unix)]
pub use unix::RawPty;

#[cfg(unix)]
mod unix {
    use std::io::{Read as _, Write as _};
    use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
    use std::time::Duration;

    use alacritty_terminal::event::OnResize as _;
    use alacritty_terminal::tty;
    use anyhow::Context as _;
    use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
    use rustix::process::{Pid, Signal, kill_process_group};

    use super::{Busy, PtyEvent, SpawnOptions};
    use crate::model::{launch, parent_names, window_size};

    /// Input queued but not yet read by the shell, in writes. A shell that stops reading fills it and further writes
    /// are refused, so the caller is never blocked.
    const QUEUED_WRITES: usize = 64;

    /// How long a hung-up shell gets to end on its own before its process group is killed.
    const HANGUP_GRACE: Duration = Duration::from_millis(300);

    pub struct RawPty {
        /// `None` only while dropping. Dropping it hangs the child up and reaps it.
        pty: Option<tty::Pty>,
        pid: Option<Pid>,
        input: SyncSender<Vec<u8>>,
        /// Called once the shell is gone (reaped), after a drop.
        reaped: Option<Reaped>,
    }

    type Reaped = Box<dyn FnOnce() + Send>;

    impl RawPty {
        /// Starts `opts`'s command (the login shell when `None`) and reads it on a thread of its own: every chunk of
        /// output, then [`PtyEvent::Exited`] once, go to `on_event`, from that thread.
        pub fn spawn(
            opts: SpawnOptions,
            on_event: impl Fn(PtyEvent) + Send + 'static,
        ) -> anyhow::Result<Self> {
            let (program, args, env) = launch(opts.command, opts.env, &parent_names(), false);
            let options = tty::Options {
                shell: Some(tty::Shell::new(program, args)),
                working_directory: Some(opts.cwd),
                drain_on_exit: true,
                env,
            };
            let size = window_size(opts.cols.max(1), opts.lines.max(1), 0.0, 0.0);
            let pty = skyelab_core::process::exclusive(|| tty::new(&options, size, 0))
                .context("spawning the terminal pty")?;
            let pid = Pid::from_raw(pty.child().id() as i32);
            let mut reader = pty.file().try_clone().context("cloning the pty")?;
            let mut writer = pty.file().try_clone().context("cloning the pty")?;
            // alacritty polls the PTY; these threads block on it instead. The flag is the open file's, so one call
            // covers both clones.
            let flags = fcntl_getfl(&reader).context("reading the pty's flags")?;
            fcntl_setfl(&reader, flags - OFlags::NONBLOCK).context("making the pty blocking")?;
            let (input, inputs) = sync_channel::<Vec<u8>>(QUEUED_WRITES);
            std::thread::Builder::new()
                .name("skyelab-pty-write".into())
                .spawn(move || {
                    // Ends when the RawPty (the only sender) is dropped, or the shell is gone.
                    for bytes in inputs {
                        if writer.write_all(&bytes).is_err() {
                            break;
                        }
                    }
                })
                .context("starting the pty writer")?;
            std::thread::Builder::new()
                .name("skyelab-pty-read".into())
                .spawn(move || {
                    let mut buf = vec![0u8; 64 << 10];
                    // EOF, or EIO on Linux, once no process holds the terminal any more.
                    while let Ok(n @ 1..) = reader.read(&mut buf) {
                        on_event(PtyEvent::Output(buf[..n].to_vec()));
                    }
                    on_event(PtyEvent::Exited);
                })
                .context("starting the pty reader")?;
            Ok(Self {
                pty: Some(pty),
                pid,
                input,
                reaped: None,
            })
        }

        /// Queues `bytes` for the shell. Never blocks.
        pub fn write(&self, bytes: Vec<u8>) -> Result<(), Busy> {
            match self.input.try_send(bytes) {
                Ok(()) => Ok(()),
                Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => Err(Busy),
            }
        }

        /// Runs `f` once a drop has ended the shell and reaped it (its hangup grace and kill done), so a caller can
        /// count it as running until then.
        pub fn on_reaped(&mut self, f: impl FnOnce() + Send + 'static) {
            self.reaped = Some(Box::new(f));
        }

        pub fn resize(&mut self, cols: u16, lines: u16) {
            if let Some(pty) = &mut self.pty {
                pty.on_resize(window_size(cols.max(1), lines.max(1), 0.0, 0.0));
            }
        }
    }

    impl Drop for RawPty {
        /// Hangs the shell's process group up, kills it if it is still there after a grace, then reaps the shell. On
        /// a thread of its own, so a shell that ignores the hangup never holds up the caller.
        fn drop(&mut self) {
            let job = (self.pty.take(), self.pid, self.reaped.take());
            let job = std::sync::Arc::new(std::sync::Mutex::new(Some(job)));
            type Job = (Option<tty::Pty>, Option<Pid>, Option<Reaped>);
            let end = |job: &std::sync::Mutex<Option<Job>>| {
                let Some((pty, pid, reaped)) = job.lock().unwrap_or_else(|e| e.into_inner()).take()
                else {
                    return;
                };
                // A foreground job under job control leads a group of its own: read it before the hangup moves it.
                let front = pty
                    .as_ref()
                    .and_then(|p| rustix::termios::tcgetpgrp(p.file()).ok())
                    .filter(|g| Some(*g) != pid);
                let groups = [pid, front];
                // The shell isn't reaped until `pty` drops, so its pid (the group's id) can't be reused meanwhile.
                // shortcut: a foreground group that ends during the grace could have its id reused before the kill
                // (rare), and background jobs in other groups are left, as a local terminal leaves them.
                for g in groups.iter().flatten() {
                    let _ = kill_process_group(*g, Signal::HUP);
                }
                if pid.is_some() {
                    std::thread::sleep(HANGUP_GRACE);
                }
                for g in groups.iter().flatten() {
                    let _ = kill_process_group(*g, Signal::KILL);
                }
                drop(pty);
                #[cfg(feature = "test-support")]
                {
                    let mut held = super::HELD.0.lock().unwrap_or_else(|e| e.into_inner());
                    while *held {
                        held = super::HELD.1.wait(held).unwrap_or_else(|e| e.into_inner());
                    }
                }
                if let Some(reaped) = reaped {
                    reaped();
                }
            };
            let theirs = job.clone();
            #[cfg(feature = "test-support")]
            let spawned = match super::NO_END_THREAD.load(std::sync::atomic::Ordering::SeqCst) {
                true => Err(std::io::Error::other("no end thread (test)")),
                false => std::thread::Builder::new()
                    .name("skyelab-pty-end".into())
                    .spawn(move || end(&theirs)),
            };
            #[cfg(not(feature = "test-support"))]
            let spawned = std::thread::Builder::new()
                .name("skyelab-pty-end".into())
                .spawn(move || end(&theirs));
            if spawned.is_err() {
                // No thread: end it here, killing the group first so the reap can't wait on a shell ignoring HUP.
                end(&job);
            }
        }
    }
}

/// Windows has no remote terminals yet: `spawn` says so.
// shortcut: no ConPTY reader here; add one (alacritty's windows `Pty` reader/writer) when a Windows machine serves terminals.
#[cfg(windows)]
pub struct RawPty;

#[cfg(windows)]
impl RawPty {
    pub fn spawn(_: SpawnOptions, _: impl Fn(PtyEvent) + Send + 'static) -> anyhow::Result<Self> {
        anyhow::bail!("terminals for other devices need macOS or Linux on this machine")
    }

    pub fn write(&self, _: Vec<u8>) -> Result<(), Busy> {
        Err(Busy)
    }

    pub fn on_reaped(&mut self, _: impl FnOnce() + Send + 'static) {}

    pub fn resize(&mut self, _: u16, _: u16) {}
}
