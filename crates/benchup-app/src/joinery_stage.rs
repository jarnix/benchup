use super::*;
use sidebar::{DockSection, InspectorSide, SectionContents};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum JoinerySection {
    Outliner,
    Editor,
    Joints,
}

impl DockSection for JoinerySection {
    type Visibility = ();
    const SECTIONS: &'static [Self] = &[Self::Outliner, Self::Editor, Self::Joints];
    const ID_SALT: &'static str = "joinery_stage";

    fn index(self) -> usize {
        self as usize
    }

    fn key(self) -> &'static str {
        match self {
            Self::Outliner => "joinery_stage/outliner",
            Self::Joints => "joinery_stage/joints",
            Self::Editor => "joinery_stage/editor",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Outliner => tr!("sidebar.outliner"),
            Self::Joints => tr!("sidebar.joints"),
            Self::Editor => tr!("joinery.wood_joinery"),
        }
    }

    fn default_open(self) -> bool {
        true
    }

    fn default_side(self) -> InspectorSide {
        match self {
            Self::Outliner | Self::Joints => InspectorSide::Left,
            Self::Editor => InspectorSide::Right,
        }
    }

    fn scroll_key(side: InspectorSide) -> &'static str {
        match side {
            InspectorSide::Left => "joinery_stage/left",
            InspectorSide::Right => "joinery_stage/right",
        }
    }

    fn flush_body(self) -> bool {
        self == Self::Outliner
    }
}

impl SectionContents<JoinerySection> for BenchUpApp {
    fn section_contents(&mut self, ui: &mut egui::Ui, section: JoinerySection, fill_pane: bool) {
        match section {
            JoinerySection::Outliner => self.outliner_contents(ui, fill_pane),
            JoinerySection::Joints => self.stage_joint_list(ui),
            JoinerySection::Editor => self.wood_joinery_contents(ui),
        }
    }
}

impl BenchUpApp {
    pub(super) fn joinery_stage_sidebars(&mut self, ui: &mut egui::Ui) {
        self.connection_sidebar_selection(ui.ctx());
        if self.inspector {
            let mut layout = std::mem::take(&mut self.joinery_sidebar);
            let mut widths = [self.left_inspector_width, self.inspector_width];
            layout.show_stage_sidebars(ui, &mut widths, 300., self);
            self.joinery_sidebar = layout;
            [self.left_inspector_width, self.inspector_width] = widths;
        }
    }
}
