//! A cached assembly diagram for orientation while the camera is close to a joint.
use super::*;
use std::sync::Arc;

#[derive(Clone, PartialEq)]
struct Key {
    revision: u64,
    members: [u64; 2],
    rect: Rect,
    dark: bool,
}

#[derive(Clone)]
struct Plan {
    key: Key,
    mesh: Arc<egui::Mesh>,
    marker: Option<Pos2>,
}

/// The Location inset and joint focus share the workshop's viewing direction.
pub(super) fn orient(camera: &mut Camera) {
    camera.yaw = 58_f64.to_radians();
    camera.pitch = 26_f64.to_radians();
}

fn plan(model: &Model, key: Key) -> Plan {
    let mut camera = Camera::default();
    orient(&mut camera);
    let right = camera.right();
    let up = camera.up();
    let toward_eye = camera.eye() - camera.target;
    let project = |p: DVec3| egui::pos2(p.dot(right) as f32, -p.dot(up) as f32);
    let mut boards = Vec::new();
    let mut bounds = Rect::NOTHING;
    for (&id, part) in &model.objects {
        if model.is_hidden(id)
            || part
                .entities
                .iter()
                .any(|child| model.objects.contains_key(child))
        {
            continue;
        }
        if let Some((lo, hi)) = model.selection_bounds(&BTreeSet::from([id])) {
            let corners: [Pos2; 8] = std::array::from_fn(|n| {
                project(DVec3::new(
                    if n & 1 == 0 { lo.x } else { hi.x },
                    if n & 2 == 0 { lo.y } else { hi.y },
                    if n & 4 == 0 { lo.z } else { hi.z },
                ))
            });
            for p in corners {
                bounds.extend_with(p);
            }
            boards.push(((lo + hi).dot(toward_eye), id, corners));
        }
    }
    let scale = (key.rect.width() / bounds.width().max(0.001))
        .min(key.rect.height() / bounds.height().max(0.001));
    let screen = |p: Pos2| key.rect.center() + (p - bounds.center()) * scale;
    let mut mesh = egui::Mesh::default();
    boards.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, id, corners) in boards {
        let color = if key.members.contains(&id) {
            Color32::from_rgb(188, 119, 68)
        } else if key.dark {
            Color32::from_rgb(130, 118, 99)
        } else {
            Color32::from_rgb(220, 210, 190)
        };
        for (face, shade) in [
            ([1, 3, 7, 5], 0.76),
            ([2, 3, 7, 6], 0.87),
            ([4, 5, 7, 6], 1.),
        ] {
            let start = mesh.vertices.len() as u32;
            for i in face {
                mesh.colored_vertex(screen(corners[i]), color.linear_multiply(shade));
            }
            mesh.add_triangle(start, start + 1, start + 2);
            mesh.add_triangle(start, start + 2, start + 3);
        }
    }
    let marker = model.prepare_joinery(key.members).ok().map(|stock| {
        let overlap = stock.overlap();
        screen(project(
            overlap
                .frame
                .world((overlap.bounds.0 + overlap.bounds.1) * 0.5),
        ))
    });
    Plan {
        key,
        mesh: Arc::new(mesh),
        marker,
    }
}

impl BenchUpApp {
    pub(super) fn joinery_location(&mut self, ui: &mut egui::Ui, members: [u64; 2]) {
        ui.label(
            RichText::new(tr!("joinery.location").to_uppercase())
                .size(11.)
                .strong()
                .color(palette::muted(ui)),
        );
        let (rect, response) = ui.allocate_exact_size(egui::vec2(206., 128.), Sense::click());
        if response
            .on_hover_text(tr!("app.fit_model_to_view"))
            .clicked()
        {
            self.select_joinery_boards(ui.ctx());
        }
        let key = Key {
            revision: self.document_revision(ui.ctx()),
            members,
            rect: rect.shrink(9.),
            dark: ui.visuals().dark_mode,
        };
        let id = ui.make_persistent_id("joinery_location_mesh");
        let cached = ui
            .data(|data| data.get_temp::<Plan>(id))
            .filter(|p| p.key == key)
            .unwrap_or_else(|| {
                let plan = plan(&self.doc.model, key);
                ui.data_mut(|data| data.insert_temp(id, plan.clone()));
                plan
            });
        ui.painter().add(egui::Shape::Mesh(cached.mesh));
        if let Some(point) = cached.marker {
            ui.painter()
                .circle_stroke(point, 5., Stroke::new(2., ACCENT));
            ui.painter().circle_filled(point, 2., ACCENT);
        }
    }
}
