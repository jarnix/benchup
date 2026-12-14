use super::*;
use benchup_core::{FaceStyle, MaterialId};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum MaterialTool {
    #[default]
    Select,
    Orbit,
    Assign,
    Grain,
    Finish,
    Stock,
}

impl MaterialTool {
    pub(super) const ALL: [Self; 6] = [
        Self::Select,
        Self::Orbit,
        Self::Assign,
        Self::Grain,
        Self::Finish,
        Self::Stock,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Select | Self::Orbit => self.tool().label(),
            Self::Assign => tr!("tag_menu.assign_column"),
            Self::Grain => tr!("design.grain"),
            Self::Finish => tr!("design.finish"),
            Self::Stock => tr!("stock_settings.stock"),
        }
    }

    fn tool(self) -> Tool {
        match self {
            Self::Select | Self::Finish | Self::Stock => Tool::Select,
            Self::Orbit => Tool::Orbit,
            Self::Assign => Tool::Paint,
            Self::Grain => Tool::GrainDirection,
        }
    }

    pub(super) fn from_tool(tool: Tool, paint_target: PaintTarget) -> Option<Self> {
        match tool {
            Tool::Select => Some(Self::Select),
            Tool::Orbit => Some(Self::Orbit),
            Tool::Paint if paint_target == PaintTarget::Material => Some(Self::Assign),
            Tool::GrainDirection => Some(Self::Grain),
            _ => None,
        }
    }

    pub(super) fn paint_icon(self, painter: &egui::Painter, rect: Rect, color: Color32) {
        let kind = match self {
            Self::Assign => "material_drop",
            Self::Finish => "time_estimates_finishing",
            Self::Stock => "settings_stock",
            _ => {
                icons::rail_tool(painter, rect, self.tool(), color);
                return;
            }
        };
        icons::sized_line_icon(painter, rect.center(), kind, color, rect.width());
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum GrainChoice {
    Length,
    Across,
    #[default]
    Custom,
}

impl BenchUpApp {
    pub(super) fn sync_material_tools(&mut self) {
        if self.doc.display.face_style == FaceStyle::Materials {
            if self.tool_before_materials.is_none() {
                let choice = self
                    .material_tool
                    .or_else(|| MaterialTool::from_tool(self.tool, self.paint_target))
                    .unwrap_or_default();
                self.tool_before_materials = Some((self.tool, self.paint_target));
                self.activate_material_tool(choice);
            }
        } else if let Some((tool, target)) = self.tool_before_materials.take() {
            self.paint_target = target;
            self.set_tool(tool);
        }
    }

    pub(super) fn activate_material_tool(&mut self, choice: MaterialTool) {
        if choice == MaterialTool::Assign {
            self.paint_target = PaintTarget::Material;
        }
        self.set_tool(choice.tool());
        self.material_tool = Some(choice);
    }

    pub(super) fn active_material_tool(&self) -> Option<MaterialTool> {
        let choice = self.material_tool?;
        (self.doc.display.face_style == FaceStyle::Materials
            && self.tool == choice.tool()
            && (choice != MaterialTool::Assign || self.paint_target == PaintTarget::Material))
            .then_some(choice)
    }

    pub(super) fn material_grain_preset(&self) -> Option<usize> {
        if self.active_material_tool() != Some(MaterialTool::Grain) {
            return None;
        }
        match self.material_grain {
            GrainChoice::Length => Some(0),
            GrainChoice::Across => Some(1),
            GrainChoice::Custom => None,
        }
    }

    pub(super) fn material_tool_hint(&self) -> Option<std::borrow::Cow<'static, str>> {
        match self.active_material_tool()? {
            MaterialTool::Assign => Some(
                self.active_material_brush()
                    .and_then(|id| self.doc.model.stock_materials.get(&id))
                    .map_or_else(
                        || tr!("design.choose_brush").into(),
                        |material| {
                            tr!("design.assign_brush_hint", name = material.name.as_str()).into()
                        },
                    ),
            ),
            MaterialTool::Grain if self.material_grain_preset().is_some() => {
                Some(tr!("design.grain_brush_hint").into())
            }
            _ => None,
        }
    }

    pub(super) fn material_tool_panel(
        &mut self,
        ui: &egui::Ui,
        viewport: Rect,
        view_bar: Rect,
        anchor: Rect,
        rail: Rect,
    ) -> Option<Rect> {
        let choice = self.active_material_tool()?;
        if matches!(choice, MaterialTool::Select | MaterialTool::Orbit)
            || self.history_preview.is_some()
            || self.paste_preview.is_some()
        {
            return None;
        }
        let available = viewport.shrink(12.);
        let width = available.width().min(280.);
        let mut bottom = rail.top() - 8.;
        let center = if width == available.width() {
            available.center().x
        } else {
            anchor.center().x.clamp(
                available.left() + width / 2.,
                available.right() - width / 2.,
            )
        };
        if let Some(compass) = self.compass_center() {
            let radius = COMPASS_RADIUS + 8.;
            if (compass.x - center).abs() < radius + width / 2. && bottom > compass.y - radius {
                bottom = compass.y - radius;
            }
        }
        if bottom < view_bar.bottom() + 64. {
            return None;
        }
        let colors = Palette::for_ui(ui);
        let panel = egui::Area::new(egui::Id::unique((
            "viewport-material-tool",
            choice as usize,
        )))
        .order(egui::Order::Foreground)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(egui::pos2(center, bottom))
        .default_size(egui::vec2(width, 52.))
        .constrain_to(viewport)
        .constrain(false)
        .movable(false)
        .enabled(ui.is_enabled() && self.gesture.is_none() && self.section_drag.is_none())
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(colors.surface)
                .stroke(Stroke::new(1., colors.border))
                .corner_radius(11)
                .inner_margin(7)
                .show(ui, |ui| {
                    ui.set_width(width - 16.);
                    ui.spacing_mut().combo_height =
                        (bottom - view_bar.bottom() - 56.).clamp(24., 200.);
                    match choice {
                        MaterialTool::Assign => self.material_brush_selector(ui),
                        MaterialTool::Grain => self.material_grain_selector(ui),
                        MaterialTool::Finish => self.material_finish_selector(ui),
                        MaterialTool::Stock => self.material_stock_selector(ui),
                        _ => unreachable!(),
                    }
                });
        });
        Some(panel.response.rect)
    }

    fn material_grain_selector(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (choice, label) in [
                (GrainChoice::Length, tr!("design.grain_along_length")),
                (GrainChoice::Across, tr!("design.grain_across")),
                (GrainChoice::Custom, tr!("grain_direction.set_direction")),
            ] {
                if ui
                    .selectable_value(&mut self.material_grain, choice, label)
                    .changed()
                {
                    self.stop_drawing();
                }
            }
            let parts = self.grain_parts();
            let can_clear = self.shared_edit_allowed(ui.ctx())
                && parts.iter().any(|part| self.doc.model.objects[part].grain_axis().is_some());
            if ui.add_enabled(can_clear, egui::Button::new(tr!("grain_direction.clear"))).clicked()
                && self.edit_grain(parts, None, ui.ctx())
            {
                self.stop_drawing();
            }
        });
    }

    fn material_brush_selector(&mut self, ui: &mut egui::Ui) {
        use searchable_selector::Choice;

        let materials = &self.doc.model.stock_materials;
        if materials.is_empty() {
            if self.general_settings.stock.wood.is_empty() {
                if ui.button(tr!("design.add_material_to_project")).clicked() {
                    self.open_material_settings(ui.ctx());
                }
            } else {
                self.project_materials_add_button(ui);
            }
            return;
        }
        let mut choices: Vec<_> = materials
            .iter()
            .map(|(&id, material)| {
                Choice::new(Some(id), selection_toolbar::material_label(material))
            })
            .collect();
        choices.sort_by(|a, b| a.label.cmp(&b.label));
        let current = Some(self.active_material_brush());
        if let Some(Some(material)) = material_options(
            ui,
            "materials/viewport/brush",
            current,
            &mut self.material_tool_filter,
            &choices,
            tr!("stock_settings.search_name_or_size"),
            tr!("stock_settings.no_stock_materials_match_your_search"),
        ) {
            if self.doc.project_id.is_none() {
                self.sync_stock_materials(ui.ctx());
            }
            if let Some(project) = self.doc.project_id {
                self.material_brush = Some(materials_sidebar::Brush { project, material });
            }
        }
    }

    fn material_finish_selector(&mut self, ui: &mut egui::Ui) {
        use materials_sidebar::{TreatmentEdit, common};

        let parts = self.material_tool_selection();
        if parts.is_empty() {
            ui.text_weak(tr!("design.finish_tool_hint"));
            return;
        }
        let current = common(parts.iter().map(|id| {
            let settings = self.doc.model.objects[id]
                .surface_treatment_override()
                .unwrap_or(&self.time_estimates);
            settings
                .varnish
                .enabled
                .then_some(settings.varnish.product_id)
                .flatten()
        }));
        let editable = self.selected_part_edit_allowed(ui.ctx());
        let product = ui
            .add_enabled_ui(editable, |ui| {
                let key = "materials/viewport/finish";
                material_options(
                    ui,
                    key,
                    current,
                    self.finish_product_filters.entry(key.into()).or_default(),
                    &finish_settings::product_choices(&self.general_settings.stock.finishes),
                    tr!("finish_settings.search_name_or_type"),
                    tr!("finish_settings.no_products_match_your_search"),
                )
            })
            .inner;
        if let Some(product) = product {
            self.apply_treatment_edit(&parts, TreatmentEdit::Finish(product), ui.ctx());
        }
    }

    fn material_stock_selector(&mut self, ui: &mut egui::Ui) {
        use materials_sidebar::{common, inherited_material};
        use searchable_selector::Choice;

        let parts = self.material_tool_selection();
        if parts.is_empty() {
            ui.text_weak(tr!("design.stock_tool_hint"));
            return;
        }
        let model = &self.doc.model;
        let current = common(parts.iter().map(|&id| inherited_material(model, id).0));
        let catalog = &self.general_settings.stock.wood;
        let mut choices: Vec<_> = model
            .stock_materials
            .iter()
            .map(|(&id, stock)| Choice::new(Some(id), selection_toolbar::material_label(stock)))
            .collect();
        choices.extend(
            catalog
                .iter()
                .filter(|stock| !model.stock_materials.contains_key(&stock.id))
                .map(|stock| {
                    Choice::new(
                        Some(stock.id),
                        selection_toolbar::material_label(&stock.definition()),
                    )
                }),
        );
        choices.sort_by(|a, b| a.label.cmp(&b.label));
        let editable = self.selected_part_edit_allowed(ui.ctx());
        let material = ui
            .add_enabled_ui(editable, |ui| {
                material_options(
                    ui,
                    "materials/viewport/stock",
                    current,
                    &mut self.material_stock_filter,
                    &choices,
                    tr!("stock_settings.search_name_or_size"),
                    tr!("stock_settings.no_stock_materials_match_your_search"),
                )
            })
            .inner;
        if let Some(material) = material {
            self.assign_design_material(&parts, material, ui.ctx());
        }
    }

    fn material_tool_selection(&self) -> Vec<u64> {
        let model = &self.doc.model;
        self.selected
            .iter()
            .copied()
            .filter(|id| {
                model.objects.contains_key(id)
                    && !model.is_hidden(*id)
                    && model.entity_in_context(*id) == Some(*id)
            })
            .collect()
    }
}

fn material_options(
    ui: &mut egui::Ui,
    key: &str,
    current: Option<Option<MaterialId>>,
    filter: &mut String,
    choices: &[searchable_selector::Choice<Option<MaterialId>>],
    hint: &str,
    empty: &str,
) -> Option<Option<MaterialId>> {
    let width = ui.available_width();
    let search_changed = (choices.len() > 5 || !filter.is_empty())
        && ui
            .add(
                egui::TextEdit::singleline(filter)
                    .hint_text(hint)
                    .desired_width(width),
            )
            .changed();
    let mut picked = None;
    let scroll = sidebar::restored_scroll_area(
        ui,
        key,
        egui::ScrollArea::vertical()
            .id_salt(key)
            .max_height(ui.spacing().combo_height),
    );
    let scroll = if search_changed {
        scroll.vertical_scroll_offset(0.)
    } else {
        scroll
    };
    let scroll = scroll.show(ui, |ui| {
        let mut found = false;
        for choice in choices.iter().filter(|choice| {
            choice.always_visible || searchable_selector::matches_query(&choice.search_text, filter)
        }) {
            found |= !choice.always_visible;
            let response = ui
                .add_sized(
                    [ui.available_width(), 24.],
                    egui::Button::selectable(current == Some(choice.value), &choice.label)
                        .truncate(),
                )
                .on_hover_text(choice.tooltip.as_deref().unwrap_or(&choice.label));
            if response.clicked() {
                picked = Some(choice.value);
            }
        }
        if !found {
            ui.text_weak(empty);
        }
    });
    sidebar::remember_scroll(ui.ctx(), key, scroll.state.clamped_offset());
    picked
}
