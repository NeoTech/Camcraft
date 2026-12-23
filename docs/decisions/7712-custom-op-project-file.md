## #7712 - The project file stores a Custom Op with a version of its own

**Decided.**

- A Custom Op is a new operation kind, `OpType::Custom`, id 52. In the file
  it is one more `params` arm, `custom`: `version`, `clearance_z`, `nodes`
  and `wires`. A node names a kernel stage by its catalogue name (#7710). A
  wire joins an output port to an input port, each by node index and name.
- The payload has its own format version, 1. A build that does not know the
  version, a stage, a port, a parameter or a key refuses the whole file
  before it writes to the world. The message names the operation, the kind
  and the version.
- The file steps to v105 only when it holds a Custom Op, like v104 (#7882).
  An older build then refuses the file by its version. Each other file keeps
  its version and its bytes.
- A file that holds a `custom` arm under an older stamp opens, as a tab
  position under a stamp below v104 does. The next save writes v105.
- The kind is stored only. No machine admits it, so the ribbon, the search
  and the type menu do not offer it, the MCP list leaves it out, and the
  create and edit doors refuse it. Generate refuses it by name. The post
  refuses it also when the file has a current cached path.
- Apply Cut Recipe refuses it, because this build cannot tell which values of
  a graph are coordinates of the source operation.

**Why.** An old build that skips an unknown block would show or post a
different job without a word. A refusal by name is the safe answer. The
payload version is separate from the file version because the graph will
change more often than the rest of the file.

**The contract with #7711.** The DTO (`project/custom_op_dto.rs`) is the file
contract. The graph type of #7711 converts to it and from it. It can replace
the plain data in `operation/types/custom.rs` without a file change.

**Dropped.**

- To keep an unknown payload as raw JSON and open the rest of the file: the
  user would see a job with a hole in it.
- To step `PROJECT_VERSION` for every file: older builds would refuse files
  that they can read.
- To check loops, missing inputs and wire types at load: this belongs to the
  creation check of #7711. A graph that is readable but incomplete opens, and
  it cannot be generated or posted.
- To check a parameter value against the type of its port: same reason.

**Cost to change later.** The stage, port and parameter names of the kernel
catalogue are now words of the file. A rename needs payload version 2 and a
conversion in `custom_op_dto::settle`. A new payload key also needs
version 2, because version 1 refuses unknown keys. If a different change
takes v105 first, renumber `CUSTOM_OP_PROJECT_VERSION` and the number 105 in
`project_roundtrip/custom_op.rs` and `predrilled_entry/only_file.rs`
together.
