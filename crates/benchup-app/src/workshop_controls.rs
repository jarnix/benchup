//! Visual treatment for workshop controls. Docking and model state stay with the stage.
use super::*;

pub(super) fn controls(ui: &mut egui::Ui) {
    let family = crate::theme::sidebar_title_font(ui.style()).family;
    let style = ui.style_mut();
    for (kind, size) in [
        (egui::TextStyle::Body, 13.),
        (egui::TextStyle::Button, 13.),
        (egui::TextStyle::Small, 11.5),
    ] {
        style
            .text_styles
            .insert(kind, FontId::new(size, family.clone()));
    }
    style.spacing.item_spacing = egui::vec2(6., 6.);
    style.spacing.button_padding = egui::vec2(8., 4.);
    style.spacing.interact_size.y = 28.;
    let colors = &mut style.visuals;
    let line = if colors.dark_mode {
        colors.widgets.noninteractive.bg_stroke.color
    } else {
        Color32::from_rgb(217, 213, 205)
    };
    colors.widgets.noninteractive.bg_stroke = Stroke::new(1., line);
    colors.widgets.inactive.bg_stroke = Stroke::new(1., line);
    for state in [
        &mut colors.widgets.inactive,
        &mut colors.widgets.hovered,
        &mut colors.widgets.active,
    ] {
        state.corner_radius = 8.into();
    }
}

pub(super) fn group(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(Palette::sidebar_fill(ui))
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(9)
        .inner_margin(3)
        .show(ui, add);
}

/// The badge, title and secondary line share one keyboard-accessible hit target.
pub(super) fn list_row(
    ui: &mut egui::Ui,
    badge: &str,
    title: &str,
    detail: &str,
    selected: bool,
) -> egui::Response {
    let colors = Palette::for_ui(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 44.), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::RadioButton,
            ui.is_enabled(),
            selected,
            format!("{title} {detail}"),
        )
    });
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
    let fill = if selected {
        colors.selected
    } else if response.hovered() {
        colors.hovered
    } else {
        Color32::TRANSPARENT
    };
    painter.rect_filled(rect, 8, fill);
    if response.has_focus() {
        painter.rect_stroke(
            rect.shrink(0.5),
            8,
            Stroke::new(1., colors.accent),
            egui::StrokeKind::Inside,
        );
    }
    let center = egui::pos2(rect.left() + 19., rect.center().y);
    painter.circle(
        center,
        11.,
        Palette::sidebar_fill(ui),
        ui.visuals().widgets.noninteractive.bg_stroke,
    );
    let family = crate::theme::sidebar_title_font(ui.style()).family;
    painter.text(
        center,
        Align2::CENTER_CENTER,
        badge,
        FontId::new(11., family.clone()),
        colors.muted,
    );
    let x = rect.left() + 40.;
    let title_y = if detail.is_empty() {
        rect.center().y
    } else {
        rect.top() + 14.
    };
    painter.text(
        egui::pos2(x, title_y),
        Align2::LEFT_CENTER,
        title,
        FontId::new(13., family.clone()),
        colors.ink,
    );
    if !detail.is_empty() {
        painter.text(
            egui::pos2(x, rect.top() + 31.),
            Align2::LEFT_CENTER,
            detail,
            FontId::new(11.5, family),
            colors.muted,
        );
    }
    response.on_hover_text(title)
}
