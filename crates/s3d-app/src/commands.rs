//! Every action in one registry, searchable from the command palette (Ctrl+K).

use crate::app::{App, GizmoKind, Tool};
use crate::i18n::{n_, tr};
use crate::camera::ViewPreset;
use crate::preview::PreviewKind;
use crate::text_tool::TextMode;
use egui::{Color32, Key, Modifiers, RichText};
use s3d_core::csg::BoolOp;
use s3d_core::primitives::{Edge, EdgeKind, Primitive};

pub struct Command {
    /// English name: the identifier (kept in settings.recent_commands); shown via `label()`.
    pub name: &'static str,
    pub group: &'static str,
    pub keys: &'static str,
    pub enabled: fn(&App) -> bool,
    pub run: fn(&mut App, &egui::Context),
}

impl Command {
    /// The name in the current language.
    pub fn label(&self) -> &'static str {
        tr(self.name)
    }

    /// Search score against the translated and the English name (and the group).
    pub fn matches(&self, query: &str) -> Option<i32> {
        let (name, group) = (tr(self.name), tr(self.group));
        let s = score(query, name).or_else(|| score(query, &format!("{group} {name}")).map(|s| s - 10));
        if name == self.name {
            return s;
        }
        let en = score(query, self.name).or_else(|| score(query, &format!("{} {}", self.group, self.name)).map(|s| s - 10));
        s.max(en)
    }
}

fn always(_: &App) -> bool {
    true
}
fn has_sel(a: &App) -> bool {
    !a.selection.is_empty()
}
fn two_sel(a: &App) -> bool {
    a.selection.len() >= 2
}
fn three_sel(a: &App) -> bool {
    a.selection.len() >= 3
}
fn has_objects(a: &App) -> bool {
    !a.scene.objects.is_empty()
}

macro_rules! cmd {
    ($group:expr, $name:expr, $keys:expr, $en:expr, $run:expr) => {
        Command { group: $group, name: $name, keys: $keys, enabled: $en, run: $run }
    };
}

pub fn all() -> Vec<Command> {
    let mut v = vec![
        // file
        cmd!(n_("File"), n_("New plate"), "Ctrl+N", always, |a, _| a.request_new_plate()),
        cmd!(n_("File"), n_("Open / import…"), "Ctrl+O", always, |a, c| a.open_dialog(c)),
        cmd!(n_("File"), n_("Save"), "Ctrl+S", has_objects, |a, c| {
            a.save(c);
        }),
        cmd!(n_("File"), n_("Save as…"), "Ctrl+Shift+S", has_objects, |a, c| {
            a.save_as_dialog(c, false);
        }),
        cmd!(n_("File"), n_("Print: check the plate and open it in a slicer"), "Ctrl+P", has_objects, |a, _| a.open_print()),
        cmd!(n_("Help"), n_("Check for updates"), "", always, |a, _| a.check_updates(true)),
        cmd!(n_("File"), n_("Export selection…"), "", has_sel, |a, c| {
            a.save_as_dialog(c, true);
        }),
        cmd!(n_("File"), n_("Settings…"), "", always, |a, _| a.show_settings = true),
        // edit
        cmd!(n_("Edit"), n_("Undo"), "Ctrl+Z", |a| a.history.can_undo(), |a, _| a.undo()),
        cmd!(n_("Edit"), n_("Redo"), "Ctrl+Y", |a| a.history.can_redo(), |a, _| a.redo()),
        cmd!(n_("Edit"), n_("Select all"), "Ctrl+A", has_objects, |a, _| a.select_all()),
        cmd!(n_("Edit"), n_("Deselect"), "Esc", has_sel, |a, _| a.selection.clear()),
        cmd!(n_("Edit"), n_("Copy"), "Ctrl+C", has_sel, |a, c| a.copy_command(c)),
        cmd!(n_("Edit"), n_("clipboard|Cut"), "Ctrl+X", has_sel, |a, c| a.cut_selected(c)),
        cmd!(n_("Edit"), n_("Paste"), "Ctrl+V", |_| crate::clipboard::has_content(), |a, c| a.paste(c)),
        cmd!(n_("Edit"), n_("Duplicate"), "Ctrl+D", has_sel, |a, _| a.duplicate_selected()),
        cmd!(n_("Edit"), n_("Delete"), "Del", has_sel, |a, _| a.delete_selected()),
        // transform
        cmd!(n_("Transform"), n_("Move tool"), "W", always, |a, _| {
            a.tool = Tool::Select;
            a.gizmo_kind = GizmoKind::Move
        }),
        cmd!(n_("Transform"), n_("Rotate tool"), "E", always, |a, _| {
            a.tool = Tool::Select;
            a.gizmo_kind = GizmoKind::Rotate
        }),
        cmd!(n_("Transform"), n_("Scale tool"), "R", always, |a, _| {
            a.tool = Tool::Select;
            a.gizmo_kind = GizmoKind::Scale
        }),
        cmd!(n_("Transform"), n_("Hide gizmo"), "Q", always, |a, _| a.gizmo_kind = GizmoKind::Off),
        cmd!(n_("Transform"), n_("Toggle grid snapping"), "", always, |a, _| a.settings.snap_enabled = !a.settings.snap_enabled),
        cmd!(n_("Transform"), n_("Toggle object snapping"), "", always, |a, _| a.settings.snap_objects = !a.settings.snap_objects),
        cmd!(n_("View"), n_("Mouse: 3D Builder style (left-drag orbits)"), "", always, |a, _| a.settings.left_drag = crate::app::LeftDrag::Orbit),
        cmd!(n_("View"), n_("Mouse: CAD style (left-drag box-selects)"), "", always, |a, _| a.settings.left_drag = crate::app::LeftDrag::BoxSelect),
        cmd!(n_("Transform"), n_("Drop to plate"), "D", has_sel, |a, _| a.drop_selected()),
        cmd!(n_("Transform"), n_("Centre on plate"), "", has_sel, |a, _| a.center_selected_on_plate()),
        cmd!(n_("Transform"), n_("Move back onto the plate"), "", has_sel, |a, _| {
            let ids = a.selection.clone();
            a.fit_onto_plate(&ids)
        }),
        cmd!(n_("Transform"), n_("Lay flat on face"), "L", always, |a, _| a.tool = Tool::LayFlat),
        cmd!(n_("Transform"), n_("Reset rotation & scale"), "", has_sel, |a, _| a.reset_transform_selected()),
        cmd!(n_("Transform"), n_("Bake rotation & scale into the shape"), "", has_sel, |a, _| a.bake_selected()),
        cmd!(n_("Transform"), n_("Rotate 90° around X"), "", has_sel, |a, _| a.rotate_selection(0, 90.0)),
        cmd!(n_("Transform"), n_("Rotate 90° around Y"), "", has_sel, |a, _| a.rotate_selection(1, 90.0)),
        cmd!(n_("Transform"), n_("Rotate 90° around Z"), "", has_sel, |a, _| a.rotate_selection(2, 90.0)),
        cmd!(n_("Transform"), n_("Mirror X"), "", has_sel, |a, _| a.mirror_selected(0)),
        cmd!(n_("Transform"), n_("Mirror Y"), "", has_sel, |a, _| a.mirror_selected(1)),
        cmd!(n_("Transform"), n_("Mirror Z"), "", has_sel, |a, _| a.mirror_selected(2)),
        // arrange
        cmd!(n_("Arrange"), n_("Align left (X min)"), "", two_sel, |a, _| a.align(0, 0)),
        cmd!(n_("Arrange"), n_("Align centres X"), "", two_sel, |a, _| a.align(0, 1)),
        cmd!(n_("Arrange"), n_("Align right (X max)"), "", two_sel, |a, _| a.align(0, 2)),
        cmd!(n_("Arrange"), n_("Align front (Y min)"), "", two_sel, |a, _| a.align(1, 0)),
        cmd!(n_("Arrange"), n_("Align centres Y"), "", two_sel, |a, _| a.align(1, 1)),
        cmd!(n_("Arrange"), n_("Align back (Y max)"), "", two_sel, |a, _| a.align(1, 2)),
        cmd!(n_("Arrange"), n_("Align bottoms (Z min)"), "", two_sel, |a, _| a.align(2, 0)),
        cmd!(n_("Arrange"), n_("Align centres Z"), "", two_sel, |a, _| a.align(2, 1)),
        cmd!(n_("Arrange"), n_("Align tops (Z max)"), "", two_sel, |a, _| a.align(2, 2)),
        cmd!(n_("Arrange"), n_("Orient: turn parts for the least overhang"), "", has_objects, |a, _| a.auto_orient_selected()),
        cmd!(n_("Arrange"), n_("Arrange: pack the parts on the plate"), "A", has_objects, |a, _| {
            let g = a.settings.arrange_gap;
            a.auto_arrange(g)
        }),
        cmd!(n_("Arrange"), n_("Distribute along X"), "", three_sel, |a, _| a.distribute(0)),
        cmd!(n_("Arrange"), n_("Distribute along Y"), "", three_sel, |a, _| a.distribute(1)),
        cmd!(n_("Arrange"), n_("Distribute along Z"), "", three_sel, |a, _| a.distribute(2)),
        cmd!(n_("Arrange"), n_("Array copies…"), "", has_sel, |a, _| {
            a.tool = Tool::Select;
            a.array_open = true
        }),
        // combine
        cmd!(n_("Combine"), n_("Merge (join into one solid)"), "", two_sel, |a, c| a.boolean_selected(c, BoolOp::Union)),
        cmd!(n_("Combine"), n_("Subtract"), "", two_sel, |a, c| a.boolean_selected(c, BoolOp::Subtract)),
        cmd!(n_("Combine"), n_("Intersect"), "", two_sel, |a, c| a.boolean_selected(c, BoolOp::Intersect)),
        cmd!(n_("Combine"), n_("Combine (into one object, no boolean)"), "", two_sel, |a, _| a.merge_selected()),
        cmd!(n_("Combine"), n_("Separate into loose parts"), "", has_sel, |a, c| a.split_selected(c)),
        cmd!(n_("Combine"), n_("Cut with plane…"), "", has_sel, |a, _| a.start_cut()),
        // mesh
        cmd!(n_("Mesh"), n_("Simplify (preview)"), "", has_sel, |a, _| {
            a.start_preview(PreviewKind::Simplify)
        }),
        cmd!(n_("Mesh"), n_("Smooth (preview)"), "", has_sel, |a, _| {
            a.start_preview(PreviewKind::Smooth)
        }),
        cmd!(n_("Mesh"), n_("Round edges / bevel (preview)"), "", has_sel, |a, _| {
            a.start_preview(PreviewKind::Round)
        }),
        cmd!(n_("Mesh"), n_("Make solid: rebuild broken / open meshes as one closed solid (preview)"), "", has_sel, |a, _| {
            a.start_preview(PreviewKind::MakeSolid)
        }),
        cmd!(n_("Mesh"), n_("Remesh: even triangles (preview)"), "", has_sel, |a, _| {
            a.mesh_tools.solid_adaptive = false;
            a.start_preview(PreviewKind::MakeSolid)
        }),
        cmd!(n_("Mesh"), n_("Pattern / lattice: wireframe, Voronoi, gyroid (preview)"), "", has_sel, |a, _| {
            a.start_preview(PreviewKind::Pattern)
        }),
        cmd!(n_("Mesh"), n_("Hollow: shell with wall thickness (preview)"), "", has_sel, |a, _| {
            a.start_preview(PreviewKind::Hollow)
        }),
        cmd!(n_("Mesh"), n_("Extrude down to the plate (preview)"), "", has_sel, |a, _| {
            a.start_extrude_down()
        }),
        cmd!(n_("Mesh"), n_("Support fins under holes and slots (preview)"), "", has_sel, |a, _| {
            a.start_preview(PreviewKind::Fins)
        }),
        cmd!(n_("Mesh"), n_("Apply preview"), "Enter", |a| a.preview.is_some(), |a, _| a.apply_preview()),
        cmd!(n_("Mesh"), n_("Cancel preview"), "Esc", |a| a.preview.is_some(), |a, _| a.cancel_preview()),
        cmd!(n_("Mesh"), n_("Repair"), "", has_sel, |a, c| a.repair_selected(c)),
        cmd!(n_("Mesh"), n_("Analyse mesh (side panel → Health)"), "", has_sel, |a, _| a.settings.sidebar = true),
        // view
        cmd!(n_("View"), n_("Front view"), "1", always, |a, _| a.settings.camera.set_preset(ViewPreset::Front)),
        cmd!(n_("View"), n_("Back view"), "", always, |a, _| a.settings.camera.set_preset(ViewPreset::Back)),
        cmd!(n_("View"), n_("Left view"), "", always, |a, _| a.settings.camera.set_preset(ViewPreset::Left)),
        cmd!(n_("View"), n_("Right view"), "3", always, |a, _| a.settings.camera.set_preset(ViewPreset::Right)),
        cmd!(n_("View"), n_("Top view"), "7", always, |a, _| a.settings.camera.set_preset(ViewPreset::Top)),
        cmd!(n_("View"), n_("Bottom view"), "", always, |a, _| a.settings.camera.set_preset(ViewPreset::Bottom)),
        cmd!(n_("View"), n_("Isometric view"), "0", always, |a, _| a.settings.camera.set_preset(ViewPreset::Iso)),
        cmd!(n_("View"), n_("Toggle orthographic"), "O", always, |a, _| a.settings.camera.ortho = !a.settings.camera.ortho),
        cmd!(n_("View"), n_("Smooth shading on / off"), "Shift+S", always, |a, _| a.settings.smooth_shading = !a.settings.smooth_shading),
        cmd!(n_("View"), n_("Wireframe on / off"), "Shift+W", always, |a, _| a.settings.wireframe = !a.settings.wireframe),
        cmd!(n_("View"), n_("Frame selection"), "F", always, |a, _| a.frame_selection()),
        cmd!(n_("View"), n_("Frame all"), "Home", always, |a, _| a.frame_all()),
        cmd!(n_("View"), n_("Toggle see-through for overlapping objects"), "", always, |a, _| a.settings.see_through = !a.settings.see_through),
        cmd!(n_("View"), n_("Toggle build plate"), "", always, |a, _| a.settings.show_plate = !a.settings.show_plate),
        cmd!(n_("Mesh"), n_("Split to fit the printer (cut into pieces with pegs)…"), "", has_sel, |a, _| a.split_dialog = true),
        cmd!(n_("View"), n_("Toggle print check (overhangs, thin walls, islands)"), "", always, |a, _| a.settings.print_check =
            !a.settings.print_check),
        cmd!(n_("View"), n_("Toggle dimensions"), "", always, |a, _| a.settings.show_dimensions = !a.settings.show_dimensions),
        cmd!(n_("View"), n_("Toggle dark theme"), "", always, |a, c| {
            a.settings.dark = !a.settings.dark;
            crate::ui::apply_theme(c, a.settings.dark)
        }),
        cmd!(n_("Tools"), n_("Measure"), "M", always, |a, _| a.tool = Tool::Measure),
        cmd!(n_("Tools"), n_("Text: add 3D text"), "T", always, |a, _| {
            a.settings.text.mode = TextMode::Object;
            a.start_text_tool()
        }),
        cmd!(n_("Tools"), n_("Text: emboss onto a face"), "", has_objects, |a, _| {
            a.settings.text.mode = TextMode::Emboss;
            a.start_text_tool()
        }),
        cmd!(n_("Tools"), n_("Text: engrave into a face"), "", has_objects, |a, _| {
            a.settings.text.mode = TextMode::Engrave;
            a.start_text_tool()
        }),
        cmd!(n_("Tools"), n_("Sketch: draw shapes, then extrude or revolve them"), "K", always, |a, _| a.start_sketch_tool()),
        cmd!(n_("Tools"), n_("Picture to 3D (contour, height map, stamp, lithophane)…"), "", always, |a, c| a.image_dialog(c)),
        cmd!(n_("Tools"), n_("Paint colours (multi-colour / AMS)"), "P", has_objects, |a, _| a.start_paint_tool()),
        cmd!(n_("Tools"), n_("Select faces: extrude, push in, delete, copy as solid"), "S", has_objects, |a, _| a.start_faces_tool()),
        cmd!(n_("Tools"), n_("Sculpt: draw, inflate, smooth, flatten, grab"), "B", has_objects, |a, _| a.start_sculpt_tool()),
        cmd!(n_("Tools"), n_("Texture: knurl, carbon fibre, wood, leather, picture… pressed into the surface"), "", has_objects, |a, _| a
            .start_texture_tool()),
        cmd!(n_("Tools"), n_("Paint: clear paint from selection"), "", has_sel, |a, _| a.clear_paint_selected()),
        cmd!(n_("Tools"), n_("Paint: refine selection for finer painting"), "", has_sel, |a, c| a.refine_for_paint(c)),
        cmd!(n_("View"), n_("Section view"), "X", has_objects, |a, _| a.toggle_section()),
        // organise
        cmd!(n_("Organise"), n_("Group"), "Ctrl+G", two_sel, |a, _| a.group_selected()),
        cmd!(n_("Combine"), n_("Type: hole (cuts what it overlaps)"), "", has_sel, |a, _| a.set_hole_selected(true)),
        cmd!(n_("Combine"), n_("Type: solid (not a hole)"), "", has_sel, |a, _| a.set_hole_selected(false)),
        cmd!(n_("Combine"), n_("Apply holes (make the cut permanent)"), "", |a| a.scene.objects.iter().any(|o| o.hole), |a, c| a
            .apply_holes_selected(c)),
        cmd!(n_("Organise"), n_("Ungroup"), "Ctrl+Shift+G", |a| a.can_ungroup(), |a, _| a.ungroup_selected()),
        cmd!(n_("Organise"), n_("Hide selected"), "H", has_sel, |a, _| a.hide_selected()),
        cmd!(n_("Organise"), n_("Show all"), "Shift+H", |a| a.any_hidden(), |a, _| a.show_all()),
        cmd!(n_("Organise"), n_("Isolate selection (show only it)"), "I", |a| has_sel(a) || a.isolated.is_some(), |a, _| a.toggle_isolate()),
        cmd!(n_("Organise"), n_("Lock / unlock selected"), "Ctrl+L", has_sel, |a, _| a.toggle_lock_selected()),
        cmd!(n_("Organise"), n_("Unlock everything"), "", |a| a.scene.objects.iter().any(|o| o.locked), |a, _| {
            let ids: Vec<_> = a.scene.objects.iter().filter(|o| o.locked).map(|o| o.id).collect();
            a.set_locked(&ids, false)
        }),
        // help
        cmd!(n_("Help"), n_("Keyboard & mouse"), "", always, |a, _| a.show_shortcuts = true),
        cmd!(n_("Help"), n_("About"), "", always, |a, _| a.show_about = true),
        cmd!(n_("Help"), n_("Input diagnostics (debug)"), "F12", always, |a, _| a.debug.toggle()),
    ];
    // add-shape entries
    for (name, label) in [
        ("Cube", n_("Add cube (box)")),
        ("Cylinder", n_("Add cylinder")),
        ("Cone", n_("Add cone")),
        ("Sphere", n_("Add sphere")),
        ("Torus", n_("Add torus")),
        ("Tube", n_("Add tube")),
        ("Pyramid", n_("Add pyramid")),
        ("Wedge", n_("Add wedge")),
    ] {
        v.push(Command { group: n_("Add"), name: label, keys: "", enabled: always, run: add_fn(name) });
    }
    v.push(cmd!(n_("Add"), n_("Add bolt (metric, inch or custom thread)"), "", always, |a, _| a.add_dialog = Some(Primitive::default_for("Bolt"))));
    v.push(cmd!(n_("Add"), n_("Add gear (involute spur gear)"), "", always, |a, _| a.add_dialog = Some(Primitive::default_for("Gear"))));
    v.push(cmd!(n_("Add"), n_("Add box with lid (enclosure, dividers)"), "", always, |a, _| a.add_dialog =
        Some(Primitive::default_for("Box with lid"))));
    v.push(cmd!(n_("Add"), n_("Add Gridfinity bin"), "", always, |a, _| a.add_dialog = Some(Primitive::default_for("Gridfinity bin"))));
    v.push(cmd!(n_("Add"), n_("Add Gridfinity baseplate"), "", always, |a, _| a.add_dialog = Some(Primitive::default_for("Gridfinity baseplate"))));
    v.push(cmd!(n_("Add"), n_("Add brick (LEGO-compatible)"), "", always, |a, _| a.add_dialog =
        Some(Primitive::default_for("Brick (LEGO-compatible)"))));
    v.push(cmd!(n_("Add"), n_("Add plate (LEGO-compatible)"), "", always, |a, _| a.add_dialog =
        Some(Primitive::default_for("Plate (LEGO-compatible)"))));
    v.push(
        cmd!(n_("Add"), n_("Add tile (LEGO-compatible)"), "", always, |a, _| a.add_dialog = Some(Primitive::default_for("Tile (LEGO-compatible)")))
    );
    v.push(cmd!(n_("Add"), n_("Add brick (DUPLO-compatible)"), "", always, |a, _| a.add_dialog =
        Some(Primitive::default_for("Brick (DUPLO-compatible)"))));
    v.push(cmd!(n_("Add"), n_("Add plate (DUPLO-compatible)"), "", always, |a, _| a.add_dialog =
        Some(Primitive::default_for("Plate (DUPLO-compatible)"))));
    v.push(cmd!(n_("Add"), n_("Add tile (DUPLO-compatible)"), "", always, |a, _| a.add_dialog =
        Some(Primitive::default_for("Tile (DUPLO-compatible)"))));
    v.push(cmd!(n_("Add"), n_("Add spring (compression)"), "", always, |a, _| a.add_dialog = Some(Primitive::default_for("Spring"))));
    v.push(cmd!(n_("Add"), n_("Add hinge (print-in-place)"), "", always, |a, _| a.add_dialog = Some(Primitive::default_for("Hinge"))));
    v.push(cmd!(n_("Add"), n_("Add snap-fit clip"), "", always, |a, _| a.add_dialog = Some(Primitive::default_for("Snap-fit clip"))));
    v.push(cmd!(n_("Add"), n_("Add nut"), "", always, |a, _| a.add_dialog = Some(Primitive::default_for("Nut"))));
    v.push(cmd!(n_("Add"), n_("Add threaded rod"), "", always, |a, _| a.add_dialog = Some(Primitive::default_for("Threaded rod"))));
    v.push(cmd!(n_("Add"), n_("Add threaded hole (tapped hole)"), "", always, |a, _| a.add_dialog = Some(Primitive::default_for("Threaded hole"))));
    v.push(cmd!(n_("Add"), n_("Add cap / jar lid (screw-on)"), "", always, |a, _| a.add_dialog = Some(Primitive::default_for("Cap / jar lid"))));
    v.push(cmd!(n_("Add"), n_("Add threaded tube (jar neck)"), "", always, |a, _| a.add_dialog =
        Some(Primitive::default_for("Threaded tube (jar neck)"))));
    v.push(cmd!(n_("Add"), n_("Add rounded box"), "", always, |a, _| {
        a.add_dialog = Some(Primitive::Box { size: glam::Vec3::splat(20.0), edge: Edge { kind: EdgeKind::Fillet, ..Default::default() } })
    }));
    v.push(cmd!(n_("Add"), n_("Add chamfered box"), "", always, |a, _| {
        a.add_dialog = Some(Primitive::Box { size: glam::Vec3::splat(20.0), edge: Edge { kind: EdgeKind::Chamfer, ..Default::default() } })
    }));
    v
}

fn add_fn(name: &str) -> fn(&mut App, &egui::Context) {
    match name {
        "Cylinder" => |a, _| a.add_dialog = Some(Primitive::default_for("Cylinder")),
        "Cone" => |a, _| a.add_dialog = Some(Primitive::default_for("Cone")),
        "Sphere" => |a, _| a.add_dialog = Some(Primitive::default_for("Sphere")),
        "Torus" => |a, _| a.add_dialog = Some(Primitive::default_for("Torus")),
        "Tube" => |a, _| a.add_dialog = Some(Primitive::default_for("Tube")),
        "Pyramid" => |a, _| a.add_dialog = Some(Primitive::default_for("Pyramid")),
        "Wedge" => |a, _| a.add_dialog = Some(Primitive::default_for("Wedge")),
        _ => |a, _| a.add_dialog = Some(Primitive::default_for("Box")),
    }
}

/// Fuzzy subsequence score; None = no match. Rewards word starts, runs and substrings.
pub fn score(query: &str, text: &str) -> Option<i32> {
    let q: Vec<char> = query.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    if q.is_empty() {
        return Some(0);
    }
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let mut score = 0;
    let mut ti = 0;
    let mut prev = usize::MAX;
    let mut first = usize::MAX;
    for qc in q {
        loop {
            if ti >= t.len() {
                return None;
            }
            if t[ti] == qc {
                score += 1;
                if prev != usize::MAX && ti == prev + 1 {
                    score += 5;
                }
                if ti == 0 || !t[ti - 1].is_alphanumeric() {
                    score += 8;
                }
                if first == usize::MAX {
                    first = ti;
                }
                prev = ti;
                ti += 1;
                break;
            }
            ti += 1;
        }
    }
    let ql = query.to_lowercase();
    if text.to_lowercase().contains(ql.trim()) {
        score += 20;
    }
    // compact matches beat letters scattered across the name
    let span = (prev - first) as i32;
    Some(score - span - t.len() as i32 / 8)
}

pub struct Palette {
    pub query: String,
    pub selected: usize,
    pub focus: bool,
}

impl Palette {
    pub fn new() -> Self {
        Palette { query: String::new(), selected: 0, focus: true }
    }
}

/// Draw the palette (if open). Returns after running at most one command.
pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(mut pal) = app.palette.take() else { return };
    let cmds = all();
    // rank
    let mut ranked: Vec<(i32, usize)> = cmds
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let s = c.matches(&pal.query)?;
            let recent_bonus = app.settings.recent_commands.iter().position(|r| r == c.name).map(|p| 30 - p as i32 * 3).unwrap_or(0);
            let enabled_bonus = if (c.enabled)(app) { 15 } else { 0 };
            Some((s + recent_bonus + enabled_bonus, i))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    ranked.truncate(14);
    if pal.selected >= ranked.len() {
        pal.selected = ranked.len().saturating_sub(1);
    }

    // keyboard (consumed before the text field sees it)
    let (up, down, enter, esc) = ctx.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowUp),
            i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::Enter),
            i.consume_key(Modifiers::NONE, Key::Escape),
        )
    });
    if esc {
        return; // closed
    }
    if down && !ranked.is_empty() {
        pal.selected = (pal.selected + 1) % ranked.len();
    }
    if up && !ranked.is_empty() {
        pal.selected = (pal.selected + ranked.len() - 1) % ranked.len();
    }
    let mut run: Option<usize> = if enter { ranked.get(pal.selected).map(|r| r.1) } else { None };
    let mut close = false;

    egui::Window::new("Command palette")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .fixed_size([480.0, 0.0])
        .anchor(egui::Align2::CENTER_TOP, [0.0, 70.0])
        .show(ctx, |ui| {
            let te = ui.add(
                egui::TextEdit::singleline(&mut pal.query)
                    .hint_text(tr("Type a command…  (↑↓ to pick, Enter to run, Esc to close)"))
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Heading),
            );
            if pal.focus {
                te.request_focus();
                pal.focus = false;
            }
            if te.changed() {
                pal.selected = 0;
            }
            ui.separator();
            if ranked.is_empty() {
                ui.weak(tr("No matching command"));
            }
            for (row, (_, i)) in ranked.iter().enumerate() {
                let c = &cmds[*i];
                let enabled = (c.enabled)(app);
                let selected = row == pal.selected;
                let resp = ui
                    .horizontal(|ui| {
                        ui.set_min_width(ui.available_width());
                        let mut name = RichText::new(c.label());
                        if !enabled {
                            name = name.weak();
                        }
                        let r = ui.add(egui::Button::selectable(selected, name).frame_when_inactive(false));
                        ui.weak(tr(c.group));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !c.keys.is_empty() {
                                ui.label(RichText::new(c.keys).monospace().color(Color32::GRAY));
                            }
                        });
                        r
                    })
                    .inner;
                if resp.clicked() {
                    run = Some(*i);
                }
                if resp.hovered() {
                    pal.selected = row;
                }
            }
            if ranked.iter().any(|(_, i)| !(cmds[*i].enabled)(app)) {
                ui.add_space(2.0);
                ui.weak(tr("Greyed-out commands need a (larger) selection."));
            }
        });
    // click outside closes
    if ctx.input(|i| i.pointer.any_pressed()) && !ctx.is_pointer_over_egui() {
        close = true;
    }
    if let Some(i) = run {
        let c = &cmds[i];
        if (c.enabled)(app) {
            app.settings.recent_commands.retain(|r| r != c.name);
            app.settings.recent_commands.insert(0, c.name.to_string());
            app.settings.recent_commands.truncate(10);
            (c.run)(app, ctx);
            return; // closed after running
        } else {
            app.error(trf!("\"{}\" needs a selection", c.label()));
        }
    }
    if !close {
        app.palette = Some(pal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy() {
        assert!(score("rnd", "Round edges / bevel").is_some());
        assert!(score("xyz", "Round edges").is_none());
        assert!(score("sub", "Subtract").unwrap() > score("sub", "Rounded tube").unwrap_or(-100));
        assert!(score("cyl", "Add cylinder").is_some());
        assert!(score("rnd", "Round edges / bevel").unwrap() > score("rnd", "Rotate 90° around X").unwrap());
        assert!(score("mir", "Mirror X").unwrap() > score("mir", "Move tool").unwrap_or(-100));
    }

    #[test]
    fn names_unique() {
        let c = all();
        let mut names: Vec<_> = c.iter().map(|c| c.name).collect();
        names.sort();
        let n = names.len();
        names.dedup();
        assert_eq!(n, names.len());
    }
}
