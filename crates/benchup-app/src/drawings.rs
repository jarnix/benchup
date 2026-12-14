//! Project-owned assembly and part sheets. Preview and print use the same
//! offscreen GPU scene, orthographic cameras and physical paper composition.
use super::*;
use crate::{
    project_files,
    screenshots::{self, Format, Paper, Settings},
};
use benchup_core::{DrawingSet, DrawingSheet};
use screenshot_dialog::Capture;
use sidebar::{DockSection, InspectorSide, SectionContents};

const VIEWS: [usize; 4] = [1, 2, 5, 7];

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    paper: Paper,
    landscape: bool,
    current: usize,
    zoom: u16,
    filter: String,
    units: Option<benchup_core::LengthUnit>,
    fraction: benchup_core::LengthFormat,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            paper: Paper::A3,
            landscape: true,
            current: 0,
            zoom: 100,
            filter: String::new(),
            units: None,
            fraction: Default::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) enum Section {
    Sheets,
    Views,
    Set,
}
impl DockSection for Section {
    type Visibility = ();
    const SECTIONS: &'static [Self] = &[Self::Sheets, Self::Views, Self::Set];
    const ID_SALT: &'static str = "drawings";
    fn index(self) -> usize {
        self as usize
    }
    fn key(self) -> &'static str {
        match self {
            Self::Sheets => "drawings_sheets",
            Self::Views => "drawings_views",
            Self::Set => "drawings_set",
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Sheets => tr!("cutting_view.sheets"),
            Self::Views => tr!("screenshot_dialog.views"),
            Self::Set => tr!("drawings.set"),
        }
    }
    fn default_open(self) -> bool {
        true
    }
    fn default_side(self) -> InspectorSide {
        if self == Self::Sheets {
            InspectorSide::Left
        } else {
            InspectorSide::Right
        }
    }
    fn scroll_key(side: InspectorSide) -> &'static str {
        match side {
            InspectorSide::Left => "drawings/left",
            InspectorSide::Right => "drawings/right",
        }
    }
}

#[derive(PartialEq)]
struct PreviewKey {
    revision: u64,
    sheet: DrawingSheet,
    settings: Settings,
    display: benchup_core::DisplaySettings,
    name: String,
    language: benchup_core::i18n::Language,
    units: benchup_core::UnitSettings,
}

#[derive(Default)]
pub(super) struct State {
    pub preferences: Preferences,
    geometry: Option<(u64, std::sync::Arc<Model>)>,
    key: Option<PreviewKey>,
    preview: Option<egui::TextureHandle>,
    capture: Option<Capture>,
    error: Option<String>,
    export: Option<Export>,
}
impl State {
    pub(super) fn export_progress(&self) -> Option<(usize, usize)> {
        self.export
            .as_ref()
            .map(|job| (job.pages.len() + 1, job.sheets.len()))
    }
    pub(super) fn reset_document(&mut self) {
        self.geometry = None;
        self.clear_preview();
    }
    fn clear_preview(&mut self) {
        self.key = None;
        self.preview = None;
        self.capture = None;
        self.error = None;
    }
}

fn title<'a>(sheet: &DrawingSheet, model: &'a Model) -> &'a str {
    if sheet.exploded {
        return tr!("drawings.exploded");
    }
    match sheet.object {
        None => tr!("drawings.assembly"),
        Some(id) => model
            .objects
            .get(&id)
            .map_or(tr!("drawings.missing"), |o| o.name.as_str()),
    }
}
fn settings(sheet: &DrawingSheet, prefs: &Preferences) -> Settings {
    let mut views = [false; 8];
    for (view, on) in VIEWS.into_iter().zip(sheet.views) {
        views[view] = on;
    }
    Settings {
        views,
        paper: prefs.paper,
        landscape: prefs.landscape,
        combined: true,
        format: Format::Pdf,
        dpi: 150,
    }
}
fn caption(
    sheet: &DrawingSheet,
    model: &Model,
    set: &DrawingSet,
    index: usize,
    total: usize,
) -> String {
    let mut fields = vec![format!("{index} / {total}"), title(sheet, model).to_owned()];
    if let Some(material) = sheet
        .object
        .and_then(|id| model.objects.get(&id))
        .and_then(|o| model.object_stock_material(o))
    {
        fields.push(material.name.clone());
    }
    if let Some(scale) = sheet.scale {
        fields.push(format!("1:{scale}"));
    }
    for (label, value) in [
        (tr!("drawings.designer"), &set.designer),
        (tr!("drawings.client"), &set.client),
        (tr!("drawings.revision"), &set.revision),
    ] {
        if !value.trim().is_empty() {
            fields.push(format!("{label}  {value}"));
        }
    }
    fields.join("   ·   ")
}

struct Sections<'a> {
    doc: &'a mut Document,
    prefs: &'a mut Preferences,
    export: bool,
    gpu: bool,
    error: Option<String>,
}
impl SectionContents<Section> for Sections<'_> {
    fn section_contents(&mut self, ui: &mut egui::Ui, section: Section, _: bool) {
        workshop_controls::controls(ui);
        let model = &self.doc.model;
        let set = &mut self.doc.drawings;
        match section {
            Section::Sheets => {
                for (i, sheet) in set.sheets.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut sheet.included, "")
                            .on_hover_text(tr!("drawings.include"));
                        let layout = VIEWS
                            .iter()
                            .zip(sheet.views)
                            .filter(|(_, active)| *active)
                            .map(|(view, _)| screenshots::view_labels()[*view])
                            .collect::<Vec<_>>()
                            .join(" · ");
                        if workshop_controls::list_row(
                            ui,
                            &format!("{:02}", i + 1),
                            title(sheet, model),
                            &layout,
                            self.prefs.current == i,
                        )
                        .clicked()
                        {
                            self.prefs.current = i;
                        }
                    });
                }
                ui.menu_button(tr!("drawings.add"), |ui| {
                    if ui
                        .add_enabled(
                            model.objects.len() >= 2,
                            egui::Button::new(tr!("drawings.exploded")),
                        )
                        .clicked()
                    {
                        set.sheets.push(DrawingSheet {
                            exploded: true,
                            views: [false, false, false, true],
                            dimensions: false,
                            ..Default::default()
                        });
                        self.prefs.current = set.sheets.len() - 1;
                        ui.close();
                    }
                    if model.objects.is_empty() {
                        ui.label(tr!("drawings.no_parts"));
                    }
                    if ui.button(tr!("drawings.from_cut_list")).clicked() {
                        match crate::cutting_plan::CuttingPlan::collect_assigned(
                            model,
                            &BTreeSet::new(),
                            Default::default(),
                        ) {
                            Ok(plan) => {
                                let mut existing: BTreeSet<_> =
                                    set.sheets.iter().filter_map(|s| s.object).collect();
                                for id in plan
                                    .groups
                                    .iter()
                                    .flat_map(|g| g.objects.iter().flatten())
                                    .copied()
                                {
                                    if existing.insert(id) {
                                        set.sheets.push(DrawingSheet {
                                            object: Some(id),
                                            ..Default::default()
                                        });
                                    }
                                }
                            }
                            Err(e) => self.error = Some(e),
                        }
                        ui.close();
                    }
                    ui.separator();
                    ui.add(
                        egui::TextEdit::singleline(&mut self.prefs.filter)
                            .hint_text(tr!("outliner.search_objects")),
                    );
                    let term = self.prefs.filter.to_lowercase();
                    let area = sidebar::restored_scroll_area(
                        ui,
                        "drawings/parts",
                        egui::ScrollArea::vertical()
                            .id_salt("drawings/parts")
                            .max_height(300.),
                    );
                    let output =
                        area.show(ui, |ui| {
                            for obj in model.objects.values().filter(|o| {
                                term.is_empty() || o.name.to_lowercase().contains(&term)
                            }) {
                                if ui.button(&obj.name).clicked() {
                                    set.sheets.push(DrawingSheet {
                                        object: Some(obj.id),
                                        ..Default::default()
                                    });
                                    self.prefs.current = set.sheets.len() - 1;
                                    ui.close();
                                }
                            }
                        });
                    sidebar::remember_scroll(
                        ui.ctx(),
                        "drawings/parts",
                        output.state.clamped_offset(),
                    );
                });
                if set
                    .sheets
                    .get(self.prefs.current)
                    .is_some_and(|s| s.object.is_some() || s.exploded)
                    && ui.button(tr!("common.remove")).clicked()
                {
                    set.sheets.remove(self.prefs.current);
                    if set.sheets.is_empty() {
                        set.sheets.push(Default::default());
                    }
                    self.prefs.current = self.prefs.current.saturating_sub(1);
                }
            }
            Section::Views => {
                if let Some(sheet) = set.sheets.get_mut(self.prefs.current) {
                    use crate::inspector_table::{Column, InspectorTable};
                    let mut table =
                        InspectorTable::new(ui.available_width(), [Column::flex(1.); 2]);
                    for row in 0..2 {
                        table.row(ui, ("projection", row), |col, ui| {
                            let index = row * 2 + col;
                            ui.checkbox(
                                &mut sheet.views[index],
                                screenshots::view_labels()[VIEWS[index]],
                            );
                        });
                    }
                    ui.separator();
                    crate::inspector_table::inspector_field(
                        ui,
                        "drawings/scale",
                        tr!("tools.scale"),
                        |ui| {
                            crate::theme::select_box("drawings/scale")
                                .width(ui.available_width())
                                .selected_text(sheet.scale.map_or_else(
                                    || tr!("drawings.fit").to_owned(),
                                    |n| format!("1:{n}"),
                                ))
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut sheet.scale,
                                        None,
                                        tr!("drawings.fit"),
                                    );
                                    for n in [1, 2, 5, 10, 20, 50, 100] {
                                        ui.selectable_value(
                                            &mut sheet.scale,
                                            Some(n),
                                            format!("1:{n}"),
                                        );
                                    }
                                })
                                .response
                        },
                    );
                    if !sheet.exploded {
                        ui.checkbox(&mut sheet.dimensions, tr!("sidebar.dimensions"));
                    }
                    ui.checkbox(&mut sheet.back_edges, tr!("sidebar.back_edges"));
                }
            }
            Section::Set => {
                crate::inspector_table::inspector_field(
                    ui,
                    "drawings/paper",
                    tr!("screenshot_dialog.paper_size"),
                    |ui| {
                        crate::theme::select_box("drawings/paper")
                            .width(ui.available_width())
                            .selected_text(self.prefs.paper.label())
                            .show_ui(ui, |ui| {
                                for paper in Paper::ALL {
                                    ui.selectable_value(
                                        &mut self.prefs.paper,
                                        paper,
                                        paper.label(),
                                    );
                                }
                            })
                            .response
                    },
                );
                workshop_controls::group(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(
                            &mut self.prefs.landscape,
                            true,
                            tr!("screenshot_dialog.landscape"),
                        );
                        ui.selectable_value(
                            &mut self.prefs.landscape,
                            false,
                            tr!("screenshot_dialog.portrait"),
                        );
                    });
                });
                crate::inspector_table::inspector_field(
                    ui,
                    "drawings/units",
                    tr!("drawings.units"),
                    |ui| {
                        crate::theme::select_box("drawings/units")
                            .width(ui.available_width())
                            .selected_text(
                                self.prefs
                                    .units
                                    .map_or(tr!("drawings.project_units"), |u| u.label()),
                            )
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.prefs.units,
                                    None,
                                    tr!("drawings.project_units"),
                                );
                                for unit in benchup_core::LengthUnit::ALL {
                                    ui.selectable_value(
                                        &mut self.prefs.units,
                                        Some(*unit),
                                        unit.label(),
                                    );
                                }
                            })
                            .response
                    },
                );
                if matches!(
                    self.prefs.units,
                    Some(benchup_core::LengthUnit::Inches | benchup_core::LengthUnit::Feet)
                ) {
                    ui.horizontal(|ui| {
                        for format in benchup_core::LengthFormat::ALL {
                            ui.selectable_value(&mut self.prefs.fraction, *format, format.label());
                        }
                    });
                }
                for (label, field) in [
                    (tr!("drawings.designer"), &mut set.designer),
                    (tr!("drawings.client"), &mut set.client),
                    (tr!("drawings.revision"), &mut set.revision),
                ] {
                    ui.label(RichText::new(label).size(12.).weak());
                    ui.add(
                        egui::TextEdit::singleline(field)
                            .margin(egui::Margin::symmetric(9, 6))
                            .desired_width(f32::INFINITY),
                    )
                    .accessible_name(label);
                }
                let mut included = set.sheets.iter().filter(|s| s.included).peekable();
                let valid = included.peek().is_some()
                    && included.all(|s| {
                        s.views.contains(&true)
                            && s.object.is_none_or(|id| model.objects.contains_key(&id))
                    });
                self.export |=
                    primary_button(ui, tr!("projects.generate_pdf"), self.gpu && valid).clicked();
            }
        }
    }
}

fn drawing_units(doc: &Document, prefs: &Preferences) -> benchup_core::UnitSettings {
    let mut units = doc.display.units;
    if let Some(unit) = prefs.units {
        units.length = unit;
        units.length_format = prefs.fraction;
    }
    units
}

#[derive(Clone)]
struct Scene {
    name: String,
    display: benchup_core::DisplaySettings,
    model: std::sync::Arc<Model>,
}

fn source(
    doc: &Scene,
    sheet: &DrawingSheet,
    units: benchup_core::UnitSettings,
) -> Result<Document, String> {
    let mut model = if sheet.exploded {
        doc.model
            .exploded_drawing()
            .ok_or(tr!("drawings.explode_needs_parts"))?
    } else if let Some(id) = sheet.object {
        if doc.model.is_hidden(id) {
            return Err(tr!("interchange.there_is_no_visible_geometry_to_export").into());
        }
        if !doc.model.objects.contains_key(&id) {
            return Err(tr!("drawings.missing").into());
        }
        doc.model.copy_entities(&BTreeSet::from([id]))
    } else {
        (*doc.model).clone()
    };
    model.edit_context = None;
    if !sheet.dimensions {
        model.dimensions.clear();
    }
    let mut display = doc.display.clone();
    display.units = units;
    display.background = [255; 3];
    display.face_style = benchup_core::FaceStyle::HiddenLine;
    display.back_edges = sheet.back_edges;
    display.dimensions = sheet.dimensions && !sheet.exploded;
    display.edges = true;
    display.x_ray = false;
    display.hidden_geometry = false;
    display.hidden_objects = false;
    display.shadows = false;
    display.ground_shadow = false;
    Ok(Document {
        name: doc.name.clone(),
        model,
        display,
        ..Default::default()
    })
}

/// Two paper-space dimension strings per orthographic capture. Project only
/// the eight extent corners; the scene itself stays in the retained GPU pass.
pub(super) fn paint_extents(
    ui: &egui::Ui,
    scene: Rect,
    camera: &Camera,
    (lo, hi): (DVec3, DVec3),
    units: benchup_core::UnitSettings,
) {
    let mut bounds = Rect::NOTHING;
    for x in [lo.x, hi.x] {
        for y in [lo.y, hi.y] {
            for z in [lo.z, hi.z] {
                if let Some(p) = camera.project(DVec3::new(x, y, z), dv(scene.size())) {
                    bounds.extend_with(scene.min + pv(p));
                }
            }
        }
    }
    // A fixed print scale can deliberately crop a large part. Never dimension
    // cropped endpoints as though they were the full part.
    if !bounds.is_finite() || !scene.expand(1.).contains_rect(bounds) {
        return;
    }
    let span = hi - lo;
    let ink = Color32::from_rgb(52, 68, 59);
    let stroke = Stroke::new(1.1, ink);
    let extension = Stroke::new(0.7, Color32::GRAY);
    let font = FontId::proportional(15.);
    let painter = ui.painter();
    let tick = egui::vec2(3., -3.);
    let width = span.dot(camera.right().abs());
    if width > 1e-7 {
        let y = bounds.bottom() + 15.;
        painter.hline(bounds.x_range(), y, stroke);
        for x in [bounds.left(), bounds.right()] {
            painter.vline(x, bounds.bottom() + 3. ..=y + 4., extension);
            let p = egui::pos2(x, y);
            painter.line_segment([p - tick, p + tick], stroke);
        }
        painter.text(
            egui::pos2(bounds.center().x, y + 3.),
            Align2::CENTER_TOP,
            units.format_length(width),
            font.clone(),
            ink,
        );
    }
    let height = span.dot(camera.up().abs());
    if height > 1e-7 {
        let x = bounds.right() + 15.;
        painter.vline(x, bounds.y_range(), stroke);
        for y in [bounds.top(), bounds.bottom()] {
            painter.hline(bounds.right() + 3. ..=x + 4., y, extension);
            let p = egui::pos2(x, y);
            painter.line_segment([p - tick, p + tick], stroke);
        }
        painter.text(
            egui::pos2(x + 5., bounds.center().y),
            Align2::LEFT_CENTER,
            units.format_length(height),
            font,
            ink,
        );
    }
}

impl BenchUpApp {
    pub(super) fn drawings_stage(&mut self, ui: &mut egui::Ui) {
        self.viewport = Rect::NOTHING;
        let ctx = ui.ctx().clone();
        if self.doc.drawings.sheets.is_empty() {
            self.doc.drawings.sheets.push(Default::default());
        }
        self.drawings.preferences.current = self
            .drawings
            .preferences
            .current
            .min(self.doc.drawings.sheets.len() - 1);
        let before = self.doc.drawings.clone();
        let mut widths = [self.left_inspector_width, self.inspector_width];
        let mut sections = Sections {
            doc: &mut self.doc,
            prefs: &mut self.drawings.preferences,
            export: false,
            gpu: self.screenshot_gpu.is_some(),
            error: None,
        };
        self.drawings_sidebar
            .show_stage_sidebars(ui, &mut widths, 340., &mut sections);
        let export = sections.export;
        if let Some(error) = sections.error {
            self.project.error = Some(error);
        }
        [self.left_inspector_width, self.inspector_width] = widths;
        if self.doc.drawings != before {
            self.changed_without_geometry(&ctx);
        }
        if ui.is_enabled() && !ui.ctx().egui_wants_keyboard_input() && !self.project.blocked() {
            let index = &mut self.drawings.preferences.current;
            ctx.input(|i| {
                if i.key_pressed(Key::ArrowLeft) {
                    *index = index.saturating_sub(1);
                }
                if i.key_pressed(Key::ArrowRight) {
                    *index = (*index + 1).min(self.doc.drawings.sheets.len() - 1);
                }
            });
        }
        let revision = self.document_revision(&ctx);
        if self
            .drawings
            .geometry
            .as_ref()
            .is_none_or(|(stamp, _)| *stamp != revision)
        {
            let model = self.document_model.shared();
            // Evaluate joinery before isolating the part so that the mating board
            // is still present when the core computes its mortise or tenon.
            let model = if model.has_machining() {
                std::sync::Arc::new(model.evaluate_joinery().model)
            } else {
                model
            };
            self.drawings.geometry = Some((revision, model));
        }
        let scene = Scene {
            name: self.doc.name.clone(),
            model: self.drawings.geometry.as_ref().unwrap().1.clone(),
            display: self.doc.display.clone(),
        };
        if export {
            self.start_drawing_export(&ctx, scene.clone());
        }
        let prefs = &self.drawings.preferences;
        let sheet = &self.doc.drawings.sheets[prefs.current];
        let settings = settings(sheet, prefs);
        let key = PreviewKey {
            revision,
            settings: settings.clone(),
            sheet: DrawingSheet {
                included: true,
                ..sheet.clone()
            },
            display: self.doc.display.clone(),
            name: self.doc.name.clone(),
            language: benchup_core::i18n::current_language(),
            units: drawing_units(&self.doc, prefs),
        };
        if self.drawings.key.as_ref() != Some(&key) {
            self.drawings.clear_preview();
            self.drawings.key = Some(key);
            if settings.views.contains(&true) {
                let capture = self.screenshot_gpu.as_ref().ok_or_else(|| {
                    tr!("screenshot_dialog.a_compatible_gpu_renderer_is_required_for_screenshots")
                        .to_owned()
                }).and_then(|(device, queue)| {
                    let prepared = source(&scene, sheet, drawing_units(&self.doc, &self.drawings.preferences))?;
                    Capture::drawing(device, queue, &ctx, prepared, &settings, false, sheet.scale)
                });
                match capture {
                    Ok(capture) => self.drawings.capture = Some(capture),
                    Err(e) => self.drawings.error = Some(e),
                }
            }
        }
        if let Some(capture) = &mut self.drawings.capture {
            match capture.poll_sheet(&ctx) {
                Ok(Some(page)) => {
                    self.drawings.preview = Some(ctx.load_texture(
                        "drawing_sheet",
                        egui::ColorImage::from_rgba_unmultiplied(
                            [page.width() as usize, page.height() as usize],
                            page.as_raw(),
                        ),
                        egui::TextureOptions::LINEAR,
                    ));
                    self.drawings.capture = None;
                }
                Ok(None) => ctx.request_repaint_after(Duration::from_millis(16)),
                Err(e) => {
                    self.drawings.error = Some(e);
                    self.drawings.capture = None;
                }
            }
        }
        let colors = Palette::for_ui(ui);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(colors.canvas).inner_margin(0))
            .show(ui, |ui| {
                workshop_controls::controls(ui);
                let index = self.drawings.preferences.current;
                let count = self.doc.drawings.sheets.len();
                egui::Frame::new()
                    .fill(Palette::sidebar_fill(ui))
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(index > 0, egui::Button::new("‹"))
                                .accessible_name(tr!("drawings.previous"))
                                .on_hover_text(tr!("drawings.previous"))
                                .clicked()
                            {
                                self.drawings.preferences.current = index - 1;
                            }
                            ui.label(
                                RichText::new(format!(
                                    "{}/{}   {}",
                                    index + 1,
                                    count,
                                    title(sheet, &self.doc.model)
                                ))
                                .size(14.)
                                .strong(),
                            );
                            if ui
                                .add_enabled(index + 1 < count, egui::Button::new("›"))
                                .accessible_name(tr!("drawings.next"))
                                .on_hover_text(tr!("drawings.next"))
                                .clicked()
                            {
                                self.drawings.preferences.current = index + 1;
                            }
                            ui.separator();
                            let zoom = &mut self.drawings.preferences.zoom;
                            egui::ComboBox::from_label(tr!("drawings.zoom"))
                                .selected_text(format!("{} %", *zoom))
                                .show_ui(ui, |ui| {
                                    for value in [100, 150, 200, 300] {
                                        let label = if value == 100 {
                                            tr!("drawings.fit").to_string()
                                        } else {
                                            format!("{value} %")
                                        };
                                        ui.selectable_value(zoom, value, label);
                                    }
                                });
                        });
                    });
                if let Some(error) = &self.drawings.error {
                    ui.label(error);
                }
                let sheets = &self.doc.drawings.sheets;
                let footer = if sheet.included {
                    caption(
                        sheet,
                        &self.doc.model,
                        &self.doc.drawings,
                        sheets[..=index].iter().filter(|s| s.included).count(),
                        sheets.iter().filter(|s| s.included).count(),
                    )
                } else {
                    tr!("drawings.excluded").into()
                };
                let size = ui.available_size()
                    * (f32::from(self.drawings.preferences.zoom.clamp(100, 300)) / 100.);
                let scroll = sidebar::restored_scroll_area(
                    ui,
                    "drawings/preview",
                    egui::ScrollArea::both().id_salt("drawings_preview"),
                );
                let output = scroll.show(ui, |ui| {
                    let (viewport, _) = ui.allocate_exact_size(size, Sense::hover());
                    screenshot_dialog::paint_paper(
                        ui,
                        viewport,
                        &settings,
                        self.drawings.preview.as_ref(),
                        self.drawings.capture.is_some(),
                        false,
                        &self.doc.name,
                        tr!("app.main_section.drawings"),
                        &footer,
                    );
                });
                sidebar::remember_scroll(&ctx, "drawings/preview", output.state.clamped_offset());
            });
    }
}

struct Export {
    scene: Scene,
    units: benchup_core::UnitSettings,
    sheets: Vec<DrawingSheet>,
    pages: Vec<screenshots::PdfImage>,
    captions: Vec<String>,
    capture: Option<Capture>,
    prefs: Preferences,
    sender: std::sync::mpsc::Sender<Result<project_files::Outcome, String>>,
}

impl BenchUpApp {
    fn start_drawing_export(&mut self, ctx: &egui::Context, scene: Scene) {
        if self.project.blocked() {
            return;
        }
        let sheets: Vec<_> = self
            .doc
            .drawings
            .sheets
            .iter()
            .filter(|s| s.included)
            .cloned()
            .collect();
        if sheets.is_empty() {
            return;
        }
        let prefs = self.drawings.preferences.clone();
        let captions = sheets
            .iter()
            .enumerate()
            .map(|(i, s)| caption(s, &self.doc.model, &self.doc.drawings, i + 1, sheets.len()))
            .collect();
        let (sender, receiver) = std::sync::mpsc::channel();
        self.project.operation = projects::Operation::DrawingsPdf;
        self.project.pending = Some(receiver);
        self.drawings.export = Some(Export {
            scene,
            units: drawing_units(&self.doc, &prefs),
            sheets,
            pages: Vec::new(),
            captions,
            capture: None,
            prefs,
            sender,
        });
        ctx.request_repaint();
    }
    pub(super) fn poll_drawing_export(&mut self, ctx: &egui::Context) {
        let Some(mut job) = self.drawings.export.take() else {
            return;
        };
        let sheet = &job.sheets[job.pages.len()];
        let settings = settings(sheet, &job.prefs);
        let result = (|| {
            if job.capture.is_none() {
                let (device, queue) = self.screenshot_gpu.as_ref().ok_or(tr!(
                    "screenshot_dialog.a_compatible_gpu_renderer_is_required_for_screenshots"
                ))?;
                job.capture = Some(Capture::drawing(
                    device,
                    queue,
                    ctx,
                    source(&job.scene, sheet, job.units)?,
                    &settings,
                    true,
                    sheet.scale,
                )?);
            }
            job.capture.as_mut().unwrap().poll_sheet(ctx)
        })();
        match result {
            Err(error) => {
                let _ = job.sender.send(Err(error));
                return;
            }
            Ok(Some(page)) => {
                job.pages
                    .push(screenshots::PdfImage::encode(&page, job.pages.len()));
                job.capture = None;
            }
            Ok(None) => {}
        }
        if job.pages.len() < job.sheets.len() {
            self.drawings.export = Some(job);
            ctx.request_repaint_after(Duration::from_millis(16));
        } else {
            let name = job.scene.name;
            let finish = move || {
                let report = tr!("app.main_section.drawings");
                let bytes = screenshots::pdf_book(
                    settings.paper_mm(),
                    job.pages,
                    &name,
                    report,
                    &job.captions,
                );
                #[cfg(not(target_arch = "wasm32"))]
                {
                    project_files::save_named_pdf(
                        report,
                        &tr!("project_files.report_name", name = name, suffix = report),
                        &bytes,
                    )
                }
                #[cfg(target_arch = "wasm32")]
                {
                    project_files::download_pdf(
                        &tr!("project_files.report_name", name = name, suffix = report),
                        &bytes,
                    )
                }
            };
            #[cfg(not(target_arch = "wasm32"))]
            {
                self.project.pending = Some(project_files::run(ctx, finish));
            }
            #[cfg(target_arch = "wasm32")]
            {
                let _ = job.sender.send(finish());
                ctx.request_repaint();
            }
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn drawings_preserve_part_sheets_in_project_and_checkpoint() {
        let mut doc = Document::default();
        let edge = doc.model.add_edge(DVec3::ZERO, DVec3::X).unwrap();
        let part = doc
            .model
            .make_object(&BTreeSet::from([edge]), false, "Stile")
            .unwrap();
        doc.model.add_edge(DVec3::Y, DVec3::Y * 2.).unwrap();
        let sheet = DrawingSheet {
            object: Some(part),
            views: [false, true, false, false],
            scale: Some(10),
            ..Default::default()
        };
        doc.drawings.sheets.push(sheet.clone());
        doc.drawings.designer = "Léa".into();
        let bytes = project_files::encode(&serde_json::to_string(&doc).unwrap()).unwrap();
        assert_eq!(
            project_files::decode(&bytes).unwrap().drawings,
            doc.drawings
        );
        let checkpoint = serde_json::to_value(doc.checkpoint(&doc.model, &doc.history)).unwrap();
        assert_eq!(checkpoint["metadata"]["drawings"]["designer"], "Léa");
        let legacy = {
            let mut json = serde_json::to_value(&doc).unwrap();
            json.as_object_mut().unwrap().remove("drawings");
            json
        };
        assert_eq!(
            serde_json::from_value::<Document>(legacy).unwrap().drawings,
            DrawingSet::default()
        );
        let scene = Scene {
            name: doc.name.clone(),
            display: doc.display.clone(),
            model: std::sync::Arc::new(doc.model.clone()),
        };
        let isolated = source(&scene, &sheet, doc.display.units).unwrap();
        assert_eq!(isolated.model.edges.len(), 1);
        assert!(isolated.model.dimensions.is_empty());
        assert!(doc.model.dimensions.is_empty());
        assert_eq!(
            settings(&sheet, &Preferences::default()).selected(),
            vec![2]
        );
        assert!(
            source(
                &scene,
                &DrawingSheet {
                    object: Some(u64::MAX),
                    ..sheet
                },
                doc.display.units
            )
            .is_err()
        );
    }

    #[test]
    #[ignore = "Requires hardware GPU; renders the project and a part sheet through the print path"]
    fn drawings_gpu_pdf() {
        use eframe::wgpu;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        eprintln!("Drawings GPU: {:?}", adapter.get_info());
        assert_ne!(adapter.get_info().device_type, wgpu::DeviceType::Cpu);
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let ctx = egui::Context::default();
        apply(&ctx);
        let bytes = std::env::var_os("BENCHUP_DRAWINGS_QA_PROJECT")
            .map(|path| std::fs::read(path).unwrap())
            .unwrap_or_else(|| include_bytes!("../../../assets/examples/Example.bup").to_vec());
        let mut doc = project_files::decode(&bytes).unwrap();
        doc.drawings.designer = "Léa".into();
        doc.drawings.revision = "B".into();
        let id = doc
            .model
            .objects
            .values()
            .find(|o| {
                !doc.model.is_hidden(o.id)
                    && o.entities.iter().any(|id| doc.model.faces.contains_key(id))
            })
            .unwrap()
            .id;
        doc.drawings.sheets.push(DrawingSheet {
            object: Some(id),
            ..Default::default()
        });
        let model = if doc.model.has_machining() {
            doc.model.evaluate_joinery().model
        } else {
            doc.model
        };
        let scene = Scene {
            name: doc.name.clone(),
            display: doc.display.clone(),
            model: std::sync::Arc::new(model),
        };
        let prefs = Preferences {
            units: Some(benchup_core::LengthUnit::Millimeters),
            ..Default::default()
        };
        let mut pages = Vec::new();
        let mut captions = Vec::new();
        for (i, sheet) in doc.drawings.sheets.iter().enumerate() {
            let settings = settings(sheet, &prefs);
            let units = benchup_core::UnitSettings {
                length: benchup_core::LengthUnit::Millimeters,
                ..Default::default()
            };
            let prepared = source(&scene, sheet, units).unwrap();
            let mut capture = Capture::drawing(
                &device,
                &queue,
                &ctx,
                prepared,
                &settings,
                true,
                sheet.scale,
            )
            .unwrap();
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(Duration::from_secs(60)),
                })
                .unwrap();
            let page = capture.poll_sheet(&ctx).unwrap().unwrap();
            assert!(page.pixels().filter(|p| p[3] > 0).count() > 1000);
            pages.push(page);
            captions.push(caption(sheet, &scene.model, &doc.drawings, i + 1, 2));
        }
        let settings = settings(&doc.drawings.sheets[0], &prefs);
        let pdf = screenshots::pdf_pages(
            settings.paper_mm(),
            &pages,
            &doc.name,
            tr!("app.main_section.drawings"),
            &captions,
        );
        let raw = String::from_utf8_lossy(&pdf);
        assert_eq!(raw.matches("/Type /Page ").count(), 2);
        assert_eq!(raw.matches("/Logo Do").count(), 2);
        if let Some(dir) = std::env::var_os("BENCHUP_PDF_QA_DIR") {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(std::path::Path::new(&dir).join("drawings.pdf"), pdf).unwrap();
        }
    }
}
