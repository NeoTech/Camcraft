;; A hand-written importer component of the camcraft:plugin@0.1.0 `importer-plugin` world, for the tests of
;; camcraft-plugin-wasm (Apache-2.0). It is compiled at test time with `wat::parse_str`; no .wasm is kept.
;; Provenance: the component model text format (github.com/WebAssembly/component-model, Explainer.md) and
;; its canonical ABI (CanonicalABI.md). Written by hand for CamCraft; no generator output.
;;
;; The tests replace three marks: @IMPORTS@ (more component imports), @MODULE@ (more fields of the core module
;; $main: data segments, functions) and @BODY@ (the code of `import-file`). The core function gets the entry
;; name, the file name, the file size and the options, and returns a pointer to its result:
;;   byte 0: 0 for ok, 1 for an error.
;;   ok:    the loss report text: ptr @4, len @8.
;;   error: the case @4 (0 permission-denied, 1 limit-exceeded, 2 invalid-manifest, 3 invalid-input, 4 trap,
;;          5 cancelled, 6 unsupported); a text: ptr @8, len @12; a field-failure: field @8 @12, reason @16 @20.
;; The fixtures keep their data below 196608, where the allocator starts.
;; The host functions that return a result write it at the pointer that is their last argument:
;;   read:    byte 0 is 0 for ok; the bytes: ptr @4, len @8.     write: byte 0 is 0 for ok.
;;   size:    byte 0 is 0 for ok; byte 8 is 1 for some; the size (u64) @16.
;;   resolve: byte 0 is 0 for ok; byte 4 is 1 for some; the path: ptr @8, len @12.
(component
  (import "camcraft:plugin/types@0.1.0" (instance $types
    (type $text string)
    (export "json" (type $json (eq $text)))
    (type $ff (record (field "field" string) (field "reason" string)))
    (export "field-failure" (type $ff-e (eq $ff)))
    (type $error (variant
      (case "permission-denied" string)
      (case "limit-exceeded" string)
      (case "invalid-manifest" $ff-e)
      (case "invalid-input" $ff-e)
      (case "trap" string)
      (case "cancelled")
      (case "unsupported" string)))
    (export "plugin-error" (type $error-e (eq $error)))
  ))
  (alias export $types "plugin-error" (type $plugin-error))
  (import "camcraft:plugin/log@0.1.0" (instance $log
    (type $level (enum "debug" "info" "warn" "error"))
    (export "level" (type $level-e (eq $level)))
    (export "log" (func (param "level" $level-e) (param "message" string)))
  ))
  (import "camcraft:plugin/control@0.1.0" (instance $control
    (export "progress" (func (param "fraction" f32) (param "message" string)))
    (export "cancelled" (func (result bool)))
  ))
  (import "camcraft:plugin/clock@0.1.0" (instance $clock
    (export "now" (func (result u64)))
  ))
  (import "camcraft:plugin/source@0.1.0" (instance $source
    (alias outer 1 $plugin-error (type $error))
    (export "plugin-error" (type $error-e (eq $error)))
    (type $fi (record (field "name" string) (field "size" u64)))
    (export "file-info" (type $fi-e (eq $fi)))
    (export "read" (func (param "path" string) (param "offset" u64) (param "len" u32)
      (result (result (list u8) (error $error-e)))))
    (export "size" (func (param "path" string) (result (result (option u64) (error $error-e)))))
    (export "resolve" (func (param "path" string) (result (result (option string) (error $error-e)))))
  ))
  (alias export $source "file-info" (type $file-info))
  (import "camcraft:plugin/model@0.1.0" (instance $model
    (alias outer 1 $plugin-error (type $error))
    (export "plugin-error" (type $error-e (eq $error)))
    (export "write" (func (param "bytes" (list u8)) (result (result (error $error-e)))))
  ))
  ;; @IMPORTS@

  ;; The memory and the allocator live in their own module, so that the host functions can be lowered
  ;; with them before $main is made.
  (core module $libc
    (memory (export "memory") 4)
    (global $heap (mut i32) (i32.const 196608))
    (func (export "realloc") (param $old i32) (param $old_size i32) (param $align i32) (param $size i32) (result i32)
      (local $at i32) (local $end i32) (local $have i32)
      (local.set $at (i32.and
        (i32.add (global.get $heap) (i32.sub (local.get $align) (i32.const 1)))
        (i32.sub (i32.const 0) (local.get $align))))
      (local.set $end (i32.add (local.get $at) (local.get $size)))
      (local.set $have (i32.mul (memory.size) (i32.const 65536)))
      (if (i32.gt_u (local.get $end) (local.get $have))
        (then
          (if (i32.eq
                (memory.grow (i32.shr_u (i32.add (i32.sub (local.get $end) (local.get $have)) (i32.const 65535))
                                        (i32.const 16)))
                (i32.const -1))
            (then unreachable))))
      (global.set $heap (local.get $end))
      (local.get $at))
  )
  (core instance $libc (instantiate $libc))
  (alias core export $libc "memory" (core memory $memory))
  (alias core export $libc "realloc" (core func $realloc))

  (alias export $log "log" (func $log-log))
  (core func $log-core (canon lower (func $log-log) (memory $memory) string-encoding=utf8))
  (alias export $control "progress" (func $progress))
  (core func $progress-core (canon lower (func $progress) (memory $memory) string-encoding=utf8))
  (alias export $control "cancelled" (func $cancelled))
  (core func $cancelled-core (canon lower (func $cancelled)))
  (alias export $clock "now" (func $now))
  (core func $now-core (canon lower (func $now)))
  (alias export $source "read" (func $read))
  (core func $read-core (canon lower (func $read) (memory $memory) (realloc $realloc) string-encoding=utf8))
  (alias export $source "size" (func $size))
  (core func $size-core (canon lower (func $size) (memory $memory) (realloc $realloc) string-encoding=utf8))
  (alias export $source "resolve" (func $resolve))
  (core func $resolve-core (canon lower (func $resolve) (memory $memory) (realloc $realloc) string-encoding=utf8))
  (alias export $model "write" (func $write))
  (core func $write-core (canon lower (func $write) (memory $memory) (realloc $realloc) string-encoding=utf8))
  (core instance $host
    (export "log" (func $log-core))
    (export "progress" (func $progress-core))
    (export "cancelled" (func $cancelled-core))
    (export "now" (func $now-core))
    (export "read" (func $read-core))
    (export "size" (func $size-core))
    (export "resolve" (func $resolve-core))
    (export "write" (func $write-core)))

  (core module $main
    (import "libc" "memory" (memory 1))
    (import "host" "log" (func $log (param i32 i32 i32)))
    (import "host" "progress" (func $progress (param f32 i32 i32)))
    (import "host" "cancelled" (func $cancelled (result i32)))
    (import "host" "now" (func $now (result i64)))
    (import "host" "read" (func $read (param i32 i32 i64 i32 i32)))
    (import "host" "size" (func $size (param i32 i32 i32)))
    (import "host" "resolve" (func $resolve (param i32 i32 i32)))
    (import "host" "write" (func $write (param i32 i32 i32)))
    ;; @MODULE@
    (func (export "import-file")
      (param $entry i32) (param $entry-len i32) (param $name i32) (param $name-len i32) (param $size i64)
      (param $options i32) (param $options-len i32) (result i32)
      (local $i i32)
      ;; @BODY@
    )
  )
  (core instance $main (instantiate $main (with "libc" (instance $libc)) (with "host" (instance $host))))
  (alias core export $main "import-file" (core func $import-file-core))
  (func $import-file (param "entry" string) (param "file" $file-info) (param "options" string)
    (result (result string (error $plugin-error)))
    (canon lift (core func $import-file-core) (memory $memory) (realloc $realloc) string-encoding=utf8))
  (instance $importer (export "import-file" (func $import-file)))
  (export "camcraft:plugin/importer@0.1.0" (instance $importer))
)
