use super::*;

impl BenchUpApp {
    pub(in crate::app) fn stage_view_controls(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
    ) -> (Rect, Option<Rect>) {
        use crate::app::viewports::quick_views::{view_button, view_strip};
        let ctx = ui.ctx();
        if self.joinery_dialog.members.is_some() && !self.joinery_dialog.framing_checked {
            self.joinery_dialog.framing_checked = true;
            if self.tool == Tool::Orbit
                && let Some(pair) = self.joinery_edit_members()
                && let Ok(options) = self.doc.model.prepare_joinery(pair)
            {
                let overlap = options.overlap();
                let span = (overlap.bounds.1 - overlap.bounds.0).length();
                if self.doc.camera.distance > span * 8. {
                    self.focus_stage_joint(ctx);
                }
            }
        }
        let top = egui::Area::new(egui::Id::unique("joinery_stage_view_mode"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min + Vec2::splat(16.))
            .enabled(ui.is_enabled())
            .movable(false)
            .show(ctx, |ui| {
                ui.set_max_width((rect.width() - 20.).max(1.));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    view_strip(ui, |ui| {
                        for (value, label) in [
                            (true, tr!("joinery.see_inside")),
                            (false, tr!("joinery.solid")),
                        ] {
                            if view_button(
                                ui,
                                label,
                                self.doc.display.x_ray == value,
                                value.then_some(palette::eye),
                            )
                            .clicked()
                            {
                                self.doc.display.x_ray = value;
                            }
                        }
                    });
                    view_strip(ui, |ui| {
                        if ui
                            .add_enabled(
                                self.joinery_dialog.members.is_some(),
                                egui::Button::selectable(
                                    self.doc.display.joinery_exploded,
                                    (
                                        palette::move_arrows(ui.visuals().text_color()),
                                        tr!("joinery.explode"),
                                    ),
                                ),
                            )
                            .clicked()
                        {
                            self.toggle_joinery_explosion();
                        }
                        if ui
                            .add_enabled(
                                self.joinery_dialog.members.is_some(),
                                egui::Button::new(tr!("joinery.focus")),
                            )
                            .clicked()
                        {
                            self.focus_stage_joint(ctx);
                        }
                    });
                });
            })
            .response
            .rect;
        // The locator models small furniture assemblies with board footprints.
        // Bound thumbnail work on large documents; full-scene navigation remains available.
        let mut overlays = top;
        if rect.width() >= 460.
            && rect.height() >= 340.
            && self.doc.model.objects.len() <= 128
            && self.doc.model.vertices.len() <= 8192
            && let Some(members) = self.joinery_edit_members()
        {
            let location = egui::Area::new(egui::Id::unique("joinery_stage_location"))
                .order(egui::Order::Foreground)
                .fixed_pos(top.left_bottom() + egui::vec2(0., 16.))
                .movable(false)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style())
                        .corner_radius(12)
                        .inner_margin(10)
                        .show(ui, |ui| self.joinery_location(ui, members));
                });
            overlays = top.union(location.response.rect);
        }
        if rect.width() > 660.
            && let Some(pair) = self.joinery_edit_members()
        {
            let names = pair.map(|id| {
                self.doc
                    .model
                    .objects
                    .get(&id)
                    .map(|o| o.name.clone())
                    .unwrap_or_default()
            });
            egui::Area::new(egui::Id::unique("joinery_pair_caption"))
                .order(egui::Order::Foreground)
                .pivot(Align2::RIGHT_TOP)
                .fixed_pos(rect.right_top() + egui::vec2(-16., 16.))
                .interactable(false)
                .movable(false)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(ui.visuals().panel_fill)
                        .stroke(palette::border(ui))
                        .corner_radius(9)
                        .inner_margin(egui::Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.label(names.join(" → "));
                        });
                });
        }
        let bottom = egui::Area::new(egui::Id::unique("joinery_stage_tools"))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(rect.center_bottom() - egui::vec2(0., 10.))
            .movable(false)
            .enabled(ui.is_enabled())
            .show(ctx, |ui| {
                ui.set_max_width((rect.width() - 20.).max(1.));
                crate::app::viewports::quick_views::view_strip_sized(ui, 66., 6, |ui| {
                    let width = ((rect.width() - 42.) / 9.).clamp(30., 66.);
                    let size = egui::vec2(width, 52.);
                    if palette::tile(
                        ui,
                        0,
                        Tool::Select.label(),
                        self.tool == Tool::Select && self.joinery_dialog.members.is_none(),
                        size,
                        false,
                    )
                    .clicked()
                    {
                        self.select_joinery_boards(ctx);
                    }
                    ui.separator();
                    let members = self.joinery_dialog.members;
                    let enabled =
                        members.is_some_and(|pair| self.fastener_pair_eligible(ctx, pair));
                    ui.add_enabled_ui(enabled, |ui| {
                        let saved = members.and_then(|pair| {
                            self.doc.model.connections.iter().find_map(|(&id, c)| {
                                if (c.members == pair || c.members == [pair[1], pair[0]])
                                    && let ConnectionOperation::Joinery(settings) = &c.operation
                                {
                                    Some((id, c, settings))
                                } else {
                                    None
                                }
                            })
                        });
                        let current = saved.map_or(self.joinery.settings.kind, |(id, c, s)| {
                            self.joinery_dialog
                                .saved_edit
                                .as_ref()
                                .filter(|e| e.id == id && e.original == *c)
                                .map_or(s.kind, |e| e.settings.kind)
                        });
                        let mut kind = current;
                        for k in [
                            JointKind::MortiseTenon,
                            JointKind::Dowel,
                            JointKind::Dovetail,
                            JointKind::HalfLap,
                            JointKind::Finger,
                            JointKind::Groove,
                            JointKind::PocketScrew,
                        ] {
                            if palette::tile(
                                ui,
                                palette::glyph(k),
                                palette::short_label(k, true),
                                k == current,
                                size,
                                false,
                            )
                            .clicked()
                            {
                                kind = k;
                            }
                        }
                        if kind != current {
                            if let Some((id, c, settings)) = saved {
                                let draft = &mut self.joinery_dialog.saved_edit;
                                if draft
                                    .as_ref()
                                    .is_none_or(|e| e.id != id || e.original != *c)
                                {
                                    *draft = Some(SavedEdit {
                                        id,
                                        original: c.clone(),
                                        members: c.members,
                                        settings: settings.clone(),
                                    });
                                }
                                draft.as_mut().unwrap().settings.kind = kind;
                            } else {
                                self.joinery.settings.kind = kind;
                            }
                            self.inspector = true;
                            sidebar::set_section_open(ctx, "joinery_stage/editor", true);
                            ctx.request_repaint();
                        }
                    });
                });
            })
            .response
            .rect;
        (overlays, Some(bottom))
    }

    pub(in crate::app) fn toggle_joinery_explosion(&mut self) {
        self.doc.display.joinery_exploded = !self.doc.display.joinery_exploded;
        if self.doc.display.joinery_exploded {
            self.set_tool(Tool::Orbit);
        }
    }

    pub(super) fn select_joinery_boards(&mut self, ctx: &egui::Context) {
        self.doc.display.joinery_exploded = false;
        self.selected.clear();
        self.joinery_dialog = Default::default();
        self.set_tool(Tool::Select);
        self.interrupt_view_transition(ctx);
        self.fit(ctx);
    }

    pub(super) fn stage_board_pickers(
        &mut self,
        ui: &mut egui::Ui,
        ordered: [Option<u64>; 2],
    ) -> bool {
        let model = &self.doc.model;
        let mut picked = None;
        for (index, role) in [
            tr!("core.joinery.first_board"),
            tr!("core.joinery.second_board"),
        ]
        .into_iter()
        .enumerate()
        {
            inspector_field(ui, ("stage_board", index), role, |ui| {
                let name = |id| stage_board_name(model, id);
                let enabled = (index == 0 || ordered[0].is_some())
                    && self.history_preview.is_none()
                    && !self.project.blocked()
                    && !self.screenshot.open;
                ui.add_enabled_ui(enabled, |ui| {
                    ui.horizontal(|ui| {
                        ui.colored_label(Self::joinery_part_color(index), "●");
                        crate::theme::select_box(("joinery_board", index))
                            .width(ui.available_width())
                            .truncate()
                            .selected_text(
                                ordered[index]
                                    .map_or_else(|| tr!("joinery.choose_board").into(), name),
                            )
                            .show_ui(ui, |ui| {
                                for (&id, part) in &model.objects {
                                    if Some(id) == ordered[1 - index]
                                        || model.entity_in_context(id) != Some(id)
                                        || model.is_hidden(id)
                                        || part
                                            .entities
                                            .iter()
                                            .any(|child| model.objects.contains_key(child))
                                        || model.selection_protected(&BTreeSet::from([id]))
                                    {
                                        continue;
                                    }
                                    if ui
                                        .selectable_label(ordered[index] == Some(id), name(id))
                                        .clicked()
                                    {
                                        picked = Some((index, id));
                                    }
                                }
                            })
                            .response
                    })
                    .inner
                })
                .inner
            });
        }
        let Some((index, id)) = picked else {
            return false;
        };
        let mut boards = ordered;
        boards[index] = Some(id);
        self.selected = boards.into_iter().flatten().collect();
        if let [Some(first), Some(second)] = boards {
            self.joinery.reverse = first > second;
        }
        self.set_tool(Tool::Select);
        self.connection_sidebar_selection(ui.ctx());
        ui.ctx().request_repaint();
        true
    }

    pub(super) fn stage_saved_joint(&mut self, ui: &mut egui::Ui, id: u64, original: Connection) {
        let ConnectionOperation::Joinery(settings) = &original.operation else {
            return;
        };
        let ctx = ui.ctx().clone();
        if self
            .joinery_dialog
            .saved_edit
            .as_ref()
            .is_none_or(|edit| edit.id != id || edit.original != original)
        {
            self.joinery_dialog.preview = None;
            self.joinery_dialog.saved_edit = Some(SavedEdit {
                id,
                members: original.members,
                settings: settings.clone(),
                original: original.clone(),
            });
        }
        let eligible = self.fastener_pair_eligible(&ctx, original.members);
        if !eligible {
            warning(ui, self.fastener_pair_block_reason(&ctx, original.members));
        }
        let peers = self
            .matching_joints(&ctx, id, &original)
            .into_iter()
            .filter(|peer| {
                self.shared_fastener_edit_allowed(
                    &ctx,
                    &self.doc.model.connections[peer]
                        .members
                        .into_iter()
                        .collect(),
                )
            })
            .collect::<Vec<_>>();
        let revision = self.document_revision(&ctx);
        let edit = self.joinery_dialog.saved_edit.as_mut().unwrap();

        ui.add_enabled_ui(eligible, |ui| {
            palette::group_heading(ui, tr!("joinery.type_heading"), None);
            cards::selector(ui, &mut edit.settings.kind, true);
            ui.add_space(8.);
            ui.separator();
            palette::group_heading(
                ui,
                palette::short_label(edit.settings.kind, false),
                Some(tr!("joinery.mm")),
            );
            fields(
                ui,
                &mut edit.settings,
                &self.doc.model,
                edit.members,
                &mut self.joinery_dialog.orientations,
                revision,
                false,
                true,
            );
        });
        let dirty = edit.members != original.members || &edit.settings != settings;
        if !peers.is_empty() {
            let label = tr!("joinery.apply_matching", count = peers.len() + 1);
            ui.checkbox(&mut self.joinery.apply_matching, label);
        }
        self.joinery_dialog.matching = if self.joinery.apply_matching {
            peers
        } else {
            Vec::new()
        };
        if dirty && eligible {
            if self.refresh_joint_preview() {
                ctx.request_repaint();
            }
        } else {
            self.joinery_dialog.preview = None;
        }
        let valid = self
            .joinery_dialog
            .preview
            .as_ref()
            .is_some_and(|p| p.result.is_ok());
        ui.checkbox(
            &mut self.doc.display.joinery_preview,
            tr!("joinery.preview_cuts"),
        );
        ui.separator();
        ui.label(
            RichText::new(tr!("joinery.checks").to_uppercase())
                .small()
                .weak()
                .strong(),
        );
        if valid {
            ui.text_weak(tr!("joinery.geometry_valid"));
        }
        if let Some(Preview {
            result: Err(error), ..
        }) = &self.joinery_dialog.preview
        {
            warning(ui, error);
        } else if !dirty {
            self.joinery_dialog.diagnostics.update_for_revision(
                &self.doc.model,
                Some(&mut self.joinery_geometry),
                revision,
            );
            if !self
                .joinery_dialog
                .diagnostics
                .errors
                .iter()
                .any(|(key, _)| *key == id)
            {
                ui.text_weak(tr!("joinery.geometry_valid"));
            }
            for (_, error) in self
                .joinery_dialog
                .diagnostics
                .errors
                .iter()
                .filter(|(key, _)| *key == id)
            {
                warning(ui, error);
            }
        }
        if let Some(stock) = self
            .joinery_dialog
            .orientations
            .entries
            .get(&original.members)
            .and_then(|e| e.stock)
            && self.draft_settings().kind == JointKind::MortiseTenon
        {
            let s = self.draft_settings();
            let overlap = stock.overlap();
            let span = (overlap.bounds.1 - overlap.bounds.0) * 1000.;
            let length = s.tenon_length.map_or(span[s.depth_axis], |l| l * 1000.);
            sidebar::inspector_section(
                ui,
                tr!("joinery.machining"),
                "joinery_stage/machining_notes",
                false,
                |ui| {
                    ui.label(format!(
                        "{}  {:.1} × {:.1} × {:.1}{}",
                        tr!("core.joinery.first_board"),
                        span[s.width_axis] * s.width_ratio,
                        span[3 - s.width_axis - s.depth_axis] * s.height_ratio,
                        length,
                        tr!("joinery.mm")
                    ));
                    ui.label(format!(
                        "{}  {:.1}{}",
                        tr!("joinery.depth"),
                        length + s.mortise_extra_depth * 1000.,
                        tr!("joinery.mm")
                    ));
                    if s.pegged {
                        ui.label(tr!("joinery.pegged"));
                    }
                },
            );
        }
        let members = self.joinery_edit_members().unwrap_or(original.members);
        let draft = self.draft_settings().clone();
        let collision = if draft.kind == JointKind::MortiseTenon && (valid || !dirty) {
            type Cached = ((u64, [u64; 2], JointSettings, Vec<u64>), bool);
            let key = egui::Id::unique("joinery_collision_check");
            let stamp = (
                revision,
                members,
                draft,
                self.joinery_dialog.matching.clone(),
            );
            ctx.data(|d|d.get_temp::<Cached>(key)).filter(|e| e.0 == stamp).map(|e|e.1).unwrap_or_else(|| {
                let evaluated = self.joinery_dialog.preview_model().or_else(||self.joinery_geometry.result.as_ref().map(|r| &r.model));
                let collision = evaluated.is_some_and(|model| adjoining_boards(&self.doc.model,members).iter().any(|&other|
                    self.doc.model.connections.values().any(|c| c.members == [other,members[1]] &&
                        matches!(&c.operation,ConnectionOperation::Joinery(s) if s.kind == JointKind::MortiseTenon)) &&
                    model.tenons_collide(&self.doc.model,members[0],other,members[1])));
                if evaluated.is_some() { ctx.data_mut(|d|d.insert_temp(key,(stamp,collision))); }
                collision
            })
        } else {
            false
        };
        self.joinery_dialog.collision = collision;
        if collision {
            warning(ui, tr!("joinery.collision"));
        }
        let action_size = egui::vec2(
            (ui.available_width() - ui.spacing().item_spacing.x) * 0.5,
            32.,
        );
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    eligible && valid,
                    egui::Button::new(tr!("common.apply")).min_size(action_size),
                )
                .clicked()
            {
                self.apply_joint_preview(&ctx);
            }
            if ui
                .add_enabled(
                    dirty,
                    egui::Button::new(tr!("joinery.revert")).min_size(action_size),
                )
                .clicked()
            {
                self.joinery_dialog.saved_edit = None;
                self.joinery_dialog.preview = None;
            }
        });
        ui.separator();
        if ui
            .add_enabled(eligible, egui::Button::new(tr!("joinery.swap_parts")))
            .clicked()
            && let Some(edit) = self.joinery_dialog.saved_edit.as_mut()
        {
            edit.members.swap(0, 1);
        }
        if ui
            .add_enabled(eligible, egui::Button::new(tr!("joinery.delete_joint")))
            .clicked()
        {
            let before = self.doc.model.clone();
            self.doc.model.connections.remove(&id);
            self.finish_edit(tr!("joinery.edit_dynamic_wood_joint"), before, &ctx);
            self.joinery_dialog.saved_edit = None;
            self.joinery_dialog.preview = None;
        }
    }
}

impl BenchUpApp {
    pub(in crate::app) fn stage_joint_labels(&self, ui: &egui::Ui, rect: Rect) {
        let Some(members) = self.joinery_edit_members() else {
            return;
        };
        let Some(stock) = self
            .joinery_dialog
            .orientations
            .entries
            .get(&members)
            .and_then(|e| e.stock)
        else {
            return;
        };
        if self.doc.display.joinery_exploded {
            return;
        }
        let overlap = stock.overlap();
        let (lo, hi) = overlap.bounds;
        let size = hi - lo;
        let center = (lo + hi) * 0.5;
        let p = ui.painter().with_clip_rect(rect);
        let screen = |local| {
            self.doc
                .camera
                .project(overlap.frame.world(local), dv(rect.size()))
                .map(|pt| rect.min + pv(pt))
        };
        let chip = |point: Pos2, text: String, color: Color32| {
            let text = p.layout_no_wrap(text, FontId::proportional(11.), color);
            let bounds = Rect::from_center_size(point, text.size() + egui::vec2(13., 6.));
            if !rect.shrink(4.).contains_rect(bounds) {
                return;
            }
            p.rect(
                bounds,
                6,
                ui.visuals().panel_fill,
                Stroke::new(1., ui.visuals().widgets.noninteractive.bg_stroke.color),
                egui::StrokeKind::Inside,
            );
            p.galley(point - text.size() * 0.5, text, color);
        };
        for (index, id) in members.into_iter().enumerate() {
            let Some(board) = self.doc.model.objects.get(&id) else {
                continue;
            };
            let (a, b) = stock.board_bounds()[index];
            let direction = (a + b) * 0.5 - center;
            let local = center + direction.clamp_length_max(size.length() * 1.05);
            if let Some(pt) = screen(local) {
                chip(pt, board.name.clone(), ui.visuals().text_color());
            }
        }
        if self.tool == Tool::Orbit {
            let cache_id = egui::Id::unique("joinery_adjacent_captions");
            let key = (self.joinery_dialog.orientations.revision, members);
            type Captions = ((Option<u64>, [u64; 2]), Vec<(u64, DVec3)>);
            let labels = ui
                .ctx()
                .data(|d| d.get_temp::<Captions>(cache_id))
                .filter(|entry| entry.0 == key)
                .map(|entry| entry.1)
                .unwrap_or_else(|| {
                    let labels: Vec<_> = adjoining_boards(&self.doc.model, members)
                        .into_iter()
                        .filter_map(|id| {
                            let (a, b) = overlap.frame.bounds(&self.doc.model, id)?;
                            let direction = (a + b) * 0.5 - center;
                            Some((
                                id,
                                center + direction.clamp_length_max(size.length() * 1.05),
                            ))
                        })
                        .collect();
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(cache_id, (key, labels.clone())));
                    labels
                });
            for (id, local) in labels {
                if let (Some(point), Some(board)) = (screen(local), self.doc.model.objects.get(&id))
                {
                    chip(point, board.name.clone(), ui.visuals().text_color());
                }
            }
        }
        if self.joinery_dialog.collision
            && let Some(point) = screen(center)
        {
            chip(
                point + egui::vec2(0., -52.),
                tr!("joinery.collision").to_owned(),
                Color32::from_rgb(201, 52, 43),
            );
        }
        let s = self.draft_settings();
        if s.kind != JointKind::MortiseTenon || !self.doc.display.joinery_preview {
            return;
        }
        let d = s.depth_axis;
        let u = s.width_axis;
        let v = 3 - d - u;
        let forward = stock.forward(d);
        let length = s.tenon_length.unwrap_or(size[d]);
        let mut start = center;
        start[d] = if forward { lo[d] } else { hi[d] };
        start[u] -= size[u] * s.width_ratio * 0.5;
        start[v] = lo[v] + size[v] * (1. - s.height_ratio) * s.shoulder_balance;
        let ink = if ui.visuals().dark_mode {
            Color32::LIGHT_RED
        } else {
            Color32::from_rgb(197, 56, 44)
        };
        for (axis, delta, offset) in [
            (
                d,
                if forward { length } else { -length },
                egui::vec2(0., -26.),
            ),
            (u, size[u] * s.width_ratio, egui::vec2(0., 24.)),
            (v, size[v] * s.height_ratio, egui::vec2(34., 0.)),
        ] {
            let mut end = start;
            end[axis] += delta;
            let (Some(a), Some(b)) = (screen(start), screen(end)) else {
                continue;
            };
            let stroke = Stroke::new(0.85, ink);
            p.line_segment([a, a + offset], stroke);
            p.line_segment([b, b + offset], stroke);
            p.line_segment([a + offset, b + offset], stroke);
            chip(
                a.lerp(b, 0.5) + offset,
                format!("{:.1}", delta.abs() * 1000.),
                ink,
            );
        }
    }
}

impl BenchUpApp {
    pub(in crate::app) fn detail_tenon_edges(&self, mesh: &mut renderer::Mesh) {
        if !self.doc.display.x_ray
            || !self.doc.display.joinery_preview
            || self.doc.display.joinery_exploded
        {
            return;
        }
        let Some(members) = self.joinery_edit_members() else {
            return;
        };
        let Some(stock) = self
            .joinery_dialog
            .orientations
            .entries
            .get(&members)
            .and_then(|entry| entry.stock)
        else {
            return;
        };
        let s = self.draft_settings();
        if s.kind != JointKind::MortiseTenon
            || self
                .joinery_dialog
                .preview
                .as_ref()
                .is_some_and(|p| p.result.is_err())
        {
            return;
        }
        let overlap = stock.overlap();
        let (lo, hi) = overlap.bounds;
        let span = hi - lo;
        let (d, u) = (s.depth_axis, s.width_axis);
        let v = 3 - d - u;
        let forward = stock.forward(d);
        let length = s.tenon_length.unwrap_or(span[d]);
        let width = span[u] * s.width_ratio;
        let height = span[v] * s.height_ratio;
        let shoulder = span[v] * (1. - s.height_ratio) * s.shoulder_balance;
        let points: [DVec3; 8] = std::array::from_fn(|i| {
            let mut p = lo;
            let bevel = if s.mitred && i & 2 != 0 { width } else { 0. };
            let depth = if i & 1 == 0 { 0. } else { length - bevel };
            p[d] = if forward {
                lo[d] + depth
            } else {
                hi[d] - depth
            };
            p[u] += (span[u] - width) * 0.5 + if i & 2 == 0 { 0. } else { width };
            p[v] += shoulder + if i & 4 == 0 { 0. } else { height };
            overlap.frame.world(p)
        });
        for i in 0..8 {
            for bit in [1, 2, 4] {
                if i & bit == 0 {
                    mesh.overlay_line(
                        points[i],
                        points[i | bit],
                        1.1,
                        Color32::from_rgb(201, 62, 48),
                        true,
                    );
                }
            }
        }
    }
}
