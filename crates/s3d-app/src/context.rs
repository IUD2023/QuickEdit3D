//! The right-click menu, shared by the viewport and the object list.

use crate::app::{App, Tool};
use crate::i18n::{n_, tr};
use crate::preview::PreviewKind;
use crate::text_tool::TextMode;
use egui::{Color32, RichText};
use s3d_core::csg::BoolOp;
use s3d_core::primitives::Primitive;

/// Menu entry that closes the menu when clicked.
fn item(ui: &mut egui::Ui, enabled: bool, label: &str, keys: &str) -> bool {
    let clicked = ui.add_enabled(enabled, egui::Button::new(label).shortcut_text(keys)).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

pub fn object_menu(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    ui.set_min_width(235.0);
    let n = app.selection.len();
    if n == 0 {
        scene_menu(app, ui);
        return;
    }
    let many = n >= 2;
    // what this menu is about
    let title = match (app.selected_group(), n) {
        (Some(g), _) => format!("🗀 {}", app.scene.group_name(g).unwrap_or(tr("name|Group"))),
        (None, 1) => app.scene.get(app.selection[0]).map(|o| o.name.clone()).unwrap_or_default(),
        _ => trf!("{} objects", n),
    };
    ui.label(RichText::new(title).strong());
    ui.separator();

    if item(ui, true, tr("Copy"), "Ctrl+C") {
        app.copy_command(ctx);
    }
    if item(ui, true, tr("clipboard|Cut"), "Ctrl+X") {
        app.cut_selected(ctx);
    }
    if item(ui, crate::clipboard::has_content(), tr("Paste"), "Ctrl+V") {
        app.paste(ctx);
    }
    if item(ui, true, tr("Duplicate"), "Ctrl+D") {
        app.duplicate_selected();
    }
    if item(ui, true, tr("Delete"), "Del") {
        app.delete_selected();
    }
    ui.separator();
    if item(ui, many, tr("Group"), "Ctrl+G") {
        app.group_selected();
    }
    if item(ui, app.can_ungroup(), tr("Ungroup"), "Ctrl+Shift+G") {
        app.ungroup_selected();
    }
    if item(ui, true, tr("Hide"), "H") {
        app.hide_selected();
    }
    if item(ui, true, if app.isolated.is_some() { tr("Show the others") } else { tr("Isolate") }, "I") {
        app.toggle_isolate();
    }
    let all_holes = app.selection.iter().all(|id| app.scene.get(*id).is_some_and(|o| o.hole));
    if item(ui, true, if all_holes { tr("Make solid") } else { tr("Make hole") }, "") {
        app.set_hole_selected(!all_holes);
    }
    let has_cuts = app.any_hole_selected() || app.selection.iter().any(|id| app.holes.cuts.contains_key(id));
    if item(ui, has_cuts, tr("Apply holes (make permanent)"), "") {
        app.apply_holes_selected(ctx);
    }
    let locked = app.any_locked_selected();
    if item(ui, true, if locked { tr("Unlock") } else { tr("Lock") }, "Ctrl+L") {
        if locked {
            let ids = app.selection.clone();
            app.set_locked(&ids, false);
        } else {
            app.toggle_lock_selected();
        }
    }
    ui.separator();

    ui.menu_button(tr("Colour"), |ui| {
        ui.horizontal(|ui| {
            for c in s3d_core::scene::PALETTE {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
                ui.painter().rect_filled(rect, 3.0, Color32::from_rgb(c[0], c[1], c[2]));
                if resp.clicked() {
                    app.set_color_selected(c);
                    app.pending_edit = None;
                    ui.close();
                }
            }
        });
    });
    ui.menu_button(tr("Position & rotation"), |ui| {
        if item(ui, true, tr("Drop to plate"), "D") {
            app.drop_selected();
        }
        if item(ui, true, tr("Centre on plate"), "") {
            app.center_selected_on_plate();
        }
        if item(ui, true, tr("Lay flat on a face…"), "L") {
            app.tool = Tool::LayFlat;
        }
        ui.separator();
        for (a, name) in ["X", "Y", "Z"].iter().enumerate() {
            if item(ui, true, &trf!("Rotate 90° around {}", name), "") {
                app.rotate_selection(a, 90.0);
            }
        }
        ui.separator();
        for (a, name) in ["X", "Y", "Z"].iter().enumerate() {
            if item(ui, true, &trf!("Mirror {}", name), "") {
                app.mirror_selected(a);
            }
        }
        ui.separator();
        if item(ui, true, tr("Reset rotation & scale"), "") {
            app.reset_transform_selected();
        }
        if item(ui, true, tr("Bake rotation & scale"), "") {
            app.bake_selected();
        }
    });
    ui.menu_button(tr("Combine"), |ui| {
        if item(ui, many, tr("Merge"), "") {
            app.boolean_selected(ctx, BoolOp::Union);
        }
        if item(ui, many, tr("Subtract"), "") {
            app.boolean_selected(ctx, BoolOp::Subtract);
        }
        if item(ui, many, tr("Intersect"), "") {
            app.boolean_selected(ctx, BoolOp::Intersect);
        }
        if item(ui, many, tr("Combine (no boolean)"), "") {
            app.merge_selected();
        }
        ui.separator();
        if item(ui, true, tr("Separate into loose parts"), "") {
            app.split_selected(ctx);
        }
        if item(ui, true, tr("Cut with plane…"), "") {
            app.start_cut();
        }
    });
    ui.menu_button(tr("Mesh"), |ui| {
        for (label, kind) in [
            (n_("Simplify…"), PreviewKind::Simplify),
            (n_("Smooth…"), PreviewKind::Smooth),
            (n_("Round edges…"), PreviewKind::Round),
            (n_("Extrude down…"), PreviewKind::ExtrudeDown),
            (n_("Hollow…"), PreviewKind::Hollow),
            (n_("Make solid / remesh…"), PreviewKind::MakeSolid),
            (n_("Pattern / lattice…"), PreviewKind::Pattern),
            (n_("Support fins…"), PreviewKind::Fins),
        ] {
            if item(ui, true, tr(label), "") {
                if kind == PreviewKind::ExtrudeDown {
                    app.start_extrude_down();
                } else {
                    app.start_preview(kind);
                }
            }
        }
        ui.separator();
        if item(ui, true, tr("Repair"), "") {
            app.repair_selected(ctx);
        }
    });
    if item(ui, true, tr("Emboss / engrave text…"), "") {
        app.settings.text.mode = TextMode::Emboss;
        app.start_text_tool();
    }
    if item(ui, true, tr("Paint colours…"), "P") {
        app.start_paint_tool();
    }
    if item(ui, true, tr("Select faces…"), "S") {
        app.start_faces_tool();
    }
    if item(ui, true, tr("Texture…"), "") {
        app.start_texture_tool();
    }
    if item(ui, true, tr("Sculpt…"), "B") {
        app.start_sculpt_tool();
    }
    ui.separator();
    if item(ui, true, tr("Frame"), "F") {
        app.frame_selection();
    }
    if item(ui, true, tr("Export selection…"), "") {
        app.save_as_dialog(ctx, true);
    }
}

/// Menu for empty space (nothing selected).
fn scene_menu(app: &mut App, ui: &mut egui::Ui) {
    let has_objects = !app.scene.objects.is_empty();
    if item(ui, has_objects, tr("Select all"), "Ctrl+A") {
        app.select_all();
    }
    if item(ui, app.any_hidden(), tr("Show all"), "Shift+H") {
        app.show_all();
    }
    if item(ui, crate::clipboard::has_content(), tr("Paste"), "Ctrl+V") {
        let ctx = ui.ctx().clone();
        app.paste(&ctx);
    }
    ui.separator();
    ui.menu_button(tr("Add shape"), |ui| {
        for name in Primitive::ALL_NAMES {
            if item(ui, true, tr(name), "") {
                app.add_dialog = Some(Primitive::default_for(name));
            }
        }
        ui.separator();
        for name in Primitive::FASTENER_NAMES {
            if item(ui, true, tr(name), "") {
                app.add_dialog = Some(Primitive::default_for(name));
            }
        }
        ui.separator();
        for name in Primitive::PART_NAMES {
            if item(ui, true, tr(name), "") {
                app.add_dialog = Some(Primitive::default_for(name));
            }
        }
        ui.separator();
        for name in Primitive::STORAGE_NAMES {
            if item(ui, true, tr(name), "") {
                app.add_dialog = Some(Primitive::default_for(name));
            }
        }
        ui.separator();
        for name in Primitive::BRICK_NAMES {
            if item(ui, true, tr(name), "") {
                app.add_dialog = Some(Primitive::default_for(name));
            }
        }
    });
    if item(ui, true, tr("Add text…"), "T") {
        app.settings.text.mode = TextMode::Object;
        app.start_text_tool();
    }
    if item(ui, true, tr("Picture to 3D…"), "") {
        app.image_dialog(ui.ctx());
    }
    ui.separator();
    if item(ui, true, tr("Frame all"), "Home") {
        app.frame_all();
    }
    if item(ui, has_objects, tr("Section view"), "X") {
        app.toggle_section();
    }
}
