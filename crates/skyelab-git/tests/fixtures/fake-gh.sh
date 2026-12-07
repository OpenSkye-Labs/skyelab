#!/bin/sh
# Stand-in for `gh` (tests and SKYELAB_GH_BIN). Never touches the network. Records each call in the
# GH_CONFIG_DIR it was given, so a missing or wrong dir shows up as a missing record:
#   fake-gh.args  one arg per line     fake-gh.env  its GH_/GITHUB_/GIT_ env     fake-gh.body  stdin of `pr create`
#   fake-gh.fullenv  its whole env, from the last call
#   fake-gh.resolved  what `pr create`'s git sees of remote.*.gh-resolved (real gh reads it to pick the base repo)
#   fake-gh.prview  one line per `pr view` call (its args)
#   fake-gh.list  one line per `pr list` / `issue list` call: its args, cwd, GH_CONFIG_DIR and whether GH_TOKEN was set
# Logged in when "$GH_CONFIG_DIR/fake-login" exists (its content is the login). `pr view` prints
# "$GH_CONFIG_DIR/fake-pr.json" when it exists, else an open PR whose one check passed. `pr list` / `issue list`
# print "$GH_CONFIG_DIR/fake-prs.json" / "fake-issues.json" when they exist, else a short default list; a
# "$GH_CONFIG_DIR/fake-hold" file makes them hang for 30 s. A `pr list --search=…` prints "fake-prs-search.json" there
# instead, when it exists (the `#` menu's search past the first list).
#   fake-gh.actions  one line per `pr merge` / `pr review` call (its args)     fake-gh.review-body  stdin of `pr review`
#   fake-gh.repoview  one line per `repo view` call (its args)
# A "$GH_CONFIG_DIR/fake-action-fail" file makes `pr merge` and `pr review` fail (exit 1) with its text on stderr. A
# merge that succeeds leaves "fake-merged", and `pr view` then answers MERGED (over fake-pr.json too). `repo view` prints
# "$GH_CONFIG_DIR/fake-repo.json" when it exists, else a repo allowing every merge method.
# The PR's head commit is the content of "$GH_CONFIG_DIR/fake-head", else 40 1s; the default `pr view` and `pr list`
# answers report it as headRefOid, and `pr merge` fails unless its --match-head-commit is that sha.
# Per PR (N, the link's last part): "fake-head-N" is its head, "fake-pr-N.json" its `pr view` answer, "fake-base-N"
# the default answer's baseRefName (else main; `pr edit --base` writes it, logged to fake-gh.actions), and
# "fake-action-fail-N" fails its merge. With a "fake-stack-mode" file,
# a merge leaves "fake-merged-N" (only that PR then reads MERGED) instead of "fake-merged".
#   fake-gh.prdiff  one line per `pr diff` call (its args): it prints "$GH_CONFIG_DIR/fake-pr.diff" when it exists, else a
#   one-file diff; a "fake-head-after-diff" file then becomes the head (a push landing mid-read)
#   `api` calls log their args to fake-gh.actions and stdin to fake-gh.review-body (a review with line comments), and
#   fail like `pr review` with "fake-action-fail", or when the JSON's commit_id isn't the head
#   `issue comment` / `issue close` / `issue reopen` log their args to fake-gh.actions (comment stdin to
#   fake-gh.review-body) and fail like `pr review` with "fake-action-fail"; close leaves "fake-issue-closed" and reopen
#   removes it. `issue view` prints "$GH_CONFIG_DIR/fake-issue.json" when it exists, else the default list's issue 31 at
#   the link it was given, CLOSED while "fake-issue-closed" exists (one line per call in fake-gh.issueview)
# `--version` needs no config dir (onboarding's agent list asks it with none).
if [ "$1" = "--version" ]; then
  echo "gh version 2.99.0 (fake)"
  exit 0
fi
dir="${GH_CONFIG_DIR:?fake gh: no GH_CONFIG_DIR}"
env > "$dir/fake-gh.fullenv"
head_sha=$(cat "$dir/fake-head" 2>/dev/null || echo 1111111111111111111111111111111111111111)
case "$1 $2" in
"auth status")
  if [ -f "$dir/fake-login" ]; then
    printf '{"hosts":{"github.com":[{"active":true,"host":"github.com","login":"%s","state":"success"}]}}\n' "$(cat "$dir/fake-login")"
  else
    echo '{"hosts":{}}'
  fi
  ;;
"auth git-credential")
  printf '%s\n' "$@" > "$dir/fake-gh.credential"
  cat > /dev/null
  printf 'username=x-access-token\npassword=fake-token\n'
  ;;
"pr view")
  echo "$*" >> "$dir/fake-gh.prview"
  # A slow read: "fake-view-delay" holds the seconds to wait before answering.
  [ -f "$dir/fake-view-delay" ] && sleep "$(cat "$dir/fake-view-delay")"
  if [ ! -f "$dir/fake-login" ]; then
    echo "To get started with GitHub CLI, please run:  gh auth login" >&2
    exit 4
  fi
  pr_num="${3##*/}"
  pr_base=$(cat "$dir/fake-base-$pr_num" 2>/dev/null || echo main)
  if [ -f "$dir/fake-merged" ] || [ -f "$dir/fake-merged-$pr_num" ]; then
    echo '{"state":"MERGED","isDraft":false,"mergedAt":"2026-11-24T09:00:00Z","reviewDecision":"","baseRefName":"'"$pr_base"'","statusCheckRollup":[]}'
  elif [ -f "$dir/fake-pr-$pr_num.json" ]; then
    cat "$dir/fake-pr-$pr_num.json"
  elif [ -f "$dir/fake-pr.json" ]; then
    cat "$dir/fake-pr.json"
  else
    pr_head=$(cat "$dir/fake-head-$pr_num" 2>/dev/null || echo "$head_sha")
    echo '{"state":"OPEN","isDraft":false,"mergedAt":null,"reviewDecision":"","headRefOid":"'"$pr_head"'","baseRefName":"'"$pr_base"'","statusCheckRollup":[{"__typename":"CheckRun","name":"build","status":"COMPLETED","conclusion":"SUCCESS","detailsUrl":"https://github.com/acme/demo/actions/runs/1"}]}'
  fi
  ;;
"pr list" | "issue list")
  echo "$* cwd=$(pwd) cfg=$GH_CONFIG_DIR token=${GH_TOKEN:+set}" >> "$dir/fake-gh.list"
  if [ ! -f "$dir/fake-login" ]; then
    echo "To get started with GitHub CLI, please run:  gh auth login" >&2
    exit 4
  fi
  # A hung gh, for timeout tests.
  [ -f "$dir/fake-hold" ] && sleep 30
  if [ "$1" = pr ]; then fixture="$dir/fake-prs.json"; else fixture="$dir/fake-issues.json"; fi
  case "$*" in *--search=*) [ "$1" = pr ] && [ -f "$dir/fake-prs-search.json" ] && fixture="$dir/fake-prs-search.json" ;; esac
  if [ -f "$fixture" ]; then
    cat "$fixture"
  elif [ "$1" = pr ]; then
    echo '[{"number":12,"title":"Add the release workflow","url":"https://github.com/acme/demo/pull/12","author":{"login":"ada"},"isDraft":false,"reviewDecision":"APPROVED","headRefOid":"'"$head_sha"'","statusCheckRollup":[{"__typename":"CheckRun","name":"build","status":"COMPLETED","conclusion":"SUCCESS"}],"updatedAt":"2026-11-23T09:00:00Z"},{"number":15,"title":"Draft: rework the sidebar","url":"https://github.com/acme/demo/pull/15","author":{"login":"bob"},"isDraft":true,"reviewDecision":"","statusCheckRollup":[],"updatedAt":"2026-11-22T09:00:00Z"}]'
  else
    echo '[{"number":31,"title":"Crash when the folder is renamed","url":"https://github.com/acme/demo/issues/31","author":{"login":"bob"},"labels":[{"name":"bug"}],"assignees":[{"login":"ada"}],"updatedAt":"2026-11-23T08:00:00Z","body":"Steps: rename the folder while a thread runs."}]'
  fi
  ;;
"pr diff")
  echo "$*" >> "$dir/fake-gh.prdiff"
  if [ ! -f "$dir/fake-login" ]; then
    echo "To get started with GitHub CLI, please run:  gh auth login" >&2
    exit 4
  fi
  if [ -f "$dir/fake-pr.diff" ]; then
    cat "$dir/fake-pr.diff"
  else
    printf 'diff --git a/src/lib.rs b/src/lib.rs\nindex 1111111..2222222 100644\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1,3 +1,4 @@\n pub fn answer() -> u32 {\n-    41\n+    // The answer.\n+    42\n }\n'
  fi
  [ -f "$dir/fake-head-after-diff" ] && mv "$dir/fake-head-after-diff" "$dir/fake-head"
  exit 0
  ;;
"api --method")
  echo "$*" >> "$dir/fake-gh.actions"
  cat > "$dir/fake-gh.review-body"
  if [ ! -f "$dir/fake-login" ]; then
    echo "To get started with GitHub CLI, please run:  gh auth login" >&2
    exit 4
  fi
  if [ -f "$dir/fake-action-fail" ]; then
    cat "$dir/fake-action-fail" >&2
    exit 1
  fi
  # Like GitHub, a review pinned to another commit than the head is refused.
  if ! grep -q "\"commit_id\":\"$head_sha\"" "$dir/fake-gh.review-body"; then
    echo "gh: Unprocessable Entity (HTTP 422): commit_id is not the head" >&2
    exit 1
  fi
  echo '{"id":1,"state":"COMMENTED"}'
  ;;
"pr merge" | "pr review")
  echo "$*" >> "$dir/fake-gh.actions"
  [ "$2" = review ] && cat > "$dir/fake-gh.review-body"
  if [ ! -f "$dir/fake-login" ]; then
    echo "To get started with GitHub CLI, please run:  gh auth login" >&2
    exit 4
  fi
  pr_num="${3##*/}"
  if [ -f "$dir/fake-action-fail-$pr_num" ]; then
    cat "$dir/fake-action-fail-$pr_num" >&2
    exit 1
  fi
  if [ -f "$dir/fake-action-fail" ]; then
    cat "$dir/fake-action-fail" >&2
    exit 1
  fi
  if [ "$2" = merge ]; then
    pinned=""
    prev=""
    for a in "$@"; do
      [ "$prev" = "--match-head-commit" ] && pinned="$a"
      prev="$a"
    done
    expected_head=$(cat "$dir/fake-head-$pr_num" 2>/dev/null || echo "$head_sha")
    if [ "$pinned" != "$expected_head" ]; then
      echo "Head branch was modified. Review and try the merge again." >&2
      exit 1
    fi
    if [ -f "$dir/fake-stack-mode" ]; then
      : > "$dir/fake-merged-$pr_num"
    else
      : > "$dir/fake-merged"
    fi
  fi
  exit 0
  ;;
"pr edit")
  # Only `pr edit <url> --base <branch>` (a stack layer moved onto the branch below): its base becomes "fake-base-N".
  echo "$*" >> "$dir/fake-gh.actions"
  [ "$4" = --base ] && printf '%s' "$5" > "$dir/fake-base-${3##*/}"
  exit 0
  ;;
"issue comment" | "issue close" | "issue reopen")
  echo "$*" >> "$dir/fake-gh.actions"
  [ "$2" = comment ] && cat > "$dir/fake-gh.review-body"
  if [ ! -f "$dir/fake-login" ]; then
    echo "To get started with GitHub CLI, please run:  gh auth login" >&2
    exit 4
  fi
  if [ -f "$dir/fake-action-fail" ]; then
    cat "$dir/fake-action-fail" >&2
    exit 1
  fi
  [ "$2" = close ] && : > "$dir/fake-issue-closed"
  [ "$2" = reopen ] && rm -f "$dir/fake-issue-closed"
  exit 0
  ;;
"issue view")
  echo "$*" >> "$dir/fake-gh.issueview"
  if [ ! -f "$dir/fake-login" ]; then
    echo "To get started with GitHub CLI, please run:  gh auth login" >&2
    exit 4
  fi
  if [ -f "$dir/fake-issue.json" ]; then
    cat "$dir/fake-issue.json"
  else
    state=OPEN
    [ -f "$dir/fake-issue-closed" ] && state=CLOSED
    echo '{"number":'"${3##*/}"',"title":"Crash when the folder is renamed","url":"'"$3"'","author":{"login":"bob"},"labels":[{"name":"bug"}],"assignees":[{"login":"ada"}],"updatedAt":"2026-11-25T08:00:00Z","body":"Steps: rename the folder while a thread runs.","state":"'"$state"'"}'
  fi
  ;;
"repo view")
  echo "$*" >> "$dir/fake-gh.repoview"
  if [ -f "$dir/fake-repo.json" ]; then
    cat "$dir/fake-repo.json"
  else
    echo '{"mergeCommitAllowed":true,"squashMergeAllowed":true,"rebaseMergeAllowed":true}'
  fi
  ;;
"pr create")
  printf '%s\n' "$@" > "$dir/fake-gh.args"
  env | grep -E '^(GH_|GITHUB_|GIT_)' > "$dir/fake-gh.env"
  cat > "$dir/fake-gh.body"
  git config --get-regexp '^remote\..*\.gh-resolved$' > "$dir/fake-gh.resolved"
  head=""
  prev=""
  for a in "$@"; do
    [ "$prev" = "--head" ] && head="$a"
    prev="$a"
  done
  echo "Creating pull request for $head into main in acme/demo"
  echo
  echo "https://github.com/acme/demo/pull/1#$head"
  ;;
*)
  echo "fake gh: unexpected $*" >&2
  exit 2
  ;;
esac
