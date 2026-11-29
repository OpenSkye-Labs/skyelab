The build fails because `gpui-pre` pins an older `metal` shader compiler:

```text
error: metal shader compilation failed
  --> build.rs:88:5
```

Fix it in three steps:

1. Install the Metal toolchain:

   ```sh
   xcodebuild -downloadComponent MetalToolchain
   ```

2. Clean the cache: `cargo clean -p gpui-pre-apple`
3. Rebuild.

If that still fails, check `xcrun --find metal`; it should print a path like
`/Applications/Xcode.app/Contents/Developer/usr/bin/metal`.  
A blank line means the toolchain is missing.\
See <https://developer.apple.com/xcode/> or www.example.com/help for more.

~~~python title="check.py"
import subprocess
print(subprocess.run(["xcrun", "--find", "metal"], capture_output=True).stdout)
~~~

    indented code
    stays literal
