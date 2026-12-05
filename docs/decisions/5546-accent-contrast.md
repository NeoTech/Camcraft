## #5546 - Text on the built-in accent reads 4.5:1

**Decided (by the UI owner, option 1):** the built-in themes use the
nearest accent fills that hold white text at the body tier: `#3276CF` dark
(4.54:1) and `#2576D6` light (4.52:1), from the 2026-11-29 UI/UX direction.
They replace SolidCraft's `#3A88EE` (2.93:1) and `#2678DA` (3.64:1). The
test now asserts `contrast::BODY`. The built-in tables publish a SolidCraft
palette with this accent (`built_in_palette`), so the Donate pill, the
selected tab, Generate and the kit pills all paint on one passing fill.

**Why:** 12-13 point labels are not large text; WCAG needs 4.5:1.

**Theme files:** a file that sets its own accent is not overridden. It
publishes `kit_palette` as before, and its text ink is `contrast::on_fill`
of its accent. A file without an accent takes the built-in one of its base.

**Dropped:** option 2 (keep 3:1 for bold labels and record an exception).
The semibold face stays for looks; it no longer carries the contrast.
