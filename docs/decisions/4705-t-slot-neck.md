## #4705 - T-slot neck clearance follows the drawn outline

**What was decided.** Use the accepted drawn T-slot outline to carry the
noncutting neck clearance bands. Keep the nominal shank and cutter head
inputs, existing shape refusals, and no profile defaults. Reuse the existing
conservative band model and declared slot clearance check to preserve the
actual axial extent.

**Why.** The outline describes the neck bands without changing the nominal
shank or cutter head dimensions. The existing band model and clearance check
preserve the full axial extent.

**Considered and dropped.** Declaring a wider shank over its full length
would change the nominal shank input. Dropping the width refusal without
propagating the actual bands would lose neck clearance. Optional `.camtools`
persistence is deferred.

**Cost to change.** A later change to the band or persistence behavior must
update the T-slot outline inputs and the declared slot clearance check.
