# Decisions: Import

Part of [decisions.md](../decisions.md). Bringing projects and threads over from other apps. Entries are dated, newest
at the bottom.

- **Importing from T3 Code.** SkyeLab reads T3 Code's `statev2.sqlite` (in `$T3CODE_HOME/userdata`, else
  `~/.t3/userdata`) and its `settings.json` provider instances (driver and `homePath` only; never env values or
  tokens). It never writes T3's files: while T3 runs (`-wal` and `-shm` exist) the live database is opened
  read-only (`SQLITE_OPEN_READ_ONLY`; never `immutable`, which would miss the WAL); once T3 has quit, a `mode=ro` open would leave new `-wal`
  and `-shm` files in T3's folder (seen on SQLite 3.54.1), so the database and a crash's `-wal` are copied into a
  private dir (0700, files 0600) under SkyeLab's data dir, read, and deleted; a crashed import's copy is swept at the
  next start. Tables and columns are probed; an unknown shape is refused. A folder's suggested account is the one whose
  real config dir and provider match the T3 instance that ran most of its threads; a tie or no match suggests nothing,
  and nothing is bound until the user confirms. No row starts ticked, and a pick ticks its row (#141): a pre-ticked
  list of guesses let one click bind dozens of folders. `skyelab_core::SuggestionGuard` keeps any suggestion off a
  folder inside a temp root (`temp_dir()`, `/tmp`, `/var/tmp`, `/var/folders`, resolved through links), home or
  above, a filesystem or volume root, or a folder above another listed one. Onboarding's own Import projects step
  uses the same guard and ticks nothing either. A thread continues here only when it ran under the folder's final
  account and its session file is in that account's dir; every other thread is stored with `history_only` (the
  account it ran under), and every path that would continue it (send, resume, remote send, fork, handoff, side chat)
  refuses. Attachments are not imported. (2026-11-30)
