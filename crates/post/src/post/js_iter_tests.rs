//! #10524: our pure-JS `Set`/`Map` iterator wrappers match native Boa
//! semantics across values, keys, entries, iteration forms, prototypes,
//! receiver checks, algebraic Set methods, and overwritten globals.
//! Provenance: original expressions; native Boa output is the reference.

use super::ITER_GUARDS_JS;
use boa_engine::{Context, Source};

const TABLE: &[&str] = &[
    // Identity, method names, and arity.
    "return [Set.prototype.values === Set.prototype.keys, Set.prototype.values === Set.prototype[Symbol.iterator], Map.prototype.entries === Map.prototype[Symbol.iterator]].join(',');",
    "return [Set.prototype.values.name, Set.prototype.entries.name, Map.prototype.keys.name, Map.prototype.values.name, Map.prototype.entries.name].join(',');",
    "return [Set.prototype.values.length, Set.prototype.entries.length, Map.prototype.keys.length, Map.prototype.values.length, Map.prototype.entries.length].join(',');",
    // Basic values/keys/entries and exhaustion.
    "var s = new Set([1, 'a', null, undefined]); return JSON.stringify([Array.from(s.values()), Array.from(s.keys()), Array.from(s.entries())]);",
    "var m = new Map([['k1', 10], [2, 'v2'], [null, undefined]]); return JSON.stringify([Array.from(m.keys()), Array.from(m.values()), Array.from(m.entries())]);",
    "var it = new Set([7]).values(); return JSON.stringify([it.next(), it.next(), it.next()]);",
    "var it = new Map([[1, 2]]).entries(); return JSON.stringify([it.next(), it.next(), it.next()]);",
    "var it = new Set().values(); return JSON.stringify([it.next(), it.next()]);",
    // Prototype, toStringTag, and Iterator protocol.
    "var it = new Set([1]).values(); return [Object.prototype.toString.call(it), it[Symbol.iterator]() === it].join(',');",
    "var it = new Map([[1, 2]]).entries(); return [Object.prototype.toString.call(it), it[Symbol.iterator]() === it].join(',');",
    // Walk forms.
    "var s = new Set([1, 2, 3]); var [a, b, c] = s; return JSON.stringify([[...s], [a, b, c], Array.from(s), Array.from(Int32Array.from(s))]);",
    "var m = new Map([[1, 10], [2, 20]]); var [a, b] = m; return JSON.stringify([[...m], [a, b], Array.from(m)]);",
    "var s = new Set([1, 2, 3]); return JSON.stringify(Object.groupBy(s, function (x) { return x % 2; }));",
    "var m = new Map([[1, 'a'], [2, 'b'], [3, 'c']]); return JSON.stringify(Array.from(Map.groupBy(m, function (e) { return e[0] % 2; })));",
    "return JSON.stringify([Array.from(new Set(new Set([3, 1, 2]))), Array.from(new Map(new Map([['a', 1], ['b', 2]])))]);",
    // Set algebraic methods (which call `other.keys()`).
    "var a = new Set([1, 2, 3]), b = new Set([2, 3, 4]); return JSON.stringify([Array.from(a.union(b)), Array.from(a.intersection(b)), Array.from(a.difference(b)), Array.from(a.symmetricDifference(b)), a.isDisjointFrom(b), a.isSubsetOf(b), new Set([2, 3]).isSubsetOf(a), a.isSupersetOf(new Set([1, 2]))]);",
    // Incompatible receivers throw TypeError.
    "function err(fn) { try { fn(); return 'ok'; } catch (e) { return e.name; } } return [err(function () { Set.prototype.values.call({}); }), err(function () { Set.prototype.entries.call(null); }), err(function () { Set.prototype.values.call(new Map()); }), err(function () { Map.prototype.keys.call({}); }), err(function () { Map.prototype.values.call(undefined); }), err(function () { Map.prototype.entries.call(new Set()); })].join(',');",
    // Overwritten globals and Object.prototype accessors do not break iteration.
    "var s = new Set([4, 5]); var m = new Map([[1, 2]]); var cr = Object.create; Object.defineProperty(Object.prototype, '0', { set: function () { throw new Error('setter hit'); }, configurable: true }); try { Array.prototype.push = function () {}; Object.create = null; var sv = ''; var mv = ''; for (var v of s) sv += v + ','; for (var e of m) mv += e[0] + ':' + e[1] + ','; return sv + '|' + mv; } finally { Object.create = cr; delete Object.prototype['0']; }",
    // Subclasses still work.
    "class MySet extends Set {} class MyMap extends Map {} var s = new MySet([1, 2]); var m = new MyMap([['x', 9]]); return JSON.stringify([[...s], [...m]]);",
];

fn run(guards: &str, body: &str) -> String {
    let mut ctx = Context::default();
    let src = format!("{guards}\n(function () {{ {body} }})();");
    match ctx.eval(Source::from_bytes(src.as_bytes())) {
        Ok(v) => v.as_string().map_or_else(|| "not a string".into(), |s| s.to_std_string_escaped()),
        Err(e) => format!("error: {e}"),
    }
}

#[test]
fn set_and_map_iterator_wrappers_match_native_boa() {
    let mut wrong = Vec::new();
    for body in TABLE {
        let (native, wrapped) = (run("", body), run(ITER_GUARDS_JS, body));
        assert!(!native.starts_with("error:") && native != "not a string", "bad test case: {body}: {native}");
        if native != wrapped {
            wrong.push(format!("{body}\n   native  {native}\n   wrapper {wrapped}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} differ:\n{}", wrong.len(), TABLE.len(), wrong.join("\n"));
}
