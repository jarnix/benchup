//! Builds the printable Breakdown from the Estimate dashboard's data.
use super::*;
use crate::estimate_pdf::{Breakdown, BreakdownSection, BreakdownSummary};

impl BenchUpApp {
    pub(in crate::app) fn render_estimate_breakdown(&mut self) -> Result<Vec<u8>, String> {
        let data = Data::read(self);
        let curr = &self.general_settings.stock.currency;
        let pricing = self.estimate_pricing;
        let totals = pricing.totals(data.materials, data.time.duration.work, data.partial);
        let labour_cost = |minutes| money(curr, pricing.hourly.map(|rate| rate * minutes / 60.));
        let empty = self.breakdown_is_empty();
        let summary = (!empty).then(|| BreakdownSummary {
            cards: self.breakdown_kpis(&data, curr, &totals),
            prices: totals
                .labels()
                .map(|(label, value)| (label, money(curr, value))),
            work: format_minutes(data.time.duration.work),
            stages: data.stages().map(|(label, color, minutes)| {
                (
                    format!("{label} · {}", format_minutes(minutes)),
                    color,
                    minutes,
                )
            }),
            drivers: data.drivers(curr),
        });
        let mut sections = Vec::new();

        if !empty {
            let material_columns = [
                (tr!("time_estimates.item").into(), 0.44),
                (tr!("cutting_view.quantity").into(), 0.13),
                (tr!("estimate_pdf.unit_price", currency::code(curr)), 0.22),
                (tr!("estimate_page.cost").into(), 0.21),
            ];
            let (stock_total, subtotal) = data.stock_subtotal(curr);
            let mut stock = BreakdownSection::new(
                tr!("estimate_pdf.materials"),
                STOCK,
                subtotal,
                material_columns.clone(),
                data.stocks.iter().map(|row| {
                    [
                        format!("{}\n{}", row.name, row.detail()),
                        row.count.to_string(),
                        row.price
                            .map(|value| currency::format_value(curr, value))
                            .unwrap_or_else(|| tr!("time_estimates.price_unavailable").into()),
                        money(curr, row.price.map(|price| price * row.count as f64)),
                    ]
                }),
            );
            stock.after.extend(data.issue.clone());
            sections.push(stock);

            if !data.finishes.is_empty() {
                sections.push(BreakdownSection::new(
                    tr!("finish_settings.finishing_products"),
                    FINISH,
                    money(curr, Some(data.materials - stock_total)),
                    material_columns,
                    data.finishes.iter().map(|row| {
                        [
                            row.issue.map_or_else(
                                || row.name.clone(),
                                |issue| format!("{}\n{issue}", row.name),
                            ),
                            row.containers
                                .map(|count| tr!("time_estimates.containers", count = count))
                                .unwrap_or_else(|| "—".into()),
                            row.price
                                .map(|value| currency::format_value(curr, value))
                                .unwrap_or_else(|| "—".into()),
                            money(curr, row.amount),
                        ]
                    }),
                ));
            }
            if data.partial {
                sections.last_mut().unwrap().after.push(
                    tr!(
                        "time_estimates.estimate_incomplete_the_priced_subtotal_excludes_items_with"
                    )
                    .into(),
                );
            }
        }

        let mut joinery = BreakdownSection::new(
            tr!("time_estimates.joinery_whole_project"),
            JOINT,
            stage_cost(curr, pricing, data.time.joinery_work),
            [
                (tr!("time_estimates.joint").into(), 0.44),
                (tr!("cutting_view.quantity").into(), 0.13),
                (tr!("time_estimates.min_joint").into(), 0.17),
                (tr!("time_estimates.hands_on").into(), 0.13),
                (tr!("estimate_page.cost").into(), 0.13),
            ],
            data.time.joinery.iter().map(|row| {
                [
                    row.kind.label().into(),
                    row.count.to_string(),
                    row.minutes_per_joint.to_string(),
                    format_minutes(row.work_minutes()),
                    labour_cost(row.work_minutes()),
                ]
            }),
        );
        if !data.time.has_joints() {
            joinery
                .after
                .push(tr!("estimate_pdf.no_configured_wood_joints").into());
        }
        joinery
            .after
            .extend([joinery_scope().into(), joinery_allowance_note().into()]);
        sections.push(joinery);

        let rates = &self.router_rates;
        let mut router = BreakdownSection::new(
            tr!("time_estimates.router_whole_project"),
            ROUTE,
            stage_cost(curr, pricing, data.time.router_work),
            [
                (tr!("router.profile").into(), 0.32),
                (tr!("time_estimates.count").into(), 0.14),
                (tr!("app.length").into(), 0.27),
                (tr!("time_estimates.hands_on").into(), 0.27),
            ],
            data.time.router.iter().map(|row| {
                [
                    row.profile.label().into(),
                    row.count.to_string(),
                    self.doc.display.units.format_length(row.meters),
                    format_minutes(row.work_minutes(rates)),
                ]
            }),
        );
        router.before.extend([
            tr!("time_estimates.router_scope").into(),
            format!(
                "{} · {}    {} · {}",
                tr!("time_estimates.router_setup"),
                rates.setup_minutes,
                tr!("time_estimates.router_rate"),
                rates.minutes_per_meter,
            ),
        ]);
        if data.time.router.is_empty() {
            router.after.push(tr!("time_estimates.router_empty").into());
        }
        router
            .after
            .push(tr!("time_estimates.router_allowance").into());
        sections.push(router);

        let stages = data.stages();
        for (sanding, (name, color, work)) in [(true, stages[2]), (false, stages[3])] {
            let rows = data
                .time
                .finishing
                .iter()
                .filter(|(task, _, _)| matches!(task, Task::Sanding(_)) == sanding)
                .map(|(task, duration, count)| {
                    [
                        task.label(),
                        count.to_string(),
                        format_minutes(duration.work),
                        format_minutes(duration.wait),
                        labour_cost(duration.work),
                    ]
                });
            let section = BreakdownSection::new(
                name,
                color,
                stage_cost(curr, pricing, work),
                [
                    (tr!("time_estimates.task").into(), 0.44),
                    (tr!("time_estimates.count").into(), 0.13),
                    (tr!("time_estimates.hands_on").into(), 0.16),
                    (tr!("time_estimates.drying_waiting").into(), 0.14),
                    (tr!("estimate_page.cost").into(), 0.13),
                ],
                rows,
            );
            if !section.rows.is_empty() {
                sections.push(section);
            }
        }
        let notes = if empty {
            Vec::new()
        } else {
            self.breakdown_notes(&data).into()
        };
        crate::estimate_pdf::render_breakdown(&Breakdown {
            name: &self.doc.name,
            summary,
            sections,
            notes,
        })
    }
}
