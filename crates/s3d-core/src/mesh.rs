use glam::{Mat4, Vec3};

/// Axis-aligned bounding box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub const EMPTY: Aabb = Aabb { min: Vec3::splat(f32::INFINITY), max: Vec3::splat(f32::NEG_INFINITY) };

    pub fn from_points<'a>(pts: impl IntoIterator<Item = &'a Vec3>) -> Aabb {
        let mut b = Aabb::EMPTY;
        for p in pts {
            b.grow(*p);
        }
        b
    }
    pub fn grow(&mut self, p: Vec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }
    pub fn union(&self, o: &Aabb) -> Aabb {
        Aabb { min: self.min.min(o.min), max: self.max.max(o.max) }
    }
    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x
    }
    pub fn size(&self) -> Vec3 {
        if self.is_empty() {
            Vec3::ZERO
        } else {
            self.max - self.min
        }
    }
    pub fn center(&self) -> Vec3 {
        if self.is_empty() {
            Vec3::ZERO
        } else {
            (self.min + self.max) * 0.5
        }
    }
    pub fn corners(&self) -> [Vec3; 8] {
        let (a, b) = (self.min, self.max);
        [
            Vec3::new(a.x, a.y, a.z),
            Vec3::new(b.x, a.y, a.z),
            Vec3::new(b.x, b.y, a.z),
            Vec3::new(a.x, b.y, a.z),
            Vec3::new(a.x, a.y, b.z),
            Vec3::new(b.x, a.y, b.z),
            Vec3::new(b.x, b.y, b.z),
            Vec3::new(a.x, b.y, b.z),
        ]
    }
    pub fn transformed(&self, m: &Mat4) -> Aabb {
        if self.is_empty() {
            return *self;
        }
        Aabb::from_points(self.corners().iter().map(|c| m.transform_point3(*c)).collect::<Vec<_>>().iter())
    }
    /// Slab test. Returns entry distance along the ray.
    pub fn ray_hit(&self, origin: Vec3, dir: Vec3) -> Option<f32> {
        if self.is_empty() {
            return None;
        }
        let (tmin, tmax) = slab(self.min, self.max, origin, dir.recip());
        (tmax >= tmin.max(0.0)).then_some(tmin.max(0.0))
    }
}

/// Ray / box slab interval (entry, exit) for `inv` = 1 / direction. A ray parallel to an
/// axis (inv = ±inf) that starts on one of the box's planes gives 0 * inf = NaN; that axis
/// then doesn't limit the interval (the origin is within the slab).
#[inline]
pub(crate) fn slab(min: Vec3, max: Vec3, o: Vec3, inv: Vec3) -> (f32, f32) {
    let (mut t0, mut t1) = (f32::NEG_INFINITY, f32::INFINITY);
    for k in 0..3 {
        let a = (min[k] - o[k]) * inv[k];
        let b = (max[k] - o[k]) * inv[k];
        if a.is_nan() || b.is_nan() {
            continue;
        }
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
    }
    (t0, t1)
}

/// Indexed triangle mesh. Counter-clockwise winding = outward facing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub positions: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    /// Painted colour per triangle (packed sRGBA, see [`crate::paint::pack`]; 0 = the
    /// object's own colour). Empty = not painted. Ignored unless it has one entry per
    /// triangle, so operations that rebuild triangles simply drop it.
    pub paint: Vec<u32>,
}

impl Mesh {
    pub fn new(positions: Vec<Vec3>, triangles: Vec<[u32; 3]>) -> Self {
        Self { positions, triangles, paint: vec![] }
    }

    /// Whether any triangle is painted.
    pub fn is_painted(&self) -> bool {
        self.paint.len() == self.triangles.len() && self.paint.iter().any(|&c| c != 0)
    }
    /// Paint of triangle `i` (0 = none).
    pub fn paint_of(&self, i: usize) -> u32 {
        if self.paint.len() == self.triangles.len() {
            self.paint[i]
        } else {
            0
        }
    }
    /// Make sure there is one paint entry per triangle (keeping valid paint).
    pub fn paint_mut(&mut self) -> &mut Vec<u32> {
        if self.paint.len() != self.triangles.len() {
            self.paint = vec![0; self.triangles.len()];
        }
        &mut self.paint
    }
    /// Drop paint that doesn't match the triangles, or that is all blank.
    pub fn tidy_paint(&mut self) {
        if !self.is_painted() {
            self.paint.clear();
        }
    }

    /// Build from a triangle soup (3 positions per triangle). Vertices are welded exactly.
    pub fn from_soup(tris: &[[Vec3; 3]]) -> Self {
        let mut m = Mesh::default();
        let mut map: std::collections::HashMap<[u32; 3], u32> = std::collections::HashMap::new();
        for t in tris {
            let mut idx = [0u32; 3];
            for (k, p) in t.iter().enumerate() {
                // canonicalise -0.0 so it welds with 0.0
                let key = [(p.x + 0.0).to_bits(), (p.y + 0.0).to_bits(), (p.z + 0.0).to_bits()];
                idx[k] = *map.entry(key).or_insert_with(|| {
                    m.positions.push(*p);
                    (m.positions.len() - 1) as u32
                });
            }
            m.triangles.push(idx);
        }
        m
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }
    pub fn tri(&self, i: usize) -> [Vec3; 3] {
        let t = self.triangles[i];
        [self.positions[t[0] as usize], self.positions[t[1] as usize], self.positions[t[2] as usize]]
    }
    pub fn face_normal(&self, i: usize) -> Vec3 {
        let [a, b, c] = self.tri(i);
        (b - a).cross(c - a).normalize_or_zero()
    }
    pub fn bounds(&self) -> Aabb {
        Aabb::from_points(self.positions.iter())
    }
    /// Signed volume (positive for closed, outward-oriented meshes).
    pub fn volume(&self) -> f64 {
        self.triangles
            .iter()
            .map(|t| {
                let a = self.positions[t[0] as usize].as_dvec3();
                let b = self.positions[t[1] as usize].as_dvec3();
                let c = self.positions[t[2] as usize].as_dvec3();
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }
    pub fn surface_area(&self) -> f64 {
        (0..self.triangles.len())
            .map(|i| {
                let [a, b, c] = self.tri(i);
                ((b - a).as_dvec3().cross((c - a).as_dvec3())).length() * 0.5
            })
            .sum()
    }
    pub fn transformed(&self, m: &Mat4) -> Mesh {
        let mut out = self.clone();
        out.transform(m);
        out
    }
    /// Apply a matrix to all vertices. Flips winding if the matrix mirrors.
    pub fn transform(&mut self, m: &Mat4) {
        for p in &mut self.positions {
            *p = m.transform_point3(*p);
        }
        if m.determinant() < 0.0 {
            self.flip();
        }
    }
    pub fn translate(&mut self, d: Vec3) {
        for p in &mut self.positions {
            *p += d;
        }
    }
    pub fn flip(&mut self) {
        for t in &mut self.triangles {
            t.swap(1, 2);
        }
    }
    pub fn append(&mut self, other: &Mesh) {
        if self.is_painted() || other.is_painted() {
            let mut p: Vec<u32> = (0..self.triangles.len()).map(|i| self.paint_of(i)).collect();
            p.extend((0..other.triangles.len()).map(|i| other.paint_of(i)));
            self.paint = p;
        } else {
            self.paint.clear();
        }
        let off = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.triangles.extend(other.triangles.iter().map(|t| [t[0] + off, t[1] + off, t[2] + off]));
    }
    /// Drop vertices not referenced by any triangle.
    pub fn compact(&mut self) {
        let mut remap = vec![u32::MAX; self.positions.len()];
        let mut pos = Vec::with_capacity(self.positions.len());
        for t in &mut self.triangles {
            for v in t.iter_mut() {
                let r = &mut remap[*v as usize];
                if *r == u32::MAX {
                    *r = pos.len() as u32;
                    pos.push(self.positions[*v as usize]);
                }
                *v = *r;
            }
        }
        self.positions = pos;
    }
    /// Keep the triangles whose `keep` entry is true (paint stays in step).
    pub fn retain_triangles(&mut self, keep: &[bool]) {
        if self.paint.len() == self.triangles.len() {
            let mut k = 0;
            self.paint.retain(|_| {
                k += 1;
                keep[k - 1]
            });
        }
        let mut k = 0;
        self.triangles.retain(|_| {
            k += 1;
            keep[k - 1]
        });
    }
    /// Add triangles; painted meshes give them no paint (0).
    pub fn push_triangles(&mut self, tris: impl IntoIterator<Item = [u32; 3]>) {
        let painted = self.paint.len() == self.triangles.len() && !self.paint.is_empty();
        self.triangles.extend(tris);
        if painted {
            self.paint.resize(self.triangles.len(), 0);
        }
    }

    /// Möller–Trumbore ray cast. Returns (distance, triangle index).
    pub fn ray_cast(&self, origin: Vec3, dir: Vec3) -> Option<(f32, usize)> {
        self.ray_cast_where(origin, dir, |_| true)
    }

    /// Nearest hit whose (local) hit point passes `accept` — e.g. to skip a clipped region.
    pub fn ray_cast_where(&self, origin: Vec3, dir: Vec3, accept: impl Fn(Vec3) -> bool) -> Option<(f32, usize)> {
        self.bounds().ray_hit(origin, dir)?;
        let mut best: Option<(f32, usize)> = None;
        for i in 0..self.triangles.len() {
            let [a, b, c] = self.tri(i);
            if let Some(t) = crate::bvh::ray_triangle(origin, dir, a, b, c) {
                if best.is_none_or(|(bt, _)| t < bt) && accept(origin + dir * t) {
                    best = Some((t, i));
                }
            }
        }
        best
    }

    /// Component of each triangle (by shared vertex indices) and the number of components.
    /// Components are numbered in a stable order (by their union-find root).
    pub fn component_labels(&self) -> (Vec<u32>, usize) {
        let n = self.positions.len();
        let mut parent: Vec<u32> = (0..n as u32).collect();
        fn find(p: &mut [u32], mut x: u32) -> u32 {
            while p[x as usize] != x {
                p[x as usize] = p[p[x as usize] as usize];
                x = p[x as usize];
            }
            x
        }
        for t in &self.triangles {
            let a = find(&mut parent, t[0]);
            for &v in &t[1..] {
                let b = find(&mut parent, v);
                if a != b {
                    parent[b as usize] = a;
                }
            }
        }
        let roots: Vec<u32> = self.triangles.iter().map(|t| find(&mut parent, t[0])).collect();
        // number the roots in increasing order
        let mut id = vec![u32::MAX; n];
        for &r in &roots {
            id[r as usize] = 0;
        }
        let mut count = 0usize;
        for v in id.iter_mut().filter(|v| **v == 0) {
            *v = count as u32;
            count += 1;
        }
        (roots.iter().map(|&r| id[r as usize]).collect(), count)
    }

    /// Split into connected components (by shared vertex indices).
    pub fn connected_components(&self) -> Vec<Mesh> {
        let (label, count) = self.component_labels();
        let painted = self.is_painted();
        let mut out = vec![Mesh::default(); count];
        // a vertex belongs to one component only, so one remap serves them all
        let mut remap = vec![u32::MAX; self.positions.len()];
        for (i, t) in self.triangles.iter().enumerate() {
            let m = &mut out[label[i] as usize];
            let mut nt = [0u32; 3];
            for (k, &v) in t.iter().enumerate() {
                let r = &mut remap[v as usize];
                if *r == u32::MAX {
                    *r = m.positions.len() as u32;
                    m.positions.push(self.positions[v as usize]);
                }
                nt[k] = *r;
            }
            m.triangles.push(nt);
            if painted {
                m.paint.push(self.paint[i]);
            }
        }
        for m in &mut out {
            m.tidy_paint();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives;

    #[test]
    fn cube_volume_and_area() {
        let m = primitives::cuboid(Vec3::new(10.0, 20.0, 30.0));
        assert!((m.volume() - 6000.0).abs() < 1e-6);
        assert!((m.surface_area() - 2200.0).abs() < 1e-6);
    }

    #[test]
    fn ray_cast_hits_cube() {
        let m = primitives::cuboid(Vec3::splat(2.0));
        let (t, _) = m.ray_cast(Vec3::new(0.0, 0.0, 10.0), -Vec3::Z).unwrap();
        assert!((t - 9.0).abs() < 1e-5);
    }

    #[test]
    fn ray_along_a_face_plane_hits_the_box() {
        // straight down from a point on the box's side plane: 0 * inf must not reject it
        let b = Aabb { min: Vec3::ZERO, max: Vec3::ONE };
        assert_eq!(b.ray_hit(Vec3::new(0.0, 0.5, 5.0), -Vec3::Z), Some(4.0));
        assert_eq!(b.ray_hit(Vec3::new(1.0, 1.0, 5.0), -Vec3::Z), Some(4.0));
        assert_eq!(b.ray_hit(Vec3::new(1.5, 0.5, 5.0), -Vec3::Z), None);
        assert_eq!(Aabb::EMPTY.ray_hit(Vec3::ZERO, Vec3::Z), None);
    }

    #[test]
    fn mirror_keeps_volume_positive() {
        let mut m = primitives::cuboid(Vec3::splat(2.0));
        m.transform(&Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)));
        assert!(m.volume() > 0.0);
    }

    #[test]
    fn components() {
        let mut m = primitives::cuboid(Vec3::splat(1.0));
        let mut b = primitives::cuboid(Vec3::splat(1.0));
        b.translate(Vec3::X * 5.0);
        m.append(&b);
        assert_eq!(m.connected_components().len(), 2);
    }

    #[test]
    fn many_components_keep_paint() {
        // thousands of specks must split quickly, each keeping its own paint
        let mut m = Mesh::default();
        for i in 0..5000 {
            let mut b = primitives::cuboid(Vec3::splat(0.1));
            b.translate(Vec3::new((i % 100) as f32, (i / 100) as f32, 0.0));
            b.paint = vec![i as u32 + 1; b.triangles.len()];
            m.append(&b);
        }
        let parts = m.connected_components();
        assert_eq!(parts.len(), 5000);
        for p in &parts {
            assert_eq!(p.positions.len(), 8);
            assert_eq!(p.triangles.len(), 12);
            assert_eq!(p.paint.len(), 12);
            assert!(p.paint.iter().all(|&c| c == p.paint[0]));
            assert!((p.volume() - 0.001).abs() < 1e-6);
        }
        let (_, n) = m.component_labels();
        assert_eq!(n, 5000);
    }
}
