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
    let ink = if selected {
        accent
    } else {
        visuals.weak_text_color()
    };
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
        Stroke::new(
            1.,
            if selected {
                accent
            } else {
                visuals.widgets.noninteractive.bg_stroke.color
            },
        )
    } else {
        Stroke::NONE
    };
    ui.painter()
        .rect(rect.shrink(0.5), 8, fill, stroke, egui::StrokeKind::Inside);
    let galley = ui.painter().layout(
        label.to_owned(),
        FontId::proportional(11.),
        ink,
        (size.x - 5.).max(1.),
    );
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
        egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.top() + y + 22.,
        ),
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
        ui.spacing_mut().item_spacing = Vec2::splat(5.);
        let cols = ((ui.available_width() + 5.) / 58.).floor().clamp(1., 4.) as usize;
        let width = (ui.available_width() - 5. * (cols - 1) as f32) / cols as f32;
        let mut draw = |ui: &mut egui::Ui, options: &[JointKind]| {
            for row in options.chunks(cols) {
                ui.horizontal(|ui| {
                    for &kind in row {
                        let size = egui::vec2(width, 60.);
                        if tile(ui, glyph(kind), kind.label(), *current == kind, size, true)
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
    let editable = range.is_some();
    egui::Frame::new()
        .stroke(Stroke::new(
            1.,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
        .corner_radius(7)
        .fill(if editable {
            Color32::TRANSPARENT
        } else {
            ui.visuals().faint_bg_color
        })
        .inner_margin(5)
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(24.));
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(RichText::new(label).size(10.).weak());
                if let Some(range) = range {
                    ui.add(
                        egui::DragValue::new(value)
                            .speed(0.1)
                            .range(range)
                            .max_decimals(2)
                            .suffix(tr!("joinery.mm")),
                    )
                    .changed()
                } else {
                    ui.label(format!("{:.1}{}", *value, tr!("joinery.mm")));
                    false
                }
            })
            .inner
        })
        .inner
}

fn segment_row(ui: &mut egui::Ui, key: &str, label: &str, controls: impl FnOnce(&mut egui::Ui)) {
    use crate::inspector_table::{Column, InspectorTable};
    let mut controls = Some(controls);
    InspectorTable::new(
        ui.available_width(),
        [Column::flex(0.32), Column::flex(0.68)],
    )
    .row(ui, key, |col, ui| {
        if col == 0 {
            ui.label(label);
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 2.;
                controls.take().unwrap()(ui);
            });
        }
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
    segment_row(ui, "tenon_fit", tr!("joinery.fit_label"), |ui| {
        let normal = format!("0.2{}", tr!("joinery.mm"));
        for (value, label) in [
            (0., tr!("joinery.tight")),
            (0.0002, normal.as_str()),
            (0.0005, tr!("joinery.loose")),
        ] {
            ui.selectable_value(&mut s.clearance, value, label);
        }
    });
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
        segment_row(ui, key, label, |ui| {
            ui.selectable_value(field, false, off);
            ui.selectable_value(field, true, on);
        });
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
