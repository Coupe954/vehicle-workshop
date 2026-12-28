//! Fit the native front-window animation to each imported pane.
//! The clip writes *absolute* mover transforms. A fixed frame under the
//! source door redirects that travel without changing the door's hinge.
use super::window_collision::WindowMover;
use crate::{
    ir::Drawable,
    skeleton::la::{self, M4},
};

#[derive(Default)]
pub struct Windows([Option<Pane>; 2]);

struct Pane {
    sill: [f64; 3],
    height: f64,
    room: f64,
}

impl Windows {
    pub fn measure(d: &Drawable) -> Self {
        let Some(sk) = &d.skeleton else {
            return Self::default();
        };
        let Some(lod) = d.lods.iter().flatten().next() else {
            return Self::default();
        };
        Self(["window_lf", "window_rf"].map(|name| {
            let pane = sk
                .bones
                .iter()
                .position(|b| b.name.eq_ignore_ascii_case(name))?;
            let door = crate::skeleton::derive::window_door(&sk.bones, pane)?;
            let mut glass = vec![];
            let mut paint = vec![];
            for g in lod.models.iter().flat_map(|m| &m.geometries) {
                let Some(shader) = d
                    .shaders
                    .get(g.shader_index as usize)
                    .and_then(|s| s.name.as_deref())
                else {
                    continue;
                };
                let (bone, out) = if shader == "vehicle_vehglass" {
                    (pane, &mut glass)
                } else if shader.starts_with("vehicle_paint") {
                    (door, &mut paint)
                } else {
                    continue;
                };
                let Some(slot) = g
                    .bone_palette
                    .as_ref()
                    .and_then(|v| v.iter().position(|&b| b == bone as i64))
                else {
                    continue;
                };
                let v = &g.vertices;
                let (Some(bi), Some(bw)) = (&v.blend_indices, &v.blend_weights) else {
                    continue;
                };
                let stride = bi.shape.get(1).copied().unwrap_or(1);
                if stride == 0 {
                    continue;
                }
                for i in 0..(v.positions.size() / 3).min(bi.size().min(bw.size()) / stride) {
                    if (0..stride).any(|j| {
                        bi.get_int(i * stride + j) == slot as i128
                            && bw.get_int(i * stride + j) == 255
                    }) {
                        out.push([0, 1, 2].map(|j| v.positions.get_f64(i * 3 + j)));
                    }
                }
            }
            Pane::measure(&glass, &paint, if name == "window_lf" { -1. } else { 1. })
        }))
    }

    pub fn fit(&self, donor: &str, targets: &mut [WindowMover]) {
        for target in targets {
            let side = match target.name.as_str() {
                "window_lf_mover" => 0,
                "window_rf_mover" => 1,
                _ => continue,
            };
            if let Some(pane) = &self.0[side] {
                target.guide = pane.guide(donor, target.translation.map(f64::from));
            }
        }
    }
}

impl Pane {
    fn measure(glass: &[[f64; 3]], paint: &[[f64; 3]], side: f64) -> Option<Self> {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in glass {
            for i in 0..3 {
                if !p[i].is_finite() {
                    return None;
                }
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        let h = hi[2] - lo[2];
        if !(0.13..=0.6).contains(&h)
            || !(0.30..=1.8).contains(&(hi[1] - lo[1]))
            || hi[0] - lo[0] > 0.45
            || lo[0] * side < 0.25
            || hi[0] * side < 0.25
        {
            return None;
        }
        let outer = if side < 0. { lo[0] } else { hi[0] };
        // Bound outward motion using the painted door skin below the opening.
        // Exclude the mirrors, handles and the very ends of the door.
        let mut skin: Vec<_> = paint
            .iter()
            .filter(|p| (lo[1]..=hi[1]).contains(&p[1]) && (0.12..0.45).contains(&(lo[2] - p[2])))
            .map(|p| (p[0] - outer) * side)
            .filter(|x| (0.0..0.30).contains(x))
            .collect();
        skin.sort_by(f64::total_cmp);
        let room = skin.get(skin.len() / 2).copied().unwrap_or(0.08);
        Some(Self {
            sill: [outer, (lo[1] + hi[1]) / 2., lo[2]],
            height: h,
            room,
        })
    }

    fn guide(&self, donor: &str, closed: [f64; 3]) -> Option<M4> {
        // Measured door-local displacement (metres) and rotation around Y
        // (radians) from the raised to lowered pose in 1.0.2.1. Right mirrors left.
        let (out, forward, down, angle): (f64, f64, f64, f64) = match donor {
            "banshee" => (0.127, 0.288, 0.315, 0.037),
            "dominator" => (0.120, 0.102, 0.330, 0.305),
            _ => return None,
        };
        let side = self.sill[0].signum();
        // Move the lower edge just inside the door. For a tilting pane the
        // top swings outward and rises relative to the lower edge.
        // The tilting clip also swings outward mid-stroke, particularly
        // at the narrow lip above a flared door. Reserve space for that
        // sweep even if there is ample clearance lower down.
        let sweep = if donor == "dominator" {
            self.height * angle.sin() * 0.6
        } else {
            0.
        };
        let drift = (self.room * 0.50 - sweep).clamp(0.012, 0.065);
        let (sin, cos) = angle.sin_cos();
        let drop = self.height + 0.025 + sin * self.height * 0.65;
        let travel = drop.hypot(drift);
        // A horizontal offset of the pivot changes the arc length at the
        // lower edge. Keep the pivot close to the glass for shallow rotations.
        let reach = |lever: f64| {
            (out + (cos - 1.) * lever)
                .hypot(forward)
                .hypot(down + sin * lever)
        };
        // A short inset pane needs a pivot on the opposite side of the
        // glass to shorten the native stroke. Stay on the monotone arc.
        let mut lo = if self.height < 0.16 && donor == "dominator" {
            -0.52
        } else {
            0.
        };
        let mut hi = 0.85;
        for _ in 0..24 {
            let m = (lo + hi) * 0.5;
            if reach(m) < travel {
                lo = m
            } else {
                hi = m
            }
        }
        let lever = lo;
        let x = side * (out + (cos - 1.) * lever);
        let z = down + sin * lever;
        // Rotate first around X to eliminate fore/aft travel, then around
        // Y to send the bottom edge down the pocket instead of through the skin.
        let pitch = -forward.atan2(z);
        let tilt = x.atan2(z.hypot(forward)) - (side * drift / reach(lever)).asin();
        let (s, c) = pitch.sin_cos();
        let (a, b) = tilt.sin_cos();
        let rot = [[b, a * s, a * c], [0., c, -s], [-a, b * s, b * c]];
        let offset = la::matvec3(&rot, [closed[0] + side * lever, closed[1], closed[2]]);
        let mut guide = la::EYE4;
        for i in 0..3 {
            guide[i][..3].copy_from_slice(&rot[i]);
            guide[i][3] = self.sill[i] - offset[i];
        }
        Some(guide)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_front_panes_clear_the_sill_and_stay_in_the_door() {
        // Replay the native open poses on a shallow coupe and a taller sedan.
        for side in [-1., 1.] {
            for (donor, height, inset, closed, delta, angle) in [
                (
                    "banshee",
                    0.313,
                    0.255,
                    [-side * 0.114, -0.969, 0.526],
                    [side * 0.127, 0.288, -0.315],
                    side * 0.037_f64,
                ),
                (
                    "dominator",
                    0.144,
                    0.09,
                    [-side * 0.136, -0.692, 0.370],
                    [side * 0.120, 0.102, -0.330],
                    side * 0.305_f64,
                ),
                (
                    "dominator",
                    0.306,
                    0.131,
                    [-side * 0.136, -0.692, 0.370],
                    [side * 0.120, 0.102, -0.330],
                    side * 0.305_f64,
                ),
                (
                    "dominator",
                    0.404,
                    0.174,
                    [-side * 0.136, -0.692, 0.370],
                    [side * 0.120, 0.102, -0.330],
                    side * 0.305_f64,
                ),
            ] {
                let bottom = [side * 0.8, 0., 0.6];
                let glass = [
                    bottom,
                    [side * (0.8 - inset), -0.4, 0.6 + height],
                    [side * (0.8 - inset), 0.4, 0.6 + height],
                ];
                let pane = Pane::measure(&glass, &[[side * 0.88, 0., 0.4]], side).unwrap();
                let frame = pane.guide(donor, closed).unwrap();
                let rot = la::rot3(&frame);
                let offset = la::matvec3(&rot, closed);
                let pivot = [0, 1, 2].map(|i| frame[i][3] + offset[i]);
                let (s, c) = angle.sin_cos();
                for p in glass {
                    let [x, y, z] =
                        la::matvec3(&la::transpose3(&rot), [0, 1, 2].map(|i| p[i] - pivot[i]));
                    let moved = la::matvec3(
                        &rot,
                        [
                            c * x + s * z + delta[0],
                            y + delta[1],
                            -s * x + c * z + delta[2],
                        ],
                    );
                    let open = [0, 1, 2].map(|i| pivot[i] + moved[i]);
                    assert!(open[2] < bottom[2], "{donor} {open:?}");
                    if p == bottom {
                        assert!((open[1] - bottom[1]).abs() < 0.001);
                        assert!((0.0..0.08).contains(&(side * (open[0] - bottom[0]))));
                    }
                }
            }
        }
    }

    #[test]
    fn glass_clears_the_narrow_door_lip_halfway_down() {
        // Ruiner 2 has 153 mm of room lower in the door, but its skin at
        // the crossing is only 17 mm outside the sill. Both end poses
        // can pass even with the middle of the clip outside the paint.
        let pane = Pane {
            sill: [-0.6576, -0.31295, 0.1515],
            height: 0.3068,
            room: 0.153,
        };
        let closed = [0.135509, -0.691699, 0.369753];
        let frame = pane.guide("dominator", closed).unwrap();
        let rot = la::rot3(&frame);
        let offset = la::matvec3(&rot, closed);
        let pivot = [0, 1, 2].map(|i| frame[i][3] + offset[i]);
        let point = [-0.6076, -0.2542, 0.3032];
        let [x, y, z] = la::matvec3(
            &la::transpose3(&rot),
            [0, 1, 2].map(|i| point[i] - pivot[i]),
        );
        // Sampled mid-stroke displacement and rotation in mover coordinates.
        let (s, c) = (-0.133_f64).sin_cos();
        let moved = la::matvec3(
            &rot,
            [
                c * x + s * z - 0.075917,
                y + 0.03132,
                -s * x + c * z - 0.14749,
            ],
        );
        assert!(pivot[2] + moved[2] < pane.sill[2]);
        assert!(pivot[0] + moved[0] > -0.675);
    }

    #[test]
    fn skip_unmeasured_clips_and_implausible_glass() {
        let glass = [[-0.8, -0.4, 0.5], [-0.6, 0.4, 0.9]];
        let pane = Pane::measure(&glass, &[], -1.).unwrap();
        assert!(pane.guide("unknown", [0.; 3]).is_none());
        assert!(Pane::measure(&glass, &[], 1.).is_none());
        assert!(Pane::measure(&glass[..1], &[], -1.).is_none());
        assert!(Pane::measure(&[glass[0], [f64::NAN; 3]], &[], -1.).is_none());
    }
}
