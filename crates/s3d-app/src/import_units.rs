//! "What units is this file in?" STL, OBJ and PLY files have no units: their numbers are
//! read as millimetres, but a part drawn in inches comes in 25.4× too small and one from
//! Blender (metres) 1000× too small. After such an import a small window asks (like
//! 3D Builder), showing the size each choice gives. 3MF files say their unit and are
//! never asked about.

use crate::app::App;
use crate::i18n::{n_, tr};
use egui::{Color32, RichText};
use glam::{Mat4, Vec2, Vec3};
use s3d_core::scene::{MeshHandle, ObjectId, Transform};
use s3d_core::Aabb;
use std::path::{Path, PathBuf};

/// The unit a unitless file was written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Unit {
    #[default]
    Mm,
    Cm,
    M,
    In,
}

impl Unit {
    pub const ALL: [Unit; 4] = [Unit::Mm, Unit::Cm, Unit::M, Unit::In];

    /// Millimetres per file unit.
    pub fn factor(self) -> f32 {
        match self {
            Unit::Mm => 1.0,
            Unit::Cm => 10.0,
            Unit::M => 1000.0,
            Unit::In => 25.4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Unit::Mm => n_("Millimetres (mm)"),
            Unit::Cm => n_("Centimetres (cm)"),
            Unit::M => n_("Metres (m)"),
            Unit::In => n_("Inches (in)"),
        }
    }
}

/// When to ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum AskUnits {
    Always,
    #[default]
    WhenWrong,
    Never,
}

impl AskUnits {
    pub const ALL: [AskUnits; 3] = [AskUnits::Always, AskUnits::WhenWrong, AskUnits::Never];

    pub fn label(self) -> &'static str {
        match self {
            AskUnits::Always => n_("Always"),
            AskUnits::WhenWrong => n_("Only when the size looks wrong"),
            AskUnits::Never => n_("Never"),
        }
    }
}

/// Files without units (everything we open except 3MF).
pub fn unitless(path: &Path) -> bool {
    matches!(s3d_core::io::Format::from_path(path), Some(f) if f != s3d_core::io::Format::ThreeMf)
}

/// Smaller than this (largest side, read as mm) it's surely not millimetres.
const TINY_MM: f32 = 3.0;

/// Whether a model whose largest side is `largest` (read as mm) is suspicious: under
/// 3 mm (nobody prints that; it's inches, metres or centimetres), or more than twice the
/// plate (micrometres, or a model that needs scaling down anyway).
pub fn looks_wrong(largest: f32, plate: Vec2) -> bool {
    largest < TINY_MM || largest > 2.0 * plate.max_element()
}

/// The most likely unit for a model whose largest side is `largest` (read as mm).
///
/// Only a tiny model is converted. Read in metres it must still fit the plate: a 0.2
/// "mm" model is most likely a 20 cm Blender export (Blender works in metres). If
/// metres would make it too big, inches (US CAD exports): 1.5 → 38 mm. Centimetres are
/// never guessed: a 10× mistake is rare and looks like inches in this range. A model
/// that's too big stays in millimetres (none of the choices makes it smaller).
pub fn guess(largest: f32, plate: Vec2) -> Unit {
    let fits = |u: Unit| largest * u.factor() <= plate.max_element();
    if largest <= 0.0 || largest >= TINY_MM {
        Unit::Mm
    } else if fits(Unit::M) {
        Unit::M
    } else {
        Unit::In
    }
}

/// The unit to pre-select: the guess when the size looks wrong, otherwise the unit
/// picked last time if the model still fits the plate in it, otherwise millimetres.
pub fn suggest(largest: f32, plate: Vec2, last: Unit) -> Unit {
    if looks_wrong(largest, plate) {
        guess(largest, plate)
    } else if largest * last.factor() <= plate.max_element() {
        last
    } else {
        Unit::Mm
    }
}

/// Whether a size (mm) is bigger than the printer.
pub fn too_big(size: Vec3, plate: Vec2, height: f32) -> bool {
    size.x > plate.x + 1e-3 || size.y > plate.y + 1e-3 || size.z > height + 1e-3
}

/// A length for the size line: about three significant digits, no trailing zeros
/// (25.4, 12, 645, 0.254).
pub fn fmt_len(v: f32) -> String {
    let s = if v >= 100.0 {
        format!("{v:.0}")
    } else if v >= 10.0 {
        format!("{v:.1}")
    } else if v >= 1.0 {
        format!("{v:.2}")
    } else {
        format!("{v:.3}")
    };
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

pub fn fmt_size(s: Vec3) -> String {
    format!("{} × {} × {} mm", fmt_len(s.x), fmt_len(s.y), fmt_len(s.z))
}

/// Where a group is scaled about: its bottom centre if the import centred it on an
/// empty plate (it stays centred), else the bottom of its left side (it was placed
/// beside the others and grows away from them). The bottom stays on the plate.
fn pivot(b: &Aabb, centred: bool) -> Vec3 {
    let x = if centred { b.center().x } else { b.min.x };
    Vec3::new(x, b.center().y, b.min.z)
}

/// What an object depends on: mesh, paint and placement.
type State = (u64, u64, Transform);

fn state(o: &s3d_core::Object) -> State {
    (o.mesh.id, o.mesh.paint_rev, o.transform)
}

/// The open question about the last import.
pub struct UnitsAsk {
    /// File names, for the title.
    pub files: Vec<String>,
    /// The objects of each file, in import order (laid out left to right).
    pub groups: Vec<Vec<ObjectId>>,
    /// The first file was centred on an empty plate.
    pub centred: bool,
    /// The largest file's size as imported (mm).
    pub size: Vec3,
    pub choice: Unit,
    /// The objects as imported: once one of them is moved, edited, deleted or undone,
    /// the question is dropped.
    states: Vec<(ObjectId, State)>,
}

impl App {
    /// After an import: ask about the unitless files, if the setting says so.
    /// `groups`: (file, its visible objects); `centred`: the plate was empty before.
    pub fn ask_units(&mut self, groups: Vec<(PathBuf, Vec<ObjectId>)>, centred: bool) {
        self.units_ask = None;
        let groups: Vec<_> = groups.into_iter().filter(|(p, ids)| unitless(p) && !ids.is_empty()).collect();
        if groups.is_empty() || self.settings.ask_units == AskUnits::Never {
            return;
        }
        let sizes: Vec<Vec3> = groups.iter().map(|(_, ids)| self.scene.bounds_of(ids)).filter(|b| !b.is_empty()).map(|b| b.size()).collect();
        let Some(size) = sizes.iter().copied().max_by(|a, b| a.max_element().total_cmp(&b.max_element())) else { return };
        let largest = size.max_element();
        let plate = self.settings.plate;
        if self.settings.ask_units == AskUnits::WhenWrong && !looks_wrong(largest, plate) {
            return;
        }
        let ids: Vec<ObjectId> = groups.iter().flat_map(|g| g.1.iter().copied()).collect();
        self.units_ask = Some(UnitsAsk {
            files: groups.iter().map(|(p, _)| p.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect(),
            groups: groups.into_iter().map(|g| g.1).collect(),
            centred,
            size,
            choice: suggest(largest, plate, self.settings.import_unit),
            states: ids.iter().filter_map(|id| self.scene.get(*id).map(|o| (*id, state(o)))).collect(),
        });
    }

    /// Scale the asked-about objects from millimetres to `unit`, as one undo step.
    fn apply_units(&mut self, ask: UnitsAsk, unit: Unit) {
        self.settings.import_unit = unit;
        let f = unit.factor();
        if unit == Unit::Mm {
            return;
        }
        self.checkpoint(n_("Units"));
        // files imported together sit side by side: each grows from its pivot and the
        // ones to its right move along by as much as it grew
        let mut shift = 0.0;
        for (i, ids) in ask.groups.iter().enumerate() {
            let b = self.scene.bounds_of(ids);
            if b.is_empty() {
                continue;
            }
            let d = Vec3::new(shift, 0.0, 0.0);
            let p = pivot(&b, ask.centred && i == 0) + d;
            for id in ids {
                let Some(o) = self.scene.get_mut(*id) else { continue };
                // baked into the mesh, so the object is really that size (scale stays 100%);
                // uniform scaling commutes with the object's rotation
                let mesh = o.mesh.mesh.transformed(&Mat4::from_scale(Vec3::splat(f)));
                o.mesh = MeshHandle::new(mesh);
                o.transform.translation = p + (o.transform.translation + d - p) * f;
            }
            shift = p.x + (b.max.x + shift - p.x) * f - b.max.x;
        }
        self.fit_on_next_frame = true;
        let n: usize = ask.groups.iter().map(|g| g.len()).sum();
        self.selection = ask.groups.into_iter().flatten().collect();
        self.info(trf!("Read in {}: {} object(s) scaled ×{}", tr(unit.label()), n, fmt_len(f)));
    }
}

/// The question, a small window under the ribbon. It doesn't block anything; closing it
/// keeps millimetres.
pub fn window(app: &mut App, ctx: &egui::Context) {
    let Some(ask) = &app.units_ask else { return };
    // the objects were moved, edited, deleted or undone since: the question is moot
    if ask.states.iter().any(|(id, s)| app.scene.get(*id).map(state).as_ref() != Some(s)) {
        app.units_ask = None;
        return;
    }
    let mut open = true;
    let mut apply = None;
    let (plate, height, dark) = (app.settings.plate, app.settings.plate_height, app.settings.dark);
    let warn_col = if dark { Color32::from_rgb(255, 190, 90) } else { Color32::from_rgb(170, 100, 0) };
    let ask = app.units_ask.as_mut().unwrap();
    let title = match ask.files.as_slice() {
        [one] => trf!("What units is {} in?", one),
        many => trf!("What units are these {} files in?", many.len()),
    };
    egui::Window::new(RichText::new(title).strong())
        .id(egui::Id::new("import_units"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_TOP, [0.0, 90.0])
        .show(ctx, |ui| {
            if ask.files.len() > 1 {
                ui.weak(ask.files.join(", "));
                ui.weak(tr("The unit is used for all of them; the sizes are of the largest."));
            }
            ui.weak(tr("STL, OBJ and PLY files don't say their unit; QuickEdit3D reads them as millimetres."));
            ui.add_space(4.0);
            egui::Grid::new("units_grid").num_columns(2).show(ui, |ui| {
                for u in Unit::ALL {
                    ui.radio_value(&mut ask.choice, u, tr(u.label()));
                    let s = ask.size * u.factor();
                    ui.horizontal(|ui| {
                        ui.label(fmt_size(s));
                        if too_big(s, plate, height) {
                            ui.label(RichText::new(tr("bigger than the printer")).color(warn_col));
                        }
                    });
                    ui.end_row();
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button(RichText::new(tr("Apply")).strong()).clicked() {
                    apply = Some(ask.choice);
                }
                if ui.button(tr("Keep millimetres")).clicked() {
                    apply = Some(Unit::Mm);
                }
            });
            ui.weak(tr("Settings ▸ Ask for units when importing STL, OBJ, PLY"));
        });
    if let Some(u) = apply {
        let ask = app.units_ask.take().unwrap();
        app.apply_units(ask, u);
    } else if !open {
        app.units_ask = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLATE: Vec2 = Vec2::new(256.0, 256.0);

    #[test]
    fn factors() {
        assert_eq!(Unit::Mm.factor(), 1.0);
        assert_eq!(Unit::Cm.factor(), 10.0);
        assert_eq!(Unit::M.factor(), 1000.0);
        assert_eq!(Unit::In.factor(), 25.4);
    }

    #[test]
    fn size_check() {
        assert!(!looks_wrong(25.4, PLATE));
        assert!(!looks_wrong(3.0, PLATE));
        assert!(!looks_wrong(500.0, PLATE));
        assert!(looks_wrong(2.9, PLATE));
        assert!(looks_wrong(0.2, PLATE));
        assert!(looks_wrong(513.0, PLATE));
        assert!(looks_wrong(50_000.0, PLATE));
    }

    #[test]
    fn guesses() {
        // normal and huge sizes stay mm
        assert_eq!(guess(40.0, PLATE), Unit::Mm);
        assert_eq!(guess(5000.0, PLATE), Unit::Mm);
        // a 20 cm Blender model, a 5 mm one
        assert_eq!(guess(0.2, PLATE), Unit::M);
        assert_eq!(guess(0.005, PLATE), Unit::M);
        // 1.5 in = 38 mm (1.5 m wouldn't fit)
        assert_eq!(guess(1.5, PLATE), Unit::In);
        assert_eq!(guess(0.3, PLATE), Unit::In);
        // a bigger printer takes the metres reading further
        assert_eq!(guess(0.3, Vec2::new(350.0, 350.0)), Unit::M);
        assert_eq!(guess(0.0, PLATE), Unit::Mm);
    }

    #[test]
    fn suggestions() {
        // looks wrong: the guess wins over the last choice
        assert_eq!(suggest(1.5, PLATE, Unit::Cm), Unit::In);
        // looks right: last choice if it still fits, else mm
        assert_eq!(suggest(5.0, PLATE, Unit::In), Unit::In);
        assert_eq!(suggest(100.0, PLATE, Unit::In), Unit::Mm);
        assert_eq!(suggest(100.0, PLATE, Unit::Mm), Unit::Mm);
    }

    #[test]
    fn plate_limits() {
        assert!(!too_big(Vec3::new(256.0, 256.0, 256.0), PLATE, 256.0));
        assert!(too_big(Vec3::new(645.0, 10.0, 10.0), PLATE, 256.0));
        assert!(too_big(Vec3::new(10.0, 10.0, 300.0), PLATE, 256.0));
    }

    #[test]
    fn lengths() {
        assert_eq!(fmt_size(Vec3::new(25.4, 12.0, 3.0)), "25.4 × 12 × 3 mm");
        assert_eq!(fmt_size(Vec3::new(25.4, 12.0, 3.0) * 25.4), "645 × 305 × 76.2 mm");
        assert_eq!(fmt_len(0.254), "0.254");
        assert_eq!(fmt_len(1000.0), "1000");
    }

    #[test]
    fn pivots() {
        let b = Aabb { min: Vec3::new(-10.0, -4.0, 0.0), max: Vec3::new(10.0, 4.0, 2.0) };
        assert_eq!(pivot(&b, true), Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(pivot(&b, false), Vec3::new(-10.0, 0.0, 0.0));
    }

    #[test]
    fn unitless_formats() {
        assert!(unitless(Path::new("a.STL")));
        assert!(unitless(Path::new("a.obj")));
        assert!(unitless(Path::new("a.ply")));
        assert!(!unitless(Path::new("a.3mf")));
    }
}
