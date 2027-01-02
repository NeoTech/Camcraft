//! Pure-JS snapshot-iterator replacements for `Set` and `Map` (#10524).
//!
//! Boa 0.21.1's `SetLock` and `MapLock` finalizers (`ordered_set.rs:182`,
//! `ordered_map.rs:225`) call `downcast_mut` unconditionally instead of
//! `try_downcast_mut`. When GC runs during `SetIterator::next` (which holds a
//! read borrow of `OrderedSet` across result allocation) or
//! `MapIterator::create_map_iterator` (which holds a write borrow of
//! `OrderedMap` across iterator-object allocation), finalizing a dead iterator
//! panics in debug and aborts in release with `BorrowMutError`.
//!
//! Replacing `Set.prototype.{values,keys,entries,[Symbol.iterator]}` and
//! `Map.prototype.{values,keys,entries,[Symbol.iterator]}` during host setup
//! ensures user scripts can never construct or retain a native `SetIterator`
//! or `MapIterator`, while keeping `for...of`, spread, destructuring,
//! `Array.from`, `TypedArray.from`, `Object.groupBy`, `Map.groupBy`, and the
//! `Set` algebraic methods working through pure-JS iterators.
//!
//! The replacements snapshot via the native `forEach` built-ins, which drop
//! their borrows before calling the callback and store their lock guards on
//! the Rust stack (never in GC-finalized cells). Only our tiny internal
//! collector closure runs inside native `forEach`; user loop bodies remain on
//! Boa's normal budgeted VM loop.
//!
//! Provenance: original JS from the public ECMAScript text (ECMA-262,
//! "Properties of the Set Prototype Object" and "Properties of the Map
//! Prototype Object").

pub(crate) const ITER_GUARDS_JS: &str = r#"
(function () {
  "use strict";
  var _Object = Object;
  var _create = _Object.create;
  var _defineProperty = _Object.defineProperty;
  var _getPrototypeOf = _Object.getPrototypeOf;
  var _iterator = Symbol.iterator;
  var _toStringTag = Symbol.toStringTag;
  var _call = Function.prototype.call.bind(Function.prototype.call);
  var _nativeSetForEach = Set.prototype.forEach;
  var _nativeMapForEach = Map.prototype.forEach;
  var _iterProto = _getPrototypeOf(_getPrototypeOf([].values()));
  var _setIterProto = _create(_iterProto);
  _defineProperty(_setIterProto, _toStringTag, {
    value: "Set Iterator",
    writable: false,
    enumerable: false,
    configurable: true,
  });
  var _mapIterProto = _create(_iterProto);
  _defineProperty(_mapIterProto, _toStringTag, {
    value: "Map Iterator",
    writable: false,
    enumerable: false,
    configurable: true,
  });

  function defMethod(target, name, fn) {
    _defineProperty(target, name, {
      value: fn,
      writable: true,
      enumerable: false,
      configurable: true,
    });
  }

  function makeIterator(proto, items, len, kind) {
    var idx = 0;
    var iter = _create(proto);
    _defineProperty(iter, "next", {
      value: function next() {
        if (items === null || idx >= len) {
          items = null;
          return { value: undefined, done: true };
        }
        var i = idx++;
        if (kind === 0) return { value: items[i], done: false };
        if (kind === 1) {
          var v = items[i];
          return { value: [v, v], done: false };
        }
        return { value: [items[i * 2], items[i * 2 + 1]], done: false };
      },
      writable: true,
      enumerable: false,
      configurable: true,
    });
    return iter;
  }

  var setValues = function values() {
    var items = _create(null);
    var len = 0;
    _call(_nativeSetForEach, this, function (v) {
      items[len++] = v;
    });
    return makeIterator(_setIterProto, items, len, 0);
  };
  var setEntries = function entries() {
    var items = _create(null);
    var len = 0;
    _call(_nativeSetForEach, this, function (v) {
      items[len++] = v;
    });
    return makeIterator(_setIterProto, items, len, 1);
  };

  var mapKeys = function keys() {
    var items = _create(null);
    var len = 0;
    _call(_nativeMapForEach, this, function (_v, k) {
      items[len++] = k;
    });
    return makeIterator(_mapIterProto, items, len, 0);
  };
  var mapValues = function values() {
    var items = _create(null);
    var len = 0;
    _call(_nativeMapForEach, this, function (v) {
      items[len++] = v;
    });
    return makeIterator(_mapIterProto, items, len, 0);
  };
  var mapEntries = function entries() {
    var items = _create(null);
    var len = 0;
    _call(_nativeMapForEach, this, function (v, k) {
      items[len * 2] = k;
      items[len * 2 + 1] = v;
      len++;
    });
    return makeIterator(_mapIterProto, items, len, 2);
  };

  defMethod(Set.prototype, "values", setValues);
  defMethod(Set.prototype, "keys", setValues);
  defMethod(Set.prototype, _iterator, setValues);
  defMethod(Set.prototype, "entries", setEntries);

  defMethod(Map.prototype, "keys", mapKeys);
  defMethod(Map.prototype, "values", mapValues);
  defMethod(Map.prototype, "entries", mapEntries);
  defMethod(Map.prototype, _iterator, mapEntries);
})();
"#;

#[cfg(test)]
#[path = "js_iter_tests.rs"]
mod tests;
