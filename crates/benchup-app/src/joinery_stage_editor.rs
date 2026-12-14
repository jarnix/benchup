use super::*;

impl BenchUpApp {
    pub(in crate::app) fn stage_view_controls(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
    ) -> (Rect, Option<Rect>) {
        use crate::app::viewports::quick_views::{view_button, view_strip};
        let ctx = ui.ctx();
        let top = egui::Area::new(egui::Id::unique("joinery_stage_view_mode"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min + Vec2::splat(10.))
            .enabled(ui.is_enabled())
            .movable(false)
            .show(ctx, |ui| {
                ui.set_max_width((rect.width() - 20.).max(1.));
                view_strip(ui, |ui| {
                    for (value, label) in [
                        (true, tr!("joinery.see_inside")),
                        (false, tr!("joinery.solid")),
                    ] {
                        if view_button(ui, label, self.doc.display.x_ray == value, None).clicked() {
                            self.doc.display.x_ray = value;
                        }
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
                .fixed_pos(top.left_bottom() + egui::vec2(0., 6.))
                .movable(false)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style())
                        .show(ui, |ui| self.joinery_location(ui, members));
                });
            overlays = top.union(location.response.rect);
        }
        let bottom = egui::Area::new(egui::Id::unique("joinery_stage_tools"))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(rect.center_bottom() - egui::vec2(0., 14.))
            .movable(false)
            .enabled(ui.is_enabled())
            .show(ctx, |ui| {
                ui.set_max_width((rect.width() - 20.).max(1.));
                view_strip(ui, |ui| {
                    for tool in [Tool::Select, Tool::Orbit] {
                        if view_button(ui, tool.label(), self.tool == tool, None).clicked() {
                            self.set_tool(tool);
                        }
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
                        let expanded = rect.width() >= 940.;
                        if expanded {
                            for k in [
                                JointKind::MortiseTenon,
                                JointKind::Domino,
                                JointKind::Dovetail,
                                JointKind::HalfLap,
                            ] {
                                if view_button(ui, k.label(), current == k, None).clicked() {
                                    kind = k;
                                }
                            }
                        }
                        crate::theme::select_box("joinery_rail_kind")
                            .selected_text(if expanded {
                                tr!("joinery.type_heading")
                            } else {
                                current.label()
                            })
                            .show_ui(ui, |ui| {
                                for k in JointKind::ALL {
                                    ui.selectable_value(&mut kind, k, k.label());
                                }
                            });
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
                    ui.checkbox(
                        &mut self.doc.display.joinery_preview,
                        tr!("joinery.preview_cuts"),
                    );
                });
            })
            .response
            .rect;
        (overlays, Some(bottom))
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
        let revision = self.document_revision(&ctx);
        let edit = self.joinery_dialog.saved_edit.as_mut().unwrap();

        ui.add_enabled_ui(eligible, |ui| {
            ui.label(RichText::new(tr!("joinery.type_heading")).small().strong());
            cards::selector(ui, &mut edit.settings.kind, true);
            ui.separator();
            ui.label(
                RichText::new(edit.settings.kind.label().to_uppercase())
                    .small()
                    .strong(),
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
        ui.separator();
        ui.label(RichText::new(tr!("joinery.checks")).small().strong());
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
