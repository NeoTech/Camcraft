## #5490 - Group repeated findings in the refused post dialog

**What was decided.** Keep the existing post refusal, posting behavior, posted output, and full diagnostic data unchanged. Add a bounded UI display adapter for the cached blocking findings. Group full cached warning matches deterministically by operation and finding kind, even when the normal diagnostic text contains the list separator. Show contiguous move ranges and unique move counts. Preserve distinct findings, including stock and part collisions.

Use cached `FluteShort` only as a supported explanation when a matching body collision actually blocked posting. Show that cause first, followed by one actionable fix. Center the dialog over the visible view.

**Dropped.** Thread a new structured error through the post APIs. That expands the change beyond the dialog. Unconditional cause inference could give readers an explanation that the findings do not support.

**Cost to change later.** A later consumer that needs structured grouped findings can add a shared representation at the post API boundary. The dialog adapter can then use that representation while preserving the current refusal behavior and raw diagnostic.
