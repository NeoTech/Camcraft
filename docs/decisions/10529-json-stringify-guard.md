## #10529 - Replace native `JSON.stringify` with a pure-JS implementation in the post host

**What was decided.** Replace `JSON.stringify` in `crates/post/src/post/js_json.rs` (loaded right after `BUILTIN_GUARDS_JS` and before callback wrappers) with a pure-JS ECMA-262 implementation that keeps the native `JSON.stringify` private inside its closure and calls it only on verified primitive `string` values for spec-exact UTF-16 quoting. Enforce cycle detection, an explicit nesting limit (64), an item/key limit (131,072), and a byte limit (4,194,304), and capture all intrinsics up front.

**Why.** Boa 0.21.1's native `JSON.stringify` recurses in Rust for every nesting level (`serialize_json_property` / `serialize_json_object` / `serialize_json_array`). Its cycle check only catches identical object references, so an endless `toJSON` returning `[o]`, an endless `replacer` returning `[v]`, a deep plain array/object, a generating getter, or a `Proxy` overflows the native Rust stack and aborts the process with no diagnostic. Running traversal in JS places every level under Boa's recursion limit (64), loop limit (1,000,000), and top-level step budget. Keeping the load point before callback wrappers also avoids conflicting with PR #10500 (whose wrapper delegates non-replacer calls to the previously installed `JSON.stringify`).

**What was considered and dropped.**
- Wrapping `JSON.stringify` only when a `replacer` function is passed (as in PR #10500): dropped because `toJSON`, deep plain arrays/objects, getters, and `Proxy` values still overflow the native stack.
- Pre-scanning the value graph before calling native `JSON.stringify`: dropped because `toJSON`, getters, and `Proxy` traps can allocate fresh objects or return different values on the second pass.
- Re-implementing `QuoteJSONString` in JS: dropped because invoking the private native `JSON.stringify` on a verified primitive `string` has zero recursion, invokes no JS callbacks, handles lone UTF-16 surrogates identically, and avoids per-code-point JS overhead.
- Using `Object.prototype.toString.call` to unbox boxed primitives: dropped because `[Symbol.toStringTag]` spoofs it; internal-slot checks via saved `Number`/`String`/`Boolean`/`BigInt` `.prototype.valueOf` match ECMA-262.

**What it would cost to change later.** Removing `js_json.rs` (once Boa fixes native recursion depth in `JSON.stringify`) is a one-line removal in `js.rs` and `js_limits.rs`.
