# Plan: stream the reply

Goal: show the agent's words as they arrive, without re-laying out the whole reply on every delta.

## Steps

- [x] Read how deltas arrive (`stream_event` frames)
- [ ] Append each delta to the open text item
  - [ ] keep the item's id stable
  - [ ] cut finished blocks into their own rows
    1. after a blank line
    2. never inside a code fence
- [ ] Measure with `scripts/perf.sh stream`

> **Note:** a delta can end mid-word, mid-link or mid-fence.
> The parser must cope with all three.
>
> - mid-word: `wor` + `d`
> - mid-fence: three backticks with no close

Open questions:

* Should the fade restart on a replaced reply?
* Does a 4 KB reply parse on the UI thread?

---

Estimated cost: about $5 of tokens for the build and $10 for review, so $15 total.
