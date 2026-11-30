# Privacy and usage data

Part of the [user guide](user-guide.md).

SkyeLab can send anonymous usage data to PostHog (US Cloud), so we learn what to improve. It is **off until you say
yes**. The first time SkyeLab opens (after onboarding, or on an existing install after the update that added it), it
asks once: **Share usage data** turns it on, **Not now** (or Escape) leaves it off, and it never asks again. Change
your answer any time in **Settings → Privacy → Share usage data**; turning it off stops sending at once.

## What is sent when it's on

- The app launched: version, OS, CPU type, release or nightly, and whether it's the install's first launch.
- An account was added (its provider: Claude, Codex, Cursor or Antigravity) and a folder was bound (nothing about
  which).
- A thread started (provider, permission mode), a turn finished or failed (provider, model family such as opus or
  gpt, how long it took, time to first text, token counts and cost when the agent reports them, and a failure kind:
  signed out, usage limit, crash, missing session, interrupted or other).
- A permission ask and your answer (the kind of tool: shell, edit, read, web, MCP, question, plan, other; allowed or
  not).
- Pages and panes you open: browser, terminal, devices, changes, pull requests, issues, the command palette, a
  Settings section, Continue in another agent, the T3 Code import.
- Whether a commit, push, opened pull request or merge worked, with a failure kind (auth, rejected, hook, network,
  other).
- Title, commit message and PR description generations: which kind, whether it worked and how long it took.
- A crash: the crate, module and line in SkyeLab's own code where it happened, and the thread's name. It's written to
  a small file and sent at the next launch (only while sharing is on).

Each install gets a random id stored in SkyeLab's data folder (`analytics-id`); it isn't tied to you, your accounts
or your machine, and PostHog keeps no person profile for it. PostHog sees the address the request comes from, as
any server does; SkyeLab asks it not to turn that into a location.

## What is never sent

Prompts, replies, code, diffs, file or folder names and paths, repo, branch or remote names, thread titles, commit
messages, PR or issue text, URLs, account names or emails, host or machine names, and crash messages or backtraces.
Every event and every value comes from a fixed list in SkyeLab's code (`skyelab_core::analytics`), and a test fails
if one could carry anything else.

## Other tools

Every agent, git or gh call and terminal SkyeLab starts gets `DO_NOT_TRACK=1`, so tools that honor it (Claude Code,
gh, Bun) skip their own telemetry, whatever you answer here.

## How it's sent

One small batch every 30 seconds while there is something to send, and one more when you quit (it waits at most two
seconds). A batch that fails is dropped, never retried. Builds you compile yourself send nothing: the PostHog key is
added only to official release and nightly builds, and debug builds never send at all.
