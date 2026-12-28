{
  "general": { "model": "GENERIC VMC 1270", "vendor": "Camcraft", "kind": "mill",
    "description": "Clean-room generic 3-axis VMC for the simulator machine model (#9069). No vendor machine: every figure is the author's own choice, from the parametric source assets/machines/generic-vmc/generic-vmc.sc (provenance in assets/machines/generic-vmc/README.md). Stroke: each linear slide is as long as its travel in that model, so a program may span no more than it in one set-up. Only public conventions were used: RS-274/ISO 841 axis lettering and the moving-table VMC architecture." },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "saddle", "name": "Y", "type": "linear",
          "travel": { "min": -508.0, "max": 508.0 }, "stroke": 508.0, "parts": [
          { "id": "table", "name": "X", "type": "linear",
            "travel": { "min": -1270.0, "max": 1270.0 }, "stroke": 1270.0 }
        ] },
        { "id": "zhead", "name": "Z", "type": "linear",
          "travel": { "min": -635.0, "max": 635.0 }, "stroke": 635.0, "safe_retract": 0.0, "parts": [
          { "id": "head", "name": "head", "type": "head",
            "spindle": { "min_speed": 100.0, "max_speed": 12000.0, "power": 15.0,
                         "body_diameter": 230.0, "body_length": 200.0 },
            "tool_station": { "max_tool_length": 300.0, "max_tool_diameter": 100.0,
              "coolants": [
                { "name": "Flood", "mCode": "M8" },
                { "name": "Mist", "mCode": "M7" }
              ] } }
        ] }
      ] }
    ],
    "urdf": {
      "file": "generic-vmc/generic-vmc.urdf",
      "root_frame": { "rpy": [0, 0, 180] },
      "joints": {
        "X": { "joint": "x_table", "sign": 1, "zero": 635.0 },
        "Y": { "joint": "y_saddle", "sign": 1, "zero": 254.0 },
        "Z": "z_head"
      },
      "tool_link": "spindle",
      "table_link": "table"
    }
  } },
  "controller": { "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 5000.0, "max_rapid_speed": 6000.0 },
    "Y": { "coordinate": 1, "max_normal_speed": 5000.0, "max_rapid_speed": 6000.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 3000.0, "max_rapid_speed": 4000.0 }
  } } },
  "tooling": { "number_of_tools": 20, "spindle_mount": "BT40" }
}
