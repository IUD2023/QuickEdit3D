use super::IoObject;
use crate::mesh::Mesh;
use crate::{Error, Result};
use glam::Vec3;
use std::collections::HashMap;
use std::fmt::Write;

/// Parse Wavefront OBJ. Each `o` (or `g` if no `o` is used) becomes an object.
/// Polygons are triangulated; texture/normal indices are ignored.
pub fn read(bytes: &[u8], default_name: &str) -> Result<Vec<IoObject>> {
    let s = String::from_utf8_lossy(bytes);
    let mut positions: Vec<Vec3> = Vec::new();
    let mut groups: Vec<(String, Vec<[u32; 3]>, Option<String>)> = vec![(default_name.to_string(), vec![], None)];
    let uses_o = s.lines().any(|l| l.trim_start().starts_with("o "));
    let mut material: Option<String> = None;
    for (ln, line) in s.lines().enumerate() {
        let line = line.trim();
        // names may contain '#': only strip comments from data lines
        let named = ["o ", "g ", "usemtl "].iter().any(|t| line.starts_with(t));
        let line = if named { line } else { line.split('#').next().unwrap_or("").trim() };
        let mut it = line.split_ascii_whitespace();
        match it.next() {
            Some("v") => {
                let c: Vec<f32> = it.take(3).filter_map(|x| x.parse().ok()).collect();
                if c.len() != 3 {
                    return Err(Error::Parse(format!("OBJ line {}: bad vertex", ln + 1)));
                }
                positions.push(Vec3::new(c[0], c[1], c[2]));
            }
            Some(tag @ ("o" | "g")) if (tag == "o") == uses_o => {
                let name = it.collect::<Vec<_>>().join(" ");
                let g = groups.last_mut().unwrap();
                if g.1.is_empty() {
                    g.0 = if name.is_empty() { default_name.into() } else { name };
                } else {
                    groups.push((name, vec![], material.clone()));
                }
            }
            Some("usemtl") => {
                material = it.next().map(str::to_string);
                let g = groups.last_mut().unwrap();
                if g.1.is_empty() || g.2.is_none() {
                    g.2 = material.clone();
                }
            }
            Some("f") => {
                let n = positions.len() as i64;
                let idx: Vec<u32> = it
                    .map(|tok| {
                        let i: i64 = tok
                            .split('/')
                            .next()
                            .unwrap_or("")
                            .parse()
                            .map_err(|_| Error::Parse(format!("OBJ line {}: bad face", ln + 1)))?;
                        let i = if i < 0 { n + i } else { i - 1 };
                        if i < 0 || i >= n {
                            return Err(Error::Parse(format!("OBJ line {}: index out of range", ln + 1)));
                        }
                        Ok(i as u32)
                    })
                    .collect::<Result<_>>()?;
                super::triangulate_polygon(&positions, &idx, &mut groups.last_mut().unwrap().1);
            }
            _ => {}
        }
    }
    // each group's own vertices, in first-use order
    let mut remap = vec![u32::MAX; positions.len()];
    Ok(groups
        .into_iter()
        .filter(|g| !g.1.is_empty())
        .map(|(name, mut tris, mat)| {
            let mut used: Vec<u32> = vec![];
            for v in tris.iter_mut().flatten() {
                let r = &mut remap[*v as usize];
                if *r == u32::MAX {
                    *r = used.len() as u32;
                    used.push(*v);
                }
                *v = *r;
            }
            let pos = used.iter().map(|&v| positions[v as usize]).collect();
            for &v in &used {
                remap[v as usize] = u32::MAX;
            }
            // colour encoded in material name by our own exporter: mat_RRGGBBAA
            let color = mat.and_then(|m| m.strip_prefix("mat_").and_then(super::parse_hex_color));
            IoObject::new(name, Mesh::new(pos, tris), color)
        })
        .collect())
}

/// Returns (obj bytes, optional mtl text).
pub fn write(objects: &[IoObject], mtl_name: &str) -> (Vec<u8>, Option<String>) {
    let mut s = String::from("# QuickEdit3D export, units: mm\n");
    let has_color = objects.iter().any(|o| o.color.is_some());
    let mut mtl = String::new();
    let mut mats: HashMap<[u8; 4], String> = HashMap::new();
    if has_color {
        let _ = writeln!(s, "mtllib {mtl_name}");
    }
    let mut base = 1usize;
    for o in objects {
        let _ = writeln!(s, "o {}", o.name.replace(['\n', '\r'], " "));
        if let Some(c) = o.color {
            let name = mats.entry(c).or_insert_with(|| {
                let n = format!("mat_{:02X}{:02X}{:02X}{:02X}", c[0], c[1], c[2], c[3]);
                let _ = writeln!(
                    mtl,
                    "newmtl {n}\nKd {:.4} {:.4} {:.4}\nd {:.4}\n",
                    c[0] as f32 / 255.0,
                    c[1] as f32 / 255.0,
                    c[2] as f32 / 255.0,
                    c[3] as f32 / 255.0
                );
                n
            });
            let _ = writeln!(s, "usemtl {name}");
        } else if has_color {
            // usemtl is a state: reset it, or this object inherits the previous colour
            if !mtl.contains("newmtl default\n") {
                mtl.push_str("newmtl default\nKd 0.8000 0.8000 0.8000\nd 1.0000\n\n");
            }
            s.push_str("usemtl default\n");
        }
        for p in &o.mesh.positions {
            let _ = writeln!(s, "v {} {} {}", p.x, p.y, p.z);
        }
        for t in &o.mesh.triangles {
            let _ = writeln!(s, "f {} {} {}", t[0] as usize + base, t[1] as usize + base, t[2] as usize + base);
        }
        base += o.mesh.positions.len();
    }
    (s.into_bytes(), has_color.then_some(mtl))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quads_and_negative_indices() {
        let src = b"v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf -4 -3 -2 -1\n";
        let o = read(src, "x").unwrap();
        assert_eq!(o.len(), 1);
        assert_eq!(o[0].mesh.triangles.len(), 2);
    }

    #[test]
    fn uncoloured_after_coloured_and_hash_in_names() {
        let cube = crate::primitives::cuboid(Vec3::ONE);
        let objs = [
            IoObject::new("Red #1", cube.clone(), Some([255, 0, 0, 255])),
            IoObject::new("Plain", cube.clone(), None),
            IoObject::new("Red again", cube.clone(), Some([255, 0, 0, 255])),
        ];
        let (obj, mtl) = write(&objs, "t.mtl");
        assert!(mtl.unwrap().contains("newmtl default"));
        let back = read(&obj, "x").unwrap();
        assert_eq!(back.len(), 3);
        assert_eq!(back[0].name, "Red #1");
        assert_eq!(back.iter().map(|o| o.color).collect::<Vec<_>>(), [Some([255, 0, 0, 255]), None, Some([255, 0, 0, 255])]);
        assert!(back.iter().all(|o| o.mesh.positions.len() == 8 && o.mesh.volume() > 0.99));
    }

    #[test]
    fn groups_share_vertices_and_concave_faces() {
        // two groups using the same vertices; the second is a concave L-shaped hexagon
        let src = b"v 0 0 0\nv 2 0 0\nv 2 1 0\nv 1 1 0\nv 1 2 0\nv 0 2 0\ng a\nf 1 2 3\ng b\nf 3 4 5 6 1 2\n";
        let o = read(src, "x").unwrap();
        assert_eq!(o.len(), 2);
        assert_eq!(o[0].mesh.positions.len(), 3);
        assert_eq!(o[1].mesh.positions.len(), 6);
        assert_eq!(o[0].mesh.positions, [Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0), Vec3::new(2.0, 1.0, 0.0)]);
        assert!((o[1].mesh.surface_area() - 3.0).abs() < 1e-5);
    }
}
