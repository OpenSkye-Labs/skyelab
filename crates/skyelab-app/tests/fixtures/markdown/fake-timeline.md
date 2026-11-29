I'll add the parser, then test it.

Done. The new variant:

```rust
Delta { text: String },
```

See [event.rs](src/event.rs).

## Plan

1. Add `Event::Delta`
2. Parse `stream_event` frames
3. Show them as they stream
