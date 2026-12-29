// Provenance: SYIL X7 / LNC M6800 draft (#9378). CamCraft's Fanuc stream conventions,
// Advantech-LNC Milling Machine Series Programming Manual V01.02.000 (4408230009),
// SYIL X and T Series Machine Manual ed. 2.1, 26.13.3 table 33. No vendor post source.
description = "SYIL X7 / LNC M6800 (draft, XYZ, native mm or inch)";
vendor = "Camcraft";
legal = "Original clean-room work";
certificationLevel = 1;
minimumRevision = 1;
extension = "nc";
setCodePage = "utf-8";
capabilities = 1;
serves = ["mill"];
failOnWarning = true;
programUnits = "mm inch";
coolantModes = true;
millSpindleReverse = true;
declaredOptions = {
  verifiedM6800Software: {
    type: "string", title: "Verified M6800 NC software", group: "Machine", default: "",
    description: "After checking native units and resolution, Z retract, T/M06, matching H numbers and the SYIL M codes on this installation, enter its exact NC software identifier."
  },
  verifiedControlUnits: {
    type: "enum", title: "Verified control units", group: "Machine", default: "unverified",
    choices: ["unverified", "inch", "mm"],
    description: "Confirm the active unit on the control. It must match the document. The post never switches units."
  },
  verifiedParkedA: {
    type: "boolean", title: "A verified and locked at zero", group: "Machine", default: false,
    description: "For XYZ work only. Confirm A is at zero and stays locked through the program, including tool changes. No rotary or brake command is written."
  },
  verifiedReferenceZ: {
    type: "boolean", title: "Use verified first reference Z", group: "Machine", default: false,
    description: "Use G28 for Z only after homing and verifying the first Z reference as the safe tool-change position. Otherwise use the machine's G53 retract."
  }
};

var opened = false, stopped = false, active = false, posted = false, seated = false;
var op = "", offset = "", coolant = "flood", reverse = false;
var ox = 0, oy = 0, oz = 0, clear = null, stock = null;
var tool = 0, change = false, rpm = 0, feedLimit = 0;
var x = null, y = null, z = null;
var unit = 1, digits = 3, step = 0.001;

function refuse(reason) {
  if (!stopped) message("SYIL X7 LNC M6800" + (op ? " operation " + op : "") + ": " + reason);
  stopped = true;
  return false;
}
function block(line) { if (!stopped) writeln(line); }
function finite(v) { return typeof v === "number" && isFinite(v); }
function positive(v) { return finite(v) && v > 0; }
function number(v) {
  if (!finite(v) || Math.abs(v) >= 1e21) {
    refuse("invalid numeric word");
    return "";
  }
  return (v / unit).toFixed(digits).replace(/^-0(\.0+)$/, "0$1");
}
// Keep state and engine limits in mm. Compare positions as written.
function rounded(v) { return Number(number(v)) * unit; }
function onOpen() {
  // The script picker calls onOpen and onClose with no machine or records.
  // A missing cut box alone could also mean a rapid-only or partial stream.
  if (!machine.model && !machine.kind && !machine.controllerIdentity &&
      !program.numbered && !program.comment && programBounds === null &&
      !programTools.length && !programOffsets.length) return;
  openProgram();
}
function openProgram() {
  if (opened || stopped) return !stopped;
  opened = true;
  var id = machine.controllerIdentity;
  if (machine.model !== "SYIL X7" || !id || id.model !== "LNC M6800")
    return refuse("requires SYIL X7 and controller.identity.model LNC M6800");
  if (!id.nc_software || postOptions.verifiedM6800Software !== id.nc_software)
    return refuse("verify this installation and its NC software before posting");
  if (machine.kind !== "mill" || machine.spindles > 1 || machine.linearAxes.slice().sort().join("") !== "XYZ")
    return refuse("requires a single-spindle XYZ mill");
  if (machine.rotaries.length) {
    var a = machine.rotaries[0], d = a.direction || [], t = a.travel || [];
    if (postOptions.verifiedParkedA !== true || machine.rotaries.length !== 1 ||
        a.name !== "A" || d.length !== 3 || !positive(d[0]) || d[1] !== 0 || d[2] !== 0 ||
        a.turnsPart !== true || a.zeroOffset || a.parent || machine.rtcp ||
        !finite(t[0]) || !finite(t[1]) || t[0] > 0 || t[1] < 0)
      return refuse("only a verified part-turning A about +X locked at zero is supported");
  }
  // PDF p. 22: unit conversion resets coordinates and compensation. No unit switch.
  var units = postOptions.Units || "mm";
  if (postOptions.verifiedControlUnits !== units)
    return refuse("verify control units (inch or mm) and match the document");
  if (units === "inch") { unit = 25.4; digits = 4; step = unit / 10000; }
  if (machine.toolChangeMode !== "changer" || machine.toolChangeCall || !positive(machine.toolNumberMax))
    return refuse("requires a T/M06 changer and tooling.max_tool_number");
  if (postOptions.verifiedReferenceZ !== true &&
      (!finite(machine.safeRetractZ) || Math.abs(rounded(machine.safeRetractZ) - machine.safeRetractZ) > 1e-9))
    return refuse("state a machine safe_retract Z representable in the output unit");
  if (!positive(machine.spindleMax)) return refuse("missing spindle maximum");
  if (machine.spindleRanges.length) return refuse("manual spindle range changes are unsupported");
  var f = machine.linearFeeds;
  if (!f || !positive(f.X) || !positive(f.Y) || !positive(f.Z)) return refuse("state all three axis feed limits");
  // Conservative for diagonal moves and arcs too.
  feedLimit = Math.min(f.X, f.Y, f.Z);
  if (positive(machine.feedRateMax)) feedLimit = Math.min(feedLimit, machine.feedRateMax);
  if (program.numbered || program.comment)
    return refuse("numbered programs and header comments are unverified");
  block("G17 G40 G80 G90 G94");
  return true;
}

function onParameter(name, value) {
  if (!openProgram()) return;
  if (active) return refuse("parameter change within a section: " + name);
  if (name === "OperationName") op = String(value);
  if (name === "SectionMode" && value !== "3-axis") return refuse("indexed and simultaneous operations are unsupported");
  if (name === "ToolKind" && /probe/i.test(String(value))) return refuse("probe tools cannot start the spindle");
  if (name === "WorkOffset") offset = value;
  if (name === "OriginX") ox = value;
  if (name === "OriginY") oy = value;
  if (name === "OriginZ") oz = value;
  if (name === "ClearancePlane") clear = value;
  if (name === "StockZTop") stock = value;
  if (name === "Coolant") coolant = value;
  if (name === "MillSpindle") {
    if (value !== "forward" && value !== "reverse") return refuse("unknown spindle direction");
    reverse = value === "reverse";
  }
  if (name === "SpindleSpeed") rpm = value;
  if ((name === "Smoothing" && value > 0) || (name === "SetupChange" && value) ||
      (name === "AfterOperation" && value) || name === "ToolManualLoad" || name === "SurfaceSpeed")
    refuse("unsupported " + name);
}
function onToolChange(n) {
  if (!openProgram()) return;
  if (active) return refuse("tool change within a section");
  tool = n;
  change = true;
}
// Includes accuracy notes as well as WARN records. Never lose a note or
// echo free text in an unverified comment format.
function onComment() { refuse("program notes require a verified comment format"); }
function onCycle() { refuse("canned cycles and tapping are unverified"); }
function onProbe() { refuse("probing is unsupported"); }
function onRadiusCompensation() { refuse("G41/G42 requires a verified compensation table"); }
function onPartLoading() { refuse("part loading is unsupported"); }
function onPartUnloading() { refuse("part unloading is unsupported"); }
function onPartTransfer() { refuse("part transfer is unsupported"); }
function onThreadCycle() { refuse("thread cycles are unsupported"); }
function onThreadCycleEnd() { onThreadCycle(); }

function floodAvailable() {
  var count = 0;
  for (var i = 0; i < machine.coolants.length; ++i) {
    var entry = machine.coolants[i];
    if (String(entry.name).toLowerCase() === "flood") {
      if (!/^M0?8$/.test(entry.mCode)) return false;
      ++count;
    }
  }
  return count === 1;
}
function retract() {
  // 4408230009 PDF p. 54: G53 itself positions at rapid speed, regardless
  // of the preceding feed. It requires G90 and cancels G43 (also p. 44).
  block("M05");
  block("M09");
  if (postOptions.verifiedReferenceZ === true) {
    // PDF pp. 24, 44: incremental zero has no intermediate travel.
    block("G91 G28 Z" + number(0));
    block("G90");
  } else {
    block("G90 G53 Z" + number(machine.safeRetractZ));
  }
  seated = false;
}
function onSection() {
  if (!openProgram()) return;
  if (active) return refuse("nested sections");
  if (!positive(tool) || tool % 1 || tool > 400 || tool > machine.toolNumberMax)
    return refuse("T and H must fit both the tool table and H1..400");
  var speed = Math.round(rpm);
  if (!positive(rpm) || !positive(speed) || Math.min(rpm, speed) < machine.spindleMin ||
      Math.max(rpm, speed) > machine.spindleMax)
    return refuse("invalid spindle rpm or outside machine limits");
  if (!/^G5[4-9]$/.test(offset) || !finite(ox) || !finite(oy) || !finite(oz))
    return refuse("requires G54..G59 and a valid origin");
  if (!finite(clear) || !finite(stock) || rounded(clear - oz) <= rounded(stock - oz))
    return refuse("ClearancePlane must be above StockZTop");
  // Table 33: M07 is air blast. Never translate mist to that word.
  if (coolant !== "off" && (coolant !== "flood" || !floodAvailable()))
    return refuse("coolant " + coolant + " needs Off or verified Flood M08");
  if (!posted) retract();
  if (change) block("T" + tool + " M06");
  block(offset);
  block("S" + speed + (reverse ? " M04" : " M03"));
  if (coolant === "flood") block("M08");
  z = rounded(clear - oz);
  block("G00 G43 H" + tool + " Z" + number(z));
  active = posted = true;
  change = false;
}
function onSectionEnd() {
  if (!openProgram()) return;
  if (!active || !seated) return refuse("section has no positioned tool");
  if (z <= rounded(stock - oz)) return refuse("exit above stock before stopping the spindle");
  retract();
  active = false;
  clear = stock = null;
  offset = "";
  ox = oy = oz = 0;
  coolant = "flood";
  reverse = false;
  op = "";
  rpm = 0;
}
function onClose() {
  if (!opened) return;
  if (active) onSectionEnd();
  if (!posted || change) return refuse("incomplete program");
  block("M30");
}

function motion(p) {
  if (!openProgram()) return false;
  if ((p.A != null || p.B != null || p.C != null) &&
      (!machine.rotaries.length || p.A !== 0 || (p.B != null && p.B !== 0) || (p.C != null && p.C !== 0)))
    return refuse("rotary motion is unsupported");
  if (!finite(p.X) || !finite(p.Y) || !finite(p.Z)) return refuse("invalid XYZ endpoint");
  if (!active) onSection(); // legacy stream without SECTION
  return !stopped;
}
function onRapid() {
  var p = properties;
  if (!motion(p)) return;
  var nx = rounded(p.X - ox), ny = rounded(p.Y - oy), nz = rounded(p.Z - oz);
  var lateral = !seated || x !== nx || y !== ny;
  if (!seated && nz <= rounded(stock - oz)) return refuse("first rapid must end above stock");
  // Position the first point from clearance. Never replace a later
  // verified diagonal in XYZ with a different, unverified path.
  if (seated && lateral && nz !== z) return refuse("split mixed XY/Z rapid in the toolpath");
  if (lateral && z < rounded(clear - oz))
    return refuse("XY rapid below clearance. Set Retract Z to Clearance Z and regenerate.");
  if (lateral) block("G00 X" + number(nx) + " Y" + number(ny));
  if (nz !== z) block("G00 Z" + number(nz));
  x = nx; y = ny; z = nz;
  seated = true;
}
function cutting(p) {
  if (!motion(p)) return false;
  if (!seated) return refuse("first move must position by rapid");
  var f = p.FeedRate;
  if (!positive(f) || f > feedLimit || !positive(rounded(f)) || rounded(f) > feedLimit)
    return refuse("feed missing or outside the machine limit");
  return true;
}
function onLinear() {
  var p = properties;
  if (!cutting(p)) return;
  x = rounded(p.X - ox); y = rounded(p.Y - oy); z = rounded(p.Z - oz);
  block("G01 X" + number(x) + " Y" + number(y) + " Z" + number(z) + " F" + number(p.FeedRate));
}

// 4408230009 PDF p. 11: I/J are relative to the start. Compare the
// radii as posted against the installation's parameter 50048 in mm.
function arcWord(axis, v) {
  return axis + number(v - (axis === "X" ? ox : axis === "Y" ? oy : oz));
}
function arc(g, nx, ny, cx, cy, feed) {
  var i = Math.round((cx - x) / step), j = Math.round((cy - y) / step);
  var u = Math.round((cx - nx) / step), v = Math.round((cy - ny) / step);
  var start = i * i + j * j, end = u * u + v * v;
  if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || !start || !end || (x === nx && y === ny))
    return refuse("degenerate arc after rounding");
  if (start !== end && (!positive(machine.arcTolerance) ||
      Math.abs(Math.sqrt(start) - Math.sqrt(end)) > machine.arcTolerance / step))
    return refuse("unequal arc radii require a sufficient controller.arc_tolerance (parameter 50048)");
  block(g + " X" + number(nx) + " Y" + number(ny) + " I" + number(i * step) + " J" + number(j * step) + " F" + number(feed));
  x = nx; y = ny;
}
function onCircular() {
  var p = properties;
  if (!cutting(p)) return;
  if (p.CircularPlane !== "XY" || !p.IJKIncrement)
    return refuse("only planar XY arcs are verified");
  if (p.Z !== p.StartZ)
    return refuse("only planar XY arcs are verified. Helices are unsupported. If the operation offers Entry, set Entry to Ramp or Plunge and regenerate.");
  var fate = arcFate(arcWord, arcIncOf(number));
  if (fate === "linear") return onLinear();
  if (fate === "none") return;
  var g = p.CircularDirection === "CW" ? "G02" : "G03";
  var cx = x + rounded(p.IJKIncrement.I - p.StartX);
  var cy = y + rounded(p.IJKIncrement.J - p.StartY);
  var nx = rounded(p.X - ox), ny = rounded(p.Y - oy);
  if (nx === x && ny === y)
    arc(g, rounded(2 * cx - x), rounded(2 * cy - y), cx, cy, p.FeedRate);
  if (!stopped) arc(g, nx, ny, cx, cy, p.FeedRate);
}
