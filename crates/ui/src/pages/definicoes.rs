//! Settings: the choices that are about the window, not about the tax.
//!
//! Deliberately one choice. Every other page is about a figure or a deadline; this one is
//! about how the program looks, and a second switch here would be a second thing to
//! explain before somebody could use the first. The theme is read from the model like any
//! other value on any other page, so the chip that says "Escuro" is drawn from what the
//! vault holds and not from a local toggle that could disagree with it.

use egui::Ui;
use vnf_store::model::DashboardModel;
use vnf_store::settings::Theme;

use crate::pages::Action;
use crate::theme;
use crate::widgets;

/// What a theme is called on the page, and in the line that confirms the change.
#[must_use]
pub fn label(theme: Theme) -> &'static str {
    match theme {
        Theme::Light => "Claro",
        Theme::Dark => "Escuro",
    }
}

/// A one-line description of what a palette looks like, so the choice is not a guess.
fn looks_like(theme: Theme) -> &'static str {
    match theme {
        Theme::Light => "fundo branco, texto escuro",
        Theme::Dark => "fundo azul-escuro, texto claro",
    }
}

/// Draw the page.
pub fn show(ui: &mut Ui, model: &DashboardModel) -> Option<Action> {
    let mut action = None;
    let chosen = model.settings.theme;
    let hint = format!("tema {}", label(chosen).to_lowercase());
    widgets::section(
        ui,
        "Definições",
        Some(&hint),
        Some(
            "A aparência da janela. Não muda nenhum número: as duas paletas mostram os mesmos \
             dados, com o mesmo contraste, e a escolha fica guardada no cofre.",
        ),
    );

    widgets::card(ui, |ui| {
        widgets::micro_label(ui, "tema", theme::palette(ui.ctx()).text_3);
        ui.add_space(8.0);
        // One row per theme, so the name and the description stay together on a narrow
        // window: a chip at the end of a line and its sentence on the next reads as two
        // settings, which is the one thing this page must not do.
        for theme in [Theme::Light, Theme::Dark] {
            ui.horizontal_wrapped(|ui| {
                if widgets::chip(ui, theme == chosen, label(theme)).clicked() && theme != chosen {
                    action = Some(Action::SetTheme(theme));
                }
                widgets::caption(ui, looks_like(theme));
            });
            ui.add_space(4.0);
        }
        ui.add_space(2.0);
        widgets::caption(
            ui,
            "Guardado em settings.json, dentro do cofre, e aplicado na próxima abertura. Não \
             entra em nenhum cálculo e não sai deste computador.",
        );
    });

    ui.add_space(12.0);
    widgets::footnote(
        ui,
        "As duas paletas são medidas pelo mesmo teste: 4,5:1 entre cada texto e a superfície em \
         que é desenhado, 3:1 para um limite de controlo e para a barra de deslocamento. Uma \
         paleta que não passasse não seria oferecida.",
    );
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_has_a_name_and_a_description() {
        for theme in [Theme::Light, Theme::Dark] {
            assert!(!label(theme).is_empty());
            assert!(!looks_like(theme).is_empty());
        }
        // Two themes that read the same are two names for one thing.
        assert_ne!(label(Theme::Light), label(Theme::Dark));
        assert_ne!(looks_like(Theme::Light), looks_like(Theme::Dark));
    }
}
