//! Workshop sequence derived from the same visible pieces and marks as the cut list.
use super::*;

pub(super) const SEARCH_ID: &str = "plan/search";
use crate::cutting_plan::{CutReport, CutView, piece_mark};
use benchup_core::{connections::ConnectionOperation, document::PlanStep};
use serde::{Deserialize, Serialize};
use sidebar::{DockSection, InspectorSide, SectionContents};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Section {
    Steps,
    Workshop,
    // Retained for layouts saved before report actions moved to the footer.
    Reports,
    Stock,
}

impl DockSection for Section {
    type Visibility = ();
    const SECTIONS: &'static [Self] = &[Self::Steps, Self::Workshop, Self::Reports, Self::Stock];
    const ID_SALT: &'static str = "plan";
    fn index(self) -> usize {
        self as usize
    }
    fn key(self) -> &'static str {
        match self {
            Self::Steps => "plan_steps",
            Self::Workshop => "plan_workshop",
            Self::Reports => "plan_reports",
            Self::Stock => "plan_stock",
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Steps => tr!("plan.steps"),
            Self::Workshop => tr!("plan.workshop"),
            Self::Reports => tr!("plan.reports"),
            Self::Stock => tr!("cutting_view.stock_to_buy"),
        }
    }
    fn visible(self, _: ()) -> bool {
        self != Self::Reports
    }
    fn default_open(self) -> bool {
        true
    }
    fn default_side(self) -> InspectorSide {
        match self {
            Self::Steps => InspectorSide::Left,
            _ => InspectorSide::Right,
        }
    }
    fn scroll_key(side: InspectorSide) -> &'static str {
        match side {
            InspectorSide::Left => "plan/left",
            InspectorSide::Right => "plan/right",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ShopTool {
    Measure,
    Saw,
    TrackSaw,
    Router,
    Clamps,
}
impl ShopTool {
    fn title(self) -> &'static str {
        match self {
            Self::Measure => tr!("plan.tape"),
            Self::TrackSaw => tr!("plan.track_saw"),
            Self::Saw => tr!("plan.hand_saw"),
            Self::Router => tr!("router.router"),
            Self::Clamps => tr!("plan.clamps"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    step_filter: String,
    step: PlanStep,
    tools_view: bool,
    guided_cut: bool,
    // None preserves a manually chosen method in older workspaces.
    #[serde(default)]
    ideal_tools: Option<bool>,
    available: BTreeSet<ShopTool>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            step_filter: String::new(),
            step: PlanStep::default(),
            tools_view: false,
            guided_cut: false,
            ideal_tools: Some(false),
            available: BTreeSet::new(),
        }
    }
}

impl Preferences {
    fn guided(&self) -> bool {
        match self.ideal_tools {
            None => self.guided_cut,
            Some(true) => true,
            Some(false) => self.available.contains(&ShopTool::TrackSaw),
        }
    }
}

struct Step {
    kind: PlanStep,
    rows: Vec<String>,
}
impl Step {
    fn title(&self) -> &'static str {
        match self.kind {
            PlanStep::Stock => tr!("plan.stock"),
            PlanStep::Cut => tr!("plan.cut"),
            PlanStep::Rout => tr!("time_estimates.router_task"),
            PlanStep::Join => tr!("app.main_section.joinery"),
            PlanStep::Finish => tr!("time_estimates.finishing"),
            PlanStep::Assemble => tr!("plan.assemble"),
        }
    }
    fn instruction(&self, guided_cut: bool) -> &'static str {
        match self.kind {
            PlanStep::Stock => tr!("plan.stock_help"),
            PlanStep::Cut if guided_cut => tr!("plan.guided_help"),
            PlanStep::Cut => tr!("plan.cut_help"),
            PlanStep::Rout => tr!("plan.rout_help"),
            PlanStep::Join => tr!("plan.join_help"),
            PlanStep::Finish => tr!("plan.finish_help"),
            PlanStep::Assemble => tr!("plan.assemble_help"),
        }
    }
    fn tools(&self, guided_cut: bool) -> &'static [ShopTool] {
        use ShopTool::*;
        match self.kind {
            PlanStep::Stock => &[Measure],
            PlanStep::Cut if guided_cut => &[Measure, TrackSaw],
            PlanStep::Cut => &[Measure, Saw],
            PlanStep::Rout => &[Router],
            PlanStep::Finish => &[],
            PlanStep::Join | PlanStep::Assemble => &[Clamps],
        }
    }
}

fn steps(
    model: &Model,
    view: Option<&CutView>,
    joints_rate: &time_estimates::JoineryRates,
    router_rate: time_estimates::RouterRates,
) -> Vec<Step> {
    let mut stock = Vec::new();
    let mut blanks = Vec::new();
    if let Some(view) = view {
        for section in &view.sections {
            stock.push(format!(
                "{} · {} · {}",
                section.material.name,
                cutting_view::dimensions_mm(section.material.dimensions),
                tr!("cutting_view.sheet_count", count = section.sheets())
            ));
            if section.excluded() > 0 {
                stock.push(
                    tr!("cutting_plan.stock_count_covers_fitting_cuts_only_oversized_cuts").into(),
                );
            }
            for row in &section.rows {
                blanks.push(format!(
                    "{} · {} · {} · {} · {}",
                    piece_mark(row.mark),
                    row.names.join(", "),
                    section.material.name,
                    cutting_view::dimensions_mm(row.dimensions),
                    tr!("common.pieces", count = row.quantity)
                ));
            }
        }
        if view.skipped > 0 {
            stock.push(tr!("cutting_plan.omitted_items", count = view.skipped));
        }
    }
    let mut profiles = Vec::new();
    let mut bits = BTreeSet::new();
    let mut meters = 0.;
    for (&edge, route) in &model.routes {
        if route.profile == benchup_core::router::Profile::None || model.is_hidden(edge) {
            continue;
        }
        let Some(path) = model.edges.get(&edge) else {
            continue;
        };
        bits.insert(route.profile as u8);
        meters += model.edge_length(path);
        let name = model
            .parent(edge)
            .and_then(|id| model.objects.get(&id))
            .map(|o| o.name.as_str())
            .unwrap_or("");
        profiles.push(format!(
            "{} · {} #{edge} · {} · {}",
            name,
            tr!("outliner.edge"),
            route.profile.label(),
            tr!(
                "plan.depth",
                value = crate::cutting_plan::metric_length((route.depth * 10000.).round() as u64)
            )
        ));
    }
    if !profiles.is_empty() {
        profiles.insert(
            0,
            format!(
                "{} · {}",
                tr!("time_estimates.hands_on_work"),
                time_estimates::format_minutes(router_rate.work_minutes(bits.len(), meters))
            ),
        );
    }
    let mut joints = Vec::new();
    let mut assembly = Vec::new();
    for connection in model.connections.values() {
        if connection.members.iter().any(|&id| model.is_hidden(id)) {
            continue;
        }
        let [a, b] = connection.members.map(|id| {
            model
                .objects
                .get(&id)
                .map(|o| o.name.clone())
                .unwrap_or_else(|| format!("#{id}"))
        });
        let operation: String = match &connection.operation {
            ConnectionOperation::Fasteners(set) => set.kind.label().into(),
            ConnectionOperation::Joinery(set) => {
                joints.push(format!(
                    "{a} / {b} · {} · {}",
                    set.kind.label(),
                    time_estimates::format_minutes(joints_rate.minutes(set.kind))
                ));
                set.kind.label().into()
            }
        };
        assembly.push(format!("{a} / {b} · {operation}"));
    }
    [
        (PlanStep::Stock, stock),
        (PlanStep::Cut, blanks),
        (PlanStep::Rout, profiles),
        (PlanStep::Join, joints),
        (PlanStep::Assemble, assembly),
    ]
    .into_iter()
    .filter(|(_, rows)| !rows.is_empty())
    .map(|(kind, rows)| Step { kind, rows })
    .collect()
}

fn printable(steps: &[Step], model: &Model, options: &Preferences) -> Vec<(String, Vec<String>)> {
    steps
        .iter()
        .map(|step| {
            let guided = options.guided();
            let mut lines = vec![step.instruction(guided).to_owned()];
            let tools = step
                .tools(guided)
                .iter()
                .map(|t| {
                    format!(
                        "{} {}",
                        if options.available.contains(t) {
                            "[x]"
                        } else {
                            "[ ]"
                        },
                        t.title()
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            if !tools.is_empty() {
                lines.push(format!("{} · {tools}", tr!("app.tools")));
            }
            lines.extend(step.rows.iter().cloned());
            (
                format!(
                    "{}  {}",
                    if model.plan_progress.get(&step.kind) == Some(&true) {
                        "[x]"
                    } else {
                        "[ ]"
                    },
                    step.title()
                ),
                lines,
            )
        })
        .collect()
}

#[derive(Default)]
pub(super) struct Cache {
    preview_stamp: Option<(u64, bool, benchup_core::DisplaySettings)>,
    capture: Option<screenshot_dialog::Capture>,
    image: Option<egui::TextureHandle>,
    preview_error: Option<String>,
    recipe: time_estimates::Settings,
    joints_rate: time_estimates::JoineryRates,
    router_rate: time_estimates::RouterRates,
    wood: Vec<stock_settings::Stock>,
    key: Option<(
        u64,
        crate::cutting_layout::Settings,
        benchup_core::i18n::Language,
        bool,
    )>,
    steps: Vec<Step>,
}

impl Cache {
    fn update_preview(&mut self, app: &BenchUpApp, ctx: &egui::Context, revision: u64) {
        let Some((device, queue)) = app.screenshot_gpu.as_ref() else {
            return;
        };
        let dark = ctx.global_style().visuals.dark_mode;
        if !self
            .preview_stamp
            .as_ref()
            .is_some_and(|(r, d, s)| *r == revision && *d == dark && *s == app.doc.display)
        {
            self.preview_stamp = Some((revision, dark, app.doc.display.clone()));
            self.image = None;
            self.preview_error = None;
            let mut settings = crate::screenshots::Settings::default();
            settings.views = [false; 8];
            settings.views[7] = true;
            self.capture = match screenshot_dialog::Capture::with_scene(
                device, queue, ctx, &app.doc, &settings, false, None,
            ) {
                Ok(job) => Some(job),
                Err(e) => {
                    self.preview_error = Some(e);
                    None
                }
            };
        }
        if let Some(job) = &mut self.capture {
            match job.poll(ctx) {
                Ok(None) => ctx.request_repaint_after(Duration::from_millis(16)),
                Ok(Some(views)) => {
                    if let Some(im) = views.first() {
                        self.image = Some(ctx.load_texture(
                            "plan-project",
                            egui::ColorImage::from_rgba_unmultiplied(
                                [im.width() as usize, im.height() as usize],
                                im.as_raw(),
                            ),
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                    self.capture = None;
                }
                Err(e) => {
                    self.preview_error = Some(e);
                    self.capture = None;
                }
            }
        }
    }
}

struct Panels<'a> {
    app: &'a mut BenchUpApp,
    steps: &'a [Step],
    image: Option<&'a egui::TextureHandle>,
    preview_error: Option<&'a str>,
    view: Option<&'a CutView>,
    active: usize,
    ready: bool,
    print: bool,
}
impl Panels<'_> {
    fn done(&self, step: &Step) -> bool {
        self.app.doc.model.plan_progress.get(&step.kind) == Some(&true)
    }
    fn select(&mut self, index: usize) {
        self.active = index;
        self.app.plan_options.step = self.steps[index].kind;
        self.app.plan_options.tools_view = false;
    }
    fn tool(&mut self, ui: &mut egui::Ui, tool: ShopTool) {
        let available = &mut self.app.plan_options.available;
        let mut has = available.contains(&tool);
        if ui.control_checkbox(&mut has, tool.title()).changed() {
            if has {
                available.insert(tool);
            } else {
                available.remove(&tool);
            }
        }
    }
    fn toolbar(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .fill(Palette::sidebar_fill(ui))
            .inner_margin(egui::Margin::symmetric(18, 8))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    workshop_controls::group(ui, |ui| {
                        for (tools_view, label, icon) in [
                            (false, tr!("plan.steps"), "cut_list"),
                            (true, tr!("app.tools"), "settings"),
                        ] {
                            let glyph = egui::Atom::paint(Vec2::splat(15.), move |ui, args| {
                                icons::sized_line_icon(
                                    ui.painter(),
                                    args.rect.center(),
                                    icon,
                                    Palette::for_ui(ui).muted,
                                    15.,
                                );
                            });
                            if ui
                                .add(egui::Button::selectable(
                                    self.app.plan_options.tools_view == tools_view,
                                    (glyph, label),
                                ))
                                .clicked()
                            {
                                self.app.plan_options.tools_view = tools_view;
                            }
                        }
                    });
                    ui.label(RichText::new(tr!("plan.plan_with")).size(12.).weak());
                    workshop_controls::group(ui, |ui| {
                        ui.selectable_value(
                            &mut self.app.plan_options.ideal_tools,
                            Some(false),
                            tr!("plan.shop_only"),
                        );
                        ui.selectable_value(
                            &mut self.app.plan_options.ideal_tools,
                            Some(true),
                            tr!("plan.ideal_tools"),
                        );
                    });
                    let blocked = self
                        .steps
                        .iter()
                        .filter(|s| {
                            !self.done(s)
                                && s.tools(self.app.plan_options.guided())
                                    .iter()
                                    .any(|t| !self.app.plan_options.available.contains(t))
                        })
                        .count();
                    if blocked > 0 {
                        ui.label(
                            RichText::new(tr!("plan.missing_tools", count = blocked))
                                .size(12.)
                                .weak(),
                        );
                    }
                });
            });
    }
    fn content(&mut self, ui: &mut egui::Ui, message: Option<&str>) {
        if let Some(message) = message {
            ui.text_weak(message);
        }
        if self.steps.is_empty() {
            return;
        }
        if self.app.plan_options.tools_view {
            ui.heading(tr!("plan.workshop"));
            let required: BTreeSet<_> = self
                .steps
                .iter()
                .flat_map(|s| s.tools(self.app.plan_options.guided()).iter().copied())
                .collect();
            let available = required
                .intersection(&self.app.plan_options.available)
                .count();
            ui.text_weak(tr!("plan.ready", ready = available, total = required.len()));
            for tool in required {
                self.tool(ui, tool);
                let uses = self
                    .steps
                    .iter()
                    .filter(|s| s.tools(self.app.plan_options.guided()).contains(&tool))
                    .map(Step::title)
                    .collect::<Vec<_>>();
                ui.text_weak(uses.join(" · "));
                ui.separator();
            }
            return;
        }
        let step = &self.steps[self.active];
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(tr!(
                    "plan.position",
                    current = self.active + 1,
                    total = self.steps.len()
                ))
                .size(11.)
                .weak(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut done = self.done(step);
                if ui.control_checkbox(&mut done, tr!("plan.done")).changed() {
                    self.app.set_plan_done(ui.ctx(), step.kind, done);
                }
                if ui
                    .add_enabled(self.active + 1 < self.steps.len(), egui::Button::new("›"))
                    .on_hover_text(tr!("plan.next"))
                    .clicked()
                {
                    self.select(self.active + 1);
                }
                if ui
                    .add_enabled(self.active > 0, egui::Button::new("‹"))
                    .on_hover_text(tr!("plan.previous"))
                    .clicked()
                {
                    self.select(self.active - 1);
                }
            });
        });
        let step = &self.steps[self.active];
        ui.label(RichText::new(step.title()).size(21.).strong());
        let colors = Palette::for_ui(ui);
        let card = egui::Frame::new()
            .fill(Palette::sidebar_fill(ui))
            .stroke(Stroke::new(1., colors.border))
            .corner_radius(10)
            .inner_margin(14);
        let width = ui.available_width();
        let stacked = width < 490.;
        let row_layout = if stacked {
            egui::Layout::top_down(egui::Align::Min)
        } else {
            egui::Layout::left_to_right(egui::Align::Min)
        };
        ui.with_layout(row_layout, |ui| {
            let card_width = if stacked { width } else { width * 0.67 };
            card.fill(colors.paper).show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width((card_width - 30.).max(1.));
                    let (r, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 210.),
                        Sense::hover(),
                    );
                    if let Some(tex) = self.image {
                        let sz = tex.size_vec2();
                        let fit = sz * (r.width() / sz.x).min(r.height() / sz.y);
                        ui.painter().image(
                            tex.id(),
                            Rect::from_center_size(r.center(), fit),
                            Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
                            Color32::WHITE,
                        );
                    } else if let Some(message) = self.preview_error {
                        ui.label(message);
                    }
                    ui.label(RichText::new(&self.app.doc.name).small().weak());
                });
            });
            card.show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(
                        (if stacked {
                            width
                        } else {
                            width - card_width - 6.
                        } - 30.)
                            .max(1.),
                    );
                    if !stacked {
                        ui.set_min_height(238.);
                    }
                    ui.label(
                        RichText::new(tr!("plan.why_now").to_uppercase())
                            .small()
                            .weak()
                            .strong(),
                    );
                    ui.text_label(step.instruction(self.app.plan_options.guided()));
                    ui.separator();
                    for tool in step.tools(self.app.plan_options.guided()) {
                        ui.label(tool.title());
                    }
                });
            });
        });
        ui.add_space(10.);
        if step.kind == PlanStep::Cut
            && let Some(view) = self.view
        {
            workshop_controls::group(ui, |ui| {
                for (method, name) in [(false, tr!("plan.hand_saw")), (true, tr!("plan.track_saw"))]
                {
                    if ui
                        .selectable_label(self.app.plan_options.guided() == method, name)
                        .clicked()
                    {
                        self.app.plan_options.ideal_tools = None;
                        self.app.plan_options.guided_cut = method;
                    }
                }
            });
            let selected = self.app.selected_cut_parts(view);
            let (picked, _) = cutting_view::show(
                ui,
                view,
                &self.app.general_settings.stock,
                &selected,
                self.app.project.cutting_plan_layout.kerf_mm,
                false,
            );
            if let Some(picked) = picked {
                self.app.select_cut_parts(picked, ui.ctx());
            }
            return;
        }
        ui.heading(if step.kind == PlanStep::Stock {
            tr!("plan.project_wood")
        } else {
            tr!("plan.how_to")
        });
        if step.kind == PlanStep::Stock
            && let Some(view) = self.view
        {
            let width = ui.available_width();
            let stacked = width < 600.;
            let column = if stacked { width } else { (width - 12.) * 0.5 };
            let layout = if stacked {
                egui::Layout::top_down(egui::Align::Min)
            } else {
                egui::Layout::left_to_right(egui::Align::Min)
            };
            ui.with_layout(layout, |ui| {
                ui.spacing_mut().item_spacing.x = 12.;
                for buy in [false, true] {
                    card.show(ui, |ui| {
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.set_width((column - 30.).max(1.));
                            ui.label(
                                RichText::new(if buy {
                                    tr!("cutting_view.stock_to_buy")
                                } else {
                                    tr!("cutting_view.parts")
                                })
                                .small()
                                .weak()
                                .strong(),
                            );
                            if buy {
                                let stock = &self.app.general_settings.stock;
                                cutting_view::stock_to_buy(
                                    ui,
                                    view,
                                    &cutting_view::totals(view, stock),
                                    &stock.currency,
                                );
                            } else {
                                for material in &view.sections {
                                    ui.separator();
                                    ui.label(RichText::new(&material.material.name).strong());
                                    for row in &material.rows {
                                        ui.label(format!(
                                            "{}   {}   ×{}",
                                            piece_mark(row.mark),
                                            row.names.join(", "),
                                            row.quantity
                                        ));
                                    }
                                }
                            }
                        })
                    });
                }
            });
            ui.add_space(12.);
            ui.heading(tr!("plan.how_to"));
        }
        let colors = Palette::for_ui(ui);
        egui::Frame::new()
            .fill(Palette::sidebar_fill(ui))
            .stroke(Stroke::new(1., colors.border))
            .corner_radius(8.)
            .inner_margin(14.)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (index, row) in step.rows.iter().enumerate() {
                    if index > 0 {
                        ui.separator();
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new((index + 1).to_string()).weak().small());
                        ui.text_label(row);
                    });
                }
            });
    }
}

impl SectionContents<Section> for Panels<'_> {
    fn sidebar_list(&self, section: Section) -> Option<sidebar::SidebarList<Self>> {
        (section == Section::Steps).then(|| sidebar::SidebarList::new(
            section, self.steps.len(), |host: &mut Self| sidebar::ListSearch::new(
                SEARCH_ID, tr!("plan.search"), &mut host.app.plan_options.step_filter,
            ),
        ))
    }

    fn has_footer(&self, side: InspectorSide) -> bool {
        side == InspectorSide::Right
    }

    fn section_footer(&mut self, ui: &mut egui::Ui, _: InspectorSide) {
        let enabled = !self.app.project.blocked();
        let has_cuts = self.steps.iter().any(|step| step.kind == PlanStep::Cut);
        let layout = egui::Layout::top_down_justified(egui::Align::Center);
        ui.columns(2, |columns| {
            let labels = columns[0].with_layout(layout, |ui| {
                ui.add_enabled(
                    enabled && has_cuts,
                    icons::labeled_button("printer", tr!("common.labels"), Palette::for_ui(ui).ink),
                )
            }).inner;
            if labels.clicked() {
                self.app.export_cut_report(&labels.ctx, CutReport::WorkshopLabels, false);
            }
            self.print |= columns[1].with_layout(layout, |ui| {
                crate::modal::primary_button_with_icon(
                    ui, tr!("common.export_pdf"), enabled && self.ready && !self.steps.is_empty(),
                    Some("export_pdf"),
                )
            }).inner.clicked();
        });
    }


    fn section_contents(&mut self, ui: &mut egui::Ui, section: Section, _: bool) {
        workshop_controls::controls(ui);
        match section {
            Section::Steps => {
                let completed = self.steps.iter().filter(|s| self.done(s)).count();
                if !self.steps.is_empty() {
                    ui.label(
                        RichText::new(tr!(
                            "plan.progress",
                            done = completed,
                            total = self.steps.len()
                        ))
                        .weak()
                        .size(12.),
                    );
                    ui.add(
                        egui::ProgressBar::new(completed as f32 / self.steps.len() as f32)
                            .desired_width(ui.available_width())
                            .desired_height(5.)
                            .corner_radius(3),
                    );
                }
                let query = self.app.plan_options.step_filter.trim().to_lowercase();
                for (i, step) in self.steps.iter().enumerate() {
                    let badge = if self.done(step) {
                        "✓".to_string()
                    } else {
                        (i + 1).to_string()
                    };
                    let tools = step
                        .tools(self.app.plan_options.guided())
                        .iter()
                        .map(|tool| tool.title())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    if !query.is_empty() && !step.title().to_lowercase().contains(&query)
                        && !tools.to_lowercase().contains(&query) {
                        continue;
                    }
                    if workshop_controls::list_row(
                        ui,
                        &badge,
                        step.title(),
                        &tools,
                        self.active == i && !self.app.plan_options.tools_view,
                    )
                    .clicked()
                    {
                        self.select(i);
                    }
                }
            }
            Section::Workshop => {
                if let Some(step) = self.steps.get(self.active) {
                    ui.text_weak(step.title());
                    if step.tools(self.app.plan_options.guided()).is_empty() {
                        ui.text_weak(tr!("plan.finish_help"));
                    }
                    for &tool in step.tools(self.app.plan_options.guided()) {
                        self.tool(ui, tool);
                    }
                }
                ui.separator();
                let required: BTreeSet<_> = self
                    .steps
                    .iter()
                    .flat_map(|s| s.tools(self.app.plan_options.guided()).iter().copied())
                    .collect();
                let ready = required
                    .intersection(&self.app.plan_options.available)
                    .count();
                ui.label(RichText::new(tr!("plan.project_tools")).strong());
                ui.text_weak(tr!("plan.ready", ready = ready, total = required.len()));
                for tool in required {
                    ui.push_id(("project", tool), |ui| self.tool(ui, tool));
                }
            }
            Section::Stock => {
                if let Some(view) = self.view {
                    let stock = &self.app.general_settings.stock;
                    cutting_view::stock_to_buy(
                        ui,
                        view,
                        &cutting_view::totals(view, stock),
                        &stock.currency,
                    );
                }
            }
            Section::Reports => {}
        }
    }
}
impl BenchUpApp {
    fn set_plan_done(&mut self, ctx: &egui::Context, step: PlanStep, done: bool) {
        let before = self.doc.model.clone();
        if done {
            self.doc.model.plan_progress.insert(step, true);
        } else {
            self.doc.model.plan_progress.remove(&step);
        }
        self.finish_edit(tr!("plan.progress_edit"), before, ctx);
    }
    pub(super) fn plan_stage(&mut self, ui: &mut egui::Ui) {
        self.viewport = Rect::NOTHING;
        let ctx = ui.ctx().clone();
        let revision = self.document_revision(&ctx);
        let model = self.document_model.shared();
        let settings = self.project.cutting_plan_layout;
        let scope = BTreeSet::new();
        let mut cuts = std::mem::take(&mut self.project.cut_view);
        cuts.view(&ctx, revision, &model, &scope, settings);
        let result = cuts.current_for(revision, &scope, settings);
        let ready = result.is_some();
        let view = cutting_view::finished(result);
        let mut cache = std::mem::take(&mut self.project.plan_cache);
        let key = (
            revision,
            settings,
            benchup_core::i18n::current_language(),
            ready,
        );
        if cache.key != Some(key)
            || cache.recipe != self.time_estimates
            || cache.joints_rate != self.joinery_rates
            || cache.router_rate != self.router_rates
            || cache.wood != self.general_settings.stock.wood
        {
            cache.steps = steps(
                &model,
                view.as_ref().ok().copied(),
                &self.joinery_rates,
                self.router_rates,
            );
            cache.joints_rate.clone_from(&self.joinery_rates);
            cache.router_rate = self.router_rates;
            let finishing = self.estimate_cache.plan_finishing(
                &model,
                &self.general_settings.stock,
                &self.time_estimates,
            );
            if !finishing.is_empty() {
                cache.steps.push(Step {
                    kind: PlanStep::Finish,
                    rows: finishing,
                });
            }
            cache.recipe.clone_from(&self.time_estimates);
            cache.wood.clone_from(&self.general_settings.stock.wood);
            cache.key = Some(key);
        }
        let preview = view.as_ref().ok().copied();
        let message = view.err();
        let mut layout = std::mem::take(&mut self.plan_sidebar);
        let mut widths = [self.left_inspector_width, self.inspector_width];
        let active = cache
            .steps
            .iter()
            .position(|s| s.kind == self.plan_options.step)
            .unwrap_or(0);
        if !self.plan_options.tools_view && !cache.steps.is_empty() {
            cache.update_preview(self, &ctx, revision);
        }
        let mut panels = Panels {
            image: cache.image.as_ref(),
            preview_error: cache.preview_error.as_deref(),
            app: self,
            steps: &cache.steps,
            view: preview,
            active,
            ready,
            print: false,
        };
        layout.show_stage_sidebars(ui, &mut widths, 360., &mut panels);
        let colors = Palette::for_ui(ui);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(if ui.visuals().dark_mode {
                        colors.canvas
                    } else {
                        Color32::from_rgb(246, 245, 242)
                    })
                    .inner_margin(0),
            )
            .show(ui, |ui| {
                workshop_controls::controls(ui);
                let key = "plan/content";
                let area = sidebar::restored_scroll_area(
                    ui,
                    key,
                    egui::ScrollArea::vertical()
                        .id_salt(key)
                        .auto_shrink([false, false]),
                );
                let out = area.show(ui, |ui| {
                    panels.toolbar(ui);
                    let padding = ((ui.available_width() - 960.) * 0.5).max(16.);
                    ui.horizontal_top(|ui| {
                        ui.add_space((padding - ui.spacing().item_spacing.x).max(0.));
                        let width = (ui.available_width() - padding).max(1.);
                        ui.allocate_ui_with_layout(
                            egui::vec2(width, 0.),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(width);
                                ui.add_space(16.);
                                panels.content(ui, message.as_deref());
                            },
                        );
                    });
                });
                sidebar::remember_scroll(ui.ctx(), key, out.state.clamped_offset());
            });
        if panels.print {
            let sections = printable(&cache.steps, &self.doc.model, &self.plan_options);
            self.queue_pdf_export(&ctx, pdf_export::Kind::WorkshopPlan(sections));
        }
        self.plan_sidebar = layout;
        [self.left_inspector_width, self.inspector_width] = widths;
        self.project.plan_cache = cache;
        self.project.cut_view = cuts;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_stage_workshop_mode_tracks_inventory_and_restores_legacy_choices() {
        let mut prefs = Preferences::default();
        assert_eq!(prefs.ideal_tools, Some(false));
        assert!(!prefs.guided());
        prefs.available.insert(ShopTool::TrackSaw);
        assert!(prefs.guided());
        prefs.available.clear();
        prefs.ideal_tools = Some(true);
        assert!(prefs.guided());
        let legacy: Preferences = serde_json::from_str(r#"{"guided_cut":true}"#).unwrap();
        assert_eq!(legacy.ideal_tools, None);
        assert!(legacy.guided());
    }

    #[test]
    #[ignore = "Writes a workshop plan from the bundled project to target/qa"]
    fn example_plan_pdf_preview() {
        let doc: Document =
            serde_json::from_str(include_str!("../../../assets/examples/Example.bup")).unwrap();
        let layout = crate::cutting_layout::Settings::default();
        let cut = crate::cutting_plan::CuttingPlan::collect_with_layout(
            &doc.model,
            &BTreeSet::new(),
            layout,
        )
        .unwrap()
        .view(layout);
        let rows = steps(
            &doc.model,
            Some(&cut),
            &Default::default(),
            Default::default(),
        );
        assert!(rows.iter().any(|step| step.kind == PlanStep::Cut));
        let sections = printable(&rows, &doc.model, &Preferences::default());
        let bytes = crate::estimate_pdf::render_plan(&doc.name, &sections).unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/qa");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("workshop-plan.pdf"), bytes).unwrap();
    }

    #[test]
    fn workshop_pdf_paginates_long_part_lists() {
        let rows = (0..90)
            .map(|n| format!("P{n} · Oak · 500 × 200 × 20 mm"))
            .collect();
        let bytes =
            crate::estimate_pdf::render_plan("工作台", &[("Cut and label parts".into(), rows)])
                .unwrap();
        let pdf = String::from_utf8_lossy(&bytes);
        assert!(pdf.starts_with("%PDF"));
        assert!(pdf.contains("/ActualText <FEFF5DE5>"));
        assert!(pdf.matches("/Type /Page ").count() > 1);
        assert_eq!(
            pdf.matches("/Type /Page ").count(),
            pdf.matches("/Logo Do").count()
        );
    }
}
