## #8796 - The wide lines do their own screen-linear interpolation

**Decided:** `vs_wide` sends the distances across and along a line times the
clip w of the vertex, and `fs_wide` multiplies them by the fragment's
`clip.w` (1 / w, linear on the screen). A unit test translates each stage of
the viewport shader to GLSL ES 3.00 with naga.

**Why:** the shader had `@interpolate(linear)`. GLSL ES has no
`noperspective`, so naga refuses it for WebGL, and the browser app stopped at
start-up on each browser without WebGPU. The product gives the same value on
each backend. The build was green, because a shader is translated only when
the app starts.

**Dropped:** a second shader for WebGL only, because the two could drift
apart. Plain varyings without the correction, because the band and the caps
bend on a line that runs away from the eye. A direct `naga` dependency for
the test: wgpu exports the same naga. The test does not run on macOS, where
wgpu has no GL backend and its naga has no GLSL writer.

**Cost to change later:** low. The change is in one shader and one test file.
