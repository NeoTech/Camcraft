// Okuma OSP 3-axis milling post (OSP-P200M, OSP-P300M, OSP-E100M, OSP-U100M).
//
// Provenance (Clean-Room Protocol): original work specced strictly from public
// ISO 6983 / RS-274 standards and the #1964 Okuma OSP dialect sheet (behavior
// only; no vendor post text read, adapted, or reproduced). Manual publication
// numbers and page references below come from the #1964 dialect sheet because
// Okuma does not publicly distribute these manuals:
//   - P200M:    OSP-P200M publication ME33-018-R10
//   - E100M:    OSP-E100M publication ME33-015-R5
//   - U100M:    OSP-U100M publication ME33-012-R2
//   - P300-PB:  OSP-P300M / P300S Operator's Pocketbook, ME30-004-R1
//   - P300-AL:  OSP-P300S / P300L Alarm and Error List, LE37-006-R1
//   - 5020M-ST: OSP5020M publication ME51-021-R4 (synchronized tapping facts;
//               printed cover title unconfirmed)
//   - P300M manual cross-check (PR #10131): ME12-022-R15, ME12-031-R5,
//     ME12-014-R12, ME32-125-R17, ME33-022-R7, ME32-128-R14.
//
// Status: drafted. Not yet verified on a physical Okuma OSP control.
// Determinism law: no timestamps or randomness; identical inputs post to
// byte-identical programs.

description = "Okuma OSP (3-axis mill, OSP-P200M/P300M/E100M/U100M, G15 H, G56 H / G53, G71/M53/M54, G73/G81-G89, G284/G274)";
vendor = "Camcraft";
legal = "Original clean-room work; public ISO 6983 and Okuma OSP documentation only";
certificationLevel = 1;
minimumRevision = 1;
extension = "min";
setCodePage = "utf-8";
capabilities = 1; // bit 1 = milling

// CamCraft engine manifest flags (omits `explains` because explain.rs uses Fanuc
// G43/G49/G53 wording, and omits `probeAxisInversion` because probing is refused).
coolantModes = true;
afterModes = true;
axisInversion = true;
millSpindleReverse = true;
leftHandTapping = true;
workOffsetIndex = true;
workOffsetMax = 200; // P200M/E100M max with option (U100M caps at 100; 20 standard)
programUnits = "mm inch";
endUnits = "note"; // P200M p. 57: G20/G21 check the unit parameter, never switch it

declaredOptions = {
  control: {
    type: "enum",
    title: "OSP control variant",
    group: "Control",
    description: "Target Okuma OSP machining-center control generation (sets work-offset and H/D register limits); 'From machine' reads controller.identity.model and defaults to OSP-P200M when unstated",
    choices: [
      { id: "machine", title: "From machine (controller.identity.model, else OSP-P200M)" },
      { id: "p200m", title: "OSP-P200M (20-200 WCS, H00-H100)" },
      { id: "p300m", title: "OSP-P300M (20-200 WCS, H00-H100)" },
      { id: "e100m", title: "OSP-E100M (20-200 WCS, H00-H50)" },
      { id: "u100m", title: "OSP-U100M (20-100 WCS, H00-H50)" },
    ],
    default: "machine",
  },
  writeUnitCode: {
    type: "boolean",
    title: "Write G20/G21 unit check",
    group: "Format",
    description: "Emit G21 (mm) or G20 (inch) unit confirmation before motion (P200M p. 57)",
    default: true,
  },
  writeTapeHeader: {
    type: "boolean",
    title: "Write $NAME.MIN% tape header",
    group: "Format",
    description: "Emit $NAME.MIN% at the top and % at the end for tape/RS-232 transfer (U100M p. 16, p. 30)",
    default: false,
  },
  tapeFileName: {
    type: "string",
    title: "Tape file name stem",
    group: "Format",
    description: "Optional file name stem for $NAME.MIN% (starts with a letter, up to 16 A-Z/0-9 chars; blank uses O-number)",
    default: "",
  },
  showSequenceNumbers: {
    type: "enum",
    title: "Sequence numbers",
    group: "Format",
    description: "Where to emit N-word block numbers (0-99999, P200M p. 15, p. 17)",
    choices: [
      { id: "off", title: "Off" },
      { id: "every-block", title: "Every block" },
      { id: "tool-change", title: "On tool change" },
      { id: "op-start", title: "On operation start" },
    ],
    default: "off",
  },
  sequenceNumberStart: { type: "integer", title: "First sequence number", group: "Format", description: "Starting N number (1-99999)", min: 1, max: 99999, default: 10 },
  sequenceNumberIncrement: { type: "integer", title: "Sequence number increment", group: "Format", description: "Step between sequence numbers", min: 1, max: 10000, default: 10 },
  programEnd: {
    type: "enum",
    title: "Program end M-code",
    group: "Format",
    description: "OSP main program end code (P200M p. 13, p. 65)",
    choices: [
      { id: "M30", title: "M30 (End of tape / rewind)" },
      { id: "M02", title: "M02 (End of program)" },
    ],
    default: "M30",
  },
  optionalStop: {
    type: "boolean",
    title: "Optional stop (M01)",
    group: "Behavior",
    description: "Emit M01 before tool changes after the first operation",
    default: false,
  },
  safeRetract: {
    type: "enum",
    title: "Safe Z retract method",
    group: "Behavior",
    description: "Machine-coordinate retract after G53 length cancel (never G53 Z): G15 H0 + G00 Z uses the real machine's safe_retract Z (machine Z0 is builder-defined on OSP; set safe_retract for your machine), or G30 Pn (home-position order 0 skips moving that axis, which can leave Z low before X/Y, and G30 can move past travel limits; verify the stored home moves Z up first within limits)",
    choices: [
      { id: "G15H0", title: "G15 H0 + G00 Z (machine safe_retract)" },
      { id: "G30", title: "G30 Pn (builder stored home - check Z-first order and travel limits)" },
    ],
    default: "G15H0",
  },
  homePosition: {
    type: "integer",
    title: "Home position register (G30 Pn)",
    group: "Behavior",
    description: "Stored OSP home position index when safeRetract is G30 (1-32, P200M p. 35; home-position order 0 skips that axis and can leave Z low before X/Y, and G30 can move past travel limits - verify Z moves up first within limits)",
    min: 1,
    max: 32,
    default: 1,
  },
  sameToolGuard: {
    type: "boolean",
    title: "VTLCN same-tool guard",
    group: "Behavior",
    description: "Emit IF [VTLCN EQ <n>] NS<label> before T<n> M06 (letter-prefixed label works in Methods A and B; requires User Task 2; off in Method S; P200M p. 24, p. 200, p. 226; ME33-022-R7 p. 197)",
    default: false,
  },
  operationMethod: {
    type: "enum",
    title: "OSP operation method",
    group: "Control",
    description: "Program execution method (P200M p. 23-24); Method S alarms on IF branches",
    choices: [
      { id: "A", title: "Method A / B (branches allowed)" },
      { id: "S", title: "Method S (no branches / subprograms)" },
    ],
    default: "A",
  },
  cycleReturn: {
    type: "enum",
    title: "Fixed-cycle return level",
    group: "Cycles",
    description: "M53 returns to G71 Z clearance plane (default); M54 returns to point R (P200M p. 119, p. 129)",
    choices: [
      { id: "M53", title: "M53 (G71 Z clearance level)" },
      { id: "M54", title: "M54 (R point)" },
    ],
    default: "M53",
  },
  tapFeedMode: {
    type: "enum",
    title: "Synchronized tap feed mode",
    group: "Cycles",
    description: "G94 emits feed per minute (S x pitch); G95 emits pitch per revolution and restores G94 after G80",
    choices: [
      { id: "G94", title: "G94 (feed per minute)" },
      { id: "G95", title: "G95 (feed per revolution / pitch)" },
    ],
    default: "G94",
  },
  helicalMode: {
    type: "enum",
    title: "Helical interpolation option",
    group: "Cycles",
    description: "Native helical G02/G03 (<360 deg per block, P200M p. 52) or refuse helical moves",
    choices: [
      { id: "native", title: "Native helical G02/G03 (<360 deg)" },
      { id: "refuse", title: "Refuse helical arcs" },
    ],
    default: "native",
  },
};

// ------------------------------------------------------------ constants & limits
var EPS = 1e-6;
var MAX_BLOCK_LEN = 158;  // P200M p. 16; U100M p. 19
var MAX_N = 99999;        // P200M p. 17
var MAX_T = 9999;         // P200M p. 17, p. 64
var MAX_COORD_MM = 99999.999; // P200M p. 17
var MAX_DWELL_SEC = 99999.999; // P200M p. 53
var MIN_FEED_MM = 0.1;    // P200M p. 38: G94 0.1-24000.0 mm/min
var MAX_FEED_MM = 24000.0;
var MIN_FEED_IN = 0.01;   // P200M p. 38: G94 0.01-2400.00 in/min
var MAX_FEED_IN = 2400.0;
var MIN_FPR_MM = 0.001;   // P200M p. 38: G95 0.001-500.000 mm/rev
var MAX_FPR_MM = 500.0;
var DEFAULT_ARC_TOL_MM = 0.02; // P300-AL p. 317 (20 um standard arc radius check)

// ------------------------------------------------------------ work offset manifest
function workOffsetName(n) {
  if (typeof n !== "number" || !isFinite(n) || n !== Math.floor(n)) return "";
  if (n < 1 || n > workOffsetMax) return "";
  return "G15 H" + n;
}

// ------------------------------------------------------------ state
var inch = false;
var wcsIndex = 1;
var wcsWord = "G15 H1";
var wcsRefused = false;
var fatalRefused = false;
var feedRefused = false;
var spindleRefused = false;
var rotaryRefused = false;
var probeRefused = false;
var nRefused = false;
var safeZDone = false;
var safeZVal = null;
var blockLenRefused = false;

var activeTool = 0;   // tool currently loaded in spindle
var tNo = 0;
var toolWait = false;
var hActive = 0;      // active G56 H register (0 = cancelled via G53)
var zHome = false;    // Z stands at safe home (G53 cancelled + safe Z)

var sRpm = 0;
var spindleWait = false;
var spindleOn = false;
var spinRev = false;
var tapLeft = false;
var spinCcw = false;
var kindProbe = false;

var coolant = "";
var coolantAsk = "flood";
var tscWarned = false;
var afterAsk = "";
var setupNext = null;
var homedAt = -1;

var sectionOpen = false;
var sectionRefused = false;
var approached = false;
var secStarted = 0;

var orgX = 0, orgY = 0, orgZ = 0;
var clearZ = null;
var hopZ = null;
var curX = 0, curY = 0, curZ = 0;
var xyKnown = false, zKnown = false;
var planeG = 17;
var inG95 = false;
var wcsFlip = "";
var smoothTol = 0;
var smoothNoted = false;

var compG = "";
var compD = "";
var compOn = false;
var compNoted = false;

var inCycle = false;
var cycleUsedM53 = false;
var cycleSig = "";
var cycX = 0, cycY = 0, cycR = 0;
var seatKnown = false;
var g71Z = null;

var setupName = "", setupSaid = "", opName = "", opKind = "";
var toolName = "", toolKind = "", toolDia = 0, toolCr = 0;
var coolantOp = "";

var seqNum = 0;
var seqNextForce = false;
var usedBlockNumbers = {};
var guardLabelSeq = 0;

// ------------------------------------------------------------ option & variant helpers
function has(v) { return v !== null && v !== undefined && typeof v === "number" && isFinite(v); }
function optBool(k, def) {
  return typeof postOptions !== "undefined" && postOptions && typeof postOptions[k] === "boolean" ? postOptions[k] : def;
}
function optInt(k, def) {
  return typeof postOptions !== "undefined" && postOptions && typeof postOptions[k] === "number" && isFinite(postOptions[k]) ? Math.round(postOptions[k]) : def;
}
function optStr(k, def) {
  return typeof postOptions !== "undefined" && postOptions && typeof postOptions[k] === "string" ? postOptions[k] : def;
}
function who() { return coolantOp ? "operation " + coolantOp + ": " : ""; }
function msg(s) {
  if (typeof message === "function") message(String(s));
  else writeln("(" + toOspAscii("WARNING: " + s) + ")");
}
function refuse(s) { msg(who() + s); }

function modelVariantFromIdentity() {
  var id = (typeof machine !== "undefined" && machine) ? machine.controllerIdentity : null;
  if (!id || !id.model) return null;
  var m = String(id.model).toUpperCase();
  if (m.indexOf("P500") >= 0) return "p500";
  if (m.indexOf("U100M") >= 0 || m.indexOf("U100") >= 0) return "u100m";
  if (m.indexOf("E100M") >= 0 || m.indexOf("E100") >= 0) return "e100m";
  if (m.indexOf("P300M") >= 0 || m.indexOf("P300") >= 0) return "p300m";
  if (m.indexOf("P200M") >= 0 || m.indexOf("P200") >= 0) return "p200m";
  return null;
}

function variantTable(id) {
  if (id === "u100m") return { id: "u100m", label: "OSP-U100M", wcsStd: 20, wcsMax: 100, regStd: 50, regMax: 100 };
  if (id === "e100m") return { id: "e100m", label: "OSP-E100M", wcsStd: 20, wcsMax: 200, regStd: 50, regMax: 300 };
  if (id === "p300m") return { id: "p300m", label: "OSP-P300M", wcsStd: 20, wcsMax: 200, regStd: 100, regMax: 300 };
  if (id === "p200m") return { id: "p200m", label: "OSP-P200M", wcsStd: 20, wcsMax: 200, regStd: 100, regMax: 300 };
  return null;
}

function variantInfo() {
  var c = optStr("control", "machine").toLowerCase();
  var fromModel = modelVariantFromIdentity();
  if (fromModel === "p500") return null;
  if (c === "machine" || c === "") return variantTable(fromModel || "p200m");
  return variantTable(c);
}

// ------------------------------------------------------------ text & number formatting
// P300-PB p. 81: characters outside hex 20-5F alarm by default (no lowercase).
function toOspAscii(s) {
  var t = String(s === null || s === undefined ? "" : s);
  t = t.replace(/[()%;]/g, " ")
    .replace(/[^\x20-\x7E]/g, "?")
    .toUpperCase()
    .replace(/[^\x20-\x5F]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  return t;
}
// #1964: 40-character uppercase comment cleaning for user names.
function clean(s) {
  var t = toOspAscii(s);
  return t.length > 40 ? t.substring(0, 40).trim() : t;
}
function inertComment(t) {
  if (!t) return "";
  if (typeof ACTIVE_COMMENT !== "undefined" && ACTIVE_COMMENT.test(t)) return "- " + t;
  return t;
}
function note(s) {
  var t = inertComment(toOspAscii(s));
  if (t) writeln("(" + t + ")");
}
// Program notes (surface bounds, etc.) preserve full length without 40-char cap (#594).
function onComment(s) {
  var t = inertComment(toOspAscii(typeof commentText === "function" ? commentText(s) : s));
  if (t) writeln("(" + t + ")");
}

function trimNum(s) {
  if (s.indexOf(".") >= 0) s = s.replace(/0+$/, "").replace(/\.$/, "");
  return s === "-0" ? "0" : s;
}
// P200M p. 30-31 (um/mm mode) & p. 39 (F1-digit trap): every length, feed,
// and dwell word carries a decimal point.
function pt(s) { return s.indexOf(".") >= 0 ? s : s + "."; }
function fn(v) {
  if (!has(v)) return "0";
  return trimNum(Number(inch ? v / 25.4 : v).toFixed(inch ? 4 : 3));
}
function fu(v) { return pt(fn(v)); }
function ni(v) { return has(v) ? String(Math.round(v)) : "0"; }

function checkCoordRange(letter, mmVal) {
  if (!has(mmVal)) return true;
  if (Math.abs(mmVal) > MAX_COORD_MM + EPS) {
    refuse("coordinate " + letter + fn(mmVal) + " exceeds Okuma OSP +/-99999.999 mm range (P200M p. 17)");
    feedRefused = true;
    return false;
  }
  return true;
}
function wo(letter, v, o) {
  if (!has(v)) return "";
  var rel = Number(v) - o;
  if (!checkCoordRange(letter, rel)) return "";
  return letter + fu(rel);
}
function w(letter, v) {
  if (!has(v)) return "";
  if (!checkCoordRange(letter, Number(v))) return "";
  return letter + fu(v);
}
function arcWord(k, v) { return wo(k, v, k === "X" ? orgX : (k === "Y" ? orgY : orgZ)); }

// P200M p. 38: G94 feed range 0.1-24000.0 mm/min (0.01-2400.00 in/min).
// #9426: mm feed keeps three decimals so low feeds never round to F0.
function ff(v) {
  if (!(has(v) && v > 0)) {
    refuse("feed rate " + v + " mm/min is not positive");
    feedRefused = true;
    return "";
  }
  var valMm = Number(v);
  if (typeof machine !== "undefined" && machine && has(machine.feedRateMax) && machine.feedRateMax > 0 && valMm > machine.feedRateMax + EPS) {
    refuse("feed rate " + trimNum(valMm.toFixed(3)) + " mm/min exceeds machine maximum " + trimNum(Number(machine.feedRateMax).toFixed(3)) + " mm/min (P200M p. 38)");
    feedRefused = true;
    return "";
  }
  if (inch) {
    var valIn = valMm / 25.4;
    if (valIn < MIN_FEED_IN - 1e-9 || valIn > MAX_FEED_IN + 1e-9) {
      refuse("feed rate " + trimNum(valIn.toFixed(4)) + " in/min is outside Okuma OSP G94 range 0.01-2400.00 in/min (P200M p. 38)");
      feedRefused = true;
      return "";
    }
    return pt(trimNum(valIn.toFixed(2)));
  }
  if (valMm < MIN_FEED_MM - 1e-9 || valMm > MAX_FEED_MM + 1e-9) {
    refuse("feed rate " + trimNum(valMm.toFixed(3)) + " mm/min is outside Okuma OSP G94 range 0.1-24000.0 mm/min (P200M p. 38)");
    feedRefused = true;
    return "";
  }
  return pt(trimNum(valMm.toFixed(3)));
}
function fw(v) {
  if (v === null || v === undefined) return "";
  var f = ff(v);
  return f ? "F" + f : null;
}
function ffRev(pitchMm) {
  if (!(has(pitchMm) && pitchMm > 0)) {
    refuse("tap pitch " + pitchMm + " mm/rev is not positive");
    feedRefused = true;
    return "";
  }
  if (pitchMm < MIN_FPR_MM - 1e-9 || pitchMm > MAX_FPR_MM + 1e-9) {
    refuse("tap pitch " + trimNum(pitchMm.toFixed(4)) + " mm/rev is outside Okuma OSP G95 range 0.001-500.000 mm/rev (P200M p. 38)");
    feedRefused = true;
    return "";
  }
  var s = trimNum(Number(inch ? pitchMm / 25.4 : pitchMm).toFixed(4));
  if (!(Number(s) > 0)) {
    refuse("tap pitch " + pitchMm + " mm/rev is below output resolution");
    feedRefused = true;
    return "";
  }
  return pt(s);
}
function formatDwell(sec) {
  var s = Number(sec);
  if (!(has(s) && s > 0)) {
    refuse("dwell " + sec + " s is not positive");
    return "";
  }
  if (s > MAX_DWELL_SEC + EPS) {
    refuse("dwell " + s + " s exceeds Okuma OSP maximum 99999.999 s (P200M p. 53)");
    return "";
  }
  var txt = trimNum(s.toFixed(3));
  if (!(Number(txt) > 0)) {
    refuse("dwell " + sec + " s is below 0.001 s minimum resolution (P200M p. 17)");
    return "";
  }
  return "P" + pt(txt);
}

// Synchronized tapping G94 feed keeps 4 decimals in inch (matching fanuc.cps
// tapFeed) and 3 in mm so common UNC/UNF and metric inch taps stay <= 0.01%.
function ffTapG94(v) {
  if (!(has(v) && v > 0)) {
    refuse("feed rate " + v + " mm/min is not positive");
    feedRefused = true;
    return "";
  }
  var valMm = Number(v);
  if (typeof machine !== "undefined" && machine && has(machine.feedRateMax) && machine.feedRateMax > 0 && valMm > machine.feedRateMax + EPS) {
    refuse("feed rate " + trimNum(valMm.toFixed(3)) + " mm/min exceeds machine maximum " + trimNum(Number(machine.feedRateMax).toFixed(3)) + " mm/min (P200M p. 38)");
    feedRefused = true;
    return "";
  }
  if (inch) {
    var valIn = valMm / 25.4;
    if (valIn < MIN_FEED_IN - 1e-9 || valIn > MAX_FEED_IN + 1e-9) {
      refuse("feed rate " + trimNum(valIn.toFixed(4)) + " in/min is outside Okuma OSP G94 range 0.01-2400.00 in/min (P200M p. 38)");
      feedRefused = true;
      return "";
    }
    return pt(trimNum(valIn.toFixed(4)));
  }
  if (valMm < MIN_FEED_MM - 1e-9 || valMm > MAX_FEED_MM + 1e-9) {
    refuse("feed rate " + trimNum(valMm.toFixed(3)) + " mm/min is outside Okuma OSP G94 range 0.1-24000.0 mm/min (P200M p. 38)");
    feedRefused = true;
    return "";
  }
  return pt(trimNum(valMm.toFixed(3)));
}

function tapPitchHolds(feedMmMin, g, useG95) {
  if (!(sRpm > 0)) {
    refuse("canned cycle " + g + " (synchronized tap) with no spindle speed - refused");
    return false;
  }
  var sOut = Math.round(sRpm);
  var want = feedMmMin / sRpm;
  var got = 0;
  if (useG95) {
    var fr = ffRev(want);
    if (!fr) return false;
    got = Number(fr) * (inch ? 25.4 : 1);
  } else {
    var fm = ffTapG94(feedMmMin);
    if (!fm) return false;
    var fOut = Number(fm) * (inch ? 25.4 : 1);
    got = sOut > 0 ? fOut / sOut : 0;
  }
  var err = Math.abs(got - want) / want;
  if (err > 1e-4) {
    var hint = useG95 && inch
      ? " (switch tapFeedMode to G94 for 4-decimal inch feed/min or adjust spindle speed)"
      : " (adjust spindle speed so written feed matches pitch within 0.01%)";
    refuse("canned cycle " + g + " (synchronized tap) written pitch error " + (err * 100).toFixed(3) + "% exceeds 0.01% limit - refused" + hint);
    return false;
  }
  return true;
}

// ------------------------------------------------------------ sequence numbers & blocks
function nextSeq() {
  var inc = optInt("sequenceNumberIncrement", 10);
  if (inc <= 0) inc = 10;
  var next = seqNum;
  do {
    next = next <= 0 ? optInt("sequenceNumberStart", 10) : next + inc;
  } while (usedBlockNumbers[next]);
  seqNum = next;
  usedBlockNumbers[seqNum] = true;
  if (seqNum > MAX_N) {
    if (!nRefused) {
      nRefused = true;
      refuse("sequence number N" + seqNum + " exceeds Okuma OSP 5-digit limit N99999 (P200M p. 17)");
    }
    return "";
  }
  return "N" + seqNum;
}
// ME33-022-R7 p. 197: Method B jumps require a letter-prefixed sequence name
// (at most 4 chars after N); NS1..NS999 works in both Methods A and B and never
// collides with numeric N block numbers.
function nextGuardLabel() {
  guardLabelSeq += 1;
  if (guardLabelSeq > 999) {
    refuse("same-tool guard label exceeds Okuma OSP 4-character sequence name limit NS999 (ME33-022-R7 p. 197)");
    return "";
  }
  return "NS" + guardLabelSeq;
}
function blockWithLabel(label, words) {
  var a = [];
  for (var i = 0; i < words.length; i++) {
    if (words[i] !== "" && words[i] !== null && words[i] !== undefined) a.push(String(words[i]));
  }
  if (!a.length) return;
  var prefix = "";
  if (label) {
    prefix = label + " ";
    seqNextForce = false;
  } else {
    var mode = optStr("showSequenceNumbers", "off");
    if (mode === "every-block" || ((mode === "tool-change" || mode === "op-start") && seqNextForce)) {
      var n = nextSeq();
      prefix = n ? n + " " : "";
      seqNextForce = false;
    }
  }
  var line = prefix + a.join(" ");
  if (line.length > MAX_BLOCK_LEN) {
    if (!blockLenRefused) {
      blockLenRefused = true;
      refuse("block length " + line.length + " exceeds Okuma OSP 158-character block limit (P200M p. 16)");
    }
    return;
  }
  writeln(line);
}
function block(words) { blockWithLabel("", words); }

// ------------------------------------------------------------ machine & safety checks
function checkControllerModel() {
  var fromModel = modelVariantFromIdentity();
  if (fromModel === "p500") {
    refuse("control " + machine.controllerIdentity.model + " (OSP-P500) is not supported until its programming manual is verified");
    fatalRefused = true;
    return false;
  }
  var c = optStr("control", "machine").toLowerCase();
  if (c !== "machine" && c !== "") {
    if (!variantTable(c)) {
      refuse("control variant " + optStr("control", "") + " is not supported by okuma-osp.cps (supported: machine, p200m, p300m, e100m, u100m; OSP-P500 requires its own manual)");
      fatalRefused = true;
      return false;
    }
    if (fromModel && c !== fromModel) {
      refuse("control option " + c + " does not match machine controller.identity.model " + machine.controllerIdentity.model + " (" + fromModel + ")");
      fatalRefused = true;
      return false;
    }
  }
  return true;
}

function checkUserTask2ForGuard() {
  if (optStr("operationMethod", "A") === "S") {
    refuse("IF [VTLCN EQ ...] same-tool guard is refused in operation method S (branches alarm in method S, P200M p. 24)");
    return false;
  }
  var id = (typeof machine !== "undefined" && machine) ? machine.controllerIdentity : null;
  var opts = (id && Array.isArray(id.installed_options)) ? id.installed_options : null;
  if (!opts) {
    refuse("IF [VTLCN EQ ...] same-tool guard requires User Task 2 in machine controller.identity.installed_options (P200M p. 246; P300-AL p. 344)");
    return false;
  }
  for (var i = 0; i < opts.length; i++) {
    var norm = String(opts[i] || "").toLowerCase().replace(/[\s_-]+/g, "");
    if (norm === "usertask2" || norm === "ut2") return true;
  }
  refuse("IF [VTLCN EQ ...] same-tool guard requires User Task 2 in machine controller.identity.installed_options (P200M p. 246; P300-AL p. 344)");
  return false;
}

function checkRotary(p) {
  var hasRot = (has(p.A) && Math.abs(p.A) > EPS) || (has(p.B) && Math.abs(p.B) > EPS) || (has(p.C) && Math.abs(p.C) > EPS);
  if (hasRot) {
    if (!rotaryRefused) {
      rotaryRefused = true;
      refuse("rotary, tilted, or multi-axis motion is not supported by this 3-axis Okuma OSP post");
    }
    return true;
  }
  return false;
}

function refuseProbe(what) {
  if (!probeRefused) {
    probeRefused = true;
    refuse("probing operations are not supported by the Okuma OSP post (" + what + ")");
  }
}

function checkToolNumber(num) {
  var v = variantInfo() || { label: "OSP-P200M", regStd: 100, regMax: 300 };
  if (!(has(num) && num >= 1 && num <= MAX_T && num === Math.floor(num))) {
    refuse("tool number T" + num + " is outside Okuma OSP range 1-9999 (P200M p. 17)");
    return false;
  }
  if (typeof machine !== "undefined" && machine && has(machine.toolNumberMax) && num > machine.toolNumberMax) {
    refuse("tool number T" + num + " exceeds machine tool table maximum " + ni(machine.toolNumberMax));
    return false;
  }
  var mchMax = (typeof machine !== "undefined" && machine && has(machine.toolNumberMax)) ? Number(machine.toolNumberMax) : 0;
  var regLimit = mchMax > 0 ? Math.min(mchMax, v.regMax) : v.regStd;
  if (num > regLimit) {
    refuse("tool offset register H" + num + "/D" + num + " exceeds " + v.label + " limit " + regLimit + " (P200M p. 68, E100M p. 66, U100M p. 62)");
    return false;
  }
  return true;
}

function checkWorkOffset(idx) {
  var v = variantInfo() || { label: "OSP-P200M", wcsStd: 20, wcsMax: 200 };
  if (!(has(idx) && idx === Math.floor(idx)) || idx < 1) {
    refuse("work offset " + idx + " refused: Okuma OSP work offsets start at G15 H1 (H0 selects machine coordinates, P200M p. 56)");
    wcsRefused = true;
    return false;
  }
  if (idx > v.wcsMax) {
    refuse("work offset G15 H" + idx + " exceeds " + v.label + " maximum " + v.wcsMax + " (P200M p. 56; U100M p. 60)");
    wcsRefused = true;
    return false;
  }
  var mchMax = (typeof machine !== "undefined" && machine && has(machine.workOffsetMax)) ? Number(machine.workOffsetMax) : 0;
  if (mchMax > 0) {
    if (idx > mchMax) {
      refuse("work offset G15 H" + idx + " exceeds machine controller.work_offset_max " + ni(mchMax) + " (P200M p. 56)");
      wcsRefused = true;
      return false;
    }
  } else if (idx > v.wcsStd) {
    refuse("work offset G15 H" + idx + " requires the extended work-offset option (state controller.work_offset_max >= " + idx + " in the machine file, P200M p. 56)");
    wcsRefused = true;
    return false;
  }
  return true;
}

// Safe Z retract (linuxcnc/sinumerik safe_retract pattern + P200M p. 25, p. 35, p. 56, p. 68):
// G53 cancels tool length offset and is NOT a machine-coordinate move on Okuma OSP,
// and machine Z0 is builder-defined. Never emit `G53 Z...` and never assume 0 when
// safeRetractZ is unstated: cancel length with `G53`, then move in `G15 H0` to
// `machine.safeRetractZ` (default), or lift to clearance and move via `G30 Pn`.
// Generic VMC template detection (vmc.mch / 3axis-vmc.mch set safe_retract 0.0;
// machine Z0 is set per machine on OSP, ME33-022-R7 p. 14).
function isGenericVmcZeroSafeZ() {
  var m = typeof machine !== "undefined" ? machine : null;
  if (!m || !has(m.safeRetractZ) || Math.abs(Number(m.safeRetractZ)) > EPS) return false;
  var nm = String(m.name || m.model || "").trim().toUpperCase();
  return nm === "VMC 3-AXIS" || nm === "GENERIC 3-AXIS VMC";
}

function safeZ() {
  if (safeZDone) return safeZVal;
  safeZDone = true;
  var m = typeof machine !== "undefined" ? machine : null;
  var stated = m ? m.safeRetractZ : null;
  if (has(stated)) {
    safeZVal = Number(stated);
    return safeZVal;
  }
  var nm = (m && (m.name || m.model)) ? String(m.name || m.model).trim() : "";
  var subject = nm ? ("machine " + nm + " does not state its safe Z retract") : "no safe Z retract is stated";
  fatalRefused = true;
  msg(subject + " - Okuma OSP G53 cancels tool length only and machine Z0 is builder-defined; state the Z axis's safe_retract (machine coordinates) in your machine file or select G30 with a verified Z-first homePosition");
  return safeZVal;
}

function retractHome() {
  if (inCycle) {
    block(["G80"]);
    inCycle = false;
    spindleOn = false;
    restoreG94();
  }
  if (cycleUsedM53) {
    block(["M54"]);
    cycleUsedM53 = false;
  }
  if (optStr("safeRetract", "G15H0") === "G30" && !zHome && zKnown && has(clearZ) && curZ < clearZ - EPS) {
    // Lift to section ClearancePlane before cancelling length and calling G30 Pn
    // (G30 axis order is builder-defined, P200M p. 35).
    block(["G00", wo("Z", clearZ, orgZ)]);
    curZ = clearZ;
  }
  if (hActive !== 0) {
    block(["G53"]);
    hActive = 0;
  }
  if (zHome) return true;
  if (optStr("safeRetract", "G15H0") === "G30") {
    var p = optInt("homePosition", 1);
    if (p < 1 || p > 32) {
      refuse("G30 home position P" + p + " is outside Okuma OSP range P1-P32 (P200M p. 35)");
      return false;
    }
    block(["G30", "P" + p]);
    zHome = true;
    xyKnown = false;
    zKnown = false;
    return true;
  }
  var z = safeZ();
  if (z === null) return false;
  block(["G15", "H0"]);
  block(["G00", w("Z", z)]);
  zHome = true;
  zKnown = false;
  return true;
}

// ------------------------------------------------------------ coolant
// #1964 & P200M p. 280-281: read M-codes from machine.coolants first;
// when machine.coolants is absent/empty, use OSP documented defaults
// (Flood M08, Mist M07, Through-tool M51, Air M59, off M09).
// Note: several OSP-P300M mills use M12 for air blast (ME12-022-R15 p. 127,
// ME12-031-R5 p. 122, ME12-014-R12 p. 150); state air in machine.coolants to override.
var COOLANT_KINDS = ["flood", "mist", "air", "air-blast", "through-spindle", "through-tool"];
function normCoolant(ask) {
  return String(ask || "flood").trim().toLowerCase().replace(/[\s_]+/g, "-");
}
function coolantFor(ask) {
  if (ask === "off" || ask === "none") return "";
  var norm = normCoolant(ask);
  var want = [];
  if (!norm || norm === "flood") want = ["flood"];
  else if (norm === "mist") want = ["mist"];
  else if (norm === "through-tool" || norm === "through-spindle") want = ["through-spindle", "through-tool"];
  else if (norm === "air" || norm === "air-blast") want = ["air", "air-blast"];
  else {
    refuse("unknown coolant ask " + ask);
    return "";
  }
  var cs = (typeof machine !== "undefined" && machine && Array.isArray(machine.coolants)) ? machine.coolants : [];
  if (cs.length > 0) {
    var other = "", floodNamed = false;
    for (var i = 0; i < cs.length; i++) {
      var c = cs[i];
      var code = (typeof c === "string") ? "" : (c.mCode || "");
      var name = String((typeof c === "string") ? c : (c.name || "")).trim().toLowerCase().replace(/[\s_]+/g, "-");
      if (want.indexOf(name) >= 0) {
        if (code) return String(code).toUpperCase();
        if (name === "flood") floodNamed = true;
      }
      if (want[0] === "flood" && code && !other && COOLANT_KINDS.indexOf(name) < 0) other = String(code).toUpperCase();
    }
    if (want[0] === "flood" && (other || floodNamed)) return other;
    refuse("the machine states no " + norm + " coolant code - pick another coolant for the operation or add it to the machine");
    return "";
  }
  if (want[0] === "flood") return "M08";
  if (want[0] === "mist") return "M07";
  if (want[0] === "through-spindle") return "M51";
  if (want[0] === "air") return "M59";
  return "";
}

// ------------------------------------------------------------ planes & feed mode
function planeOf(p) {
  return p.CircularPlane === "XZ" ? 18 : (p.CircularPlane === "YZ" ? 19 : 17);
}
function planeWord(g) {
  if (g === planeG) return "";
  planeG = g;
  return "G" + g;
}
function restorePlane() {
  var pw = planeWord(17);
  if (pw) block([pw]);
}
function restoreG94() {
  if (inG95) {
    block(["G94"]);
    inG95 = false;
  }
}

// ------------------------------------------------------------ header identity
function progNo() {
  var n = typeof program !== "undefined" && program && program.number !== undefined
    ? Math.round(Number(program.number))
    : (typeof programNumber !== "undefined" ? Math.round(Number(programNumber)) : 1);
  return n;
}
function progWord() {
  var n = progNo();
  if (!(isFinite(n) && n >= 1 && n <= 9999)) {
    throw new Error("program number " + n + " is outside O0001-O9999 for Okuma OSP (P200M p. 14, p. 17)");
  }
  var s = String(n);
  while (s.length < 4) s = "0" + s;
  return "O" + s;
}
function tapeHeaderLine(oName) {
  var raw = optStr("tapeFileName", "").trim();
  var stem = raw ? raw.toUpperCase() : oName;
  if (!/^[A-Z][A-Z0-9]{0,15}$/.test(stem)) {
    refuse("tape file name stem " + raw + " is invalid: Okuma OSP requires 1-16 A-Z/0-9 characters starting with a letter (P200M p. 13; U100M p. 15)");
    return "";
  }
  return "$" + stem + ".MIN%";
}

function joinDash(parts) {
  var a = [];
  for (var i = 0; i < parts.length; i++) if (parts[i]) a.push(parts[i]);
  return a.join(" - ");
}

function invertedNotes() {
  var a = (typeof machine !== "undefined" && machine && machine.invertedAxes) || [];
  var where = { X: "LEFT", Y: "TOWARD THE FRONT", Z: "DOWN" };
  for (var i = 0; i < a.length; i++) {
    var l = String(a[i]).toUpperCase();
    note("MACHINE " + l + "+ MOVES " + (where[l] || "THE OTHER WAY") + " - INVERTED AXIS");
  }
}

function toolNote() {
  var desc = [];
  if (toolKind) desc.push(toolKind);
  if (toolDia > 0) desc.push("D" + fn(toolDia));
  if (toolCr > 0) desc.push("R" + fn(toolCr));
  note(joinDash(["T" + ni(tNo) + (toolName ? " " + toolName : ""), desc.join(" ")]));
  toolKind = ""; toolDia = 0; toolCr = 0;
}

function ensureSpindleForCut(what) {
  if (spindleOn) return true;
  if (sRpm > 0) {
    // P200M p. 120: G80 writes M05, so a cut or cycle after G80 restarts M03/M04.
    spinCcw = spinRev || tapLeft;
    block(["S" + ni(sRpm), spinCcw ? "M04" : "M03"]);
    spindleOn = true;
    spindleWait = false;
    return true;
  }
  if (!spindleRefused) {
    spindleRefused = true;
    msg(what + " with the spindle stopped - no spindle start (S.. M03) precedes it; state the operation's spindle speed");
  }
  return false;
}

function compRefuse(what) {
  if (compG) {
    refuse("cutter compensation must engage or cancel on a straight G01 move, not " + what);
    compG = ""; compD = ""; compOn = false;
  }
}

function approachPlaneZ(fallbackZ) {
  if (has(clearZ)) return has(fallbackZ) ? Math.max(clearZ, Number(fallbackZ)) : clearZ;
  if (has(hopZ)) return has(fallbackZ) ? Math.max(hopZ, Number(fallbackZ)) : hopZ;
  return has(fallbackZ) ? Number(fallbackZ) : null;
}

function ensureApproach(x, y, z, descend) {
  if (approached) return true;
  if (sectionRefused || fatalRefused || wcsRefused || feedRefused || probeRefused) return false;
  if (!has(x) || !has(y)) return false;
  var tz = approachPlaneZ(z);
  if (tz === null) {
    refuse("first X/Y traverse with no ClearancePlane, RetractPlane, or Z height stated - refused");
    feedRefused = true;
    return false;
  }
  if (!(activeTool > 0)) {
    refuse("motion requested before any tool is loaded (T.. M06)");
    feedRefused = true;
    return false;
  }
  // 1. Position XY at safe Z home (P200M p. 56: absolute G90 after G15 H).
  block(["G00", wo("X", x, orgX), wo("Y", y, orgY)]);
  curX = Number(x); curY = Number(y);
  xyKnown = true;

  // 2. Start spindle before Z approach (P200M p. 64, p. 66).
  if (!spindleOn && sRpm > 0) {
    spinCcw = spinRev || tapLeft;
    block(["S" + ni(sRpm), spinCcw ? "M04" : "M03"]);
    spindleOn = true;
    spindleWait = false;
  }

  // 3. Apply Z tool length offset with target Z in one block (P200M p. 68: G56 Z.. H..).
  block(["G00", "G56", wo("Z", tz, orgZ), "H" + ni(activeTool)]);
  hActive = activeTool;
  zHome = false;
  curZ = tz;
  zKnown = true;

  // 4. Coolant ON (single M-code per block, P200M p. 64).
  // ME12-022-R15 p. 197-198, ME12-031-R5 p. 186, ME12-014-R12 p. 276: through-spindle
  // coolant requires machine-specific cleaning air (e.g. M339 >= 15 s) before M06.
  coolant = coolantFor(coolantAsk);
  if (coolant) {
    var askNorm = normCoolant(coolantAsk);
    if ((coolant === "M51" || askNorm === "through-spindle" || askNorm === "through-tool") && !tscWarned) {
      note("WARNING " + coolant + " THROUGH-SPINDLE COOLANT - RUN CLEANING AIR SUCH AS M339 FOR 15 S BEFORE M06 TO PROTECT TAPER");
      tscWarned = true;
    }
    block([coolant]);
  }

  approached = true;
  if (descend && has(z) && Number(z) < tz - EPS) {
    block(["G00", wo("Z", z, orgZ)]);
    curZ = Number(z);
  }
  return true;
}

// ------------------------------------------------------------ lifecycle hooks
function onOpen() {
  inch = typeof postOptions !== "undefined" && postOptions && postOptions.Units === "inch";
  checkControllerModel();

  var oName = progWord();
  if (optBool("writeTapeHeader", false)) {
    var hdr = tapeHeaderLine(oName);
    if (hdr) writeln(hdr);
  }
  // P200M p. 14: program name block holds no other command.
  writeln(oName);

  var pComment = typeof program !== "undefined" && program && program.comment ? clean(program.comment) : "";
  var nm = typeof machine !== "undefined" && machine && machine.name ? clean(machine.name) : "";
  if (pComment) note(pComment);
  else if (nm) note(nm);
  if (optStr("safeRetract", "G15H0") === "G15H0" && isGenericVmcZeroSafeZ()) {
    note("WARNING GENERIC VMC SAFE_RETRACT Z0 - MACHINE ZERO IS PER MACHINE, SET REAL SAFE_RETRACT BEFORE RUNNING");
  }
  invertedNotes();

  // P200M p. 57: G20/G21 check the control's unit parameter (optional function).
  if (optBool("writeUnitCode", true)) {
    block([inch ? "G20" : "G21"]);
  } else {
    note("CHECK CONTROL UNIT PARAMETER - PROGRAM IS " + (inch ? "INCH" : "MM"));
  }
  block(["G17", "G40", "G80", "G90", "G94"]);
  planeG = 17;
  inG95 = false;
  block(["G53"]);
  hActive = 0;
  zHome = false;
}

function onParameter(name, value) {
  if (name === "SetupName") setupName = clean(value);
  else if (name === "OperationName") {
    opName = clean(value);
    coolantOp = String(value || "");
  } else if (name === "OperationKind") opKind = clean(value).toUpperCase();
  else if (name === "ToolKind") {
    toolKind = clean(value).toUpperCase();
    kindProbe = toolKind === "TOUCH PROBE";
  } else if (name === "ToolDiameter" && has(value)) toolDia = Number(value);
  else if (name === "ToolCornerRadius" && has(value)) toolCr = Number(value);
  else if (name === "WorkOffset" && value !== null && value !== undefined && value !== "") {
    var idx = Number(value);
    if (checkWorkOffset(idx)) {
      var nextIdx = Math.round(idx);
      if (nextIdx !== wcsIndex) {
        if (sectionOpen) {
          refuse("work offset changed inside an open section, with no Z retract - refused");
          wcsRefused = true;
          return;
        }
        wcsIndex = nextIdx;
        wcsWord = workOffsetName(wcsIndex);
        xyKnown = false;
        zKnown = false;
      }
    }
  } else if (name === "OriginX" && has(value)) {
    var ox = Number(value);
    if (Math.abs(ox - orgX) > EPS) {
      if (sectionOpen) {
        refuse("origin changed inside an open section, with no Z retract - refused");
        wcsRefused = true;
        return;
      }
      orgX = ox;
      xyKnown = false;
    }
  } else if (name === "OriginY" && has(value)) {
    var oy = Number(value);
    if (Math.abs(oy - orgY) > EPS) {
      if (sectionOpen) {
        refuse("origin changed inside an open section, with no Z retract - refused");
        wcsRefused = true;
        return;
      }
      orgY = oy;
      xyKnown = false;
    }
  } else if (name === "OriginZ" && has(value)) {
    var oz = Number(value);
    if (Math.abs(oz - orgZ) > EPS) {
      if (sectionOpen) {
        refuse("origin changed inside an open section, with no Z retract - refused");
        wcsRefused = true;
        return;
      }
      orgZ = oz;
      zKnown = false;
    }
  }
  else if (name === "ClearancePlane") clearZ = has(value) ? Number(value) : null;
  else if (name === "RetractPlane") hopZ = has(value) ? Number(value) : null;
  else if (name === "Coolant") coolantAsk = String(value || "flood");
  else if (name === "AfterOperation") afterAsk = String(value || "");
  else if (name === "SetupChange") setupNext = clean(value);
  else if (name === "MillSpindle") spinRev = String(value || "") === "reverse";
  else if (name === "TapHand") tapLeft = String(value || "") !== "right";
  else if (name === "WcsFlip") wcsFlip = String(value || "");
  else if (name === "Smoothing") smoothTol = Number(value) || 0;
}

function onToolChange(number, name) {
  toolName = clean(name);
  tNo = Math.round(Number(number));
  toolWait = true;
}

function onSpindleSpeed() {
  sRpm = Number(properties.SpindleSpeed) || 0;
  spindleWait = true;
  if (typeof machine !== "undefined" && machine && machine.spindleMax > 0 && sRpm > machine.spindleMax + EPS) {
    refuse("spindle speed S" + ni(sRpm) + " exceeds machine maximum " + ni(machine.spindleMax) + " rpm");
  }
  if (sRpm > 65535) {
    refuse("spindle speed S" + ni(sRpm) + " exceeds Okuma OSP maximum 65535 rpm (P200M p. 17)");
  }
}

function onRadiusCompensation(side) {
  var s = String(side || properties.Compensation || "off");
  if (s === "off") {
    compG = compOn ? "G40" : "";
    compD = "";
    compOn = false;
    return;
  }
  if (inCycle) {
    refuse("cutter compensation is not allowed inside a fixed-cycle group (P200M p. 127)");
    return;
  }
  var dNo = toolWait ? tNo : (activeTool || tNo);
  if (!checkToolNumber(dNo)) return;
  compG = (s === "left") ? "G41" : "G42";
  compD = "D" + ni(dNo);
  compOn = true;
  if (properties.CompensationType === "wear" && !compNoted) {
    note("WEAR COMP - " + compD + " HOLDS THE WEAR DELTA ONLY, NOT THE TOOL RADIUS");
    compNoted = true;
  }
}

// Slice 1 refuses probing operations cleanly by name (#1964; probing in follow-up).
function onProbe() { refuseProbe("onProbe"); }
function onProbeMove() { refuseProbe("onProbeMove"); }
function onProbeRetreat() { refuseProbe("onProbeRetreat"); }
function onProbeGuard() { refuseProbe("onProbeGuard"); }
function onProbeResult() { refuseProbe("onProbeResult"); }

function startPreamble() {
  if (sectionOpen || fatalRefused || wcsRefused || feedRefused) return;
  sectionOpen = true;
  sectionRefused = false;
  approached = false;
  seatKnown = false;
  if (kindProbe) {
    refuseProbe("touch probe tool");
    sectionRefused = true;
    return;
  }
  if (optStr("showSequenceNumbers", "off") === "op-start") seqNextForce = true;

  if (setupName && setupName !== setupSaid) {
    note("SETUP: " + setupName);
    setupSaid = setupName;
  }
  if (opName) {
    note("OPERATION: " + joinDash([opName, opKind, wcsWord]));
  }
  opName = ""; opKind = "";

  if (wcsFlip) {
    note("WCS " + wcsFlip.split("").join(" AND ") + " FLIPPED - PROGRAM MIRRORED");
  }
  if (smoothTol > 0 && !smoothNoted) {
    note("SMOOTHING NOT WRITTEN - SUPER-NURBS NOT ENABLED IN THIS SLICE");
    smoothNoted = true;
  }

  // Ensure Z is at safe home before any tool change or section start.
  if (!zHome || hActive !== 0) {
    if (!retractHome()) { sectionRefused = true; return; }
  }

  // Tool change: skip duplicate T<n> M06 for consecutive ops on the same tool.
  var postLabel = "";
  if (toolWait) {
    if (!checkToolNumber(tNo)) { toolWait = false; sectionRefused = true; return; }
    if (tNo !== activeTool) {
      if (coolant) { block(["M09"]); coolant = ""; }
      if (spindleOn) { block(["M05"]); spindleOn = false; }
      if (!retractHome()) { toolWait = false; sectionRefused = true; return; }
      if (secStarted > 0 && optBool("optionalStop", false)) {
        block(["M01"]);
        zHome = false;
      }
      toolNote();
      if (optStr("showSequenceNumbers", "off") === "tool-change") seqNextForce = true;
      if (optBool("sameToolGuard", false)) {
        if (!checkUserTask2ForGuard()) { toolWait = false; sectionRefused = true; return; }
        postLabel = nextGuardLabel();
        if (!postLabel) { toolWait = false; sectionRefused = true; return; }
        block(["IF", "[VTLCN EQ " + ni(tNo) + "]", postLabel]);
      }
      block(["T" + ni(tNo), "M06"]);
      activeTool = tNo;
      hActive = 0;
      // #9963: Z height after M06 is unconfirmed in public OSP sources; re-lift before XY.
      zHome = false;
    } else {
      toolKind = ""; toolDia = 0; toolCr = 0;
    }
    toolWait = false;
  }

  // Modal state per section: G17, G90, G94, G40, G80; re-lift if stop/M06 intervened (#9963), then G15 H<n>.
  blockWithLabel(postLabel, ["G17", "G40", "G80", "G90", "G94"]);
  planeG = 17;
  inG95 = false;
  if (!zHome) {
    if (!retractHome()) { sectionRefused = true; return; }
  }
  block([wcsWord]);
  secStarted += 1;
}

function afterOp() {
  var ask = afterAsk;
  var next = setupNext;
  afterAsk = "";
  setupNext = null;
  if (!ask && next === null) return;
  if (next !== null) {
    if (!retractHome()) return;
    if (ask === "home") homedAt = linesWritten();
    note("SETUP CHANGE - NEXT: " + (next || "UNNAMED SETUP"));
    if (ask === "optional-stop") { block(["M01"]); zHome = false; return; }
    if (ask === "stop" || ask === "home" || !ask || ask === "none") { block(["M00"]); zHome = false; return; }
  }
  if (ask === "optional-stop") { block(["M01"]); zHome = false; return; }
  if (ask === "stop") { block(["M00"]); zHome = false; return; }
  if (ask === "home") {
    if (retractHome()) homedAt = linesWritten();
    return;
  }
  refuse("unknown after-operation ask " + ask);
}

function endPreamble() {
  if (!sectionOpen) return;
  var wasApproached = approached;
  var wasRefused = sectionRefused;
  sectionOpen = false;
  approached = false;
  sectionRefused = false;
  if (probeRefused || (wasRefused && !wasApproached)) {
    coolantAsk = "flood";
    afterAsk = "";
    setupNext = null;
    spinRev = false;
    tapLeft = false;
    spinCcw = false;
    kindProbe = false;
    g71Z = null;
    smoothTol = 0;
    wcsFlip = "";
    return;
  }
  if (inCycle) {
    block(["G80"]);
    inCycle = false;
    spindleOn = false;
    restoreG94();
  }
  if (cycleUsedM53) {
    block(["M54"]);
    cycleUsedM53 = false;
  }
  restorePlane();
  if (compOn || compG) {
    refuse("cutter compensation still engaged at section end - no G40 cancel block");
    compG = ""; compD = ""; compOn = false;
  }
  compNoted = false;
  if (coolant) {
    block(["M09"]);
    coolant = "";
  }
  coolantAsk = "flood";
  block(["M05"]);
  spindleOn = false;
  spinRev = false;
  tapLeft = false;
  spinCcw = false;
  kindProbe = false;
  g71Z = null;
  smoothTol = 0;
  wcsFlip = "";
  retractHome();
  afterOp();
}

function onSection() { startPreamble(); }
function onSectionEnd() { endPreamble(); clearZ = null; hopZ = null; }

// ------------------------------------------------------------ motions
function onHole(p) {
  return Math.abs(p.X - cycX) <= EPS && Math.abs(p.Y - cycY) <= EPS && p.Z <= cycR + EPS;
}

function onRapid() {
  if (sectionRefused || fatalRefused || wcsRefused || feedRefused || probeRefused) return;
  startPreamble();
  if (sectionRefused || probeRefused || fatalRefused || wcsRefused || feedRefused) return;
  var p = properties;
  if (checkRotary(p)) return;
  compRefuse("a rapid move");
  if (compOn) {
    refuse("rapid move G00 while cutter compensation is active - cancel with G40 first");
    return;
  }
  if (inCycle) {
    if (onHole(p)) return;
    block(["G80"]);
    inCycle = false;
    spindleOn = false;
    restoreG94();
  }
  seatKnown = true;
  var wasApproached = approached;
  if (!ensureApproach(p.X, p.Y, p.Z, false)) return;
  if (!wasApproached) {
    if (has(p.Z) && Math.abs(Number(p.Z) - curZ) > EPS) {
      block(["G00", wo("Z", p.Z, orgZ)]);
      curZ = Number(p.Z);
    }
    return;
  }
  // P200M p. 38 / P300-PB p. 97: G00 is non-linear (dog-leg) by default.
  // Split combined XY + Z rapids: retract Z first when moving up, XY first when moving down.
  var dx = xyKnown && has(p.X) ? Math.abs(Number(p.X) - curX) : (has(p.X) ? Infinity : 0);
  var dy = xyKnown && has(p.Y) ? Math.abs(Number(p.Y) - curY) : (has(p.Y) ? Infinity : 0);
  var dz = zKnown && has(p.Z) ? (Number(p.Z) - curZ) : 0;
  var xyMoves = dx > EPS || dy > EPS;
  var zMoves = has(p.Z) && (!zKnown || Math.abs(dz) > EPS);
  if (xyMoves && zMoves && zKnown) {
    if (dz > EPS) {
      block(["G00", wo("Z", p.Z, orgZ)]);
      block(["G00", wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
    } else {
      block(["G00", wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
      block(["G00", wo("Z", p.Z, orgZ)]);
    }
  } else {
    var words = ["G00"];
    if (xyMoves) words.push(wo("X", p.X, orgX), wo("Y", p.Y, orgY));
    if (zMoves) words.push(wo("Z", p.Z, orgZ));
    if (words.length > 1) block(words);
  }
  if (has(p.X)) curX = Number(p.X);
  if (has(p.Y)) curY = Number(p.Y);
  if (has(p.Z)) curZ = Number(p.Z);
  xyKnown = true; zKnown = true;
}

function onLinear() {
  if (sectionRefused || fatalRefused || wcsRefused || feedRefused || probeRefused) return;
  startPreamble();
  if (sectionRefused || probeRefused || fatalRefused || wcsRefused || feedRefused) return;
  var p = properties;
  if (checkRotary(p)) return;
  if (inCycle) {
    if (!onHole(p)) refuse("cutting move leaves its hole inside a fixed-cycle group");
    return;
  }
  seatKnown = true;
  var sx = has(p.StartX) ? p.StartX : (xyKnown ? curX : p.X);
  var sy = has(p.StartY) ? p.StartY : (xyKnown ? curY : p.Y);
  var sz = has(p.StartZ) ? p.StartZ : (zKnown ? curZ : p.Z);
  if (!ensureApproach(sx, sy, sz, true)) return;
  if (!ensureSpindleForCut("feed move G01")) return;
  var f = fw(p.FeedRate);
  if (f === null) return;
  var cg = compG, cd = compD;
  compG = ""; compD = "";
  var pw = cg ? planeWord(17) : "";
  block([pw, "G01", cg, wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), cd, f]);
  if (has(p.X)) curX = Number(p.X);
  if (has(p.Y)) curY = Number(p.Y);
  if (has(p.Z)) curZ = Number(p.Z);
  xyKnown = true; zKnown = true;
}

function onCircular() {
  if (sectionRefused || fatalRefused || wcsRefused || feedRefused || probeRefused) return;
  startPreamble();
  if (sectionRefused || probeRefused || fatalRefused || wcsRefused || feedRefused) return;
  var p = properties;
  if (checkRotary(p)) return;
  compRefuse("an arc move");
  if (inCycle) {
    refuse("arc move inside a fixed-cycle group - refused");
    return;
  }
  var pg = planeOf(p);
  if (compOn && pg !== 17) {
    refuse("an " + (pg === 18 ? "XZ (G18)" : "YZ (G19)") + " arc while cutter compensation is active - cancel with G40 first");
    return;
  }
  seatKnown = true;
  var sx = has(p.StartX) ? p.StartX : (xyKnown ? curX : p.X);
  var sy = has(p.StartY) ? p.StartY : (xyKnown ? curY : p.Y);
  var sz = has(p.StartZ) ? p.StartZ : (zKnown ? curZ : p.Z);
  if (!ensureApproach(sx, sy, sz, true)) return;
  if (!ensureSpindleForCut("arc move G02/G03")) return;

  // Check helical arc rules (P200M p. 52): optional function, angle < 360 deg.
  var normalMoves = (pg === 17 && has(p.Z) && has(sz) && Math.abs(p.Z - sz) > EPS) ||
    (pg === 18 && has(p.Y) && has(sy) && Math.abs(p.Y - sy) > EPS) ||
    (pg === 19 && has(p.X) && has(sx) && Math.abs(p.X - sx) > EPS);
  if (normalMoves) {
    if (optStr("helicalMode", "native") === "refuse") {
      refuse("helical interpolation is disabled (helicalMode = refuse, P200M p. 52)");
      return;
    }
    var fullHelix = (pg === 17 && Math.abs(p.X - sx) <= EPS && Math.abs(p.Y - sy) <= EPS) ||
      (pg === 18 && Math.abs(p.X - sx) <= EPS && Math.abs(p.Z - sz) <= EPS) ||
      (pg === 19 && Math.abs(p.Y - sy) <= EPS && Math.abs(p.Z - sz) <= EPS);
    if (fullHelix) {
      refuse("helical arc of 360 degrees or more in one block is not allowed on Okuma OSP (P200M p. 52)");
      return;
    }
  }

  // Fit incremental I/J/K centres to written coordinates and check radius tolerance (#4656, P200M p. 51).
  var shape = arcShapeOf(p);
  shape.start = { X: sx, Y: sy, Z: sz };
  var unitMm = inch ? 25.4 : 1.0;
  var tolMm = (typeof machine !== "undefined" && machine && has(machine.arcTolerance) && machine.arcTolerance > 0)
    ? Number(machine.arcTolerance)
    : DEFAULT_ARC_TOL_MM;
  var fit = arcCentreFit(shape, {
    word: arcWord,
    fmt: fu,
    rel: function (k, v) { return Number(v) - (k === "X" ? orgX : (k === "Y" ? orgY : orgZ)); },
    unit: unitMm,
    step: inch ? 0.0001 : 0.001,
    tol: tolMm / unitMm,
  });
  var fate = arcFateOf(shape, arcWord, fit ? fit.inc : arcIncOf(fu));
  if (fate === "none") return;
  if (fate === "linear") {
    var fl = fw(p.FeedRate);
    if (fl === null) return;
    block(["G01", wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), fl]);
    if (has(p.X)) curX = Number(p.X);
    if (has(p.Y)) curY = Number(p.Y);
    if (has(p.Z)) curZ = Number(p.Z);
    return;
  }
  if (!fit) {
    refuse("arc move states no centre (I/J/K) - R-word arcs are not written by okuma-osp.cps");
    return;
  }
  if (!fit.ok) {
    refuse("arc start and end radii differ by " + trimNum((fit.gap * unitMm).toFixed(4)) + " mm, exceeding " + trimNum(tolMm.toFixed(4)) + " mm arc tolerance (P200M p. 51)");
    return;
  }

  var f = fw(p.FeedRate);
  if (f === null) return;
  var g = p.CircularDirection === "CW" ? "G02" : "G03";
  // P200M p. 49-50: write both plane axes and incremental I/J/K only (never R).
  var words = [planeWord(pg), g];
  if (pg === 17) {
    words.push(wo("X", p.X, orgX), wo("Y", p.Y, orgY));
    if (normalMoves) words.push(wo("Z", p.Z, orgZ));
    words.push("I" + fit.text.X, "J" + fit.text.Y);
  } else if (pg === 18) {
    words.push(wo("X", p.X, orgX), wo("Z", p.Z, orgZ));
    if (normalMoves) words.push(wo("Y", p.Y, orgY));
    words.push("I" + fit.text.X, "K" + fit.text.Z);
  } else {
    words.push(wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ));
    if (normalMoves) words.push(wo("X", p.X, orgX));
    words.push("J" + fit.text.Y, "K" + fit.text.Z);
  }
  words.push(f);
  block(words);
  if (has(p.X)) curX = Number(p.X);
  if (has(p.Y)) curY = Number(p.Y);
  if (has(p.Z)) curZ = Number(p.Z);
  xyKnown = true; zKnown = true;
}

function onDwell(seconds) {
  if (sectionRefused || fatalRefused || wcsRefused || feedRefused || probeRefused) return;
  if (inCycle) return;
  startPreamble();
  if (sectionRefused || probeRefused || fatalRefused) return;
  var pw = formatDwell(seconds);
  if (pw) block(["G04", pw]);
}

// ------------------------------------------------------------ fixed / canned cycles
// #994 / #1028 hop law: seat the tool over the hole at R via RetractPlane
// whenever prior motion left it below R or away from the hole. Under M53
// modal continuation in the same cycle group, OSP has already returned Z to
// G71 Z (>= max(hopZ, R)), so modal X Y traverses at G71 Z once hopZ is known.
function cycleSeat(p, retCode, sig) {
  if (!seatKnown) return true;
  var sx = xyKnown ? curX : (has(p.StartX) ? Number(p.StartX) : null);
  var sy = xyKnown ? curY : (has(p.StartY) ? Number(p.StartY) : null);
  var sz = zKnown ? curZ : (has(p.StartZ) ? Number(p.StartZ) : null);
  var rVal = Number(p.R);
  var away = sx === null || sy === null || Math.abs(sx - Number(p.X)) >= EPS || Math.abs(sy - Number(p.Y)) >= EPS;
  var lo = sz !== null && sz < rVal - EPS;
  var hi = sz === null || sz > rVal + EPS;

  if (inCycle && sig === cycleSig && retCode === "M53") {
    if (!away) return true;
    if (!has(hopZ)) {
      refuse("a canned cycle is read away from its hole with no rapid to it, and the section states no RetractPlane to traverse at");
      sectionRefused = true;
      return false;
    }
    if (zKnown && curZ >= Math.max(hopZ, rVal) - EPS) return true;
  }

  if (!lo && !away && !hi) return true;
  if (inCycle) {
    // P200M p. 120: G80 writes M05; mark spindle off so next cycle restarts M03/M04.
    block(["G80"]);
    inCycle = false;
    spindleOn = false;
    restoreG94();
  }
  if (away) {
    if (!has(hopZ)) {
      refuse("a canned cycle is read away from its hole with no rapid to it, and the section states no RetractPlane to traverse at");
      sectionRefused = true;
      return false;
    }
    var top = Math.max(hopZ, rVal);
    var at = sz !== null ? sz : -Infinity;
    if (at < top - EPS) {
      block(["G00", wo("Z", top, orgZ)]);
      at = top;
    }
    block(["G00", wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
    if (at > rVal + EPS) {
      block(["G00", wo("Z", rVal, orgZ)]);
    }
    curX = Number(p.X); curY = Number(p.Y); curZ = rVal;
    xyKnown = true; zKnown = true;
    return true;
  }
  if (lo || hi) {
    block(["G00", wo("Z", rVal, orgZ)]);
    curZ = rVal;
    zKnown = true;
  }
  return true;
}

function onCycle() {
  if (sectionRefused || fatalRefused || wcsRefused || feedRefused || probeRefused) return;
  startPreamble();
  if (sectionRefused || probeRefused || fatalRefused || wcsRefused || feedRefused) return;
  var p = properties;
  if (checkRotary(p)) return;
  if (compOn || compG) {
    refuse("fixed cycle is not allowed while cutter compensation is active (P200M p. 127)");
    return;
  }
  restorePlane();

  var dwellSec = has(p.P) && Number(p.P) > 0 ? Number(p.P) : 0;
  var g = "";
  if (p.CycleType === "SPOT" || p.CycleType === "DRILL") g = dwellSec > 0 ? "G82" : "G81";
  else if (p.CycleType === "PECK") g = "G73";
  else if (p.CycleType === "DEEP") g = "G83";
  else if (p.CycleType === "TAP") g = tapLeft ? "G274" : "G284";
  else if (p.CycleType === "REAM") g = dwellSec > 0 ? "G89" : "G85";
  else if (p.CycleType === "BORE") g = "G86";
  // #2360: back-bore with no dwell maps to G85 so bare G89 never uses modal P.
  else if (p.CycleType === "BACKBORE") g = dwellSec > 0 ? "G89" : "G85";
  else {
    refuse("canned cycle " + p.CycleType + " is not supported by okuma-osp.cps");
    return;
  }

  if (tapLeft && g !== "G274") {
    refuse("canned cycle " + g + " in a left-hand tap section - expected G274");
    sectionRefused = true;
    return;
  }
  // P200M p. 139: G86 restarts clockwise M03 after retract, never M04.
  if (g === "G86" && (spinRev || spinCcw)) {
    refuse("canned cycle G86 (bore) is not supported with a reverse spindle (M04): OSP G86 restarts clockwise M03 after retract (P200M p. 139)");
    sectionRefused = true;
    return;
  }
  if (g === "G284" && (spinRev || spinCcw)) {
    refuse("synchronized right-hand tapping G284 requires M03 clockwise spindle");
    sectionRefused = true;
    return;
  }
  var isTap = (g === "G284" || g === "G274");
  if (isTap && typeof machine !== "undefined" && machine && machine.rigidTapping === false) {
    refuse("synchronized tapping (" + g + ") is refused because machine states spindle.rigid_tapping: false (5020M-ST p. 282)");
    sectionRefused = true;
    return;
  }
  if ((g === "G73" || g === "G83") && !(has(p.Q) && Number(p.Q) > 0)) {
    refuse("canned cycle " + g + " requires a positive peck depth Q (P200M p. 123)");
    return;
  }
  if (!(has(p.FeedRate) && Number(p.FeedRate) > 0)) {
    refuse("canned cycle " + g + " has no positive feed rate");
    return;
  }
  var dwellWord = "";
  if (dwellSec > 0) {
    dwellWord = formatDwell(dwellSec);
    if (!dwellWord) return;
  }

  var useG95 = isTap && optStr("tapFeedMode", "G94") === "G95";
  if (isTap && !tapPitchHolds(p.FeedRate, g, useG95)) return;

  var fWord = useG95 ? ("F" + ffRev(p.FeedRate / sRpm)) : (isTap ? ("F" + ffTapG94(p.FeedRate)) : fw(p.FeedRate));
  if (!fWord) return;

  var retCode = optStr("cycleReturn", "M53") === "M54" ? "M54" : "M53";
  var retPlane = Number(p.R);
  if (has(clearZ) && clearZ > retPlane) retPlane = clearZ;
  if (has(hopZ) && hopZ > retPlane) retPlane = hopZ;

  var sig = g + "|" + p.Z + "|" + p.R + "|" + (p.Q || 0) + "|" + dwellSec + "|" + retCode + "|" + useG95 + "|" + retPlane;

  if (!ensureApproach(p.X, p.Y, p.R, false)) return;
  if (!cycleSeat(p, retCode, sig)) return;

  if (inCycle && sig === cycleSig) {
    block([wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
  } else {
    if (inCycle) {
      // P200M p. 120: G80 writes M05; mark spindle off so next cycle restarts M03/M04.
      block(["G80"]);
      inCycle = false;
      spindleOn = false;
      restoreG94();
    }
    if (!ensureSpindleForCut("canned cycle " + g)) return;
    if (g === "G284" && (spinRev || spinCcw)) {
      refuse("synchronized right-hand tapping G284 requires M03 clockwise spindle");
      return;
    }
    if (g === "G274" && !spinCcw) {
      refuse("synchronized left-hand tapping G274 requires M04 counter-clockwise spindle");
      return;
    }
    if (useG95 && !inG95) {
      block(["G95"]);
      inG95 = true;
    }
    // P200M p. 129 & P300-PB p. 32: write G71 Z before M53 in each cycle group.
    if (retCode === "M53") {
      block(["G71", wo("Z", retPlane, orgZ)]);
      g71Z = retPlane;
      cycleUsedM53 = true;
    }
    var words = [g, wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), wo("R", p.R, orgZ)];
    if ((g === "G73" || g === "G83") && has(p.Q) && Number(p.Q) > 0) {
      words.push(w("Q", p.Q));
    }
    if (dwellWord) {
      words.push(dwellWord);
    }
    words.push(fWord, retCode);
    block(words);
    cycleSig = sig;
  }
  cycX = Number(p.X); cycY = Number(p.Y); cycR = Number(p.R);
  curX = cycX; curY = cycY;
  curZ = retCode === "M53" ? retPlane : cycR;
  xyKnown = true; zKnown = true;
  seatKnown = true;
  inCycle = true;
}

function onClose() {
  endPreamble();
  if (!probeRefused && !fatalRefused && secStarted > 0 && homedAt !== linesWritten()) {
    retractHome();
  }
  var wantEnd = typeof postOptions !== "undefined" && postOptions ? postOptions.EndUnits : undefined;
  if ((wantEnd === "inch" && !inch) || (wantEnd === "mm" && inch)) {
    note("END UNITS NOT WRITTEN - G20/G21 ARE UNIT CHECKS ON OKUMA OSP");
  }
  var endCode = optStr("programEnd", "M30") === "M02" ? "M02" : "M30";
  block([endCode]);
  if (optBool("writeTapeHeader", false)) {
    writeln("%");
  }
}
