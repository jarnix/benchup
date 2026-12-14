//! Workshop sequence derived from the same visible pieces and marks as the cut list.
use super::*;
use crate::cutting_plan::{CutReport, CutView, piece_mark};
use benchup_core::{connections::ConnectionOperation, document::PlanStep};
use serde::{Deserialize, Serialize};
use sidebar::{DockSection, InspectorSide, SectionContents};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Section {
    Steps,
    Workshop,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    step: PlanStep,
    tools_view: bool,
    guided_cut: bool,
    available: BTreeSet<ShopTool>,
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
            let guided = options.guided_cut;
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

struct Panels<'a> {
    app: &'a mut BenchUpApp,
    steps: &'a [Step],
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
        if ui.checkbox(&mut has, tool.title()).changed() {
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
                        ui.horizontal(|ui| {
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
                    });
                    if !self.app.plan_options.tools_view
                        && self
                            .steps
                            .get(self.active)
                            .is_some_and(|s| s.kind == PlanStep::Cut)
                    {
                        workshop_controls::group(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.selectable_value(
                                    &mut self.app.plan_options.guided_cut,
                                    false,
                                    tr!("plan.hand_saw"),
                                );
                                ui.selectable_value(
                                    &mut self.app.plan_options.guided_cut,
                                    true,
                                    tr!("plan.track_saw"),
                                );
                            });
                        });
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
                .flat_map(|s| s.tools(self.app.plan_options.guided_cut).iter().copied())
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
                    .filter(|s| s.tools(self.app.plan_options.guided_cut).contains(&tool))
                    .map(Step::title)
                    .collect::<Vec<_>>();
                ui.text_weak(uses.join(" · "));
                ui.separator();
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.text_weak(tr!(
                "plan.position",
                current = self.active + 1,
                total = self.steps.len()
            ));
            if ui
                .add_enabled(self.active > 0, egui::Button::new(tr!("plan.previous")))
                .clicked()
            {
                self.select(self.active - 1);
            }
            if ui
                .add_enabled(
                    self.active + 1 < self.steps.len(),
                    egui::Button::new(tr!("plan.next")),
                )
                .clicked()
            {
                self.select(self.active + 1);
            }
        });
        let step = &self.steps[self.active];
        ui.heading(step.title());
        ui.text_label(step.instruction(self.app.plan_options.guided_cut));
        let mut done = self.done(step);
        if ui.checkbox(&mut done, tr!("plan.done")).changed() {
            self.app.set_plan_done(ui.ctx(), step.kind, done);
        }
        ui.add_space(8.);
        if step.kind == PlanStep::Cut
            && let Some(view) = self.view
        {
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
        let colors = Palette::for_ui(ui);
        egui::Frame::new()
            .fill(colors.paper)
            .stroke(Stroke::new(1., colors.border))
            .corner_radius(8.)
            .inner_margin(14.)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (index, row) in step.rows.iter().enumerate() {
                    if index > 0 {
                        ui.separator();
                    }
                    ui.text_label(row);
                }
            });
    }
}

impl SectionContents<Section> for Panels<'_> {
    fn section_count(&self, section: Section) -> Option<usize> {
        (section == Section::Steps).then_some(self.steps.len())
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
                for (i, step) in self.steps.iter().enumerate() {
                    let badge = if self.done(step) {
                        "✓".to_string()
                    } else {
                        (i + 1).to_string()
                    };
                    let tools = step
                        .tools(self.app.plan_options.guided_cut)
                        .iter()
                        .map(|tool| tool.title())
                        .collect::<Vec<_>>()
                        .join(" · ");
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
                    if step.tools(self.app.plan_options.guided_cut).is_empty() {
                        ui.text_weak(tr!("plan.finish_help"));
                    }
                    for &tool in step.tools(self.app.plan_options.guided_cut) {
                        self.tool(ui, tool);
                    }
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
            Section::Reports => {
                self.print |= ui
                    .add_enabled(
                        !self.steps.is_empty() && self.ready,
                        egui::Button::new(tr!("plan.print")),
                    )
                    .clicked();
                if ui
                    .add_enabled(
                        self.steps.iter().any(|s| s.kind == PlanStep::Cut),
                        egui::Button::new(tr!("projects.workshop_labels")),
                    )
                    .clicked()
                {
                    self.app
                        .export_cut_report(ui.ctx(), CutReport::WorkshopLabels, false);
                }
                if ui.button(tr!("app.main_section.cut_list")).clicked() {
                    self.app.main_section = MainSection::CutList;
                }
            }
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
        let mut panels = Panels {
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
            .frame(egui::Frame::new().fill(colors.canvas).inner_margin(0))
            .show(ui, |ui| {
                workshop_controls::controls(ui);
                panels.toolbar(ui);
                let key = "plan/content";
                let area = sidebar::restored_scroll_area(
                    ui,
                    key,
                    egui::ScrollArea::vertical().id_salt(key),
                );
                let out = area.show(ui, |ui| {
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
