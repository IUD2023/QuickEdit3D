//! File formats. Import returns one or more objects in world coordinates (mm).

pub mod obj;
pub mod ply;
pub mod stl;
pub mod threemf;

use crate::mesh::Mesh;
use crate::{Error, Result};
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct IoObject {
    pub name: String,
    /// World-space mesh, or local-space when `transform` is set.
    pub mesh: Mesh,
    /// sRGB colour, if the file carries one.
    pub color: Option<[u8; 4]>,
    /// Object placement (3MF build item). `None` = mesh is already in world space.
    pub transform: Option<glam::Mat4>,
    /// Group name (Simply3D project metadata).
    pub group: Option<String>,
    pub hidden: bool,
    pub locked: bool,
    /// Written by Simply3D: positions are meaningful as-is.
    pub keep_position: bool,
    /// A negative object: removes material from the solids it overlaps, never printed.
    pub hole: bool,
    /// Generator settings (JSON) of a generated shape, so it can be edited again.
    pub params: Option<String>,
}

/// How holes are written to 3MF files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SaveOptions {
    /// Cut the holes into the solids (works in every slicer) instead of writing them as
    /// negative parts (Bambu Studio / OrcaSlicer).
    pub cut_holes: bool,
    /// Store a picture of the plate (3MF), shown by slicers and the file manager.
    pub thumbnail: bool,
}

/// Bake every hole into the solids it overlaps (world space) and drop the holes.
/// Names, colours, groups and flags of the solids are kept.
pub fn apply_holes(objects: &[IoObject]) -> Result<Vec<IoObject>> {
    let holes: Vec<(Mesh, crate::Aabb)> = objects
        .iter()
        .filter(|o| o.hole)
        .map(|o| {
            let m = o.world_mesh();
            let b = m.bounds();
            (m, b)
        })
        .collect();
    let mut out = vec![];
    for o in objects.iter().filter(|o| !o.hole) {
        let mut mesh = o.world_mesh();
        let b = mesh.bounds();
        let cutters: Vec<Mesh> = holes.iter().filter(|(_, hb)| overlaps(&b, hb)).map(|(m, _)| m.clone()).collect();
        if !cutters.is_empty() {
            let before = mesh;
            mesh = crate::csg::boolean_many(&before, &cutters, crate::csg::BoolOp::Subtract)?;
            let tol = (mesh.bounds().size().length() * 0.002).clamp(0.05, 0.5);
            crate::paint::transfer(&before, &mut mesh, tol);
        }
        if mesh.is_empty() {
            continue;
        }
        out.push(IoObject { mesh, transform: None, ..o.clone() });
    }
    Ok(out)
}

/// Bounding boxes overlap (with a little tolerance).
pub fn overlaps(a: &crate::Aabb, b: &crate::Aabb) -> bool {
    (0..3).all(|k| a.min[k] < b.max[k] + 1e-4 && b.min[k] < a.max[k] + 1e-4)
}

impl IoObject {
    pub fn new(name: impl Into<String>, mesh: Mesh, color: Option<[u8; 4]>) -> Self {
        IoObject { name: name.into(), mesh, color, ..Default::default() }
    }
    /// Mesh with the placement applied.
    pub fn world_mesh(&self) -> Mesh {
        match self.transform {
            Some(m) => self.mesh.transformed(&m),
            None => self.mesh.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Stl,
    Obj,
    Ply,
    ThreeMf,
}

impl Format {
    pub const IMPORT_EXTS: [&'static str; 4] = ["stl", "obj", "ply", "3mf"];

    pub fn from_path(p: &Path) -> Option<Format> {
        match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "stl" => Some(Format::Stl),
            "obj" => Some(Format::Obj),
            "ply" => Some(Format::Ply),
            "3mf" => Some(Format::ThreeMf),
            _ => None,
        }
    }
    pub fn ext(&self) -> &'static str {
        match self {
            Format::Stl => "stl",
            Format::Obj => "obj",
            Format::Ply => "ply",
            Format::ThreeMf => "3mf",
        }
    }
    /// Whether the format keeps several separate objects (and colours).
    pub fn multi_object(&self) -> bool {
        matches!(self, Format::ThreeMf | Format::Obj)
    }
}

fn stem(p: &Path) -> String {
    p.file_stem().and_then(|s| s.to_str()).unwrap_or("Object").to_string()
}

pub fn load(path: &Path) -> Result<Vec<IoObject>> {
    let fmt = Format::from_path(path).ok_or_else(|| Error::Unsupported(path.display().to_string()))?;
    let bytes = std::fs::read(path)?;
    load_bytes(&bytes, fmt, &stem(path))
}

pub fn load_bytes(bytes: &[u8], fmt: Format, name: &str) -> Result<Vec<IoObject>> {
    let objs = match fmt {
        Format::Stl => vec![IoObject::new(name, stl::read(bytes)?, None)],
        Format::Obj => obj::read(bytes, name)?,
        Format::Ply => vec![IoObject::new(name, ply::read(bytes)?, None)],
        Format::ThreeMf => threemf::read(bytes)?,
    };
    let objs: Vec<_> = objs.into_iter().map(drop_non_finite).filter(|o| !o.mesh.is_empty()).collect();
    if objs.is_empty() {
        return Err(Error::Parse("file contains no (finite) triangles".into()));
    }
    Ok(objs)
}

/// Drop triangles touching inf/NaN vertices (they break every later operation), and the
/// whole mesh when its placement isn't finite.
fn drop_non_finite(mut o: IoObject) -> IoObject {
    if o.transform.is_some_and(|t| !t.is_finite()) {
        o.mesh = Mesh::default();
        return o;
    }
    let m = &mut o.mesh;
    if m.positions.iter().all(|p| p.is_finite()) {
        return o;
    }
    retain_tris(m, |pos, _, t| t.iter().all(|&i| pos.get(i as usize).is_some_and(|p| p.is_finite())));
    m.compact();
    o
}

/// Keep the triangles `keep(positions, index, triangle)` accepts, with their paint.
pub(crate) fn retain_tris(m: &mut Mesh, keep: impl Fn(&[glam::Vec3], usize, [u32; 3]) -> bool) {
    let painted = m.paint.len() == m.triangles.len();
    let mut k = 0;
    for i in 0..m.triangles.len() {
        if keep(&m.positions, i, m.triangles[i]) {
            m.triangles[k] = m.triangles[i];
            if painted {
                m.paint[k] = m.paint[i];
            }
            k += 1;
        }
    }
    m.triangles.truncate(k);
    if painted {
        m.paint.truncate(k);
    }
}

/// Triangulate polygon `idx` (indices into `positions`) into `out`. Convex polygons are
/// fanned; concave ones are ear-clipped in their plane (Newell normal).
pub(crate) fn triangulate_polygon(positions: &[glam::Vec3], idx: &[u32], out: &mut Vec<[u32; 3]>) {
    let n = idx.len();
    let fan = |out: &mut Vec<[u32; 3]>| {
        for k in 1..n.saturating_sub(1) {
            out.push([idx[0], idx[k], idx[k + 1]]);
        }
    };
    let pts: Option<Vec<glam::Vec3>> = idx.iter().map(|&i| positions.get(i as usize).copied()).collect();
    let Some(pts) = pts.filter(|_| n > 3) else { return fan(out) };
    let normal = (0..n).fold(glam::Vec3::ZERO, |a, k| {
        let (p, q) = (pts[k], pts[(k + 1) % n]);
        a + glam::Vec3::new((p.y - q.y) * (p.z + q.z), (p.z - q.z) * (p.x + q.x), (p.x - q.x) * (p.y + q.y))
    });
    let convex = (0..n).all(|k| {
        let (a, b, c) = (pts[k], pts[(k + 1) % n], pts[(k + 2) % n]);
        (b - a).cross(c - b).dot(normal) >= 0.0
    });
    if convex || !normal.is_finite() || normal.length_squared() == 0.0 {
        return fan(out);
    }
    let normal = normal.normalize();
    let (u, v) = normal.any_orthonormal_pair();
    let flat: Vec<f64> = pts.iter().flat_map(|p| [p.dot(u) as f64, p.dot(v) as f64]).collect();
    match earcutr::earcut(&flat, &[], 2) {
        Ok(t) if t.len() == 3 * (n - 2) => {
            for &tri in t.as_chunks::<3>().0 {
                // earcut picks its own winding: match the polygon's
                let w = (pts[tri[1]] - pts[tri[0]]).cross(pts[tri[2]] - pts[tri[0]]).dot(normal);
                let tri = if w < 0.0 { [tri[0], tri[2], tri[1]] } else { tri };
                out.push(tri.map(|k| idx[k]));
            }
        }
        _ => fan(out),
    }
}

pub fn save(path: &Path, objects: &[IoObject]) -> Result<()> {
    save_with(path, objects, SaveOptions::default())
}

pub fn save_with(path: &Path, objects: &[IoObject], opts: SaveOptions) -> Result<()> {
    let fmt = Format::from_path(path).ok_or_else(|| Error::Unsupported(path.display().to_string()))?;
    let bytes = save_bytes_with(objects, fmt, path, opts)?;
    write_atomic(path, &bytes)
}

/// Write to a temporary file next to `path`, then rename it over `path`, so a crash
/// mid-write never leaves a truncated file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let res = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    Ok(res?)
}

/// Encode. For OBJ a companion `.mtl` is written next to `path` when colours exist.
pub fn save_bytes(objects: &[IoObject], fmt: Format, path: &Path) -> Result<Vec<u8>> {
    save_bytes_with(objects, fmt, path, SaveOptions::default())
}

pub fn save_bytes_with(objects: &[IoObject], fmt: Format, path: &Path, opts: SaveOptions) -> Result<Vec<u8>> {
    if fmt == Format::ThreeMf {
        return threemf::write_with(objects, opts);
    }
    // the other formats have no placements or holes: bake them
    let baked: Vec<IoObject> = apply_holes(objects)?
        .into_iter()
        .map(|o| IoObject { name: o.name.clone(), mesh: o.world_mesh(), color: o.color, ..Default::default() })
        .collect();
    let objects = &baked[..];
    Ok(match fmt {
        Format::Stl => {
            let mut all = Mesh::default();
            for o in objects {
                all.append(&o.mesh);
            }
            stl::write_binary(&all, &stem(path))
        }
        Format::Ply => {
            let mut all = Mesh::default();
            for o in objects {
                all.append(&o.mesh);
            }
            ply::write_binary(&all)
        }
        Format::Obj => {
            let mtl_name = format!("{}.mtl", stem(path));
            let (obj, mtl) = obj::write(objects, &mtl_name);
            if let Some(mtl) = mtl {
                if path.parent().is_some() {
                    let _ = std::fs::write(path.with_extension("mtl"), mtl);
                }
            }
            obj
        }
        Format::ThreeMf => unreachable!(),
    })
}

pub(crate) fn parse_hex_color(s: &str) -> Option<[u8; 4]> {
    let s = s.trim().trim_start_matches('#');
    let h = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    match s.len() {
        6 => Some([h(0)?, h(2)?, h(4)?, 255]),
        8 => Some([h(0)?, h(2)?, h(4)?, h(6)?]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::analyze;
    use crate::primitives::{cuboid, sphere};
    use glam::Vec3;

    fn objs() -> Vec<IoObject> {
        let mut b = sphere(5.0, 24, 12);
        b.translate(Vec3::new(20.0, 0.0, 5.0));
        vec![
            IoObject::new("Cube & <friends>", cuboid(Vec3::splat(10.0)), Some([255, 0, 0, 255])),
            IoObject::new("Ball", b, Some([0, 128, 255, 255])),
        ]
    }

    #[test]
    fn roundtrip_all_formats() {
        let dir = std::env::temp_dir().join("b3d_io_test");
        std::fs::create_dir_all(&dir).unwrap();
        for fmt in [Format::Stl, Format::Obj, Format::Ply, Format::ThreeMf] {
            let p = dir.join(format!("t.{}", fmt.ext()));
            save(&p, &objs()).unwrap();
            let back = load(&p).unwrap();
            let total_vol: f64 = back.iter().map(|o| o.mesh.volume()).sum();
            let expect: f64 = objs().iter().map(|o| o.mesh.volume()).sum();
            assert!((total_vol - expect).abs() < 1e-2, "{fmt:?}: {total_vol} vs {expect}");
            for o in &back {
                assert!(analyze(&o.mesh).is_watertight(), "{fmt:?} {}", o.name);
            }
            if fmt.multi_object() {
                assert_eq!(back.len(), 2, "{fmt:?}");
                assert_eq!(back[0].name, "Cube & <friends>", "{fmt:?}");
                assert_eq!(back[1].color, Some([0, 128, 255, 255]), "{fmt:?}");
            }
        }
    }

    #[test]
    fn atomic_save_replaces_and_leaves_no_temp() {
        let dir = std::env::temp_dir().join(format!("s3d_atomic_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.stl");
        std::fs::write(&p, b"old").unwrap();
        save(&p, &objs()).unwrap();
        let tris: usize = objs().iter().map(|o| o.mesh.triangles.len()).sum();
        assert_eq!(load(&p).unwrap()[0].mesh.triangles.len(), tris);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        // a failed rename (target is a non-empty directory) cleans its temp file up
        let d = dir.join("sub.stl");
        std::fs::create_dir_all(d.join("x")).unwrap();
        assert!(save(&d, &objs()).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_finite_vertices_are_dropped() {
        let mut m = cuboid(Vec3::splat(2.0));
        m.positions.push(Vec3::new(f32::NAN, 0.0, 0.0));
        m.positions.push(Vec3::new(f32::INFINITY, 0.0, 0.0));
        let n = m.positions.len() as u32;
        m.triangles.push([0, n - 2, n - 1]);
        let back = load_bytes(&stl::write_binary(&m, "x"), Format::Stl, "x").unwrap();
        assert_eq!(back[0].mesh.triangles.len(), 12);
        assert!(back[0].mesh.positions.iter().all(|p| p.is_finite()));
        let bad = Mesh::new(vec![Vec3::NAN, Vec3::X, Vec3::Y], vec![[0, 1, 2]]);
        assert!(load_bytes(&stl::write_binary(&bad, "x"), Format::Stl, "x").is_err());
    }

    #[test]
    fn concave_polygon_is_ear_clipped() {
        // an L shape: fanning from some vertices would put a triangle outside it
        let p: Vec<Vec3> =
            [[0., 0.], [2., 0.], [2., 1.], [1., 1.], [1., 2.], [0., 2.]].iter().map(|c| Vec3::new(c[0], c[1], 0.0)).collect();
        for start in 0..6 {
            let idx: Vec<u32> = (0..6).map(|k| ((k + start) % 6) as u32).collect();
            let mut t = vec![];
            triangulate_polygon(&p, &idx, &mut t);
            assert_eq!(t.len(), 4);
            let m = Mesh::new(p.clone(), t);
            assert!((m.surface_area() - 3.0).abs() < 1e-5, "start {start}: {}", m.surface_area());
            assert!((0..4).all(|i| m.face_normal(i).z > 0.99), "winding kept");
        }
    }
}
