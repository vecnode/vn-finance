//! One obligation, opened.
//!
//! An agenda row is one line: a title, a date, the first article of its legal basis, a
//! badge saying how many of its citations the local copies proved. That is enough to
//! decide *whether* to act and not enough to act on. The rest — every article, the
//! passage the pack cites, whether the copy behind it verified, the documents to keep,
//! what the pack itself flags as unconfirmed — was carried in the model and had no way
//! to be read. This modal is that way, and it is why the row's title is a link.
//!
//! It reads the model and writes nothing: the one write it can ask for is the same
//! "Marcar tratada" the row has, through the same [`Action`].

use egui::{Context, Ui};
use vnf_core::types::{Authority, DueDateSource, ObligationInstance, SourceTier};
use vnf_store::model::{DashboardModel, SourceRow};

use crate::pages::Action;
use crate::pages::agenda;
use crate::pages::regras;
use crate::theme;
use crate::widgets::{self, Def, Tone};

/// Draw the detail of the obligation named in `open`, if any.
///
/// The window owns which obligation is open (an id, not a copy of the instance), so the
/// modal is always drawn from the model that is on screen: a date that moves or a
/// citation that is re-checked between two frames is shown as it is now.
pub fn show(ctx: &Context, model: &DashboardModel, open: &mut Option<String>) -> Option<Action> {
    let id = open.clone()?;
    let Some(instance) = model.agenda.iter().find(|instance| instance.id == id) else {
        // The instance is gone — a reload rebuilt the agenda without it. Close rather
        // than draw an empty modal over a page that no longer lists it.
        *open = None;
        return None;
    };
    let mut action = None;
    let mut close = false;
    // The same padding as the profile form and the PDF import: a modal is a document,
    // not a menu, and text against its border is the one thing that makes a dialog read
    // as a pop-up rather than as a page in a box.
    let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::symmetric(28, 24));
    let modal = egui::Modal::new(egui::Id::unique("obligation-detail"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(720.0);
            ui.horizontal_wrapped(|ui| {
                agenda::status_pill(ui, instance.status);
                widgets::caption(ui, &format!("vence {}", instance.due_date));
                if instance.adjusted_for_weekend {
                    widgets::caption(ui, "· dia útil seguinte");
                }
                if instance.provisional {
                    widgets::badge(ui, "provisório", Tone::Warn);
                }
                let (label, tone) = regras::verification_label(instance.verification);
                widgets::badge(ui, label, tone);
            });
            ui.add_space(6.0);
            // No hint beside it: a label in a horizontal row never wraps, and this title
            // is the longest string in the application. The period it covers is in the
            // definition list below, where it has a line of its own.
            widgets::section(ui, &instance.title, None, None);

            // The modal is taller than a short citation list and shorter than a long one: a
            // scroll area with a ceiling keeps the buttons reachable on a 740-point window.
            //
            // It has an id of its own: without one, egui names the area after the widget
            // counter in this `Ui` and the offset can be inherited from the page's own area,
            // which opened this modal already scrolled past the articles it exists to show.
            egui::ScrollArea::vertical()
                .id_salt("obligation-detail-body")
                .max_height(430.0)
                .auto_shrink([false, true])
                .show(ui, |ui| details(ui, model, instance));

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if agenda::is_actionable(instance.status)
                    && widgets::primary_button(ui, "Marcar tratada").clicked()
                {
                    action = Some(Action::Complete {
                        id: instance.id.clone(),
                        rule_id: instance.rule_id.clone(),
                        due_date: instance.due_date.clone(),
                    });
                    close = true;
                }
                if widgets::button(ui, "Fechar").clicked() {
                    close = true;
                }
                widgets::caption(ui, "nada é submetido: marcar tratada só regista que cumpriste");
            });
        });
    if close || modal.should_close() {
        *open = None;
    }
    action
}

/// The body: what it is, what it rests on, and what to keep.
fn details(ui: &mut Ui, model: &DashboardModel, instance: &ObligationInstance) {
    let palette = theme::palette(ui.ctx());
    let period: &str = if instance.period_label.is_empty() {
        "—"
    } else {
        &instance.period_label
    };
    widgets::defs(
        ui,
        &[
            Def {
                label: "Autoridade",
                value: authority_label(instance.authority),
                small: None,
            },
            Def {
                label: "Período",
                value: period,
                small: None,
            },
            Def {
                label: "Vence",
                value: &instance.due_date,
                small: Some(due_date_note(instance)),
            },
            Def {
                label: "Verificação",
                value: regras::verification_label(instance.verification).0,
                small: instance.verify_note.as_deref(),
            },
        ],
    );

    if let Some(reason) = &instance.not_applicable_reason {
        ui.add_space(6.0);
        widgets::accented_card(ui, Tone::Slate, |ui| {
            widgets::caption(ui, "não se aplica ao teu perfil");
            ui.label(egui::RichText::new(reason).size(theme::BODY_SMALL));
        });
    }

    ui.add_space(10.0);
    widgets::micro_label(ui, "base legal", palette.text_3);
    ui.add_space(4.0);
    for line in &instance.legal_basis {
        ui.label(
            egui::RichText::new(line)
                .size(theme::BODY_SMALL)
                .color(palette.text_2),
        );
    }

    ui.add_space(12.0);
    widgets::micro_label(ui, "onde está escrito", palette.text_3);
    ui.add_space(6.0);
    let citations = citations_for(model, instance);
    if citations.is_empty() {
        widgets::caption(
            ui,
            "O pacote não nomeia nenhuma fonte para esta obrigação: a data existe, a cópia que a \
             prova não.",
        );
    } else {
        for (source_id, passage) in citations {
            match model.rules.sources.iter().find(|row| row.source.id == source_id) {
                Some(row) => source_block(ui, row, passage),
                None => widgets::caption(
                    ui,
                    &format!("A fonte {source_id} não está no pacote desta instalação."),
                ),
            }
        }
    }

    if !instance.documents_to_keep.is_empty() {
        ui.add_space(10.0);
        widgets::micro_label(ui, "documentos a guardar", palette.text_3);
        ui.add_space(4.0);
        widgets::notes(ui, Tone::Slate, &instance.documents_to_keep);
    }

    if !instance.discrepancies.is_empty() {
        ui.add_space(10.0);
        widgets::micro_label(ui, "o que o pacote assinala", palette.text_3);
        ui.add_space(4.0);
        widgets::notes(ui, Tone::Warn, &instance.discrepancies);
    }

    if let Some(penalty) = &instance.penalty_note {
        ui.add_space(10.0);
        widgets::micro_label(ui, "se falhar o prazo", palette.text_3);
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(penalty)
                .size(theme::BODY_SMALL)
                .color(palette.text_2),
        );
    }

    if let Some(portal) = instance
        .portal_url
        .as_deref()
        .filter(|url| !url.trim().is_empty())
    {
        ui.add_space(10.0);
        widgets::micro_label(ui, "onde se cumpre", palette.text_3);
        ui.add_space(4.0);
        // Shown, never opened: this application has no network code, so a link here would
        // be a promise the dependency tree cannot keep.
        ui.label(
            egui::RichText::new(portal)
                .size(theme::MONO)
                .monospace()
                .color(palette.text_2),
        );
        widgets::caption(ui, "para copiar para o navegador: a aplicação não abre ligações");
    }
}

/// One cited source, with the state of the local copy behind it.
///
/// The badge is the honest part: `conferida` means the stored bytes matched the hash and
/// the passage was found in them, and every other word says which half of that failed.
fn source_block(ui: &mut Ui, row: &SourceRow, passage: Option<&str>) {
    let palette = theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(&row.source.title)
            .size(theme::BODY_SMALL)
            .strong()
            .color(palette.text),
    );
    ui.horizontal_wrapped(|ui| {
        widgets::badge(ui, &row.source.id, Tone::Slate);
        let (label, tone) = match row.source.tier {
            SourceTier::Official => ("oficial", Tone::Ok),
            SourceTier::Secondary => ("secundária", Tone::Slate),
        };
        widgets::badge(ui, label, tone);
        let (label, tone) = regras::source_state_label(row.check.state);
        widgets::badge(ui, label, tone);
        if let Some(passage) = passage {
            widgets::caption(ui, &format!("passagem {passage}"));
        }
    });
    widgets::caption(
        ui,
        &format!("{} · obtida a {}", row.source.authority, row.source.retrieved_at),
    );
    widgets::caption(ui, &row.source.url);
    if let Some(file) = &row.source.file {
        widgets::caption(ui, &format!("cópia local: {file}"));
    }
    if row.check.passages_expected > 0 {
        widgets::caption(
            ui,
            &format!(
                "{} de {} passagens encontradas na cópia",
                row.check.passages_found, row.check.passages_expected
            ),
        );
    }
    ui.add_space(10.0);
}

/// The sources this instance names, with the passage when the pack names one.
///
/// An instance carries both a list of source ids and, when the pack is specific, the
/// passages it relies on. A passage without its source would be a quote with no book, so
/// the two are merged here and every source appears once.
fn citations_for<'a>(
    model: &'a DashboardModel,
    instance: &'a ObligationInstance,
) -> Vec<(&'a str, Option<&'a str>)> {
    let mut cited: Vec<(&str, Option<&str>)> = Vec::new();
    for citation in &instance.citations {
        let entry = (citation.source_id.as_str(), Some(citation.passage_id.as_str()));
        if !cited.contains(&entry) {
            cited.push(entry);
        }
    }
    for source in &instance.source_ids {
        if !cited.iter().any(|(id, _)| *id == source.as_str()) {
            cited.push((source.as_str(), None));
        }
    }
    // Some instances are built without the passages; the rule they came from still has
    // them, and the page is the place to read them.
    if cited.is_empty()
        && let Some(row) = model
            .rules
            .obligations
            .iter()
            .find(|row| row.rule.id == instance.rule_id)
    {
        for citation in &row.citations {
            cited.push((citation.source_id.as_str(), Some(citation.passage_id.as_str())));
        }
    }
    cited
}

/// Which body imposes it.
fn authority_label(authority: Authority) -> &'static str {
    match authority {
        Authority::At => "Autoridade Tributária e Aduaneira",
        Authority::Ss => "Segurança Social",
        Authority::Other => "Outra entidade",
    }
}

/// Where the date came from, in the words a person can act on.
fn due_date_note(instance: &ObligationInstance) -> &'static str {
    match instance.due_date_source {
        DueDateSource::Official => "data publicada pela autoridade",
        DueDateSource::Derived => "data calculada a partir da regra geral",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_authority_has_a_name() {
        for authority in [Authority::At, Authority::Ss, Authority::Other] {
            assert!(!authority_label(authority).is_empty());
        }
        assert_ne!(authority_label(Authority::At), authority_label(Authority::Ss));
    }
}
