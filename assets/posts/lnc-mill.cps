// LNC MILL post, 3-axis and 4-axis (#7094): Advantech-LNC / LNC Technology milling
// controls (M600, M5800, M6800 and the same family).
// Provenance: a variant of this repo's fanuc.cps (original work). The LNC
// words come from the maker's published manuals, behaviour and page
// citations only; no vendor .cps text was read, adapted or reproduced:
//  - PM16: Advantech-LNC Milling Machine Series, Programming manual,
//    2016/05, V01.02.000 (4408230009). The newer edition: it decides
//    where the two differ.
//  - PM04: LNC-MILL Series Programming Manual, V04.00.004.
//  - OM: LNC Milling Machine Series Operation manual (work offset pages).
//  - AM: LNC Milling Series Software Application Manual, V01.00.
//  - USE: programs that a user has run on a Syil X7 (LNC control) with
//    an A table, for the words they hold: the order of a tool change, plain
//    G84, M11 / M10, G93 and G05 P1 to P5. The G05 words are that user's own.
//    The post that wrote the programs was not used.
// Status: drafted. This post's own output has not yet run on a control.
//
// What differs from fanuc.cps, and why:
//  - G53, G28 and G30 cancel the length offset (PM16 p. 40, 50). So each
//    section turns G43 on again, with its Z word, also for the same tool.
//  - G00 axes move independently (PM04, G00). A rapid that changes Z and
//    X/Y is written as two blocks: Z first going up, X/Y first going down.
//  - G53 works only under G90 (PM16 p. 50): its block states G90.
//  - G84 is written alone (USE). The option rigidTapM29 adds M29 S.. before
//    the cycle and M28 after it (PM16, the G84 examples).
//  - High speed mode is G05 P1 to P5 and ends with G05 P0 (USE). AM names it
//    G05 R1 to R10; the control in USE reads the P form.
//  - The 4th axis is an A about X that turns the part: M11, G00 A.., M10
//    with Z up, and G93 for a cut that turns A (USE). See "the 4th axis".
//  - A full circle is two half circles: the manuals show no full-circle block.
//  - I J K must hold one radius at both ends (PM16 p. 7; 5 um in PM04).
//    A machine file can state the limit as controller.arc_tolerance.
//  - There is no G43.4, G05.1 or #5061 in the manuals, and the unit of the
//    G68 angle is a parameter (PM16 p. 60): a B or C tilt, probing and
//    control-side rotation are refused, never guessed.
//  - Parenthesis comments need comment type 1 (AM, parameter 42: 0 reads
//    only /*...*/). On type 0 the control alarms on the first comment.
description = "LNC Mill (3-axis and A axis, G73/G81/G82/G83/G84/G85/G86/G89, G2/G3 IJK, G54-G59)";
vendor = "Camcraft";
legal = "Original clean-room work; public documentation only";
certificationLevel = 1;
minimumRevision = 1;
extension = "nc";
setCodePage = "utf-8";
capabilities = 1; // bit 1 = milling
coolantModes = true;
afterModes = true;
axisInversion = true;
workOffsetIndex = true;
rotariesBeforeTraverse = true; // each section turns A with Z up before its first X/Y traverse (indexFor, firstTraverse)
uprightReturn = true;          // the same turn writes A0 at an upright section after a turned one
workOffsetMax = 106;       // G54..G59, then G54P1..G54P100 (OM, coordinate system setting); 7 and up need controller.work_offset_max
tapChipBreak = true;       // Q on G84 is the peck tapping format (PM16 p. 116); written in rigid mode only
millSpindleReverse = true; // PARAM MillSpindle: M04
programUnits = "mm inch";  // G21 (PM16 p. 18), G20 (PM04; PM16 no longer lists it). No endUnits: the unit word belongs in the header only
explains = "paren";
commentMax = 60;
explainBlockMax = 80;

declaredOptions = {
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
  writeVersion: { type: "boolean", title: "Write post version", group: "Header & comments", description: "Emit post version metadata comment in the header", default: false },
  optionalStop: { type: "boolean", title: "Optional stop (M01)", group: "Behavior", description: "Write M01 before tool changes after the first operation", default: false },
  safeRetract: {
    type: "enum",
    title: "Safe retract method",
    group: "Behavior",
    description: "Z retract command before tool changes and at program end. G53 goes to the safe Z of the machine file; a machine file that states none gets G28",
    choices: [
      { id: "G53", title: "G53 machine Z" },
      { id: "G28", title: "G28 reference return" },
    ],
    default: "G53",
  },
  parkXY: { type: "string", title: "End position X,Y (machine)", group: "Behavior", description: "Where the table stops at the program end, as 'X,Y' in machine coordinates, mm (for example '-250,0'), written with G53 after the Z retract. Empty: no X/Y move after a G53 retract, or G28 to the reference point after a G28 one", default: "" },
  rigidTapM29: { type: "boolean", title: "Rigid tapping (M29 / M28)", group: "Cycles & arcs", description: "Write M29 S<rpm> before each G84 group and M28 after it. Off: G84 alone. Peck tapping needs it on", default: false },
  highSpeedMode: {
    type: "enum",
    title: "High speed mode (G05)",
    group: "Smoothing",
    description: "Write G05 P1 to P5 at the start of an operation and G05 P0 at its end. The control's own settings say what each level does. Never written for drilling, tapping or a cut that turns A",
    choices: [
      { id: "off", title: "Off" },
      { id: "P1", title: "Level 1 - G05 P1" },
      { id: "P2", title: "Level 2 - G05 P2" },
      { id: "P3", title: "Level 3 - G05 P3" },
      { id: "P4", title: "Level 4 - G05 P4" },
      { id: "P5", title: "Level 5 - G05 P5" },
    ],
    default: "off",
  },
  highSpeedOn: {
    type: "enum",
    title: "High speed mode for",
    group: "Smoothing",
    description: "Which operations get the G05 level",
    choices: [
      { id: "smoothing", title: "Operations with Smoothing on" },
      { id: "all", title: "Every milling operation" },
    ],
    default: "smoothing",
  },
  rotaryClamp: { type: "boolean", title: "A axis clamp (M11 / M10)", group: "Rotary & 4th axis", description: "Write M11 (clamp off) before A turns and M10 (clamp on) after it. An operation that turns A in the cut keeps the clamp off until its end", default: true },
  turnedSetups: {
    type: "enum",
    title: "A setup that turns the part",
    group: "Rotary & 4th axis",
    description: "On a machine with an A: does the A axis turn the part to this setup, or do you clamp it again by hand",
    choices: [
      { id: "refuse", title: "Ask (refuse to post)" },
      { id: "index", title: "The A axis turns it" },
      { id: "clamp", title: "Clamped again by hand (A0)" },
    ],
    default: "refuse",
  },
  programStartLines: { type: "string", title: "Program start lines", group: "Header & comments", description: "Custom G/M lines written verbatim after the program header (only M codes, G4 dwell, N, P/Q/L arguments and comments pass)", default: "" },
  programEndLines: { type: "string", title: "Program end lines", group: "Header & comments", description: "Custom G/M lines written verbatim before program end (only M codes, G4 dwell, N, P/Q/L arguments and comments pass)", default: "" },
};

// Determinism law: no timestamps, no randomness.

// ---------------------------------------------------------------- state
var inch = false;
var wcsWord = "G54", wcsIndex = 1;
var sRpm = 0, spindleWait = false, spinRev = false, spindleOn = false;
var tNo = 0, toolWait = false, loaded = 0;   // loaded: the tool in the spindle
var sectionOpen = false, secStarted = 0;
var coolant = "", coolantAsk = "flood";      // the M-code this section started; its PARAM Coolant
var opWho = "";                              // the section's OperationName, for refusals
var afterAsk = "", setupNext = null, homedAt = -1;
var zUp = false;                             // Z stands at its retract height
var orgX = 0, orgY = 0, orgZ = 0;            // the work offset's origin: the stream speaks world coordinates
var clearZ = null, hopZ = null;              // the section's ClearancePlane and RetractPlane (world)
var xyUnknown = true;                        // no X/Y traverse yet in this section
var planeG = 17;
var compG = "", compD = "", compOn = false, wearNoted = false;
var inCycle = false, cycleSig = "", rigidOn = false;
var cycX = 0, cycY = 0, cycR = 0, seatKnown = false;
var smoothNamed = false, smoothAsk = false, hsOn = false, kindNow = "", wcsFlip = "";
var once = {};                               // refusals counted once per program

// -------------------------------------------------------------- helpers
function has(v) { return v !== null && v !== undefined && isFinite(v); }
function mch() { return typeof machine !== "undefined" && machine ? machine : {}; }
function who() { return opWho ? "operation " + opWho + ": " : ""; }
function msg(s) { message(who() + s); }
function msgOnce(key, s) { if (!once[key]) { once[key] = true; msg(s); } }
function pad2(n) { n = Math.round(Number(n) || 0); return n < 10 ? "0" + n : String(n); }
function trimNum(s) {
  if (s.indexOf(".") >= 0) s = s.replace(/0+$/, "").replace(/\.$/, "");
  return s === "-0" ? "0" : s;
}
// Every length and feed carries its decimal point (#1836): the manuals
// write X200. and F100., and a word without the point can be read in
// least increments.
function pt(s) { return s.indexOf(".") >= 0 ? s : s + "."; }
function fn(v) { return has(v) ? trimNum(Number(inch ? v / 25.4 : v).toFixed(inch ? 4 : 3)) : "0"; }
function fu(v) { return pt(fn(v)); }
function ff(v) { return pt(inch ? trimNum((v / 25.4).toFixed(2)) : String(Math.round(v))); }
function ni(v) { return has(v) ? String(Math.round(v)) : "0"; }
function w(letter, v) { return has(v) ? letter + fu(v) : ""; }
function wo(letter, v, o) { return has(v) ? letter + fu(v - o) : ""; }
function wx(v) { return wo("X", v, orgX); }
function wy(v) { return wo("Y", v, orgY); }
function wz(v) { return wo("Z", v, orgZ); }
function arcWord(k, v) { return k === "X" ? wx(v) : (k === "Y" ? wy(v) : wz(v)); }
function opt(k, def) {
  var o = typeof postOptions !== "undefined" && postOptions ? postOptions : {};
  return typeof o[k] === typeof def ? o[k] : def;
}

var seqNum = 0, seqNextForce = false;
function nextSeq() {
  seqNum = seqNum <= 0 ? Math.round(opt("sequenceNumberStart", 10)) : seqNum + Math.round(opt("sequenceNumberIncrement", 10));
  return "N" + seqNum;
}
function block(words) {  // join the non-empty words onto one line
  var a = [];
  for (var i = 0; i < words.length; i++) if (words[i]) a.push(words[i]);
  if (!a.length) return;
  var comment = a.length === 1 && a[0].charAt(0) === "(";
  var line = a.join(opt("separateWordsWithSpace", true) ? " " : ""), c = explain(a);
  if (!comment) {
    var mode = opt("showSequenceNumbers", "off");
    if (mode === "every-block" || seqNextForce) line = nextSeq() + " " + line;
    seqNextForce = false;
  }
  // Omit an explanation that does not fit; never cut executable words.
  if (c && line.length + 1 + c.length <= explainBlockMax) line += " " + c;
  writeln(line);
}

// ------------------------------------------------------------- comments
// User text is cleaned: a parenthesis, a slash or a star could end or
// open a comment, % ends the program. Capped at 40 characters.
function clean(s) {
  var t = commentText(s);
  return t.length > 40 ? t.substring(0, 40).trim() : t;
}
function note(s) { block(["(" + s + ")"]); }
function onComment(s) { note(commentText(s)); }
function joinDash(parts) {
  var a = [];
  for (var i = 0; i < parts.length; i++) if (parts[i]) a.push(parts[i]);
  return a.join(" - ");
}
var setupName = "", setupSaid = "", opName = "", opKind = "";
var toolName = "", toolKind = "", toolDia = 0, toolCr = 0, toolTip = "", toolTipDia = 0, toolForm = "";
function commentParam(name, value) {
  if (name === "SetupName") setupName = clean(value);
  else if (name === "OperationName") opName = clean(value);
  else if (name === "OperationKind") kindNow = opKind = clean(value).toUpperCase();
  else if (name === "ToolKind") {
    toolKind = clean(value).toUpperCase();
    if (toolKind === "TOUCH PROBE") msg("a touch probe - this post writes no probing (no documented skip variable on this control)");
  }
  else if (name === "ToolDiameter" && has(value)) toolDia = Number(value);
  else if (name === "ToolCornerRadius" && has(value)) toolCr = Number(value);
  else if (name === "ToolTipForm") toolTip = clean(value).toUpperCase();
  else if (name === "ToolTipDiameter" && has(value)) toolTipDia = Number(value);
  else if (name === "ToolFormPreset") toolForm = clean(value).toUpperCase();
}
function opNotes() {
  if (setupName && setupName !== setupSaid) { note("SETUP: " + setupName); setupSaid = setupName; }
  if (opName) note("OPERATION: " + joinDash([opName, opKind, wcsWord]));
  opName = ""; opKind = "";
}
function toolNote() {
  var d = [];
  if (toolKind) d.push(toolKind);
  if (toolDia > 0) d.push("D" + fn(toolDia));
  if (toolTip) d.push(toolTip + " TIP" + (toolTipDia > 0 ? " D" + fn(toolTipDia) : ""));
  if (toolCr > 0) d.push("R" + fn(toolCr));
  if (toolForm) d.push("FORM " + toolForm);
  note(joinDash(["T" + pad2(tNo) + (toolName ? " " + toolName : ""), d.join(" ")]));
  toolKind = ""; toolCr = 0; toolTip = ""; toolTipDia = 0; toolForm = "";
}

// --------------------------------------------------------------- header
// The O word is written only when the document states a number: the
// control names a program by its file. O9000-O9999 hold the macros that
// M, G and T codes call (AM, parameters 146-169), so they are refused.
function oWord() {
  var id = typeof program !== "undefined" ? program : {};
  if (id.numbered !== true) return "";
  var n = Math.round(Number(id.number) || 0);
  if (n < 1 || n > 8999) throw new Error("program number " + n + " is outside O0001-O8999 - the control keeps O9000-O9999 for its macros");
  return "O" + ("000" + n).slice(-4);
}
function headerExtras() {
  if (opt("writeMachine", false) && mch().name) note("MACHINE: " + clean(mch().name));
  if (opt("writeVersion", false)) note("POST: " + clean(description));
  var ts = opt("writeToolList", false) && typeof programTools !== "undefined" ? programTools : [];
  for (var i = 0; i < ts.length; i++) {
    var d = [];
    if (ts[i].kind) d.push(clean(ts[i].kind).toUpperCase());
    if (ts[i].diameter > 0) d.push("D" + fn(ts[i].diameter));
    if (ts[i].name) d.push(clean(ts[i].name));
    note(joinDash(["T" + pad2(ts[i].number), d.join(" ")]));
  }
  var inv = mch().invertedAxes || [], where = { X: "LEFT", Y: "TOWARD THE FRONT", Z: "DOWN" };
  for (var k = 0; k < inv.length; k++) {
    note("MACHINE " + inv[k] + "+ MOVES " + (where[inv[k]] || "THE OTHER WAY") + " - INVERTED AXIS");
  }
}
function onOpen() {
  inch = opt("Units", "mm") === "inch";
  parkAt();                  // a malformed end position is refused before anything is written
  var said = clean(typeof program !== "undefined" ? program.comment : "") || clean(mch().name) || "CAMCRAFT";
  writeln("%");
  var o = oWord();
  writeln((o ? o + " " : "") + "(" + said + ")");
  headerExtras();
  // A switch of units leaves the work offsets and tool lengths to be set
  // again (PM16 p. 18), so an inch program says what it needs.
  if (inch) note("INCH PROGRAM - SET THE CONTROL TO INCH BEFORE THE OFFSETS");
  block([inch ? "G20" : "G21"]);  // alone in its block, before any coordinate word (PM04, G20/G21)
  writeStartProgramLines();
}

// ----------------------------------------------------------- parameters
// G54P1..G54P100 is one word on this control, no space (OM).
function workOffsetName(n) {
  if (n !== Math.floor(n) || n < 1 || n > workOffsetMax) return "";
  return n <= 6 ? "G" + (53 + n) : "G54P" + (n - 6);
}
function setOffset(value) {
  var n = Number(value), name = workOffsetName(n);
  if (!name) { msg("work offset " + value + " - this post expresses work offsets 1-" + workOffsetMax + " only"); return; }
  if (n > 6 && !(Number(mch().workOffsetMax) >= n)) {
    msg("work offset " + n + " (" + name + ") needs the extended work offsets - state controller.work_offset_max >= " + n + " in the machine file");
    return;
  }
  wcsIndex = n;
  wcsWord = name;
}
function onParameter(name, value) {
  commentParam(name, value);
  if (name === "RetractPlane") hopZ = has(value) ? Number(value) : null;
  else if (name === "ClearancePlane") clearZ = has(value) ? Number(value) : null;
  else if (name === "OperationName") { opWho = String(value || ""); spinRev = false; }
  else if (name === "MillSpindle") spinRev = String(value || "") === "reverse";
  else if (name === "Coolant") coolantAsk = String(value || "flood");
  else if (name === "AfterOperation") afterAsk = String(value || "");
  else if (name === "SetupChange") setupNext = clean(value);
  else if (name === "WorkOffset" && value) setOffset(value);
  else if (name === "OriginX" && has(value)) orgX = Number(value);
  else if (name === "OriginY" && has(value)) orgY = Number(value);
  else if (name === "OriginZ" && has(value)) orgZ = Number(value);
  else if (name === "WcsFlip") wcsFlip = String(value || "");
  else if (name === "SectionMode") secMode = String(value || "");
  else if (name === "PartTurn") tTurn = tNums(value, 9) || "bad";
  else if (name === "PartShift") { tShift = tNums(value, 3); if (!tShift) tTurn = "bad"; }
  else if (name === "Smoothing" && Number(value) > 0) {
    smoothAsk = true;
    if (opt("highSpeedMode", "off") === "off" && !smoothNamed) {
      smoothNamed = true;
      note("SMOOTHING NOT WRITTEN - PICK A G05 LEVEL IN THE POST OPTIONS");
    }
  }
}
function onSpindleSpeed() {
  sRpm = Number(properties.SpindleSpeed) || 0;
  spindleWait = true;
  if (mch().spindleMax > 0 && sRpm > mch().spindleMax) msg("spindle rpm over machine maximum");
}
// H and D are the tool number. D runs 1-99 (PM16 p. 26), so a higher tool
// has no radius register: refused.
function onToolChange(number, name) {
  tNo = number;
  toolName = clean(name);
  toolWait = true;
  if (!(tNo >= 1 && tNo <= 99)) msg("tool " + tNo + " - this control's radius offsets (D) run from 1 to 99");
}

// -------------------------------------------------------------- coolant
// The machine file's own code for the family asked. No code: refused.
var COOLANT_KINDS = ["flood", "mist", "air", "air-blast", "through-spindle", "through-tool"];
function coolantFor(ask) {
  if (ask === "off") return "";
  var want = { flood: ["flood"], mist: ["mist"], air: ["air", "air-blast"], "through-tool": ["through-spindle", "through-tool"] }[ask];
  if (!want) { msg("unknown coolant ask " + ask); return ""; }
  var cs = mch().coolants || [], other = "", named = false;
  for (var i = 0; i < cs.length; i++) {
    var code = typeof cs[i] === "string" ? "" : (cs[i].mCode || "");
    var name = String(typeof cs[i] === "string" ? cs[i] : (cs[i].name || "")).trim().toLowerCase().replace(/[\s_]+/g, "-");
    if (want.indexOf(name) >= 0) { if (code) return code; named = true; }
    else if (code && !other && COOLANT_KINDS.indexOf(name) < 0) other = code;  // a shop's own "Brine" is its flood
  }
  if (ask === "flood" && (other || named || !cs.length)) return other;
  msg("the machine states no " + ask + " coolant code - pick another coolant for the operation or add it to the machine");
  return "";
}

// -------------------------------------------------------------- retract
// Both forms cancel the length offset on this control (PM16 p. 20, 50).
function byG53() { return opt("safeRetract", "G53") === "G53" && has(mch().safeRetractZ); }
function retractZ() {
  if (byG53()) {
    block(["G90", "G53", "G00", w("Z", mch().safeRetractZ)]);
  } else {
    block(["G91", "G28", "Z0."]);
    block(["G90"]);
  }
  zUp = true;
}
function parkAt() {  // the parkXY option as [x, y] in machine mm, or null
  var s = opt("parkXY", "").trim();
  if (!s) return null;
  var a = s.split(","), out = [];
  for (var i = 0; i < 2; i++) {
    var v = a.length === 2 && a[i].trim() !== "" ? Number(a[i]) : NaN;
    if (!isFinite(v)) throw new Error("parkXY '" + s + "' is not 'X,Y' - two numbers in machine mm, for example '-250,0'");
    var t = (mch().travel || {})[i ? "Y" : "X"];
    if (t && (v < t[0] - 1e-6 || v > t[1] + 1e-6)) {
      throw new Error("parkXY '" + s + "' is outside the machine's " + (i ? "Y" : "X") + " travel " + t[0] + " to " + t[1]);
    }
    out.push(v);
  }
  return out;
}
function homeXY() {
  var at = parkAt();
  if (at) { block(["G90", "G53", "G00", w("X", at[0]), w("Y", at[1])]); return; }
  if (byG53()) return;  // Z is clear; the table stays
  block(["G91", "G28", "X0.", "Y0."]);
  block(["G90"]);
}

// ------------------------------------------------------------- sections
function startPreamble() {
  if (sectionOpen) return;
  sectionOpen = true;
  if (opt("showSequenceNumbers", "off") === "op-start") seqNextForce = true;
  opNotes();
  if (wcsFlip) note("WCS " + wcsFlip.split("").join(" AND ") + " FLIPPED - PROGRAM MIRRORED");
  if (!zUp) retractZ();  // before the first tool change too: where Z stands is not known
  // An extended offset stands alone: its P word belongs to no other code.
  block(["G90", "G17", "G94", wcsIndex <= 6 ? wcsWord : "", "G40", "G49", "G80"]);
  if (wcsIndex > 6) block([wcsWord]);
  planeG = 17;
  zUp = false;
  if (!(tNo > 0)) msgOnce("tool", "no tool stated - the post will not cut without a tool number and its length offset");
  if (toolWait && tNo !== loaded) {
    if (secStarted > 0 && opt("optionalStop", false)) block(["M01"]);
    toolNote();
    if (opt("showSequenceNumbers", "off") === "tool-change") seqNextForce = true;
    block(["T" + pad2(tNo), "M06"]);
    loaded = tNo;
  }
  toolWait = false;
  secStarted += 1;
  xyUnknown = true;
  if (sRpm > 0 && spindleWait) {
    block(["S" + ni(sRpm), spinRev ? "M04" : "M03"]);
    spindleOn = true;
  }
  spindleWait = false;
  coolant = coolantFor(coolantAsk);  // written once A stands (firstTraverse)
}
function endPreamble() {
  if (!sectionOpen) return;
  restorePlane();
  sectionOpen = false;
  endCycle();
  g94();
  aRest();
  highSpeedOff();
  wcsFlip = "";
  if (compOn || compG) {
    msg("cutter compensation still engaged at section end - no cancel block");
    compG = ""; compD = ""; compOn = false;
  }
  wearNoted = false;
  if (coolant && !xyUnknown) block(["M09"]);
  coolant = "";
  coolantAsk = "flood";
  block(["M05"]);
  spindleOn = false;
  afterOp();
}
// PARAM AfterOperation, once the spindle has stopped.
function afterOp() {
  var ask = afterAsk, next = setupNext;
  afterAsk = ""; setupNext = null;  // null: no setup change; "": a name with no writable character
  if (!ask) return;
  if (ask === "optional-stop" || ask === "stop") {
    if (next !== null) { retractZ(); note("SETUP CHANGE - NEXT: " + (next || "UNNAMED SETUP")); }
    block([ask === "stop" ? "M00" : "M01"]);
  } else if (ask === "home") {
    retractZ();
    aHome();
    homeXY();
    homedAt = linesWritten();
  } else msg("unknown after-operation ask " + ask);
}
function onSection() { seatKnown = false; startPreamble(); }
function onSectionEnd() {
  endPreamble();
  hopZ = null; clearZ = null; secMode = ""; tTurn = null; tShift = null; smoothAsk = false; kindNow = "";
}

// ------------------------------------------------------ high speed mode
// G05 P1..P5 at the operation's start, before it moves, and G05 P0 at its
// end or before a canned cycle. The level is the control's own set of
// parameters, not a tolerance, so the asked deviation is not written.
function highSpeedStart() {
  var level = opt("highSpeedMode", "off");
  if (hsOn || !/^P[1-5]$/.test(level) || !spindleOn || turnsA() || /DRILL|TAP|REAM/.test(kindNow)) return;
  if (!smoothAsk && opt("highSpeedOn", "smoothing") !== "all") return;
  block(["G05", level]);
  hsOn = true;
}
function highSpeedOff() { if (hsOn) block(["G05", "P0"]); hsOn = false; }

// -------------------------------------------------------------- refusals
function spindleStopped(what) {
  if (spindleOn) return false;
  msgOnce("spindle", what + " with the spindle stopped - no spindle start (S.. M03) precedes it; state the operation's spindle speed");
  return true;
}

// ------------------------------------------------------- the 4th axis
// After haas.cps (#1984, #5191), whose laws of the turned frame and of the
// time of a turning move stand here unchanged.
// - The machine file states it: one rotary named A, its `axis` along X.
//   The word is the tool angle, negated for an axis along -X and negated
//   again for `table_rh`.
// - At a section's first motion, with Z at its retract height: M11, G00 A..
//   alone, M10. An upright section states A0. No section assumes where the
//   last one left the table. The program ends at A0.
// - A tilted operation is written in the turned frame, the tip relative to
//   the work offset turned by -A about X: WCS Y0 Z0 must lie on the A centre
//   line. Such a path is straight moves; an arc or a cycle there is refused.
// - A setup that turns the part about X (PartTurn) is the way to drill, tap
//   and write arcs on another face. With turnedSetups = index the A axis
//   makes that turn and X Y Z are the setup's own. One work offset must then
//   stand on one point of the part in every setup.
// - An A that turns inside an operation is G93 G01, F = 1 / its time in
//   minutes, a word in every block. The time is the longest of the tip's
//   path on the part at the programmed feed, the turn at the A axis's stated
//   rate and X Y Z at the fastest stated feed. F is floored and stops at
//   9999.99, the largest F in USE: both only slow a move. The clamp is off
//   for the whole operation. A rapid that turns A is timed the same way:
//   G00 axes move independently.
// - A counts on through 360 inside an operation and every turning block is
//   under 180 degrees, so a control that takes A the short way and one that
//   counts degrees make the same move.
var A_EPS = 1e-6;
var A_TURNS = "simultaneous 5-axis";  // the SectionMode of an operation that turns A
var TURN_TOL = 0.005;    // mm: the most a turning move's tip may bow off its path
var TURN_MAX = 256;      // pieces at most per turning move
var TURN_SAMPLES = 16;   // steps a piece's bow is measured in
var G93_F_MAX = 9999.99;
var PIVOT_TOL = 0.01;    // mm: one work offset stands on one point of the part
var aAxis;               // undefined: not judged; null: no A about X stated
var aNow = null;         // the A word the control holds (null: unknown)
var aSection = null;     // the tool angle of this section's frame
var aNext = null;        // the tool angle a move that turns A ends at (null: no turn)
var aRefused = false;    // one named 4th-axis refusal per program
var aNoted = false;
var g93 = false;         // the control is in G93 (inverse time)
var aFree = false;       // the clamp is off
var secMode = "";        // the section's PARAM SectionMode
var tTurn = null, tShift = null;  // its PartTurn (9 numbers, "bad": unreadable) and PartShift
var tPivots = {};        // work offset word -> [the part's point it stands on, its operation]
function inOp() { return opWho ? " in operation " + opWho : ""; }
function mName() { return mch().name || "this machine"; }
function fa(v) { return pt(trimNum(Number(v).toFixed(3))); }  // degrees, never scaled
function turnsA() { return secMode === A_TURNS; }
function aRotary() {
  if (aAxis !== undefined) return aAxis;
  aAxis = null;
  var rs = mch().rotaries || [], r = rs[0] || {}, d = r.direction || [];
  if (rs.length !== 1 || String(r.name || "").toUpperCase() !== "A") return null;
  if (!has(d[0]) || !has(d[1]) || !has(d[2])) return null;
  var n2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
  if (!(n2 > 0) || d[0] * d[0] < 0.998 * n2 || r.turnsPart === false) return null;
  var t = r.travel;
  aAxis = {
    sign: (d[0] > 0 ? 1 : -1) * (r.signConvention === "table_rh" ? -1 : 1),
    zero: Number(r.zeroOffset) || 0,
    travel: t && t.length === 2 && has(t[0]) && has(t[1]) && t[1] > t[0] ? [Number(t[0]), Number(t[1])] : null
  };
  return aAxis;
}
function aRefuse(s) {
  if (!aRefused) { aRefused = true; message(s); }
  return false;
}
function travelOk(word) {
  var t = aRotary().travel;
  if (!t || (word >= t[0] - A_EPS && word <= t[1] + A_EPS)) return true;
  return aRefuse("A" + fa(word) + inOp() + " is outside the A axis travel " + fa(t[0]) + " to " + fa(t[1]) + " degrees");
}
// The tool angle about X a tilted record stands for, or null when no A
// about X reaches it. The pose law (`cl::pose`): the tool axis is
// Rz(C)·Ry(B)·Rx(A)·Z. An A about X reaches exactly the axes with no X
// component, (0, -sin a, cos a), so the letters are read through the
// axis: the pose's canonical A 0 B 180 (the face underneath) is a = 180.
function toolAngle(a0, b0, c0) {
  if (Math.abs(c0) > A_EPS) return null;
  var a;
  if (Math.abs(b0) <= 1e-9) {
    a = a0 - 360 * Math.round(a0 / 360);
  } else if (Math.abs(Math.abs(b0) - 180) <= 1e-9) {
    a = 180 - a0;
    a = a - 360 * Math.round(a / 360);
  } else {
    var r = Math.PI / 180;
    var sa = Math.sin(a0 * r), ca = Math.cos(a0 * r), sb = Math.sin(b0 * r), cb = Math.cos(b0 * r);
    var ax = ca * sb, ay = -sa, az = ca * cb;
    if (Math.abs(ax) > 1e-9) return null;
    a = Math.atan2(-ay, az) / r;
  }
  if (a <= -180 + A_EPS) a = 180;     // one name for the face underneath
  return Math.abs(a) < 1e-9 ? 0 : a;
}
function tNums(v, n) {   // n finite numbers from a PARAM's text, or null
  var a = String(v === null || v === undefined ? "" : v).trim().split(/\s+/), o = [];
  if (a.length !== n) return null;
  for (var i = 0; i < n; i++) {
    var x = Number(a[i]);
    if (a[i] === "" || !isFinite(x)) return null;
    o.push(x);
  }
  return o;
}
function tTvec(m, p) { return [m[0] * p[0] + m[3] * p[1] + m[6] * p[2], m[1] * p[0] + m[4] * p[1] + m[7] * p[2], m[2] * p[0] + m[5] * p[1] + m[8] * p[2]]; }
// The tool angle that this setup's part turn stands for; null: refused.
function setupAngle() {
  if (tTurn === null) return pivotOk([1, 0, 0, 0, 1, 0, 0, 0, 1]) ? 0 : null;
  if (tTurn === "bad") { aRefuse("the part turn" + inOp() + " is unreadable (PartTurn / PartShift) - refused rather than posted unturned"); return null; }
  var R = tTurn, phi = Math.atan2(R[7], R[4]), c = Math.cos(phi), s = Math.sin(phi);
  var X = [1, 0, 0, 0, c, -s, 0, s, c], alongX = true, upright = Math.abs(phi) < 1e-9;
  for (var i = 0; i < 9; i++) if (Math.abs(R[i] - X[i]) > 1e-5) alongX = false;
  if (alongX && upright) return pivotOk(R) ? 0 : null;
  var mode = opt("turnedSetups", "refuse");
  if (mode === "clamp") return 0;
  if (mode !== "index") {
    aRefuse("the setup" + inOp() + " turns the part on " + mName() + " - set the post option turnedSetups to index (the A axis turns it) or clamp (it is clamped again by hand, A0)");
    return null;
  }
  if (!alongX) { aRefuse("the setup" + inOp() + " turns the part about more than X - the A axis cannot make that turn"); return null; }
  if (!pivotOk(R)) return null;
  var a = -phi * 180 / Math.PI;
  return a <= -180 + A_EPS ? 180 : a;
}
// The part's point this section's work offset stands on (its origin turned
// back by the part turn) must be the one the same offset stood on before.
function pivotOk(R) {
  if (opt("turnedSetups", "refuse") !== "index") return true;
  var sh = tShift || [0, 0, 0], P = tTvec(R, [orgX - sh[0], orgY - sh[1], orgZ - sh[2]]), held = tPivots[wcsWord];
  if (!held) { tPivots[wcsWord] = [P, opWho]; return true; }
  if (dist3(P, held[0]) <= PIVOT_TOL) return true;
  return aRefuse("work offset " + wcsWord + inOp() + " stands " + fu(dist3(P, held[0])) + " from where it stood in operation " + held[1] + " - put each setup's origin on the same point of the part, on the A centre line, or use another offset");
}
// Called before every motion: true when the record may post. Turns the
// table at the section's first motion; a later record at another angle sets
// aNext for turnMove. `what` names a record that is no straight move.
function indexFor(p, what) {
  aNext = null;
  if (aRefused) return false;
  var ax = aRotary(), tilted = has(p.A) || has(p.B) || has(p.C), a = 0;
  if (tilted) {
    var a0 = Number(p.A) || 0, b0 = Number(p.B) || 0, c0 = Number(p.C) || 0;
    if (!ax) {
      if (Math.abs(a0) < 1e-9 && Math.abs(b0) < 1e-9 && Math.abs(c0) < 1e-9) return true;
      return aRefuse("tilted move" + inOp() + " - " + mName() + " states no single A rotary about X, and the LNC post turns no other axis");
    }
    a = toolAngle(a0, b0, c0);
    if (a === null) return aRefuse("tilt A" + fa(a0) + " B" + fa(b0) + " C" + fa(c0) + inOp() + " - an A about X cannot reach it");
    if (!(has(p.X) && has(p.Y) && has(p.Z))) return aRefuse("indexed move" + inOp() + " without X Y Z - the turned frame needs the whole tip");
  }
  if (!ax) return true;
  if (ax.zero) return aRefuse(mName() + " states a zero offset on its A axis - the LNC post writes A from the control's own A0; set the offset at the control");
  if (aSection !== null) {
    var d = a - aSection;
    d = d - 360 * Math.round(d / 360);
    if (Math.abs(d) <= A_EPS) return true;
    if (!tilted) return aRefuse((what || "move") + inOp() + " states no A angle while the operation holds A" + fa(aNow));
    if (tTurn !== null) return aRefuse("a tilted move" + inOp() + " in a setup that turns the part - use one or the other");
    if (what) return aRefuse(what + inOp() + " turns A - the post turns A inside an operation on straight moves only");
    if (!(rotaryRate("A") > 0)) return aRefuse("a cut that turns A" + inOp() + " - " + mName() + " states no A feed rate (the A axis's max_normal_speed), so the G93 move cannot be timed");
    if (!travelOk(ax.sign * (aSection + d))) return false;
    aNext = aSection + d;
    return true;
  }
  var turn = setupAngle();
  if (turn === null) return false;
  if (turn !== 0 && a !== 0) return aRefuse("a tilted move" + inOp() + " in a setup that turns the part - use one or the other");
  if ((turn !== 0 || a !== 0) && (wcsFlip || (mch().invertedAxes || []).length)) {
    return aRefuse("a turned A" + inOp() + " with an inverted axis or a flipped work offset - the mirror changes the sense of A");
  }
  var word = ax.sign * (turn + a);
  if (Math.abs(word) < 1e-9) word = 0;
  // 360 apart is the same face: a table with no stated travel goes to the
  // nearest one. Upright stays exactly A0.
  if (word !== 0 && !ax.travel && aNow !== null) word += 360 * Math.round((aNow - word) / 360);
  if (!travelOk(word)) return false;
  if (!aNoted) {
    aNoted = true;
    note("A AXIS - " + wcsWord + " Y0 Z0 ON THE A CENTRE LINE");
  }
  if (aNow === null || Math.abs(word - aNow) > A_EPS) aTurn(word);
  if (turnsA()) aUnclamp();  // also when A already stands there: never with the tool in the cut
  aSection = turn !== 0 ? 0 : ax.sign * word;
  return true;
}
function aTurn(word) {  // Z stands at its retract height
  aUnclamp();
  block(["G00", "A" + fa(word)]);
  aNow = word;
  if (!turnsA()) aClamp();
}
function aUnclamp() { if (!aFree && opt("rotaryClamp", true)) { block(["M11"]); aFree = true; } }
function aClamp() { if (aFree) block(["M10"]); aFree = false; }
function aRest() { aClamp(); aSection = null; aNext = null; }  // the section's end
function aHome() {  // back to A0 with Z up; the sweep must stay in the travel
  if (aNow === null || Math.abs(aNow) <= A_EPS || aRefused) return;
  var t = aRotary().travel;
  if (t && (t[0] > A_EPS || t[1] < -A_EPS)) { aRefuse("the A axis travel " + fa(t[0]) + " to " + fa(t[1]) + " holds no A0 - the program cannot end upright"); return; }
  secMode = "";
  aTurn(0);
}
// The tip relative to the work offset, in the section's turned frame.
function tip(x, y, z) { return tipAt(x, y, z, aSection || 0); }
function tipWords(x, y, z) { var q = tip(x, y, z); return [w("X", q[0]), w("Y", q[1]), w("Z", q[2])]; }
function uprightFor(p, what) {  // an arc or a canned cycle
  if (!indexFor(p, what)) return false;
  g94();
  if (aSection) return aRefuse(what + inOp() + " on a tilted operation - the turned frame takes straight moves only; use a setup that turns the part");
  return true;
}
function g94() { if (g93) block(["G94"]); g93 = false; }
function tipAt(x, y, z, ang) {
  var rx = x - orgX, ry = y - orgY, rz = z - orgZ;
  var t = ang * Math.PI / 180, c = Math.cos(t), s = Math.sin(t);
  return [rx, ry * c + rz * s, -ry * s + rz * c];
}
function partAt(m, ang) {
  var t = ang * Math.PI / 180, c = Math.cos(t), s = Math.sin(t);
  return [m[0] + orgX, m[1] * c - m[2] * s + orgY, m[1] * s + m[2] * c + orgZ];
}
function lerp3(a, b, u) { return [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u]; }
function dist3(a, b) {
  var dx = a[0] - b[0], dy = a[1] - b[1], dz = a[2] - b[2];
  return Math.sqrt(dx * dx + dy * dy + dz * dz);
}
// The printed words of the move s -> e turning a0 -> a1 split in n, at
// its n + 1 points: x, y, z the words; a the A word; m the words back in
// mm; b the tool angle the A word stands for; p the stream's point.
function turnPoints(s, e, a0, a1, n, sign) {
  var unit = inch ? 25.4 : 1, out = [];
  for (var i = 0; i <= n; i++) {
    var u = i / n;
    var p = i === 0 ? s : i === n ? e : lerp3(s, e, u);
    var b = i === 0 ? a0 : i === n ? a1 : a0 + (a1 - a0) * u;
    var m = tipAt(p[0], p[1], p[2], b);
    var q = { x: "X" + fu(m[0]), y: "Y" + fu(m[1]), z: "Z" + fu(m[2]), a: fa(sign * b), p: p };
    q.m = [Number(q.x.slice(1)) * unit, Number(q.y.slice(1)) * unit, Number(q.z.slice(1)) * unit];
    q.b = Number(q.a) / sign;
    out.push(q);
  }
  return out;
}
// The farthest (mm) the control's path strays from the stream's segment:
// the printed words joined straight in X Y Z and A, carried back to the
// part, against the same fraction of the segment.
function turnBow(pts) {
  var worst = 0;
  for (var i = 1; i < pts.length; i++) {
    var q0 = pts[i - 1], q1 = pts[i];
    for (var k = 0; k <= TURN_SAMPLES; k++) {
      var tau = k / TURN_SAMPLES;
      var d = dist3(partAt(lerp3(q0.m, q1.m, tau), q0.b + (q1.b - q0.b) * tau), lerp3(q0.p, q1.p, tau));
      if (!(d <= worst)) worst = d;   // a NaN reads as the worst
    }
  }
  return worst;
}
// Bound the length of q(u) = R(b0 + w*u) * (m0 + v*u), 0 <= u <= 1,
// in the part frame. Rotation preserves norms. Its second derivative is
// R(2*w*J*v + w*w*J*J*m), so |q''| <= M below (the radius of a straight
// segment is at most its largest endpoint radius). Hence
// |q'(u)| <= |q'(1/2)| + M*|u-1/2|, whose integral is |q'(1/2)| + M/4.
// Use the actual rounded words, including the machine's A sign and inch
// conversion: neither a stream chord nor a rounding allowance bounds
// the curved trajectory when the stream endpoints nearly coincide.
function turnLength(x0, y0, z0, x1, y1, z1, b0, b1) {
  var unit = inch ? 25.4 : 1;
  var m0 = [Number(x0.slice(1)) * unit, Number(y0.slice(1)) * unit, Number(z0.slice(1)) * unit];
  var m1 = [Number(x1.slice(1)) * unit, Number(y1.slice(1)) * unit, Number(z1.slice(1)) * unit];
  var vx = m1[0] - m0[0], vy = m1[1] - m0[1], vz = m1[2] - m0[2];
  var w = (b1 - b0) * Math.PI / 180;
  var dy = vy - w * (m0[2] + m1[2]) / 2;
  var dz = vz + w * (m0[1] + m1[1]) / 2;
  var r0 = Math.sqrt(m0[1] * m0[1] + m0[2] * m0[2]);
  var r1 = Math.sqrt(m1[1] * m1[1] + m1[2] * m1[2]);
  var bound = 2 * Math.abs(w) * Math.sqrt(vy * vy + vz * vz) + w * w * Math.max(r0, r1);
  return Math.sqrt(vx * vx + dy * dy + dz * dz) + bound / 4;
}
function g93F(v) {  // floored to 0.001; "" for a move of over 1000 minutes
  var t = Math.floor(Math.min(Number(v), G93_F_MAX) * 1000 + 1e-9) / 1000;
  return t >= 0.001 && isFinite(t) ? "F" + pt(trimNum(t.toFixed(3))) : "";
}
// A straight move that turns A to aNext, in G93 pieces.
function turnMove(p, rapid) {
  if (xyUnknown || !(has(p.StartX) && has(p.StartY) && has(p.StartZ))) {
    return aRefuse("a move that turns A" + inOp() + " from a start point the post does not know");
  }
  if (compG || compOn) return aRefuse("cutter compensation on a move that turns A" + inOp());
  var ax = aRotary(), lin = Number(mch().feedRateMax), f = rapid ? lin : Number(p.FeedRate);
  if (!(f > 0)) {
    return aRefuse(rapid ? "a rapid that turns A" + inOp() + " - " + mName() + " states no linear feed rate (max_normal_speed) to time it with" : "a feed that turns A" + inOp() + " has no feed rate");
  }
  var s = [Number(p.StartX), Number(p.StartY), Number(p.StartZ)], e = [Number(p.X), Number(p.Y), Number(p.Z)];
  var a0 = aSection, n = Math.abs(aNext - a0) > 90 ? 2 : 1, pts = turnPoints(s, e, a0, aNext, n, ax.sign);
  while (n < TURN_MAX && !(turnBow(pts) <= TURN_TOL)) { n *= 2; pts = turnPoints(s, e, a0, aNext, n, ax.sign); }
  if (!(turnBow(pts) <= TURN_TOL)) {
    return aRefuse("a move that turns A" + inOp() + " still leaves its path by more than " + TURN_TOL + " mm in " + TURN_MAX + " pieces - shorten the moves of the toolpath");
  }
  var rate = rotaryRate("A"), slack = (inch ? 0.00254 : 0.001) * Math.sqrt(3);
  aUnclamp();
  for (var i = 1; i <= n; i++) {
    var q0 = pts[i - 1], q = pts[i], dA = Math.abs(Number(q.a) - Number(q0.a));
    if (!(dA > 0)) {  // the turn rounds away
      g94();
      block([rapid ? "G00" : "G01", q.x, q.y, q.z, rapid ? "" : "F" + ff(f)]);
      continue;
    }
    var length = turnLength(q0.x, q0.y, q0.z, q.x, q.y, q.z, q0.b, q.b);
    var word = g93F(1 / Math.max((length + slack) / f, dA / rate, lin > 0 ? dist3(q0.m, q.m) / lin : 0));
    if (!word) return aRefuse("a move that turns A" + inOp() + " would take over 1000 minutes - its F cannot be written");
    block([g93 ? "" : "G93", "G01", q.x, q.y, q.z, "A" + q.a, word]);
    g93 = true;
  }
  aSection = aNext;
  aNow = ax.sign * aNext;
  return true;
}

// ------------------------------------------------- cutter compensation
// G41/G42 D and G40 ride a straight block (PM16 p. 26-27). D is the tool
// number. With wear compensation the path is the cutter's centre, and the
// register must hold only the wear: said once in the program.
function onRadiusCompensation(side) {
  var s = String(side || properties.Compensation || "off");
  if (s === "off") { compG = compOn ? "G40" : ""; compD = ""; compOn = false; return; }
  if (inCycle) { msg("cutter compensation inside a canned-cycle group"); return; }
  compG = s === "left" ? "G41" : "G42";
  compD = "D" + pad2(tNo);
  compOn = true;
  if (properties.CompensationType === "wear" && !wearNoted) {
    note("WEAR COMP - " + compD + " HOLDS THE WEAR DELTA ONLY, NOT THE TOOL RADIUS");
    wearNoted = true;
  }
}
function compRefuse(what) {
  if (!compG) return;
  msg("cutter compensation must engage or cancel on a straight G01 move, not " + what);
  compG = ""; compD = ""; compOn = false;
}

// -------------------------------------------------------------- motions
function planeWord(g) {
  if (g === planeG) return "";
  planeG = g;
  return "G" + g;
}
function restorePlane() { block([planeWord(17)]); }
function traverseZ(z) {  // the height the G43 block goes to; null when unstated
  var c = has(clearZ) ? clearZ : hopZ;
  if (!has(c)) return null;
  return has(z) ? Math.max(c, Number(z)) : c;
}
// The section's first X/Y traverse runs at the retract height, above any
// vise or clamp. The length offset then comes on in a rapid straight down
// to the clearance height, in one block (PM16's own example:
// G43 G00 H01 Z150.), and Z goes on to where the move is or starts.
// False: refused.
function firstTraverse(x, y, z, cycle) {
  if (!xyUnknown) return true;
  // In a turned frame the clearance is the record's own height, not the
  // section's world plane.
  var c = aSection ? null : traverseZ(z), q = tip(x, y, z);
  if (aSection && has(q[2])) c = q[2] + orgZ;
  if (c === null || !has(x) || !has(y)) {
    msgOnce("traverse", "no clearance height stated (no ClearancePlane or RetractPlane) - the post will not turn the length offset on (G43 H" + pad2(tNo) + ") at an unknown height");
    return false;
  }
  if (coolant) block([coolant]);
  if (!cycle) highSpeedStart();
  block(["G00", w("X", q[0]), w("Y", q[1])]);
  block(["G00", "G43", "H" + pad2(tNo), wz(c)]);
  if (has(z) && w("Z", q[2]) !== wz(c)) block(["G00", w("Z", q[2])]);
  xyUnknown = false;
  return true;
}
// While a cycle is open the stream's own chain on the hole (at or below
// R) is the cycle's business. A rapid that leaves the hole ends it.
function onHole(p) {
  return p.Z <= cycR + 1e-6 && Math.abs(p.X - cycX) < 1e-6 && Math.abs(p.Y - cycY) < 1e-6;
}
function endCycle() {
  if (!inCycle) return;
  if (rigidOn) { block(["M28"]); rigidOn = false; }
  block(["G80"]);
  inCycle = false;
}
function chainCut() {
  seatKnown = true;
  if (!inCycle) return false;
  if (!onHole(properties)) msg("a cutting move leaves its hole inside a canned-cycle group");
  return true;
}
function onRapid() {
  startPreamble();
  var p = properties;
  compRefuse("a rapid");
  seatKnown = true;
  if (!indexFor(p, "")) return;
  if (inCycle) {
    if (aNext === null && onHole(p)) return;
    endCycle();
  }
  if (aNext !== null) { turnMove(p, true); return; }
  g94();
  if (xyUnknown) { firstTraverse(p.X, p.Y, p.Z); return; }
  // The order of the two blocks needs the start height. tip() would read a
  // missing start as a number, so each start word is asked for first.
  if (!has(p.StartZ) || (aSection && !has(p.StartY))) {
    msgOnce("rapidStart", "a rapid from an unknown height - refused: the post cannot tell if Z must move before X and Y");
    return;
  }
  var t = tipWords(p.X, p.Y, p.Z), f = tipWords(p.StartX, p.StartY, p.StartZ);
  if (!has(p.StartX) || !has(p.StartY)) f[0] = f[1] = "";
  var xy = ["G00", t[0], t[1]], z = ["G00", t[2]];
  if (!t[2] || t[2] === f[2]) block(xy);
  else if (t[0] === f[0] && t[1] === f[1]) block(z);
  else if (Number(t[2].substring(1)) > Number(f[2].substring(1))) { block(z); block(xy); }
  else { block(xy); block(z); }
}
function feedWord(p, what) {  // "" when refused
  if (has(p.FeedRate) && p.FeedRate > 0 && Number(ff(p.FeedRate)) > 0) return "F" + ff(p.FeedRate);
  msgOnce("feed", what + " has no feed rate - refused: the control would use its default feed parameter");
  return "";
}
function onLinear() {
  startPreamble();
  var p = properties;
  if (xyUnknown && (has(p.A) || has(p.B) || has(p.C)) && Math.abs(Number(p.A) || 0) + Math.abs(Number(p.B) || 0) + Math.abs(Number(p.C) || 0) > 1e-9) {
    aRefuse("a tilted operation" + inOp() + " that opens with a feed - its start point is in no stated frame");
    return;
  }
  if (!indexFor(p, "")) return;
  if (aNext !== null) endCycle();
  if (chainCut() || spindleStopped("feed move G01")) return;
  if (aNext !== null) { turnMove(p, false); return; }
  g94();
  var f = feedWord(p, "feed move G01");
  if (!f || !firstTraverse(p.StartX, p.StartY, p.StartZ)) return;
  var cg = compG, cd = compD;
  compG = ""; compD = "";
  // The control offsets in the active plane, so the engage block states G17.
  block([cg ? planeWord(17) : "", "G01", cg].concat(tipWords(p.X, p.Y, p.Z), [cd, f]));
}
function onCircular() {
  startPreamble();
  compRefuse("an arc");
  var fate = arcFate(arcWord, arcIncOf(fu));  // an arc whose written ends coincide is no arc block
  if (fate !== "arc") { if (fate === "linear") onLinear(); return; }
  var p = properties, g = p.CircularDirection === "CW" ? "G02" : "G03";
  if (!uprightFor(p, "an arc") || chainCut() || spindleStopped("arc move " + g)) return;
  var ax = p.CircularPlane === "XZ" ? ["X", "Z", "Y"] : (p.CircularPlane === "YZ" ? ["Y", "Z", "X"] : ["X", "Y", "Z"]);
  var pg = { XZ: 18, YZ: 19 }[p.CircularPlane] || 17;
  if (compOn && pg !== 17) {
    msg("a G" + pg + " arc while cutter compensation is engaged - the control alarms on a plane change there; cancel compensation (G40) first");
    return;
  }
  var f = feedWord(p, "arc move " + g);
  if (!f) return;
  var c = p.IJKIncrement || {};
  var from = { X: p.StartX, Y: p.StartY, Z: p.StartZ }, to = { X: p.X, Y: p.Y, Z: p.Z };
  var mid = { X: c.I, Y: c.J, Z: c.K };
  for (var i = 0; i < 2; i++) {
    if (!has(from[ax[i]]) || !has(to[ax[i]]) || !has(mid[ax[i]])) { msg("an arc with no start, end or centre in its plane - refused"); return; }
  }
  if (!firstTraverse(p.StartX, p.StartY, p.StartZ)) return;
  var full = arcWord(ax[0], from[ax[0]]) === arcWord(ax[0], to[ax[0]]) && arcWord(ax[1], from[ax[1]]) === arcWord(ax[1], to[ax[1]]);
  if (full) {
    var half = {};
    half[ax[0]] = 2 * mid[ax[0]] - from[ax[0]];
    half[ax[1]] = 2 * mid[ax[1]] - from[ax[1]];
    half[ax[2]] = has(from[ax[2]]) && has(to[ax[2]]) ? (from[ax[2]] + to[ax[2]]) / 2 : to[ax[2]];
    if (arcBlock(g, pg, ax, from, half, mid, f)) arcBlock(g, pg, ax, half, to, mid, f);
    return;
  }
  arcBlock(g, pg, ax, from, to, mid, f);
}
// One arc block. The control alarms when the end is off the circle by
// more than parameter 50048 (PM16 p. 7; 5 um in PM04), so the written
// numbers are checked here first. I J K are increments from the start.
// The machine file states another limit as controller.arc_tolerance (#9381).
var IJK = { X: "I", Y: "J", Z: "K" };
function arcLimit() { var t = Number(mch().arcTolerance); return t > 0 ? t : 0.005; }  // mm
function arcBlock(g, pg, ax, from, to, mid, f) {
  var r = [], words = [];
  function num(word) { return Number(word.substring(1)); }
  var inc = [w(IJK[ax[0]], mid[ax[0]] - from[ax[0]]), w(IJK[ax[1]], mid[ax[1]] - from[ax[1]])];
  var e = [0, 0];
  for (var i = 0; i < 2; i++) e[i] = num(arcWord(ax[i], from[ax[i]])) + num(inc[i]) - num(arcWord(ax[i], to[ax[i]]));
  r[0] = Math.sqrt(num(inc[0]) * num(inc[0]) + num(inc[1]) * num(inc[1]));
  r[1] = Math.sqrt(e[0] * e[0] + e[1] * e[1]);
  var off = Math.abs(r[0] - r[1]) * (inch ? 25.4 : 1);
  if (!(r[0] > 0) || off > arcLimit() + 1e-9) {
    msgOnce("arc", "an arc's end is " + off.toFixed(4) + " mm off its circle as written - the control alarms above " + arcLimit() + " mm (parameter 50048)");
    return false;
  }
  words = [planeWord(pg), g, wx(to.X), wy(to.Y), wz(to.Z)].concat(inc, [f]);
  block(words);
  return true;
}

// -------------------------------------------------------- canned cycles
// One block for the first hole, then a bare X Y line for each hole of the
// same cycle (PM16, the example of each cycle). G99 returns to R; the
// moves between holes are the stream's own rapids, after G80.
// Machine parameters set what a program cannot: the G73 retract (160030),
// the G83 approach (160031), the peck tapping retract (160041, 160042).
var CYCLES = { SPOT: "G81", DRILL: "G81", PECK: "G73", DEEP: "G83", TAP: "G84", BORE: "G86", BACKBORE: "G85", REAM: "G85" };
function tapHolds(feed) {  // the written F and S keep the pitch to 0.01 percent
  var got = Number(fn(feed)) * (inch ? 25.4 : 1) / Math.round(sRpm), want = feed / sRpm;
  if (sRpm > 0 && Math.abs(got - want) / want <= 1e-4) return true;
  msg("canned cycle G84 (tap) feed " + feed + " mm/min at " + sRpm + " rpm posts as F" + fu(feed) + " S" + ni(sRpm) +
    " - refused: the written pitch differs by more than 0.01 percent");
  return false;
}
// The tool must stand over the hole at R when the cycle is read.
function cycleSeat(p) {
  if (!seatKnown) return true;
  var over = has(p.StartX) && has(p.StartY) && Math.abs(p.StartX - p.X) < 1e-6 && Math.abs(p.StartY - p.Y) < 1e-6;
  var at = has(p.StartZ) ? p.StartZ : null;
  if (over && at !== null && Math.abs(at - p.R) <= 1e-6) return true;
  endCycle();
  if (!over) {
    if (!has(hopZ)) {
      msg("a canned cycle is read away from its hole with no rapid to it, and the section states no RetractPlane to traverse at");
      return false;
    }
    var top = Math.max(hopZ, p.R);
    if (at === null || at < top - 1e-6) { block(["G00", wz(top)]); at = top; }
    block(["G00", wx(p.X), wy(p.Y)]);
    if (at <= p.R + 1e-6) return true;
  }
  block(["G00", wz(p.R)]);
  return true;
}
function onCycle() {
  startPreamble();
  compRefuse("a canned cycle");
  restorePlane();
  var p = properties, kind = p.CycleType, g = CYCLES[kind];
  if (!uprightFor(p, "a canned cycle")) return;
  if (!g) { msg("canned cycle " + kind + " is not known to this post - refused, not posted as another cycle"); return; }
  var dwell = has(p.P) && p.P > 0, ms = dwell ? Math.round(p.P * 1000) : 0;  // P is whole milliseconds
  if (dwell && (kind === "SPOT" || kind === "DRILL")) g = "G82";
  if (dwell && kind === "BACKBORE") g = "G89";
  if (dwell && (g !== "G82" && g !== "G89" || ms < 1)) {
    msg("canned cycle " + g + " dwell is not supported by this post - a " + p.P + " s dwell is refused, not dropped; set the dwell to 0");
    return;
  }
  if (!(has(p.FeedRate) && p.FeedRate > 0)) {
    msg("canned cycle " + g + " has no feed rate - refused: without F the control drills at whatever feed was last modal");
    return;
  }
  if (spindleStopped("canned cycle " + g)) return;
  // G84 and G86 start the spindle forward again themselves (PM16 p. 116, 136).
  if (spinRev && (g === "G84" || g === "G86")) { msg("canned cycle " + g + " with a reverse spindle - refused: the cycle restarts the spindle forward"); return; }
  var peck = has(p.Q) && p.Q > 0 && Number(fn(p.Q)) > 0;
  var rigid = g === "G84" && opt("rigidTapM29", false);
  if ((g === "G73" || g === "G83") && !peck) { msg("canned cycle " + g + " has no peck depth Q - refused: the control alarms without it"); return; }
  if (g === "G84") {
    if (!tapHolds(Number(p.FeedRate))) return;
    if (rigid && mch().rigidTapping === false) { msg("rigid tapping (M29) on a machine that states rigid_tapping false - refused"); return; }
    if (has(p.Q) && p.Q > 0 && !(rigid && peck)) {
      msg("canned cycle G84 (tap) with a chip-break peck - refused: it needs rigid tapping (rigidTapM29) and a peck above zero");
      return;
    }
  }
  var f = g === "G84" ? "F" + fu(p.FeedRate) : feedWord(p, "canned cycle " + g);
  highSpeedOff();
  if (!f || !firstTraverse(p.X, p.Y, p.R, true)) return;
  if (!cycleSeat(p)) return;
  var sig = [g, p.Z, p.R, p.Q, ms, f].join("|");
  if (inCycle && sig === cycleSig) block([wx(p.X), wy(p.Y)]);
  else {
    endCycle();
    if (rigid) { block(["M29", "S" + ni(sRpm)]); rigidOn = true; }
    block(["G99", g, wx(p.X), wy(p.Y), wz(p.Z), wo("R", p.R, orgZ), ms ? "P" + ms : (g === "G84" ? "P0" : ""),
      peck && (g === "G73" || g === "G83" || g === "G84") ? w("Q", p.Q) : "", f]);
    cycleSig = sig;
  }
  cycX = p.X; cycY = p.Y; cycR = p.R;
  seatKnown = true;
  inCycle = true;
}

// --------------------------------------------------------------- footer
function onClose() {
  endPreamble();
  if (linesWritten() !== homedAt) { retractZ(); aHome(); homeXY(); }
  writeEndProgramLines();
  block(["M30"]);
  writeln("%");
}
