## #5911 - setup sheet as PDF: an in-tree writer, first part

**Decided (unattended, on the maintainer session's approval of the first part):**
- A PDF writer of about 100 lines in `crates/app/src/setup_sheet/pdf_writer.rs`: A4 pages of plain text in the built-in Courier font, from the file structure of ISO 32000-1. No new crate and no outside program.
- `setup_sheet::pdf::render_pdf(world, detailed_steps)`: one section for each setup (the text sheet as it is), the steps as an option, off by default.
- MCP tool `export_setup_sheet_pdf {path, detailed_steps?}`, a file write like `export_holders`. It is gated as a file write in live mode.
- Steps (`setup_sheet/steps.rs`) come only from the project data: a tool to load (kind, diameter, flute length), the work offset and zero point when the offset is placed, and each tool's operations with their time. A step with no data is left out.

**Why:** the issue asks for a PDF path without an outside program. Text pages need none of the font, image or compression code of a PDF crate, and the writer is easy to check byte by byte (header, cross-reference offsets, trailer).

**Dropped or left for later:**
- A PDF crate: a new dependency, and the maintainer decides those.
- Embedded PNG pictures, line drawings, and the pictures of stock, setup, tools and operations: the writer has no image code yet, and the step text needs none.
- The part drawing from SolidCraft: `drawing.export`, `drawing.view.snapshot` and `drawing.dimension.add` are not on `main` (comment on #5911).
- Steps that need data the project does not hold: tool stick-out, jaw height and parallels, probe notes, the between-setups turn. Tool numbers and offsets are not read either.
- A UI button for the PDF: the Export action of the text sheet is not changed.
- Characters outside Latin-1 print as `?`: visible, never dropped.

**Cost to change later:** an image object or a second font adds objects to `build`; the cross-reference code stays the same. A UI button calls `render_pdf`.
