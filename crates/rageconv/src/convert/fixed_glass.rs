//! Identify fixed and sliding pieces before measuring or deriving the window movers.
use crate::{
    gta6::island_indices,
    ir::Drawable,
    skeleton::derive::{window_door, GeomView},
    value::NdArray,
};

type Triangle = [[f32; 3]; 3];

#[derive(Default)]
pub struct Split {
    pub front_vents: [bool; 2],
    pub changed: bool,
}
pub fn split_windows(base: &str, d: &mut Drawable) -> Split {
    let mut split = Split {
        changed: rear_quarters(d),
        ..Split::default()
    };
    let Some(sk) = &d.skeleton else {
        return split;
    };
    for (index, name) in ["window_lf", "window_rf", "window_lr", "window_rr"]
        .into_iter()
        .enumerate()
    {
        let Some(pane) = sk
            .bones
            .iter()
            .position(|b| b.name.eq_ignore_ascii_case(name))
        else {
            continue;
        };
        let Some(door) = window_door(&sk.bones, pane) else {
            continue;
        };
        // An extra layer of tint or trim can live in another draw call.
        // Learn the stationary part from a complete layer first.
        let mut rear: Option<Extent> = None;
        for pass in (if index >= 2 { 0 } else { 1 })..=1 {
            for g in d
                .lods
                .iter_mut()
                .flatten()
                .flat_map(|l| &mut l.models)
                .flat_map(|m| &mut m.geometries)
            {
                if !matches!(
                    d.shaders
                        .get(g.shader_index as usize)
                        .and_then(|s| s.name.as_deref()),
                    Some("vehicle_vehglass" | "vehicle_vehglass_inner")
                ) {
                    continue;
                }
                let Some(v) = GeomView::new(g) else {
                    continue;
                };
                let Some(slot) = v.palette.iter().position(|&b| b == door as i64) else {
                    continue;
                };
                if v.k == 0 || v.bi.len() != v.k * v.count() || v.bw.len() != v.bi.len() {
                    continue;
                }
                let indices: Vec<_> = v
                    .faces
                    .iter()
                    .filter(|f| {
                        f.iter().all(|&i| {
                            i < v.count()
                                && v.max_weight(i) == 255
                                && v.palette.get(v.dominant(i) as usize) == Some(&(pane as i64))
                        })
                    })
                    .collect();
                let faces: Vec<_> = indices.iter().map(|f| f.map(|i| v.positions[i])).collect();
                let fixed = if index >= 2 {
                    if let Some((extent, fixed)) = rear_piece(&faces) {
                        // The inner and outer glass may terminate at different heights.
                        rear = Some(match rear {
                            None => extent,
                            Some(q) => Extent {
                                back: q.back.min(extent.back),
                                front: q.front.max(extent.front),
                                bottom: q.bottom.min(extent.bottom),
                                top: q.top.max(extent.top),
                            },
                        });
                        Some(fixed)
                    } else {
                        // Only rebind a separate layer entirely within the quarter.
                        rear.filter(|q| {
                            !faces.is_empty()
                                && faces.iter().flatten().all(|p| {
                                    p[1] >= q.back - 0.015
                                        && p[1] <= q.front + 0.015
                                        && p[2] >= q.bottom - 0.015
                                        && p[2] <= q.top + 0.015
                                })
                        })
                        .map(|_| (0..faces.len()).collect())
                    }
                } else if base.eq_ignore_ascii_case("dmc12") {
                    super::model_customizations::delorean::surround(&faces)
                } else {
                    front_vent(&faces)
                };
                if pass == 0 {
                    continue;
                }
                let Some(fixed) = fixed else {
                    continue;
                };
                let mut ids: Vec<_> = v.bi.iter().map(|&i| i as u16).collect();
                for face in fixed {
                    for &i in indices[face] {
                        ids[i * v.k + v.argmax(i)] = slot as u16;
                    }
                }
                g.vertices.blend_indices = Some(NdArray::from_u16(vec![v.count(), v.k], &ids));
                split.changed = true;
                if index < 2 {
                    split.front_vents[index] = !base.eq_ignore_ascii_case("dmc12");
                }
            }
            if pass == 0 && rear.is_none() {
                break;
            }
        }
    }
    split
}

#[derive(Clone, Copy)]
struct Extent {
    back: f32,
    front: f32,
    bottom: f32,
    top: f32,
}

impl Extent {
    fn new(points: impl Iterator<Item = [f32; 3]>) -> Option<Self> {
        let mut bounds = Self {
            back: f32::INFINITY,
            front: f32::NEG_INFINITY,
            bottom: f32::INFINITY,
            top: f32::NEG_INFINITY,
        };
        for [_, y, z] in points {
            if !y.is_finite() || !z.is_finite() {
                return None;
            }
            bounds.back = bounds.back.min(y);
            bounds.front = bounds.front.max(y);
            bounds.bottom = bounds.bottom.min(z);
            bounds.top = bounds.top.max(z);
        }
        (bounds.width() > 0. && bounds.height() > 0.).then_some(bounds)
    }
    fn width(self) -> f32 {
        self.front - self.back
    }
    fn height(self) -> f32 {
        self.top - self.bottom
    }
    fn is_rear_slider(self, has_rear: bool, other: Option<Self>) -> bool {
        match (has_rear, other) {
            (true, Some(small)) => {
                self.adjacent(small) && (-0.04..0.1).contains(&(self.back - small.front))
            }
            // A single "middle" joint can carry all the rear door glass.
            (false, None) => {
                (0.45..1.3).contains(&self.width()) && (0.2..0.75).contains(&self.height())
            }
            _ => false,
        }
    }
    fn adjacent(self, small: Self) -> bool {
        (0.4..1.5).contains(&self.width())
            && (0.2..0.75).contains(&self.height())
            && (0.1..0.75).contains(&(small.width() / self.width()))
            && (0.35..1.12).contains(&(small.height() / self.height()))
            && (self.bottom - small.bottom).abs() < 0.065
    }
}

fn rear_piece(faces: &[Triangle]) -> Option<(Extent, Vec<usize>)> {
    let mut parts = island_indices(faces);
    if parts.len() != 2 {
        return None;
    }
    let extent = |i: usize| Extent::new(parts[i].iter().flat_map(|&j| faces[j]));
    let a = extent(0)?;
    let b = extent(1)?;
    let (main, small, index) = if a.width() > b.width() {
        (a, b, 1)
    } else {
        (b, a, 0)
    };
    main.is_rear_slider(true, Some(small))
        .then(|| (small, parts.swap_remove(index)))
}

// A vent pane and the main pane can share the same skin weight. Only
// detach a smaller triangular piece ahead of the main glass at the sill.
fn front_vent(faces: &[Triangle]) -> Option<Vec<usize>> {
    let mut pieces = island_indices(faces);
    if pieces.len() != 2 {
        return None;
    }
    let extent = |piece: &[usize]| Extent::new(piece.iter().flat_map(|&i| faces[i]));
    let a = extent(&pieces[0])?;
    let b = extent(&pieces[1])?;
    let (main, small, i) = if a.width() > b.width() {
        (a, b, 1)
    } else {
        (b, a, 0)
    };
    if !main.adjacent(small) || !(-0.12..0.08).contains(&(small.back - main.front)) {
        return None;
    }
    let area: f32 = pieces[i]
        .iter()
        .map(|&i| {
            let [a, b, c] = faces[i];
            ((b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1])).abs() * 0.5
        })
        .sum();
    let fill = area / (small.width() * small.height());
    (0.3..0.74).contains(&fill).then(|| pieces.swap_remove(i))
}

// Some four-door models call the rear door's large pane "middle" and
// the small fixed pane "rear". Preserve the original bone indices, source
// tags, skinning and damage links. VI derives its tags from the new names.
fn rear_quarters(d: &mut Drawable) -> bool {
    let Some(sk) = &mut d.skeleton else {
        return false;
    };
    let Some(lod) = d.lods.iter().flatten().next() else {
        return false;
    };
    let mut changed = false;
    for (middle, rear, door) in [
        ("window_lm", "window_lr", "door_dside_r"),
        ("window_rm", "window_rr", "door_pside_r"),
    ] {
        let lookup = |name: &str| {
            sk.bones
                .iter()
                .position(|b| b.name.eq_ignore_ascii_case(name))
        };
        let (Some(m), r, Some(parent)) = (lookup(middle), lookup(rear), lookup(door)) else {
            continue;
        };
        if window_door(&sk.bones, m) != Some(parent)
            || r.is_some_and(|i| window_door(&sk.bones, i) != Some(parent))
        {
            continue;
        }
        let mut points = [vec![], vec![]];
        for g in lod.models.iter().flat_map(|m| &m.geometries) {
            if d.shaders
                .get(g.shader_index as usize)
                .and_then(|s| s.name.as_deref())
                != Some("vehicle_vehglass")
            {
                continue;
            }
            let Some(v) = GeomView::new(g) else { continue };
            if v.k == 0 || v.bi.len() != v.k * v.count() || v.bw.len() != v.bi.len() {
                continue;
            }
            for i in 0..v.count() {
                if v.max_weight(i) != 255 {
                    continue;
                }
                if let Some(&bone) = v.palette.get(v.dominant(i) as usize) {
                    if bone == m as i64 {
                        points[0].push(v.positions[i])
                    }
                    if Some(bone as usize) == r {
                        points[1].push(v.positions[i])
                    }
                }
            }
        }
        let [main, small] = points.map(|p| Extent::new(p.into_iter()));
        let Some(main) = main else { continue };
        if !main.is_rear_slider(r.is_some(), small) {
            continue;
        }
        sk.bones[m].name = rear.into();
        if let Some(r) = r {
            sk.bones[r].name = middle.into();
        }
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_separate_front_triangle_is_fixed() {
        let main = [[0.7, -0.58, 0.34], [0.7, 0.07, 0.34], [0.58, -0.04, 0.66]];
        let vent = [[0.7, 0.10, 0.34], [0.7, 0.35, 0.35], [0.59, 0.004, 0.62]];
        assert_eq!(front_vent(&[vent, main]), Some(vec![0]));
        assert_eq!(front_vent(&[main, vent]), Some(vec![1]));
        assert_eq!(front_vent(&[main]), None);
        assert_eq!(
            front_vent(&[main, vent.map(|[x, y, z]| [x, y - 1., z])]),
            None
        );
        assert_eq!(
            front_vent(&[main, vent, main.map(|[x, y, z]| [x + 0.01, y, z])]),
            None
        );
    }
    #[test]
    fn same_joint_rear_quarter_is_fixed_in_either_mesh_order() {
        let slider = [[0.8, -1.05, 0.43], [0.8, -0.43, 0.43], [0.64, -0.5, 0.78]];
        let quarter = [[0.8, -1.42, 0.45], [0.8, -1.04, 0.45], [0.64, -1.06, 0.73]];
        assert_eq!(rear_piece(&[slider, quarter]).unwrap().1, vec![1]);
        assert_eq!(rear_piece(&[quarter, slider]).unwrap().1, vec![0]);
        assert!(rear_piece(&[slider]).is_none());
    }
    #[test]
    fn rear_quarter_must_be_smaller_and_share_a_sill() {
        let main = Extent {
            back: -1.13,
            front: -0.56,
            bottom: 0.63,
            top: 1.,
        };
        let rear = Extent {
            back: -1.50,
            front: -1.14,
            bottom: 0.65,
            top: 0.94,
        };
        assert!(main.is_rear_slider(true, Some(rear)));
        assert!(main.is_rear_slider(false, None));
        assert!(!main.is_rear_slider(true, None));
        assert!(!rear.is_rear_slider(false, None));
        assert!(!main.is_rear_slider(
            true,
            Some(Extent {
                front: 0.,
                back: -0.36,
                ..rear
            })
        ));
        assert!(!rear.adjacent(main));
        assert!(!main.adjacent(Extent {
            bottom: 0.79,
            ..rear
        }));
    }
}
