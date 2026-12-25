//! Panels, menus, dialogs and keyboard shortcuts.

use crate::app::{App, CutKeep, GizmoKind, PosRef, Tool};
use crate::camera::ViewPreset;
use crate::expr::{self, Kind};
use crate::preview::PreviewKind;
use egui::{Color32, Key, Modifiers, RichText};
use glam::Vec3;
use s3d_core::primitives::Primitive;
use crate::i18n::{n_, tr};

pub const ACCENT: Color32 = Color32::from_rgb(0, 120, 212);
const AXIS_COLORS: [Color32; 3] = [Color32::from_rgb(235, 80, 80), Color32::from_rgb(90, 200, 90), Color32::from_rgb(80, 140, 255)];
const AXIS_NAMES: [&str; 3] = ["X", "Y", "Z"];

/// DragValue that also accepts typed expressions and units (see expr.rs).
pub fn num(v: &mut f32, kind: Kind) -> egui::DragValue<'_> {
    let cur = *v as f64;
    egui::DragValue::new(v).custom_parser(move |s| expr::eval(s, cur, kind)).update_while_editing(false)
}

const NUM_TIP: &str = n_("Type a value or an expression: 20+5, (10+2)*3, 1in, 2.5cm, *2, /4, 50%");

pub fn apply_theme(ctx: &egui::Context, dark: bool) {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.selection.bg_fill = ACCENT;
    v.hyperlink_color = ACCENT;
    if dark {
        v.panel_fill = Color32::from_rgb(32, 32, 32);
        v.window_fill = Color32::from_rgb(43, 43, 43);
        v.extreme_bg_color = Color32::from_rgb(28, 28, 28);
        v.faint_bg_color = Color32::from_rgb(40, 40, 40);
        v.selection.bg_fill = Color32::from_rgb(0, 95, 184);
    } else {
        // Windows 11 light: soft grey chrome, white cards
        v.panel_fill = Color32::from_rgb(243, 243, 243);
        v.window_fill = Color32::from_rgb(252, 252, 252);
        v.extreme_bg_color = Color32::WHITE;
        v.faint_bg_color = Color32::from_rgb(236, 236, 236);
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(253, 253, 253);
        v.widgets.inactive.bg_fill = Color32::from_rgb(253, 253, 253);
        v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, Color32::from_rgb(214, 214, 214));
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(232, 232, 232);
        v.selection.bg_fill = Color32::from_rgb(153, 201, 239);
        v.selection.stroke.color = Color32::from_rgb(0, 60, 116);
    }
    // readable hints: grey 160 on the dark panels (5.4:1 or better), 100 on light (5.3:1)
    if dark {
        v.widgets.noninteractive.fg_stroke.color = Color32::from_gray(215);
        v.weak_text_color = Some(Color32::from_gray(160));
    } else {
        v.weak_text_color = Some(Color32::from_gray(100));
    }
    v.window_corner_radius = egui::CornerRadius::same(8);
    v.menu_corner_radius = egui::CornerRadius::same(6);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 5.0);
        s.spacing.button_padding = egui::vec2(8.0, 4.0);
        // app-style text: labels aren't text selections (no I-beam cursor over them)
        s.interaction.selectable_labels = false;
    });
}

pub fn shortcuts(app: &mut App, ctx: &egui::Context) {
    if crate::keys::pressed(ctx, "palette") {
        app.palette = if app.palette.is_some() { None } else { Some(crate::commands::Palette::new()) };
    }
    if crate::keys::pressed(ctx, "debug") {
        app.debug.toggle();
        let msg = match (&app.debug.on, &app.debug.path) {
            (true, Some(p)) => trf!("Input diagnostics on — logging to {}", p.display()),
            (true, None) => tr("Input diagnostics on").to_string(),
            _ => tr("Input diagnostics off").to_string(),
        };
        app.info(msg);
    }
    if app.palette.is_some() {
        return; // the palette owns the keyboard
    }
    if app.typed_move_input(ctx) {
        return; // typing a distance while dragging
    }
    if crate::keys::pressed(ctx, "open") {
        app.open_dialog(ctx);
    }
    if crate::keys::pressed(ctx, "save_as") {
        app.save_as_dialog(ctx, false);
    }
    if crate::keys::pressed(ctx, "save") {
        app.save(ctx);
    }
    if crate::keys::pressed(ctx, "print") {
        app.open_print();
    }
    // editing shortcuts belong to the text field while one is focused
    if ctx.egui_wants_keyboard_input() {
        return;
    }
    // while sketching, undo / redo step through the sketch first
    let sketching = app.tool == Tool::Sketch;
    if crate::keys::pressed(ctx, "redo") && !(sketching && app.sketch_redo()) {
        app.redo();
    }
    if crate::keys::pressed(ctx, "undo") && !(sketching && app.sketch_undo()) {
        app.undo();
    }
    if crate::keys::pressed(ctx, "duplicate") {
        app.duplicate_selected();
    }
    // Ctrl+C / X / V come as clipboard events, not keys (a paste only when the system
    // clipboard holds text, which a copy here makes sure of)
    let (copy, cut, paste) = ctx.input(|i| {
        let has = |f: fn(&egui::Event) -> bool| i.events.iter().any(f);
        (has(|e| matches!(e, egui::Event::Copy)), has(|e| matches!(e, egui::Event::Cut)), has(|e| matches!(e, egui::Event::Paste(_))))
    });
    if copy {
        app.copy_command(ctx);
    }
    if cut {
        app.cut_selected(ctx);
    }
    if paste {
        app.paste(ctx);
    }
    if crate::keys::pressed(ctx, "new_plate") {
        app.request_new_plate();
    }
    if crate::keys::pressed(ctx, "select_all") {
        app.select_all();
    }
    if crate::keys::pressed(ctx, "ungroup") {
        app.ungroup_selected();
    }
    if crate::keys::pressed(ctx, "group") {
        app.group_selected();
    }
    if crate::keys::pressed(ctx, "lock") {
        app.toggle_lock_selected();
    }
    if crate::keys::pressed(ctx, "show_all") {
        app.show_all();
    }
    if crate::keys::pressed(ctx, "smooth") {
        app.settings.smooth_shading = !app.settings.smooth_shading;
    }
    if crate::keys::pressed(ctx, "wireframe") {
        app.settings.wireframe = !app.settings.wireframe;
    }
    if sketching {
        app.sketch_keys(ctx);
    } else {
        app.arrow_nudge(ctx);
    }
    // single-key shortcuts
    let key = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
    if crate::keys::pressed(ctx, "delete") {
        app.delete_selected();
    }
    if app.placing.is_some() && key(Key::Enter) {
        app.commit_placing(crate::app::PlaceAt::Beside);
    }
    if app.placing.is_some() && key(Key::C) {
        app.commit_placing(crate::app::PlaceAt::Centre);
    }
    if app.preview.is_some() && key(Key::Enter) {
        app.apply_preview();
    }
    if app.array_open && app.preview.is_none() && key(Key::Enter) {
        app.array_selected();
        app.array_open = false;
    }
    if app.placing.is_some() && key(Key::Escape) {
        app.cancel_placing();
    }
    if key(Key::Escape) {
        if app.job.is_some() {
            app.cancel_job();
            return;
        }
        if app.array_open {
            app.array_open = false;
        } else if app.tool == Tool::Cut && app.cut.picking {
            app.cut.picking = false;
        } else if app.tool != Tool::Select {
            app.tool = Tool::Select;
        } else if app.preview.is_some() {
            app.cancel_preview();
        } else {
            app.selection.clear();
        }
        app.measure.clear();
    }
    if crate::keys::pressed(ctx, "gizmo_hide") {
        app.gizmo_kind = GizmoKind::Off;
    }
    if crate::keys::pressed(ctx, "gizmo_move") {
        app.gizmo_kind = GizmoKind::Move;
        app.tool = Tool::Select;
    }
    if crate::keys::pressed(ctx, "gizmo_rotate") {
        app.gizmo_kind = GizmoKind::Rotate;
        app.tool = Tool::Select;
    }
    if crate::keys::pressed(ctx, "gizmo_scale") {
        app.gizmo_kind = GizmoKind::Scale;
        app.tool = Tool::Select;
    }
    // ? (Shift+/) or F1: every shortcut
    if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(t) if t == "?"))) || crate::keys::pressed(ctx, "help") {
        app.show_shortcuts = !app.show_shortcuts;
    }
    if crate::keys::pressed(ctx, "measure") {
        app.tool = if app.tool == Tool::Measure { Tool::Select } else { Tool::Measure };
    }
    if crate::keys::pressed(ctx, "text") {
        if app.tool == Tool::Text {
            app.tool = Tool::Select;
        } else {
            app.start_text_tool();
        }
    }
    if crate::keys::pressed(ctx, "paint") {
        app.start_paint_tool();
    }
    if crate::keys::pressed(ctx, "faces") {
        app.start_faces_tool();
    }
    if crate::keys::pressed(ctx, "sculpt") {
        app.start_sculpt_tool();
    }
    if crate::keys::pressed(ctx, "sketch") {
        app.toggle_sketch_tool();
    }
    if crate::keys::pressed(ctx, "arrange") {
        let g = app.settings.arrange_gap;
        app.auto_arrange(g);
    }
    if crate::keys::pressed(ctx, "hide") {
        app.hide_selected();
    }
    if crate::keys::pressed(ctx, "isolate") {
        app.toggle_isolate();
    }
    if crate::keys::pressed(ctx, "section") {
        app.toggle_section();
    }
    if crate::keys::pressed(ctx, "lay_flat") {
        app.tool = if app.tool == Tool::LayFlat { Tool::Select } else { Tool::LayFlat };
    }
    if crate::keys::pressed(ctx, "drop") {
        app.drop_selected();
    }
    if crate::keys::pressed(ctx, "frame_sel") {
        app.frame_selection();
    }
    if crate::keys::pressed(ctx, "frame_all") {
        app.frame_all();
    }
    if crate::keys::pressed(ctx, "ortho") {
        app.settings.camera.ortho = !app.settings.camera.ortho;
    }
    for (action, v) in [
        ("view_front", ViewPreset::Front),
        ("view_right", ViewPreset::Right),
        ("view_top", ViewPreset::Top),
        ("view_iso", ViewPreset::Iso),
    ] {
        if crate::keys::pressed(ctx, action) {
            app.settings.camera.set_preset(v);
        }
    }
}

impl App {
    pub fn frame_selection(&mut self) {
        let b = if self.selection.is_empty() { self.scene.bounds() } else { self.selection_bounds() };
        self.settings.camera.fit(&b, self.viewport_aspect);
    }
    pub fn toggle_section(&mut self) {
        self.section.enabled = !self.section.enabled;
        if self.section.enabled {
            let b = if self.selection.is_empty() { self.scene.bounds() } else { self.selection_bounds() };
            if !b.is_empty() {
                self.section.offset = b.center()[self.section.axis];
            }
        }
    }
    pub fn frame_all(&mut self) {
        let mut b = self.scene.bounds();
        if b.is_empty() {
            let p = self.settings.plate * 0.5;
            b = s3d_core::Aabb { min: Vec3::new(-p.x, -p.y, 0.0), max: Vec3::new(p.x, p.y, 20.0) };
        }
        self.settings.camera.fit(&b, self.viewport_aspect);
    }
}

/// Tools whose settings live only in the side panel: it opens when one starts (if it was
/// hidden) and closes again when the tool ends.
fn needs_panel(t: Tool) -> bool {
    matches!(t, Tool::Measure | Tool::Text | Tool::Paint | Tool::Faces | Tool::Texture | Tool::Sculpt)
}

fn panel_follows_tool(app: &mut App) {
    let t = app.tool;
    if t == app.last_tool {
        return;
    }
    if app.panel_for_tool && !needs_panel(t) {
        app.settings.sidebar = false;
        app.panel_for_tool = false;
    }
    if needs_panel(t) && !app.settings.sidebar {
        app.settings.sidebar = true;
        app.panel_for_tool = true;
    }
    app.last_tool = t;
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    panel_follows_tool(app);
    app.issues = app.plate_issues();
    crate::ribbon::top(app, ui);
    status_bar(app, ui);
    if app.settings.sidebar {
        egui::Panel::right("side").resizable(true).default_size(320.0).show(ui, |ui| {
            let open = app.settings.objects_open;
            let r = egui::CollapsingHeader::new(RichText::new(trf!("Objects ({})", app.scene.objects.len())).strong())
                .id_salt("objects_header")
                .open(Some(open))
                .show(ui, |ui| object_list(app, ui));
            if r.header_response.clicked() {
                app.settings.objects_open = !open;
            }
            ui.separator();
            egui::ScrollArea::vertical().id_salt("props_scroll").auto_shrink([false, false]).show(ui, |ui| properties(app, ui));
        });
    }
    egui::CentralPanel::no_frame().show(ui, |ui| crate::viewport::viewport(app, ui));
    dialogs(app, ui.ctx());
    crate::commands::show(app, ui.ctx());
}

fn status_bar(app: &mut App, ui: &mut egui::Ui) {
    egui::Panel::bottom("status").show(ui, |ui| {
        ui.horizontal(|ui| {
            if let Some(job) = &app.job {
                let f = job.progress.fraction();
                let stage = job.progress.stage_text();
                let secs = job.started.elapsed().as_secs_f32();
                let text = if stage.is_empty() { job.label.clone() } else { format!("{} — {stage}", job.label.trim_end_matches('…')) };
                let bar = egui::ProgressBar::new(f).desired_width(220.0).show_percentage();
                let bar = if f <= 0.0 { bar.animate(true) } else { bar };
                ui.add(bar);
                ui.label(format!("{text}  {secs:.0}s"));
                let mut cancel = false;
                if job.cancellable && ui.button(tr("Cancel")).on_hover_text("Esc").clicked() {
                    cancel = true;
                }
                if cancel {
                    app.cancel_job();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let tris: usize = app.scene.objects.iter().map(|o| o.mesh.mesh.triangles.len()).sum();
                ui.label(trf!("{} objects · {} triangles", app.scene.objects.len(), tris));
                if app.holes.busy {
                    ui.separator();
                    ui.spinner();
                    ui.weak(tr("cutting holes"));
                }
                if let Some(p) = app.cursor_plate {
                    ui.separator();
                    ui.monospace(format!("X {:>8.2}  Y {:>8.2}", p.x, p.y));
                }
                ui.separator();
                ui.label(if app.settings.camera.ortho { tr("Ortho") } else { tr("Persp") });
            });
        });
    });
}

/// Small clickable icon that is bright when `on`.
fn icon_toggle(ui: &mut egui::Ui, on: bool, icon: &str, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
    let col = if resp.hovered() {
        ui.visuals().strong_text_color()
    } else if on {
        ui.visuals().text_color()
    } else {
        ui.visuals().weak_text_color().gamma_multiply(0.55)
    };
    crate::icons::image(icon, 14.0, col).paint_at(ui, egui::Rect::from_center_size(rect.center(), egui::vec2(14.0, 14.0)));
    resp.on_hover_text(tip).clicked()
}

/// Padlock: closed and amber when locked, open and faint when not.
fn lock_toggle(ui: &mut egui::Ui, locked: bool, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
    let col = if locked {
        Color32::from_rgb(214, 140, 30)
    } else if resp.hovered() {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().weak_text_color().gamma_multiply(0.55)
    };
    let icon = if locked { "lock" } else { "lock-open" };
    crate::icons::image(icon, 14.0, col).paint_at(ui, egui::Rect::from_center_size(rect.center(), egui::vec2(14.0, 14.0)));
    resp.on_hover_text(tip).clicked()
}

/// One line of the object list, captured before drawing so the right-click menu can
/// change the scene while the list is being drawn.
enum Row {
    Group { g: s3d_core::scene::GroupId, name: String, ids: Vec<s3d_core::ObjectId>, folded: bool, vis: bool, locked: bool },
    Item { id: s3d_core::ObjectId, indent: f32, name: String, color: [u8; 4], vis: bool, locked: bool },
}

fn list_rows(app: &App) -> Vec<Row> {
    let mut rows = vec![];
    let mut seen = std::collections::HashSet::new();
    let item = |o: &s3d_core::Object, indent: f32| Row::Item {
        id: o.id,
        indent,
        name: o.name.clone(),
        color: o.color,
        vis: o.visible,
        locked: o.locked,
    };
    for o in &app.scene.objects {
        match o.group {
            Some(g) if seen.insert(g) => {
                let members: Vec<&s3d_core::Object> = app.scene.objects.iter().filter(|x| x.group == Some(g)).collect();
                let folded = app.collapsed.contains(&g);
                rows.push(Row::Group {
                    g,
                    name: app.scene.group_name(g).unwrap_or(tr("name|Group")).to_string(),
                    ids: members.iter().map(|m| m.id).collect(),
                    folded,
                    vis: members.iter().all(|m| m.visible),
                    locked: members.iter().all(|m| m.locked),
                });
                if !folded {
                    rows.extend(members.into_iter().map(|m| item(m, 18.0)));
                }
            }
            Some(_) => {}
            None => rows.push(item(o, 0.0)),
        }
    }
    rows
}

/// A row of the object list: a light tint and an accent bar when selected (so the colour
/// swatches stay visible), a faint one when hovered.
fn list_row(ui: &mut egui::Ui, selected: bool, add: impl FnOnce(&mut egui::Ui)) {
    let bg = ui.painter().add(egui::Shape::Noop);
    let r = ui.horizontal(add).response;
    let mut rect = r.rect.expand2(egui::vec2(3.0, 1.0));
    rect.max.x = ui.max_rect().right();
    let hovered = ui.rect_contains_pointer(rect);
    let shape = if selected {
        let bar = egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height()));
        egui::Shape::Vec(vec![egui::Shape::rect_filled(rect, 3.0, ACCENT.gamma_multiply(0.22)), egui::Shape::rect_filled(bar, 1.5, ACCENT)])
    } else if hovered {
        egui::Shape::rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill.gamma_multiply(0.6))
    } else {
        egui::Shape::Noop
    };
    ui.painter().set(bg, shape);
}

/// Clickable row text (strong when selected).
fn row_label(ui: &mut egui::Ui, selected: bool, text: RichText) -> egui::Response {
    let text = if selected { text.strong().color(ui.visuals().strong_text_color()) } else { text };
    ui.add(egui::Label::new(text).selectable(false).sense(egui::Sense::click()).truncate())
}

fn object_list(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add_enabled(app.can_ungroup(), egui::Button::new(tr("Ungroup")).small()).on_hover_text("Ctrl+Shift+G").clicked() {
                app.ungroup_selected();
            }
            if ui
                .add_enabled(app.selection.len() >= 2, egui::Button::new(tr("Group")).small())
                .on_hover_text(tr("Keep the selected objects together (Ctrl+G)"))
                .clicked()
            {
                app.group_selected();
            }
        });
    });
    ui.separator();
    if app.scene.objects.is_empty() {
        ui.weak(tr("Nothing here yet: add a shape or open a model. Ctrl+K finds any command by name."));
        return;
    }
    if app.isolated.is_some() || app.any_hidden() {
        ui.horizontal(|ui| {
            let n = app.scene.objects.iter().filter(|o| !o.visible).count();
            ui.weak(trf!("{} hidden", n));
            if ui.small_button(tr("Show all")).on_hover_text("Shift+H").clicked() {
                app.show_all();
            }
        });
    }
    let additive = ui.input(|i| i.modifiers.shift || i.modifiers.command);
    let ctx = ui.ctx().clone();
    egui::ScrollArea::vertical().id_salt("objects_scroll").max_height(230.0).auto_shrink([false, true]).show(ui, |ui| {
        for row in list_rows(app) {
            match row {
                Row::Group { g, name, ids, folded, vis, locked } => {
                    let selected = ids.iter().all(|i| app.selection.contains(i));
                    list_row(ui, selected, |ui| {
                        let (icon, tip) = if folded { ("chevron-right", tr("Expand")) } else { ("chevron-down", tr("Collapse")) };
                        if icon_toggle(ui, true, icon, tip) && !app.collapsed.remove(&g) {
                            app.collapsed.insert(g);
                        }
                        if icon_toggle(ui, vis, if vis { "eye" } else { "eye-off" }, tr("Show / hide the group (H)")) {
                            app.set_visible(&ids, !vis);
                        }
                        if lock_toggle(ui, locked, tr("Lock: can't be clicked or moved in the view")) {
                            app.set_locked(&ids, !locked);
                        }
                        let text = RichText::new(format!("🗀 {name}  ({})", ids.len())).strong();
                        let r = row_label(ui, selected, text).on_hover_text(tr("Click selects the whole group · right-click for options"));
                        if r.clicked() {
                            app.select_group(g, additive);
                        }
                        if r.secondary_clicked() && !selected {
                            app.select_group(g, false);
                        }
                        r.context_menu(|ui| crate::context::object_menu(app, ui, &ctx));
                    });
                }
                Row::Item { id, indent, name, color, vis, locked } => {
                    let selected = app.selection.contains(&id);
                    list_row(ui, selected, |ui| {
                        ui.add_space(indent);
                        if icon_toggle(ui, vis, if vis { "eye" } else { "eye-off" }, tr("Show / hide (H)")) {
                            app.set_visible(&[id], !vis);
                        }
                        if lock_toggle(ui, locked, tr("Lock: can't be clicked or moved in the view (Ctrl+L)")) {
                            app.set_locked(&[id], !locked);
                        }
                        let [r, g, b, _] = color;
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 2.0, Color32::from_rgb(r, g, b));
                        let mut text = RichText::new(name);
                        if !vis {
                            text = text.weak().italics();
                        }
                        let resp = row_label(ui, selected, text);
                        if resp.clicked() {
                            app.click_select(id, additive, true);
                        }
                        if resp.secondary_clicked() && !selected {
                            app.click_select(id, false, true);
                        }
                        resp.context_menu(|ui| crate::context::object_menu(app, ui, &ctx));
                        let off = app.issues.0.contains(&id);
                        let below = app.issues.1.contains(&id);
                        if off || below {
                            let tip = match (off, below) {
                                (true, true) => tr("Outside the build plate and below it"),
                                (true, false) => tr("Outside the build plate"),
                                _ => tr("Below the build plate"),
                            };
                            ui.label(RichText::new("⚠").color(Color32::from_rgb(255, 120, 80))).on_hover_text(tip);
                        }
                    });
                }
            }
        }
    });
}

fn axis_drag(ui: &mut egui::Ui, axis: usize, v: &mut f32, speed: f64, suffix: &str, decimals: usize) -> egui::Response {
    ui.label(RichText::new(AXIS_NAMES[axis]).color(AXIS_COLORS[axis]).strong());
    let kind = if suffix.contains('°') { Kind::Angle } else { Kind::Length };
    ui.add(num(v, kind).speed(speed).suffix(suffix).max_decimals(decimals).min_decimals(decimals.min(2))).on_hover_text(tr(NUM_TIP))
}

fn properties(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    ui.add_space(4.0);
    match app.tool {
        Tool::Measure => crate::measure_tool::panel(app, ui),
        Tool::LayFlat => {
            ui.heading(tr("Lay flat"));
            ui.label(tr("Click any face of an object: it is rotated so that face rests on the plate."));
            ui.separator();
        }
        Tool::Cut => cut_panel(app, ui),
        Tool::Text => crate::text_tool::panel(app, ui),
        Tool::Image => crate::image_tool::panel(app, ui, &ctx),
        Tool::Paint => crate::paint_tool::panel(app, ui, &ctx),
        Tool::Faces => crate::faces_tool::panel(app, ui, &ctx),
        Tool::Texture => crate::texture_tool::panel(app, ui),
        Tool::Sculpt => crate::sculpt_tool::panel(app, ui),
        Tool::Sketch => crate::sketch_tool::panel(app, ui),
        Tool::Select => {}
    }
    let Some(&id) = app.selection.first() else {
        ui.heading(tr("Scene"));
        ui.label(tr("Nothing selected. Click an object, or Ctrl+A."));
        ui.add_space(8.0);
        let b = app.scene.bounds();
        if !b.is_empty() {
            let s = b.size();
            ui.label(trf!("Scene size: {} × {} × {} mm", format!("{:.1}", s.x), format!("{:.1}", s.y), format!("{:.1}", s.z)));
        }
        ui.add_space(12.0);
        ui.weak(tr("Tip: Ctrl+K searches every command. Number fields accept maths and units, e.g. 20+5, 1in, *2, 50%."));
        return;
    };
    let n = app.selection.len();
    let dec = app.settings.decimals;
    if let Some(g) = app.selected_group() {
        let mut name = app.scene.group_name(g).unwrap_or_default().to_string();
        ui.horizontal(|ui| {
            ui.heading("🗀");
            if ui.add(egui::TextEdit::singleline(&mut name).font(egui::TextStyle::Heading).desired_width(150.0)).changed() {
                app.rename_group(g, name);
            }
            ui.weak(trf!("{} objects", n));
        });
        ui.weak(tr("Group: click selects all of it, Alt+click one part."));
    } else {
        ui.heading(if n == 1 { tr("Object").to_string() } else { trf!("{} objects", n) });
    }
    ui.separator();
    if app.any_locked_selected() {
        ui.horizontal(|ui| {
            lock_toggle(ui, true, tr("Locked"));
            ui.label(RichText::new(tr("Locked")).color(Color32::from_rgb(255, 200, 120)));
            if ui.small_button(tr("Unlock")).clicked() {
                let ids = app.selection.clone();
                app.set_locked(&ids, false);
            }
        });
    }

    // ----- name & colour -----
    if n == 1 {
        let mut name = app.scene.get(id).map(|o| o.name.clone()).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(tr("Name"));
            if ui.text_edit_singleline(&mut name).changed() {
                app.checkpoint_coalesced(n_("Rename"));
                if let Some(o) = app.scene.get_mut(id) {
                    o.name = name;
                }
            }
        });
    }
    let mut color = app.scene.get(id).map(|o| o.color).unwrap_or([200, 200, 200, 255]);
    ui.horizontal(|ui| {
        ui.label(tr("Colour"));
        if ui.color_edit_button_srgba_unmultiplied(&mut color).changed() {
            app.set_color_selected(color);
        }
        for c in s3d_core::scene::PALETTE {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::click());
            ui.painter().rect_filled(rect, 3.0, Color32::from_rgb(c[0], c[1], c[2]));
            if resp.clicked() {
                app.set_color_selected(c);
                app.pending_edit = None;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label(tr("Type"));
        let holes = app.selection.iter().filter(|id| app.scene.get(**id).is_some_and(|o| o.hole)).count();
        if ui.selectable_label(holes == 0, tr("Solid")).clicked() && holes > 0 {
            app.set_hole_selected(false);
        }
        if ui.selectable_label(holes == n, format!("○ {}", tr("Hole"))).on_hover_text(tr("Cuts whatever it overlaps; stays movable")).clicked() && holes < n {
            app.set_hole_selected(true);
        }
        let any_cut = app.selection.iter().any(|id| app.holes.cuts.contains_key(id)) || holes > 0;
        if any_cut && ui.small_button(tr("Apply holes")).on_hover_text(tr("Make the cut permanent (removes the holes that are used up)")).clicked()
        {
            let ctx = ui.ctx().clone();
            app.apply_holes_selected(&ctx);
        }
    });
    ui.add_space(6.0);

    // ----- inspector sections -----
    ui.add_space(2.0);
    egui::ScrollArea::vertical().id_salt("tab_scroll").auto_shrink([false, false]).show(ui, |ui| {
        // settings of a generated shape (bolt, gear, box…): edit and rebuild it
        if n == 1 {
            shape_settings(app, ui, id);
        }
        egui::CollapsingHeader::new(RichText::new(tr("Position & size")).strong()).id_salt("insp_transform").default_open(true).show(ui, |ui| {
            let locked = app.any_locked_selected();
            ui.add_enabled_ui(!locked, |ui| {
                if n > 1 {
                    ui.weak(tr("Editing the group's bounding box."));
                }
                ui.horizontal(|ui| {
                    ui.label(tr("Position of"));
                    egui::ComboBox::from_id_salt("posref")
                        .selected_text(match app.pos_ref {
                            PosRef::Center => tr("Centre"),
                            PosRef::BottomCenter => tr("Bottom centre"),
                            PosRef::MinCorner => tr("Min corner"),
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut app.pos_ref, PosRef::BottomCenter, tr("Bottom centre"));
                            ui.selectable_value(&mut app.pos_ref, PosRef::Center, tr("Centre"));
                            ui.selectable_value(&mut app.pos_ref, PosRef::MinCorner, tr("Min corner"));
                        });
                });
                let b = app.selection_bounds();
                let refp = match app.pos_ref {
                    PosRef::Center => b.center(),
                    PosRef::BottomCenter => Vec3::new(b.center().x, b.center().y, b.min.z),
                    PosRef::MinCorner => b.min,
                };
                let mut p = refp;
                let mut changed = false;
                ui.horizontal(|ui| {
                    for a in 0..3 {
                        changed |= axis_drag(ui, a, &mut p[a], 0.1, " mm", dec).changed();
                    }
                });
                if changed {
                    app.checkpoint_coalesced(n_("Move"));
                    let d = p - refp;
                    for sid in app.selection.clone() {
                        if let Some(o) = app.scene.get_mut(sid) {
                            o.transform.translation += d;
                        }
                    }
                }

                // size
                let size = b.size();
                let mut s = size;
                let mut changed_axis = None;
                ui.horizontal(|ui| {
                    ui.label(tr("Size"));
                    ui.checkbox(&mut app.lock_ratio, tr("Lock proportions")).on_hover_text(tr("Keep proportions"));
                });
                ui.horizontal(|ui| {
                    for a in 0..3 {
                        if axis_drag(ui, a, &mut s[a], 0.1, " mm", dec).changed() {
                            changed_axis = Some(a);
                        }
                    }
                });
                if let Some(a) = changed_axis {
                    if size[a] > 1e-6 && s[a] > 1e-4 {
                        let k = s[a] / size[a];
                        let factor = if app.lock_ratio {
                            Vec3::splat(k)
                        } else {
                            let mut f = Vec3::ONE;
                            f[a] = k;
                            f
                        };
                        app.scale_selection(factor, n_("Resize"));
                    }
                }
                // percentage scale
                ui.horizontal(|ui| {
                    ui.label(tr("Scale"));
                    let mut pct = 100.0f32;
                    if ui.add(num(&mut pct, Kind::Plain).speed(0.5).suffix(" %").range(1.0..=10000.0)).on_hover_text(tr(NUM_TIP)).changed()
                        && (pct - 100.0).abs() > 1e-3
                    {
                        app.scale_selection(Vec3::splat(pct / 100.0), n_("Scale"));
                    }
                    for (t, f) in [("50%", 0.5), ("200%", 2.0), (tr("in to mm"), 25.4), (tr("mm to in"), 1.0 / 25.4)] {
                        if ui.small_button(t).clicked() {
                            app.pending_edit = None;
                            app.scale_selection(Vec3::splat(f), n_("Scale"));
                            app.pending_edit = None;
                        }
                    }
                });

                // rotation (single object)
                if n == 1 {
                    if let Some(o) = app.scene.get(id) {
                        let r0 = o.transform.euler_deg();
                        let mut r = r0;
                        let mut changed = false;
                        ui.label(tr("Rotation"));
                        ui.horizontal(|ui| {
                            for a in 0..3 {
                                changed |= axis_drag(ui, a, &mut r[a], 0.5, "°", 2).changed();
                            }
                        });
                        if changed {
                            app.checkpoint_coalesced(n_("Rotate"));
                            if let Some(o) = app.scene.get_mut(id) {
                                o.transform.set_euler_deg(r);
                            }
                        }
                    }
                }
                ui.horizontal(|ui| {
                    ui.label(tr("Rotate 90°"));
                    for a in 0..3 {
                        if ui.small_button(RichText::new(format!("{}+", AXIS_NAMES[a])).color(AXIS_COLORS[a])).clicked() {
                            app.rotate_selection(a, 90.0);
                        }
                        if ui.small_button(RichText::new(format!("{}−", AXIS_NAMES[a])).color(AXIS_COLORS[a])).clicked() {
                            app.rotate_selection(a, -90.0);
                        }
                    }
                });
                if ui.small_button(tr("Reset rotation & scale")).clicked() {
                    app.reset_transform_selected();
                }
            });
        });
        let problems = app.primary_report().is_some_and(|r| !r.problems().is_empty());
        let health = if problems { RichText::new(format!("{}  ⚠", tr("Health"))).strong().color(Color32::from_rgb(255, 170, 80)) } else { RichText::new(tr("Health")).strong() };
        egui::CollapsingHeader::new(health).id_salt("insp_health").default_open(problems).show(ui, |ui| {
            ui.scope(|ui| {
                if let Some(r) = app.primary_report() {
                    egui::Grid::new("report").num_columns(2).striped(true).show(ui, |ui| {
                        ui.label(tr("Triangles"));
                        ui.label(r.triangles.to_string());
                        ui.end_row();
                        ui.label(tr("Vertices"));
                        ui.label(r.vertices.to_string());
                        ui.end_row();
                        ui.label(tr("Shells"));
                        ui.label(r.components.to_string());
                        ui.end_row();
                        ui.label(tr("Volume"));
                        ui.label(format!("{:.2} cm³", r.volume_mm3 / 1000.0));
                        ui.end_row();
                        ui.label(tr("Surface"));
                        ui.label(format!("{:.2} cm²", r.area_mm2 / 100.0));
                        ui.end_row();
                        if let Some(b) = r.bounds {
                            let s = b.size();
                            ui.label(tr("Bounds"));
                            ui.label(format!("{:.2} × {:.2} × {:.2} mm", s.x, s.y, s.z));
                            ui.end_row();
                        }
                    });
                    let probs = crate::core_texts::problems(&r);
                    if probs.is_empty() {
                        ui.label(RichText::new(format!("✔ {}", tr("Watertight, ready to print"))).color(Color32::from_rgb(110, 210, 120)));
                    } else {
                        for p in probs {
                            ui.label(RichText::new(format!("⚠ {p}")).color(Color32::from_rgb(255, 170, 80)));
                        }
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button(tr("Make solid…")).on_hover_text(tr("For badly broken meshes: rebuild as one closed solid")).clicked() {
                        app.start_preview(PreviewKind::MakeSolid);
                    }
                    if ui
                        .button(tr("Repair"))
                        .on_hover_text(tr("Weld, remove degenerate/duplicate faces, fix orientation, fill holes"))
                        .clicked()
                    {
                        app.repair_selected(&ctx);
                    }
                    ui.label(tr("Weld tol."));
                    ui.add(
                        num(&mut app.settings.weld_tolerance, Kind::Length).speed(0.0001).range(0.0..=1.0).max_decimals(5).suffix(" mm"),
                    )
                    .on_hover_text(tr(NUM_TIP));
                });
            });
        });
    });
}

/// Settings of a generated object (gear, bolt, box…), applied by rebuilding it.
fn shape_settings(app: &mut App, ui: &mut egui::Ui, id: s3d_core::ObjectId) {
    let Some(o) = app.scene.get(id) else { return };
    let Some(orig) = o.parametric() else {
        if app.param_edit.is_some_and(|(i, _)| i == id) {
            app.param_edit = None;
        }
        return;
    };
    let painted = o.mesh.mesh.is_painted();
    let locked = o.locked;
    let mut work = match app.param_edit {
        Some((i, w)) if i == id => w,
        _ => orig,
    };
    egui::CollapsingHeader::new(RichText::new(trf!("{} settings", tr(orig.display_name()))).strong())
        .id_salt("shape_settings")
        .default_open(true)
        .show(ui, |ui| {
            // long hints wrap instead of widening the panel
            ui.set_max_width(ui.available_width());
            ui.add_enabled_ui(!locked, |ui| {
                primitive_fields(ui, &mut work, "side_params");
                let changed = work != orig;
                ui.horizontal(|ui| {
                    if ui.add_enabled(changed, egui::Button::new(RichText::new(tr("Apply")).strong())).on_hover_text(tr("Rebuild with these settings")).clicked() {
                        app.rebuild_parametric(id, work);
                        work = app.scene.get(id).and_then(|o| o.parametric()).unwrap_or(work);
                    }
                    if ui.add_enabled(changed, egui::Button::new(tr("Revert"))).clicked() {
                        work = orig;
                    }
                    if changed && painted {
                        ui.weak(tr("Applying removes the paint"));
                    } else if !changed {
                        ui.weak(tr("Change a setting, then Apply"));
                    }
                });
            });
        });
    app.param_edit = Some((id, work));
    ui.separator();
}

/// A group of controls kept together on one line. In a wrapping layout (the preview
/// bar) the group moves to the next line as a whole when it doesn't fit, using its
/// width from the previous frame.
pub fn row(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    if !ui.layout().main_wrap {
        ui.horizontal(add);
        return;
    }
    let id = ui.next_auto_id().with("row_w");
    let w: Option<f32> = ui.data(|d| d.get_temp(id));
    let at_start = ui.cursor().min.x <= ui.max_rect().min.x + 1.0;
    if let Some(w) = w {
        if !at_start && w > ui.available_size_before_wrap().x {
            ui.end_row();
        }
    }
    let r = ui.horizontal(add).response;
    ui.data_mut(|d| d.insert_temp(id, r.rect.width()));
}

/// The settings of a mesh operation, as small groups of controls. The side panel stacks
/// the groups; the bottom bar of a running preview lays them out side by side.
pub fn op_settings(app: &mut App, ui: &mut egui::Ui, kind: PreviewKind) {
    use crate::app::SmoothMode;
    use s3d_core::sdf::{Pattern, RoundMode};
    let tris: usize = app.selection.iter().filter_map(|id| app.scene.get(*id)).map(|o| o.mesh.mesh.triangles.len()).sum();
    let sel_b = app.scene.bounds_of(&app.selection);
    let t = &mut app.mesh_tools;
    match kind {
        PreviewKind::Simplify => {
            row(ui, |ui| {
                ui.label(tr("Keep"));
                ui.add(egui::Slider::new(&mut t.simplify_pct, 1.0..=99.0).suffix(" %").max_decimals(0));
                ui.weak(trf!("≈ {} tris", (tris as f32 * t.simplify_pct / 100.0) as usize));
            });
            row(ui, |ui| {
                ui.label(tr("Max deviation"));
                ui.add(num(&mut t.simplify_err, Kind::Length).speed(0.005).range(0.0..=10.0).max_decimals(3).suffix(" mm"))
                    .on_hover_text(tr("Stop before the surface moves more than this. 0 = no limit"));
            });
        }
        PreviewKind::Smooth => {
            row(ui, |ui| {
                ui.selectable_value(&mut t.smooth_mode, SmoothMode::Subdivide, tr("Subdivide"))
                    .on_hover_text(tr("Loop subdivision: rounder surface, 4× triangles per level"));
                ui.selectable_value(&mut t.smooth_mode, SmoothMode::Relax, tr("Relax"))
                    .on_hover_text(tr("Taubin smoothing: removes facets/noise, same triangle count, no shrinking"));
                ui.selectable_value(&mut t.smooth_mode, SmoothMode::SubdivideFlat, tr("Refine"))
                    .on_hover_text(tr("Split triangles without changing the shape"));
            });
            row(ui, |ui| match t.smooth_mode {
                SmoothMode::Relax => {
                    ui.label(tr("Iterations"));
                    ui.add(egui::DragValue::new(&mut t.relax_iters).range(1..=200));
                }
                _ => {
                    ui.label(tr("Levels"));
                    ui.add(egui::DragValue::new(&mut t.smooth_levels).range(1..=4));
                    ui.weak(trf!("gives {} tris", tris << (2 * t.smooth_levels)));
                }
            });
            if t.smooth_mode != SmoothMode::SubdivideFlat {
                row(ui, |ui| {
                    ui.checkbox(&mut t.keep_sharp, tr("Keep edges sharper than"));
                    ui.add_enabled(t.keep_sharp, num(&mut t.crease_deg, Kind::Angle).range(1.0..=179.0).suffix("°"));
                });
            }
        }
        PreviewKind::Round => {
            row(ui, |ui| {
                ui.label(tr("Radius"));
                ui.add(num(&mut t.round_radius, Kind::Length).speed(0.05).range(0.05..=100.0).max_decimals(2).suffix(" mm"))
                    .on_hover_text(tr(NUM_TIP));
            });
            row(ui, |ui| {
                ui.selectable_value(&mut t.round_mode, RoundMode::Convex, tr("Outside")).on_hover_text(tr("Round convex edges and corners"));
                ui.selectable_value(&mut t.round_mode, RoundMode::Concave, tr("Inside")).on_hover_text(tr("Fill concave edges with a fillet"));
                ui.selectable_value(&mut t.round_mode, RoundMode::Both, tr("Both"));
            });
            row(ui, |ui| {
                ui.label(tr("Detail"));
                ui.add(num(&mut t.round_voxel, Kind::Length).speed(0.01).range(0.0..=10.0).max_decimals(3).suffix(" mm"))
                    .on_hover_text(tr("Voxel size. Smaller = more accurate and slower. 0 = automatic"));
                if t.round_voxel == 0.0 && !sel_b.is_empty() {
                    ui.weak(trf!("auto ≈ {} mm", format!("{:.2}", s3d_core::sdf::auto_voxel(t.round_radius, &sel_b))));
                }
            });
            ui.checkbox(&mut t.round_simplify, tr("Reduce triangles afterwards"));
        }
        PreviewKind::ExtrudeDown => {
            row(ui, |ui| {
                ui.label(tr("From height"));
                let (lo, hi) = if sel_b.is_empty() { (0.0, 100.0) } else { (sel_b.min.z, sel_b.max.z) };
                ui.spacing_mut().slider_width = 180.0;
                ui.add(egui::Slider::new(&mut t.extrude_height, lo..=hi).show_value(false))
                    .on_hover_text(tr("Every underside below this height is extended straight down to the plate"));
                // fixed width, so the bar doesn't change size as the value changes
                let field = egui::DragValue::new(&mut t.extrude_height).range(lo..=hi).speed(0.1).suffix(" mm").max_decimals(1);
                ui.add_sized([78.0, ui.spacing().interact_size.y], field);
            });
        }
        PreviewKind::Fins => {
            row(ui, |ui| {
                ui.label(tr("Overhang over"));
                ui.add(num(&mut t.fin_angle, Kind::Angle).speed(0.5).range(10.0..=89.0).suffix("°"))
                    .on_hover_text(tr("Faces leaning further than this from vertical get fins (45° is the usual slicer setting)"));
            });
            row(ui, |ui| {
                ui.label(tr("Fins"));
                ui.add(num(&mut t.fin_thickness, Kind::Length).speed(0.05).range(0.2..=10.0).suffix(" mm"))
                    .on_hover_text(tr("Thickness: two lines of your nozzle (0.8 for a 0.4 nozzle) prints clean and still snaps off"));
                ui.label(tr("every"));
                ui.add(num(&mut t.fin_spacing, Kind::Length).speed(0.1).range(0.5..=100.0).suffix(" mm"))
                    .on_hover_text(tr("Distance between fins: how far the ceiling bridges between them"));
            });
            row(ui, |ui| {
                ui.label(tr("fin|Top"));
                ui.add(num(&mut t.fin_top, Kind::Length).speed(0.05).range(0.0..=50.0).suffix(" mm")).on_hover_text(
                    tr("Each fin flares out (at 45°, so it prints) to this width just under the ceiling, holding it up across a wide strip. \
                     At or below the fin thickness: straight fins"),
                );
            });
            row(ui, |ui| {
                ui.label(tr("Gap"));
                ui.add(num(&mut t.fin_gap, Kind::Length).speed(0.01).range(0.0..=2.0).max_decimals(2).suffix(" mm"))
                    .on_hover_text(tr("Air under the ceiling and at the ends, so they break away. About one layer height"));
            });
            row(ui, |ui| {
                let mut skip = t.fin_max_bridge > 0.0;
                if ui
                    .checkbox(&mut skip, tr("Skip spans up to"))
                    .on_hover_text(tr("Openings this narrow between their side walls get no fins: your printer bridges them"))
                    .changed()
                {
                    t.fin_max_bridge = if skip { 8.0 } else { 0.0 };
                }
                if skip {
                    ui.add(num(&mut t.fin_max_bridge, Kind::Length).speed(0.1).range(0.5..=200.0).suffix(" mm"))
                        .on_hover_text(tr("Most printers bridge 8–10 mm cleanly"));
                }
            });
            row(ui, |ui| {
                ui.checkbox(&mut t.fin_pegs, tr("On pegs")).on_hover_text(
                    tr("Stand each fin on small tapered pegs instead of its whole bottom edge: a quick snip or file and they're off"),
                );
                ui.add_enabled(t.fin_pegs, num(&mut t.fin_peg_lift, Kind::Length).speed(0.05).range(0.2..=10.0).suffix(" mm"))
                    .on_hover_text(tr("Height of the pegs: the gap between the fin and the surface under it"));
                ui.add_enabled(t.fin_pegs, egui::Label::new(tr("every")));
                ui.add_enabled(t.fin_pegs, num(&mut t.fin_peg_spacing, Kind::Length).speed(0.1).range(1.0..=100.0).suffix(" mm"))
                    .on_hover_text(tr("Distance between pegs along a fin (there's always one near each end)"));
            });
            row(ui, |ui| {
                use s3d_core::fins::FinDir;
                ui.label(tr("Run"));
                ui.selectable_value(&mut t.fin_dir, FinDir::Auto, tr("Auto")).on_hover_text(tr("Across each opening's short side, so they slide out"));
                ui.selectable_value(&mut t.fin_dir, FinDir::X, tr("Along X"));
                ui.selectable_value(&mut t.fin_dir, FinDir::Y, tr("Along Y"));
            });
            row(ui, |ui| {
                ui.checkbox(&mut t.fin_plate, tr("Down to the plate"))
                    .on_hover_text(tr("Also under overhangs that hang over the plate, not just in holes and slots"));
                ui.checkbox(&mut t.fin_join, tr("Part of the object"))
                    .on_hover_text(tr("Off: the fins are their own object, easy to move or delete. On: joined into the model"));
            });
            if app.face_rt.count() > 0 {
                ui.checkbox(&mut t.fin_faces, trf!("Only on the {} selected faces", app.face_rt.count()))
                    .on_hover_text(tr("Limit them to the faces picked with Select faces (S)"));
            }
        }
        PreviewKind::Hollow => {
            row(ui, |ui| {
                ui.label(tr("Wall"));
                ui.add(num(&mut t.hollow_wall, Kind::Length).speed(0.05).range(0.2..=100.0).max_decimals(2).suffix(" mm"))
                    .on_hover_text(tr(NUM_TIP));
            });
            row(ui, |ui| {
                ui.label(tr("Detail"));
                ui.add(num(&mut t.hollow_voxel, Kind::Length).speed(0.01).range(0.0..=10.0).max_decimals(3).suffix(" mm"))
                    .on_hover_text(tr("Voxel size for the inside surface. 0 = automatic"));
            });
            row(ui, |ui| {
                ui.checkbox(&mut t.hollow_drain, tr("Drain hole"))
                    .on_hover_text(tr("A hole through the bottom wall (for resin, or to let air out), added as a hole object you can move"));
                ui.add_enabled(t.hollow_drain, num(&mut t.hollow_drain_d, Kind::Length).speed(0.05).range(0.5..=50.0).suffix(" mm"));
            });
        }
        PreviewKind::MakeSolid => {
            row(ui, |ui| {
                ui.selectable_value(&mut t.solid_shell, false, tr("Solid"))
                    .on_hover_text(tr("Fill the inside: closes holes, merges overlapping parts, removes inner walls"));
                ui.selectable_value(&mut t.solid_shell, true, tr("Shell"))
                    .on_hover_text(tr("Thicken the surface itself — for open sheets and scans of thin things"));
                if t.solid_shell {
                    ui.add(num(&mut t.solid_thickness, Kind::Length).speed(0.05).range(0.1..=50.0).suffix(" mm"));
                }
            });
            row(ui, |ui| {
                ui.label(tr("Detail"));
                ui.add(num(&mut t.solid_voxel, Kind::Length).speed(0.01).range(0.0..=10.0).max_decimals(3).suffix(" mm"))
                    .on_hover_text(tr("Size of the rebuilt triangles. 0 = automatic (1/200 of the size)"));
            });
            ui.checkbox(&mut t.solid_adaptive, tr("Fewer triangles on flat areas")).on_hover_text(tr("Off = an even remesh"));
        }
        PreviewKind::Pattern => {
            row(ui, |ui| {
                ui.selectable_value(&mut t.pattern, Pattern::Voronoi, tr("Voronoi")).on_hover_text(tr("The skin cut into organic cells"));
                ui.selectable_value(&mut t.pattern, Pattern::Wireframe, tr("Wireframe"))
                    .on_hover_text(tr("Struts along the edges of a low-poly version"));
                ui.selectable_value(&mut t.pattern, Pattern::Gyroid, tr("Gyroid")).on_hover_text(tr("Filled with a gyroid lattice"));
            });
            row(ui, |ui| {
                ui.label(tr("Cell"));
                ui.add(num(&mut t.pattern_cell, Kind::Length).speed(0.1).range(1.0..=200.0).suffix(" mm"));
            });
            row(ui, |ui| {
                ui.label(tr("Strut / wall"));
                ui.add(num(&mut t.pattern_thickness, Kind::Length).speed(0.05).range(0.2..=50.0).suffix(" mm"));
            });
            match t.pattern {
                Pattern::Voronoi => {
                    row(ui, |ui| {
                        ui.label(tr("Depth"));
                        ui.add(num(&mut t.pattern_skin, Kind::Length).speed(0.05).range(0.2..=50.0).suffix(" mm"))
                            .on_hover_text(tr("How deep the cell borders go into the part"));
                    });
                    row(ui, |ui| {
                        ui.label(tr("Variation"));
                        ui.add(egui::DragValue::new(&mut t.pattern_seed).range(1..=9999)).on_hover_text(tr("Try another random cell layout"));
                    });
                }
                Pattern::Gyroid => {
                    row(ui, |ui| {
                        ui.label(tr("Outer skin"));
                        ui.add(num(&mut t.pattern_skin, Kind::Length).speed(0.05).range(0.0..=50.0).suffix(" mm"))
                            .on_hover_text(tr("0 = open lattice; more = closed part with lattice inside (light infill)"));
                    });
                }
                Pattern::Wireframe => {}
            }
            row(ui, |ui| {
                ui.label(tr("Detail"));
                ui.add(num(&mut t.pattern_voxel, Kind::Length).speed(0.01).range(0.0..=10.0).max_decimals(3).suffix(" mm"))
                    .on_hover_text(tr("0 = automatic"));
            });
        }
        PreviewKind::Cut => cut_settings(app, ui),
        PreviewKind::Texture => {}
    }
}

/// Array copies: a grid, or copies around a centre.
fn array_settings(app: &mut App, ui: &mut egui::Ui) {
    let a = &mut app.array;
    row(ui, |ui| {
        ui.selectable_value(&mut a.circular, false, tr("Grid"));
        ui.selectable_value(&mut a.circular, true, tr("Circular")).on_hover_text(tr("Copies around a centre: spokes, bolt circles, petals"));
    });
    if a.circular {
        row(ui, |ui| {
            ui.label(tr("Copies"));
            ui.add(egui::DragValue::new(&mut a.circ_count).range(2..=360).suffix(format!(" {}", tr("in total"))));
        });
        row(ui, |ui| {
            ui.label(tr("Over"));
            ui.add(num(&mut a.circ_angle, Kind::Angle).speed(1.0).range(-360.0..=360.0).suffix("°"));
            if ui.small_button("360°").on_hover_text(tr("All the way round")).clicked() {
                a.circ_angle = 360.0;
            }
        });
        row(ui, |ui| {
            ui.label(tr("Centre"));
            ui.selectable_value(&mut a.circ_plate_centre, false, tr("Beside it"));
            ui.selectable_value(&mut a.circ_plate_centre, true, tr("Plate centre"));
        });
        if !a.circ_plate_centre {
            row(ui, |ui| {
                ui.label(tr("Radius"));
                ui.add(num(&mut a.circ_radius, Kind::Length).speed(0.5).range(0.0..=10000.0).suffix(" mm"))
                    .on_hover_text(tr("The centre is this far to the left (−X) of the selection's centre"));
            });
        }
        ui.checkbox(&mut a.circ_rotate, tr("Face the centre"));
    } else {
        row(ui, |ui| {
            ui.label(tr("Copies"));
            for k in 0..3 {
                ui.label(RichText::new(AXIS_NAMES[k]).color(AXIS_COLORS[k]));
                ui.add(egui::DragValue::new(&mut a.count[k]).range(1..=100).suffix("×"));
            }
        });
        let size = app.selection_bounds().size();
        let a = &mut app.array;
        row(ui, |ui| {
            ui.label(tr("Pitch"));
            for k in 0..3 {
                ui.add(num(&mut a.spacing[k], Kind::Length).speed(0.5).suffix(" mm")).on_hover_text(tr(NUM_TIP));
            }
            if ui.small_button(tr("Fit")).on_hover_text(tr("Pitch = the selection's size plus 5 mm")).clicked() {
                a.spacing = size + Vec3::splat(5.0);
            }
        });
    }
}

/// The Array tool's bar at the bottom of the view.
pub fn array_bar(app: &mut App, ui: &mut egui::Ui, width: f32) {
    ui.set_width(width);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(tr("Array")).strong());
        ui.add_space(6.0);
        array_settings(app, ui);
    });
    ui.add_space(2.0);
    let a = &app.array;
    let total = if a.circular { a.circ_count.max(2) } else { a.count.iter().product::<u32>() };
    ui.horizontal(|ui| {
        ui.weak(trf!("{} copies in all, the original included · the outline shows where they go", total));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(tr("Cancel")).on_hover_text("Esc").clicked() {
                app.array_open = false;
            }
            if ui.add_enabled(total > 1, egui::Button::new(RichText::new(tr("Create")).strong())).on_hover_text("Enter").clicked() {
                app.array_selected();
                app.array_open = false;
            }
        });
    });
}

/// Cut plane, what to keep, and connectors.
fn cut_settings(app: &mut App, ui: &mut egui::Ui) {
    use s3d_core::connectors::ConnectorKind;
    let b = app.selection_bounds();
    if b.is_empty() {
        return;
    }
    row(ui, |ui| {
        ui.label(tr("Plane"));
        for a in 0..3 {
            let on = app.cut.axis == a && app.cut.face.is_none() && !app.cut.picking;
            let t = if on { RichText::new(AXIS_NAMES[a]).strong().color(Color32::WHITE) } else { RichText::new(AXIS_NAMES[a]).color(AXIS_COLORS[a]) };
            if ui.selectable_label(on, t).clicked() {
                app.cut.axis = a;
                app.cut.face = None;
                app.cut.picking = false;
                app.cut.offset = b.center()[a];
            }
        }
        if ui
            .selectable_label(app.cut.picking || app.cut.face.is_some(), tr("From a face"))
            .on_hover_text(tr("Click a face of a model: the plane lies on it, then move it with Position"))
            .clicked()
        {
            app.cut.picking = true;
        }
    });
    if app.cut.picking {
        ui.weak(tr("Click a face of a model to lay the plane on it."));
    }
    let (lo, hi) = app.cut.range(b);
    row(ui, |ui| {
        ui.label(tr("Position"));
        ui.spacing_mut().slider_width = 160.0;
        ui.add(egui::Slider::new(&mut app.cut.offset, lo..=hi).show_value(false));
        let field = egui::DragValue::new(&mut app.cut.offset).range(lo..=hi).speed(0.1).suffix(" mm").max_decimals(2);
        ui.add_sized([84.0, ui.spacing().interact_size.y], field);
        if app.cut.face.is_some() && ui.small_button(tr("On the face")).on_hover_text(tr("Put the plane back on the clicked face")).clicked() {
            app.cut.offset = 0.0;
        }
    });
    // tip the plane about the other two axes (it turns about the middle of the selection)
    let (ti, tj) = app.cut.tilt_axes();
    if app.cut.face.is_none() {
    row(ui, |ui| {
        ui.label(tr("Tilt"));
        for (k, ax) in [ti, tj].into_iter().enumerate() {
            ui.label(RichText::new(AXIS_NAMES[ax]).color(AXIS_COLORS[ax]));
            ui.add(num(&mut app.cut.tilt[k], Kind::Angle).speed(0.5).range(-89.0..=89.0).suffix("°"))
                .on_hover_text(trf!("Tip the plane about {}", AXIS_NAMES[ax]));
        }
        if app.cut.tilt != [0.0; 2] && ui.small_button(tr("Straight")).clicked() {
            app.cut.tilt = [0.0; 2];
        }
    });
    }
    row(ui, |ui| {
        ui.label(tr("Keep"));
        ui.selectable_value(&mut app.cut.keep, CutKeep::Both, tr("Both"));
        ui.selectable_value(&mut app.cut.keep, CutKeep::Above, tr("Upper"));
        ui.selectable_value(&mut app.cut.keep, CutKeep::Below, tr("Lower"));
    });
    let c = &mut app.cut.conn;
    row(ui, |ui| {
        ui.label(tr("Connectors"));
        ui.selectable_value(&mut c.kind, ConnectorKind::None, tr("connectors|None"));
        ui.selectable_value(&mut c.kind, ConnectorKind::Pegs, tr("Pegs")).on_hover_text(tr("Pegs on the lower part, matching holes in the upper part"));
        ui.selectable_value(&mut c.kind, ConnectorKind::Dowels, tr("Dowels")).on_hover_text(tr("Holes in both parts and separate dowel pins"));
    });
    if c.kind != ConnectorKind::None {
        row(ui, |ui| {
            ui.label("Ø");
            ui.add(num(&mut c.diameter, Kind::Length).speed(0.1).range(1.0..=50.0).suffix(" mm")).on_hover_text(tr("Diameter"));
            ui.label(tr("Depth"));
            ui.add(num(&mut c.depth, Kind::Length).speed(0.1).range(1.0..=100.0).suffix(" mm")).on_hover_text(tr("How far into each part"));
        });
        row(ui, |ui| {
            ui.label(tr("Clearance"));
            ui.add(num(&mut c.clearance, Kind::Length).speed(0.01).range(0.0..=1.0).suffix(" mm"))
                .on_hover_text(tr("Play in the holes so printed parts fit (0.15–0.3 mm)"));
        });
        row(ui, |ui| {
            ui.label(tr("How many"));
            ui.selectable_value(&mut c.count, 0, tr("Auto"));
            for k in 1..=4u32 {
                ui.selectable_value(&mut c.count, k, k.to_string());
            }
        });
    }
}

fn edge_controls(ui: &mut egui::Ui, edge: &mut s3d_core::primitives::Edge) {
    use s3d_core::primitives::EdgeKind;
    ui.label(tr("Edges"));
    ui.horizontal(|ui| {
        ui.selectable_value(&mut edge.kind, EdgeKind::Sharp, tr("Sharp"));
        ui.selectable_value(&mut edge.kind, EdgeKind::Fillet, tr("Fillet"));
        ui.selectable_value(&mut edge.kind, EdgeKind::Chamfer, tr("Chamfer"));
    });
    ui.end_row();
    if edge.kind != EdgeKind::Sharp {
        ui.label(if edge.kind == EdgeKind::Fillet { tr("Radius") } else { tr("Chamfer") });
        ui.add(num(&mut edge.size, Kind::Length).speed(0.1).range(0.0..=1000.0).suffix(" mm")).on_hover_text(tr(NUM_TIP));
        ui.end_row();
    }
    if edge.kind == EdgeKind::Fillet {
        ui.label(tr("Round segments"));
        ui.add(egui::DragValue::new(&mut edge.segments).range(2..=64));
        ui.end_row();
    }
}

impl App {
    pub fn start_cut(&mut self) {
        self.tool = Tool::Cut;
        self.cut.picking = false;
        if !self.selection.is_empty() {
            let (lo, hi) = self.cut.range(self.selection_bounds());
            self.cut.offset = (lo + hi) * 0.5;
            self.preview = None;
            self.start_preview(PreviewKind::Cut);
        }
    }

    pub fn scale_selection(&mut self, factor: Vec3, label: &str) {
        if self.selection.is_empty() {
            return;
        }
        self.checkpoint_coalesced(label);
        let b = self.selection_bounds();
        // keep the bottom centre fixed so objects stay on the plate
        let pivot = Vec3::new(b.center().x, b.center().y, b.min.z);
        for id in self.selection.clone() {
            let Some(o) = self.scene.get(id) else { continue };
            if o.transform.rotation.angle_between(glam::Quat::IDENTITY) < 1e-4 {
                // local axes == world axes: just scale the transform
                if let Some(o) = self.scene.get_mut(id) {
                    o.transform.scale *= factor;
                    o.transform.translation = pivot + (o.transform.translation - pivot) * factor;
                }
            } else {
                // rotated: scale along world axes by baking into the mesh
                let mut w = o.world_mesh();
                w.transform(&(glam::Mat4::from_translation(pivot) * glam::Mat4::from_scale(factor) * glam::Mat4::from_translation(-pivot)));
                self.scene.set_world_mesh(id, w);
            }
        }
    }

    pub fn rotate_selection(&mut self, axis: usize, deg: f32) {
        if self.selection.is_empty() {
            return;
        }
        self.checkpoint(n_("Rotate 90°"));
        let mut ax = Vec3::ZERO;
        ax[axis] = 1.0;
        let q = glam::Quat::from_axis_angle(ax, deg.to_radians());
        let c = self.selection_bounds().center();
        for id in self.selection.clone() {
            if let Some(o) = self.scene.get_mut(id) {
                o.transform.rotation = (q * o.transform.rotation).normalize();
                o.transform.translation = c + q * (o.transform.translation - c);
            }
        }
        for id in self.selection.clone() {
            self.scene.drop_to_plate(id);
        }
    }
}

fn cut_panel(app: &mut App, ui: &mut egui::Ui) {
    ui.heading(tr("Cut"));
    if app.selection.is_empty() {
        ui.label(tr("Select the object(s) to cut."));
        ui.separator();
        return;
    }
    cut_settings(app, ui);
    if app.preview.as_ref().is_none_or(|p| p.kind != PreviewKind::Cut) {
        app.start_preview(PreviewKind::Cut);
    }
    ui.weak(tr("The preview pulls the pieces apart so you can see the cut."));
    ui.horizontal(|ui| {
        if ui.button(RichText::new(format!("✂ {}", tr("Cut"))).strong()).on_hover_text("Enter").clicked() {
            app.apply_preview();
        }
        if ui.button(tr("Cancel")).on_hover_text("Esc").clicked() {
            app.tool = Tool::Select;
        }
    });
    ui.separator();
}

fn dialogs(app: &mut App, ctx: &egui::Context) {
    crate::print_dialog::window(app, ctx);
    crate::updates::window(app, ctx);
    crate::import_units::window(app, ctx);
    if app.recovery.is_some() {
        let mut choice = None;
        let r = app.recovery.as_ref().unwrap();
        egui::Modal::new(egui::Id::new("recovery")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading(tr("Recover unsaved work?"));
            ui.add_space(4.0);
            let age = if r.age_minutes < 1 { tr("less than a minute").to_string() } else { format!("{} min", r.age_minutes) };
            let what = r
                .original
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_else(|| tr("an untitled project").into());
            ui.label(trf!("QuickEdit3D didn't close normally last time. An autosave of {} from {} ago is available.", what, age));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(RichText::new(tr("Recover")).strong()).clicked() {
                    choice = Some(true);
                }
                if ui.button(tr("Discard")).clicked() {
                    choice = Some(false);
                }
            });
        });
        match choice {
            Some(true) => app.recover(ctx),
            Some(false) => {
                if let Some(r) = app.recovery.take() {
                    crate::autosave::discard(&r.file);
                }
            }
            None => {}
        }
    }

    if app.close_prompt {
        let mut choice = None;
        let name = app
            .current_file
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr("Untitled").into());
        egui::Modal::new(egui::Id::new("close_prompt")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.heading(tr("Save changes?"));
            ui.label(trf!("{} has unsaved changes.", name.as_str()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(RichText::new(tr("Save")).strong()).clicked() {
                    choice = Some(0);
                }
                if ui.button(tr("Don't save")).clicked() {
                    choice = Some(1);
                }
                if ui.button(tr("Cancel")).clicked() {
                    choice = Some(2);
                }
            });
        });
        match choice {
            Some(0) => {
                app.close_prompt = false;
                // armed only if the save really started (not cancelled / refused)
                app.close_after_save = app.save(ctx);
            }
            Some(1) => {
                app.close_prompt = false;
                crate::autosave::clear();
                app.allow_close = true;
            }
            Some(2) => app.close_prompt = false,
            _ => {}
        }
    }

    if app.new_prompt {
        let mut choice = None;
        let name = app
            .current_file
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr("Untitled").into());
        egui::Modal::new(egui::Id::new("new_prompt")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading(tr("Save before starting a new plate?"));
            ui.label(trf!("{} has unsaved changes.", name.as_str()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(RichText::new(tr("Save")).strong()).clicked() {
                    choice = Some(0);
                }
                if ui.button(tr("Don't save")).clicked() {
                    choice = Some(1);
                }
                if ui.button(tr("Cancel")).clicked() {
                    choice = Some(2);
                }
            });
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                choice = Some(2);
            }
        });
        match choice {
            Some(0) => {
                app.new_prompt = false;
                // armed only if the save really started (else stay on this plate)
                app.new_after_save = app.save(ctx);
            }
            Some(1) => {
                app.new_prompt = false;
                app.new_scene();
            }
            Some(2) => app.new_prompt = false,
            _ => {}
        }
    }

    if let Some(mut p) = app.add_dialog {
        let mut open = true;
        let mut add = false;
        let mut add_centre = false;
        egui::Window::new(trf!("Add {}", tr(p.display_name())))
            .id(egui::Id::new("add_shape_dialog"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, [0.0, 90.0])
            .show(ctx, |ui| {
                primitive_fields(ui, &mut p, "prim");
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(RichText::new(tr("Add to scene")).strong()).on_hover_text("Enter").clicked()
                        || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
                    {
                        add = true;
                    }
                    if ui.button(tr("Add at plate centre")).clicked() {
                        add_centre = true;
                    }
                });
            });
        if add_centre {
            let keep = app.settings.new_shapes;
            app.settings.new_shapes = crate::app::NewShapes::Centre;
            app.add_primitive(p);
            app.settings.new_shapes = keep;
            app.add_dialog = None;
        } else if add {
            app.add_primitive(p);
            app.add_dialog = None;
        } else if open {
            app.add_dialog = Some(p);
        } else {
            app.add_dialog = None;
        }
    }

    if app.show_settings {
        let mut open = true;
        egui::Window::new(tr("Settings")).id(egui::Id::new("settings_window")).open(&mut open).resizable(false).show(ctx, |ui| {
            egui::Grid::new("settings").num_columns(2).show(ui, |ui| {
                let s = &mut app.settings;
                ui.label(tr("Build plate X"));
                ui.add(num(&mut s.plate.x, Kind::Length).range(10.0..=2000.0).suffix(" mm"));
                ui.end_row();
                ui.label(tr("Build plate Y"));
                ui.add(num(&mut s.plate.y, Kind::Length).range(10.0..=2000.0).suffix(" mm"));
                ui.end_row();
                ui.label(tr("Build height"));
                ui.add(num(&mut s.plate_height, Kind::Length).range(10.0..=2000.0).suffix(" mm"));
                ui.end_row();
                ui.label(tr("Grid spacing"));
                ui.add(num(&mut s.grid_step, Kind::Length).range(0.5..=100.0).suffix(" mm"));
                ui.end_row();
                ui.label(tr("Gap when arranging"));
                ui.add(num(&mut s.arrange_gap, Kind::Length).range(0.0..=100.0).suffix(" mm"))
                    .on_hover_text(tr("Space between parts when Arrange packs them on the plate"));
                ui.end_row();
                ui.label(tr("New shapes"));
                ui.horizontal(|ui| {
                    use crate::app::NewShapes;
                    ui.selectable_value(&mut s.new_shapes, NewShapes::Click, tr("Click to place"))
                        .on_hover_text(tr("They follow the pointer: click the plate or a face (C: plate centre, Enter: beside the others)"));
                    ui.selectable_value(&mut s.new_shapes, NewShapes::Centre, tr("Plate centre"));
                    ui.selectable_value(&mut s.new_shapes, NewShapes::Beside, tr("Beside the others"));
                });
                ui.end_row();
                ui.label(tr("Snap: move"));
                ui.add(num(&mut s.snap_move, Kind::Length).range(0.01..=100.0).suffix(" mm"));
                ui.end_row();
                ui.label(tr("Snap: rotate"));
                ui.add(num(&mut s.snap_angle_deg, Kind::Angle).range(0.1..=90.0).suffix("°"));
                ui.end_row();
                ui.label(tr("Snap: scale"));
                ui.add(num(&mut s.snap_scale, Kind::Plain).range(0.01..=1.0));
                ui.end_row();
                ui.label(tr("Autosave every"));
                ui.add(num(&mut s.autosave_minutes, Kind::Plain).range(0.0..=60.0).suffix(" min"))
                    .on_hover_text(tr("0 = off. Recovery files are kept until you save or close normally."));
                ui.end_row();
                ui.label(tr("Decimals shown"));
                ui.add(egui::DragValue::new(&mut s.decimals).range(0..=4));
                ui.end_row();
                ui.label(tr("Field of view"));
                let mut fov = s.camera.fov_y.to_degrees();
                if ui.add(egui::Slider::new(&mut fov, 10.0..=90.0).suffix("°")).changed() {
                    s.camera.fov_y = fov.to_radians();
                }
                ui.end_row();
            });
            ui.separator();
            ui.label(RichText::new(tr("Mouse")).strong());
            ui.horizontal(|ui| {
                ui.label(tr("Left-drag on empty space"));
                ui.selectable_value(&mut app.settings.left_drag, crate::app::LeftDrag::Orbit, tr("Orbit"))
                    .on_hover_text(tr("3D Builder style: Shift+drag box-selects, right-drag pans"));
                ui.selectable_value(&mut app.settings.left_drag, crate::app::LeftDrag::BoxSelect, tr("Box select"))
                    .on_hover_text(tr("CAD style: right-drag orbits, middle-drag pans"));
            });
            ui.checkbox(&mut app.settings.drag_moves_objects, tr("Left-drag on an object moves it"));
            ui.separator();
            ui.checkbox(&mut app.settings.check_updates, tr("Check for a new version at start-up"))
                .on_hover_text(tr("At most once a day, QuickEdit3D asks GitHub for the latest release. Nothing else is sent."));
            ui.separator();
            ui.label(RichText::new(tr("Holes in saved 3MF files")).strong());
            ui.horizontal(|ui| {
                ui.selectable_value(&mut app.settings.holes_cut, false, tr("Negative parts"))
                    .on_hover_text(tr("Bambu Studio and OrcaSlicer keep them as editable negative parts"));
                ui.selectable_value(&mut app.settings.holes_cut, true, tr("Cut"))
                    .on_hover_text(tr("Cut into the model: works in every slicer (PrusaSlicer, Cura, …)"));
            });
            ui.weak(tr("Either way QuickEdit3D reopens the file with the holes still editable."));
            ui.checkbox(&mut app.settings.snap_objects, tr("Snap to other objects while moving"));
            ui.separator();
            ui.label(RichText::new(tr("Ask for units when importing STL, OBJ, PLY")).strong());
            ui.horizontal(|ui| {
                for a in crate::import_units::AskUnits::ALL {
                    ui.selectable_value(&mut app.settings.ask_units, a, tr(a.label()));
                }
            })
            .response
            .on_hover_text(tr("These files don't say their unit. Too small (under 3 mm) or more than twice the plate looks wrong: probably inches or metres."));
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(tr("Printer"));
                printer_combo(app, ui, "settings_printer");
            });
            ui.separator();
            language_settings(app, ui);
        });
        app.show_settings = open;
    }

    if app.show_shortcuts {
        let mut open = true;
        egui::Window::new(tr("Keyboard & mouse")).id(egui::Id::new("shortcuts_window")).open(&mut open).resizable(false).show(ctx, |ui| {
            egui::Grid::new("keys").num_columns(2).striped(true).show(ui, |ui| {
                // (indented under the line above, keys, what they do); key columns follow
                // keys.json, so editing the bindings also updates this list
                let kb = |a: &str, f: &str| crate::keys::label(a, f);
                let rows: Vec<(bool, String, String)> = vec![
                    (false, tr("Left-drag on an object").into(), tr("Move it (rests on objects under the cursor)").into()),
                    (true, tr("+ Alt / + Shift (while moving)").into(), tr("Move vertically / lock to X or Y").into()),
                    (true, tr("+ type 25 Enter (while moving)").into(), tr("Move exactly 25 mm that way (10,5 = X and Y; Esc cancels)").into()),
                    (false, tr("Arrow keys / Page Up, Down").into(), tr("Nudge the selection one grid step (Shift ×10, Alt ×0.1)").into()),
                    (false, tr("Left-drag on empty space").into(), tr("Orbit (or box select in CAD mouse mode)").into()),
                    (false, tr("Shift + left-drag").into(), tr("Box select, adds to selection (drag right: inside, drag left: touching)").into()),
                    (false, tr("Alt + left-drag").into(), tr("Always orbit").into()),
                    (false, tr("Right drag").into(), tr("Orbit").into()),
                    (false, tr("Shift + right-drag / middle-drag").into(), tr("Pan").into()),
                    (false, tr("Wheel").into(), tr("Zoom to cursor").into()),
                    (false, tr("Click / Shift+click").into(), tr("Select / add to selection").into()),
                    (false, tr("Double-click").into(), tr("Focus on point").into()),
                    (false, format!("{} / {} / {} / {}", kb("gizmo_move", "W"), kb("gizmo_rotate", "Q"), kb("gizmo_scale", "E"), kb("gizmo_hide", "Shift+Q")), tr("Move / rotate / scale / hide gizmo").into()),
                    (false, tr("Ctrl while dragging gizmo").into(), tr("Toggle snapping").into()),
                    (false, format!("{} / {} / {}", kb("measure", "Shift+T"), kb("lay_flat", "L"), kb("text", "Ctrl+Shift+Alt+T")), tr("Measure / lay flat / text tools").into()),
                    (false, format!("{} / {} / {}", kb("paint", "M"), kb("faces", "S"), kb("sculpt", "B")), tr("Paint / select faces / sculpt").into()),
                    (false, kb("sketch", "K"), tr("Sketch: draw shapes, then extrude or revolve them").into()),
                    (true, tr("R / C / P / L / V (sketching)").into(), tr("Rectangle / circle / polygon / outline / select").into()),
                    (true, tr("A / H / Enter (sketching)").into(), tr("Arc segments / make the shape a hole / extrude").into()),
                    (false, tr("Alt+click").into(), tr("Select one part of a group").into()),
                    (false, format!("{} / {}", kb("group", "Ctrl+G"), kb("ungroup", "Ctrl+Shift+G")), tr("Group / ungroup").into()),
                    (false, format!("{} / {}", kb("hide", "Ctrl+Q"), kb("show_all", "Ctrl+Alt+Q")), tr("Hide selected / show all").into()),
                    (false, kb("isolate", "Alt+Q"), tr("Isolate selection (again: show the rest)").into()),
                    (false, kb("lock", "Ctrl+L"), tr("Lock / unlock (locked objects can't be clicked or moved)").into()),
                    (false, kb("section", "Ctrl+Shift+Alt+C"), tr("Section view").into()),
                    (false, tr("Enter / Esc").into(), tr("Apply / cancel a preview or an array").into()),
                    (false, kb("drop", "D"), tr("Drop to plate").into()),
                    (false, format!("{} / {}", kb("frame_sel", "Shift+Z"), kb("frame_all", "Ctrl+Alt+Z")), tr("Frame selection / all").into()),
                    (false, format!("{} / {} / {} / {}", kb("view_front", "F"), kb("view_right", "J"), kb("view_top", "T"), kb("view_iso", "P")), tr("Front / right / top / iso view").into()),
                    (false, kb("ortho", "Shift+V"), tr("Toggle orthographic").into()),
                    (false, format!("{} / {}", kb("smooth", "F4"), kb("wireframe", "F3")), tr("Smooth shading / wireframe").into()),
                    (false, format!("{} / {}", kb("undo", "Ctrl+Z"), kb("redo", "Ctrl+Shift+Z")), tr("Undo / redo").into()),
                    (false, format!("{} , {}", kb("duplicate", "Ctrl+D"), kb("delete", "Del")), tr("Duplicate, delete").into()),
                    (false, "Ctrl+C / Ctrl+X / Ctrl+V".into(), tr("Copy / cut / paste objects (also into another project or a second window)").into()),
                    (false, kb("palette", "Ctrl+K"), tr("Command palette: search every action").into()),
                    (false, kb("help", "F1"), tr("This list").into()),
                    (false, "Ctrl+P".into(), tr("Print: check the plate, open it in your slicer").into()),
                    (false, "Esc".into(), tr("Cancel running operation / leave tool / clear selection").into()),
                    (false, tr("In number fields").into(), "20+5, (10+2)*3, 1in, 2.5cm, 45°, *2, /4, 50%".into()),
                ];
                for (sub, k, d) in rows {
                    let k = if sub { format!("  {k}") } else { k };
                    ui.label(RichText::new(k).monospace());
                    ui.label(d);
                    ui.end_row();
                }
            });
        });
        app.show_shortcuts = open;
    }

    if app.split_dialog {
        let mut open = true;
        egui::Window::new(tr("Split to fit the printer"))
            .id(egui::Id::new("split_window"))
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_TOP, [0.0, 90.0])
            .show(ctx, |ui| {
            use s3d_core::connectors::ConnectorKind;
            egui::Grid::new("split_fit").num_columns(2).show(ui, |ui| {
                ui.label(tr("Printer"));
                ui.horizontal(|ui| {
                    let s = &mut app.settings;
                    ui.add(num(&mut s.plate.x, Kind::Length).speed(1.0).range(50.0..=2000.0).suffix(" mm"));
                    ui.label("×");
                    ui.add(num(&mut s.plate.y, Kind::Length).speed(1.0).range(50.0..=2000.0).suffix(" mm"));
                    ui.label(format!("× {}", tr("height")));
                    ui.add(num(&mut s.plate_height, Kind::Length).speed(1.0).range(20.0..=2000.0).suffix(" mm"));
                });
                ui.end_row();
                ui.label("");
                printer_combo(app, ui, "split_printer");
                ui.end_row();
                ui.label(tr("Margin"));
                ui.add(num(&mut app.split_opts.margin, Kind::Length).speed(0.5).range(0.0..=50.0).suffix(" mm"))
                    .on_hover_text(tr("Kept free around each piece on the plate (brim, skirt)"));
                ui.end_row();
                let c = &mut app.split_opts.connectors;
                ui.label(tr("Joints"));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut c.kind, ConnectorKind::Pegs, tr("Pegs")).on_hover_text(tr("Pegs on one piece, holes in the next"));
                    ui.selectable_value(&mut c.kind, ConnectorKind::Dowels, tr("Dowels")).on_hover_text(tr("Holes in both pieces and separate pins"));
                    ui.selectable_value(&mut c.kind, ConnectorKind::None, tr("connectors|None")).on_hover_text(tr("Flat cuts, to glue"));
                });
                ui.end_row();
                if c.kind != ConnectorKind::None {
                    ui.label(tr("Peg size"));
                    ui.horizontal(|ui| {
                        ui.add(num(&mut c.diameter, Kind::Length).speed(0.1).range(1.0..=50.0).prefix("Ø ").suffix(" mm"));
                        ui.add(num(&mut c.depth, Kind::Length).speed(0.1).range(1.0..=50.0).prefix(format!("{} ", tr("depth"))).suffix(" mm"));
                        ui.add(num(&mut c.clearance, Kind::Length).speed(0.01).range(0.0..=1.0).prefix(format!("{} ", tr("play"))).suffix(" mm"));
                    });
                    ui.end_row();
                }
            });
            ui.separator();
            let over = app.oversize_selected();
            let mut o = app.split_opts;
            o.volume = app.build_volume();
            if app.selection.is_empty() {
                ui.weak(tr("Select the model to split."));
            } else if over.is_empty() {
                ui.label(tr("The selection already fits this printer."));
            } else {
                for (_, name, _, m) in &over {
                    let size = m.bounds().size();
                    let room = o.volume - glam::Vec3::new(o.margin * 2.0, o.margin * 2.0, 0.0);
                    let a = s3d_core::split::pieces_needed(size, room);
                    let b = s3d_core::split::pieces_needed(glam::Vec3::new(size.y, size.x, size.z), room);
                    let g = if b[0] * b[1] * b[2] < a[0] * a[1] * a[2] { b } else { a };
                    ui.label(trf!("{}: {} × {} × {} mm, {} pieces ({} × {} × {})", name, format!("{:.0}", size.x), format!("{:.0}", size.y), format!("{:.0}", size.z), g[0] * g[1] * g[2], g[0], g[1], g[2]));
                }
            }
            ui.add_space(4.0);
            if ui.add_enabled(!over.is_empty(), egui::Button::new(RichText::new(tr("Split")).strong())).clicked() {
                app.split_to_fit_selected(ctx);
                app.split_dialog = false;
            }
        });
        if !open {
            app.split_dialog = false;
        }
    }

    if app.show_about {
        let mut open = true;
        egui::Window::new(tr("About QuickEdit3D")).id(egui::Id::new("about_window")).open(&mut open).resizable(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add(crate::icons::logo(56.0));
                ui.vertical(|ui| {
                    ui.label(RichText::new("QuickEdit3D").heading().strong());
                    ui.label(trf!("Version {}", env!("CARGO_PKG_VERSION")));
                });
            });
            ui.label(tr("A fast, open 3D Builder-style mesh editor written in Rust."));
            ui.label(tr("Booleans: boolmesh · UI: egui + wgpu"));
            ui.separator();
            ui.label(tr("This is a fork of Simply3D by p3tr0s, based on its version 0.4.3, with translations and fixes. Free software under the GPL v3 or later."));
            ui.horizontal(|ui| {
                for (text, url) in [(tr("Original project"), "https://github.com/p3tr0s/Simply3D"), (tr("This fork"), "https://github.com/jpribil/QuickEdit3D")] {
                    if ui.link(text).on_hover_text(url).clicked() {
                        let _ = crate::updates::open_url(url);
                    }
                }
            });
            if !app.viewport_ok {
                ui.colored_label(Color32::RED, tr("GPU renderer unavailable"));
            }
        });
        app.show_about = open;
    }
}

/// The settings of a generated shape (add dialog and the side panel). Returns whether
/// anything changed.
pub fn primitive_fields(ui: &mut egui::Ui, p: &mut Primitive, id: &str) -> bool {
    let before = *p;
    ui.push_id(id, |ui| {
    egui::Grid::new(id).num_columns(2).show(ui, |ui| {
        let mm = |ui: &mut egui::Ui, label: &str, v: &mut f32| {
            ui.label(label);
            ui.add(num(v, Kind::Length).speed(0.2).range(0.01..=10000.0).suffix(" mm")).on_hover_text(tr(NUM_TIP));
            ui.end_row();
        };
        let segs = |ui: &mut egui::Ui, label: &str, v: &mut u32| {
            ui.label(label);
            ui.add(egui::DragValue::new(v).range(3..=512));
            ui.end_row();
        };
        match p {
            Primitive::Box { size, edge } => {
                mm(ui, tr("Width (X)"), &mut size.x);
                mm(ui, tr("Depth (Y)"), &mut size.y);
                mm(ui, tr("Height (Z)"), &mut size.z);
                edge_controls(ui, edge);
            }
            Primitive::Wedge { size } => {
                mm(ui, tr("Width (X)"), &mut size.x);
                mm(ui, tr("Depth (Y)"), &mut size.y);
                mm(ui, tr("Height (Z)"), &mut size.z);
            }
            Primitive::Cylinder { radius, height, segments, edge } => {
                mm(ui, tr("Radius"), radius);
                mm(ui, tr("Height"), height);
                segs(ui, tr("Segments"), segments);
                edge_controls(ui, edge);
            }
            Primitive::Cone { bottom_radius, top_radius, height, segments } => {
                mm(ui, tr("Bottom radius"), bottom_radius);
                ui.label(tr("Top radius"));
                ui.add(num(top_radius, Kind::Length).speed(0.2).range(0.0..=10000.0).suffix(" mm"));
                ui.end_row();
                mm(ui, tr("Height"), height);
                segs(ui, tr("Segments"), segments);
            }
            Primitive::Sphere { radius, segments, rings } => {
                mm(ui, tr("Radius"), radius);
                segs(ui, tr("Segments"), segments);
                segs(ui, tr("Rings"), rings);
            }
            Primitive::Torus { major_radius, minor_radius, major_segments, minor_segments } => {
                mm(ui, tr("Ring radius"), major_radius);
                mm(ui, tr("Tube radius"), minor_radius);
                segs(ui, tr("Ring segments"), major_segments);
                segs(ui, tr("Tube segments"), minor_segments);
            }
            Primitive::Tube { outer_radius, inner_radius, height, segments } => {
                mm(ui, tr("Outer radius"), outer_radius);
                mm(ui, tr("Inner radius"), inner_radius);
                mm(ui, tr("Height"), height);
                segs(ui, tr("Segments"), segments);
            }
            Primitive::Pyramid { base, height } => {
                mm(ui, tr("Base"), base);
                mm(ui, tr("Height"), height);
            }
            Primitive::Fastener(f) => {
                use s3d_core::threads::{standards, FastenerKind, Head, NutShape, ThreadProfile, SIZES};
                ui.label(tr("Type"));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut f.kind, FastenerKind::Bolt, tr("Bolt"));
                    ui.selectable_value(&mut f.kind, FastenerKind::Nut, tr("Nut"));
                    ui.selectable_value(&mut f.kind, FastenerKind::Rod, tr("Rod"));
                    ui.selectable_value(&mut f.kind, FastenerKind::ThreadedHole, tr("Hole")).on_hover_text(
                        tr("A threaded hole: added as a hole object that cuts the thread into whatever it overlaps"),
                    );
                });
                ui.end_row();
                ui.label(tr("Size"));
                let current = f.standard_index();
                egui::ComboBox::from_id_salt("thread_size")
                    .selected_text(if current.is_some() { f.thread_name() } else { tr("Custom").to_string() })
                    .height(420.0)
                    .show_ui(ui, |ui| {
                        ui.label(RichText::new(tr("Metric coarse")).weak().small());
                        for (i, s) in standards().enumerate() {
                            if i == SIZES.len() {
                                ui.label(RichText::new(tr("Inch (UNC)")).weak().small());
                            }
                            let pitch = format!("{:.3}", s.pitch);
                            let text = trf!("{}  (pitch {} mm)", s.name, pitch.trim_end_matches('0').trim_end_matches('.'));
                            if ui.selectable_label(current == Some(i), text).clicked() {
                                f.apply_standard(i);
                            }
                        }
                    });
                ui.end_row();

                // the thread itself
                ui.label(tr("Diameter"));
                ui.horizontal(|ui| {
                    ui.add(num(&mut f.thread.diameter, Kind::Length).speed(0.1).range(0.5..=1000.0).suffix(" mm")).on_hover_text(tr(NUM_TIP));
                    ui.label(tr("Pitch"));
                    ui.add(num(&mut f.thread.pitch, Kind::Length).speed(0.01).range(0.1..=50.0).suffix(" mm"))
                        .on_hover_text(tr("Distance between neighbouring crests. For inch threads type 25.4/TPI, e.g. 25.4/20"));
                    hint(ui, format!("{:.1} TPI", 25.4 / f.thread.pitch.max(0.01)));
                });
                ui.end_row();
                ui.label(tr("Profile"));
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("thread_profile")
                        .selected_text(ThreadProfile::ALL.iter().find(|p| p.0 == f.thread.profile).map(|p| tr(p.1)).unwrap_or(""))
                        .show_ui(ui, |ui| {
                            for (p, name) in ThreadProfile::ALL {
                                ui.selectable_value(&mut f.thread.profile, p, tr(name));
                            }
                        });
                });
                ui.end_row();
                ui.label(tr("Thread depth"));
                ui.horizontal(|ui| {
                    let auto = f.thread.depth <= 0.0;
                    let mut custom = !auto;
                    if ui.checkbox(&mut custom, tr("Custom")).on_hover_text(tr("Off: the standard depth for the profile")).changed() {
                        f.thread.depth = if custom { f.thread.profile.depth(f.thread.pitch) } else { 0.0 };
                    }
                    if custom {
                        ui.add(num(&mut f.thread.depth, Kind::Length).speed(0.01).range(0.05..=50.0).suffix(" mm"));
                    } else {
                        hint(ui, format!("{:.2} mm", f.thread.depth()));
                    }
                    hint(ui, trf!("minor Ø {} mm", format!("{:.2}", f.thread.minor())));
                });
                ui.end_row();
                ui.label(tr("Starts"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut f.thread.starts).range(1..=12)).on_hover_text(
                        tr("Threads wound side by side. More starts turn faster: jar lids and quick-release screws use 2–4"),
                    );
                    hint(ui, trf!("lead {} mm per turn", format!("{:.2}", f.thread.lead())));
                    ui.separator();
                    ui.selectable_value(&mut f.thread.left_hand, false, tr("Right hand"));
                    ui.selectable_value(&mut f.thread.left_hand, true, tr("Left hand"));
                });
                ui.end_row();

                if f.kind != FastenerKind::Nut {
                    ui.label(if f.kind == FastenerKind::ThreadedHole { tr("Depth of hole") } else { tr("Thread length") });
                    ui.add(num(&mut f.length, Kind::Length).speed(0.5).range(1.0..=1000.0).suffix(" mm")).on_hover_text(tr(NUM_TIP));
                    ui.end_row();
                }
                if matches!(f.kind, FastenerKind::Bolt | FastenerKind::Rod) {
                    ui.label(tr("Bore"));
                    ui.add(num(&mut f.bore, Kind::Length).speed(0.1).range(0.0..=1000.0).suffix(" mm")).on_hover_text(
                        tr("A hole along the middle (0 = solid): threaded tubes and jar necks, or hollow bolts for cables"),
                    );
                    ui.end_row();
                }
                if f.kind == FastenerKind::Bolt {
                    ui.label(tr("Plain shank"));
                    ui.add(num(&mut f.shank, Kind::Length).speed(0.5).range(0.0..=1000.0).suffix(" mm"))
                        .on_hover_text(tr("Unthreaded part between the head and the thread"));
                    ui.end_row();
                    ui.label(tr("Head"));
                    ui.horizontal_wrapped(|ui| {
                        for (h, name) in Head::ALL {
                            if ui.selectable_value(&mut f.head, h, if h == Head::None { tr("head|None") } else { tr(name) }).changed() {
                                f.reset_head();
                            }
                        }
                    });
                    ui.end_row();
                    if f.head != Head::None {
                        ui.label(if f.head == Head::Hex { tr("Head across flats") } else { tr("Head diameter") });
                        ui.horizontal(|ui| {
                            ui.add(num(&mut f.head_size, Kind::Length).speed(0.1).range(0.5..=1000.0).suffix(" mm"));
                            ui.label(tr("Height"));
                            ui.add(num(&mut f.head_height, Kind::Length).speed(0.1).range(0.4..=1000.0).suffix(" mm"));
                            if f.head.has_key() {
                                ui.label(tr("Key"));
                                ui.add(num(&mut f.key, Kind::Length).speed(0.05).range(0.0..=100.0).suffix(" mm"))
                                    .on_hover_text(tr("Hex key socket, across flats (0 = none)"));
                            }
                        });
                        ui.end_row();
                    }
                }
                if f.kind == FastenerKind::Nut {
                    ui.label(tr("Shape"));
                    ui.horizontal(|ui| {
                        for (s, name) in NutShape::ALL {
                            if ui.selectable_value(&mut f.nut_shape, s, tr(name)).changed() {
                                f.reset_nut();
                            }
                        }
                    });
                    ui.end_row();
                    ui.label(if matches!(f.nut_shape, NutShape::Hex | NutShape::Square) { tr("Across flats") } else { tr("Diameter") });
                    ui.horizontal(|ui| {
                        ui.add(num(&mut f.nut_size, Kind::Length).speed(0.1).range(1.0..=1000.0).suffix(" mm"));
                        ui.label(tr("Height"));
                        ui.add(num(&mut f.nut_height, Kind::Length).speed(0.1).range(0.5..=1000.0).suffix(" mm"));
                    });
                    ui.end_row();
                    ui.label(tr("Closed top"));
                    ui.add(num(&mut f.cap, Kind::Length).speed(0.1).range(0.0..=100.0).suffix(" mm"))
                        .on_hover_text(tr("Thickness of a closed end, for caps and jar lids (0 = open nut). It prints on the closed face"));
                    ui.end_row();
                }
                if matches!(f.kind, FastenerKind::Nut | FastenerKind::ThreadedHole) {
                    ui.label(tr("Clearance"));
                    ui.add(num(&mut f.clearance, Kind::Length).speed(0.01).range(0.0..=2.0).suffix(" mm"))
                        .on_hover_text(tr("Extra room on the internal thread so printed parts fit (0.15–0.3 mm is typical)"));
                    ui.end_row();
                }
                if matches!(f.kind, FastenerKind::Bolt | FastenerKind::Rod) {
                    ui.label("");
                    ui.checkbox(&mut f.chamfer, tr("Chamfer the end")).on_hover_text(tr("A 45° lead-in so it starts easily in the nut"));
                    ui.end_row();
                }
                ui.label("");
                ui.horizontal(|ui| {
                    if ui.small_button(tr("Reset head / nut sizes")).on_hover_text(tr("Sizes to suit the thread")).clicked() {
                        f.reset_head();
                        f.reset_nut();
                    }
                    hint(ui, tr("Print a test pair and tune the clearance for your printer."));
                });
                ui.end_row();
            }
            Primitive::Gear(g) => {
                ui.label(tr("Teeth"));
                ui.add(egui::DragValue::new(&mut g.teeth).range(6..=300));
                ui.end_row();
                ui.label(tr("Module"));
                ui.add(num(&mut g.module, Kind::Length).speed(0.05).range(0.2..=20.0).suffix(" mm"))
                    .on_hover_text(tr("Tooth size. Gears that mesh need the same module. Pitch diameter = module × teeth"));
                ui.end_row();
                mm(ui, tr("Thickness"), &mut g.thickness);
                mm(ui, tr("Bore (hole)"), &mut g.bore);
                ui.label(tr("Pressure angle"));
                ui.add(num(&mut g.pressure_deg, Kind::Angle).range(14.5..=30.0).suffix("°"));
                ui.end_row();
                ui.label(tr("Backlash"));
                ui.add(num(&mut g.backlash, Kind::Length).speed(0.01).range(0.0..=1.0).suffix(" mm"))
                    .on_hover_text(tr("Play between meshing teeth so printed gears turn freely"));
                ui.end_row();
                ui.label("");
                hint(ui, trf!("Pitch Ø {} mm. Two gears mesh when their centres are (Ø1 + Ø2) / 2 apart",
                    format!("{:.2}", g.module * g.teeth as f32)
                ));
                ui.end_row();
            }
            Primitive::Spring(s) => {
                mm(ui, tr("Outside diameter"), &mut s.diameter);
                mm(ui, tr("Wire thickness"), &mut s.wire);
                mm(ui, tr("Free length"), &mut s.length);
                ui.label(tr("Coils"));
                ui.add(egui::DragValue::new(&mut s.coils).speed(0.1).range(1.0..=100.0));
                ui.end_row();
                ui.label(tr("Ends"));
                ui.checkbox(&mut s.flat_ends, tr("Closed and flat (stands up)"));
                ui.end_row();
            }
            Primitive::Hinge(h) => {
                mm(ui, tr("Length (along the pin)"), &mut h.length);
                mm(ui, tr("Leaf width"), &mut h.leaf);
                mm(ui, tr("Thickness"), &mut h.thickness);
                ui.label(tr("Knuckles"));
                ui.add(egui::DragValue::new(&mut h.knuckles).range(3..=15))
                    .on_hover_text(tr("Odd number, so the pin is held at both ends"));
                ui.end_row();
                mm(ui, tr("Pin diameter"), &mut h.pin);
                ui.label(tr("Clearance"));
                ui.add(num(&mut h.clearance, Kind::Length).speed(0.01).range(0.1..=1.0).suffix(" mm"))
                    .on_hover_text(tr("Gap between the moving parts: 0.3–0.4 mm prints in place on most printers"));
                ui.end_row();
            }
            Primitive::SnapClip(c) => {
                mm(ui, tr("Beam length"), &mut c.length);
                mm(ui, tr("Width"), &mut c.width);
                mm(ui, tr("Beam thickness"), &mut c.thickness);
                mm(ui, tr("Hook"), &mut c.hook);
                ui.label(tr("Base"));
                ui.add(num(&mut c.base, Kind::Length).speed(0.1).range(0.0..=100.0).suffix(" mm"))
                    .on_hover_text(tr("Block under the beam; 0 to attach the clip to your own part (Merge)"));
                ui.end_row();
                ui.label("");
                hint(ui, tr("Tip: duplicate it, make the copy a Hole and scale it up a little to cut the matching slot."));
                ui.end_row();
            }
            Primitive::Enclosure(e) => {
                use s3d_core::organizers::LidKind;
                mm(ui, tr("Width (X)"), &mut e.size.x);
                mm(ui, tr("Depth (Y)"), &mut e.size.y);
                mm(ui, tr("Height (Z)"), &mut e.size.z);
                mm(ui, tr("Wall"), &mut e.wall);
                mm(ui, tr("Floor"), &mut e.floor);
                mm(ui, tr("Corner radius"), &mut e.radius);
                ui.label(tr("Lid"));
                ui.horizontal(|ui| {
                    for (k, n, tip) in [
                        (LidKind::Snap, tr("lid|Snap"), tr("A lid with a lip that clicks into a groove inside the walls")),
                        (LidKind::Slide, tr("Slide"), tr("A plate that slides in along grooves from the +X end")),
                        (LidKind::Hinged, tr("Hinged"), tr("Pin hinge along the back; the pin is included (or use 1.75 mm filament)")),
                        (LidKind::None, tr("lid|None"), tr("Just the box")),
                    ] {
                        ui.selectable_value(&mut e.lid, k, n).on_hover_text(tip);
                    }
                });
                ui.end_row();
                if e.lid != LidKind::None {
                    mm(ui, tr("Lid thickness"), &mut e.lid_thickness);
                    ui.label(tr("Clearance"));
                    ui.add(num(&mut e.clearance, Kind::Length).speed(0.01).range(0.05..=1.0).suffix(" mm"))
                        .on_hover_text(tr("Gap between lid and box: 0.2 mm is snug on most printers"));
                    ui.end_row();
                }
                ui.label(tr("Dividers"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut e.dividers_x).range(0..=20).prefix(format!("{} ", tr("across X:"))));
                    ui.add(egui::DragValue::new(&mut e.dividers_y).range(0..=20).prefix(format!("{} ", tr("across Y:"))));
                });
                ui.end_row();
                ui.label("");
                hint(ui, tr("The lid is laid out next to the box, ready to print. Edit → Separate splits them."));
                ui.end_row();
            }
            Primitive::GridBin(b) => {
                ui.label(tr("Size (grid squares)"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut b.units_x).range(1..=8).suffix(" ×"));
                    ui.add(egui::DragValue::new(&mut b.units_y).range(1..=8));
                });
                ui.end_row();
                ui.label(tr("Height (7 mm units)"));
                ui.add(egui::DragValue::new(&mut b.height_units).range(2..=20))
                    .on_hover_text(trf!("{} mm, plus the stacking lip", b.height_units * 7));
                ui.end_row();
                ui.label(tr("Compartments"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut b.compartments_x).range(1..=12).suffix(" ×"));
                    ui.add(egui::DragValue::new(&mut b.compartments_y).range(1..=12));
                });
                ui.end_row();
                mm(ui, tr("Wall"), &mut b.wall);
                ui.label(tr("Options"));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut b.lip, tr("Stacking lip"));
                    ui.checkbox(&mut b.magnets, tr("Magnet pockets (6×2 mm)"));
                });
                ui.end_row();
                ui.label("");
                hint(ui, trf!("{} × {} mm, fits the standard 42 mm Gridfinity grid",
                    format!("{:.1}", b.units_x as f32 * 42.0 - 0.5),
                    format!("{:.1}", b.units_y as f32 * 42.0 - 0.5)
                ));
                ui.end_row();
            }
            Primitive::Brick(b) => {
                use s3d_core::bricks::BrickSystem;
                ui.label(tr("System"));
                ui.horizontal(|ui| {
                    let before = b.system;
                    ui.selectable_value(&mut b.system, BrickSystem::Lego, tr("LEGO® size (8 mm)"));
                    ui.selectable_value(&mut b.system, BrickSystem::Duplo, tr("DUPLO® size (16 mm)"));
                    if b.system != before {
                        b.height = b.system.dims().brick_units;
                        b.hollow_studs = b.system == BrickSystem::Duplo;
                    }
                });
                ui.end_row();
                ui.label(tr("Studs"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut b.studs_x).range(1..=48).suffix(" ×"));
                    ui.add(egui::DragValue::new(&mut b.studs_y).range(1..=48));
                });
                ui.end_row();
                let d = b.system.dims();
                ui.label(tr("Height"));
                ui.horizontal(|ui| {
                    let unit = if b.system == BrickSystem::Lego { tr("plate") } else { tr("half brick") };
                    ui.add(egui::DragValue::new(&mut b.height).range(1..=36).suffix(format!(" × {unit}")));
                    hint(ui, format!("{:.1} mm", b.height as f32 * d.unit));
                    if ui.small_button(tr("Plate")).on_hover_text(tr("One plate (LEGO) / half brick (DUPLO)")).clicked() {
                        b.height = 1;
                    }
                    if ui.small_button(tr("Brick")).clicked() {
                        b.height = d.brick_units;
                    }
                });
                ui.end_row();
                ui.label(tr("brick|Top"));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut b.studs, true, tr("Studs"));
                    ui.selectable_value(&mut b.studs, false, tr("Smooth (tile)"));
                    if b.studs {
                        ui.checkbox(&mut b.hollow_studs, tr("Hollow studs"));
                    }
                });
                ui.end_row();
                ui.label(tr("Fit: studs"));
                ui.add(num(&mut b.stud_fit, Kind::Length).speed(0.01).range(-0.5..=0.5).suffix(" mm")).on_hover_text(
                    tr("Added to the stud diameter. If your printed studs are too tight in real bricks, go negative (−0.05 to −0.15)"),
                );
                ui.end_row();
                ui.label(tr("Fit: underneath"));
                ui.add(num(&mut b.tube_fit, Kind::Length).speed(0.01).range(-0.5..=0.5).suffix(" mm")).on_hover_text(
                    tr("Added to the tubes, pins and ribs that grip the studs below: + grips harder, − looser"),
                );
                ui.end_row();
                ui.label("");
                hint(ui, trf!("{} × {} mm. Print a 2×2 test first and tune the fit; 3 walls, 0.16 mm layers help. LEGO® and DUPLO® are trademarks of the LEGO Group.",
                    format!("{:.1}", b.studs_x as f32 * d.pitch - 2.0 * d.gap),
                    format!("{:.1}", b.studs_y as f32 * d.pitch - 2.0 * d.gap)
                ));
                ui.end_row();
            }
            Primitive::GridPlate(p) => {
                ui.label(tr("Size (grid squares)"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut p.units_x).range(1..=12).suffix(" ×"));
                    ui.add(egui::DragValue::new(&mut p.units_y).range(1..=12));
                });
                ui.end_row();
                ui.label("");
                hint(ui, trf!("{} × {} mm (check it fits your plate; big ones can be printed in parts with Cut)",
                    format!("{:.1}", p.units_x as f32 * 42.0 + 0.5),
                    format!("{:.1}", p.units_y as f32 * 42.0 + 0.5)
                ));
                ui.end_row();
            }
        }
    });
    });
    *p != before
}

/// Common printers: name, plate X, plate Y, build height (mm).
/// Common printers: name, bed X, bed Y, build height (mm).
pub const PRINTERS: [(&str, f32, f32, f32); 17] = [
    ("Bambu Lab X1 / P1", 256.0, 256.0, 256.0),
    ("Bambu Lab A1", 256.0, 256.0, 256.0),
    ("Bambu Lab A1 mini", 180.0, 180.0, 180.0),
    ("Bambu Lab H2D", 325.0, 320.0, 325.0),
    ("Elegoo Centauri Carbon", 256.0, 256.0, 256.0),
    ("Elegoo Neptune 4 / 4 Pro", 225.0, 225.0, 265.0),
    ("Elegoo Neptune 4 Max", 420.0, 420.0, 480.0),
    ("Prusa MK4 / MK4S", 250.0, 210.0, 220.0),
    ("Prusa CORE One", 250.0, 220.0, 270.0),
    ("Prusa MINI", 180.0, 180.0, 180.0),
    ("Prusa XL", 360.0, 360.0, 360.0),
    ("Creality K1 / K1C", 220.0, 220.0, 250.0),
    ("Creality K1 Max", 300.0, 300.0, 300.0),
    ("Creality Ender 3 V3 SE", 220.0, 220.0, 250.0),
    ("Creality Ender 3", 220.0, 220.0, 250.0),
    ("Anycubic Kobra 3", 250.0, 250.0, 260.0),
    ("Voron 2.4 (350)", 350.0, 350.0, 340.0),
];

/// Pick a printer: sets the plate size and build height.
pub fn printer_combo(app: &mut App, ui: &mut egui::Ui, id: &str) {
    let s = &mut app.settings;
    let current = printer_name(s)
        .map(str::to_string)
        .unwrap_or_else(|| trf!("Custom {} × {} × {} mm", format!("{:.0}", s.plate.x), format!("{:.0}", s.plate.y), format!("{:.0}", s.plate_height)));
    egui::ComboBox::from_id_salt(id).selected_text(current).width(240.0).show_ui(ui, |ui| {
        for (n, x, y, z) in PRINTERS {
            let on = printer_name(s) == Some(n);
            if ui.selectable_label(on, format!("{n}   {x:.0} × {y:.0} × {z:.0}")).clicked() {
                s.plate = glam::Vec2::new(x, y);
                s.plate_height = z;
                s.printer = n.to_string();
            }
        }
    });
}

/// The printer whose build volume the plate has: the one picked, or the first that fits.
pub fn printer_name(s: &crate::app::Settings) -> Option<&'static str> {
    let same = |p: &&(&str, f32, f32, f32)| (p.1 - s.plate.x).abs() < 0.5 && (p.2 - s.plate.y).abs() < 0.5 && (p.3 - s.plate_height).abs() < 0.5;
    PRINTERS.iter().filter(same).find(|p| p.0 == s.printer).or_else(|| PRINTERS.iter().find(same)).map(|p| p.0)
}

/// A greyed note that wraps instead of widening its column.
fn hint(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    ui.add(egui::Label::new(RichText::new(text.into()).weak()).wrap())
}

/// Settings ▸ Language: pick one, and make or find the files that translate it.
fn language_settings(app: &mut App, ui: &mut egui::Ui) {
    use crate::i18n::{self, tr};
    // the folders are read when the list opens, so new files show up without a restart
    let langs = ui.ctx().memory_mut(|m| m.data.get_temp::<std::sync::Arc<Vec<i18n::Language>>>(egui::Id::new("langs")));
    let langs = langs.unwrap_or_else(|| {
        let l = std::sync::Arc::new(i18n::available());
        ui.ctx().memory_mut(|m| m.data.insert_temp(egui::Id::new("langs"), l.clone()));
        l
    });
    let current = i18n::current();
    let name_of = |code: &str| langs.iter().find(|l| l.code.eq_ignore_ascii_case(code)).map(|l| l.name.clone()).unwrap_or_else(|| code.to_string());
    let shown = if app.settings.language.is_empty() { trf!("System ({})", name_of(&current)) } else { name_of(&app.settings.language) };
    let mut pick: Option<String> = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Language")).strong());
        let r = egui::ComboBox::from_id_salt("language").selected_text(shown).show_ui(ui, |ui| {
            if ui.selectable_label(app.settings.language.is_empty(), tr("System language")).clicked() {
                pick = Some(String::new());
            }
            for l in langs.iter() {
                let (done, all) = i18n::coverage(&l.code);
                let mut text = l.name.clone();
                if done < all {
                    text += &format!("  ({}%)", done * 100 / all.max(1));
                }
                let r = ui.selectable_label(app.settings.language.eq_ignore_ascii_case(&l.code), text);
                let r = if l.files.is_empty() {
                    r
                } else {
                    let files: Vec<String> = l.files.iter().map(|p| p.display().to_string()).collect();
                    r.on_hover_text(trf!("Texts from: {}", files.join("\n")))
                };
                if r.clicked() {
                    pick = Some(l.code.clone());
                }
            }
        });
        if r.response.clicked() {
            // read the folders again next time the list is drawn
            ui.ctx().memory_mut(|m| m.data.remove::<std::sync::Arc<Vec<i18n::Language>>>(egui::Id::new("langs")));
        }
    });
    if let Some(code) = pick {
        app.settings.language = code;
        i18n::set_language(&app.settings.language);
    }
    ui.horizontal(|ui| {
        if ui
            .button(tr("Create a file to translate"))
            .on_hover_text(tr("Writes every text of the program with its translation in the current language to a file you can edit in any text editor. Change \"code\" and \"name\" to start a new language."))
            .clicked()
        {
            match i18n::write_template(&current) {
                Ok(p) => {
                    app.info(trf!("Written {}", p.display()));
                    if let Some(d) = p.parent() {
                        let _ = crate::slicers::shell_open(d.as_os_str());
                    }
                }
                Err(e) => app.error(trf!("Couldn't write the file: {}", e)),
            }
        }
        if ui.button(tr("Open the language folder")).clicked() {
            if let Some(d) = i18n::user_folder() {
                let _ = std::fs::create_dir_all(&d);
                let _ = crate::slicers::shell_open(d.as_os_str());
            }
        }
        if ui.button(tr("Reload")).on_hover_text(tr("Read the language files again after editing them")).clicked() {
            i18n::set_language(&app.settings.language);
            ui.ctx().memory_mut(|m| m.data.remove::<std::sync::Arc<Vec<i18n::Language>>>(egui::Id::new("langs")));
        }
    });
    ui.weak(tr("Language files are plain JSON: each English text and its translation. Files in the language folder override the built-in texts."));
}
