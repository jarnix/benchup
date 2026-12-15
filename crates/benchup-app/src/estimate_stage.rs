//! The existing time and cost report, scoped by Estimate's own Parts selection.
use super::*;
use sidebar::{
    DockSection, InspectorHeaderAction, InspectorSection, InspectorSide, SectionContents,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Section {
    Parts,
    Materials,
}

impl Section {
    fn inspector(self) -> InspectorSection {
        match self {
            Self::Parts => InspectorSection::Outliner,
            Self::Materials => InspectorSection::MaterialEstimate,
        }
    }
}

impl DockSection for Section {
    type Visibility = ();
    const SECTIONS: &'static [Self] = &[Self::Parts, Self::Materials];
    const ID_SALT: &'static str = "estimate_stage";

    fn index(self) -> usize {
        self as usize
    }

    fn key(self) -> &'static str {
        match self {
            Self::Parts => "estimate_stage/parts",
            Self::Materials => "estimate_stage/materials",
        }
    }

    fn title(self) -> &'static str {
        DockSection::title(self.inspector())
    }

    fn default_open(self) -> bool {
        true
    }

    fn default_side(self) -> InspectorSide {
        match self {
            Self::Parts => InspectorSide::Left,
            Self::Materials => InspectorSide::Right,
        }
    }

    fn scroll_key(side: InspectorSide) -> &'static str {
        match side {
            InspectorSide::Left => "estimate_stage/left",
            InspectorSide::Right => "estimate_stage/right",
        }
    }

    fn header_action(self) -> InspectorHeaderAction {
        self.inspector().header_action()
    }

    fn flush_body(self) -> bool {
        self.inspector().flush_body()
    }
}

struct Sections<'a>(&'a mut BenchUpApp);

impl SectionContents<Section> for Sections<'_> {
    fn sidebar_list(&self, section: Section) -> Option<sidebar::SidebarList<Self>> {
        (section == Section::Parts).then(|| sidebar::SidebarList::new(
            section, self.0.doc.model.objects.len(), |host: &mut Self| host.0.parts_search_input(),
        ))
    }

    fn section_contents(&mut self, ui: &mut egui::Ui, section: Section, fill_pane: bool) {
        self.0.section_contents(ui, section.inspector(), fill_pane);
    }


    fn has_footer(&self, side: InspectorSide) -> bool {
        side == InspectorSide::Right
    }

    fn section_footer(&mut self, ui: &mut egui::Ui, _side: InspectorSide) {
        if workshop_controls::export_pdf_button(ui, !self.0.project.blocked()).clicked() {
            self.0.export_time_estimates(ui.ctx());
        }
    }

    fn section_header_action(&mut self, ui: &mut egui::Ui, section: Section, rect: Rect) {
        self.0.section_header_action(ui, section.inspector(), rect);
    }
}

impl BenchUpApp {
    pub(super) fn estimate_stage(&mut self, ui: &mut egui::Ui) {
        self.viewport = Rect::NOTHING;
        let mut layout = std::mem::take(&mut self.estimate_sidebar);
        let mut widths = [self.left_inspector_width, self.inspector_width];
        layout.show_stage_sidebars(ui, &mut widths, 360., &mut Sections(self));
        self.estimate_sidebar = layout;
        [self.left_inspector_width, self.inspector_width] = widths;

        workshop_controls::report_page(ui, "estimate_stage/report", tr!("sidebar.time_cost_estimates"), |ui| {
            self.time_estimate_report_contents(ui, time_estimates::ReportLayout::Page);
        });
    }
}
