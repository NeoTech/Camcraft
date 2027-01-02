//! #10529: the pure-JS `JSON.stringify` guard matches native Boa on valid
//! inputs and errors, while refusing deep/endless values cleanly.
//! Provenance: original expressions; bare Boa `JSON.stringify` is the reference.

use super::super::BUILTIN_GUARDS_JS;
use super::JSON_GUARDS_JS;
use boa_engine::{Context, Source};

const HARNESS: &str = r#"
function seen(run) {
  try {
    var r = run();
    return r === undefined ? "undefined" : "ok:" + r;
  } catch (e) {
    return "throws " + e.name;
  }
}
"#;

const TABLE: &[&str] = &[
    // Primitives.
    "return JSON.stringify(null);",
    "return JSON.stringify(true);",
    "return JSON.stringify(false);",
    "return JSON.stringify(0);",
    "return JSON.stringify(-0);",
    "return JSON.stringify(42);",
    "return JSON.stringify(3.14);",
    "return JSON.stringify(NaN);",
    "return JSON.stringify(Infinity);",
    "return JSON.stringify(-Infinity);",
    "return JSON.stringify(undefined);",
    "return JSON.stringify(Symbol('x'));",
    "return JSON.stringify(function () {});",
    "return JSON.stringify('hello');",
    "return JSON.stringify('');",
    // Escapes and surrogates.
    "return JSON.stringify('\\b\\f\\n\\r\\t\"\\\\\\u0000\\u001f');",
    "return JSON.stringify('a\\u{1F600}b');",
    "return JSON.stringify('\\uD800x\\uDFFF');",
    // Arrays and objects.
    "return JSON.stringify([]);",
    "return JSON.stringify([1, , undefined, function () {}, Symbol(), null, 'a']);",
    "return JSON.stringify({});",
    "return JSON.stringify({a: 1, b: undefined, c: function () {}, d: Symbol(), e: null});",
    "return JSON.stringify({b: 1, 2: 'two', a: 3, 1: 'one'});",
    "var o = Object.create(null); o.__proto__ = 1; o.toString = 2; o.hasOwnProperty = 3; return JSON.stringify(o);",
    "var shared = {a: 1}; return JSON.stringify([shared, shared]);",
    // toJSON.
    "var log = []; var o = { toJSON: function (k) { log.push(k); return 7; } }; return JSON.stringify({ x: o, y: [o, log.length] });",
    "var o = { toJSON: function () { return o; } }; return JSON.stringify(o);",
    "var o = { toJSON: function () { return undefined; } }; return JSON.stringify({ a: o, b: [o], c: 1 });",
    "return JSON.stringify(new Date('2020-01-01T00:00:00.000Z'));",
    "var s = 'hi'; String.prototype.toJSON = function () { return 'X'; }; var r = [JSON.stringify(s), JSON.stringify(new String(s))]; delete String.prototype.toJSON; return JSON.stringify(r);",
    "BigInt.prototype.toJSON = function () { return this.toString(); }; var r = JSON.stringify({ a: 12n }); delete BigInt.prototype.toJSON; return r;",
    // Replacer function.
    "return JSON.stringify({ a: 1, b: 2 }, function (k, v) { return k === 'a' ? undefined : (typeof v === 'number' ? v * 2 : v); });",
    "return JSON.stringify([1, 2, 3], function (k, v) { return k === '1' ? undefined : v; });",
    "return JSON.stringify(1, function () { return undefined; });",
    "var o = { a: { toJSON: function () { return 5; } } }; return JSON.stringify(o, function (k, v) { return this === o && k === 'a' ? v + 1 : v; });",
    "var o = { toJSON: function () { return 1n; } }; return JSON.stringify(o, function (k, v) { return typeof v === 'bigint' ? 'big' : v; });",
    // Replacer array.
    "return JSON.stringify({ a: 1, b: 2, 1: 3, 2: 4, c: 5 }, ['b', 'a', 'a', 1, new Number(2), new String('b'), true, null, {}, []]);",
    "var r = ['a', , 'b']; return JSON.stringify({ a: 1, b: 2, c: 3 }, r);",
    // Space.
    "return JSON.stringify({ a: [1, 2], b: {} }, null, 2);",
    "return JSON.stringify({ a: [1, 2] }, null, 3.9);",
    "return JSON.stringify({ a: 1 }, null, 0);",
    "return JSON.stringify({ a: 1 }, null, -5);",
    "return JSON.stringify({ a: 1 }, null, 20);",
    "return JSON.stringify({ a: 1 }, null, NaN);",
    "return JSON.stringify({ a: 1 }, null, Infinity);",
    "return JSON.stringify({ a: 1 }, null, -Infinity);",
    "return JSON.stringify({ a: 1 }, null, new Number(4));",
    "return JSON.stringify({ a: 1 }, null, '0123456789abcdef');",
    "return JSON.stringify({ a: 1 }, null, new String('->'));",
    "var s = new String('ab'); s.toString = function () { return 'XY'; }; return JSON.stringify({ a: 1 }, null, s);",
    "var n = new Number(2); n.valueOf = function () { return 3; }; return JSON.stringify({ a: 1 }, null, n);",
    "return JSON.stringify({ a: 1 }, null, true);",
    "return JSON.stringify({ a: 1 }, null, {});",
    // Boxed primitives and Symbol.toStringTag spoofing.
    "return JSON.stringify([new Number(5), new String('hi'), new Boolean(false)]);",
    "var n = new Number(5); n.valueOf = function () { return 9; }; return JSON.stringify(n);",
    "var s = new String('hi'); s.toString = function () { return 'bye'; }; return JSON.stringify(s);",
    "var fake = { a: 1 }; fake[Symbol.toStringTag] = 'Number'; return JSON.stringify(fake);",
    "var fake = { a: 1 }; fake[Symbol.toStringTag] = 'String'; return JSON.stringify(fake);",
    "var fake = { a: 1 }; fake[Symbol.toStringTag] = 'Boolean'; return JSON.stringify(fake);",
    "var fake = { a: 1 }; fake[Symbol.toStringTag] = 'BigInt'; return JSON.stringify(fake);",
    // Error kinds.
    "return JSON.stringify(1n);",
    "return JSON.stringify(Object(1n));",
    "return JSON.stringify({ a: 1 }, function () { return 1n; });",
    "var c = {}; c.self = c; return JSON.stringify(c);",
    "var c = []; c.push(c); return JSON.stringify(c);",
    "return JSON.stringify({ toJSON: function () { throw new RangeError('boom'); } });",
    // Descriptor.
    "var d = Object.getOwnPropertyDescriptor(JSON, 'stringify'); return JSON.stringify([JSON.stringify.name, JSON.stringify.length, d.writable, d.enumerable, d.configurable]);",
    // Hostile global overrides after guard load.
    "Object.keys = function () { return []; }; Array.isArray = function () { return false; }; Function.prototype.call = function () {}; Function.prototype.bind = function () {}; String.prototype.slice = function () { return ''; }; Array.prototype.join = function () { return ''; }; Number.prototype.valueOf = function () { return 0; }; return JSON.stringify({ a: [1, 2], b: 'ok' }, null, 2);",
    // Big key count doesn't break non-prototype key names.
    "return JSON.stringify({ a: 1, __proto__: 2 }, ['__proto__', 'a']);",
    // Primitive string fast path with extra undefined args.
    "return JSON.stringify('abc', undefined, undefined);",
];

fn run(guards: &str, body: &str) -> String {
    let mut ctx = Context::default();
    let src = format!("{guards}\n{HARNESS}\nseen(function () {{ {body} }});");
    match ctx.eval(Source::from_bytes(src.as_bytes())) {
        Ok(v) => v.as_string().map_or_else(|| "not a string".into(), |s| s.to_std_string_escaped()),
        Err(e) => format!("outside: {e}"),
    }
}

#[test]
fn guarded_json_stringify_matches_native_boa() {
    let guarded = format!("{BUILTIN_GUARDS_JS}\n{JSON_GUARDS_JS}");
    let mut wrong = Vec::new();
    for body in TABLE {
        let (native, wrapped) = (run("", body), run(&guarded, body));
        assert!(!native.starts_with("outside") && native != "not a string", "bad case: {body}: {native}");
        if native != wrapped {
            wrong.push(format!("{body}\n   native  {native}\n   wrapped {wrapped}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} differ:\n{}", wrong.len(), TABLE.len(), wrong.join("\n"));
}
