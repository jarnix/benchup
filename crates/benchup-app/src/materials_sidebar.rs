use super::*;
use crate::cutting_layout::Settings as LayoutSettings;
use crate::cutting_plan::{CuttingPlan, MaterialRequirement};
use crate::inspector_table::{Column, InspectorTable};
use benchup_core::{AreaUnit, FaceStyle, LengthUnit, MaterialId, StockMaterial, surface_treatment};
use std::collections::BTreeMap;
use stock_settings::{Settings as StockCatalog, WoodType};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Brush {
    pub project: MaterialId,
    pub material: MaterialId,
}

#[derive(Default)]
pub(super) struct Cache {
    key: Option<(u64, LayoutSettings)>,
    requirements: Vec<MaterialRequirement>,
    unassigned: usize,
    skipped: usize,
}

impl Cache {
    fn update(&mut self, model: &Model, revision: u64, layout: LayoutSettings) {
        let layout = LayoutSettings {
            show_joinery: false,
            ..layout
        };
        if self.key != Some((revision, layout)) {
            let (plan, unassigned) = CuttingPlan::project_materials(model, layout);
            self.requirements = plan.material_requirements(layout);
            self.unassigned = unassigned;
            self.skipped = plan.skipped;
            self.key = Some((revision, layout));
        }
    }
}

#[derive(Default)]
struct Usage {
    parts: usize,
    pieces: usize,
    excluded: usize,
    unpriced: usize,
    quantity: f64,
    cost: f64,
}

struct MaterialRow {
    color: Color32,
    grain: f32,
    kind: WoodType,
    variants: Vec<(MaterialId, [u64; 3])>,
    min_thickness: u64,
    max_thickness: u64,
    min_rate: f64,
    max_rate: f64,
    usage: Usage,
}

fn purchasing_unit(kind: WoodType, dimensions: [u64; 3]) -> (f64, &'static str) {
    let [thickness, width, length] = dimensions.map(|value| value as f64 / 10_000.);
    let area = width * length;
    match kind {
        WoodType::SolidWood => (
            area * thickness / (0.3048 * 0.3048 * 0.0254),
            tr!("design.board_feet_unit"),
        ),
        WoodType::Plywood
        | WoodType::Mdf
        | WoodType::Particleboard
        | WoodType::Osb
        | WoodType::Hardboard
        | WoodType::Veneer => (area, AreaUnit::SquareMeters.symbol()),
        _ => (1., tr!("design.piece_unit")),
    }
}

fn material_rows(
    model: &Model,
    catalog: &StockCatalog,
    requirements: &[MaterialRequirement],
) -> BTreeMap<(String, WoodType), MaterialRow> {
    let mut rows = BTreeMap::new();
    let mut inputs: BTreeMap<_, _> = model
        .stock_materials
        .iter()
        .map(|(&id, material)| ((Some(id), material), None))
        .collect();
    for required in requirements {
        inputs.insert((required.material_id, &required.material), Some(required));
    }
    for ((id, material), requirement) in inputs {
        let stock = catalog.wood.iter().find(|stock| Some(stock.id) == id);
        let kind = stock.map_or(WoodType::default(), |stock| stock.wood_type);
        let thickness = material.dimensions[0];
        let row = rows
            .entry((material.name.clone(), kind))
            .or_insert_with(|| MaterialRow {
                color: catalog.wood_color(id, material),
                grain: kind.appearance().1,
                kind,
                variants: Vec::new(),
                min_thickness: thickness,
                max_thickness: thickness,
                min_rate: f64::INFINITY,
                max_rate: 0.,
                usage: Usage::default(),
            });
        if let Some(id) = id {
            row.variants.push((id, material.dimensions));
        }
        row.min_thickness = row.min_thickness.min(thickness);
        row.max_thickness = row.max_thickness.max(thickness);
        let (quantity, _) = purchasing_unit(kind, material.dimensions);
        let price = catalog.wood_price(id, material);
        if let Some(price) = price.filter(|_| quantity > 0.) {
            let rate = price / quantity;
            row.min_rate = row.min_rate.min(rate);
            row.max_rate = row.max_rate.max(rate);
        }
        if let Some(required) = requirement {
            row.usage.parts += required.parts;
            row.usage.pieces += required.quantity;
            row.usage.excluded += required.excluded;
            row.usage.quantity += quantity * required.quantity as f64;
            if let Some(price) = price {
                row.usage.cost += price * required.quantity as f64;
            } else {
                row.usage.unpriced += required.quantity;
            }
        }
    }
    rows
}

fn money(catalog: &StockCatalog, amount: f64) -> String {
    let code = currency::code(&catalog.currency);
    let symbol = if code == "EUR" { "€" } else { code };
    format!("{symbol} {}", currency::format_value(code, amount))
}

fn material_quantity(row: &MaterialRow) -> String {
    if matches!(
        row.kind,
        WoodType::SolidWood
            | WoodType::Plywood
            | WoodType::Mdf
            | WoodType::Particleboard
            | WoodType::Osb
            | WoodType::Hardboard
            | WoodType::Veneer
    ) {
        let (_, unit) = purchasing_unit(row.kind, [1; 3]);
        format!("{:.2} {unit}", row.usage.quantity)
    } else {
        tr!("common.pieces", count = row.usage.pieces)
    }
}

fn stock_length(metres: f64, unit: LengthUnit) -> String {
    let digits = if unit == LengthUnit::Millimeters {
        1
    } else {
        6
    };
    format!("{:.*}", digits, metres / unit.factor())
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

fn stock_description(row: &MaterialRow, catalog: &StockCatalog) -> String {
    let thickness = |value| stock_length(value as f64 / 10_000., catalog.units);
    let size = if row.min_thickness == row.max_thickness {
        thickness(row.min_thickness)
    } else {
        format!(
            "{}–{}",
            thickness(row.min_thickness),
            thickness(row.max_thickness)
        )
    };
    let unit = catalog.units.symbol();
    let mut description = format!("{size} {unit}");
    if row.min_rate.is_finite() {
        let (_, price_unit) = purchasing_unit(row.kind, [1; 3]);
        let mut rate = money(catalog, row.min_rate);
        if currency::format_value(&catalog.currency, row.min_rate)
            != currency::format_value(&catalog.currency, row.max_rate)
        {
            rate.push_str(&format!(
                "–{}",
                currency::format_value(&catalog.currency, row.max_rate)
            ));
        }
        description.push_str(&format!(" · {rate}/{price_unit}"));
    }
    description
}

fn swatch(ui: &mut egui::Ui, color: Color32, grain: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 8, color);
    if grain > 0. {
        let line = Stroke::new(1., color.lerp_to_gamma(Color32::BLACK, grain * 0.14));
        for x in [8., 14., 20., 26., 32.] {
            painter.line_segment(
                [
                    rect.left_top() + egui::vec2(x, 3.),
                    rect.left_bottom() + egui::vec2(x - 5., -3.),
                ],
                line,
            );
        }
    }
    painter.rect_stroke(
        rect,
        8,
        Stroke::new(1., color.gamma_multiply(0.83)),
        egui::StrokeKind::Inside,
    );
}

fn compact_label(ui: &mut egui::Ui, text: RichText) {
    ui.add(crate::natural_text::Label::new(text).truncate());
}

fn caption(ui: &mut egui::Ui, title: &str, detail: &str) {
    let color = PartsTextColors::for_ui(ui).muted;
    ui.horizontal(|ui| {
        ui.text_label(
            RichText::new(title.to_uppercase())
                .size(11.)
                .strong()
                .extra_letter_spacing(0.5)
                .color(color),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            compact_label(ui, RichText::new(detail).size(11.).color(color));
        });
    });
}

fn field(
    table: &mut InspectorTable<2>,
    ui: &mut egui::Ui,
    key: &'static str,
    label: &str,
    contents: impl FnOnce(&mut egui::Ui),
) {
    let mut contents = Some(contents);
    table.row(ui, key, |column, ui| {
        if column == 0 {
            ui.text_label(
                RichText::new(label)
                    .size(13.)
                    .color(PartsTextColors::for_ui(ui).muted),
            );
        } else {
            ui.spacing_mut().interact_size.y = 32.;
            contents.take().unwrap()(ui);
        }
    });
}

fn segments<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    choices: &[(T, String)],
    current: Option<T>,
) -> Option<T> {
    let mut picked = None;
    crate::theme::segment_group(ui, |ui| {
        let columns = choices.len().min(4);
        let spacing = ui.spacing().item_spacing.x;
        let available = ui.available_width();
        let width = ((available - spacing * (columns - 1) as f32) / columns as f32).floor();
        for (index, (value, name)) in choices.iter().enumerate() {
            let width = if index % columns == columns - 1 {
                available - (width + spacing) * (columns - 1) as f32
            } else {
                width
            };
            if ui
                .add_sized(
                    [width, 26.],
                    egui::Button::new(name)
                        .selected(current == Some(*value))
                        .wrap(),
                )
                .clicked()
            {
                picked = Some(*value);
            }
        }
    });
    picked
}

impl BenchUpApp {
    pub(super) fn active_material_brush(&self) -> Option<MaterialId> {
        let brush = self.material_brush?;
        (self.doc.display.face_style == FaceStyle::Materials
            && self.doc.project_id == Some(brush.project)
            && self.doc.model.stock_materials.contains_key(&brush.material))
        .then_some(brush.material)
    }

    pub(super) fn paint_stock_material(&mut self, ray: benchup_core::Ray, ctx: &egui::Context) {
        let Some(material) = self.active_material_brush() else {
            self.say(ctx, tr!("design.choose_brush"));
            return;
        };
        self.prepare_picking();
        let model = &self.doc.model;
        let target = self
            .picking_cache
            .nearest(&self.face_cache, &self.entity_cache, ray, false)
            .and_then(|(face, _, _)| self.entity_cache.get(face).context)
            .filter(|id| model.objects.contains_key(id));
        if let Some(part) = target {
            if model.selection_locked(&BTreeSet::from([part])) {
                self.say(ctx, tr!("app.locked"));
            } else {
                self.assign_design_material(&[part], Some(material), ctx);
            }
        } else {
            self.say(ctx, tr!("design.brush_instructions"));
        }
    }

    fn assign_design_material(
        &mut self,
        objects: &[u64],
        material: Option<MaterialId>,
        ctx: &egui::Context,
    ) {
        let before = self.doc.model.clone();
        if let Some(id) = material
            && let Some(stock) = self
                .general_settings
                .stock
                .wood
                .iter()
                .find(|stock| stock.id == id)
        {
            self.doc
                .model
                .stock_materials
                .insert(id, stock.definition());
        }
        for id in objects {
            let object = self.doc.model.objects.get_mut(id).unwrap();
            object.stock_material_id = material;
            object.stock_material = None;
        }
        if material.is_some() && self.doc.project_id.is_none() && self.doc.model != before {
            self.doc.project_id = Some(MaterialId::new_v4());
        }
        self.finish_edit(tr!("app.assign_stock_material"), before, ctx);
        ctx.request_repaint();
    }

    pub(super) fn project_materials_menu(&mut self, ui: &mut egui::Ui) {
        let editable = self.shared_edit_allowed(ui.ctx()) && self.history_preview.is_none();
        let key = "materials/add_catalog";
        let scroll = sidebar::restored_scroll_area(
            ui,
            key,
            egui::ScrollArea::vertical().id_salt(key).max_height(220.),
        )
        .show(ui, |ui| {
            self.general_settings
                .stock
                .wood
                .iter()
                .filter(|stock| !self.doc.model.stock_materials.contains_key(&stock.id))
                .find_map(|stock| {
                    let name = tr!(
                        "stock_settings.mm",
                        stock.name,
                        stock.thickness_mm,
                        stock.width_mm,
                        stock.length_mm
                    );
                    ui.add_enabled(editable, egui::Button::new(name).wrap())
                        .clicked()
                        .then_some(stock.id)
                })
        });
        sidebar::remember_scroll(ui.ctx(), key, scroll.state.clamped_offset());
        if let Some(id) = scroll.inner {
            self.assign_design_material(&[], Some(id), ui.ctx());
            sidebar::set_section_open(ui.ctx(), "materials", true);
            ui.close();
        }
        if ui.button(tr!("stock_settings.add_wood_stock")).clicked() {
            self.general_settings
                .stock
                .wood
                .push(stock_settings::Stock::default());
            self.open_material_settings(ui);
        }
        if ui
            .button(tr!("inspector_docking.settings"))
            .on_hover_text(tr!(
                "inspector_docking.manage_available_stock_materials_sizes_and_prices"
            ))
            .clicked()
        {
            self.open_material_settings(ui);
        }
    }

    fn open_material_settings(&mut self, ui: &mut egui::Ui) {
        self.general_settings.section = settings::Section::StockPricing;
        sidebar::set_section_open(ui.ctx(), "settings/stock/wood", true);
        self.settings_open = true;
        ui.close();
    }

    pub(super) fn materials_contents(&mut self, ui: &mut egui::Ui) {
        let revision = self.document_revision(ui.ctx());
        let layout = self.project.cutting_plan_layout;
        self.materials_cache
            .update(&self.doc.model, revision, layout);
        let rows = material_rows(
            &self.doc.model,
            &self.general_settings.stock,
            &self.materials_cache.requirements,
        );
        self.material_palette(ui, &rows);
        ui.add_space(8.);
        ui.separator();
        self.material_selection(ui, revision);
        ui.add_space(8.);
        ui.separator();
        self.material_estimate(ui, &rows);
        if self
            .selected
            .iter()
            .any(|id| self.doc.model.objects.contains_key(id))
        {
            sidebar::inspector_section(
                ui,
                tr!("design.treatment_details"),
                "materials/treatment_details",
                false,
                |ui| {
                    ui.add_enabled_ui(self.history_preview.is_none(), |ui| {
                        self.surface_treatment_info(ui)
                    });
                },
            );
        }
    }

    fn material_palette(
        &mut self,
        ui: &mut egui::Ui,
        rows: &BTreeMap<(String, WoodType), MaterialRow>,
    ) {
        let colors = Palette::for_ui(ui);
        let secondary = PartsTextColors::for_ui(ui).muted;
        let active = (self.tool == Tool::Paint && self.paint_target == PaintTarget::Material)
            .then(|| self.active_material_brush())
            .flatten();
        let chosen = self.active_material_brush().or_else(|| {
            self.selected_part_id()
                .and_then(|id| inherited_material(&self.doc.model, id).0)
        });
        let editable = self.shared_edit_allowed(ui.ctx()) && self.history_preview.is_none();
        let mut table = InspectorTable::new(
            ui.available_width(),
            [Column::fixed(52.), Column::flex(0.68), Column::flex(0.32)],
        )
        .cell_padding(7.);
        if rows.is_empty() {
            ui.text_weak(tr!("design.no_project_materials"));
        }
        for (key, material) in rows {
            let (name, _) = key;
            let selected = material.variants.iter().any(|&(id, _)| Some(id) == active);
            let id = material
                .variants
                .iter()
                .find(|&&(id, _)| Some(id) == chosen)
                .or_else(|| material.variants.iter().min_by_key(|(_, size)| size[0]))
                .map(|&(id, _)| id);
            let background = ui.painter().add(egui::Shape::Noop);
            let row = table.row(ui, key, |column, ui| match column {
                0 => swatch(ui, material.color, material.grain),
                1 => {
                    ui.spacing_mut().item_spacing.y = 0.;
                    ui.horizontal(|ui| {
                        if selected {
                            // Reserve space for the badge so names can elide independently.
                            let badge = tr!("design.brush");
                            let text_width = ui
                                .painter()
                                .layout_no_wrap(
                                    badge.into(),
                                    FontId::proportional(10.),
                                    colors.paper,
                                )
                                .size()
                                .x
                                + 11.;
                            let name_width =
                                (ui.available_width() - text_width - ui.spacing().item_spacing.x)
                                    .max(0.);
                            ui.allocate_ui_with_layout(
                                egui::vec2(name_width, 16.),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| compact_label(ui, RichText::new(name).size(13.)),
                            );
                            egui::Frame::NONE
                                .fill(colors.accent)
                                .corner_radius(7)
                                .inner_margin(egui::Margin::symmetric(5, 0))
                                .show(ui, |ui| {
                                    ui.text_label(
                                        RichText::new(badge).size(10.).color(colors.paper),
                                    );
                                });
                        } else {
                            compact_label(ui, RichText::new(name).size(13.));
                        }
                    });
                    compact_label(
                        ui,
                        RichText::new(stock_description(material, &self.general_settings.stock))
                            .size(11.)
                            .color(secondary),
                    );
                }
                _ => {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        compact_label(
                            ui,
                            RichText::new(tr!("design.part_count", count = material.usage.parts))
                                .strong()
                                .size(13.),
                        );
                        let amount = if material.usage.parts == 0 {
                            tr!("design.unused").into()
                        } else {
                            material_quantity(material)
                        };
                        compact_label(ui, RichText::new(amount).size(12.).color(secondary));
                    });
                }
            });
            let response = ui.interact(
                row,
                ui.make_persistent_id(("material_brush", key)),
                if editable && id.is_some() {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::RadioButton,
                    editable && id.is_some(),
                    selected,
                    name,
                )
            });
            if selected || response.hovered() && editable && id.is_some() || response.has_focus() {
                ui.painter().set(
                    background,
                    egui::Shape::rect_filled(
                        row.expand2(egui::vec2(0., 3.)),
                        9,
                        if selected {
                            colors.selected
                        } else {
                            colors.hovered
                        },
                    ),
                );
            }
            if let Some(id) = id
                && response.on_hover_text(tr!("design.use_as_brush")).clicked()
                && let Some(project) = self.doc.project_id
            {
                self.material_brush = Some(Brush {
                    project,
                    material: id,
                });
                self.paint_target = PaintTarget::Material;
                self.set_tool(if selected { Tool::Select } else { Tool::Paint });
            }
            ui.add_space(9.);
        }
    }

    fn material_estimate(
        &self,
        ui: &mut egui::Ui,
        rows: &BTreeMap<(String, WoodType), MaterialRow>,
    ) {
        let catalog = &self.general_settings.stock;
        let colors = PartsTextColors::for_ui(ui);
        caption(
            ui,
            tr!("design.material_estimate"),
            tr!("design.including_waste"),
        );
        let total: f64 = rows.values().map(|row| row.usage.cost).sum();
        if total > 0. {
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 6.), Sense::hover());
            let painter = ui.painter().with_clip_rect(rect);
            let mut x = rect.left();
            for row in rows.values().filter(|row| row.usage.cost > 0.) {
                let width = rect.width() * (row.usage.cost / total) as f32;
                painter.rect_filled(
                    Rect::from_min_size(
                        egui::pos2(x, rect.top()),
                        egui::vec2(width, rect.height()),
                    ),
                    3,
                    row.color,
                );
                x += width;
            }
            ui.add_space(4.);
        }
        let mut table = InspectorTable::new(
            ui.available_width(),
            [Column::flex(0.52), Column::flex(0.48)],
        );
        for ((name, kind), row) in rows.iter().filter(|(_, row)| row.usage.parts > 0) {
            table.row(ui, ("material_cost", name, kind), |column, ui| {
                if column == 0 {
                    ui.horizontal(|ui| {
                        let (swatch, _) = ui.allocate_exact_size(Vec2::splat(8.), Sense::hover());
                        ui.painter().rect_filled(swatch, 2, row.color);
                        compact_label(ui, RichText::new(name).color(colors.muted));
                    });
                } else {
                    let cost = if row.usage.pieces == row.usage.unpriced && row.usage.unpriced > 0 {
                        tr!("time_estimates.unavailable").into()
                    } else {
                        money(catalog, row.usage.cost)
                    };
                    ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                        compact_label(
                            ui,
                            RichText::new(format!("{} · {cost}", material_quantity(row))).strong(),
                        );
                    });
                }
            });
        }
        ui.separator();
        table.row(ui, "material_cost_total", |column, ui| {
            if column == 0 {
                ui.text_label(RichText::new(tr!("design.estimated_cost")).color(colors.muted));
            } else {
                ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                    ui.text_strong(money(catalog, total));
                });
            }
        });
        let accent = Palette::for_ui(ui).accent;
        let unpriced = rows.values().map(|row| row.usage.unpriced).sum::<usize>();
        let excluded = rows.values().map(|row| row.usage.excluded).sum::<usize>();
        if self.materials_cache.unassigned > 0 {
            ui.text_label(
                RichText::new(tr!(
                    "design.unassigned_parts",
                    count = self.materials_cache.unassigned
                ))
                .size(12.)
                .color(accent),
            );
        }
        if self.materials_cache.skipped > 0 {
            ui.text_label(
                RichText::new(tr!(
                    "time_estimates.assigned_items_omitted",
                    count = self.materials_cache.skipped
                ))
                .size(12.)
                .color(accent),
            );
        }
        if excluded > 0 {
            ui.text_label(
                RichText::new(tr!(
                    "time_estimates.some_cuts_need_larger_stock_their_cost_is"
                ))
                .size(12.)
                .color(accent),
            );
        }
        if unpriced > 0 {
            ui.text_label(
                RichText::new(tr!(
                    "time_estimates.stock_pieces_without_price",
                    count = unpriced
                ))
                .size(12.)
                .color(accent),
            );
        }
    }
}

fn inherited_material(model: &Model, id: u64) -> (Option<MaterialId>, Option<&StockMaterial>) {
    let object = &model.objects[&id];
    if object.stock_material_id.is_some() || object.stock_material.is_some() {
        return (
            object.stock_material_id,
            model.object_stock_material(object),
        );
    }
    let mut current = model.parent(id);
    while let Some(parent) = current {
        let object = &model.objects[&parent];
        if let Some(material) = model.object_stock_material(object) {
            return (object.stock_material_id, Some(material));
        }
        current = model.parent(parent);
    }
    (None, None)
}

fn common<T: Copy + PartialEq>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let first = values.next()?;
    values.all(|value| value == first).then_some(first)
}

fn part_name(object: &benchup_core::Object) -> String {
    if object.name.trim().is_empty() {
        tr!("outliner.entity_number", id = object.id)
    } else {
        object.name.clone()
    }
}

fn stock_choices(
    catalog: &StockCatalog,
    project: &BTreeMap<MaterialId, StockMaterial>,
    name: &str,
    kind: WoodType,
) -> Vec<(MaterialId, String)> {
    let mut sizes: Vec<_> = catalog
        .wood
        .iter()
        .filter(|stock| stock.name == name && stock.wood_type == kind)
        .map(|stock| (stock.id, stock.definition().dimensions))
        .collect();
    if kind == WoodType::Unspecified {
        sizes.extend(
            project
                .iter()
                .filter(|(id, material)| {
                    material.name == name && !catalog.wood.iter().any(|stock| stock.id == **id)
                })
                .map(|(&id, material)| (id, material.dimensions)),
        );
    }
    sizes.sort_unstable_by_key(|&(id, dimensions)| (dimensions, id));
    sizes
        .iter()
        .map(|&(id, dimensions)| {
            let [thickness, width, length] = dimensions.map(|value| value as f64 / 10_000.);
            let label = if sizes
                .iter()
                .filter(|(_, size)| size[0] == dimensions[0])
                .count()
                > 1
            {
                [thickness, width, length]
                    .map(|value| stock_length(value, catalog.units))
                    .join(" × ")
            } else {
                stock_length(thickness, catalog.units)
            };
            (id, label)
        })
        .collect()
}

fn grit_enabled(settings: &surface_treatment::Settings, grit: u32) -> bool {
    settings
        .sanding_grits
        .iter()
        .zip(&settings.sanding)
        .any(|(&value, step)| value == grit && step.enabled)
}

fn set_grit(settings: &mut surface_treatment::Settings, grit: u32, enabled: bool) {
    settings.sanitize();
    let mut found = false;
    for (&value, step) in settings.sanding_grits.iter().zip(&mut settings.sanding) {
        if value == grit {
            step.enabled = enabled;
            found = true;
        }
    }
    if enabled && !found {
        let index = settings
            .sanding_grits
            .iter()
            .position(|&value| value > grit)
            .unwrap_or(settings.sanding_grits.len());
        settings.sanding_grits.insert(index, grit);
        settings.sanding.insert(
            index,
            surface_treatment::Step {
                enabled,
                ..Default::default()
            },
        );
        settings.sanding_after_varnish.insert(index, false);
    }
}

enum TreatmentEdit {
    Sand(u32, bool),
    Finish(Option<MaterialId>),
    Coats(u32),
}

impl BenchUpApp {
    fn material_selection(&mut self, ui: &mut egui::Ui, revision: u64) {
        let objects: Vec<_> = self
            .selected
            .iter()
            .copied()
            .filter(|id| self.doc.model.objects.contains_key(id))
            .collect();
        let Some(&first) = objects.first() else {
            caption(ui, tr!("selection_toolbar.selection"), "");
            ui.text_weak(tr!("design.select_parts_for_materials"));
            return;
        };
        let identical = self.identical_material_targets(revision, &objects);
        let model = &self.doc.model;
        let stock_unit = self.general_settings.stock.units;
        let editable = self.selected_part_edit_allowed(ui.ctx())
            && objects.iter().all(|&id| !model.is_hidden(id));
        let name = &model.objects[&first].name;
        let shared_name = objects.iter().all(|id| model.objects[id].name == *name);
        let name = if objects.len() == 1 {
            part_name(&model.objects[&first])
        } else if shared_name && !name.trim().is_empty() {
            format!("{name} × {}", objects.len())
        } else {
            tr!("design.part_count", count = objects.len())
        };
        let sizes: Vec<_> = objects
            .iter()
            .map(|&id| self.outliner_cache.part_size(model, revision, id))
            .collect();
        let lengths = common(sizes.iter().map(|size| size.map(|size| size.lengths()))).flatten();
        let size = lengths
            .map(|lengths| {
                lengths
                    .map(|value| stock_length(value, stock_unit))
                    .join(" × ")
            })
            .unwrap_or_default();
        caption(ui, tr!("selection_toolbar.selection"), &size);
        ui.add(crate::natural_text::Label::new(RichText::new(name).size(16.).strong()).truncate());
        if model.selection_locked(&self.selected) {
            ui.text_label(RichText::new(tr!("app.locked")).color(Palette::for_ui(ui).accent));
        }

        let assignments: Vec<_> = objects
            .iter()
            .map(|&id| inherited_material(model, id))
            .collect();
        let assigned = common(assignments.iter().copied());
        let current_id = assigned.and_then(|(id, _)| id);
        let material_label = match assigned {
            Some((_, Some(material))) => material.name.as_str(),
            Some((Some(_), None)) => tr!("app.missing_material"),
            Some((None, None)) => tr!("app.unassigned"),
            None => tr!("app.mixed"),
        };
        let catalog = &self.general_settings.stock;
        let stock_family = common(assignments.iter().map(|&(id, material)| {
            material.map(|material| {
                let kind = catalog
                    .wood
                    .iter()
                    .find(|stock| Some(stock.id) == id)
                    .map_or(WoodType::Unspecified, |stock| stock.wood_type);
                (material.name.as_str(), kind)
            })
        }))
        .flatten();
        let stock_options = stock_family.map_or_else(Vec::new, |(name, kind)| {
            stock_choices(catalog, &model.stock_materials, name, kind)
        });
        let grain = common(objects.iter().zip(&sizes).map(|(&id, size)| {
            let size = (*size)?;
            let grain = std::iter::successors(Some(id), |id| model.parent(*id))
                .find_map(|id| model.objects[&id].world_grain_axis());
            grain.map_or(Some(0), |grain| {
                (0..2).find(|&index| grain.dot(size.basis.col(size.order[index])).abs() > 1. - 1e-8)
            })
        }))
        .flatten();

        let treatments: Vec<_> = objects
            .iter()
            .map(|id| {
                model.objects[id]
                    .surface_treatment_override()
                    .unwrap_or(&self.time_estimates)
            })
            .collect();
        let finish = common(treatments.iter().map(|settings| {
            settings
                .varnish
                .enabled
                .then_some(settings.varnish.product_id)
                .flatten()
        }));
        let coats = common(
            treatments
                .iter()
                .map(|settings| settings.varnish.enabled.then_some(settings.varnish.coats)),
        )
        .flatten();
        let mut grits = BTreeSet::from([80, 120, 150, 180, 240, 320]);
        for settings in &treatments {
            grits.extend(
                settings
                    .sanding_grits
                    .iter()
                    .zip(&settings.sanding)
                    .filter_map(|(&grit, step)| (step.enabled || grit != 220).then_some(grit)),
            );
        }
        let mut assignment = None;
        let mut grain_edit = None;
        let mut treatment_edit = None;
        let mut apply_identical = false;
        ui.add_enabled_ui(editable, |ui| {
            ui.spacing_mut().item_spacing.y = 8.;
            let mut table = InspectorTable::new(
                ui.available_width(),
                [Column::flex(0.32), Column::flex(0.68)],
            );
            field(
                &mut table,
                ui,
                "material",
                tr!("cutting_view.material"),
                |ui| {
                    let mut choice = current_id;
                    if stock_settings::material_selector(
                        ui,
                        material_label,
                        None,
                        &mut choice,
                        &catalog.wood,
                        &model.stock_materials,
                        &mut self.stock_material_filter,
                    )
                    .inner
                    {
                        assignment = Some(choice);
                    }
                },
            );
            let stock_label = tr!("design.stock_in_unit", unit = stock_unit.symbol());
            field(&mut table, ui, "stock", &stock_label, |ui| {
                if stock_options.is_empty() {
                    let label = match assigned {
                        Some((_, Some(material))) => {
                            stock_length(material.dimensions[0] as f64 / 10_000., stock_unit)
                        }
                        None => tr!("app.mixed").into(),
                        _ => tr!("design.choose_material_first").into(),
                    };
                    ui.text_weak(label);
                } else if let Some(stock) = segments(ui, &stock_options, current_id)
                    && current_id != Some(stock)
                {
                    assignment = Some(Some(stock));
                }
            });
            field(&mut table, ui, "grain", tr!("design.grain"), |ui| {
                ui.add_enabled_ui(sizes.iter().all(Option::is_some), |ui| {
                    grain_edit = segments(
                        ui,
                        &[
                            (0, tr!("design.grain_along_length").into()),
                            (1, tr!("design.grain_across").into()),
                        ],
                        grain,
                    );
                });
            });
            field(
                &mut table,
                ui,
                "sanding",
                tr!("time_estimates.sanding"),
                |ui| {
                    let colors = Palette::for_ui(ui);
                    let border = ControlPalette::for_ui(ui).border;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(4., 4.);
                        ui.spacing_mut().interact_size.y = 26.;
                        for grit in grits {
                            let selected = treatments
                                .iter()
                                .all(|settings| grit_enabled(settings, grit));
                            let button = egui::Button::new(
                                RichText::new(grit.to_string())
                                    .size(12.)
                                    .color(if selected { colors.surface } else { colors.ink }),
                            )
                            .fill(if selected { colors.ink } else { colors.surface })
                            .stroke(Stroke::new(1., if selected { colors.ink } else { border }))
                            .corner_radius(13)
                            .min_size(egui::vec2(if grit < 100 { 36. } else { 42. }, 26.));
                            let response = ui.add(button);
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::Role::CheckBox,
                                    ui.is_enabled(),
                                    selected,
                                    grit.to_string(),
                                )
                            });
                            if response.clicked() {
                                treatment_edit = Some(TreatmentEdit::Sand(grit, !selected));
                            }
                        }
                    });
                },
            );
            field(&mut table, ui, "finish", tr!("design.finish"), |ui| {
                let mut product = finish.flatten();
                let key = "entity/treatment/quick_finish";
                if finish_settings::selector_with_label(
                    ui,
                    key,
                    &mut product,
                    &catalog.finishes,
                    self.finish_product_filters.entry(key.into()).or_default(),
                    finish.is_none().then(|| tr!("app.mixed")),
                )
                .changed()
                {
                    treatment_edit = Some(TreatmentEdit::Finish(product));
                }
            });
            field(&mut table, ui, "coats", tr!("time_estimates.coats"), |ui| {
                let mut choices = vec![(1, "1".into()), (2, "2".into()), (3, "3".into())];
                if let Some(coats) = coats.filter(|&coats| coats > 3) {
                    choices.push((coats, coats.to_string()));
                }
                if let Some(coats) = segments(ui, &choices, coats) {
                    treatment_edit = Some(TreatmentEdit::Coats(coats));
                }
            });
            let label = if identical.is_empty() {
                tr!("design.identical_included")
            } else {
                tr!("design.apply_to_identical")
            };
            let color = Palette::for_ui(ui).ink;
            let icon = egui::Atom::paint(Vec2::splat(14.), move |ui, args| {
                icons::sized_line_icon(ui.painter(), args.rect.center(), "copy", color, 14.);
            });
            apply_identical = ui
                .add_enabled(
                    !identical.is_empty(),
                    egui::Button::new((icon, label))
                        .wrap()
                        .corner_radius(8)
                        .min_size(egui::vec2(ui.available_width(), 32.)),
                )
                .clicked();
        });
        if let Some(id) = assignment {
            self.assign_design_material(&objects, id, ui.ctx());
        }
        if let Some(index) = grain_edit {
            let before = self.doc.model.clone();
            let mut definitions = BTreeSet::new();
            for (&id, size) in objects.iter().zip(&sizes) {
                if let ObjectKind::Component { definition } = self.doc.model.objects[&id].kind
                    && !definitions.insert(definition)
                {
                    continue;
                }
                let size = size.unwrap();
                if let Err(message) = self
                    .doc
                    .model
                    .set_grain_direction(id, Some(size.basis.col(size.order[index])))
                {
                    self.doc.model = before;
                    self.say(ui.ctx(), message);
                    return;
                }
            }
            self.finish_edit(tr!("grain_direction.assign"), before, ui.ctx());
        }
        if let Some(edit) = treatment_edit {
            let before = self.doc.model.clone();
            for id in objects {
                let object = self.doc.model.objects.get_mut(&id).unwrap();
                let mut settings = object
                    .surface_treatment_override()
                    .unwrap_or(&self.time_estimates)
                    .clone();
                match edit {
                    TreatmentEdit::Sand(grit, enabled) => set_grit(&mut settings, grit, enabled),
                    TreatmentEdit::Finish(id) => {
                        settings.varnish.enabled = id.is_some();
                        settings.varnish.product_id = id;
                    }
                    TreatmentEdit::Coats(coats) => {
                        settings.varnish.enabled = true;
                        settings.varnish.coats = coats;
                    }
                }
                if &settings
                    != object
                        .surface_treatment_override()
                        .unwrap_or(&self.time_estimates)
                {
                    object.surface_treatment = settings;
                    object.surface_treatment_customized = true;
                }
            }
            self.finish_edit(
                tr!("time_estimates.change_sanding_and_finishing"),
                before,
                ui.ctx(),
            );
        }
        if apply_identical {
            self.apply_materials_to_identical(identical, ui.ctx());
        }
    }

    fn identical_material_targets(
        &mut self,
        revision: u64,
        selected: &[u64],
    ) -> BTreeMap<u64, u64> {
        let mut targets = BTreeMap::new();
        let model = &self.doc.model;
        for &source in selected {
            for &target in self.outliner_cache.identical_parts(model, revision, source) {
                if !self.selected.contains(&target)
                    && model.entity_in_context(target) == Some(target)
                    && !model.is_hidden(target)
                    && !model.selection_locked(&BTreeSet::from([target]))
                {
                    targets.entry(target).or_insert(source);
                }
            }
        }
        targets
    }

    fn apply_materials_to_identical(&mut self, targets: BTreeMap<u64, u64>, ctx: &egui::Context) {
        let before = self.doc.model.clone();
        for (&target, &source) in &targets {
            let origin = &before.objects[&source];
            let (material, legacy) = inherited_material(&before, source);
            let part = self.doc.model.objects.get_mut(&target).unwrap();
            part.stock_material_id = material;
            part.stock_material = if material.is_none() {
                legacy.cloned()
            } else {
                None
            };
            part.surface_treatment.clone_from(&origin.surface_treatment);
            part.surface_treatment_customized = origin.surface_treatment_customized;
            if let Some(axis) = origin.grain_axis() {
                let direction = part.transform.unwrap_or_default().linear() * axis;
                if let Err(message) = self.doc.model.set_grain_direction(target, Some(direction)) {
                    self.doc.model = before;
                    self.say(ctx, message);
                    return;
                }
            } else if let Err(message) = self.doc.model.set_grain_direction(target, None) {
                self.doc.model = before;
                self.say(ctx, message);
                return;
            }
        }
        self.finish_edit(tr!("design.apply_to_identical"), before, ctx);
        self.selected.extend(targets.into_keys());
        self.hover = None;
    }
}
