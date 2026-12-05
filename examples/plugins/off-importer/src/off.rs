//! The reader of OFF (Object File Format) mesh text: the `OFF` keyword (or `COFF`, `NOFF`, `CNOFF` for
//! vertex colours and normals), the vertex, face and edge counts, the vertices, then the polygon faces,
//! each fan-triangulated. `#` starts a comment to the end of the line. Colours and normals are not part of
//! an STL model: the reader counts them, so that the loss report can say what was dropped.
//! Provenance: the public description of the OFF format (Geomview's OFF file format documentation).
//! Written fresh for CamCraft; no other source.

/// A triangle mesh read from an OFF file.
#[derive(Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<[f64; 3]>,
    /// Vertex indices of each triangle, after the fan triangulation.
    pub triangles: Vec<[usize; 3]>,
    /// Faces that had more than three vertices (they became more than one triangle).
    pub polygons: usize,
    /// Vertices with a colour (COFF), with a normal (NOFF), and faces with a colour.
    pub vertex_colours: usize,
    pub vertex_normals: usize,
    pub face_colours: usize,
}

/// Why an OFF text is refused: the field (`header`, `vertices[3]`, `faces[2]`) and the reason.
#[derive(Debug, PartialEq)]
pub struct Refusal {
    pub field: String,
    pub reason: String,
}

fn refuse(field: impl Into<String>, reason: impl Into<String>) -> Refusal {
    Refusal { field: field.into(), reason: reason.into() }
}

/// The most vertices or faces of one file: far above a model that CamCraft machines, far below the
/// memory limit of the plugin.
pub const MAX_COUNT: usize = 5_000_000;

/// Reads `text` as OFF, with each coordinate multiplied by `scale`.
pub fn read(text: &str, scale: f64) -> Result<Mesh, Refusal> {
    let mut lines = text
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty());
    let first = lines.next().ok_or_else(|| refuse("header", "the file is empty"))?;
    let mut words = first.split_whitespace();
    let keyword = words.next().unwrap_or("");
    let (colours, normals) = match keyword {
        "OFF" => (false, false),
        "COFF" => (true, false),
        "NOFF" => (false, true),
        "CNOFF" => (true, true),
        other => return Err(refuse("header", format!("`{other}` is not an OFF keyword (OFF, COFF, NOFF, CNOFF)"))),
    };
    // The counts can follow the keyword on its line, or be the next line.
    let rest: Vec<&str> = words.collect();
    let counts_line = if rest.is_empty() { lines.next().unwrap_or("") } else { "" };
    let counts: Vec<&str> = if rest.is_empty() { counts_line.split_whitespace().collect() } else { rest };
    let [nv, nf] = match counts.as_slice() {
        [v, f] | [v, f, _] => [count(v, "vertex count")?, count(f, "face count")?],
        _ => return Err(refuse("counts", "the line after OFF must give the vertex, face and edge counts")),
    };
    let mut mesh = Mesh::default();
    let per_vertex = 3 + if normals { 3 } else { 0 };
    for i in 0..nv {
        let field = format!("vertices[{i}]");
        let line = lines.next().ok_or_else(|| refuse(&field, format!("the file ends after {i} of {nv} vertices")))?;
        let numbers = numbers(line, &field)?;
        if numbers.len() < per_vertex {
            return Err(refuse(field, format!("a vertex needs {per_vertex} numbers, the line has {}", numbers.len())));
        }
        let p = [numbers[0] * scale, numbers[1] * scale, numbers[2] * scale];
        if !p.iter().all(|c| c.is_finite()) {
            return Err(refuse(field, "a coordinate is not a finite number"));
        }
        mesh.vertices.push(p);
        mesh.vertex_normals += usize::from(normals);
        mesh.vertex_colours += usize::from(colours && numbers.len() > per_vertex);
    }
    for i in 0..nf {
        let field = format!("faces[{i}]");
        let line = lines.next().ok_or_else(|| refuse(&field, format!("the file ends after {i} of {nf} faces")))?;
        face(&mut mesh, line, &field, nv)?;
    }
    Ok(mesh)
}

/// One face: its vertex count, the indices, then an optional colour. Fan-triangulated from vertex 0.
fn face(mesh: &mut Mesh, line: &str, field: &str, nv: usize) -> Result<(), Refusal> {
    let mut words = line.split_whitespace();
    let n = count(words.next().unwrap_or(""), field)?;
    if n < 3 {
        return Err(refuse(field, format!("a face needs at least 3 vertices, it has {n}")));
    }
    let mut ids = Vec::with_capacity(n);
    for _ in 0..n {
        let word = words.next().ok_or_else(|| refuse(field, format!("the face lists fewer than {n} vertices")))?;
        let id = count(word, field)?;
        if id >= nv {
            return Err(refuse(field, format!("vertex index {id} is out of range ({nv} vertices)")));
        }
        ids.push(id);
    }
    mesh.face_colours += usize::from(words.next().is_some());
    mesh.polygons += usize::from(n > 3);
    for k in 1..n - 1 {
        mesh.triangles.push([ids[0], ids[k], ids[k + 1]]);
    }
    Ok(())
}

fn count(word: &str, field: &str) -> Result<usize, Refusal> {
    let n: usize = word.parse().map_err(|_| refuse(field, format!("`{word}` is not a whole number")))?;
    if n > MAX_COUNT {
        return Err(refuse(field, format!("{n} is more than the limit of {MAX_COUNT}")));
    }
    Ok(n)
}

fn numbers(line: &str, field: &str) -> Result<Vec<f64>, Refusal> {
    line.split_whitespace()
        .map(|w| w.parse::<f64>().map_err(|_| refuse(field, format!("`{w}` is not a number"))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: &str = "OFF\n# a unit square\n4 1 4\n0 0 0\n1 0 0\n1 1 0\n0 1 0\n4 0 1 2 3 0.5 0.5 0.5\n";

    #[test]
    fn a_quad_becomes_two_triangles_and_its_colour_is_counted() {
        let mesh = read(SQUARE, 2.0).expect("valid OFF");
        assert_eq!(mesh.vertices[2], [2.0, 2.0, 0.0]);
        assert_eq!(mesh.triangles, [[0, 1, 2], [0, 2, 3]]);
        assert_eq!((mesh.polygons, mesh.face_colours), (1, 1));
    }

    #[test]
    fn the_counts_can_follow_the_keyword_and_colours_are_counted() {
        let mesh = read("COFF 3 1 0\n0 0 0 1 0 0 1\n1 0 0 1 0 0 1\n0 1 0 1 0 0 1\n3 0 1 2\n", 1.0).expect("valid");
        assert_eq!((mesh.vertex_colours, mesh.triangles.len()), (3, 1));
    }

    #[test]
    fn a_broken_file_is_refused_by_field() {
        let cases = [
            ("", "header"),
            ("PLY\n", "header"),
            ("OFF\n3\n", "counts"),
            ("OFF\n3 1 0\n0 0 0\n1 0 0\n", "vertices[2]"),
            ("OFF\n3 1 0\n0 0 0\n1 0 0\n0 x 0\n3 0 1 2\n", "vertices[2]"),
            ("OFF\n3 1 0\n0 0 0\n1 0 0\n0 1 0\n3 0 1 9\n", "faces[0]"),
            ("OFF\n3 1 0\n0 0 0\n1 0 0\n0 1 0\n2 0 1\n", "faces[0]"),
            ("OFF\n3 1 0\n0 0 0\n1 0 0\n0 1 inf\n3 0 1 2\n", "vertices[2]"),
        ];
        for (text, field) in cases {
            assert_eq!(read(text, 1.0).map(|_| ()).map_err(|r| r.field), Err(field.to_string()), "{text:?}");
        }
    }
}
