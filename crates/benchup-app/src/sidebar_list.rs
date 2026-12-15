//! Searchable lists in docked sections. Docking owns the header and its hit targets.
use super::*;
use crate::theme::ControlPalette;
use egui::AtomExt as _;

/// The header slots and search binding for a stage's list. Rows stay with their model.
pub(in crate::app) struct SidebarList<H: ?Sized> {
    pub(super) title: &'static str,
    pub(super) total: Option<usize>,
    pub(super) controls: InspectorHeaderAction,
    search: fn(&mut H) -> ListSearch<'_>,
}

impl<H: ?Sized> SidebarList<H> {
    pub(in crate::app) fn new(
        section: impl DockSection,
        total: impl Into<Option<usize>>,
        search: fn(&mut H) -> ListSearch<'_>,
    ) -> Self {
        Self {
            title: section.title(),
            total: total.into(),
            controls: section.header_action(),
            search,
        }
    }

    pub(super) fn show(
        &self,
        ui: &mut egui::Ui,
        host: &mut H,
        rows: impl FnOnce(&mut H, &mut egui::Ui),
    ) {
        (self.search)(host).show(ui);
        rows(host, ui);
    }
}

pub(in crate::app) struct ListSearch<'a> {
    id: &'static str,
    hint: &'static str,
    value: &'a mut String,
    focus: bool,
    help: Option<&'static str>,
}

impl<'a> ListSearch<'a> {
    pub(in crate::app) fn new(id: &'static str, hint: &'static str, value: &'a mut String) -> Self {
        Self {
            id,
            hint,
            value,
            focus: false,
            help: None,
        }
    }

    pub(super) fn with_focus(mut self, focus: bool) -> Self {
        self.focus = focus;
        self
    }

    pub(super) fn with_help(mut self, help: &'static str) -> Self {
        self.help = Some(help);
        self
    }

    pub(in crate::app) fn show(self, ui: &mut egui::Ui) {
        let edit = egui::TextEdit::singleline(self.value).id(egui::Id::unique(self.id));
        let response = search_field(ui, self.hint, edit)
            .response
            .accessible_name(self.hint);
        if self.focus {
            response.request_focus();
            response.scroll_to_me(Some(egui::Align::Center));
        }
        if let Some(help) = self.help {
            response.on_hover_text(help);
        }
        ui.add_space(4.);
    }
}

pub(in crate::app) fn search_field(
    ui: &mut egui::Ui,
    hint: &str,
    edit: egui::TextEdit<'_>,
) -> egui::WidgetAtomResponse {
    let colors = ControlPalette::for_ui(ui);
    ui.scope(|ui| {
        ui.spacing_mut().icon_spacing = 8.;
        edit.font(FontId::new(
            13.,
            crate::theme::sidebar_title_font(ui.style()).family,
        ))
        .align(Align2::LEFT_CENTER)
        .min_size(egui::vec2(0., 32.))
        .prefix(
            egui::Atom::paint(Vec2::splat(16.), move |ui, args| {
                icons::sized_line_icon(
                    ui.painter(),
                    args.rect.center(),
                    "search",
                    colors.muted,
                    22.,
                );
            })
            .atom_align(Align2::CENTER_CENTER),
        )
        .hint_text(hint.to_owned())
        .desired_width(f32::INFINITY)
        .margin(egui::Margin::symmetric(9, 0))
        .show(ui)
        .response
    })
    .inner
}
