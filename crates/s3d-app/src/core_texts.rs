//! Texts that come from s3d-core (which stays English): marked here for translation,
//! translated with `tr()` where the app shows them.

use crate::i18n::{n_, tr};
use s3d_core::analysis::MeshReport;
use s3d_core::threads::{Fastener, FastenerKind};

/// Names of shapes, heads, nut shapes and thread profiles as s3d-core spells them.
#[allow(dead_code)]
const NAMES: &[&str] = &[
    n_("Cube"),
    n_("Cylinder"),
    n_("Cone"),
    n_("Sphere"),
    n_("Torus"),
    n_("Tube"),
    n_("Pyramid"),
    n_("Wedge"),
    n_("Bolt"),
    n_("Nut"),
    n_("Threaded rod"),
    n_("Threaded hole"),
    n_("Cap / jar lid"),
    n_("Threaded tube (jar neck)"),
    n_("Gear"),
    n_("Spring"),
    n_("Hinge"),
    n_("Snap-fit clip"),
    n_("Box with lid"),
    n_("Gridfinity bin"),
    n_("Gridfinity baseplate"),
    n_("Brick (LEGO-compatible)"),
    n_("Plate (LEGO-compatible)"),
    n_("Tile (LEGO-compatible)"),
    n_("Brick (DUPLO-compatible)"),
    n_("Plate (DUPLO-compatible)"),
    n_("Tile (DUPLO-compatible)"),
    n_("Hex"),
    n_("Socket"),
    n_("Countersunk"),
    n_("Round"),
    n_("Knurled"),
    n_("None"),
    n_("Square"),
    n_("60° V (metric / UNC)"),
    n_("Trapezoidal 30°"),
    n_("Buttress"),
    n_("Round (bottles, jars)"),
    n_("Printable 45° (no supports)"),
];

/// What's wrong with a mesh, translated (as `MeshReport::problems`).
pub fn problems(r: &MeshReport) -> Vec<String> {
    let mut v = Vec::new();
    if r.holes > 0 {
        v.push(trf!("{} hole(s) ({} open edges)", r.holes, r.boundary_edges));
    } else if r.boundary_edges > 0 {
        v.push(trf!("{} open edges", r.boundary_edges));
    }
    if r.non_manifold_edges > 0 {
        v.push(trf!("{} non-manifold edges", r.non_manifold_edges));
    }
    if r.flipped_edges > 0 {
        v.push(trf!("{} edges with inconsistent winding", r.flipped_edges));
    }
    if r.degenerate_triangles > 0 {
        v.push(trf!("{} degenerate triangles", r.degenerate_triangles));
    }
    if r.is_watertight() && r.volume_mm3 < 0.0 {
        v.push(tr("mesh is inside-out").to_string());
    }
    v
}

fn mm(v: f32) -> String {
    let s = format!("{:.2}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The default name of a fastener, translated (as `Fastener::label`).
pub fn fastener_label(f: &Fastener) -> String {
    let n = f.thread_name();
    match f.kind {
        FastenerKind::Bolt => trf!("{} × {} bolt", n, mm(f.length)),
        FastenerKind::Nut if f.cap > 0.0 => trf!("{} cap", n),
        FastenerKind::Rod if f.bore > 0.0 => trf!("{} × {} threaded tube", n, mm(f.length)),
        FastenerKind::Nut => trf!("{} nut", n),
        FastenerKind::Rod => trf!("{} × {} threaded rod", n, mm(f.length)),
        FastenerKind::ThreadedHole => trf!("{} threaded hole", n),
    }
}
