// Brother CNC-A00 controller (2001) - 3-axis tapping centre / drill-tap mill.
// Named for the CONTROL, not one machine: the A00 is the older, macro-less
// control of the TC-31A/31AN/22A/S2A/32A/R2A/20A/S2B family, and the manual
// this dialect was specced from covers that whole family. The machine it has
// been run on is an S2A.
//
// Provenance (Clean-Room Protocol): the dialect is specced for BEHAVIOUR
// only, from public sources - Brother's manual for this control, the
// "TC-S2A G-code manual" (eTCOMNCPR5-1, 2004-5-18) and the TC-S2A NC
// operation manual - plus the programs the machine itself stores, read
// back over its link. No vendor post script, template or community post
// text was read, adapted or paraphrased. The hook contract and the
// record vocabulary are this repo's own: docs/CNC-INTERMEDIATE.md and
// assets/posts/AGENTS.md.
//
// What this control is, and what that costs the script:
//
//   * No unit word. G20/G21 do not exist (G-code manual 1.4: the unit is
//     a user parameter), so no unit word is ever written. The document's
//     unit must agree with the machine's own (`machineUnits`), and a
//     document in the other unit is refused by name - converted, never.
//   * No plane word. G17/G18/G19 are not commands on this control; XY is
//     the plane. An XZ or YZ arc is refused by name, never written as
//     G18/G19. (The control has G102/G103 and G202/G203 for those arcs;
//     their word set is not verified by a golden here, so the script
//     refuses instead of guessing.)
//   * Tapping is G77 (synchro) with I = thread pitch or J = number of
//     threads (manual 5.4.4), never G84: threads are defined by pitch or by
//     threads per unit, not by a feed word. M241-M250 select the Z-axis tap
//     time constant as 10%-100% of the machine's maximum, in ten steps
//     (manual 12.3.12); which spindle speed falls in which step depends on
//     the machine's maximum tap rotation, so the table in use is the
//     tapSpeedMax option (600 rpm per step over 0-6000 by default) and a tap
//     above that maximum has no row and is refused.
//   * G100 is the non-stop ATC cycle (manual 5.5): tool change,
//     reposition, tool length offset and the spindle start share one
//     block. It cancels the tool offset, so G43 H is commanded with it.
//   * G54-G59 plus the 48 extension systems G54.1 P1-P48 are live; a
//     probe result is committed with G10 L2 Pn (manual 3.7), which is the
//     plain data-setting form. G10 L98/L99 belong to the origin
//     measurement option and are never written.
//   * A decimal point is not optional: manual 1.4, command type 2 reads a
//     point-less length in least increments (X14 is 0.014 mm). Every
//     length and angle word this script writes carries its point.
//   * `#3000 = n (TEXT)` raises alarm 9000+n with the first 20 characters
//     of TEXT (manual 12.x); every alarm text below fits the field.
//   * A comment is written between "(" and ")" (operation manual 1.x).
//   * The text is uppercase throughout: the control stores no lowercase
//     character and a `SAV` containing one is rejected without a code
//     (machine check 2026-12-12), so every line leaves through emit().
//   * A colon is the one character the control does not keep: `(A:B)` is
//     stored and read back as `(AOB)`, so clean() writes a dash instead.
//   * Tape framing: `%` tape start, the label letter and the file name,
//     then the program number block, which the control discards on input
//     (NC operation manual 10.5.1); `%` ends the tape.
//   * No 4th axis is fitted and none is planned: a move that turns A, B
//     or C is refused by name.
//
// Determinism law: no timestamps, no randomness - the same stream always
// posts to the same text (the golden files depend on it).

description = "Brother CNC-A00 (3-axis tapping centre / drill-tap mill, G77 synchro tapping, G100 tool change)";
vendor = "Camcraft";
legal = "Original clean-room work; Brother TC-S2A manuals and the machine's own programs, behaviour only";
certificationLevel = 1;
minimumRevision = 1;
extension = "nc";
setCodePage = "utf-8";
capabilities = 1; // reference contract: integer feature mask (bit 1 = milling)
coolantModes = true; // reads PARAM Coolant: the engine refuses a non-flood ask for a post without it
afterModes = true; // reads PARAM AfterOperation: the engine refuses a stop or home ask for a post without it
workOffsetIndex = true; // reads PARAM WorkOffset as the 1-based offset number
workOffsetMax = 54; // G54..G59 and the 48 extension systems G54.1 P1..P48 (manual 3.14)
millSpindleReverse = true; // reads PARAM MillSpindle: M4 for a left-hand-cut mill
threadHands = true; // reads PARAM SpindleDirection: a left-hand thread pass turns M4
programUnits = "mm inch"; // the A00 has no unit word: lengths follow the document, the unit is the machine's
endUnits = "note"; // the A00 cannot switch units at program end: the ask is noted once
// Not declared, and so refused by name by the engine where the ask comes:
//   axisInversion / probeAxisInversion - no golden verifies a mirrored
//     program or a mirrored probe on this machine, and its axis directions
//     are the owner's wiring (X+ is not verified);
//   wcsRotation - the control has G68/G69 (manual 3.15), but the post does
//     not emit them: the A00's G68 word set is not verified here;
//   leftHandTapping - G78/G74 reverse tapping is a left-hand thread cycle
//     this post does not write yet (see the open questions in
//     docs/04-camcraft-a00-post.md);
//   rotariesBeforeTraverse / uprightReturn / trunnion* - no rotary is
//     fitted.

declaredOptions = {
  // ---- format
  showSequenceNumbers: {
    type: "enum",
    title: "Sequence numbers",
    group: "Format",
    description: "Where to emit N-word block numbers",
    choices: [
      { id: "off", title: "Off" },
      { id: "every-block", title: "Every block" },
      { id: "tool-change", title: "On tool change" },
      { id: "op-start", title: "On operation start" },
    ],
    default: "off",
  },
  sequenceNumberStart: { type: "integer", title: "First sequence number", group: "Format", description: "Starting N number", min: 1, max: 999999, default: 10 },
  sequenceNumberIncrement: { type: "integer", title: "Sequence number increment", group: "Format", description: "Step between sequence numbers", min: 1, max: 10000, default: 10 },
  separateWordsWithSpace: { type: "boolean", title: "Separate words with space", group: "Format", description: "Insert a space between G-code words on a block", default: true },
  writeMachine: { type: "boolean", title: "Write machine header", group: "Header & comments", description: "Emit a comment naming the machine in the header", default: false },
  writeToolList: { type: "boolean", title: "Write tool list", group: "Header & comments", description: "Emit a summary comment per tool at program start", default: false },
  writeVersion: { type: "boolean", title: "Write post version", group: "Header & comments", description: "Emit post metadata comment in the header", default: false },
  // ---- the machine's own settings
  machineUnits: {
    type: "enum",
    title: "Machine unit system",
    group: "Machine",
    description: "The unit the control's parameter is set to. The A00 has no unit word, so a job in the other unit is refused rather than converted; it also decides whether a tap's thread is written as I (lead) or J (threads per unit)",
    choices: [
      { id: "metric", title: "Metric (mm)" },
      { id: "inch", title: "Inch" },
    ],
    default: "metric",
  },
  tapTimeConstant: {
    type: "enum",
    title: "Tap time constant (M241-M250)",
    group: "Machine",
    description: "Select the Z-axis speed time constant for tapping from the tapping speed, as 12.3.12 requires: M241-M250 are 10% to 100% of the machine's maximum tap time constant in ten steps, and the manual prints one speed-to-code table per maximum tap rotation. Automatic rounds UP, which is the safe direction - a constant shorter than the optimum raises TOO SMALL TIME CONSTANT",
    choices: [
      { id: "auto", title: "Automatic (M241-M250)" },
      { id: "off", title: "Do not write it" },
    ],
    default: "auto",
  },
  parkX: {
    type: "number",
    title: "Park position X (machine frame, negative)",
    group: "Machine",
    description: "The control's parking position in MACHINE coordinates, written as G53 X<value> at the end of the program (owner: X-240 on this machine). 0 disables it and the footer falls back to the XY reference return G28 X0. Y0.",
    default: -240,
  },
  parkY: {
    type: "number",
    title: "Park position Y (same frame as X)",
    group: "Machine",
    description: "Y of the parking position in the G100 end block. 0 leaves Y out of the block entirely, which parks X only",
    default: 0,
  },
  tapSpeedMax: {
    type: "enum",
    title: "Maximum tap rotation",
    group: "Machine",
    description: "Which of manual 12.3.12's two tables this machine follows. It picks the step size of M241-M250: 600 rpm per step over 0-6000, or 800 rpm per step over 0-8000. The 6000 rpm table is the safe default even on an 8000 rpm machine, because rounding up through the finer table can only make the time constant longer, never shorter. A tap above the chosen maximum has no row and is refused",
    choices: [
      { id: "6000", title: "6000 rpm (600 rpm per step)" },
      { id: "8000", title: "8000 rpm (800 rpm per step)" },
    ],
    default: "6000",
  },
  // ---- the owner's own wiring, declared and off unless configured
  probeToleranceCheck: { type: "boolean", title: "Probe tolerance alarm (IF/GOTO)", group: "Probing", description: "Write the out-of-tolerance check as a macro branch. Tape run on this control executes no macro branch (no IF, no sub-program, no loop), so turn this off for a program you will drip-feed: the result is still committed to the work offset and the deviation is left in #190.. for the operator's screen. The check's GOTO labels live in N9000-N9940, so a program numbered every-block past N9000 would collide with them - keep sequence numbers off or sparse in a probing program", default: true },
  probeAssertions: { type: "boolean", title: "Probe contact assertions (M320/M321)", group: "Probing", description: "Write the control's own contact assertions: M320 after a touch (the stylus must be touching), M321 after a protected move and after a back-off (it must be clear). The A00 documents M320/M321 as the measurement device's sensor on/off and every program this machine already runs asserts with them; a machine with no measurement device fitted sets this off", default: true },
  probeEnable: { type: "string", title: "Words that arm the probe", group: "Probing", description: "Machine-specific M-words written once before a probing section's first move: this machine's own probe programs arm the measurement with M405 then M450 (a level output and a one-shot - the owner's wiring, D-007). Space-separated; empty writes nothing", default: "" },
  probeOrientation: { type: "boolean", title: "Orient the spindle before a touch (M19 R0)", group: "Probing", description: "Write M19 R0 once per probing section, before its first move, so the stylus's angular position - and with it its effective radius - repeats. The programs this machine already runs do this", default: true },
  probeLengthOffset: { type: "integer", title: "Length offset register for a probe", group: "Probing", description: "The H register a probe section's G43 commands: 0 means the tool number's own register. The machine's own probe programs keep the stylus length in H99, so set 99 when the probe tool's register does not hold the stylus", min: 0, max: 99, default: 0 },
  // ---- behavior
  optionalStop: { type: "boolean", title: "Optional stop (M1)", group: "Behavior", description: "Write M1 before tool changes after the first operation", default: false },
  useRadiusArcs: { type: "boolean", title: "Use radius (R) arcs", group: "Cycles & arcs", description: "Write the R word instead of I/J arc centres", default: false },
  cycleReturn: {
    type: "enum",
    title: "Cycle return level",
    group: "Cycles & arcs",
    description: "Where a canned cycle puts the tool after a hole (manual 5.3.3). Initial point (G98) is the group's own return: the post seats the tool on the section's RetractPlane before the cycle takes effect, so every hole returns there and a pattern posts as ONE cycle with a bare X Y block per further hole. R point (G99) returns each hole to the R plane; since a traverse between holes would then run at R - inside the work, below the height the toolpath was verified at - that mode posts one cycle per hole with the traverse seated at the RetractPlane",
    choices: [
      { id: "R", title: "R point (G99)" },
      { id: "initial", title: "Initial point (G98)" },
    ],
    default: "initial",
  },
};

// #1388: optional explanations; conservative house budgets, not control maxima.
explains = "paren";
commentMax = 60;
explainBlockMax = 80;

// ---------------------------------------------------------------- state
var wcsWord = "G54"; // from the WorkOffset PARAM
var wcsIndex = 1; // the 1-based offset number wcsWord writes
var sRpm = 0; // S/M3 waits for the section: the stream order is PARAMs, TOOL, SECTION
var spindleWait = false;
var spinRev = false; // PARAM MillSpindle / SpindleDirection reverse: this section's spindle runs M4
var toolWait = false;
var tNo = 0;
var inCycle = false; // a cycle group is open; its chain is suppressed
var cycleSig = ""; // g|Z|R|Q|P|lead of the open group (modal X Y holes)
var cycX = 0, cycY = 0, cycZ = 0, cycR = 0, cycF = 0; // the open group's last hole: XY, bottom, R plane, feed
var cycleDwell = false; // the cycle group carries the dwell (no separate G04)
var cycleRet = "R"; // G99 (R point) or G98 (initial point) between the holes
var seatKnown = false; // this section moved, so the stream's Start is where the tool is
var hopZ = null; // the section's RetractPlane (its hop), null when unstated
var clearZ = null; // the section's ClearancePlane, null when unstated
var coolant = ""; // the M-code this program started, if any
var coolantAsk = "flood"; // the section's PARAM Coolant, flood when unstated
var afterAsk = ""; // the section's PARAM AfterOperation, none when unstated
var setupNext = ""; // the section's PARAM SetupChange
var homedAt = -1; // linesWritten() just after a trip home
var coolantOp = ""; // the section's OperationName, for refusals
var sectionOpen = false; // preamble written
var spindleOn = false; // the section's spindle runs
var speedStated = false; // this section states its own spindle speed
var probeSection = false; // section is a probe section (0 rpm and a touch probe)
var probeStopFor = false; // the section states 0 rpm: where the arming and the stylus register belong
var kindProbe = false; // PARAM ToolKind names a touch probe
var spindleRefused = false;
var toolRefused = false;
var inch = false; // the document's unit (postOptions.Units)
var machineUnits = "metric"; // the control's parameter (declaredOption machineUnits)
var orgX = 0, orgY = 0, orgZ = 0; // the WCS slot origin: the stream speaks world coordinates
var compG = ""; // G41/G42/G40 pending for the next straight block
var compD = ""; // the D word riding the engage block
var compOn = false;
var wearNoted = false;
var planeRefused = false; // an out-of-plane arc, counted once
var rotaryRefused = false; // a rotary move, counted once
var seqNum = 0;
var seqNextForce = false;
var secStarted = 0;
var setupName = "", setupSaid = "", opName = "", opKind = "";
var toolName = "", toolKind = "", toolDia = 0, toolCr = 0;
var g43Z = null; // the height the G43/G100 block went to (spent by the first motion)
var xyUnknown = true; // X/Y (and the height) are unknown
var traverseRefused = false;

// ------------------------------------------------------------ helpers
function has(v) { return v !== null && v !== undefined && isFinite(v); }
function pad2(n) { n = Math.round(Number(n) || 0); return n < 10 ? "0" + n : String(n); }
function trimNum(s) {
  if (s.indexOf(".") >= 0) s = s.replace(/0+$/, "").replace(/\.$/, "");
  return s === "-0" ? "0" : s;
}
// Manual 1.4: under command type 2 a length with no point is read in least
// increments (X14 is 0.014 mm), so every length and angle carries its point.
function pt(s) { return s.indexOf(".") >= 0 ? s : s + "."; }
function fn(v) { // a length as text: mm at three decimals, or inch at four
  if (!has(v)) return "0";
  return trimNum(Number(inch ? v / 25.4 : v).toFixed(inch ? 4 : 3));
}
function fu(v) { return pt(fn(v)); } // a length word, with its point
function fa(v) { return pt(has(v) ? trimNum(Number(v).toFixed(3)) : "0"); } // an angle word
function ff(v) { // a feed: whole mm/min, or in/min at two decimals
  if (!(has(v) && v > 0)) return "0";
  return pt(inch ? trimNum((v / 25.4).toFixed(2)) : String(Math.round(v)));
}
function ni(v) { return has(v) ? String(Math.round(v)) : "0"; } // integer word (rpm)
function w(letter, v) { return has(v) ? letter + fu(v) : ""; }
function fw(v) { return has(v) ? "F" + ff(v) : ""; }
function wo(letter, v, o) { return has(v) ? letter + fu(v - o) : ""; } // axis word, origin-relative
function xyz(p) { return [wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ)]; }
function arcWord(k, v) {
  return wo(k, v, k === "X" ? orgX : (k === "Y" ? orgY : orgZ));
}
// A macro-B expression `expr - v` with v's sign folded into the operator,
// so a negative v never writes a doubled sign (#100--15).
function minusU(expr, v) {
  var s = fn(v);
  if (s === "0") return expr;
  return s.charAt(0) === "-" ? expr + "+" + s.substring(1) : expr + "-" + s;
}
function optBool(k, def) {
  return typeof postOptions !== "undefined" && postOptions && typeof postOptions[k] === "boolean" ? postOptions[k] : def;
}
function optInt(k, def) {
  return typeof postOptions !== "undefined" && postOptions && typeof postOptions[k] === "number" && isFinite(postOptions[k]) ? Math.round(postOptions[k]) : def;
}
function optStr(k, def) {
  return typeof postOptions !== "undefined" && postOptions && typeof postOptions[k] === "string" ? postOptions[k] : def;
}
// The probe tolerance check spends labels from N9000 upward (probeLabelNext), and
// those labels are *sequence numbers*: the same N space a numbered block uses. So
// nextSeq() must never hand out a number the branch targets own, or `GOTO 9000`
// resolves to the block rather than the label and the branch re-enters the section.
var probeLabelCeiling = 9940;
function nextSeq() {
  var inc = optInt("sequenceNumberIncrement", 10);
  if (seqNum <= 0) seqNum = optInt("sequenceNumberStart", 10);
  else seqNum += inc;
  if (seqNum >= 9000 && seqNum <= probeLabelCeiling) {
    msg("sequence numbers ran into the probe branch labels (N9000-N9940): numbering skips past them, because a GOTO target and a block number would otherwise collide");
    seqNum = probeLabelCeiling + inc;
  }
  return "N" + seqNum;
}
function isCommentOnly(a) {
  return a.length === 1 && String(a[0]).charAt(0) === "(" && String(a[0]).charAt(String(a[0]).length - 1) === ")";
}
// The control stores no lowercase character: a `SAV` whose text contains one is
// rejected outright - no completion code, only alarm 7558 "received data invalid".
// Machine check 2026-12-12: `(abc)` and `(ArcScrap)` refused, `(OPERATION)` and
// `(ABCDEFGHIJKLMNOPQRSTUVWXYZ)` accepted; length, `:` and `-` are all fine.
// So every line leaves through emit(), which uppercases it: an operation name,
// a tool description or a model warning never reaches the control uncased.
function upc(s) { return String(s).replace(/[a-z]+/g, function (m) { return m.toUpperCase(); }); }
function emit(s) { writeln(upc(s)); }
function rawBlock(words) {
  var a = [];
  for (var i = 0; i < words.length; i++) {
    if (words[i] !== "" && words[i] !== null && words[i] !== undefined) a.push(words[i]);
  }
  if (a.length > 0) {
    var line = a.join(" "), c = explain(a);
    if (c && line.length + 1 + c.length <= explainBlockMax) line += " " + c;
    emit(line);
  }
}
// Manual 5.4.21: four things must never share a block with a drilling cycle,
// and the order inside the block decides whether it machines at all. The post
// composes its own blocks, so this can only fire on a defect - it is a detector,
// not a rewrite: a silently "fixed" block would hide the bug that made it.
function cycleBlockGuard(a) {
  var cyc = false, i = 0;
  for (i = 0; i < a.length; i++) {
    var s = String(a[i]);
    if (/^G(73|74|7[678]|8[1-7]|89|173|177|178|18[12356]|189)$/.test(s)) cyc = true;
  }
  if (!cyc) return;
  for (i = 0; i < a.length; i++) {
    var wd = String(a[i]);
    if (/^G0[0-3]$/.test(wd)) {
      msg(wd + " shares a block with a drilling cycle - manual 5.4.21 (4) makes the order decide whether the hole is machined at all");
    } else if (/^M0?[01]$/.test(wd)) {
      msg(wd + " shares a block with a drilling cycle - manual 5.4.21 (3): the spindle and coolant stop after the positioning and automatic resetting is not available");
    } else if (/^M(120|200|201)$/.test(wd)) {
      msg(wd + " shares a block with a drilling cycle, which manual 5.4.21 (5) forbids");
    }
  }
}
function block(words) { // join the non-empty words onto one line
  var a = [];
  for (var i = 0; i < words.length; i++) {
    if (words[i] !== "" && words[i] !== null && words[i] !== undefined) a.push(words[i]);
  }
  if (a.length > 0) {
    cycleBlockGuard(a);
    var commentOnly = isCommentOnly(a);
    // A bare sequence-number block (a GOTO label) is not numbered again:
    // two N words in one block would leave the branch target unwritten.
    if (!commentOnly && a.length === 1 && /^N\d+$/.test(String(a[0]))) commentOnly = true;
    var sep = !commentOnly && !optBool("separateWordsWithSpace", true) ? "" : " ";
    var body = a.join(sep);
    var c = explain(a);
    var prefix = "";
    if (!commentOnly) {
      var mode = optStr("showSequenceNumbers", "off");
      if (mode === "every-block" || ((mode === "tool-change" || mode === "op-start") && seqNextForce)) {
        prefix = nextSeq() + sep;
        seqNextForce = false;
      }
    }
    var line = prefix + body;
    if (c && line.length + 1 + c.length <= explainBlockMax) line += " " + c;
    spendG43(a);
    emit(line);
  }
}
function msg(s) { // counted warning where the host offers message()
  if (typeof message === "function") message(s); else emit("(" + clean(s) + ")");
}

// --------------------------------------------------------- the framing
// Manual NC 10.5.1: the tape starts with `%`, the label letter and the
// file name, then a program-number block the control discards on input;
// `%` ends the tape (operation manual: a `%` inside a program truncates
// the stream, so the script writes exactly these two).
function progNo() {
  var n = 1;
  if (typeof program !== "undefined" && program && isFinite(program.number)) n = Math.round(program.number);
  else if (isFinite(programNumber)) n = Math.round(programNumber);
  return n;
}
function oWord() {
  var n = progNo();
  if (n < 1 || n > 9999) throw new Error("program number " + n + " is outside O0001-O9999, the control's program numbers");
  var s = String(n);
  while (s.length < 4) s = "0" + s;
  return "O" + s;
}
function progComment() {
  return clean(typeof program !== "undefined" ? program.comment : "");
}
function writeHeaderExtras() {
  if (optBool("writeMachine", false) && typeof machine !== "undefined" && machine && machine.name) {
    note("MACHINE " + clean(machine.name));
  }
  if (optBool("writeVersion", false)) note("POST " + clean(description));
  if (optBool("writeToolList", false) && typeof programTools !== "undefined" && programTools) {
    for (var i = 0; i < programTools.length; i++) {
      var t = programTools[i] || {};
      note("T" + pad2(t.number) + " - " + clean(t.kind) + " D" + fn(t.diameter) + " " + clean(t.name));
    }
  }
}

// ------------------------------------------------------------ comments
// A colon does not survive the control's character set: a stored program
// round-trips it as a capital O - `(A:B)` reads back `(AOB)` (machine check
// 2026-12-12). Everything else the comment form needs does survive: letters,
// digits, space, `- + . [ ] # * / =`. So a colon in a name is written as a
// dash rather than left to be silently mangled.
function clean(s) {
  return commentText(s === null || s === undefined ? "" : s).replace(/\s*:\s*/g, " - ");
}
function note(s) { block(["(" + s + ")"]); }
function onComment(s) { note(clean(s)); }
function opNotes() { // at the section's preamble: the setup once, the op each time
  if (setupName && setupName !== setupSaid) {
    setupSaid = setupName;
    note("SETUP " + clean(setupName));
  }
  if (opName) note("OPERATION " + opName + (opKind ? " - " + opKind : "") + " - " + wcsWord);
}
function toolNote() { // just before the tool change it describes
  var s = "T" + pad2(tNo);
  if (toolName) s += " " + toolName;
  if (toolKind) s += " - " + toolKind;
  if (toolDia > 0) s += " D" + fn(toolDia);
  if (toolCr > 0) s += " R" + fn(toolCr);
  note(s);
}
function coolantWho() { return coolantOp ? "operation " + coolantOp + ": " : ""; }

// ------------------------------------------------------------ the unit
// The document's unit is the program's (#902). The A00 has no unit word
// (manual 1.4), so the machine's parameter decides what a length means:
// a document in the other unit is refused by name before any block.
function unitGuard() {
  var want = inch ? "inch" : "metric";
  if (machineUnits !== want) {
    throw new Error("Brother TC-S2A: this program is in " + (inch ? "inches" : "millimetres") +
      " and the machine is set to " + (machineUnits === "inch" ? "inches" : "millimetres") +
      " - the A00 has no unit word (G20/G21), so the job is refused rather than converted; post it in the machine's unit or set 'Machine unit system'");
  }
}
function endUnitsNote() { // #2189: endUnits = "note"
  var want = (typeof postOptions !== "undefined" && postOptions) ? postOptions.EndUnits : undefined;
  if (want !== "inch" && want !== "mm") return;
  note("END UNIT NOT COMMANDED - SET THE A00 PARAMETER");
}

// -------------------------------------------------------- work offsets
function workOffsetName(n) { // offset n -> this control's word; "" when it has none
  var i = Math.round(Number(n));
  if (i >= 1 && i <= 6) return "G5" + (3 + i);
  if (i >= 7 && i <= 54) return "G54.1 P" + (i - 6);
  return "";
}
function offsetWord(value) { // PARAM WorkOffset is the 1-based offset number (#931)
  var i = Math.round(Number(value));
  if (!isFinite(i) || i < 1) return wcsWord; // a legacy stream's word is converted by the engine
  var word = workOffsetName(i);
  if (word === "") {
    msg("work offset " + i + " - this post expresses offsets 1-6 (G54-G59) and 7-54 (G54.1 P1-P48) only");
    return "G54";
  }
  return word;
}

// ------------------------------------------------------------- coolant
// The M-code is the machine's own entry of that family - the machine file
// is truth; an ask it states no code for is refused by name, naming the
// operation, never silently posted dry. The A00's own coolant M-codes are
// M08/M09 (flood) and the M400-M409 level outputs plus the M450/M455
// one-shots (chip shower, air blast) are the owner's own plumbing.
function coolantCode() {
  var cs = (typeof machine !== "undefined" && machine.coolants) || [];
  for (var i = 0; i < cs.length; i++) {
    var c = cs[i];
    var code = (typeof c === "string") ? "" : (c.mCode || "");
    var name = String((typeof c === "string") ? c : (c.name || "")).trim().toLowerCase().replace(/[\s_]+/g, "-");
    if (code && (name === "flood" || name === "flood-coolant" || name === "")) return code;
  }
  // No coolant stated by the machine: the control's own flood pump is
  // M08 (manual 12.x, M08 coolant pump ON / M09 OFF) - a word of the
  // control, not of the owner's relay wiring, so it needs no option.
  if (cs.length === 0) return "M8";
  msg(coolantWho() + "the machine states no flood coolant code - pick another coolant for the operation (Off cuts dry) or add a Flood entry to the machine");
  return "";
}
function coolantFor(ask) {
  if (ask === "off") return "";
  if (!ask || ask === "flood") return coolantCode();
  var want = ask === "mist" ? ["mist"] : (ask === "air" ? ["air", "air-blast"] : (ask === "through-tool" ? ["through-spindle", "through-tool"] : []));
  if (want.length === 0) { msg(coolantWho() + "unknown coolant ask " + ask); return ""; }
  var cs = (typeof machine !== "undefined" && machine.coolants) || [];
  for (var i = 0; i < cs.length; i++) {
    var c = cs[i];
    var code = (typeof c === "string") ? "" : (c.mCode || "");
    var name = String((typeof c === "string") ? c : (c.name || "")).trim().toLowerCase().replace(/[\s_]+/g, "-");
    if (code && want.indexOf(name) >= 0) return code;
  }
  msg(coolantWho() + "the machine states no " + ask + " coolant code - pick another coolant for the operation or add it to the machine");
  return "";
}

// ------------------------------------------------------- compensation
// G41/G42/G40 exist on the A00 (manual 4.1) and engage on a straight
// move; the D register is the tool number's, as the control's tool data
// page holds one diameter offset per tool.
function onRadiusCompensation(side) {
  var word = String(side === null || side === undefined ? "" : side).toUpperCase();
  var g = word.indexOf("LEFT") >= 0 || word === "G41" ? "G41" : (word.indexOf("RIGHT") >= 0 || word === "G42" ? "G42" : "G40");
  if (g !== "G40" && inCycle) { msg("cutter compensation inside a canned-cycle group"); return; }
  compG = g;
  // D carries a tool number like T and H do, so it has the same range: a D120 is
  // as meaningless as a T120 and applies no radius at all.
  if (g !== "G40" && !toolNoOk("cutter compensation")) { compG = ""; compD = ""; return; }
  compD = g === "G40" ? "" : "D" + pad2(tNo);
  if (g !== "G40" && !wearNoted && properties.CompensationType === "wear") {
    wearNoted = true;
    note("WEAR COMP - D" + pad2(tNo) + " HOLDS THE WEAR DELTA ONLY, NOT THE TOOL RADIUS");
  }
}
function compRefuse(what) {
  if (!compG) return false;
  msg("cutter compensation must engage or cancel on a straight G01 move, not " + what);
  return true;
}

// ---------------------------------------------------------- the plane
// XY is the plane; there is no plane word to write (G17/G18/G19 are not
// commands on this control). An arc in the XZ or YZ plane is refused by
// name: the control's own G102/G103 and G202/G203 are not verified here.
function planeRefuse(p) {
  var pl = p.CircularPlane;
  if (pl !== "XZ" && pl !== "YZ") return false;
  if (!planeRefused) {
    planeRefused = true;
    msg("an arc in the " + pl + " plane - this control has no G18/G19 plane selection and this post does not write G102/G103 or G202/G203; refusing rather than posting another plane's arc");
  }
  return true;
}

// ---------------------------------------------------------- no rotary
function rotaryRefuse() {
  var p = properties;
  if (!has(p.A) && !has(p.B) && !has(p.C)) return false;
  if (!rotaryRefused) {
    rotaryRefused = true;
    msg("a move that commands A/B/C - no 4th axis is fitted to this machine and none is planned; the whole move is refused, not just its rotary words");
  }
  return true;
}

// ----------------------------------------------------------- tapping
// Manual 5.4.4: "A thread pitch or number of threads should be specified.
// Set the data on a thread pitch following the address I, and the data on
// a number of threads following the address J", in the SELECTED UNIT
// SYSTEM - which no post can change (D-006/D-009). The stream states the
// tap's feed as pitch x rpm, so the lead is that feed per revolution. The
// owner's decision D-004: I in a metric unit system, J in an inch one.
function isInchMachine() { return machineUnits === "inch"; }
function tapLeadWord(feed) {
  var pitch = Number(feed) / sRpm; // mm per revolution, the stream speaks mm
  if (!(pitch > 0)) {
    msg("a tap whose feed and spindle speed state no positive pitch - the thread lead is the feed per revolution");
    return "";
  }
  // A lead outside this envelope is a feed/speed pairing mistake (an inch feed
  // on a metric machine is 25.4x out), and the control would cut it happily.
  if (pitch < 0.1 || pitch > 6) {
    msg("a tap whose feed per revolution is " + fn(pitch) + " mm - outside the 0.1 to 6 mm a thread lead can be; refused, not posted - check the operation's pitch and its spindle speed");
    return "";
  }
  if (isInchMachine()) return "J" + pt(trimNum(Number(25.4 / pitch).toFixed(6)));
  return "I" + pt(trimNum(Number(pitch).toFixed(6)));
}
// Manual 12.3.12: "Z-axis speed time constant while tapping is changed by the
// M241 to M250 M code command in the range of 10 to 100% of the maximum time
// constant" - the codes are percentages, in ten steps, and the manual prints one
// spindle-speed-to-code table per maximum tap rotation (a 6000 rpm machine and
// an 8000 rpm machine). tcStep is 600 or 800 rpm accordingly:
//   1-600 M241 ... 5401-6000 M250      or      1-800 M241 ... 7201-8000 M250
// A constant shorter than the optimum raises TOO SMALL TIME CONSTANT and the
// control then uses the maximum, so the step rounds UP: a code that is too high
// only lengthens the constant, a code that is too low alarms.
function tcStep() { return optStr("tapSpeedMax", "6000") === "8000" ? 800 : 600; }
function tapConstantWord() {
  if (optStr("tapTimeConstant", "auto") === "off") return "";
  var rpm = Math.round(sRpm);
  var step = Math.ceil(rpm / tcStep());
  if (step < 1) step = 1;
  if (step > 10) {
    msg("a tap at S" + rpm + " is above the " + (tcStep() * 10) + " rpm maximum tap rotation of the table in use - no M241-M250 row covers it; refused, not posted (set tapSpeedMax if this machine's tap maximum is the other table's)");
    return "";
  }
  return "M" + (240 + step);
}

// -------------------------------------------------------- the spindle
// Manual 5.5 gives three different word forms: `T__` is a TOOL number (what a
// post writes), `T1__` is a pot number and `T9__` a group number. A tool number
// is two digits, so a third digit would silently change the meaning of the word
// from "tool" to "pot". H is 0-99 for the same reason.
function toolNoOk(what) {
  if (tNo >= 1 && tNo <= 99) return true;
  msg(what + " tool number T" + tNo + " is outside 1-99: a two-digit T is a tool number, while T1xx is a pot and T9xx a group (manual 5.5), so a third digit changes what the word means");
  return false;
}
// The H register this section's G43 commands: a probe's stylus length may
// live in its own register (the machine's own probe programs keep it in H99).
function offsetRegister() {
  var o = optInt("probeLengthOffset", 0);
  return pad2(probeStopFor && o > 0 ? o : tNo);
}
function spindleStopped(what) { // true: refused, nothing is posted
  if (spindleOn || probeSection) return false;
  if (!spindleRefused) {
    spindleRefused = true;
    msg(what + " with the spindle stopped - no spindle start (S.. M3) precedes it; state the operation's spindle speed");
  }
  return true;
}

// ------------------------------------------------ the G100 tool change
// Manual 5.5: G100 is the non-stop ATC cycle. It moves Z to the magazine's
// ATC origin for the arm, cancels the tool offset (Note 2), and puts the
// tool at the commanded Z afterwards, with the spindle command executed
// simultaneously at step (4) - so the change, the Z reposition, the
// length offset and the spindle start share this one block (D-005). X/Y are
// IN it when the section's opening move states them: the table is then
// positioned during the change, at maximum Z - the fast and the safe place for
// it - and the first traverse finds it already there. A section whose first
// record states no X/Y (a cycle, a probe) hands over nothing rather than the
// previous section's last position. Z is the section's clearance (its
// ClearancePlane, else its RetractPlane, never below the first move's own Z);
// without one the change is refused rather than guessed.
function traverseZ(z) {
  var c = has(clearZ) ? clearZ : (has(hopZ) ? hopZ : null);
  if (c === null) return null;
  return has(z) ? Math.max(c, Number(z)) : c;
}
function toolChange() {
  // Both refusals throw rather than warn. A warning leaves the run going with no
  // G43 applied - the section then cuts with the length offset never set, which is
  // a Z plunge to depth on the real machine, not a cosmetic defect.
  if (!toolNoOk("a tool change")) {
    throw new Error("refused: a tool change with a tool number the A00 cannot read - nothing was posted past the tool change, because continuing would cut with no length offset applied");
  }
  var c = traverseZ(null);
  if (c === null) {
    throw new Error("refused: tool change with no clearance height stated (no ClearancePlane and no RetractPlane) - the post will not write a G100 with an unknown Z target, and continuing would move Z to wherever the last section left it");
  }
  var words = ["G100", "T" + pad2(tNo)];
  // X and Y go in this block when the section's opening move states them: the
  // table is positioned during the change, at maximum Z, which is the fast and
  // safe place for it.
  if (pendingXY && has(pendingXY.x) && has(pendingXY.y)) {
    words.push(wo("X", pendingXY.x, orgX));
    words.push(wo("Y", pendingXY.y, orgY));
  }
  words.push(wo("Z", c, orgZ));
  words.push("G43");
  words.push("H" + offsetRegister());
  if (spindleWait && sRpm > 0) {
    // Manual 5.5: "Operation, if specified by spindle command, occurs
    // simultaneously" at (4), after the arm has changed the tool - so the
    // spindle start belongs in this block, as the machine's own programs
    // write it, and no second S/M3 block follows.
    words.push("S" + ni(sRpm));
    words.push(spinRev ? "M4" : "M3");
    spindleOn = true;
    spindleWait = false;
  }
  block(words);
  g43Z = c;
  lastSeatZ = c; // the height the G100 block went to (g43Z_last())
  g100Seat = (pendingXY && has(pendingXY.x) && has(pendingXY.y))
    ? { x: Number(pendingXY.x), y: Number(pendingXY.y), z: c }
    : null;
  xyUnknown = true; // the first traverse states its height again
  pendingXY = null; // spent: the next section states its own first X/Y
  toolWait = false;
}
// Any later block that moves leaves the G100/G43 height: the first
// traverse states its own again. One rule for every writer.
var MOVE_CODES = { G00: 1, G01: 1, G02: 1, G03: 1, G28: 1, G30: 1, G31: 1, G53: 1, G91: 1,
  G131: 1, G132: 1, // the A00's two measuring feeds move the tool like any other
  G73: 1, G77: 1, G78: 1, G80: 1, G81: 1, G82: 1, G83: 1, G85: 1, G86: 1, G87: 1, G89: 1, G100: 1 };
function spendG43(words) {
  if (g43Z === null) return;
  for (var i = 0; i < words.length; i++) {
    var wd = String(words[i]);
    if (MOVE_CODES[wd] || /^Z/.test(wd)) { g43Z = null; return; }
  }
}
// The first X/Y traverse of a section is made at a STATED height: a Z-only
// rapid to the section's clearance (its ClearancePlane, else its
// RetractPlane, never below the move's own Z), then X/Y alone at it, then
// the move as the stream states it. A stream that states neither plane has
// no verified height to traverse at: refused by name.
function g43Z_last() { return has(lastSeatZ) ? lastSeatZ : 0; }
function xyFirst(x, y, z, descend) {
  var stated = g43Z; // good for the first motion only
  g43Z = null;
  if (!xyUnknown || !has(x) || !has(y)) return true;
  // The G100 block already carried this X/Y at the clearance height, so the table
  // is there: only a descent below the clearance still needs a block.
  if (g100Seat && Math.abs(Number(x) - g100Seat.x) < 1e-9 && Math.abs(Number(y) - g100Seat.y) < 1e-9) {
    g100Seat = null;
    xyUnknown = false;
    if (descend && has(z) && Number(z) < g43Z_last() - 1e-9) block(["G00", wo("Z", z, orgZ)]);
    return true;
  }
  var tz = traverseZ(z);
  if (tz === null) {
    if (!traverseRefused) {
      traverseRefused = true;
      msg(coolantWho() + "first X/Y traverse with no clearance height stated (no ClearancePlane or RetractPlane) - the post will not rapid X/Y at an unknown height");
    }
    return false;
  }
  if (stated === null || Math.abs(tz - stated) > 1e-9) block(["G00", wo("Z", tz, orgZ)]);
  if (descend || !has(z) || Math.abs(Number(z) - tz) > 1e-9) block(["G00", wo("X", x, orgX), wo("Y", y, orgY)]);
  if (descend && has(z) && Number(z) < tz - 1e-9) block(["G00", wo("Z", z, orgZ)]);
  xyUnknown = false;
  return true;
}

// ------------------------------------------------------- the retract
// The owner's footer (2026-12-12): ONE `G100` block does the whole retract.
// G100 is the non-stop ATC cycle - it stops the spindle, takes Z to the top and
// then positions to the X/Y in the same block. So there is no G91, no G28, no
// bare G49 and nothing after it but M30. `parkX`/`parkY` are MACHINE coordinates
// (owner's value for this machine: X-240) and the block names G53 so they cannot
// be read in whatever work offset happens to be modal.
function retractHome(xyToo) {
  var park = optInt("parkX", -240);
  if (park !== 0) {
    // G53: the park position is a machine coordinate, so the block names the
    // machine frame explicitly rather than relying on the work offset that happens
    // to be modal (owner, 2026-12-12).
    var words = ["G53", "G100", "X" + fu(park)];
    var parkY = optInt("parkY", 0);
    if (parkY !== 0) words.push("Y" + fu(parkY));
    block(words);
  } else if (xyToo) {
    if (m5Pending) { block(["M5"]); m5Pending = false; }
    // No park position configured: retract Z to a safe height and stay put.
    var z = (typeof machine !== "undefined" && machine) ? machine.safeRetractZ : null;
    // safeRetractZ is a MACHINE coordinate (#495): written without G53 it would be
    // read in the work frame and drive the tool to wherever the offset puts it.
    if (has(z)) block(["G53", "G00", "Z" + fu(z)]);
    else msg("no parkX and no machine.safeRetractZ - the program ends wherever Z is, which the owner must not get");
  }
  xyUnknown = true;
  g43Z = null;
}

// ----------------------------------------------------------- the probe
// A probing move on the A00 is the measurement feed, not a Fanuc G31:
//   G131 = skip, and it alarms when the stylus never trips;
//   G132 = the same feed without that alarm - the protected positioning
//          move (approach, travel between touches, rise).
// The trip coordinate lands in #5061-#5063 (workpiece coordinates, tool
// offset included). The contact assertion is the control's own:
//   M320 = the stylus must be touching here;
//   M321 = it must NOT be touching here;
// an assertion the machine does not satisfy stops the program, so an
// obstacle where the model has none stops it instead of driving the
// stylus into the fixture. This is the idiom every program the machine
// already runs uses (probe-bore.NC, probe-corner.NC, probe-z.NC), and it
// needs no IF/GOTO round trip: the A00's macro has `IF [c] GOTO n` only,
// with no THEN form.
var probeBase = 100;    // a measured trip k: #(100+3k) X, +1 Y, +2 Z
var devBase = 190;      // a result's per-axis deviation
// The tolerance check's GOTO labels. They are sequence numbers, so they share
// the control's N space with the showSequenceNumbers option: a program
// numbered every-block past N9000 would collide, which the option's text warns
// about.
var probeLabelNext = 9000;
// The owner's rule (2026-12-12): the *first* XY positioning belongs in the G100
// block. G100 already moves the table while the ATC works and it does so at the
// top of Z, so a separate G00 afterwards is both slower and a move at an unknown
// height. pendingXY is set by the move hook that opens a section and consumed by
// toolChange(); g100Seat remembers what the G100 already reached so the following
// block is not written twice.
var closingProgram = false;
var m5Pending = false;
var pendingXY = null;
var lastSeatZ = null;
var g100Seat = null;
function probeSensorWords(on) {
  if (!optBool("probeAssertions", true)) return "";
  return on ? "M320" : "M321";
}
// The owner's arming words (probeEnable): each must be a plain M-code, so a
// typo cannot put an arbitrary word on the tape.
function probeEnableWords() {
  var t = String(optStr("probeEnable", "") || "").trim();
  if (t === "") return [];
  var parts = t.split(/\s+/), out = [];
  for (var i = 0; i < parts.length; i++) {
    if (!/^M\d+$/.test(parts[i])) {
      msg("probeEnable word '" + parts[i] + "' is not an M-code - refusing the probing section rather than posting it");
      return null;
    }
    out.push(parts[i]);
  }
  return out;
}
// The assertion words. The A00 documents M320/M321 as the measurement
// device's sensor on/off, and the machine's own programs use them as the
// contact assertions above; a machine without the measurement device
// fitted states its own words (or none) through the declaredOptions.
function probeAssert(contact) {
  var wd = probeSensorWords(contact);
  if (wd !== "") block([wd]);
}
function probeLabel() {
  var n = probeLabelNext++;
  if (n > 9940) {
    msg("more probe tolerance labels than this post writes (N9000-N9940) - refused, not posted");
    return "";
  }
  return "N" + n;
}
function onProbe() {
  // PROBE <um>: the measurement ask. It carries the budget only; the
  // touches and the commit follow as TOUCH / RETREAT / GUARD / FOUND.
  if (has(properties.X) && has(properties.Y)) pendingXY = { x: properties.X, y: properties.Y };
  startPreamble();
}
function onProbeMove() {
  startPreamble();
  probeSeat();
  if (compRefuse("a probing move")) return;
  if (!xyFirst(properties.StartX, properties.StartY, properties.StartZ, true)) return;
  var p = properties;
  block(["G131", wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), fw(p.Feed)]);
  probeAssert(true); // it touched - the control stops the program when it did not
  if (has(p.Measure) && p.Measure >= 0) {
    if (probeBase + 3 * p.Measure + 2 >= devBase) {
      msg("more than 30 measured trips in one operation - the trips would run into the deviations' variables; refused, not posted");
      return;
    }
    var b = probeBase + 3 * p.Measure;
    block(["#" + b + "=#5061"]);
    block(["#" + (b + 1) + "=#5062"]);
    block(["#" + (b + 2) + "=#5063"]);
  }
}
function onProbeRetreat() {
  startPreamble();
  probeSeat();
  var p = properties;
  // Incremental, so a part nearer than the model is never driven into.
  block(["G91", "G01", w("X", p.DeltaX), w("Y", p.DeltaY), w("Z", p.DeltaZ), fw(p.Feed)]);
  block(["G90"]);
  probeAssert(false); // clear of the surface: the control stops if it is not
}
// A protected positioning move: G132 feeds to its target without the
// no-contact alarm, so the assertion is written after it - a touch on the
// way stops the program rather than the stylus being driven on.
function onProbeGuard() {
  startPreamble();
  probeSeat();
  if (compRefuse("a protected probe move")) return;
  if (!xyFirst(properties.StartX, properties.StartY, properties.StartZ, true)) return;
  var p = properties;
  block(["G132", wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), fw(p.Feed)]);
  probeAssert(false);
}
// The result reaches the work coordinate system and nothing else: the A00
// has no DPRNT/POPEN, so a program cannot print a report (D-008). Each
// axis's deviation (mean of its trips, less the expected value) is kept in
// #190.., checked against the tolerance, and added to the offset the
// machine already holds (#5221 + 20 x slot + axis) in the G10 L2 write.
// The tolerance check is the control's own `IF [c] GOTO n` form - there is
// no IF/THEN on this control - so it spends a sequence-number label out of
// the N9000 range.
function onProbeResult() {
  var p = properties;
  var org = [orgX, orgY, orgZ];
  var axes = p.Axes || [];
  if (optBool("probeToleranceCheck", true) && !(has(p.Tolerance) && p.Tolerance > 0)) {
    msg("a probe result with no stated tolerance - the check would alarm on any deviation; refused, not posted");
    return;
  }
  for (var i = 0; i < axes.length; i++) {
    var a = axes[i];
    var ai = a.Axis === "X" ? 0 : (a.Axis === "Y" ? 1 : 2);
    var sum = [];
    for (var k = 0; k < a.Measures.length; k++) sum.push("#" + (probeBase + 3 * a.Measures[k] + ai));
    var mean = a.Measures.length > 1 ? "[[" + sum.join("+") + "]/" + a.Measures.length + "]" : sum[0];
    block(["#" + (devBase + i) + "=" + minusU(mean, a.Expected - org[ai])]);
    if (optBool("probeToleranceCheck", true)) {
      // In tolerance: skip the alarm block (the control's own IF/GOTO form).
      var label = probeLabel();
      if (label === "") return;
      block(["IF[ABS[#" + (devBase + i) + "]LE " + fn(p.Tolerance) + "]GOTO " + label.substring(1)]);
      // Manual 7-7: the text is 20 characters at most. A space is carried and
      // displayed (machine check 2026-12-12: `#3000=1(TEST 2)` alarmed 9001 as
      // `TEST 2`), so the message reads as words; "X OUT OF TOLERANCE" is 19.
      block(["#3000=1(" + a.Axis + " OUT OF TOLERANCE)"]);
      block([label]);
    }
  }
  if (has(p.SetWorkOffset) && p.SetWorkOffset >= 0) {
    var slot = Number(p.SetWorkOffset) + 1; // the FOUND record is 0-based
    if (slot > 6) {
      msg("a probe result into work offset " + slot + " (G54.1 P" + (slot - 6) + ") - the A00 writes an extension system only with G10 L98/L99, whose Q word is the measurement option's stored result; this post commits G54-G59 with G10 L2");
    } else {
      // The base is the offset the program runs in - the frame the
      // stream's expected values are stated in - so the target slot is set
      // to that frame moved by the measured error. When the two differ the
      // program says so, because the write replaces the target's value.
      var act = 5221 + 20 * (wcsIndex - 1);
      if (slot !== wcsIndex) {
        note("PROBE SETS " + workOffsetName(slot) + " FROM " + workOffsetName(wcsIndex) + " + ERROR");
      }
      var words = ["G10", "L2", "P" + slot];
      for (var j = 0; j < axes.length; j++) {
        var aj = axes[j].Axis === "X" ? 0 : (axes[j].Axis === "Y" ? 1 : 2);
        words.push(axes[j].Axis + "[#" + (act + aj) + "+#" + (devBase + j) + "]");
      }
      block(words);
    }
  } else {
    // #3006 stops the program (alarm 9300) and shows the message: the
    // operator reads the deviation and resets. Measurement only.
    block(["#3006=(CHECKRESULT)"]);
  }
  if (!optBool("probeToleranceCheck", true)) note("TOLERANCE NOT CHECKED - TAPE RUN HAS NO MACRO BRANCH");
}

// ------------------------------------------------------- the preamble
function startPreamble() {
  if (sectionOpen) return;
  sectionOpen = true;
  if (optStr("showSequenceNumbers", "off") === "op-start") seqNextForce = true;
  var probeStop = spindleWait && !(sRpm > 0); // a touch probe states 0 rpm
  probeSection = probeStop && kindProbe;
  probeStopFor = probeStop;
  opNotes();
  // The safety block: G90 absolute, G94 feed per minute, G64 continuous
  // path (an earlier program or MDI may have left G61), G40 comp cancel,
  // G80 cycle cancel, the work offset. No unit word and no plane word -
  // the A00 has neither - and NO bare G49: manual 4.2 Note 3, a G49 block
  // with no Z word "is regarded that the Z-axis command is given to the
  // current position and Z axis moves by the offset amount", so a cancel
  // between two sections would shift the tool by its own length at
  // wherever the last section left it. The offset is cancelled where the
  // control cancels it by itself: G100/M06 at a tool change, and the
  // reference return at the program end (Note 4).
  block(["G90", "G94", "G64", wcsWord, "G40", "G80"]);
  if (m5Pending) { block(["M5"]); m5Pending = false; }
  if (toolWait) {
    if (secStarted > 0 && optBool("optionalStop", false)) block(["M1"]);
    toolNote();
    if (optStr("showSequenceNumbers", "off") === "tool-change") seqNextForce = true;
    // A probe section states its spindle stopped before the change's
    // moves; the G100 block rapids Z and X/Y.
    // A spindle still turning from an earlier section is stopped before
    // the change: the G100 block moves Z and X/Y.
    if (probeStop) { block(["M5"]); spindleOn = false; }
    toolChange();
  }
  secStarted += 1;
  if (spindleWait && sRpm > 0) {
    // The same tool continues: the section states its own spindle start.
    block(["S" + ni(sRpm), spinRev ? "M4" : "M3"]);
    spindleOn = true;
  }
  spindleWait = false;
  // The section's own stop, after the change and before its first move
  // (the stop the house law asks for; a repeat M05 is harmless).
  if (probeStop) { block(["M5"]); spindleOn = false; }
  // A touch probe section starts no coolant, whatever its ask.
  coolant = probeStop ? "" : coolantFor(coolantAsk);
  if (coolant) block([coolant]);
  if (probeStopFor) {
    // A section that states 0 rpm is the probing one: arm the measurement and
    // orient the spindle BEFORE the first touch. No M320 here: that is the
    // "the stylus is touching" assertion, and it belongs after a G131, never
    // while the tool is still clear.
    var arm = probeEnableWords();
    if (arm !== null) for (var ai = 0; ai < arm.length; ai++) block([arm[ai]]);
    if (optBool("probeOrientation", true)) block(["M19", "R0."]);
  }
}
function endPreamble() {
  if (!sectionOpen) return;
  sectionOpen = false;
  if (inCycle) block(["G80"]);
  inCycle = false;
  cycleSig = "";
  if (compOn || compG) {
    msg("cutter compensation still engaged at section end - no cancel block");
    compG = ""; compD = ""; compOn = false;
  }
  wearNoted = false;
  if (probeSection) {
    var off = probeSensorWords(false);
    if (off) block([off]);
  }
  if (coolant) block(["M9"]); // off at the clearance: the tool is already up, the mess stays down
  coolant = "";
  coolantAsk = "flood";
  // The stop is deferred, not dropped: a section end does not know whether it is
  // the last one, and the closing G100 stops the spindle itself (owner's footer).
  // So remember it and let the next preamble, or the retract, write the M5.
  if (spindleOn) m5Pending = true;
  spindleOn = false;
  probeSection = false;
  probeStopFor = false;
  kindProbe = false;
  afterOp();
}
function afterOp() {
  var ask = afterAsk;
  var next = setupNext;
  afterAsk = "";
  setupNext = "";
  if (!ask) return;
  if (next && (ask === "optional-stop" || ask === "stop")) {
    retractHome(false);
    note("SETUP CHANGE - NEXT " + next);
  }
  if (ask === "optional-stop") { block(["M1"]); return; }
  if (ask === "stop") { block(["M0"]); return; }
  if (ask === "home") {
    retractHome(true);
    homedAt = linesWritten();
    return;
  }
  msg(coolantWho() + "unknown after-operation ask " + ask);
}

// ------------------------------------------------------- the hooks
function onOpen() {
  inch = typeof postOptions !== "undefined" && postOptions && postOptions.Units === "inch";
  machineUnits = optStr("machineUnits", "metric");
  cycleRet = optStr("cycleReturn", "initial") === "R" ? "R" : "initial";
  unitGuard();
  emit("%S " + oWord()); // tape start, label letter, program file name
  rawBlock([oWord() + (progComment() ? " (" + progComment() + ")" : "")]);
  writeHeaderExtras();
}
function onParameter(name, value) {
  if (name === "RetractPlane") hopZ = Number(value);
  else if (name === "ClearancePlane") clearZ = Number(value);
  else if (name === "SetupName") setupName = clean(value);
  else if (name === "OperationName") { opName = clean(value); coolantOp = clean(value); }
  else if (name === "OperationKind") opKind = clean(value);
  else if (name === "ToolKind") kindProbe = /probe|stylus|touch/i.test(String(value || ""));
  else if (name === "ToolDiameter") toolDia = Number(value);
  else if (name === "ToolCornerRadius") toolCr = Number(value);
  else if (name === "ToolName" || name === "ToolDescription") toolName = clean(value);
  else if (name === "MillSpindle") spinRev = String(value) === "reverse";
  else if (name === "SpindleDirection") spinRev = String(value) === "reverse";
  else if (name === "Coolant") coolantAsk = String(value === null || value === undefined ? "flood" : value);
  else if (name === "AfterOperation") afterAsk = String(value === null || value === undefined ? "" : value);
  else if (name === "SetupChange") setupNext = clean(value);
  else if (name === "WorkOffset") {
    wcsIndex = Math.round(Number(value));
    wcsWord = offsetWord(value);
  } else if (name === "OriginX") orgX = Number(value);
  else if (name === "OriginY") orgY = Number(value);
  else if (name === "OriginZ") orgZ = Number(value);
}
function onSpindleSpeed() {
  sRpm = Number(properties.SpindleSpeed) || 0;
  spindleWait = true;
  speedStated = true;
  if (typeof machine !== "undefined" && machine && Number(machine.spindleMax) > 0 && sRpm > Number(machine.spindleMax)) {
    msg("spindle rpm over machine maximum");
  }
}
function onToolChange(number, name) {
  tNo = Math.round(Number(number) || 0);
  if (name) toolName = clean(name);
  toolWait = true;
  spindleOn = false;
}
function onSection() {
  pendingXY = null; // nothing carries over from the last section's last move
  // Deliberately no startPreamble() here: the preamble opens at the first move,
  // because the G100 tool-change block carries that move's X/Y (owner's rule) and
  // the coordinates are only known in the move hook.
  seatKnown = false;
}
function onSectionEnd() {
  endPreamble();
  hopZ = null;
  clearZ = null;
  // The next section states its own spindle, direction and planes: a
  // section that states no speed is a stopped spindle, never the last
  // section's speed again (a stale S is a wrong thread lead on a tap).
  sRpm = 0;
  speedStated = false;
  spindleWait = false;
  spinRev = false;
}

// ----------------------------------------------------------- the cycles
function onHole(p) {
  return Math.abs(p.X - cycX) < 1e-6 && Math.abs(p.Y - cycY) < 1e-6 && p.Z <= cycR + 1e-6;
}
function chainRapid() { // true: the open group's own retract, swallowed
  // #994 hop law: the chain a cycle replaces is only what stays on its hole (its
  // X/Y, at or below R). The first rapid that leaves the hole - the hop, the
  // traverse, the exit - ends the group and posts as the stream says, so the
  // program never moves between holes lower than the verified path.
  seatKnown = true;
  if (!inCycle) return false;
  if (onHole(properties)) return true;
  block(["G80"]);
  inCycle = false;
  return false;
}
function chainCut() { // true: the cut is the cycle's (or refused)
  seatKnown = true;
  if (!inCycle) return false;
  if (!onHole(properties)) msg("a cutting move leaves its hole inside a canned-cycle group");
  return true;
}
function probeSeat() { // a probing move ends an open cycle group
  seatKnown = true;
  if (!inCycle) return;
  block(["G80"]);
  inCycle = false;
}
// Manual 5.2: the cycle's own motion 1 positions to the hole at rapid and motion 2
// descends to the R point, so a cycle needs no approach of its own. What the post
// must still do is the traverse the stream would have made: the tool may only cross
// to another hole at the height the toolpath was verified at - the section's
// RetractPlane, never the R plane it drills from (#994).
//   Under G98 that height is also what the control memorises as the initial point
// (5.3.3 Note 3), so the tool must stand exactly ON it when the cycle block is
// read; otherwise every hole returns to R and the option would lie about it.
function seatZ(p) {
  return has(hopZ) ? Math.max(hopZ, p.R) : p.R;
}
function cycleSeat(p) {
  if (!seatKnown) return;
  var away = !(has(p.StartX) && has(p.StartY))
    || Math.abs(p.StartX - p.X) >= 1e-6 || Math.abs(p.StartY - p.Y) >= 1e-6;
  if (away && !has(hopZ)) {
    msg("a canned cycle is read away from its hole with no rapid to it, and the section states no RetractPlane to traverse at - the traverse would run at the R plane, inside the work");
    return;
  }
  var top = seatZ(p);
  var at = has(p.StartZ) ? p.StartZ : -Infinity;
  if (away) {
    if (at < top - 1e-6 || (cycleRet === "initial" && at > top + 1e-6)) block(["G00", wo("Z", top, orgZ)]);
    block(["G00", wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
    return;
  }
  if (at < top - 1e-6 || (cycleRet === "initial" && Math.abs(at - top) >= 1e-6)) {
    block(["G00", wo("Z", top, orgZ)]);
  }
}
// The A00's cycle set (manual 5.4): G73 high-speed peck (Q, P), G76 fine
// bore (Q, P), G81/G82 drill (P), G83 peck (Q, P), G85/G89 bore, G86 bore
// (P), G87 back bore (Q, P), G77 synchro tap (I/J, Q, S) - and G84, which
// this post never writes (D-004).
function onCycle() {
  // A cycle record may be the section's first motion: it states the hole, so the
  // G100 block can carry that X/Y instead of inheriting nothing.
  if (has(properties.X) && has(properties.Y)) pendingXY = { x: properties.X, y: properties.Y };
  startPreamble();
  var p = properties;
  var ms = has(p.P) ? Math.round(p.P * 1000) : 0; // P is seconds in the stream
  var g = "";
  if (p.CycleType === "SPOT" || p.CycleType === "DRILL") g = ms > 0 ? "G82" : "G81";
  else if (p.CycleType === "PECK") g = "G73";
  else if (p.CycleType === "DEEP") g = "G83";
  else if (p.CycleType === "TAP") g = "G77";
  else if (p.CycleType === "BORE") g = "G86";
  else if (p.CycleType === "BACKBORE") g = "G87";
  else if (p.CycleType === "REAM") g = "G85";
  else if (p.CycleType === "FINEBORE") {
    msg("canned cycle FINEBORE - G76 shifts the tool by a Q whose direction is a machine parameter and needs the spindle orientation this post does not write; refused, not posted as another cycle");
    return;
  } else {
    msg("canned cycle " + p.CycleType + " is not known to this post - refused, not posted as another cycle");
    return;
  }
  if (!(has(p.FeedRate) && p.FeedRate > 0)) {
    msg("canned cycle " + g + " has no feed rate - refused: without it the control drills at whatever feed was last modal");
    return;
  }
  var lead = "";
  if (p.CycleType === "TAP") {
    if (typeof machine !== "undefined" && machine && machine.rigidTapping === false) {
      msg("a synchro tap on a machine whose definition says the spindle cannot rigid-tap - refused, not posted as a cycle the machine does not have");
      return;
    }
    if (p.TappingMode === "floating") {
      msg("a floating tap holder - this post writes the A00's synchro tapping cycle (G77) only; the owner's machine rigid-taps");
      return;
    }
    var rpm = Math.round(sRpm);
    if (!(rpm > 0)) {
      msg("a tap needs the section's spindle speed - the thread lead is the feed per revolution");
      return;
    }
    // The maximum is the table's, not a constant: tapSpeedMax picks 6000 or 8000
    // and therefore 600 or 800 rpm per step (manual 12.3.12, D-018).
    var tapMax = tcStep() * 10;
    if (rpm > tapMax) {
      msg("tap speed S" + rpm + " is above the " + tapMax + " rpm maximum tap rotation of the table in use - its M241-M250 rows stop there (set tapSpeedMax if this machine is the other table's)");
      return;
    }
    if (has(p.Q) && p.Q > 0) {
      msg("a tap with Q (peck tapping) - the IR's tap operation states no cutting amount; refused, not posted");
      return;
    }
    if (has(p.P) && p.P > 0) {
      msg("a tap with a P dwell - G77 has no dwell word; refused, not dropped");
      return;
    }
    lead = tapLeadWord(p.FeedRate);
    if (lead === "") return;
  }
  if (spindleStopped("canned cycle " + g)) return;
  if (!xyFirst(p.X, p.Y, p.R, false)) return;
  var keepQ = (p.CycleType === "PECK" || p.CycleType === "DEEP" || p.CycleType === "BACKBORE") && has(p.Q) && p.Q > 0;
  // The engine voices a cycle's dwell through onDwell right after onCycle;
  // the cycle's own P word already carries it, so that call must not write a
  // second one (the machine would dwell twice).
  cycleDwell = has(p.P) && p.P > 0;
  var sig = g + "|" + (keepQ ? p.Q : "") + "|" + ms + "|" + lead;
  // A modal repeat is only lawful where the group's own return level is the height
  // the toolpath traverses at, and only a stated RetractPlane gives the tool a level
  // above R to traverse at (#994, #1028: a group read without one is refused by
  // name, because the traverse would run at the R plane). Under G98 the seat puts
  // the tool on that level, so the control's own motion 6 returns there and the
  // group carries the whole pattern. Under G99 the return is R, so a repeat would
  // cross to the next hole at drilling depth: each hole gets its own block and the
  // traverse is seated instead.
  var same = inCycle && sig === cycleSig && cycleRet === "initial" && has(hopZ);
  // A repeat block may state X, Y, Z or R and machines the hole it names, so a
  // pattern's holes share one cycle even where their depth or R plane differs -
  // only the cycle itself (its G, Q, P, lead) has to match (manual 5.3.4). What it
  // cannot do is machine a hole at the exact position and depth the group already
  // stands on: 5.3.6's G90 K repeats in place, so the group is closed and a fresh
  // one drilled instead.
  if (same && Math.abs(p.X - cycX) < 1e-6 && Math.abs(p.Y - cycY) < 1e-6
      && Math.abs(p.Z - cycZ) < 1e-6 && Math.abs(p.R - cycR) < 1e-6) same = false;
  if (same) {
    // Motion 1 and motion 6 do the traverse and the descent between the holes
    // (manual 5.2) at the initial point the seat established; only the words that
    // change are re-stated.
    var rep = [wo("X", p.X, orgX), wo("Y", p.Y, orgY)];
    if (Math.abs(p.Z - cycZ) > 1e-9) rep.push(wo("Z", p.Z, orgZ));
    if (Math.abs(p.R - cycR) > 1e-9) rep.push(wo("R", p.R, orgZ));
    if (Math.abs(p.FeedRate - cycF) > 1e-6) rep.push(fw(p.FeedRate)); // the group would keep the old feed
    block(rep);
  } else {
    if (inCycle) block(["G80"]);
    cycleSeat(p);
    if (p.CycleType === "TAP") {
      var tc = tapConstantWord();
      if (tc) block([tc]);
    }
    // G99 returns each hole to the R plane, G98 to the initial point the tool
    // stood on when the cycle took effect (manual 5.3.3, which also notes that
    // G98 is what the control is left in at power-on - so it is always stated).
    var words = [cycleRet === "initial" ? "G98" : "G99",
      g, wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), wo("R", p.R, orgZ)];
    if (keepQ) words.push(w("Q", p.Q));
    // Manual 5.3.2: a canned cycle's P is the dwelling time "in the same
    // unit as specified by G04" - seconds (3.5), not the millisecond P a
    // Fanuc takes. ms is only the signature's; the word is the stream's
    // own seconds at three decimals.
    if (has(p.P) && p.P > 0) words.push("P" + pt(trimNum(Number(p.P).toFixed(3))));
    if (p.CycleType === "TAP") {
      words.push(lead);
      words.push("S" + ni(sRpm));
    } else {
      words.push(fw(p.FeedRate));
    }
    block(words);
    cycleSig = sig;
  }
  cycX = p.X;
  cycY = p.Y;
  cycZ = p.Z;
  cycR = p.R;
  cycF = has(p.FeedRate) ? p.FeedRate : 0;
  seatKnown = true;
  inCycle = true;
}

// ----------------------------------------------------------- the motions
function onRapid() {
  pendingXY = { x: properties.X, y: properties.Y };
  seatKnown = true; // the stream states where the tool is, even for a block that moves nothing
  startPreamble();
  // The G100 block already put the table here, at the clearance height, so a
  // G00 to the same point is a block that moves nothing.
  // Where that is the same point, the block moves nothing and is not written.
  // Where X/Y agree but Z descends, the table is already there too: the seat is
  // left for xyFirst, which knows the height a first traverse may happen at.
  if (g100Seat && has(properties.X) && has(properties.Y)
      && Math.abs(Number(properties.X) - g100Seat.x) < 1e-9
      && Math.abs(Number(properties.Y) - g100Seat.y) < 1e-9
      && (!has(properties.Z) || Math.abs(Number(properties.Z) - g100Seat.z) < 1e-9)) {
    g100Seat = null;
    // The table is where the G100 block put it, at the height that block stated:
    // nothing about it is unknown, so no later traverse re-states it.
    xyUnknown = false;
    return;
  }
  if (!(g100Seat && has(properties.X) && has(properties.Y)
      && Math.abs(Number(properties.X) - g100Seat.x) < 1e-9
      && Math.abs(Number(properties.Y) - g100Seat.y) < 1e-9)) g100Seat = null;
  if (compRefuse("a rapid")) return;
  if (rotaryRefuse()) return;
  if (chainRapid()) return;
  var from = { x: properties.StartX, y: properties.StartY, z: properties.StartZ };
  // Where the G100 block already put the table on this X/Y, the rapid's own X/Y
  // words are the position it is standing on.
  if (g100Seat && has(properties.X) && has(properties.Y)
      && Math.abs(Number(properties.X) - g100Seat.x) < 1e-9
      && Math.abs(Number(properties.Y) - g100Seat.y) < 1e-9) {
    from.x = Number(properties.X);
    from.y = Number(properties.Y);
  }
  if (!xyFirst(properties.X, properties.Y, properties.Z, false)) return;
  rapidBlock(properties.X, properties.Y, properties.Z, from);
  if (compG) { compG = ""; compD = ""; } // a rapid carries no comp word; the next feed states it
}
// One G00 from `from` to (x, y, z). A rapid that changes Z and X/Y together is a
// diagonal: it crosses the work at an unknown height on the way. Z first, then the
// table (owner, 2026-12-12).
//   `from` is the position the tool stands on, as the stream states it (its Start
//   coordinates) or as the post knows it for a replayed chain; a word that states
//   the value it already has is left out. Where `from` is unknown (a null axis),
//   every word is written - the safe end, never the quiet one.
function rapidBlock(x, y, z, from) {
  var fx = from ? from.x : null, fy = from ? from.y : null, fz = from ? from.z : null;
  var movesZ = has(z) && !(has(fz) && Math.abs(z - fz) < 1e-9);
  var mx = has(x) && !(has(fx) && Math.abs(x - fx) < 1e-9);
  var my = has(y) && !(has(fy) && Math.abs(y - fy) < 1e-9);
  if (movesZ && (mx || my)) {
    block(["G00", wo("Z", z, orgZ)]);
    var xy = ["G00"];
    if (mx) xy.push(wo("X", x, orgX));
    if (my) xy.push(wo("Y", y, orgY));
    if (xy.length > 1) block(xy);
  } else {
    var one = ["G00"];
    if (mx) one.push(wo("X", x, orgX));
    if (my) one.push(wo("Y", y, orgY));
    if (movesZ) one.push(wo("Z", z, orgZ));
    if (one.length > 1) block(one);
  }
}
function onLinear() {
  pendingXY = { x: properties.X, y: properties.Y };
  startPreamble();
  if (rotaryRefuse()) return;
  if (chainCut()) return;
  if (spindleStopped("feed move G01")) return;
  if (!xyFirst(properties.StartX, properties.StartY, properties.StartZ, true)) return;
  var cg = compG, cd = compD;
  compG = "";
  compD = "";
  block([cg, "G01"].concat(xyz(properties), [cd, fw(properties.FeedRate)]));
  if (cg === "G41" || cg === "G42") compOn = true;
  else if (cg === "G40") compOn = false;
}
function onCircular() {
  startPreamble();
  // Discarding this return posted the arc bare and let the pending G41/G42 ride
  // the *next* straight block, so the lead-in was cut uncompensated and every
  // move after it was offset (measured by the reviewer).
  if (compRefuse("an arc")) return;
  if (rotaryRefuse()) return;
  // An arc whose written ends coincide is no arc block (arcFate, PRELUDE).
  var fate = arcFate(arcWord, arcIncOf(fu)); // I J K are increments from the start
  if (fate !== "arc") { if (fate === "linear") onLinear(); return; }
  if (chainCut()) return;
  var p = properties;
  if (planeRefuse(p)) return;
  if (compOn) {
    msg("an arc while cutter compensation is engaged - the A00 compensates on straight moves; cancel compensation (G40) first");
    return;
  }
  if (spindleStopped("arc move " + (p.CircularDirection === "CW" ? "G02" : "G03"))) return;
  var fwd = fw(p.FeedRate);
  if (!xyFirst(p.StartX, p.StartY, p.StartZ, true)) return;
  var g = p.CircularDirection === "CW" ? "G02" : "G03";
  var c = p.IJKIncrement || {};
  if (optBool("useRadiusArcs", false)) {
    // The centre words are absolute in the stream; R is the radius, and an
    // arc that sweeps more than half a circle takes a NEGATIVE R (the
    // reading every RS-274 control shares: the sign picks the major arc).
    var cx = has(c.I) ? c.I : p.StartX, cy = has(c.J) ? c.J : p.StartY;
    var rad = Math.sqrt(Math.pow(p.StartX - cx, 2) + Math.pow(p.StartY - cy, 2));
    var a0 = Math.atan2(p.StartY - cy, p.StartX - cx);
    var a1 = Math.atan2(p.Y - cy, p.X - cx);
    var sweep = p.CircularDirection === "CW" ? a0 - a1 : a1 - a0;
    if (sweep < 0) sweep += 2 * Math.PI;
    if (sweep >= 2 * Math.PI - 1e-6) {
      // R states which side of a semicircular alternative the arc takes; a full
      // turn has none, so it is I/J only: refused, not posted as a wrong arc.
      msg("a full circle with useRadiusArcs - an R word cannot state a 360-degree arc; turn useRadiusArcs off for this program");
      return;
    }
    block([g, wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), "R" + fu(sweep > Math.PI ? -rad : rad), fwd]);
    return;
  }
  block([
    g,
    wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ),
    w("I", has(c.I) && has(p.StartX) ? c.I - p.StartX : null),
    w("J", has(c.J) && has(p.StartY) ? c.J - p.StartY : null),
    w("K", has(c.K) && has(p.StartZ) ? c.K - p.StartZ : null),
    fwd,
  ]);
}

// Manual 3.5: G04 P_ (or G04 X_), the dwelling time in SECONDS - not the
// millisecond P a Fanuc takes.
function onDwell(seconds) {
  if (cycleDwell) { cycleDwell = false; return; } // the cycle's own P word has it
  var s = Number(seconds);
  if (!(s > 0)) return;
  startPreamble();
  block(["G04", "P" + pt(trimNum(s.toFixed(3)))]);
}

// ------------------------------------------------------------- the end
function onClose() {
  closingProgram = true;
  endPreamble();
  endUnitsNote();
  // No bare G49 (manual 4.2 Note 3): the Z reference return cancels the
  // length offset itself (Note 4), so the retract is the cancel.
  // A program that never opened a section moved nothing: it gets no G100 at a tape
  // end that has no preamble (no G90/G94/work offset) in front of it.
  if (secStarted > 0 && (homedAt < 0 || linesWritten() > homedAt)) retractHome(true);
  block(["M30"]);
  emit("%");
}
