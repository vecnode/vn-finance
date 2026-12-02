//! IVA: what was charged, quarter by quarter.
//!
//! The page answers one question — how much IVA did I put on invoices this year — and
//! then says where the declaration is in the agenda, because a figure without its
//! deadline is half a fact.

use egui::Ui;
use vnf_core::dates::days_between;
use vnf_core::money::{format_bp_as_percent, format_eur};
use vnf_core::types::{InstanceStatus, IvaRegime, ObligationInstance};
use vnf_store::model::DashboardModel;

use crate::pages::Action;
use crate::pages::painel::current_quarter;
use crate::theme;
use crate::widgets::{self, Column, Tone};

/// The table's columns.
fn columns() -> [Column; 5] {
    [
        Column::at("Trimestre", 150.0),
        Column::at("Docs", 60.0).right(),
        Column::new("Base tributável").right(),
        Column::at("IVA liquidado", 150.0).right(),
        Column::at("Retenção sofrida", 150.0).right(),
    ]
}

/// Draw the page.
pub fn show(ui: &mut Ui, model: &DashboardModel, today: &str) -> Option<Action> {
    let action = None;
    let regime = model.profile.as_ref().map(|profile| profile.iva.regime);
    let current = current_quarter(today);
    let declared = match regime {
        Some(IvaRegime::IsentoArt53) => "Isenção do art. 53.º do CIVA",
        Some(IvaRegime::Mensal) => "Regime normal — declaração mensal",
        Some(IvaRegime::Trimestral) => "Regime normal — declaração trimestral",
        None => "Sem perfil",
    };

    // No heading here: the window's header already says "IVA — O IVA liquidado, por
    // trimestre", and a second title two centimetres below it is the same words twice.
    widgets::caption(ui, &format!("{declared} · {current}.º trimestre em curso"));
    ui.add_space(6.0);
    widgets::lead(
        ui,
        "O IVA que cobraste aos clientes. É dinheiro que passou por ti: fica em dívida até à \
         declaração periódica, e é por isso que a reserva recomendada também o tem em conta.",
    );
    ui.add_space(12.0);

    let total: i64 = model
        .quarters
        .iter()
        .map(|quarter| quarter.totals.iva_liquidado_cents)
        .sum();
    let base: i64 = model
        .quarters
        .iter()
        .map(|quarter| quarter.totals.base_cents)
        .sum();
    let withheld: i64 = model
        .quarters
        .iter()
        .map(|quarter| quarter.totals.retencao_sofrida_cents)
        .sum();
    ui.horizontal_wrapped(|ui| {
        widgets::caption(ui, &format!("Base do exercício: {}", format_eur(base)));
        ui.separator();
        widgets::caption(ui, &format!("IVA liquidado: {}", format_eur(total)));
        ui.separator();
        widgets::caption(ui, &format!("Retenções sofridas: {}", format_eur(withheld)));
        if let Some(rate) = model.defaults.iva_normal_bp {
            ui.separator();
            widgets::caption(ui, &format!("Taxa normal: {}", format_bp_as_percent(rate)));
        }
    });
    ui.add_space(12.0);

    widgets::table(
        ui,
        &columns(),
        &model.quarters,
        |quarter| quarter.quarter == current,
        |cells, quarter| {
            cells.custom(|ui| {
                ui.label(
                    egui::RichText::new(format!("{}.º trimestre", quarter.quarter))
                        .size(theme::BODY)
                        .strong()
                        .color(theme::palette(ui.ctx()).text),
                );
                widgets::caption(ui, &format!("{} – {}", quarter.start, quarter.end));
            });
            cells.figure(&quarter.totals.invoice_count.to_string());
            cells.figure(&format_eur(quarter.totals.base_cents));
            cells.figure(&format_eur(quarter.totals.iva_liquidado_cents));
            cells.figure(&format_eur(quarter.totals.retencao_sofrida_cents));
        },
    );

    ui.add_space(14.0);
    // The declarations that carry these figures, from the same agenda the calendar
    // page shows — one source, not a second copy of the dates. They are *presented* by
    // proximity to today rather than in the agenda's own order: this card answers "where
    // is the declaration I have to deal with", and the one closest to today is the one
    // the eye should land on. The next one due comes first, then the last one handled.
    let declarations: Vec<&ObligationInstance> = model
        .agenda
        .iter()
        .filter(|instance| instance.tax.eq_ignore_ascii_case("IVA"))
        .collect();
    if declarations.is_empty() {
        widgets::footnote(
            ui,
            "Não há declarações de IVA na agenda deste ano: com isenção do art. 53.º não há \
             declaração periódica a entregar.",
        );
    } else {
        let declarations = closest_to(today, declarations);
        widgets::card(ui, |ui| {
            widgets::micro_label(
                ui,
                "declarações na agenda · da mais próxima para trás",
                theme::palette(ui.ctx()).text_3,
            );
            for instance in declarations {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{} · {}", instance.title, instance.due_date))
                            .size(theme::BODY_SMALL)
                            .color(theme::palette(ui.ctx()).text_2),
                    );
                    let (label, tone) = match instance.status {
                        InstanceStatus::Overdue => ("em atraso", Tone::Danger),
                        InstanceStatus::DueSoon => ("a vencer", Tone::Warn),
                        InstanceStatus::Done => ("tratada", Tone::Ok),
                        InstanceStatus::Future => ("agendada", Tone::Slate),
                        InstanceStatus::Untracked => ("histórico", Tone::Na),
                        InstanceStatus::NotApplicable => ("não aplicável", Tone::Na),
                    };
                    widgets::pill(ui, label, tone);
                });
            }
        });
    }

    ui.add_space(10.0);
    widgets::footnote(
        ui,
        "Uma autoliquidação intracomunitária e uma exportação aparecem com IVA a zero: o imposto é \
         devido no país do cliente, não aqui. Se passares o limiar de operações intracomunitárias, \
         o pacote de regras acrescenta as declarações próprias à agenda.",
    );
    action
}

/// Put the declaration closest to `today` first.
///
/// A declaration has two dates that matter — the one coming and the one just handled —
/// and the agenda's own order (by date, for the calendar page) buries both under the
/// year's first quarter. This orders by distance from today and, when two are equally
/// far apart, puts the one still ahead first: that is the one somebody can still act on.
fn closest_to<'a>(today: &str, mut declarations: Vec<&'a ObligationInstance>) -> Vec<&'a ObligationInstance> {
    let distance = |instance: &ObligationInstance| {
        days_between(today, &instance.due_date)
            .map(i64::abs)
            .unwrap_or(i64::MAX)
    };
    declarations.sort_by(|left, right| {
        distance(left)
            .cmp(&distance(right))
            .then_with(|| right.due_date.cmp(&left.due_date))
            .then_with(|| left.title.cmp(&right.title))
    });
    declarations
}

#[cfg(test)]
mod tests {
    use super::*;
    use vnf_core::types::{Authority, DueDateSource, ObligationKind, Verification};

    fn declaration(due_date: &str) -> ObligationInstance {
        ObligationInstance {
            id: format!("iva.dp@2026-{due_date}"),
            rule_id: "iva.dp.trimestral".to_owned(),
            kind: ObligationKind::Declare,
            authority: Authority::At,
            tax: "IVA".to_owned(),
            title: "Declaração periódica de IVA".to_owned(),
            period_label: "trimestre".to_owned(),
            period_start: None,
            period_end: None,
            due_date: due_date.to_owned(),
            due_date_source: DueDateSource::Official,
            adjusted_for_weekend: false,
            provisional: false,
            status: InstanceStatus::Untracked,
            not_applicable_reason: None,
            verification: Verification::Verified,
            verify_note: None,
            legal_basis: vec!["Art. 41.º CIVA".to_owned()],
            source_ids: vec![],
            citations: vec![],
            portal_url: None,
            documents_to_keep: vec![],
            penalty_note: None,
            discrepancies: vec![],
            checklists: vec![],
        }
    }

    fn order(today: &str, dates: &[&str]) -> Vec<String> {
        let instances: Vec<ObligationInstance> = dates.iter().map(|date| declaration(date)).collect();
        closest_to(today, instances.iter().collect())
            .into_iter()
            .map(|instance| instance.due_date.clone())
            .collect()
    }

    #[test]
    fn the_declarations_read_from_the_one_closest_to_today() {
        // The order the page used to show was the agenda's: the year's first quarter
        // first, so the declaration the person had just handled sat at the bottom.
        assert_eq!(
            order(
                "2026-12-02",
                &[
                    "2026-04-20",
                    "2026-05-20",
                    "2026-05-25",
                    "2026-07-20",
                    "2026-08-20",
                    "2026-08-25",
                    "2026-10-20",
                ]
            ),
            vec![
                "2026-10-20",
                "2026-08-25",
                "2026-08-20",
                "2026-07-20",
                "2026-05-25",
                "2026-05-20",
                "2026-04-20",
            ]
        );
    }

    #[test]
    fn the_one_still_ahead_comes_before_the_one_just_missed() {
        // Equally far on either side of today: the deadline still coming is the one the
        // person can do something about.
        assert_eq!(
            order("2026-06-15", &["2026-06-01", "2026-06-29"]),
            vec!["2026-06-29", "2026-06-01"]
        );
        // And the next one due leads the ones further out, in date order.
        assert_eq!(
            order("2026-06-01", &["2026-08-20", "2026-05-20", "2026-07-20"]),
            vec!["2026-05-20", "2026-07-20", "2026-08-20"]
        );
    }

    #[test]
    fn a_due_date_that_is_not_a_date_does_not_panic() {
        // The agenda only carries ISO dates, but this list is drawn on a page that must
        // never fail to paint: an unparsable date goes last rather than aborting the sort.
        assert_eq!(order("2026-06-01", &["nao-e-uma-data"]).len(), 1);
    }
}
