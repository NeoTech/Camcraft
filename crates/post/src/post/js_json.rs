//! Pure-JS replacement for `JSON.stringify` (#10529).
//!
//! Boa 0.21.1's native `JSON.stringify` recurses in Rust for every nesting
//! level. Its cycle check only catches repeated object references, so an
//! endless `toJSON`, an endless `replacer`, a deep plain array/object, a
//! generating getter, or a `Proxy` overflows the native Rust stack and aborts
//! the process with no diagnostic.
//!
//! Running `JSON.stringify` traversal in JS keeps every level under Boa's
//! recursion limit, loop limit, and step budget, plus an explicit nesting cap,
//! cycle check, item cap, and output byte cap. The captured native
//! `JSON.stringify` stays private inside the closure and is only ever called
//! on a verified primitive `string` for spec-exact UTF-16 quoting (zero
//! recursion, zero JS callbacks).
//!
//! Load order: runs after `BUILTIN_GUARDS_JS` (reusing its capped
//! `Array.prototype.join`) and before callback wrappers so later wrappers
//! delegate non-callback calls to this safe implementation.
//!
//! Provenance: original JS from ECMA-262 ("JSON.stringify",
//! `SerializeJSONProperty`, `SerializeJSONObject`, `SerializeJSONArray`).

pub(crate) const JSON_GUARDS_JS: &str = r#"
(function () {
  "use strict";
  var _maxDepth = 64;
  var _maxItems = 131072;
  var _maxBytes = 4194304;
  var _JSON = JSON;
  var _nativeStringify = _JSON.stringify;
  var _defineProperty = Object.defineProperty;
  var _create = Object.create;
  var _keys = Object.keys;
  var _isArray = Array.isArray;
  var _TypeError = TypeError;
  var _RangeError = RangeError;
  var _floor = Math.floor;
  var _isFinite = isFinite;
  var _fnCall = Function.prototype.call;
  var _bind = _fnCall.bind(Function.prototype.bind);
  function uncurry(fn) { return _bind(_fnCall, fn); }
  var _slice = uncurry(String.prototype.slice);
  var _join = uncurry(Array.prototype.join);
  var _numValueOf = uncurry(Number.prototype.valueOf);
  var _strValueOf = uncurry(String.prototype.valueOf);
  var _boolValueOf = uncurry(Boolean.prototype.valueOf);
  var _bigIntValueOf = typeof BigInt === "function" ? uncurry(BigInt.prototype.valueOf) : null;
  var _spaces = "          ";

  function hasSlot(fn, v) {
    if (fn === null) return false;
    try { fn(v); return true; } catch (_e) { return false; }
  }
  function toLen(v) {
    var n = +v;
    if (!(n > 0)) return 0;
    return n > 9007199254740991 ? 9007199254740991 : _floor(n);
  }
  function quote(s) {
    return _nativeStringify(s);
  }
  function checkSize(bytes) {
    if (bytes > _maxBytes) {
      throw new _RangeError("post script JSON.stringify byte limit exceeded: max " + _maxBytes + " bytes");
    }
  }
  function buildPropertyList(replacer) {
    var len = toLen(replacer.length);
    if (len > _maxItems) {
      throw new _RangeError("post script JSON.stringify replacer limit exceeded: max " + _maxItems + " items");
    }
    var seen = _create(null);
    var list = _create(null);
    var count = 0;
    for (var k = 0; k < len; k++) {
      var v = replacer[k];
      var item;
      if (typeof v === "string") {
        item = v;
      } else if (typeof v === "number") {
        item = `${v}`;
      } else if (typeof v === "object" && v !== null && (hasSlot(_strValueOf, v) || hasSlot(_numValueOf, v))) {
        item = `${v}`;
      }
      if (item !== undefined && !(item in seen)) {
        seen[item] = true;
        list[count++] = item;
      }
    }
    list.length = count;
    return list;
  }
  function computeGap(space) {
    if (typeof space === "object" && space !== null) {
      if (hasSlot(_numValueOf, space)) {
        space = +space;
      } else if (hasSlot(_strValueOf, space)) {
        space = `${space}`;
      }
    }
    if (typeof space === "number") {
      if (space !== space || space < 1) return "";
      if (space >= 10) return _spaces;
      return _slice(_spaces, 0, _floor(space));
    }
    if (typeof space === "string") {
      return _slice(space, 0, 10);
    }
    return "";
  }
  function stringify(value, replacer, space) {
    if (typeof value === "string" && replacer === undefined && space === undefined) {
      return quote(value);
    }
    var replacerFn = null;
    var propertyList = null;
    if ((typeof replacer === "object" && replacer !== null) || typeof replacer === "function") {
      if (typeof replacer === "function") {
        replacerFn = replacer;
      } else if (_isArray(replacer)) {
        propertyList = buildPropertyList(replacer);
      }
    }
    var gap = computeGap(space);
    var stack = _create(null);
    var depth = 0;
    var indent = "";

    function serialize(key, holder) {
      var v = holder[key];
      if ((typeof v === "object" && v !== null) || typeof v === "bigint") {
        var toJSON = v.toJSON;
        if (typeof toJSON === "function") {
          v = _bind(toJSON, v)(key);
        }
      }
      if (replacerFn !== null) {
        v = _bind(replacerFn, holder)(key, v);
      }
      if (typeof v === "object" && v !== null && !_isArray(v)) {
        if (hasSlot(_numValueOf, v)) {
          v = +v;
        } else if (hasSlot(_strValueOf, v)) {
          v = `${v}`;
        } else if (hasSlot(_boolValueOf, v)) {
          v = _boolValueOf(v);
        } else if (hasSlot(_bigIntValueOf, v)) {
          v = _bigIntValueOf(v);
        }
      }
      if (v === null) return "null";
      if (v === true) return "true";
      if (v === false) return "false";
      var t = typeof v;
      if (t === "string") return quote(v);
      if (t === "number") return _isFinite(v) ? `${v}` : "null";
      if (t === "bigint") throw new _TypeError("cannot serialize bigint to JSON");
      if (t !== "object") return undefined;

      for (var si = 0; si < depth; si++) {
        if (stack[si] === v) throw new _TypeError("cyclic object value");
      }
      if (depth >= _maxDepth) {
        throw new _RangeError("post script JSON.stringify nesting limit exceeded: max " + _maxDepth);
      }
      stack[depth++] = v;
      var stepback = indent;
      var nextIndent = gap === "" ? "" : indent + gap;
      indent = nextIndent;
      var out;
      var partial = _create(null);
      var bytes = 2;
      if (_isArray(v)) {
        var len = toLen(v.length);
        if (len > _maxItems) {
          throw new _RangeError("post script JSON.stringify array limit exceeded: max " + _maxItems + " items");
        }
        var sepLen = gap === "" ? 1 : 2 + nextIndent.length;
        for (var i = 0; i < len; i++) {
          var elem = serialize(`${i}`, v);
          var text = elem === undefined ? "null" : elem;
          partial[i] = text;
          bytes += text.length + (i > 0 ? sepLen : 0);
          checkSize(bytes);
        }
        partial.length = len;
        if (len === 0) {
          out = "[]";
        } else if (gap === "") {
          out = "[" + _join(partial, ",") + "]";
        } else {
          out = "[\n" + nextIndent + _join(partial, ",\n" + nextIndent) + "\n" + stepback + "]";
        }
      } else {
        var ks = propertyList !== null ? propertyList : _keys(v);
        var klen = ks.length;
        if (klen > _maxItems) {
          throw new _RangeError("post script JSON.stringify object limit exceeded: max " + _maxItems + " keys");
        }
        var count = 0;
        var osepLen = gap === "" ? 1 : 2 + nextIndent.length;
        var colon = gap === "" ? ":" : ": ";
        for (var j = 0; j < klen; j++) {
          var p = ks[j];
          var prop = serialize(p, v);
          if (prop !== undefined) {
            var member = quote(p) + colon + prop;
            partial[count] = member;
            bytes += member.length + (count > 0 ? osepLen : 0);
            checkSize(bytes);
            count++;
          }
        }
        partial.length = count;
        if (count === 0) {
          out = "{}";
        } else if (gap === "") {
          out = "{" + _join(partial, ",") + "}";
        } else {
          out = "{\n" + nextIndent + _join(partial, ",\n" + nextIndent) + "\n" + stepback + "}";
        }
      }
      indent = stepback;
      depth--;
      stack[depth] = undefined;
      return out;
    }

    var wrapper = _create(null);
    _defineProperty(wrapper, "", { value: value, writable: true, enumerable: true, configurable: true });
    return serialize("", wrapper);
  }

  _defineProperty(_JSON, "stringify", {
    value: stringify,
    writable: true,
    enumerable: false,
    configurable: true
  });
})();
"#;

#[cfg(test)]
#[path = "js_json_tests.rs"]
mod tests;
