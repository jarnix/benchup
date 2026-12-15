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
}

pub(super) fn border(ui: &egui::Ui) -> Stroke {
    Stroke::new(1., ControlPalette::for_ui(ui).border)
}

pub(super) fn muted(ui: &egui::Ui) -> Color32 {
    ControlPalette::for_ui(ui).muted
}

pub(super) fn label_font(size: f32) -> FontId {
    FontId::new(
        size,
        egui::FontFamily::Name(crate::theme::SIDEBAR_TITLE_FONT.into()),
    )
}

pub(super) fn tile_grid<T: Copy>(
    ui: &mut egui::Ui,
    choices: &[T],
    mut draw: impl FnMut(&mut egui::Ui, T, Vec2),
) {
    ui.scope(|ui| {
        const GAP: f32 = 6.;
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        let available = ui.available_width();
        let columns = ((available + GAP) / (52. + GAP)).floor().clamp(1., 4.) as usize;
        // Balance the last row without adding another row or narrowing the tiles.
        let rows = choices.len().div_ceil(columns).max(1);
        let columns = choices.len().div_ceil(rows).max(1);
        let width = ((available + GAP) / columns as f32 - GAP).max(1.);
        for row in choices.chunks(columns) {
            ui.horizontal(|ui| {
                for &choice in row {
                    draw(ui, choice, egui::vec2(width, 64.));
                }
            });
        }
    });
}

pub(super) fn tile(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    size: Vec2,
    paint_icon: impl FnOnce(&egui::Ui, Rect, Color32),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), selected, label)
    });
    let colors = ControlPalette::for_ui(ui);
    let ink = if selected || response.hovered() {
        colors.ink
    } else {
        colors.muted
    };
    let (fill, stroke) = colors.choice(response.widget_state(), selected);
    ui.painter()
        .rect(rect.shrink(0.5), 8, fill, stroke, egui::StrokeKind::Inside);
    let mut job = egui::text::LayoutJob::simple(
        label.to_owned(),
        label_font(11.),
        ink,
        (size.x - 8.).max(1.),
    );
    job.halign = egui::Align::Center;
    let galley = ui.painter().layout_job(job);
    let y = (rect.height() - 18. - 4. - galley.size().y) * 0.5;
    paint_icon(
        ui,
        Rect::from_center_size(
            egui::pos2(rect.center().x, rect.top() + y + 9.),
            Vec2::splat(18.),
        ),
        ink,
    );
    ui.painter().galley(
        egui::pos2(rect.center().x, rect.top() + y + 22.),
        galley,
        ink,
    );
    response
}

pub(super) fn group(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    crate::theme::segment_group_sized(ui, 2, 28., egui::vec2(8., 4.), add);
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

pub(super) fn section_title(ui: &egui::Ui, text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text)
        .font(crate::theme::sidebar_title_font(ui.style()))
        .size(15.)
        .variation(b"wght", 700.)
}

pub(super) fn report_card(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    let colors = crate::theme::Palette::for_ui(ui);
    egui::Frame::new()
        .fill(crate::theme::Palette::sidebar_fill(ui))
        .stroke(Stroke::new(1., colors.border))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            contents(ui);
        });
}

pub(super) fn report_page(
    ui: &mut egui::Ui, scroll_key: &'static str, title: &str, contents: impl FnOnce(&mut egui::Ui),
) {
    let colors = Palette::for_ui(ui);
    let background = if ui.visuals().dark_mode {
        colors.paper.lerp_to_gamma(Color32::BLACK, 0.24)
    } else {
        colors.canvas
    };
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(background))
        .show(ui, |ui| {
            let area = sidebar::restored_scroll_area(
                ui,
                scroll_key,
                egui::ScrollArea::vertical()
                    .id_salt(scroll_key)
                    .auto_shrink([false, false]),
            );
            let output = area.show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(28, 24)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing = egui::vec2(8., 8.);
                    ui.text_label(egui::RichText::new(title)
                        .font(sidebar_title_font(ui.style())).size(18.).variation(b"wght", 700.).color(colors.ink));
                    contents(ui);
                });
            });
            sidebar::remember_scroll(ui.ctx(), scroll_key, output.state.clamped_offset());
        });
}

pub(super) fn export_pdf_button(ui: &mut egui::Ui, enabled: bool) -> egui::Response {
    ui.with_layout(egui::Layout::top_down_justified(egui::Align::Center), |ui| {
        crate::modal::primary_button_with_icon(ui, tr!("common.export_pdf"), enabled, Some("export_pdf"))
    }).inner
}
