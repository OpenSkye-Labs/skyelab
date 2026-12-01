# Sourced by fake-claude.sh at start: work the agent does in its folder when a marker file asks.
if [ -f .fake-agent-switches ]; then
  # An agent that creates and switches to the branch the marker names, with its own git command (#172).
  git switch -q -c "$(cat .fake-agent-switches)" >/dev/null 2>&1
fi
if [ -f .fake-agent-commits ]; then
  # An agent that commits its work.
  printf 'by the agent\n' > agent-commit.txt
  git add agent-commit.txt >/dev/null 2>&1
  git -c user.name=fake -c user.email=fake@example.com -c commit.gpgsign=false commit -q -m "agent commit" -- agent-commit.txt >/dev/null 2>&1
fi
if [ -f .fake-agent-edits ]; then
  # An agent that edits a file every turn (one turn per run).
  printf 'turn\n' >> agent-edit.txt
fi
