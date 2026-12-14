use super::*;

impl BenchUpApp {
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
        ui.text_heading(tr!("joinery.dynamic_wood_joint", id = id));
        ui.add_enabled_ui(eligible, |ui| {
            if ui.button(tr!("joinery.swap_parts")).clicked() {
                edit.members.swap(0, 1);
            }
            cards::selector(ui, &mut edit.settings.kind, true);
            fields(
                ui,
                &mut edit.settings,
                &self.doc.model,
                edit.members,
                &mut self.joinery_dialog.orientations,
                revision,
                false,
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
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(eligible && valid, egui::Button::new(tr!("common.apply")))
                .clicked()
            {
                self.apply_joint_preview(&ctx);
            }
            if ui
                .add_enabled(dirty, egui::Button::new(tr!("projects.discard_changes")))
                .clicked()
            {
                self.joinery_dialog.saved_edit = None;
                self.joinery_dialog.preview = None;
            }
        });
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
