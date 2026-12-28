{
  "general": { "model": "ShopSabre SideKick 10", "vendor": "Camcraft", "kind": "plasma", "description": "Drafted, not checked on a machine. From the SideKick page of the ShopSabre plasma catalog (updated 3-24-20): cutting area 65 x 122 in, traversing up to 1000 in/min, cutting up to 1000 in/min (cutter dependent), X, dual Y and Z servo axes, WinCNC control. Y is the long axis: the control file of one SideKick 10 says so, and the catalog prints the same order. The soft limits of that table are X 63 and Y 123 in, not 65 and 122: compare the hilim line of your WINCNC.INI and edit the travel. The catalog states no Z travel and no Z speed, so this file states none. No stroke is stated: the plasma table check judges no span." },
  "kinematics": { "default": {
    "units": { "length": "inch", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "gantry", "name": "Y", "type": "linear", "travel": { "min": -122.0, "max": 122.0 }, "parts": [
          { "id": "carriage", "name": "X", "type": "linear", "travel": { "min": -65.0, "max": 65.0 }, "parts": [
            { "id": "lifter", "name": "Z", "type": "linear", "parts": [
              { "id": "torch", "name": "torch", "type": "head" }
            ] }
          ] }
        ] }
      ] }
    ] } },
  "controller": { "post": "WinCNC Plasma", "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_rapid_speed": 1000.0, "max_normal_speed": 1000.0 },
    "Y": { "coordinate": 1, "max_rapid_speed": 1000.0, "max_normal_speed": 1000.0 },
    "Z": { "coordinate": 2 }
  } } },
  "tooling": { "number_of_tools": 1 }
}
