# 2765 - Raster cell corner arithmetic

## What was decided

`RasterGrid::cell_rect` returns `Result<Option<_>, RasterError>`. It computes each corner in `i128` and converts each result to `i64` with a checked conversion.

## Why

`RasterGrid::new` validates normal grids, but a large cell index can overflow the intermediate `i64` product before the final corner fits. `Ok(None)` remains the outside-grid result, while `Err(RasterError::OutOfRange)` names an invalid coordinate without wrapping or panicking.

## Considered and dropped

Returning a new error variant would add a second public refusal reason. The existing `OutOfRange` reason names the conversion failure without broadening the error type.

## Cost to change later

Callers must handle the existing `OutOfRange` error and the `Ok(None)` outside-grid result separately.
