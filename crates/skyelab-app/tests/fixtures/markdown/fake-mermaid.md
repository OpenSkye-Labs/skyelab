Here is the flow:

```mermaid
flowchart LR
    A[User prompt] --> B{Bound account?}
    B -- yes --> C[Start agent]
    B -- no --> D[Ask the user]
    C --> E[(Thread store)]
```

And one that does not parse:

```mermaid
not a diagram ->->
```

A plain block:

```rust
fn main() {}
```