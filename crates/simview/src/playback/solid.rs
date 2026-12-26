//! The solid machine of the 3D playback (#9061): the posed faces drawn into
//! the rows of a picture, the nearest face at each pixel, and compared there
//! with the depth of the stock. It shows the machine; it judges nothing.
//! Provenance: the textbook z-buffer scan of a triangle by its edge
//! functions, with 1/depth linear on the picture (perspective-correct); the
//! near cut is one step of Sutherland-Hodgman clipping; the rays are those of
//! `camcraft_sim::stock_sim::preview::PreviewCamera`.

use camcraft_sim::geometry::Point3;
use camcraft_sim::machine_model::SIDES;

use super::Camera;

/// What a face belongs to. No side means good or bad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The spindle and what carries it: it moves with the tool.
    Head,
    /// The table and what carries the work.
    Work,
    /// The shank and the holder of the tool.
    Tool,
}

/// A round part of the tool: its radius, and its two ends over the tip, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub radius: f64,
    pub from: f64,
    pub to: f64,
}

impl Band {
    /// The faces of the band of an upright tool with its tip at `tip`.
    #[must_use]
    pub fn faces(&self, tip: Point3, body: usize) -> Vec<Face> {
        let ring = |i: usize, z: f64| {
            let (s, c) = (i as f64 * std::f64::consts::TAU / SIDES as f64).sin_cos();
            Point3::new(tip.x + self.radius * c, tip.y + self.radius * s, tip.z + z)
        };
        let end = |z: f64| Point3::new(tip.x, tip.y, tip.z + z);
        (0..SIDES)
            .flat_map(|i| {
                let (a, b) = (ring(i, self.from), ring(i + 1, self.from));
                let (c, d) = (ring(i, self.to), ring(i + 1, self.to));
                [[a, b, d], [a, d, c], [end(self.from), b, a], [end(self.to), c, d]]
            })
            .map(|corners| Face { corners, side: Side::Tool, body })
            .collect()
    }
}

/// One posed face of the machine, in the stock's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub corners: [Point3; 3],
    pub side: Side,
    /// The index of its body in the model.
    pub body: usize,
}

/// The machine at one pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Steel {
    /// The light on it, 1 to 255.
    pub light: u8,
    pub side: Side,
    /// Whether the stock is seen behind it.
    pub before_stock: bool,
}

/// A face on the picture: its corners as (x, y, 1/depth), its light and side.
#[derive(Clone, Copy, Debug)]
struct Flat {
    p: [[f64; 3]; 3],
    light: u8,
    side: Side,
}

/// The faces placed on a `w` x `h` picture from one eye.
pub(super) struct Scan {
    flats: Vec<Flat>,
    w: u32,
    h: u32,
    /// The tangents of half the field of view, across and up.
    tan: [f64; 2],
}

fn dot(a: Point3, b: Point3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// The light on a face from beside and over the eye, 1 to 255; a face is lit
/// the same from both sides. `None` for a face with no area.
fn light(c: &[Point3; 3], to: Point3) -> Option<u8> {
    let (u, v) = (c[1] - c[0], c[2] - c[0]);
    let n = Point3::new(u.y * v.z - u.z * v.y, u.z * v.x - u.x * v.z, u.x * v.y - u.y * v.x);
    let len = dot(n, n).sqrt();
    (len > 0.0 && len.is_finite()).then(|| (60.0 + 195.0 * (dot(n, to) / len).abs().min(1.0)) as u8)
}

impl Scan {
    /// Place `faces`; `None` for a camera that is not finite.
    pub(super) fn new(faces: &[Face], camera: &Camera, w: u32, h: u32) -> Option<Self> {
        let eye = camera.preview()?;
        let near = 1e-3 * camera.distance;
        let tan = [eye.tan_half_fov * f64::from(w) / f64::from(h), eye.tan_half_fov];
        let mix = |k: [f64; 3]| {
            let at = |f: f64, r: f64, u: f64| k[0] * f + k[1] * r + k[2] * u;
            Point3::new(at(eye.fwd.x, eye.right.x, eye.up.x), at(eye.fwd.y, eye.right.y, eye.up.y), at(eye.fwd.z, eye.right.z, eye.up.z))
        };
        // A unit direction: 0.8, 0.36 and 0.48 squared add to 1.
        let to = mix([-0.8, -0.36, 0.48]);
        let mut flats = Vec::with_capacity(faces.len());
        for f in faces {
            let Some(light) = light(&f.corners, to) else { continue };
            let seen = f.corners.map(|p| {
                let v = p - eye.eye;
                [dot(v, eye.right), dot(v, eye.up), dot(v, eye.fwd)]
            });
            // Cut the face off just before the eye: 3 or 4 corners are left.
            let mut left: Vec<[f64; 3]> = Vec::with_capacity(4);
            for (a, b) in [(0, 1), (1, 2), (2, 0)].map(|(i, j)| (seen[i], seen[j])) {
                if a[2] >= near {
                    left.push(a);
                }
                if (a[2] >= near) != (b[2] >= near) {
                    let t = (near - a[2]) / (b[2] - a[2]);
                    left.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, near]);
                }
            }
            let place = |c: &[f64; 3]| {
                [0.5 * (1.0 + c[0] / (c[2] * tan[0])) * f64::from(w), 0.5 * (1.0 - c[1] / (c[2] * tan[1])) * f64::from(h), 1.0 / c[2]]
            };
            let on: Vec<[f64; 3]> = left.iter().map(place).collect();
            for i in 1..on.len().saturating_sub(1) {
                flats.push(Flat { p: [on[0], on[i], on[i + 1]], light, side: f.side });
            }
        }
        Some(Self { flats, w, h, tan })
    }

    /// The machine at each pixel of the rows `from..to`. `stock` has the
    /// distance along the ray to the stock at each of them, not finite where
    /// no stock is seen. A machine behind the stock is not there.
    pub(super) fn rows(&self, from: u32, to: u32, stock: &[f64]) -> Vec<Option<Steel>> {
        let w = self.w as usize;
        let mut near: Vec<(f64, Option<Steel>)> = vec![(0.0, None); w * (to - from) as usize];
        for f in &self.flats {
            let [a, b, c] = f.p;
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if !(area.is_finite() && area != 0.0) {
                continue;
            }
            let span = |k: usize, lo: u32, hi: u32| {
                let (least, most) = (a[k].min(b[k]).min(c[k]), a[k].max(b[k]).max(c[k]));
                // The pixels whose centre can be inside.
                ((least - 0.5).ceil().max(f64::from(lo)) as u32, ((most - 0.5).floor() + 1.0).clamp(f64::from(lo), f64::from(hi)) as u32)
            };
            let ((x0, x1), (y0, y1)) = (span(0, 0, self.w), span(1, from, to));
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                    let part = |p: [f64; 3], q: [f64; 3]| ((q[0] - p[0]) * (py - p[1]) - (q[1] - p[1]) * (px - p[0])) / area;
                    let (wa, wb, wc) = (part(b, c), part(c, a), part(a, b));
                    if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                        continue;
                    }
                    let inverse = wa * a[2] + wb * b[2] + wc * c[2];
                    let slot = &mut near[(y - from) as usize * w + x as usize];
                    if inverse > slot.0 {
                        *slot = (inverse, Some(Steel { light: f.light, side: f.side, before_stock: false }));
                    }
                }
            }
        }
        near.into_iter()
            .enumerate()
            .map(|(i, (inverse, steel))| {
                let steel = steel?;
                let stock = stock.get(i).copied().filter(|d| d.is_finite());
                let Some(stock) = stock else { return Some(steel) };
                let u = (2.0 * ((i % w) as f64 + 0.5) / f64::from(self.w) - 1.0) * self.tan[0];
                let v = (1.0 - 2.0 * (f64::from(from) + (i / w) as f64 + 0.5) / f64::from(self.h)) * self.tan[1];
                // The depth of the face, along the ray of the pixel.
                let along = (1.0 + u * u + v * v).sqrt() / inverse;
                (along < stock).then_some(Steel { before_stock: true, ..steel })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: u32 = 60;
    const H: u32 = 40;

    /// An eye at a box of 100 mm about the origin.
    fn camera() -> Camera {
        Camera::fit(Point3::new(-50.0, -50.0, -50.0), Point3::new(50.0, 50.0, 50.0), 1.5)
    }

    /// Two faces that make a square `half` wide each way, square to the eye, `d` in front of it.
    fn square(d: f64, half: f64, side: Side) -> Vec<Face> {
        let eye = camera().preview().expect("an eye");
        let at = |r: f64, u: f64| {
            let k = |e: f64, f: f64, a: f64, b: f64| e + f * d + a * r + b * u;
            Point3::new(k(eye.eye.x, eye.fwd.x, eye.right.x, eye.up.x), k(eye.eye.y, eye.fwd.y, eye.right.y, eye.up.y), k(eye.eye.z, eye.fwd.z, eye.right.z, eye.up.z))
        };
        let [a, b, c, e] = [at(-half, -half), at(half, -half), at(half, half), at(-half, half)];
        [[a, b, c], [a, c, e]].map(|corners| Face { corners, side, body: 0 }).to_vec()
    }

    fn rows(faces: &[Face], stock: f64) -> Vec<Option<Steel>> {
        Scan::new(faces, &camera(), W, H).expect("an eye").rows(0, H, &vec![stock; (W * H) as usize])
    }

    fn centre(all: &[Option<Steel>]) -> Option<Steel> {
        all[(H / 2 * W + W / 2) as usize]
    }

    #[test]
    fn the_nearest_face_hides_what_is_behind_it_in_any_order() {
        let (near, far) = (square(100.0, 10.0, Side::Head), square(200.0, 60.0, Side::Work));
        for faces in [[near.clone(), far.clone()].concat(), [far.clone(), near.clone()].concat()] {
            let all = rows(&faces, f64::INFINITY);
            assert_eq!(centre(&all).map(|s| (s.side, s.before_stock)), Some((Side::Head, false)));
            // The far square is seen round the near one.
            assert!(all.iter().flatten().any(|s| s.side == Side::Work) && all[0].is_none());
        }
        // No gap along the edge that the two faces share: a full block of pixels.
        let all = rows(&far, f64::INFINITY);
        let wide: Vec<usize> = all.chunks(W as usize).map(|r| r.iter().flatten().count()).filter(|n| *n > 0).collect();
        assert!(wide.len() > 5 && wide.iter().all(|n| *n == wide[0]), "{wide:?}");
    }

    #[test]
    fn a_face_is_kept_before_the_stock_and_left_out_behind_it() {
        let face = square(100.0, 30.0, Side::Head);
        assert_eq!(centre(&rows(&face, 101.0)).map(|s| s.before_stock), Some(true));
        assert_eq!(centre(&rows(&face, 99.0)), None);
        assert_eq!(centre(&rows(&face, f64::NAN)).map(|s| s.before_stock), Some(false), "no answer of the march is no stock");
    }

    #[test]
    fn the_depth_is_measured_along_the_ray_of_the_pixel_as_the_march_does() {
        // At a corner of a wide plane 100 mm before the eye the ray is longer than 100.
        let face = square(100.0, 500.0, Side::Work);
        let eye = camera().preview().expect("an eye");
        for (x, y) in [(0, 0), (W - 1, 3), (W / 2, H - 1)] {
            let dir = eye.ray_dir(x, y, W, H);
            let along = 100.0 / dot(dir, eye.fwd);
            assert!(along > 100.5, "{along}");
            let at = (y * W + x) as usize;
            assert!(rows(&face, along + 1e-6)[at].is_some_and(|s| s.before_stock), "{x} {y}");
            assert!(rows(&face, along - 1e-6)[at].is_none(), "{x} {y}");
        }
    }

    #[test]
    fn a_band_of_rows_is_the_same_rows_of_the_whole_picture() {
        let faces = [square(100.0, 14.0, Side::Head), square(220.0, 50.0, Side::Work)].concat();
        let scan = Scan::new(&faces, &camera(), W, H).expect("an eye");
        let stock: Vec<f64> = (0..W * H).map(|i| 90.0 + f64::from(i % 200)).collect();
        let whole = scan.rows(0, H, &stock);
        let cut = |y: u32| (y * W) as usize;
        let bands = [(0, 7), (7, 23), (23, H)].map(|(a, b)| scan.rows(a, b, &stock[cut(a)..cut(b)])).concat();
        assert_eq!(whole, bands);
    }

    #[test]
    fn a_face_that_passes_the_eye_is_cut_and_a_flat_one_is_left_out() {
        let eye = camera().preview().expect("an eye");
        let at = |d: f64, r: f64, u: f64| {
            let k = |e: f64, f: f64, a: f64, b: f64| e + f * d + a * r + b * u;
            Point3::new(k(eye.eye.x, eye.fwd.x, eye.right.x, eye.up.x), k(eye.eye.y, eye.fwd.y, eye.right.y, eye.up.y), k(eye.eye.z, eye.fwd.z, eye.right.z, eye.up.z))
        };
        let face = |corners| [Face { corners, side: Side::Work, body: 0 }];
        // A floor under the eye, from behind it to far before it.
        let floor = face([at(-500.0, 0.0, -20.0), at(500.0, -400.0, -20.0), at(500.0, 400.0, -20.0)]);
        let all = rows(&floor, f64::INFINITY);
        let of = |y: u32| all[(y * W) as usize..((y + 1) * W) as usize].iter().flatten().count();
        assert!(of(H - 1) > 0, "the floor is seen down to the lowest row");
        assert_eq!(of(0), 0, "and not over the eye");
        assert!(rows(&face([at(-5.0, 0.0, 0.0), at(-9.0, 1.0, 0.0), at(-9.0, 0.0, 1.0)]), f64::INFINITY).iter().all(Option::is_none), "all behind the eye");
        assert!(rows(&face([at(50.0, 0.0, 0.0); 3]), f64::INFINITY).iter().all(Option::is_none), "no area");
    }

    #[test]
    fn a_band_is_a_closed_cylinder_with_its_faces_outward() {
        let tip = Point3::new(3.0, -4.0, 5.0);
        let faces = Band { radius: 10.0, from: 20.0, to: 50.0 }.faces(tip, 7);
        // The volume by the divergence theorem: positive when each face is outward.
        let volume: f64 = faces.iter().map(|f| f.corners.map(|p| p - tip)).map(|[a, b, c]| {
            let n = Point3::new(b.y * c.z - b.z * c.y, b.z * c.x - b.x * c.z, b.x * c.y - b.y * c.x);
            dot(a, n) / 6.0
        }).sum();
        let round = std::f64::consts::PI * 100.0 * 30.0;
        assert!((0.97 * round..round).contains(&volume), "{volume} of {round}");
        assert!(faces.iter().all(|f| f.side == Side::Tool && f.body == 7));
    }
}
