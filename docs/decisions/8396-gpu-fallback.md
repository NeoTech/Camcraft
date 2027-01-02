## #8396 - A lost graphics device is remembered, and a Settings choice

**Decided.** A backend that loses the graphics device goes into `gpu-lost.txt`
beside `prefs.json`. Later automatic starts try it last and say so in one
status line. Settings, Graphics device has a "Graphics system" choice that
counts at the next start. `--gpu-backend` and `CAMCRAFT_GPU_BACKEND` win over
both. A new choice in Settings, once written, empties the record, and so does
the "Try again" button of that page, at once. A choice that did not lose the
device stays first; one that did goes last, so a bad choice cannot trap the
user. After a loss the primary systems are tried before OpenGL.

**Why.** The driver can stop after the test frame passed (#8396). The record
stands outside `prefs.json` because the loss arrives on a wgpu callback, and a
save of the window would write over a value that it does not hold.

**Dropped.** A record that ends by itself after some starts: it would bring the
crash back without a word. A control on the Graphics page: the backend shows
on the Graphics device page.

**Cost to change later.** Small: one module, `gpu_memory.rs`.
