//! Copy / cut / paste of objects, also between projects and between running instances.
//!
//! A copy is kept in memory and written (in the background) to `clipboard.3mf` in the
//! settings folder, as a QuickEdit3D project, so meshes, paint, colours, names, placements,
//! generator settings, holes and groups all come back. Next to it `clipboard.id` names
//! the copy that's in the file: a paste uses the memory when the file still holds this
//! instance's last copy (or is still being written), and reads the file otherwise.
//!
//! The system clipboard gets a line of text too: Ctrl+V only reaches the program as a
//! paste of text, so without it the keyboard paste would do nothing.

use crate::app::{App, JobOutput};
use crate::i18n::{n_, tr};
use glam::{Mat4, Vec3};
use s3d_core::io::{self, IoObject};
use s3d_core::primitives::Primitive;
use s3d_core::scene::{GroupId, ObjectId, Scene, Transform};
use s3d_core::Aabb;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

/// This instance's last copy.
struct Memory {
    id: String,
    objects: Vec<IoObject>,
}

static MEMORY: Mutex<Option<Memory>> = Mutex::new(None);
/// Copies made by this instance (the newest wins the file).
static SEQ: AtomicU64 = AtomicU64::new(0);
/// Copies still being written to the file.
static PENDING: AtomicUsize = AtomicUsize::new(0);
/// One writer at a time.
static WRITING: Mutex<()> = Mutex::new(());

fn dir() -> Option<PathBuf> {
    eframe::storage_dir("QuickEdit3D")
}
fn model_path(d: &std::path::Path) -> PathBuf {
    d.join("clipboard.3mf")
}
fn id_path(d: &std::path::Path) -> PathBuf {
    d.join("clipboard.id")
}

/// The copies of `ids` (in scene order), as they'd be saved in a project. A group
/// goes along only when all its members are copied.
pub fn objects_of(scene: &Scene, ids: &[ObjectId]) -> Vec<IoObject> {
    let picked: Vec<&s3d_core::Object> = scene.objects.iter().filter(|o| ids.contains(&o.id)).collect();
    // group names must be unique in the file (a group is one named object there)
    let mut names: HashMap<GroupId, String> = HashMap::new();
    for g in &scene.groups {
        let whole = scene.objects.iter().filter(|o| o.group == Some(g.id)).all(|o| ids.contains(&o.id));
        if !whole {
            continue;
        }
        let mut n = g.name.clone();
        let mut k = 2;
        while names.values().any(|v| *v == n) {
            n = format!("{} ({k})", g.name);
            k += 1;
        }
        names.insert(g.id, n);
    }
    picked
        .into_iter()
        .map(|o| IoObject {
            name: o.name.clone(),
            mesh: (*o.mesh.mesh).clone(),
            color: Some(o.color),
            transform: Some(o.matrix()),
            group: o.group.and_then(|g| names.get(&g).cloned()),
            hidden: false,
            locked: false,
            keep_position: true,
            hole: o.hole,
            params: o.parametric().and_then(|p| p.to_json()),
        })
        .collect()
}

/// Add copied objects to the scene where they were copied from. Returns the new ids.
pub fn add_to_scene(scene: &mut Scene, objects: Vec<IoObject>) -> Vec<ObjectId> {
    let mut ids = vec![];
    let mut groups: Vec<(String, Vec<ObjectId>)> = vec![];
    for o in objects {
        let name = scene.unique_name(&o.name);
        // a clean placement stays a transform; anything else becomes a world mesh
        let trs = o.transform.and_then(|xf| {
            let (sc, rot, t) = xf.to_scale_rotation_translation();
            let back = Mat4::from_scale_rotation_translation(sc, rot, t);
            let tol = 1e-4 * xf.abs().to_cols_array().iter().cloned().fold(1.0, f32::max);
            back.abs_diff_eq(xf, tol).then_some((xf, sc, rot))
        });
        let id = match trs {
            Some((xf, sc, rot)) => {
                let mut mesh = o.mesh;
                let c = mesh.bounds().center();
                mesh.translate(-c);
                let t = Transform { translation: xf.transform_point3(c), rotation: rot, scale: sc };
                scene.add_object(name, mesh, t, o.color)
            }
            None => {
                let mesh = o.world_mesh();
                scene.add_world_mesh(name, mesh, o.color)
            }
        };
        if let Some(ob) = scene.get_mut(id) {
            ob.hole = o.hole;
            if let Some(p) = o.params.as_deref().and_then(Primitive::from_json) {
                ob.set_params(p);
            }
        }
        if let Some(g) = o.group {
            match groups.iter_mut().find(|(n, _)| *n == g) {
                Some((_, v)) => v.push(id),
                None => groups.push((g, vec![id])),
            }
        }
        ids.push(id);
    }
    for (name, members) in groups {
        if members.len() >= 2 {
            let name = if scene.groups.iter().any(|g| g.name == name) { trf!("{} copy", name) } else { name };
            scene.group(&members, name);
        }
    }
    ids
}

fn moved(b: &Aabb, d: Vec3) -> Aabb {
    Aabb { min: b.min + d, max: b.max + d }
}

/// How far to move pasted objects (`boxes`, where they were copied) so they don't land
/// on what's already there (`existing`): not at all when their spot is free, else a
/// step of their width plus `gap` along X at a time, until it is.
pub fn paste_offset(boxes: &[Aabb], existing: &[Aabb], gap: f32) -> Vec3 {
    let all = boxes.iter().fold(Aabb::EMPTY, |a, b| a.union(b));
    if boxes.is_empty() || existing.is_empty() {
        return Vec3::ZERO;
    }
    let step = all.size().x.max(0.0) + gap.max(1.0);
    let free = |d: Vec3| !boxes.iter().any(|b| existing.iter().any(|e| io::overlaps(&moved(b, d), e)));
    for k in 0..100 {
        let d = Vec3::X * step * k as f32;
        if free(d) {
            return d;
        }
    }
    // beside everything
    let ex = existing.iter().fold(Aabb::EMPTY, |a, b| a.union(b));
    Vec3::X * (ex.max.x + gap.max(1.0) - all.min.x)
}

/// The copy to paste: this instance's own one, unless another instance (or another
/// copy) has put a newer one in the file since.
enum Source {
    Memory(Vec<IoObject>),
    File(PathBuf),
    Nothing,
}

fn source() -> Source {
    let mem = MEMORY.lock().unwrap_or_else(|e| e.into_inner());
    let file = dir().map(|d| (model_path(&d), std::fs::read_to_string(id_path(&d)).ok()));
    match (&*mem, file) {
        // our copy is still being written, or it's the one in the file
        (Some(m), Some((_, Some(id)))) if PENDING.load(Ordering::SeqCst) > 0 || id.trim() == m.id => Source::Memory(m.objects.clone()),
        (Some(_), Some((p, Some(_)))) if p.exists() => Source::File(p),
        (Some(m), _) => Source::Memory(m.objects.clone()),
        (None, Some((p, Some(_)))) if p.exists() => Source::File(p),
        _ => Source::Nothing,
    }
}

/// Something to paste here?
pub fn has_content() -> bool {
    MEMORY.lock().map(|m| m.is_some()).unwrap_or(false) || dir().is_some_and(|d| model_path(&d).exists() && id_path(&d).exists())
}

/// Keep the copy in memory and write it to the file in the background.
fn store(objects: Vec<IoObject>) {
    let seq = SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    let millis = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let id = format!("{}-{millis}-{seq}", std::process::id());
    let for_file = objects.clone();
    *MEMORY.lock().unwrap_or_else(|e| e.into_inner()) = Some(Memory { id: id.clone(), objects });
    let Some(d) = dir() else { return };
    PENDING.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        let _g = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        // a newer copy will be written anyway
        if SEQ.load(Ordering::SeqCst) == seq {
            let res = (|| -> s3d_core::Result<()> {
                std::fs::create_dir_all(&d)?;
                let bytes = io::threemf::write(&for_file)?;
                io::write_atomic(&model_path(&d), &bytes)?;
                io::write_atomic(&id_path(&d), id.as_bytes())
            })();
            if let Err(e) = res {
                log::warn!("clipboard file not written: {e}");
            }
        }
        PENDING.fetch_sub(1, Ordering::SeqCst);
    });
}

impl App {
    /// Copy the selection. Returns how many objects were copied.
    pub fn copy_selected(&mut self, ctx: &egui::Context) -> usize {
        let objects = objects_of(&self.scene, &self.selection);
        let n = objects.len();
        if n == 0 {
            return 0;
        }
        // Ctrl+V arrives only as a paste of text: leave some on the system clipboard
        let names: Vec<&str> = objects.iter().take(5).map(|o| o.name.as_str()).collect();
        ctx.copy_text(format!("QuickEdit3D: {}{}", names.join(", "), if n > 5 { ", …" } else { "" }));
        store(objects);
        n
    }

    pub fn copy_command(&mut self, ctx: &egui::Context) {
        match self.copy_selected(ctx) {
            0 => {}
            1 => self.info(tr("Copied 1 object")),
            n => self.info(trf!("Copied {} objects", n)),
        }
    }

    /// Copy the selection and delete it, as one undo step.
    pub fn cut_selected(&mut self, ctx: &egui::Context) {
        let n = self.copy_selected(ctx);
        if n == 0 {
            return;
        }
        self.checkpoint(n_("clipboard|Cut"));
        for id in std::mem::take(&mut self.selection) {
            self.scene.remove(id);
        }
        if n == 1 {
            self.info(tr("Cut 1 object"));
        } else {
            self.info(trf!("Cut {} objects", n));
        }
    }

    pub fn paste(&mut self, ctx: &egui::Context) {
        match source() {
            Source::Memory(objects) => self.finish_paste(objects),
            Source::File(path) => {
                self.spawn_job(ctx, tr("Pasting…"), move |_| {
                    match std::fs::read(&path).map_err(s3d_core::Error::from).and_then(|b| io::threemf::read(&b)) {
                        Ok(objects) => JobOutput::Pasted { objects },
                        Err(e) => JobOutput::Error(trf!("Couldn't paste: {}", e)),
                    }
                });
            }
            Source::Nothing => self.note(tr("Nothing to paste")),
        }
    }

    /// Put pasted objects into the scene (one undo step) and select them.
    pub fn finish_paste(&mut self, objects: Vec<IoObject>) {
        if objects.is_empty() {
            self.note(tr("Nothing to paste"));
            return;
        }
        self.checkpoint(n_("Paste"));
        let existing: Vec<Aabb> = self.scene.objects.iter().filter(|o| o.visible).map(|o| o.world_bounds()).collect();
        let ids = add_to_scene(&mut self.scene, objects);
        let boxes: Vec<Aabb> = ids.iter().filter_map(|id| self.scene.get(*id)).map(|o| o.world_bounds()).collect();
        let d = paste_offset(&boxes, &existing, self.settings.arrange_gap);
        if d != Vec3::ZERO {
            for id in &ids {
                if let Some(o) = self.scene.get_mut(*id) {
                    o.transform.translation += d;
                }
            }
        }
        self.report_cache = None;
        let n = ids.len();
        self.selection = ids;
        if n == 1 {
            self.info(tr("Pasted 1 object"));
        } else {
            self.info(trf!("Pasted {} objects", n));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use s3d_core::paint::pack;

    #[test]
    fn copy_roundtrip_through_the_file() {
        let mut scene = Scene::default();
        let prim = Primitive::default_for("Cube");
        let mut painted = prim.build();
        let c = painted.bounds().center();
        painted.translate(-c);
        painted.paint_mut()[0] = pack([255, 0, 0, 255]);
        let t = Transform {
            translation: Vec3::new(30.0, -10.0, 5.0),
            rotation: glam::Quat::from_rotation_z(0.5),
            scale: Vec3::new(1.0, 2.0, 1.0),
        };
        let a = scene.add_object("Painted cube", painted.clone(), t, Some([10, 20, 30, 255]));
        scene.get_mut(a).unwrap().set_params(prim);
        let h = scene.add_object("Hole", s3d_core::primitives::cuboid(Vec3::splat(4.0)), Transform::default(), None);
        scene.get_mut(h).unwrap().hole = true;
        let other = scene.add_object("Not copied", s3d_core::primitives::cuboid(Vec3::splat(4.0)), Transform::default(), None);
        scene.group(&[a, h], "Pair");
        let half = scene.add_object("Half a group", s3d_core::primitives::cuboid(Vec3::splat(2.0)), Transform::default(), None);
        scene.group(&[other, half], "Other");

        let objs = objects_of(&scene, &[a, h, half]);
        assert_eq!(objs.len(), 3);
        assert_eq!(objs[2].group, None, "a group goes along only when whole");
        let back = io::threemf::read(&io::threemf::write(&objs).unwrap()).unwrap();
        let mut dest = Scene::default();
        let ids = add_to_scene(&mut dest, back);
        assert_eq!(ids.len(), 3);
        let pa = dest.objects.iter().find(|o| o.name == "Painted cube").unwrap();
        assert_eq!(pa.color, [10, 20, 30, 255]);
        assert_eq!(pa.mesh.mesh.paint, painted.paint);
        assert_eq!(pa.parametric(), Some(prim));
        assert!((pa.transform.translation - t.translation).length() < 1e-3);
        assert!((pa.transform.scale - t.scale).length() < 1e-4);
        assert!(pa.world_bounds().min.abs_diff_eq(scene.get(a).unwrap().world_bounds().min, 1e-3));
        let ho = dest.objects.iter().find(|o| o.name == "Hole").unwrap();
        assert!(ho.hole);
        assert!(!pa.hole);
        assert_eq!(pa.group, ho.group);
        assert_eq!(dest.group_name(pa.group.unwrap()), Some("Pair"));
        assert!(dest.objects.iter().find(|o| o.name == "Half a group").unwrap().group.is_none());

        // pasted again into the same scene: new names, the group becomes a copy
        let again = add_to_scene(&mut dest, objects_of(&scene, &[a, h]));
        let o = dest.get(again[0]).unwrap();
        assert_ne!(o.name, "Painted cube");
        assert_eq!(dest.group_name(o.group.unwrap()), Some("Pair copy"));
    }

    #[test]
    fn paste_goes_where_it_was_unless_taken() {
        let b = |x0: f32, x1: f32| Aabb { min: Vec3::new(x0, 0.0, 0.0), max: Vec3::new(x1, 10.0, 10.0) };
        // empty plate, or the spot is free: same place
        assert_eq!(paste_offset(&[b(0.0, 10.0)], &[], 5.0), Vec3::ZERO);
        assert_eq!(paste_offset(&[b(0.0, 10.0)], &[b(50.0, 60.0)], 5.0), Vec3::ZERO);
        // taken: one step (width + gap) along X
        assert_eq!(paste_offset(&[b(0.0, 10.0)], &[b(0.0, 10.0)], 5.0), Vec3::X * 15.0);
        // pasting again: past the first paste too
        assert_eq!(paste_offset(&[b(0.0, 10.0)], &[b(0.0, 10.0), b(15.0, 25.0)], 5.0), Vec3::X * 30.0);
    }
}
