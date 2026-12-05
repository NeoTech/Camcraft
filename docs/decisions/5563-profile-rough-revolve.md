## #5563 - Refit the common point of facet normals on a turned shoulder

**Decision.** After the area-trimmed fit finds a point, refit it once on
the normal lines within the existing distance tolerance. Use the new
point only if every one of those lines stays within tolerance.

**Why.** The trim can stop partway around a cylindrical band. On the
reported bolt, the resulting point selects arcs from the head, and the
bearing check refuses the incomplete ring. A refit on those contacts
recovers the rest of the ring for the same bearing check.

**Alternatives.** A larger angular gap or area allowance would also admit
more evidence against a common rotation axis. Constraining the point to
the candidate axis would assume the axis that this check must judge.

**Cost to change.** The refit adds one least-squares solve per pencil.
A replacement must pass the Profile Rough bolt test and the refusal
tests for crossed axes and off-centre features.
