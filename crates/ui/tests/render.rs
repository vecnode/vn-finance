//! The window draws.
//!
//! A headless test cannot judge a layout, but it can prove the one thing that no
//! amount of type-checking proves: the pages lay out and paint without panicking, in
//! both palettes, from a real vault. `Context::run_ui` runs one egui pass and returns
//! the shapes it produced, so this needs no window and runs on every platform in CI.
//!
//! What it catches: a widget that indexes past its slice, a column width that goes
//! negative, a `Frame` nested inside its own panel, a page that reads a field the
//! model left empty, and any eventual panic in text layout.

use egui::{Pos2, RawInput, Rect, vec2};

use vn_ui::screen::Screen;
use vnf_store::location::Env;
use vnf_store::model::DashboardModel;
use vnf_ui::app::{Failure, Page, RAIL_FOOT, RAIL_ROW, WINDOW_MIN};
use vnf_ui::pages::profile::Form;
use vnf_ui::theme::{CONTENT_MARGIN, SIDEBAR_WIDTH};

use vnf_ui::{App, Session};

type Problem = Box<dyn std::error::Error>;

const TODAY: &str = "2026-09-20";

/// The year the test vault reports on. It is `TODAY`'s year by construction: the
/// window opens on the year it is being used in, and the pack is chosen for it.
const YEAR: i64 = 2026;

/// One egui pass over the whole window at `size`.
///
/// The texture delta has to be consumed: epaint keeps a guard that panics when a
/// delta is dropped unapplied, because in a real renderer that would mean a glyph
/// never reached the GPU. A test has no GPU, so it clears them.
fn draw_at(app: &mut App, ctx: &egui::Context, size: egui::Vec2) -> usize {
    draw_with(app, ctx, size, None)
}

/// The same pass, with the desktop reporting the theme it is in.
fn draw_with(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
    system_theme: Option<egui::Theme>,
) -> usize {
    // A context is per-test and the window installs its own palette on the one it is
    // given once, so the harness gives each fresh context the palette the app is about
    // to draw. The window's own application of it is checked by
    // `the_window_draws_the_theme_saved_in_the_vault`.
    vnf_ui::brand::install(ctx, app.theme().is_dark());
    let mut shapes = 0;
    for _ in 0..SETTLED {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            system_theme,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.draw(ui));
        shapes = output.shapes.len();
        output.textures_delta.clear();
    }
    shapes
}

/// How many times one frame asks the native window for a theme, with or without focus.
///
/// The title bar is the one surface the window does not paint, so the only thing a
/// headless test can see of it is the commands the frame sends the window.
fn theme_commands(app: &mut App, ctx: &egui::Context, focused: bool) -> usize {
    vnf_ui::brand::install(ctx, app.theme().is_dark());
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 900.0))),
        focused,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| app.draw(ui));
    output.textures_delta.clear();
    output
        .viewport_output
        .remove(&egui::ViewportId::ROOT)
        .map(|viewport| {
            viewport
                .commands
                .iter()
                .filter(|command| matches!(command, egui::ViewportCommand::SetTheme(_)))
                .count()
        })
        .unwrap_or(0)
}

/// How many passes a window needs before its layout stops moving.
///
/// A panel starts from its default size and takes the size its content asked for on the
/// next pass, so a window measured on its first frame is measured in a layout the person
/// looking at it never sees. Four is one more than the nesting depth this window has.
const SETTLED: usize = 4;

/// One egui pass at the size of a maximised window.
fn draw(app: &mut App) -> usize {
    let ctx = egui::Context::default();
    draw_at(app, &ctx, vec2(1280.0, 900.0))
}

/// Every string the window painted, in painting order, with the box it occupies.
///
/// The layout cannot be asserted headlessly, but the words on it can — and where each
/// one landed decides a question like "does the rail's last button still fit in the
/// smallest window the application allows".
fn painted_text_at(app: &mut App, size: egui::Vec2) -> Vec<(String, Rect)> {
    fn collect(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
        match shape {
            egui::Shape::Text(text) => out.push((text.galley.text().to_owned(), text.visual_bounding_rect())),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, out);
                }
            }
            _ => {}
        }
    }

    let ctx = egui::Context::default();
    vnf_ui::brand::install(&ctx, app.theme().is_dark());
    let mut texts = Vec::new();
    for _ in 0..SETTLED {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.draw(ui));
        texts.clear();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut texts);
        }
        output.textures_delta.clear();
    }
    texts
}

/// Every string the window painted, at the size of a maximised window.
fn painted_text(app: &mut App) -> Vec<String> {
    painted_text_at(app, vec2(1280.0, 900.0))
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

/// A session over a temporary folder.
fn session(dir: &std::path::Path) -> Result<Session, Problem> {
    let env = Env::for_test(&[("HOME", &dir.display().to_string())], false);
    // The version the window is told it is, taken from the crate rather than typed
    // again: a test that pins a version is a test that fails on the release bump.
    Ok(Session::open_in(dir, &env, env!("CARGO_PKG_VERSION"), YEAR)?)
}

/// A vault with a profile and two invoices, so the pages have something to draw.
fn seeded(dir: &std::path::Path) -> Result<(), Problem> {
    let session = session(dir)?;
    let profile = vnf_core::profile::create_default_profile(&vnf_core::profile::ProfileInput {
        nif: "123456789".to_owned(),
        name: "Pessoa Exemplo".to_owned(),
        start_date: Some("2019-04-01".to_owned()),
        iva_regime: Some(vnf_core::types::IvaRegime::Trimestral),
        turnover_previous_year_cents: Some(500_000),
        ..Default::default()
    })?;
    session.vault().save_profile(&profile)?;
    let now = vnf_store::now_iso8601();
    for (number, date, base) in [
        ("FR 2026/1", "2026-02-10", 120_000_i64),
        ("FR 2026/2", "2026-05-04", 350_000),
    ] {
        let invoice = vnf_core::estimate::Invoice {
            id: format!("inv_{number}"),
            number: number.to_owned(),
            date: date.to_owned(),
            client_name: "ACME, Lda.".to_owned(),
            client_nif: Some("501234560".to_owned()),
            client_country: "PT".to_owned(),
            description: "Consultoria".to_owned(),
            base_cents: base,
            iva_rate_bp: 2300,
            vat_treatment: vnf_core::estimate::VatTreatment::IvaPt,
            retention_bp: 2300,
            atcud: None,
            status: vnf_core::estimate::InvoiceStatus::Issued,
            payment_proof_in_vault: false,
        };
        session.vault().append_invoice(&invoice, &now)?;
    }
    Ok(())
}

/// A window over a temporary folder.
fn app_for(dir: &std::path::Path) -> Result<App, Problem> {
    Ok(App::build(session(dir)?, TODAY, YEAR))
}

#[test]
fn an_empty_vault_draws_the_onboarding() -> Result<(), Problem> {
    let dir = tempfile::tempdir()?;
    let mut app = app_for(dir.path())?;
    let shapes = draw(&mut app);
    assert!(
        shapes > 100,
        "the window drew {shapes} shapes; the rail alone is dozens"
    );
    Ok(())
}

#[test]
fn a_filled_vault_draws_the_dashboard() -> Result<(), Problem> {
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    let shapes = draw(&mut app);
    // A floor, not a target: what matters is that a whole page produced a page's worth
    // of shapes, so a layout that collapses to nothing fails while a restyle does not.
    assert!(
        shapes > 100,
        "the dashboard with figures and alerts drew {shapes} shapes"
    );
    Ok(())
}

#[test]
fn a_new_vault_opens_in_the_dark_palette() -> Result<(), Problem> {
    // Dark is the default, and it is the window's choice rather than the desktop's: a
    // vault that has never chosen is drawn dark on a light machine too.
    use vnf_ui::theme::Palette;
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    let ctx = egui::Context::default();
    draw_with(&mut app, &ctx, vec2(1280.0, 900.0), Some(egui::Theme::Light));
    assert!(
        vnf_ui::theme::is_dark(&ctx),
        "the window followed the desktop instead of its own default"
    );
    assert_eq!(
        vnf_ui::theme::palette(&ctx),
        Palette::for_brand(&vnf_ui::BRAND, true)
    );
    Ok(())
}

#[test]
fn the_window_draws_the_theme_saved_in_the_vault() -> Result<(), Problem> {
    // The theme is a preference: chosen on Definições, written to the vault, and drawn
    // from there. Dark is where a vault starts; this walks it to light and back.
    use vnf_store::settings::{Settings, Theme};
    use vnf_ui::pages::Action;
    use vnf_ui::theme::Palette;

    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    {
        let mut app = app_for(dir.path())?;
        let ctx = egui::Context::default();
        draw_at(&mut app, &ctx, vec2(1280.0, 900.0));
        assert_eq!(
            vnf_ui::theme::palette(&ctx),
            Palette::for_brand(&vnf_ui::BRAND, true)
        );

        // The page asks for the change; the window performs it and rebuilds from the vault.
        app.perform(Action::SetTheme(Theme::Light));
        draw_at(&mut app, &ctx, vec2(1280.0, 900.0));
        assert_eq!(
            vnf_ui::theme::palette(&ctx),
            Palette::for_brand(&vnf_ui::BRAND, false)
        );
    }

    // And it was written, so the next window opens light without being told again.
    {
        let reopened = session(dir.path())?;
        assert_eq!(reopened.vault().load_settings()?.theme, Theme::Light);
        let mut app = App::build(reopened, TODAY, YEAR);
        let fresh = egui::Context::default();
        draw_at(&mut app, &fresh, vec2(1280.0, 900.0));
        assert_eq!(
            vnf_ui::theme::palette(&fresh),
            Palette::for_brand(&vnf_ui::BRAND, false)
        );

        // Back to the default: the same door, in the other direction.
        app.perform(Action::SetTheme(Theme::Dark));
        draw_at(&mut app, &fresh, vec2(1280.0, 900.0));
        assert_eq!(
            vnf_ui::theme::palette(&fresh),
            Palette::for_brand(&vnf_ui::BRAND, true)
        );
    }

    let reopened = session(dir.path())?;
    assert_eq!(reopened.vault().load_settings()?, Settings::default());
    Ok(())
}

#[test]
fn the_settings_page_offers_the_two_themes_and_says_which_one_is_on() -> Result<(), Problem> {
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    app.go(Page::Definicoes);
    let texts: Vec<String> = painted_text_at(&mut app, vec2(1280.0, 900.0))
        .into_iter()
        .map(|(text, _)| text)
        .collect();

    for expected in [
        "Definições",
        "TEMA",
        "Claro",
        "Escuro",
        "fundo branco, texto escuro",
        "fundo azul-escuro, texto claro",
    ] {
        assert!(
            texts.iter().any(|text| text == expected),
            "the settings page is missing {expected:?}: {texts:?}"
        );
    }
    // The page with only a theme changer has only a theme changer: no second section.
    assert_eq!(
        texts.iter().filter(|text| text.as_str() == "TEMA").count(),
        1,
        "one setting, one heading"
    );
    Ok(())
}

#[test]
fn an_obligation_opens_into_its_legal_basis_and_its_sources() -> Result<(), Problem> {
    // The agenda row is one line — the title, the date, the first article. The modal is
    // the rest of it: every article, the sources with the state of the copy behind each,
    // what to keep, and what the pack itself flags. This holds that the page can reach
    // it and that it paints what the model carries.
    use vnf_ui::pages::Action;

    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    app.go(Page::Agenda);
    let target = app
        .model()
        .and_then(|model| model.agenda.first().cloned())
        .ok_or("the seeded profile must produce an agenda")?;
    // A source the pack binds to this obligation, and its title, which appears nowhere on
    // the agenda row: only the detail can paint it.
    let source_id = target
        .source_ids
        .first()
        .cloned()
        .or_else(|| target.citations.first().map(|c| c.source_id.clone()))
        .ok_or("the first obligation must cite a source")?;
    let source_title = app
        .model()
        .and_then(|model| {
            model
                .rules
                .sources
                .iter()
                .find(|row| row.source.id == source_id)
                .map(|row| row.source.title.clone())
        })
        .ok_or("the cited source must be in the pack")?;

    app.perform(Action::OpenObligation {
        id: target.id.clone(),
    });
    assert_eq!(app.open_obligation(), Some(target.id.as_str()));

    let texts: Vec<String> = painted_text_at(&mut app, vec2(1280.0, 1000.0))
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    for expected in ["BASE LEGAL", "ONDE ESTÁ ESCRITO", "Autoridade", "Fechar"] {
        assert!(
            texts.iter().any(|text| text == expected),
            "the detail is missing {expected:?}: {texts:?}"
        );
    }
    assert!(
        texts.iter().any(|text| text == &target.title),
        "the detail must name the obligation it is about"
    );
    assert!(
        texts.iter().any(|text| text == &source_title),
        "the detail must show the source behind the row: {texts:?}"
    );
    Ok(())
}

#[test]
fn a_light_desktop_cannot_turn_the_window_light() -> Result<(), Problem> {
    // The palette is pinned, not merely set once: egui re-derives its style from the
    // system theme, so a machine set to light mode is the case that would break a dark
    // window — the reverse of the question the white window used to ask.
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    let ctx = egui::Context::default();
    draw_with(&mut app, &ctx, vec2(1280.0, 900.0), Some(egui::Theme::Light));
    assert!(
        vnf_ui::theme::is_dark(&ctx),
        "the window took the desktop's light mode"
    );
    assert_eq!(
        vnf_ui::theme::palette(&ctx),
        vnf_ui::theme::Palette::for_brand(&vnf_ui::BRAND, true)
    );
    Ok(())
}

#[test]
fn the_header_is_the_title_and_the_subtitle_and_nothing_else() -> Result<(), Problem> {
    // What the person asked for, stated as the words that must and must not be painted:
    // one title, the subtitle of the page showing, the profile reachable from the page
    // header rather than the top bar, and no rule-pack counts anywhere in the header.
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    let texts = painted_text(&mut app);

    let titles = texts.iter().filter(|text| *text == "vn-finance").count();
    assert_eq!(titles, 1, "the window's name is painted {titles} times");
    // The chrome draws the page's own heading and its subtitle as two lines, so the
    // assertion is two strings rather than the old "title — subtitle" joined by hand.
    assert!(
        texts.iter().any(|text| text == "Resumo"),
        "the header lost the page heading: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|text| text == "Indicadores do exercício, enquadramento fiscal e alertas"),
        "the header lost its page subtitle: {texts:?}"
    );
    for gone in [
        "verificadas",
        "por verificar",
        "Regras pt/",
        "contabilidade local",
        "Claro",
        "Escuro",
    ] {
        assert!(
            !texts.iter().any(|text| text.to_lowercase().contains(gone)),
            "the header still paints {gone:?}: {texts:?}"
        );
    }
    assert!(
        texts.iter().any(|text| text == "Perfil"),
        "the rail lost its profile button: {texts:?}"
    );
    Ok(())
}

#[test]
fn the_window_tells_its_title_bar_the_palette_again_once_it_is_up() -> Result<(), Problem> {
    // The native title bar is the one surface this window does not paint. egui's theme
    // command travels with the first frame and, on Windows, arrives while the window is
    // still coming up: the title takes the palette and the caption does not, so a dark
    // window on a light desktop opens with a white title on a white bar. The window owes
    // the title bar a repair on the first eight active frames — the caption may still be
    // being created — and then silence.
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    let ctx = egui::Context::default();

    // The first frame: egui's own command plus the window's first repair.
    assert_eq!(
        theme_commands(&mut app, &ctx, true),
        2,
        "the first frame is egui's, plus the window's first repair"
    );
    // The caption may still be coming up, so the repair repeats once per active frame.
    for frame in 2..=8 {
        assert_eq!(theme_commands(&mut app, &ctx, true), 1, "repair on frame {frame}");
    }
    // Eight attempts is the budget: a command per frame forever is the bug this replaces.
    assert_eq!(
        theme_commands(&mut app, &ctx, true),
        0,
        "eight attempts, then silence"
    );
    Ok(())
}

#[test]
fn the_window_tells_its_title_bar_the_palette_on_the_first_frame_it_has_focus() -> Result<(), Problem> {
    // A window that opens behind another one is not the active one, and the caption that
    // goes wrong is the active caption: the repair waits for the frame that brings focus
    // rather than being spent while inactive, then runs its eight attempts from there.
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    let ctx = egui::Context::default();

    assert_eq!(
        theme_commands(&mut app, &ctx, false),
        1,
        "the first frame is egui's"
    );
    assert_eq!(
        theme_commands(&mut app, &ctx, false),
        0,
        "inactive: nothing to repaint"
    );
    for frame in 1..=8 {
        assert_eq!(
            theme_commands(&mut app, &ctx, true),
            1,
            "focus arrives, and the window repairs on frame {frame}"
        );
    }
    assert_eq!(
        theme_commands(&mut app, &ctx, true),
        0,
        "eight attempts, not once per focus"
    );
    Ok(())
}

/// A file from the repository root, which is where the shipped pack and its corpus
/// live. A test of an artefact reads the artefact.
fn repo_file(path: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(path)
}

#[test]
fn a_scaffolded_pack_shows_what_moved_since_the_one_compiled_in() -> Result<(), Problem> {
    // F2, seen by a person: next year's pack arrives from a folder, and the window says
    // what changed instead of applying it silently. The diff is the domain's own
    // function — the one `cargo xtask rules diff` prints.
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let rules = dir.path().join("rules").join("pt");
    std::fs::create_dir_all(&rules)?;
    let shipped: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(repo_file("assets/rules/pt/2026.json"))?)?;
    let next = vnf_core::rollover::scaffold(&shipped, 2027, "2026-12-01")?;
    std::fs::write(rules.join("2027.json"), serde_json::to_string_pretty(&next)?)?;

    let home = dir.path().display().to_string();
    let pack = rules.join("2027.json").display().to_string();
    let env = Env::for_test(&[("HOME", &home), ("VN_FINANCE_RULES", &pack)], false);
    let session = Session::open_in(dir.path(), &env, env!("CARGO_PKG_VERSION"), 2027)?;
    let mut app = App::build(session, "2027-01-10", 2027);
    app.go(Page::Regras);
    let texts: Vec<String> = painted_text_at(&mut app, vec2(1280.0, 2600.0))
        .into_iter()
        .map(|(text, _)| text)
        .collect();

    assert!(
        texts
            .iter()
            .any(|text| text.contains("Alterações face ao pacote embutido")),
        "the page must say the pack is not the one it was built with: {texts:?}"
    );
    assert!(
        texts.iter().any(|text| text.contains("desatualizada")),
        "every carried rule must be shown as not reconfirmed: {texts:?}"
    );
    let model = app.model().ok_or("the window has a model")?;
    let changes = model.rules.changes.as_ref().ok_or("a diff must be carried")?;
    assert_eq!((changes.from_year, changes.to_year), (2026, 2027));
    assert!(changes.total() > 0, "a scaffolded pack differs");
    Ok(())
}

#[test]
fn the_rules_page_reports_a_copy_that_verified_and_the_ones_that_are_missing() -> Result<(), Problem> {
    // The evidence layer, seen by a person: one source whose bytes and quote check
    // out, and a page that says so instead of showing a citation with no basis.
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let rules = dir.path().join("rules").join("pt");
    std::fs::create_dir_all(rules.join("sources"))?;
    std::fs::copy(repo_file("assets/rules/pt/2026.json"), rules.join("2026.json"))?;
    std::fs::copy(
        repo_file("assets/rules/pt/sources/at-cirs-art60.html"),
        rules.join("sources").join("at-cirs-art60.html"),
    )?;
    let home = dir.path().display().to_string();
    let pack = rules.join("2026.json").display().to_string();
    let env = Env::for_test(&[("HOME", &home), ("VN_FINANCE_RULES", &pack)], false);

    let session = Session::open_in(dir.path(), &env, env!("CARGO_PKG_VERSION"), YEAR)?;
    let mut app = App::build(session, TODAY, YEAR);
    app.go(Page::Regras);
    // Taller than the window so the evidence card is actually laid out: the page
    // scrolls, and a shape that was never painted cannot be asserted on.
    let texts: Vec<String> = painted_text_at(&mut app, vec2(1280.0, 2600.0))
        .into_iter()
        .map(|(text, _)| text)
        .collect();

    assert!(
        texts.iter().any(|text| text == "1 de 22"),
        "the page must say one source is backed by a verified copy: {texts:?}"
    );
    // And the rule that rests on that article knows it: the model carries the state of
    // each citation, so the table can say "citação conferida" without the page
    // deciding for itself what "verified" means.
    let model = app.model().ok_or("the window has a model")?;
    let row = model
        .rules
        .obligations
        .iter()
        .find(|row| row.rule.id == "irs.modelo3")
        .ok_or("the pack declares irs.modelo3")?;
    assert_eq!(row.confirmed(), 1, "art. 60.º was copied in and verified");
    assert_eq!(
        row.citations.first().map(|citation| citation.passage_id.as_str()),
        Some("art60-n1")
    );
    assert!(
        texts.iter().any(|text| text.contains("Cópia local das fontes")),
        "the section is missing: {texts:?}"
    );
    assert!(
        texts.iter().any(|text| text.contains("não está no corpus")),
        "a promised copy that is not here must be named: {texts:?}"
    );
    Ok(())
}

#[test]
fn a_refused_rule_pack_is_reported_on_the_rules_page() -> Result<(), Problem> {
    // A pack file the resolver finds and must refuse: the window has to open on the
    // pack it can trust and say, in the page where the law lives, which file was
    // dropped and why. Silence here would leave a person believing their 2027 pack is
    // in use while the 2026 one is computing every date.
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let broken = dir.path().join("pacote-mau.json");
    std::fs::write(&broken, "{\"jurisdiction\":\"PT\"")?;
    let home = dir.path().display().to_string();
    let pack = broken.display().to_string();
    let env = Env::for_test(&[("HOME", &home), ("VN_FINANCE_RULES", &pack)], false);

    let session = Session::open_in(dir.path(), &env, env!("CARGO_PKG_VERSION"), YEAR)?;
    let mut app = App::build(session, TODAY, YEAR);
    app.go(Page::Regras);
    let texts = painted_text(&mut app);

    assert!(
        texts.iter().any(|text| text.contains("recusado")),
        "the page must say a pack was refused: {texts:?}"
    );
    assert!(
        texts.iter().any(|text| text.contains("pacote-mau.json")),
        "the page must name the file: {texts:?}"
    );
    assert!(
        texts.iter().any(|text| text.contains("embutido no binário")),
        "the page must say which pack is actually in use: {texts:?}"
    );
    Ok(())
}

#[test]
fn a_small_window_scrolls_rather_than_losing_the_page() -> Result<(), Problem> {
    // A window at the smallest size the application allows: every page has to lay out
    // inside a viewport it does not fit, which is what the pair of scroll areas are for.
    // A panic or a collapsed page here is the bug the bars were added to fix.
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    let ctx = egui::Context::default();
    for page in Page::ALL.iter().copied() {
        app.go(page);
        let shapes = draw_at(&mut app, &ctx, vec2(WINDOW_MIN[0], WINDOW_MIN[1]));
        assert!(
            shapes > 100,
            "{} drew only {shapes} shapes in a small window",
            page.label()
        );
    }
    Ok(())
}

#[test]
fn the_rail_fits_in_the_smallest_window_the_app_allows() -> Result<(), Problem> {
    // The rail does not scroll, so the only thing that keeps every page button and the
    // profile reachable is the minimum window height. This measures the list against
    // that height: add a page and this fails, rather than the eleventh button being cut
    // off in a window nobody tried.
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    let texts = painted_text_at(&mut app, vec2(WINDOW_MIN[0], WINDOW_MIN[1]));

    // Where the foot panel begins: the rail's content has to end above it, and the label
    // a row paints sits in the middle of a row `RAIL_ROW` high.
    let rail_bottom = WINDOW_MIN[1] - RAIL_FOOT;
    for label in ["About", "Perfil"] {
        let bottom = texts
            .iter()
            .find(|(text, _)| text == label)
            .map(|(_, rect)| rect.center().y + RAIL_ROW / 2.0);
        assert!(
            bottom.is_some_and(|bottom| bottom < rail_bottom),
            "the {label} row {bottom:?} does not fit above the rail's foot at \
             {rail_bottom:.0} in the smallest allowed window ({} px tall); raise \
             WINDOW_MIN or tighten the rail",
            WINDOW_MIN[1]
        );
    }
    Ok(())
}

#[test]
fn every_page_draws_without_panicking() -> Result<(), Problem> {
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    for page in Page::ALL.iter().copied() {
        app.go(page);
        let shapes = draw(&mut app);
        assert!(shapes > 50, "{} drew only {shapes} shapes", page.label());
    }
    Ok(())
}

#[test]
fn no_page_paints_past_the_right_edge() -> Result<(), Problem> {
    // The window scrolls down and never sideways, so a page that is wider than its
    // column is a page with something cut off and no way to reach it. This is the check
    // that the tables scale, the hints truncate and the prose wraps — at the smallest
    // window the application allows and at a maximised one.
    //
    // It measures the words, and a word can be painted *inside* a box that has grown past
    // the window while the text itself is clipped to it. `no_painted_box_reaches_past_the
    // _right_edge` is the other half: the box, the panel and the scroll bar.
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    for size in [vec2(WINDOW_MIN[0], WINDOW_MIN[1]), vec2(1280.0, 900.0)] {
        for page in Page::ALL.iter().copied() {
            app.go(page);
            let texts = painted_text_at(&mut app, size);
            let right = size.x - CONTENT_MARGIN;
            let widest = texts
                .iter()
                .filter(|(_, rect)| rect.min.x >= SIDEBAR_WIDTH)
                .max_by(|a, b| a.1.max.x.total_cmp(&b.1.max.x));
            let Some((text, rect)) = widest else {
                continue;
            };
            assert!(
                rect.max.x <= right + 1.0,
                "{} paints {text:?} out to {:.0} in a window {:.0} wide (the page ends \
                 at {right:.0}); make the table fit or the text wrap",
                page.label(),
                rect.max.x,
                size.x
            );
        }
    }
    Ok(())
}

/// Every rectangle the window painted, with its fill, in painting order.
///
/// The bar and the page's own edges are rectangles, not text: a check on the words alone
/// cannot see that a card, a panel or a scroll area has grown past the window.
fn painted_rects_at(app: &mut App, ctx: &egui::Context, size: egui::Vec2) -> Vec<(Rect, egui::Color32)> {
    fn collect(shape: &egui::Shape, out: &mut Vec<(Rect, egui::Color32)>) {
        match shape {
            egui::Shape::Rect(rect) => out.push((rect.rect, rect.fill)),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, out);
                }
            }
            _ => {}
        }
    }

    vnf_ui::brand::install(ctx, app.theme().is_dark());
    let mut rects = Vec::new();
    for _ in 0..RECTS_SETTLED {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.draw(ui));
        rects.clear();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut rects);
        }
        output.textures_delta.clear();
    }
    rects
}

/// Passes enough for a scroll bar's appearance animation to finish.
///
/// The bar fades its width and margins in over a quarter of a second, so a window
/// measured on the fourth frame — which is enough for the panels — shows a bar two thirds
/// of its final width, and a check on where the bar *is* would be measuring an animation.
const RECTS_SETTLED: usize = 40;

#[test]
fn no_painted_box_reaches_past_the_right_edge() -> Result<(), Problem> {
    // `no_page_paints_past_the_right_edge` checks the words; this checks the boxes, and
    // the box is where the layout went wrong: the pack's 21 open questions were laid out
    // on one line each — a label inside a horizontal row does not wrap — which made the
    // page 7 366 points wide. A vertical scroll area expands to fit its content along the
    // axis it does not scroll, so the bar was painted at x ≈ 7 648: outside a 1 280-point
    // window and clipped away. The page could not be dragged down and the overflow could
    // never be shown. Measured at both sizes the window allows, for every page.
    //
    // The allowance is the scroll bar's own column, read from the style the window was
    // built with: a scroll area reports its content *plus* that column to the panel it
    // sits in, so the panel — a background, not content — can be that much wider than its
    // viewport on a page whose content exactly fills it. Where the bar actually is, and
    // whether a person can see it, is `the_rules_page_paints_a_scroll_bar_a_person_can_
    // see`; a page that runs away is hundreds of points and still fails here.
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    for size in [vec2(WINDOW_MIN[0], WINDOW_MIN[1]), vec2(1280.0, 900.0)] {
        for page in Page::ALL.iter().copied() {
            app.go(page);
            let ctx = egui::Context::default();
            let rects = painted_rects_at(&mut app, &ctx, size);
            let right = size.x + ctx.style_of(egui::Theme::Light).spacing.scroll.allocated_width();
            if let Some((rect, _)) = rects
                .iter()
                .filter(|(rect, _)| rect.max.x > right || rect.min.x < -1.0)
                .max_by(|a, b| a.0.max.x.total_cmp(&b.0.max.x))
            {
                return Err(format!(
                    "{} paints a box out to {:.0} in a window {:.0} wide, past the {right:.0} \
                     a page with a scroll bar has: {rect:?}",
                    page.label(),
                    rect.max.x,
                    size.x
                )
                .into());
            }
        }
    }
    Ok(())
}

#[test]
fn the_rules_page_paints_a_scroll_bar_a_person_can_see() -> Result<(), Problem> {
    // The page that made the bar's absence obvious: its two tables — every source the
    // pack cites and every obligation it declares — make it many screens tall, and a bar
    // outside the window is a page with no way down. This finds the bar by
    // its geometry — the theme's 8-point bar, four points inside the page's right margin —
    // and by its colour, the palette's own `scroll` token, which the theme pins at 3:1
    // against what it sits on.
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    app.go(Page::Regras);
    let size = vec2(1280.0, 900.0);
    let ctx = egui::Context::default();
    let rects = painted_rects_at(&mut app, &ctx, size);

    let palette = vnf_ui::theme::palette(&ctx);
    let handle = rects.iter().find(|(rect, fill)| {
        (rect.width() - 8.0).abs() < 0.5
            && rect.min.x > size.x - 60.0
            && rect.height() > 20.0
            && *fill == palette.scroll
    });
    let (rect, _) = handle.ok_or(
        "no scroll bar was painted inside the window: the page is either taller than the \
         window with no bar, or the bar was painted outside it",
    )?;
    assert!(
        rect.max.x <= size.x,
        "the scroll bar ends at {:.0}, past the window's edge at {:.0}",
        rect.max.x,
        size.x
    );
    assert!(
        rect.height() < size.y - 100.0,
        "the handle covers the whole window, so it says nothing about the position"
    );
    Ok(())
}

#[test]
fn every_page_draws_without_a_profile_too() -> Result<(), Problem> {
    // The pages that need a profile say so; the rest must keep working without one.
    let dir = tempfile::tempdir()?;
    let mut app = app_for(dir.path())?;
    for page in Page::ALL.iter().copied() {
        app.go(page);
        let shapes = draw(&mut app);
        assert!(
            shapes > 50,
            "{} must draw without a profile ({shapes})",
            page.label()
        );
    }
    Ok(())
}

#[test]
fn the_window_redraws_after_a_reload() -> Result<(), Problem> {
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    let first = draw(&mut app);
    app.reload();
    let second = draw(&mut app);
    assert!(first > 0 && second > 0);
    // A second pass over the same model must not drift.
    assert_eq!(first, second, "the same model must draw the same way twice");
    Ok(())
}

/// Every painted string, with the font family it was set in.
///
/// A shape carries the laid-out galley, and the galley's job carries the format of each
/// section: that is close enough to "how the window drew it" to hold a typographic
/// decision to a test, which no assertion about the words alone can do.
fn painted_fonts_at(app: &mut App, size: egui::Vec2) -> Vec<(String, egui::FontFamily)> {
    fn collect(shape: &egui::Shape, out: &mut Vec<(String, egui::FontFamily)>) {
        match shape {
            egui::Shape::Text(text) => {
                let family = text
                    .galley
                    .job
                    .sections
                    .first()
                    .map_or(egui::FontFamily::Proportional, |section| {
                        section.format.font_id.family.clone()
                    });
                out.push((text.galley.text().to_owned(), family));
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, out);
                }
            }
            _ => {}
        }
    }

    let ctx = egui::Context::default();
    vnf_ui::brand::install(&ctx, app.theme().is_dark());
    let mut fonts = Vec::new();
    for _ in 0..SETTLED {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.draw(ui));
        fonts.clear();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut fonts);
        }
        output.textures_delta.clear();
    }
    fonts
}

#[test]
fn the_invoices_page_sets_money_in_the_body_face_and_states_the_count_once() -> Result<(), Problem> {
    // Two decisions from the review of this page, held as tests because both are easy to
    // undo by accident.
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    app.go(Page::Recibos);
    // Taller than the window, so the footnote and the last row are actually laid out.
    let size = vec2(1400.0, 1600.0);
    let texts: Vec<String> = painted_text_at(&mut app, size)
        .into_iter()
        .map(|(text, _)| text)
        .collect();

    // The count lives in the heading, once, and says "2 documentos" — not the "documento(s)"
    // that used to be repeated under five figures.
    assert!(
        texts.iter().any(|text| text == "Exercício 2026 · 2 documentos"),
        "the heading must state the count: {texts:?}"
    );
    assert!(
        !texts.iter().any(|text| text.contains("documento(s)")),
        "the count is still written with a placeholder plural: {texts:?}"
    );
    // And the four figures are the four terms of the sum above the table.
    for label in [
        "BASE TRIBUTÁVEL",
        "IVA LIQUIDADO",
        "RETENÇÃO SOFRIDA",
        "LÍQUIDO A RECEBER",
    ] {
        assert!(
            texts.iter().any(|text| text == label),
            "the figures lost {label}: {texts:?}"
        );
    }

    // No money and no date is set in the monospace face: mono is for identifiers, and a
    // table in two alphabets was what made this page look assembled rather than designed.
    for (text, family) in painted_fonts_at(&mut app, size) {
        if text.ends_with('€') || text.starts_with("2026-") {
            assert_ne!(
                family,
                egui::FontFamily::Monospace,
                "{text:?} is set in the monospace face"
            );
        }
    }
    Ok(())
}

#[test]
fn the_refusal_window_draws() -> Result<(), Problem> {
    // The window shown when the vault cannot be opened at all, which is the one path
    // a person reaches only when something is already wrong.
    let ctx = egui::Context::default();
    let mut failure = Failure::for_test(
        "o cofre não pode viver dentro do repositório da aplicação.".to_owned(),
        TODAY,
    );
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| failure.draw(ui));
    let shapes = output.shapes.len();
    output.textures_delta.clear();
    assert!(shapes > 5, "the refusal window drew {shapes} shapes");
    Ok(())
}

#[test]
fn the_profile_form_draws_over_the_page() -> Result<(), Problem> {
    let dir = tempfile::tempdir()?;
    let mut app = app_for(dir.path())?;
    app.open_profile();
    let shapes = draw(&mut app);
    assert!(shapes > 100, "the form over an empty vault drew {shapes} shapes");
    // And drawing it twice must not change it: the form is state, not a recomputation.
    let again = draw(&mut app);
    assert_eq!(shapes, again);
    Ok(())
}

#[test]
fn the_profile_form_is_filled_from_the_vault() -> Result<(), Problem> {
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let session = session(dir.path())?;
    let profile = session
        .vault()
        .load_profile()?
        .ok_or("the fixture has a profile")?;
    let form = Form::from_profile(Some(&profile));
    assert_eq!(form.nif, "123456789");
    assert_eq!(form.name, "Pessoa Exemplo");
    assert_eq!(form.start_date, "2019-04-01");
    assert_eq!(form.iva, vnf_core::types::IvaRegime::Trimestral);
    assert_eq!(
        form.coefficient_bp(),
        Some(7500),
        "the coefficient round-trips as percent"
    );
    Ok(())
}

#[test]
fn a_completed_obligation_is_written_and_shown() -> Result<(), Problem> {
    use vnf_ui::pages::Action;

    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let mut app = app_for(dir.path())?;
    app.go(Page::Agenda);
    let done = |app: &App| {
        app.model()
            .map(|model| {
                model
                    .agenda
                    .iter()
                    .filter(|instance| instance.status == vnf_core::types::InstanceStatus::Done)
                    .count()
            })
            .unwrap_or_default()
    };
    assert_eq!(done(&app), 0, "a fresh vault has nothing marked handled");
    let target = app
        .model()
        .and_then(|model| model.agenda.first().cloned())
        .ok_or("the seeded profile must produce an agenda")?;
    // The window performs the write the page asked for, through the session.
    app.perform(Action::Complete {
        id: target.id.clone(),
        rule_id: target.rule_id.clone(),
        due_date: target.due_date.clone(),
    });
    assert_eq!(
        done(&app),
        1,
        "marking one handled must show up in the rebuilt model"
    );
    // And the page it is on still draws.
    assert!(draw(&mut app) > 50);
    Ok(())
}

/// The bytes of one of the golden PDF fixtures, which the reference itself parsed.
///
/// Reusing them means the window's flow is tested against a document that is already
/// known to read correctly, rather than against a second invented one.
fn golden_pdf(case: usize) -> Result<Vec<u8>, Problem> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("core")
        .join("tests")
        .join("golden")
        .join("pdf.json");
    let fixture: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    let hex = fixture["cases"][case]["bytesHex"]
        .as_str()
        .ok_or("the fixture has hex bytes")?;
    Ok(hex
        .as_bytes()
        .chunks(2)
        .filter_map(|pair| {
            let high = char::from(*pair.first()?).to_digit(16)?;
            let low = char::from(*pair.get(1)?).to_digit(16)?;
            u8::try_from(high * 16 + low).ok()
        })
        .collect())
}

#[test]
fn an_invoice_outside_the_scope_of_the_tax_draws_with_its_own_label() -> Result<(), Problem> {
    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    {
        let session = session(dir.path())?;
        let now = vnf_store::now_iso8601();
        // A document with no VAT whose stated ground is "não sujeito" — which is not the
        // art. 53.º exemption and must not be shown as one. Every value here is invented
        // for the fixture.
        let invoice = vnf_core::estimate::Invoice {
            id: "inv_sem_iva".to_owned(),
            number: "FR TESTE/2026/8".to_owned(),
            date: "2026-03-10".to_owned(),
            client_name: "Empresa Exemplo, Lda.".to_owned(),
            client_nif: Some("501234560".to_owned()),
            client_country: "PT".to_owned(),
            description: "Formação de exemplo".to_owned(),
            base_cents: 10_000,
            iva_rate_bp: 0,
            vat_treatment: vnf_core::estimate::VatTreatment::NaoSujeito,
            retention_bp: 0,
            atcud: Some("ABCD1234-2".to_owned()),
            status: vnf_core::estimate::InvoiceStatus::Paid,
            payment_proof_in_vault: true,
        };
        session.vault().append_invoice(&invoice, &now)?;
    }

    let mut app = app_for(dir.path())?;
    app.go(Page::Recibos);
    assert!(
        draw(&mut app) > 50,
        "the invoice list has to draw an invoice it does not have a rate for"
    );
    let invoices = app
        .model()
        .map(|model| model.invoices.clone())
        .unwrap_or_default();
    let added = invoices
        .iter()
        .find(|invoice| invoice.number == "FR TESTE/2026/8")
        .ok_or("the invoice must be in the list")?;
    assert_eq!(
        added.vat_treatment,
        vnf_core::estimate::VatTreatment::NaoSujeito,
        "the ledger keeps the ground the document stated"
    );
    Ok(())
}

#[test]
fn a_pdf_imported_through_the_window_lands_in_the_ledger() -> Result<(), Problem> {
    use vnf_ui::pages::Action;

    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let document = dir.path().join("fatura.pdf");
    std::fs::write(&document, golden_pdf(0)?)?;

    let mut app = app_for(dir.path())?;
    assert_eq!(
        app.model().map(|model| model.invoices.len()),
        Some(2),
        "two seeded invoices"
    );

    app.go(Page::Recibos);
    app.perform(Action::ParseReceipt {
        path: document.display().to_string(),
    });

    // What the document said reached the form, including the figures.
    let form = app.receipt_form();
    assert!(form.open);
    assert_eq!(form.date, "2026-03-15");
    assert_eq!(form.client_name, "Empresa Exemplo, Lda.");
    assert_eq!(form.iva_rate, "23");
    assert!(!form.base.is_empty(), "the base must have been read");
    assert!(
        form.document_file.is_some(),
        "the PDF is archived before anything is recorded"
    );

    // And confirming it writes one invoice.
    let confirmation = form.confirmation();
    app.perform(Action::SaveReceipt {
        confirmation: Box::new(confirmation),
    });
    assert_eq!(
        app.model().map(|model| model.invoices.len()),
        Some(3),
        "the confirmed document must be one more ledger line"
    );

    // The list reads newest first, so a document recorded later but dated earlier takes
    // its place in time rather than sitting at the top.
    let invoices = app
        .model()
        .map(|model| model.invoices.clone())
        .unwrap_or_default();
    assert_eq!(
        invoices
            .iter()
            .map(|invoice| invoice.date.as_str())
            .collect::<Vec<&str>>(),
        vec!["2026-05-04", "2026-03-15", "2026-02-10"],
        "the table is ordered by date, newest first"
    );
    let added = invoices
        .iter()
        .find(|invoice| invoice.date == "2026-03-15")
        .ok_or("the imported invoice must be in the list")?;
    assert_eq!(added.base_cents, 100_000);
    assert_eq!(added.iva_rate_bp, 2300);
    assert_eq!(added.retention_bp, 0, "the document says Sem retenção");
    assert_eq!(added.client_country, "PT");
    assert!(added.payment_proof_in_vault, "the archived PDF is the proof");

    // The page redraws with the new line.
    assert!(draw(&mut app) > 50);
    Ok(())
}

#[test]
fn a_document_issued_by_somebody_else_is_refused_by_the_window() -> Result<(), Problem> {
    use vnf_ui::pages::Action;

    let dir = tempfile::tempdir()?;
    seeded(dir.path())?;
    let document = dir.path().join("alheia.pdf");
    std::fs::write(&document, golden_pdf(4)?)?;

    let mut app = app_for(dir.path())?;
    app.perform(Action::ParseReceipt {
        path: document.display().to_string(),
    });
    let confirmation = app.receipt_form().confirmation();
    app.perform(Action::SaveReceipt {
        confirmation: Box::new(confirmation),
    });

    assert_eq!(
        app.model().map(|model| model.invoices.len()),
        Some(2),
        "nothing may be added: the issuer is not the profile"
    );
    assert!(
        app.receipt_form()
            .problems
            .iter()
            .any(|problem| problem.contains("RECEBESTE") || problem.contains("não pode entrar")),
        "the refusal must say why: {:?}",
        app.receipt_form().problems
    );
    Ok(())
}

/// The model a page draws from, so a test can check what it would draw.
#[allow(dead_code)]
fn model_of(session: &Session) -> Result<DashboardModel, Problem> {
    Ok(session.reload(TODAY, 2026)?)
}
