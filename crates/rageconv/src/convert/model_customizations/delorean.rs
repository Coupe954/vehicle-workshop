//! The DMC-12's two glass surfaces share one window joint, but only
//! the small toll window slides. Keep the surround on the gull-wing door.
use crate::{
    gta6::island_indices,
    ir::Drawable,
    skeleton::derive::{window_door, GeomView},
    value::NdArray,
};

type Triangle = [[f32; 3]; 3];

fn surround(faces: &[Triangle]) -> Option<Vec<usize>> {
    let mut fixed = vec![];
    let mut inset = false;
    for piece in island_indices(faces) {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for p in piece.iter().flat_map(|&i| faces[i]) {
            for j in 0..3 {
                lo[j] = lo[j].min(p[j]);
                hi[j] = hi[j].max(p[j]);
            }
        }
        let width = hi[1] - lo[1];
        let height = hi[2] - lo[2];
        if !(0.65..0.71).contains(&lo[2]) {
            return None;
        }
        if (0.57..0.65).contains(&width) && (0.13..0.16).contains(&height) {
            inset = true;
        } else if (0.95..1.1).contains(&width) && (0.29..0.34).contains(&height) {
            fixed.extend(piece);
        } else {
            return None;
        }
    }
    (inset && !fixed.is_empty()).then_some(fixed)
}

pub fn split_windows(base: &str, d: &mut Drawable) -> bool {
    if !base.eq_ignore_ascii_case("dmc12") {
        return false;
    }
    let Some(sk) = &d.skeleton else {
        return false;
    };
    let mut changed = false;
    for name in ["window_lf", "window_rf"] {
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
        for g in d
            .lods
            .iter_mut()
            .flatten()
            .flat_map(|l| &mut l.models)
            .flat_map(|m| &mut m.geometries)
        {
            if d.shaders
                .get(g.shader_index as usize)
                .and_then(|s| s.name.as_deref())
                != Some("vehicle_vehglass")
            {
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
            let Some(fixed) = surround(&faces) else {
                continue;
            };
            let mut ids: Vec<_> = v.bi.iter().map(|&i| i as u16).collect();
            for face in fixed {
                for &i in indices[face] {
                    ids[i * v.k + v.argmax(i)] = slot as u16;
                }
            }
            g.vertices.blend_indices = Some(NdArray::from_u16(vec![v.count(), v.k], &ids));
            changed = true;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_the_lower_inset_only_when_both_pieces_are_present() {
        let surround_face = [
            [0.83, -0.62, 0.67],
            [0.83, 0.40, 0.67],
            [0.58, -0.62, 0.985],
        ];
        let inset = [[0.83, -0.41, 0.68], [0.83, 0.20, 0.68], [0.75, 0.10, 0.824]];
        assert_eq!(surround(&[inset, surround_face]), Some(vec![1]));
        assert_eq!(surround(&[surround_face]), None);
        assert_eq!(surround(&[inset]), None);
    }
}
