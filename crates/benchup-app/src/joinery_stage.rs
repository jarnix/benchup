use super::*;
use benchup_core::connections::ConnectionOperation;
use sidebar::{DockSection, InspectorSide, SectionContents};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum JoinerySection {
    Outliner,
    Editor,
    Joints,
    Contacts,
}

impl DockSection for JoinerySection {
    type Visibility = ();
    const SECTIONS: &'static [Self] = &[Self::Outliner, Self::Editor, Self::Joints, Self::Contacts];
    const ID_SALT: &'static str = "joinery_stage";

    fn index(self) -> usize {
        self as usize
    }

    fn key(self) -> &'static str {
        match self {
            Self::Outliner => "joinery_stage/outliner",
            Self::Joints => "joinery_stage/joints",
            Self::Contacts => "joinery_stage/contacts",
            Self::Editor => "joinery_stage/editor",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Outliner => tr!("sidebar.outliner"),
            Self::Joints => tr!("sidebar.joints"),
            Self::Contacts => tr!("joinery.contacts"),
            Self::Editor => tr!("joinery.wood_joinery"),
        }
    }

    // Keep the serialized variant so old split layouts can be restored.
    fn visible(self, _: ()) -> bool {
        self != Self::Outliner
    }

    fn default_open(self) -> bool {
        !matches!(self, Self::Outliner | Self::Contacts)
    }

    fn default_side(self) -> InspectorSide {
        match self {
            Self::Contacts | Self::Outliner | Self::Joints => InspectorSide::Left,
            Self::Editor => InspectorSide::Right,
        }
    }

    fn scroll_key(side: InspectorSide) -> &'static str {
        match side {
            InspectorSide::Left => "joinery_stage/left",
            InspectorSide::Right => "joinery_stage/right",
        }
    }

    fn header_action(self) -> sidebar::InspectorHeaderAction {
        if self == Self::Joints {
            sidebar::InspectorHeaderAction::AddBeforeChevron
        } else {
            sidebar::InspectorHeaderAction::None
        }
    }

    fn flush_body(self) -> bool {
        self == Self::Outliner
    }
}

impl SectionContents<JoinerySection> for BenchUpApp {
    fn context_title(&self, section: JoinerySection) -> Option<String> {
        if section != JoinerySection::Editor {
            return None;
        }
        let members = self.joinery_edit_members()?;
        Some(
            members
                .map(|id| {
                    self.doc
                        .model
                        .objects
                        .get(&id)
                        .map(|p| p.name.trim())
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .unwrap_or_else(|| tr!("outliner.entity_number", id = id))
                })
                .join(" → "),
        )
    }

    fn section_count(&self, section: JoinerySection) -> Option<usize> {
        (section == JoinerySection::Joints).then(|| {
            self.doc
                .model
                .connections
                .values()
                .filter(|joint| {
                    matches!(joint.operation, ConnectionOperation::Joinery(_))
                        && joinery::joint_in_view(&self.doc.model, joint)
                        && joint
                            .members
                            .iter()
                            .all(|id| !self.doc.model.is_hidden(*id))
                })
                .count()
        })
    }

    fn section_header_action(&mut self, ui: &mut egui::Ui, section: JoinerySection, rect: Rect) {
        if section == JoinerySection::Joints
            && ui
                .put(rect, egui::Button::new("+").frame_when_inactive(false))
                .on_hover_text(tr!("joinery.create_joinery"))
                .clicked()
        {
            self.selected.clear();
            self.joinery_dialog = Default::default();
            self.set_tool(Tool::Select);
            sidebar::set_section_open(ui.ctx(), "joinery_stage/editor", true);
        }
    }

    fn section_contents(&mut self, ui: &mut egui::Ui, section: JoinerySection, fill_pane: bool) {
        let family = crate::theme::sidebar_title_font(ui.style()).family;
        for text_style in [
            egui::TextStyle::Body,
            egui::TextStyle::Button,
            egui::TextStyle::Small,
        ] {
            if let Some(font) = ui.style_mut().text_styles.get_mut(&text_style) {
                font.family = family.clone();
            }
        }
        match section {
            JoinerySection::Outliner => self.outliner_contents(ui, fill_pane),
            JoinerySection::Joints => self.stage_joint_list(ui),
            JoinerySection::Contacts => self.stage_contacts(ui),
            JoinerySection::Editor => {
                ui.spacing_mut().interact_size.y = 20.;
                ui.spacing_mut().item_spacing.y = 6.;
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(4, 0))
                    .show(ui, |ui| self.wood_joinery_contents(ui));
            }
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
