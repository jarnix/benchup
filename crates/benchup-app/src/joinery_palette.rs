//! Native controls using the workshop prototype's monochrome icon strip.
use super::*;

pub(super) fn icon(ui: &egui::Ui, index: usize, rect: Rect, color: Color32) {
    let key = egui::Id::unique("joinery_workshop_icons");
    let atlas = ui
        .ctx()
        .data_mut(|d| d.get_temp::<egui::TextureHandle>(key))
        .unwrap_or_else(|| {
            let image =
                image::load_from_memory(include_bytes!("../../../assets/joinery-tools.png"))
                    .expect("bundled workshop icons")
                    .to_rgba8();
            let texture = ui.ctx().load_texture(
                "joinery tools",
                egui::ColorImage::from_rgba_unmultiplied(
                    [image.width() as usize, image.height() as usize],
                    image.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            );
            ui.ctx().data_mut(|d| d.insert_temp(key, texture.clone()));
            texture
        });
    let uv = Rect::from_min_max(
        egui::pos2(index as f32 / 15., 0.),
        egui::pos2((index + 1) as f32 / 15., 1.),
    );
    ui.painter().image(atlas.id(), rect, uv, color);
}

pub(super) fn eye(color: Color32) -> egui::Atom<'static> {
    egui::Atom::paint(Vec2::splat(16.), move |ui, args| {
        icon(ui, 11, args.rect, color)
    })
}

pub(super) fn move_arrows(color: Color32) -> egui::Atom<'static> {
    egui::Atom::paint(Vec2::splat(16.), move |ui, args| {
        icon(ui, 12, args.rect, color)
    })
}

pub(super) fn glyph(kind: JointKind) -> usize {
    match kind {
        JointKind::MortiseTenon => 1,
        JointKind::Dowel => 2,
        JointKind::PocketScrew => 4,
        JointKind::Domino | JointKind::Groove | JointKind::TongueGroove => 3,
        JointKind::Dovetail => 5,
        JointKind::HalfLap | JointKind::Rabbet => 6,
        JointKind::Finger => 7,
        JointKind::Biscuit => 9,
        JointKind::LooseTongue => 8,
    }
}

pub(super) fn border(ui: &egui::Ui) -> Stroke {
    Stroke::new(
        1.,
        if ui.visuals().dark_mode {
            ui.visuals().widgets.noninteractive.bg_stroke.color
        } else {
            Color32::from_rgb(217, 213, 205)
        },
    )
}

pub(super) fn quiet_fill(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        ui.visuals().faint_bg_color
    } else {
        Color32::from_rgb(245, 244, 241)
    }
}

pub(super) fn muted(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        ui.visuals().weak_text_color()
    } else {
        Color32::from_rgb(108, 115, 127)
    }
}

pub(super) fn short_label(kind: JointKind, rail: bool) -> &'static str {
    match kind {
        JointKind::MortiseTenon if rail => tr!("joinery.tool_mortise"),
        JointKind::MortiseTenon => tr!("joinery.tile_mortise"),
        JointKind::Domino => tr!("joinery.tile_loose_tenon"),
        JointKind::PocketScrew if rail => tr!("joinery.tool_screws"),
        JointKind::Finger if rail => tr!("joinery.tool_finger"),
        _ => kind.label(),
    }
}

pub(super) fn label_font(size: f32) -> FontId {
    FontId::new(
        size,
        egui::FontFamily::Name(crate::theme::SIDEBAR_TITLE_FONT.into()),
    )
}

pub(super) fn group_heading(ui: &mut egui::Ui, title: &str, unit: Option<&str>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 18.;
        ui.label(
            RichText::new(title.to_uppercase())
                .font(label_font(11.))
                .strong()
                .color(muted(ui)),
        );
        if let Some(unit) = unit {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(unit.trim()).size(11.).color(muted(ui)));
            });
        }
    });
    ui.add_space(2.);
}

pub(super) fn tile(
    ui: &mut egui::Ui,
    index: usize,
    label: &str,
    selected: bool,
    size: Vec2,
    outlined: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), selected, label)
    });
    let visuals = ui.visuals();
    let accent = if visuals.dark_mode {
        Color32::from_rgb(255, 128, 118)
    } else {
        Color32::from_rgb(207, 55, 46)
    };
    let ink = if selected { accent } else { muted(ui) };
    let fill = if selected {
        if visuals.dark_mode {
            Color32::from_rgb(84, 52, 50)
        } else {
            Color32::from_rgb(251, 232, 229)
        }
    } else if response.hovered() {
        visuals.widgets.hovered.weak_bg_fill
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if outlined {
        Stroke::new(1., if selected { accent } else { border(ui).color })
    } else {
        Stroke::NONE
    };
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
    icon(
        ui,
        index,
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

pub(super) fn selector(ui: &mut egui::Ui, current: &mut JointKind) {
    use JointKind::*;
    let choices = [
        MortiseTenon,
        Dowel,
        Domino,
        PocketScrew,
        Dovetail,
        HalfLap,
        Finger,
        Groove,
        Biscuit,
        Rabbet,
        TongueGroove,
        LooseTongue,
    ];
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(6.);
        let cols = ((ui.available_width() + 6.) / 58.).floor().clamp(1., 4.) as usize;
        let width = (ui.available_width() - 6. * (cols - 1) as f32) / cols as f32;
        let mut draw = |ui: &mut egui::Ui, options: &[JointKind]| {
            for row in options.chunks(cols) {
                ui.horizontal(|ui| {
                    for &kind in row {
                        let size = egui::vec2(width, 64.);
                        if tile(
                            ui,
                            glyph(kind),
                            short_label(kind, false),
                            *current == kind,
                            size,
                            true,
                        )
                        .on_hover_text(kind.label())
                        .clicked()
                        {
                            *current = kind;
                        }
                    }
                });
            }
        };
        draw(ui, &choices[..8]);
        sidebar::inspector_section(
            ui,
            tr!("joinery.other_profiles"),
            "joinery_stage/more_joint_types",
            false,
            |ui| draw(ui, &choices[8..]),
        );
    });
}

fn dimension(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f64,
    range: Option<std::ops::RangeInclusive<f64>>,
) -> bool {
    let fill = if range.is_some() {
        Color32::TRANSPARENT
    } else {
        quiet_fill(ui)
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(border(ui))
        .corner_radius(9)
        .inner_margin(egui::Margin::symmetric(9, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 1.;
            ui.spacing_mut().interact_size.y = 20.;
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(RichText::new(label).size(11.).color(muted(ui)));
                ui.horizontal(|ui| {
                    let unit = tr!("joinery.mm").trim();
                    let unit_font = label_font(11.);
                    let width = ui
                        .painter()
                        .layout_no_wrap(unit.to_owned(), unit_font.clone(), muted(ui))
                        .size()
                        .x;
                    ui.spacing_mut().item_spacing.x = 3.;
                    let available = (ui.available_width() - width - 3.).max(1.);
                    let changed = ui
                        .allocate_ui_with_layout(
                            egui::vec2(available, 21.),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(available);
                                if let Some(range) = range {
                                    ui.style_mut().drag_value_text_style = egui::TextStyle::Body;
                                    ui.style_mut()
                                        .text_styles
                                        .insert(egui::TextStyle::Body, label_font(16.));
                                    ui.spacing_mut().button_padding = Vec2::ZERO;
                                    ui.spacing_mut().interact_size.x = 0.;
                                    ui.visuals_mut().button_frame = false;
                                    ui.add(
                                        egui::DragValue::new(value)
                                            .speed(0.1)
                                            .range(range)
                                            .custom_formatter(|value, _| {
                                                format!("{}", (value * 100.).round() / 100.)
                                            }),
                                    )
                                    .changed()
                                } else {
                                    ui.label(
                                        RichText::new(format!(
                                            "{}",
                                            (*value * 100.).round() / 100.
                                        ))
                                        .font(label_font(16.))
                                        .color(muted(ui)),
                                    );
                                    false
                                }
                            },
                        )
                        .inner;
                    ui.label(RichText::new(unit).font(unit_font).color(muted(ui)));
                    changed
                })
                .inner
            })
            .inner
        })
        .inner
}

fn segment_row<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    key: &str,
    label: &str,
    value: &mut T,
    options: &[(T, &str)],
) {
    use crate::inspector_table::{Column, InspectorTable};
    let width = ui.available_width();
    InspectorTable::new(
        width,
        [Column::fixed(104_f32.min(width * 0.32)), Column::flex(1.)],
    )
    .row(ui, key, |col, ui| {
        if col == 0 {
            ui.label(RichText::new(label).size(13.).color(muted(ui)));
            return;
        }
        egui::Frame::new()
            .stroke(border(ui))
            .corner_radius(8)
            .inner_margin(2)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                let option_width = ui.available_width() / options.len() as f32;
                ui.horizontal(|ui| {
                    for &(choice, text) in options {
                        let selected = *value == choice;
                        let fill = if selected {
                            quiet_fill(ui)
                        } else {
                            Color32::TRANSPARENT
                        };
                        let button = egui::Button::new(RichText::new(text).font(label_font(12.)))
                            .selected(selected)
                            .wrap()
                            .corner_radius(6)
                            .fill(fill)
                            .stroke(Stroke::NONE);
                        if ui.add_sized([option_width, 26.], button).clicked() {
                            *value = choice;
                        }
                    }
                });
            });
    });
}

pub(super) fn tenon_fields(
    ui: &mut egui::Ui,
    s: &mut JointSettings,
    size: DVec3,
    receiver_depth: f64,
) {
    use crate::inspector_table::{Column, InspectorTable};
    let d = s.depth_axis;
    let u = s.width_axis;
    let v = 3 - d - u;
    let mut table = InspectorTable::new(ui.available_width(), [Column::flex(1.); 3]);
    table.row(ui, "tenon_profile", |col, ui| {
        if col == 2 {
            let mut length = s.tenon_length.map_or(size[d], |l| l * 1000.);
            if dimension(ui, tr!("app.length"), &mut length, Some(0.01..=size[d])) {
                s.tenon_length = Some(length / 1000.);
            }
        } else {
            let (span, ratio, label) = if col == 0 {
                (size[u], &mut s.width_ratio, tr!("stock_settings.thickness"))
            } else {
                (size[v], &mut s.height_ratio, tr!("app.width"))
            };
            let mut value = span * *ratio;
            if dimension(ui, label, &mut value, Some(span * 0.1..=span * 0.9)) {
                *ratio = (value / span).clamp(0.1, 0.9);
            }
        }
    });
    table.row(ui, "tenon_shoulders", |col, ui| {
        if col == 2 {
            dimension(
                ui,
                tr!("joinery.cheeks"),
                &mut (size[u] * (1. - s.width_ratio) * 0.5),
                None,
            );
        } else {
            let total = size[v] * (1. - s.height_ratio);
            let lower = total * s.shoulder_balance;
            let (label, mut value, other) = if col == 0 {
                (tr!("joinery.top_shoulder"), total - lower, lower)
            } else {
                (tr!("joinery.bottom_shoulder"), lower, total - lower)
            };
            if dimension(
                ui,
                label,
                &mut value,
                Some((size[v] * 0.1 - other).max(0.)..=(size[v] * 0.9 - other).max(0.)),
            ) {
                s.height_ratio = (1. - (value + other) / size[v]).clamp(0.1, 0.9);
                s.shoulder_balance = if col == 0 { other } else { value } / (value + other);
            }
        }
    });
    let normal = format!("0.2{}", tr!("joinery.mm"));
    segment_row(
        ui,
        "tenon_fit",
        tr!("joinery.fit_label"),
        &mut s.clearance,
        &[
            (0., tr!("joinery.tight")),
            (0.0002, normal.as_str()),
            (0.0005, tr!("joinery.loose")),
        ],
    );
    for (key, label, field, off, on) in [
        (
            "ends",
            tr!("joinery.ends"),
            &mut s.mitred,
            tr!("joinery.square"),
            tr!("joinery.mitred"),
        ),
        (
            "haunch",
            tr!("joinery.haunch"),
            &mut s.haunched,
            tr!("common.none"),
            tr!("joinery.haunched"),
        ),
        (
            "peg",
            tr!("joinery.peg"),
            &mut s.pegged,
            tr!("common.none"),
            tr!("joinery.pegged"),
        ),
    ] {
        segment_row(ui, key, label, field, &[(false, off), (true, on)]);
    }
    let length = s.tenon_length.map_or(size[d], |l| l * 1000.);
    let mut depth = InspectorTable::new(ui.available_width(), [Column::flex(1.); 2]);
    depth.row(ui, "tenon_mortise_depth", |col, ui| {
        let mut extra = s.mortise_extra_depth * 1000.;
        if col == 0 {
            if dimension(
                ui,
                tr!("joinery.extra_depth"),
                &mut extra,
                Some(0. ..=(receiver_depth - length).max(0.)),
            ) {
                s.mortise_extra_depth = extra / 1000.;
            }
        } else {
            dimension(ui, tr!("joinery.depth"), &mut (length + extra), None);
        }
    });
}
