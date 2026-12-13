; A hole pattern handed over back to back: the holes of one operation arrive as
; consecutive CYCLE records with no rapid between them, which is what a producer
; that leaves the positioning to the post writes. The post seats the cycle on the
; section's retract plane (40) and carries all three holes in one group, re-stating
; only what changes - the third hole's depth.
; AT is the 0-based index of the cycle's first chain move in this stream.
PARAM StartX 20
PARAM StartY 20
PARAM StartZ 50
PARAM OperationName Pattern
PARAM ToolDiameter 8
PARAM SpindleSpeed 1500
PARAM WorkOffset 1
PARAM OriginX 0
PARAM OriginY 0
PARAM OriginZ 0
PARAM ClearancePlane 50
PARAM RetractPlane 40
PARAM ToolKind Spot drill
TOOL 16 SPOT-8
SECTION
Rapid X 20000 Y 20000 Z 50000
CYCLE DRILL X 20000 Y 20000 Z 20000 R 25000 ENTRY 0 Q 0 P 500 F 100000 AT 1
Plunge X 20000 Y 20000 Z 20000 F 100000
CYCLE DRILL X 40000 Y 20000 Z 20000 R 25000 ENTRY 0 Q 0 P 500 F 100000 AT 2
Plunge X 40000 Y 20000 Z 20000 F 100000
CYCLE DRILL X 30000 Y 40000 Z 16000 R 25000 ENTRY 0 Q 0 P 500 F 100000 AT 3
Plunge X 30000 Y 40000 Z 16000 F 100000
Rapid X 30000 Y 40000 Z 50000
ENDSECTION
