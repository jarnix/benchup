use super::*;
use sidebar::{
    DockSection, InspectorHeaderAction, InspectorSection, InspectorSide, SectionContents,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ShapingSection {
    Routes,
    Outliner,
    Tools,
    Editor,
    Estimate,
    History,
    CrossSection,
}

impl DockSection for ShapingSection {
    type Visibility = ();
    const SECTIONS: &'static [Self] = &[
        Self::Routes,
        Self::Outliner,
        Self::Tools,
        Self::Editor,
        Self::Estimate,
        Self::History,
        Self::CrossSection,
    ];
    const ID_SALT: &'static str = "shaping_stage";

    fn index(self) -> usize {
        self as usize
    }

    fn key(self) -> &'static str {
        match self {
            Self::Routes => "shaping/routes",
            Self::Outliner => "shaping/outliner",
            Self::Tools => "shaping/tools",
            Self::Editor => "shaping/editor",
            Self::Estimate => "shaping/estimate",
            Self::History => "shaping/history",
            Self::CrossSection => "shaping/cross_section",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Routes => tr!("app.main_section.shaping"),
            Self::Outliner => tr!("sidebar.outliner"),
            Self::Tools => tr!("app.tools"),
            Self::Editor => tr!("router.router"),
            Self::Estimate => tr!("time_estimates.router_whole_project"),
            Self::History => tr!("sidebar.history"),
            Self::CrossSection => tr!("view_controls.sections"),
        }
    }

    fn default_open(self) -> bool {
        matches!(self, Self::Editor | Self::Routes | Self::Estimate)
    }

    fn default_side(self) -> InspectorSide {
        match self {
            Self::Routes | Self::Outliner => InspectorSide::Left,
            _ => InspectorSide::Right,
        }
    }

    fn scroll_key(side: InspectorSide) -> &'static str {
        match side {
            InspectorSide::Left => "shaping/left",
            InspectorSide::Right => "shaping/right",
        }
    }

    fn header_action(self) -> InspectorHeaderAction {
        if self == Self::Outliner {
            InspectorSection::Outliner.header_action()
        } else {
            InspectorHeaderAction::None
        }
    }

    fn flush_body(self) -> bool {
        self == Self::Outliner
    }
}

impl SectionContents<ShapingSection> for BenchUpApp {
    fn section_contents(&mut self, ui: &mut egui::Ui, section: ShapingSection, fill_pane: bool) {
        workshop_controls::controls(ui);
        match section {
            ShapingSection::Routes => self.shaping_routes(ui),
            ShapingSection::Outliner => self.outliner_contents(ui, fill_pane),
            ShapingSection::Editor => self.router_contents(ui),
            ShapingSection::Estimate => self.shaping_estimate_contents(ui),
            ShapingSection::History => self.history_contents(ui),
            ShapingSection::CrossSection => self.section_controls(ui),
            ShapingSection::Tools => {
                ui.text_weak(tr!("shaping.cut_outline"));
                workshop_controls::group(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for tool in [
                            Tool::Router,
                            Tool::Arc,
                            Tool::Freehand,
                            Tool::Circle,
                            Tool::PushPull,
                        ] {
                            let icon = egui::Atom::paint(egui::vec2(18., 18.), move |ui, args| {
                                icons::ui_tool(ui.painter(), args.rect, tool);
                            });
                            if ui
                                .add(
                                    egui::Button::selectable(
                                        self.tool == tool,
                                        (icon, tool.label()),
                                    )
                                    .min_size(egui::vec2(0., 32.))
                                    .corner_radius(6),
                                )
                                .on_hover_text(tool.instructions())
                                .clicked()
                            {
                                self.router.brush = false;
                                self.set_tool(tool);
                            }
                        }
                    });
                });
            }
        }
    }

    fn section_count(&self, section: ShapingSection) -> Option<usize> {
        match section {
            ShapingSection::Routes => Some(self.doc.model.routes.len()),
            ShapingSection::Outliner => self.section_count(InspectorSection::Outliner),
            _ => None,
        }
    }

    fn section_header_action(&mut self, ui: &mut egui::Ui, section: ShapingSection, rect: Rect) {
        if section == ShapingSection::Outliner {
            self.section_header_action(ui, InspectorSection::Outliner, rect);
        }
    }

    fn take_scroll_request(&mut self, section: ShapingSection) -> bool {
        section == ShapingSection::Editor && std::mem::take(&mut self.router_editor.scroll_to)
    }
}

impl BenchUpApp {
    fn shaping_routes(&mut self, ui: &mut egui::Ui) {
        if self.doc.model.routes.is_empty() {
            ui.text_weak(tr!("shaping.no_routes"));
            return;
        }
        let revision = self.document_revision(ui.ctx());
        let model = &self.doc.model;
        let entities = &mut self.outliner_cache.entities;
        entities.update_for_revision(model, revision);
        let hint = tr!("shaping.search_routes");
        ui.add(
            egui::TextEdit::singleline(&mut self.shaping_filter)
                .hint_text(hint)
                .margin(egui::Margin::symmetric(10, 7))
                .desired_width(f32::INFINITY),
        )
        .accessible_name(hint);
        let query = self.shaping_filter.trim().to_lowercase();
        let mut matched = false;
        let mut picked = None;
        let mut groups = std::collections::BTreeMap::new();
        for (&id, settings) in &model.routes {
            let state = entities.get(id);
            let key = (
                entities.parent(id),
                entities.parent(id).is_none().then_some(id),
                settings.profile as u8,
                settings.width.to_bits(),
                settings.depth.to_bits(),
                settings.offset.to_bits(),
                settings.angle_degrees.to_bits(),
                settings.reverse,
                state.hidden,
                state.locked,
            );
            groups.entry(key).or_insert_with(BTreeSet::new).insert(id);
        }
        for edges in groups.into_values() {
            let id = *edges.first().unwrap();
            let settings = &model.routes[&id];
            let parent = entities.parent(id);
            let edge = if edges.len() == 1 {
                tr!("router.edge", id = id)
            } else {
                tr!("shaping.edge_count", count = edges.len())
            };
            let detail = parent
                .and_then(|parent| model.objects.get(&parent))
                .map_or_else(|| edge.clone(), |piece| format!("{} · {edge}", piece.name));
            let size = crate::cutting_plan::metric_length((settings.width * 10000.).round() as u64);
            let profile = format!("{} · {size}", settings.profile.label());
            if !query.is_empty()
                && !format!("{profile} {detail}")
                    .to_lowercase()
                    .contains(&query)
            {
                continue;
            }
            matched = true;
            let state = entities.get(id);
            let enabled = self.history_preview.is_none() && !state.hidden && !state.locked;
            let row = ui
                .add_enabled_ui(enabled, |ui| {
                    let row = workshop_controls::list_row(
                        ui,
                        "",
                        &profile,
                        &detail,
                        !self.selected.is_disjoint(&edges),
                    );
                    let icon = Rect::from_center_size(
                        egui::pos2(row.rect.left() + 19., row.rect.center().y),
                        Vec2::splat(15.),
                    );
                    icons::ui_tool(ui.painter(), icon, Tool::Router);
                    row
                })
                .inner;
            if row.clicked() {
                picked = Some((parent, edges));
            }
        }
        if !matched {
            ui.text_weak(tr!("shaping.no_matches"));
        }
        if let Some((parent, edges)) = picked {
            self.navigate_context(parent, ui.ctx());
            self.inspect_router_edges(edges, ui.ctx());
        }
    }

    pub(super) fn shaping_stage_sidebars(&mut self, ui: &mut egui::Ui) {
        self.reveal_router_section(ui.ctx());
        if self.inspector {
            let mut layout = std::mem::take(&mut self.shaping_sidebar);
            let mut widths = [self.left_inspector_width, self.inspector_width];
            layout.show_stage_sidebars(ui, &mut widths, 300., self);
            self.shaping_sidebar = layout;
            [self.left_inspector_width, self.inspector_width] = widths;
        }
    }
}
