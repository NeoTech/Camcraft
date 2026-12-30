// WinCNC plasma post (#9537), state DRAFTED: not run on a control.
// Provenance: the makers' public manuals only - "WinCNC Controller User's
// Guide" 3.1r5 ("3.1" below), 3.0r14, 2.6r5 and 2.5r1, and the Techno CNC
// "WinCNC Plasma User Manual" 2021 ("Techno" below). Each code has its
// manual and printed page at the place that writes it. Behaviour only, per
// this repo's Clean-Room Protocol: no vendor post script, CAM post or CAM
// output was read. The settings and the torch macros of one table were
// compared with them: a fact of that table is a setting to confirm, never a
// fixed word here. The hook contract is our engine's
// (assets/posts/AGENTS.md, docs/CNC-INTERMEDIATE.md); the structure
// follows our own tormach-plasma.cps. The code table and the decisions are
// in docs/decisions/9537-wincnc-plasma-post.md.
description = "WinCNC plasma, drafted (G20 / G22, XY motion, the table's own torch and touch-off commands)";
vendor = "Camcraft";
legal = "Original clean-room work; public documentation only";
certificationLevel = 1;
minimumRevision = 1;
extension = "tap";         // 3.1 p75, 2.5 p51: filetype=*.tap;*.nc
lineEnding = "crlf";       // a Windows control; no manual states it (decision file)
setCodePage = "utf-8";
capabilities = 1;          // reference contract: integer feature mask
serves = ["plasma"];       // #1266: this script serves a plasma table only
coolantModes = true;       // reads PARAM Coolant - to refuse every ask but Off
workOffsetIndex = true;    // reads PARAM WorkOffset as the 1-based offset number (#931)
workOffsetMax = 1;         // the local zero of the operator; see workOffsetName
programUnits = "mm inch";  // #902: writes the document's unit (postOptions.Units), G22 / G20

// WinCNC 3.1 p54 (3.0 p54): "Plasma torch height operation uses macros that
// are defined in WinCNC", normally called with user-defined M codes. The
// macros are in the CNC.MAC file of the table (3.1 p112), so no public
// manual gives them. Each one is a setting that the user confirms; an
// unset one refuses the program. A line of that file also replaces a
// built-in command of the same name (3.1 p112).
declaredOptions = {
  torchOnCommand: { type: "string", title: "Torch on command", group: "Torch", description: "The command that fires the torch on this table: L38, or its macro (M and a number). If the table has a macro, write the macro: it can also touch the plate and keep the torch off in a dry run, and L38 does not. Read it in the table's manual or its CNC.MAC file. If that file has a line that starts with L38=, L38 runs the macro on that line and not the built-in torch on. Empty refuses the program", default: "" },
  torchOffCommand: { type: "string", title: "Torch off command", group: "Torch", description: "The command that puts the torch out on this table: L39, or its macro (M and a number). If the CNC.MAC file has a line that starts with L39=, L39 runs the macro on that line and not the built-in torch off. Empty refuses the program", default: "" },
  // A torch on macro can run the touch-off macro itself: a program that
  // writes both touches the plate two times at each pierce.
  touchOffBy: {
    type: "enum", title: "Who touches the plate", group: "Torch",
    description: "What finds the plate before the torch fires. Open the file that the torch on macro runs: if it moves Z down to the touch input, or runs the touch-off macro, the torch on macro does it",
    choices: [
      { id: "unset", title: "Not confirmed (refuses the program)" },
      { id: "torchon", title: "The torch on macro does it" },
      { id: "program", title: "The program (it writes the touch-off command)" },
    ],
    default: "unset",
  },
  touchOffCommand: { type: "string", title: "Touch-off command", group: "Torch", description: "The macro (M and a number) that finds the plate and sets the pierce height. Only if the program does the touch-off. If the torch on macro does it, leave this empty or write none", default: "" },
  heightControl: {
    type: "enum", title: "Torch height control", group: "Torch",
    description: "What switches the height control on and off. The post writes no height control command: if a program for this table must start or end the height control itself (L36 and L37, or macros of its CNC.MAC file), leave this not confirmed",
    choices: [
      { id: "unset", title: "Not confirmed (refuses the program)" },
      { id: "control", title: "The control or its torch macros" },
    ],
    default: "unset",
  },
  torchRaise: {
    type: "enum", title: "Torch raise after a cut", group: "Torch",
    description: "What raises the torch clear of the plate after torch off and before the next rapid. The L number of the THC= line in WINCNC.INI is the distance that WinCNC raises it. The post writes no Z move",
    choices: [
      { id: "unset", title: "Not confirmed (refuses the program)" },
      { id: "control", title: "The control or its torch macros" },
    ],
    default: "unset",
  },
  pierceDelay: {
    type: "enum", title: "Pierce delay", group: "Torch",
    description: "What waits for the arc to go through the plate before the cut moves. The Config button of the Torch Height Control window shows the pierce delay of each material",
    choices: [
      { id: "unset", title: "Not confirmed (refuses the program)" },
      { id: "control", title: "The control (its THC configuration)" },
      { id: "program", title: "The program (G4 with the operation's pierce delay)" },
    ],
    default: "unset",
  },
  // The control keeps its heights "in units of measure" (3.1 p56), and its
  // default unit is inch (3.1 p59). No manual says if G22 converts them.
  metricHeights: {
    type: "enum", title: "Heights in a millimetre program", group: "Torch",
    description: "Only for a program in millimetre (G22). States that the pierce height, the cutting height and the torch raise of this table stay correct after G22. An inch program does not need it",
    choices: [
      { id: "unset", title: "Not confirmed (refuses a millimetre program)" },
      { id: "confirmed", title: "Checked at the table: correct after G22" },
    ],
    default: "unset",
  },
  resumeFrom: { type: "integer", title: "Resume from cut", group: "Recovery", description: "Post the program from this cut number on; the cuts before it are already cut (the CUT number of each contour note)", min: 1, max: 9999999, default: 1 },
  skipCuts: { type: "string", title: "Skip cuts", group: "Recovery", description: "Cut numbers and ranges that are already cut and are not posted again, for example 2,5-7", default: "" },
  confirmSkips: { type: "boolean", title: "Skipped cuts are cut through", group: "Recovery", description: "States that each cut in Skip cuts is cut through, also where the contour that encloses it is still cut", default: false },
};

// Determinism law: no timestamps, no randomness - the same stream always
// posts to the same text (golden files depend on it).

// ---------------------------------------------------------------- state
var inch = false;          // the document's unit (onOpen, #902)
var orgX = 0, orgY = 0;    // the setup's origin (OriginX/Y PARAMs)
var sectionOpen = false;   // preamble written (a legacy .cl has no SECTION)
var lit = false;           // the torch is struck (onTorchOn .. onTorchOff)
var opName = "", opKind = "", setupName = "", setupSaid = "", toolName = "";
var refused = {};          // one named refusal per key, not one per line
var resume = null;         // #4589: the cut numbers and the partial program law
var skipping = false;      // #4589: inside a torch span that the partial program skips
var pending = null;        // the rapid target the next pierce stands at
var torch = null;          // the confirmed commands (readTorch), or null
var asked = {};            // the heights and the delay that the first cut asks of the control
var fired = false;         // the program has a cut that is not skipped
var asksSaid = false;      // the section's notes for the control are written

// ------------------------------------------------------------ helpers
// The stream speaks mm and mm/min. WinCNC reads a value with no decimal
// point as an integer (3.1 p131), so each number has a decimal point.
function has(v) { return v !== null && v !== undefined && isFinite(v); }
function num(v, places) {
  var s = Number(v).toFixed(places).replace(/0+$/, "").replace(/\.$/, ".0");
  return s === "-0.0" ? "0.0" : s;
}
function fu(v) { return num(inch ? v / 25.4 : v, inch ? 4 : 3); }
function fh(v) { return fu(v) + (inch ? " IN" : " MM"); }  // a value that the operator copies: with its unit
function ff(v) { return num(inch ? v / 25.4 : v, inch ? 2 : 3); }  // #9426: three decimals in mm, so a low feed is its own value
function wo(letter, v, o) { return has(v) ? letter + fu(v - o) : ""; }
function arcWord(k, v) { return k === "Z" ? "" : wo(k, v, k === "X" ? orgX : orgY); }  // #3442: a position word as written (no Z), for arcFate
function block(words) {
  var a = [];
  for (var i = 0; i < words.length; i++) if (words[i]) a.push(words[i]);
  if (a.length > 0) writeln(a.join(" "));
}
function msg(s) { if (typeof message === "function") message(s); else writeln("[" + s + "]"); }
function refuse(key, s) {  // once per key (an operation's name rides the key)
  if (refused[key]) return;
  refused[key] = true;
  msg(s);
}
function who() { return opName ? "operation " + opName + ": " : ""; }
// Comment text. [ ] is the comment (3.1 p131, 2.5 p73), { } substitutes a
// variable (3.1 p131), ~ calls a built-in command (3.1 p112) and a control
// can skip lines on % or # (skipchars, 3.1 p90): each becomes a space.
function inert(s) {
  return commentText(s).replace(/[\[\]{}~%#]/g, " ").replace(/\s+/g, " ").trim();
}
function clean(s) {
  var t = inert(s);
  return t.length > 40 ? t.substring(0, 40).trim() : t;
}
// A line has 256 characters at most (3.1 p114).
function note(s) { block(["[" + (s.length > 200 ? s.substring(0, 200).trim() : s) + "]"]); }
function onComment(s) { note(inert(s)); }

// ------------------------------------------------- the torch commands
// L38 is torch on and L39 is torch off (3.1 p152, 3.0 p157, 2.6 p103, 2.5
// p86). Every other command is a macro of the table: M and a number. The M
// codes that WinCNC itself uses (outputs, waits, subprograms: 3.1
// p165-168) cannot be a torch command.
var BUILT_IN_M = [11, 12, 13, 14, 17, 18, 28, 29, 37, 98, 99];
// The stops and the program ends of RS-274. WinCNC has M2 and M30 only as
// macros (3.1 p112). None of them is a torch command.
var STOP_M = [0, 1, 2, 30];
function option(key) {
  var o = typeof postOptions !== "undefined" && postOptions ? postOptions[key] : undefined;
  return o === undefined || o === null ? "" : String(o).trim();
}
// The command as written, or "" with a named refusal.
function command(key, title, builtin) {
  var v = option(key).toUpperCase();
  if (builtin && v === builtin) return v;
  var m = /^M(\d{1,3})$/.exec(v);
  var ways = (builtin ? builtin + " or " : "") + "M and a number";
  if (!m) {
    refuse("cmd" + key, "the " + key + " option (" + title + ") is " + JSON.stringify(option(key)) + " - write one command, " + ways);
    return "";
  }
  var n = parseInt(m[1], 10);
  if (BUILT_IN_M.indexOf(n) >= 0) {
    refuse("cmd" + key, "the " + key + " option (" + title + ") is " + v + ", which WinCNC itself uses for its outputs, waits or subprograms - write the table's own command, " + ways);
    return "";
  }
  if (STOP_M.indexOf(n) >= 0) {
    refuse("cmd" + key, "the " + key + " option (" + title + ") is " + v + ", a program stop or a program end - the program could stop there with the torch in a wrong state; write the table's own command, " + ways);
    return "";
  }
  return "M" + n;
}
function readTorch() {
  var keys = ["torchOnCommand", "torchOffCommand", "touchOffBy", "heightControl", "torchRaise", "pierceDelay"];
  var by = option("touchOffBy"), touch = option("touchOffCommand").toLowerCase() || "none";
  var unset = [];
  for (var i = 0; i < keys.length; i++) {
    var v = option(keys[i]);
    if (v === "" || v === "unset") unset.push(declaredOptions[keys[i]].title + " (" + keys[i] + ")");
  }
  if (unset.length > 0) {
    refuse("unset", "the torch commands of this table are not confirmed - WinCNC runs the torch by macros that the maker of the table writes, so read them in the table's manual or its CNC.MAC file and set the post options: " + unset.join(", "));
    return null;
  }
  if (!inch && option("metricHeights") !== "confirmed") {
    refuse("metric", "the program is in millimetre (G22), and the heights of this table are not confirmed for it - WinCNC keeps the pierce height, the cutting height and the torch raise in its own units, and no manual says what G22 does to them, so the torch could stand at a wrong height; post in inch, or check it at the table and set the post option " + declaredOptions.metricHeights.title + " (metricHeights)");
    return null;
  }
  // The two touch-off options must agree: a second touch at each pierce,
  // or none at all, is refused and never repaired by a guess.
  if (by === "torchon" && touch !== "none") {
    refuse("twice", "the torch on macro touches the plate (option touchOffBy), and the touchOffCommand option is " + JSON.stringify(option("touchOffCommand")) + " - the table would touch the plate two times at each pierce; empty the touch-off command, or state that the program does the touch-off");
    return null;
  }
  if (by === "program" && touch === "none") {
    refuse("notouch", "the program does the touch-off (option touchOffBy), but the touchOffCommand option names no command - the torch would fire from the height that it is at; write the table's touch-off macro");
    return null;
  }
  var t = {
    on: command("torchOnCommand", "Torch on command", "L38"),
    off: command("torchOffCommand", "Torch off command", "L39"),
    touch: touch === "none" ? "none" : command("touchOffCommand", "Touch-off command", ""),
    delay: option("pierceDelay"),
  };
  if (!t.on || !t.off || !t.touch) return null;
  if (t.on === t.off || t.on === t.touch || t.off === t.touch) {
    refuse("same", "the torch on, torch off and touch-off options name the same command (" + t.on + ", " + t.off + ", " + t.touch + ") - each one needs its own");
    return null;
  }
  // L38 is torch on only; without a touch the torch fires from the height
  // it is at (3.1 p56, "Piercing Height").
  if (t.on === "L38" && t.touch === "none") {
    refuse("notouch", "the torch on command does the touch-off (option touchOffBy), but L38 does not find the plate - the torch would fire from the height that it is at; let the program do it and write the table's touch-off macro");
    return null;
  }
  return t;
}

// ------------------------------------------------------------- machine
function machineOk() {
  var m = typeof machine !== "undefined" ? machine : null;
  var nm = (m && (m.name || m.model)) || "";
  if (!m || m.kind !== "plasma") {
    var why = nm
      ? nm + " is not declared a plasma machine"
      : "no machine is stated, so none is declared a plasma machine";
    refuse("kind", "the WinCNC plasma post writes torch commands only a plasma table reads - " + why);
    return false;
  }
  if (m.rotaries && m.rotaries.length > 0) {
    refuse("rotary", (nm || "the machine") + " states a rotary axis - a plasma table cuts flat sheet in X and Y, and this post writes no rotary word");
    return false;
  }
  return true;
}

// -------------------------------------------------------------- header
// G20 is inch and G22 is millimetre; G21 is CENTIMETRE and is never
// written (3.1 p138, 3.0 p145, 2.6 p93, 2.5 p77, Techno p23). G90 is
// absolute (3.1 p142), G40 is cutter compensation off (3.1 p139, 2.5 p78).
// A line has one command (3.1 p114, "Multiple Commands"). There is no %
// fence. No manual has a G91.1: I and J are relative to the current
// position in G90 and G91 (3.1 p142, 2.5 p80).
function onOpen() {
  inch = typeof postOptions !== "undefined" && postOptions.Units === "inch";
  var nm = (typeof machine !== "undefined" && (machine.name || machine.model)) || "CAMCRAFT";
  note(clean(nm));
  note("WINCNC PLASMA POST - DRAFTED - NOT RUN ON A CONTROL");
  note("DO A DRY RUN WITH THE TORCH OFF FIRST");
  note("RAISE THE TORCH AND SET THE X Y ZERO BEFORE THE START");
  note("SELECT THE MATERIAL IN THE TORCH HEIGHT CONTROL WINDOW");
  // The torch on macro decides what a dry run leaves out: the touch-off can
  // stay in. G54-G57 select a head and its offset (3.1 p140).
  note("A DRY RUN CAN STILL MOVE THE TORCH DOWN TO THE PLATE: PUT PLATE UNDER EACH PIERCE POINT");
  note("IF THE TABLE HAS A PEN OR A DRILL: SELECT THE TORCH BEFORE THE START");
  // "When disabled, 'Touch' is ignored" (3.1 p56). The saved entry also has
  // a feed rate (3.1 p55). A torch on macro can set it, but each cut after
  // it has its own F, and an F sets the feed of its axes (3.1 p131).
  note("SET PIERCING HEIGHT TO ENABLE: IF IT IS DISABLED THE CONTROL IGNORES THE TOUCH-OFF");
  note("EACH CUT STATES ITS FEED (F): COMPARE IT WITH THE FEED RATE OF THE MATERIAL");
  // #4589: a partial program says so first; a malformed resume option is refused by name.
  resume = cutResumeNew(typeof postOptions !== "undefined" ? postOptions : null);
  for (var i = 0; i < resume.errors.length; i++) refuse("resume-option" + i, resume.errors[i]);
  if (cutResumeHeader(resume)) note(cutResumeHeader(resume));
  if (machineOk()) torch = readTorch();
  // L38 is torch on (3.1 p152), and the guide names no dry run that stops it.
  if (torch && torch.on === "L38") note("L38 CAN FIRE THE TORCH IN A DRY RUN: SET THE PLASMA POWER SUPPLY TO OFF FOR IT");
  block([inch ? "G20" : "G22"]);
  block(["G90"]);
  block(["G40"]);
}

// G54-G57 are not work offsets here: they select a head and can move it to
// the current XY (3.1 p140, 2.5 p79), so they are never written. The
// program runs from the zero that the operator sets (the Set XY button,
// Techno p15; G92, 3.1 p142). The engine refuses an offset above 1.
function workOffsetName(n) { return n === 1 ? "the operator's X Y zero" : ""; }

function onParameter(name, value) {
  if (name === "WorkOffset" && value && Number(value) !== 1) {
    refuse("wcs" + value, "work offset " + value + " - this post writes no work offset: a WinCNC program runs from the X Y zero that the operator sets (offset 1)");
  } else if (name === "OriginX" && has(value)) orgX = Number(value);
  else if (name === "OriginY" && has(value)) orgY = Number(value);
  else if (name === "OperationName") opName = clean(value);
  else if (name === "OperationKind") opKind = clean(value);
  else if (name === "SetupName") setupName = clean(value);
  else if (name === "SpindleSpeed" && has(value) && Number(value) > 0) {
    refuse("rpm" + opName, who() + "states " + Math.round(Number(value)) + " rpm - a plasma torch turns no spindle");
  } else if (name === "Coolant" && String(value) !== "off") {
    refuse("coolant" + opName, who() + "asks " + value + " coolant - a plasma table has none");
  }
}

function onToolChange(number, name) { toolName = clean(name); }

// What an operation can ask that this control has no sourced word for.
function askOk() {
  var p = properties;
  if (!has(p.PlasmaKerf)) {
    refuse("op" + opName, who() + (/plasma/i.test(opKind)
      ? "the Plasma Profile path carries no plasma record (kerf, torch on and off) - regenerate it"
      : (opKind ? "a " + opKind + " operation" : "a path with no PLASMA header") +
        " is not plasma cutting - this post writes only Plasma Profile paths"));
    return false;
  }
  if (p.PlasmaEdgeStart === true) {
    refuse("edge" + opName, who() + "the path starts each cut off the plate edge, but the table touches the plate at the pierce point - there is no plate under it; clear the edge start");
    return false;
  }
  // G41 / G42 "should be used only for bit wear compensation" (3.1 p139).
  if (p.PlasmaCompensation === "control") {
    refuse("comp" + opName, who() + "asks the control to compensate the kerf, but WinCNC gives G41/G42 for wear only - set the compensation to computer");
    return false;
  }
  if (p.PlasmaFeed === "auto") {
    refuse("feed" + opName, who() + "states no cutting feed - no manual says that a WinCNC program with no F takes the feed of the THC configuration; state a feed in the operation");
    return false;
  }
  if (torch && torch.delay === "program" && !has(p.PierceDelay)) {
    refuse("delay" + opName, who() + "the program does the pierce delay (option pierceDelay), but the operation states none - state a pierce delay");
    return false;
  }
  return true;
}
var sectionOk = false;
function startPreamble() {
  if (sectionOpen) return;
  sectionOpen = true;
  sectionOk = machineOk() && askOk() && torch !== null;
  if (!sectionOk) return;
  var p = properties;
  if (setupName && setupName !== setupSaid) { note("SETUP: " + setupName); setupSaid = setupName; }
  if (opName) note("OPERATION: " + opName + (opKind ? " - " + opKind.toUpperCase() : ""));
  note((toolName ? toolName + " - " : "") + "PLASMA TORCH - KERF " + fh(p.PlasmaKerf));
}
// The THC configuration holds the pierce height, the cutting height and
// the pierce delay (3.1 p56): the program states them for the operator to
// compare and commands none of them. They stand at the first cut of the
// section that is not skipped: an operation that a partial program does not
// cut asks nothing of the operator.
function askNotes() {
  if (asksSaid) return;
  asksSaid = true;
  var p = properties;
  if (has(p.PierceHeight)) note("SET AT THE CONTROL: PIERCING HEIGHT " + fh(p.PierceHeight));
  if (has(p.CutHeight)) note("SET AT THE CONTROL: CUTTING HEIGHT " + fh(p.CutHeight));
  if (has(p.PierceDelay)) {
    note(torch.delay === "program"
      ? "THE PROGRAM DOES THE PIERCE DELAY: SET 0 AT THE CONTROL"
      : "SET AT THE CONTROL: PIERCE DELAY " + num(p.PierceDelay, 3) + " S");
  }
}
function onSection() { startPreamble(); }
function onSectionEnd() {
  sectionOpen = false; sectionOk = false; asksSaid = false;
  opName = ""; opKind = ""; pending = null;
  cutResumeSection(resume);
}

// ------------------------------------------------------------- dwell
// G4 X<seconds> (3.1 p137, 2.5 p77). A G4 with no time stops until the
// operator pushes ENTER, so a time that is not a number is refused.
function dwell(seconds, what) {
  var d = Number(seconds);
  if (!(d >= 0.001 && d <= 60)) { refuse("dwell" + what + opName, who() + what + " needs 0.001 s to 60 s - refused"); return; }
  block(["G4", "X" + num(d, 3)]);
}

// The program runs with the one material that the operator selected (3.1
// p54-56) and has no stop, so it can ask one height and one delay only: a
// later cut that states a different value would run with the first one. A
// value that no cut before it stated comes too late: the operator would
// read it after the torch has cut.
function sameAsked() {
  var p = properties;
  var now = [["pierce height", p.PierceHeight, fh], ["cutting height", p.CutHeight, fh]];
  if (torch.delay === "control") now.push(["pierce delay", p.PierceDelay, function (v) { return num(v, 3) + " s"; }]);
  for (var i = 0; i < now.length; i++) {
    if (!has(now[i][1])) continue;
    var v = now[i][2](now[i][1]), first = asked[now[i][0]];
    if (first === undefined && fired) {
      refuse("asked" + opName, who() + "states a " + now[i][0] + " of " + v + ", but an earlier cut of the program states none - the program has no stop, so the operator cannot set it between the two; state it in each operation, or post one file for each operation");
      return false;
    }
    if (first === undefined) asked[now[i][0]] = v;
    else if (first !== v) {
      refuse("asked" + opName, who() + "states a " + now[i][0] + " of " + v + ", but an earlier cut of the program states " + first + " - the control runs the whole program with one THC configuration; post one file for each operation");
      return false;
    }
  }
  return true;
}

// ----------------------------------------------------------- the torch
// Per contour: rapid to the pierce point, touch off if the program does it,
// torch on, the pierce delay if the program does it, the XY cut, torch off. The commands are
// the table's own (readTorch). The control owns each Z move.
function onTorchOn() {
  startPreamble();
  if (!sectionOk) return;
  var p = properties;
  // #4589: the cut number is unique in the program; a skipped cut writes its note only.
  var cut = cutResumeNext(resume, p.Contour, p.ContourRole, p.ParentContour);
  if (cut.error) refuse("resume" + cut.seq, who() + cut.error);
  var c = "CUT " + cut.seq + " - C" + p.Contour + " " + String(p.ContourRole || "").toUpperCase();
  if (has(p.ParentContour)) c += " IN C" + p.ParentContour;
  if (cut.skip) { note(c + " - SKIPPED AS ALREADY CUT"); skipping = true; pending = null; return; }
  if (!sameAsked()) { sectionOk = false; return; }
  askNotes();
  if (has(p.SmallHole)) c += " - SMALL HOLE " + Math.round(p.SmallHole * 100) + " PERCENT FEED";
  note(c);
  var x = has(p.StartX) ? p.StartX : (pending ? pending[0] : null);
  var y = has(p.StartY) ? p.StartY : (pending ? pending[1] : null);
  pending = null;
  if (!has(x) || !has(y)) { refuse("at" + opName, who() + "a cut with no pierce point - refused"); return; }
  block(["G0", wo("X", x, orgX), wo("Y", y, orgY)]);  // 3.1 p136
  if (torch.touch !== "none") block([torch.touch]);
  block([torch.on]);
  lit = true;
  fired = true;
  // A stated delay of 0 is no dwell.
  if (torch.delay === "program" && Number(p.PierceDelay) !== 0) dwell(p.PierceDelay, "a pierce delay");
}
function onTorchOff() {
  if (skipping) { skipping = false; return; }  // #4589: a skipped cut wrote no torch word
  if (!lit) return;
  block([torch.off]);
  lit = false;
}

// #5053: the corner rule's dwell - the lit torch stands still.
function onTorchDwell(seconds) {
  startPreamble();
  if (!sectionOk || skipping) return;
  if (!lit) { refuse("dwelldark" + opName, who() + "a torch dwell with the torch off - refused"); return; }
  dwell(seconds, "a torch dwell");
}
// There is no onMark, onThcOff, onSignalOn or onRadiusCompensation: the
// engine refuses each by name. No manual gives a mark, a THC lock for each
// version or a signal of this table.

// ------------------------------------------------------------- motions
function tilted() {
  if (!has(properties.A)) return false;
  refuse("tilt" + opName, who() + "a tilted move - a plasma table states no rotary axis");
  return true;
}
// A rapid only names where the next pierce stands; onTorchOn writes it.
function onRapid() {
  if (!tilted()) pending = [properties.X, properties.Y];
}

// F is in units a minute and must be the last word (3.1 p131). WinCNC
// stores the feed of an arc apart from the feed of a line (3.1 p131), so
// each cutting move states its own F.
function feedWord(p) {
  if (has(p.FeedRate) && p.FeedRate > 0) {
    var f = ff(p.FeedRate);
    if (Number(f) > 0) return "F" + f;
    refuse("zerofeed" + opName, who() + "a feed of " + p.FeedRate + " mm/min would be written as F" + f + ", which is no feed - state a higher cutting feed");
    return "";
  }
  refuse("nofeed" + opName, who() + "a lit move states no feed while the op states one - refused");
  return "";
}

// A cutting move: lit, flat (Z is the control's), in the XY plane.
function cutOk(p) {
  startPreamble();
  if (!sectionOk || skipping || tilted()) return false;
  if (!lit) {
    refuse("dark" + opName, who() + "a cutting move with the torch off - every plasma feed rides a TORCH ON span");
    return false;
  }
  if (has(p.StartZ) && has(p.Z) && Math.abs(p.Z - p.StartZ) > 0.0005) {
    refuse("z" + opName, who() + "a cutting move changes Z - the control owns the torch height, a plasma program cuts in X and Y only");
    return false;
  }
  return true;
}
function onLinear() {
  var p = properties;
  if (cutOk(p)) block(["G1", wo("X", p.X, orgX), wo("Y", p.Y, orgY), feedWord(p)]);  // 3.1 p136
}

// G2 / G3 X Y I J (3.1 p136-137, 2.5 p76, Techno p23). I and J are
// increments from the start (3.1 p142), unless the control file has arcs= A1
// (3.1 p64), which the first-test page tells the user to look for. Both are
// written each time: a word
// that is not there keeps its last value (3.1 p136).
function arcBlock(cw, s, e, c, f) {
  block([
    cw ? "G2" : "G3",
    wo("X", e[0], orgX), wo("Y", e[1], orgY),
    "I" + fu(c[0] - s[0]), "J" + fu(c[1] - s[1]),
    f,
  ]);
}
function onCircular() {
  var p = properties;
  if (!cutOk(p)) return;
  if (p.CircularPlane && p.CircularPlane !== "XY") {
    refuse("plane" + opName, who() + "an arc in the " + p.CircularPlane + " plane - a plasma cut is flat");
    return;
  }
  // #3442: an arc whose written ends coincide is no arc block (arcFate, PRELUDE).
  var fate = arcFate(arcWord, arcIncOf(fu));  // #3474: I J are increments from the start
  if (fate !== "arc") { if (fate === "linear") onLinear(); return; }
  var k = p.IJKIncrement || {};
  if (!has(k.I) || !has(k.J) || !has(p.StartX) || !has(p.StartY)) {
    refuse("centre" + opName, who() + "an arc with no start or centre - refused");
    return;
  }
  var cw = p.CircularDirection === "CW", f = feedWord(p);
  var s = [p.StartX, p.StartY], e = [p.X, p.Y], c = [k.I, k.J];
  // The manuals give a full circle only as an arc with no X and Y (3.1
  // p136) and do not say what equal ends do: it is written as two halves.
  if (arcWord("X", s[0]) === arcWord("X", e[0]) && arcWord("Y", s[1]) === arcWord("Y", e[1])) {
    var m = [2 * c[0] - s[0], 2 * c[1] - s[1]];
    arcBlock(cw, s, m, c, f);
    arcBlock(cw, m, e, c, f);
    return;
  }
  arcBlock(cw, s, e, c, f);
}
function onCycle() {
  refuse("cycle" + opName, who() + "a canned cycle - a plasma table drills nothing");
}

// ------------------------------------------------------------ footer
// M2 and M30 are not commands of WinCNC: they are there only as macros of
// the table (3.1 p112). The program ends at the end of the file.
function onClose() {
  var left = cutResumeEnd(resume);  // #4589: a resume option that names no cut of this program
  for (var i = 0; i < left.length; i++) refuse("resume-end" + i, left[i]);
  note("END OF PROGRAM");
}
