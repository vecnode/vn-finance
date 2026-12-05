//! The window: the shell's chrome, the page it is showing, and the forms above it.
//!
//! The browser panel's navigation lived in the URL hash. A desktop window has no
//! address bar, so the page is a value and the rail writes it. What the URL bought — a
//! page you can come back to, and a back button — becomes a remembered page and
//! Ctrl+1..9, and what it cost — a hash that could disagree with what was on screen — is
//! gone.
//!
//! The top bar, the grouped rail, the page header and the theme switch are
//! `vn_shell::chrome::Chrome`; this file keeps the window's own state, the page it
//! resolves to, its forms, and the one write path every page goes through.

use vn_core::notice::Notice;
use vn_shell::chrome::{Chrome, ShellEvent, View};
use vn_shell::meta::AppMeta;
use vn_shell::prefs::WindowPrefs;
use vn_ui::screen::Screen;
use vnf_core::profile::ProblemLevel;
use vnf_store::model::DashboardModel;
use vnf_store::risk::RiskLevel;

use vn_ui::icons::Icon;

use crate::brand;
use crate::pages::{self, agenda, profile, receipt_form};
use crate::session::Session;
use crate::theme;
use crate::widgets::{self, Tone};

/// One page of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    /// The dashboard: alerts, figures and the fiscal situation.
    #[default]
    Painel,
    /// What the law obliges, and when.
    Agenda,
    /// The invoices issued this year.
    Recibos,
    /// The quarter's Segurança Social contribution, step by step.
    SegurancaSocial,
    /// IVA charged, by quarter.
    Iva,
    /// IRS withheld, the reserve, and the taxable base.
    Irs,
    /// Where the files live, what is archived, and the PDF invoices.
    Cofre,
    /// The law behind every figure.
    Regras,
    /// Profile, vault and rule pack, in one place.
    Diagnostico,
    /// The window's own preferences. Today that is the theme, and nothing else.
    Definicoes,
    /// What this application does not do.
    Sobre,
}

impl Screen for Page {
    const ALL: &'static [Self] = &[
        Self::Painel,
        Self::Agenda,
        Self::Recibos,
        Self::SegurancaSocial,
        Self::Iva,
        Self::Irs,
        Self::Cofre,
        Self::Regras,
        Self::Diagnostico,
        Self::Definicoes,
        Self::Sobre,
    ];

    fn slug(self) -> &'static str {
        match self {
            Self::Painel => "painel",
            Self::Agenda => "agenda",
            Self::Recibos => "recibos",
            Self::SegurancaSocial => "seguranca-social",
            Self::Iva => "iva",
            Self::Irs => "irs",
            Self::Cofre => "cofre",
            Self::Regras => "regras",
            Self::Diagnostico => "diagnostico",
            Self::Definicoes => "definicoes",
            Self::Sobre => "sobre",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Painel => "Resumo",
            Self::Agenda => "Agenda fiscal",
            Self::Recibos => "Faturas emitidas",
            Self::SegurancaSocial => "Segurança Social",
            Self::Iva => "IVA",
            Self::Irs => "IRS",
            Self::Cofre => "Cofre de documentos",
            Self::Regras => "Regras & fontes",
            Self::Diagnostico => "Diagnóstico",
            Self::Definicoes => "Definições",
            Self::Sobre => "About",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Painel => "Indicadores do exercício, enquadramento fiscal e alertas",
            Self::Agenda => "O que a lei obriga, e quando",
            Self::Recibos => "Os documentos que emitiste neste exercício",
            Self::SegurancaSocial => "A contribuição do trimestre, passo a passo",
            Self::Iva => "O IVA liquidado, por trimestre",
            Self::Irs => "Retenções sofridas, reserva e rendimento tributável",
            Self::Cofre => "Onde vivem os ficheiros, o que está arquivado e as faturas em PDF",
            Self::Regras => "A lei citada por trás de cada número",
            Self::Diagnostico => "Perfil, cofre e pacote de regras",
            Self::Definicoes => "A aparência da janela",
            Self::Sobre => "O que esta aplicação não faz",
        }
    }

    fn group(self) -> &'static str {
        match self {
            Self::Painel | Self::Agenda => "Geral",
            Self::Recibos | Self::SegurancaSocial | Self::Iva | Self::Irs => "Faturação e obrigações",
            _ => "Arquivo e apoio",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Painel => Icon::Dashboard,
            Self::Agenda => Icon::Calendar,
            Self::Recibos => Icon::Invoice,
            Self::SegurancaSocial => Icon::Shield,
            Self::Iva => Icon::Percent,
            Self::Irs => Icon::Form,
            Self::Cofre => Icon::Lock,
            Self::Regras => Icon::Book,
            Self::Diagnostico => Icon::Info,
            Self::Definicoes => Icon::Sliders,
            Self::Sobre => Icon::Info,
        }
    }
}

impl Page {
    /// Whether its numbers need the profile.
    ///
    /// Without one there is no framework, no agenda and no estimate — and a page that
    /// showed zeros would be showing data it does not have.
    #[must_use]
    pub fn needs_profile(self) -> bool {
        matches!(
            self,
            Self::Agenda | Self::Recibos | Self::SegurancaSocial | Self::Iva | Self::Irs
        )
    }

    /// Whether the alert strip belongs on it.
    ///
    /// Two pages are about what is due; everywhere else the subject is something else,
    /// and a green "no alerts" repeated on ten tabs stops being read.
    #[must_use]
    pub fn shows_alerts(self) -> bool {
        matches!(self, Self::Painel | Self::Agenda)
    }
}

/// The size the window opens at.
///
/// Wide enough for the invoices table to keep its nine columns without dropping IVA and
/// Retenção, and tall enough for a page's heading, its figures and a screenful of rows
/// before the first scroll. The first version opened at 1180 × 780, which is the size of
/// a small laptop panel and made the widest page wrap on the machine it was reviewed on.
pub const WINDOW_START: [f32; 2] = [1400.0, 900.0];

/// The smallest the window may be made.
///
/// The height is not an aesthetic choice. The rail lists eleven pages in three groups
/// and closes with the profile button, and the rail does not scroll, so the whole list
/// has to fit above the privacy lines at its foot. Measured, the list ends at 648 points
/// and the foot begins at `height - 64`, so 740 leaves the last row 28 points of air.
/// `the_rail_fits_in_the_smallest_window` checks exactly that, so a page added to
/// `Page::ALL` which pushes the list past this height fails the test instead of quietly
/// hiding the last button under the foot.
pub const WINDOW_MIN: [f32; 2] = [920.0, 740.0];

/// The height of the rail's foot: the two lines that say where the data lives.
///
/// Fixed rather than measured from the text, because the rail's fit is computed from it
/// and the calculation has to hold on the first frame, before any text has been laid
/// out.
pub const RAIL_FOOT: f32 = 64.0;

/// The height of one row of the rail, page or button.
///
/// Not private, because "does the last row still fit" is a question the render test
/// answers from the label it can see, and the row extends above and below that label.
pub const RAIL_ROW: f32 = 32.0;

/// The window.
///
/// Two palettes, one product. The theme is a preference stored in the vault (see the
/// Definições page), so the window draws what the person chose and survives the next
/// launch; the system's own dark mode never repaints it, because the preference is
/// pinned rather than followed.
pub struct App {
    session: Session,
    model: Option<DashboardModel>,
    /// The message a failed load left behind, shown instead of a page of nothing.
    problem: Option<String>,
    /// The page the window believes is showing. The chrome owns navigation; this mirrors
    /// it so `perform` and the tests can read it without reaching into the shell.
    page: Page,
    today: String,
    year: i64,
    /// The suite's chrome: top bar, grouped rail, page header and theme switch.
    ///
    /// Built once and rebuilt only when the page or the palette changes underneath it
    /// (a page asked to go elsewhere, or the vault was told a new theme).
    chrome: Option<Chrome>,
    /// A page the window was asked to show by something other than the rail.
    ///
    /// The chrome owns navigation and has no setter: a page that asks for another one is
    /// honoured by rebuilding the chrome at the end of the frame. The request was a click,
    /// and a click repaints, so the extra frame is not seen.
    goto: Option<Page>,
    /// The sentence the notice shows, confirming the last thing that happened.
    status: Option<String>,
    /// Which agenda view is showing.
    filter: agenda::Filter,
    /// Which quarter the Segurança Social page shows.
    quarter: i64,
    /// The receipt-import form, and whether it is open.
    receipt: receipt_form::Form,
    /// The profile form, and whether it is open.
    profile: profile::Form,
    /// Which obligation's detail is open, by instance id.
    ///
    /// An id rather than a copy: the modal is drawn from the model on screen, so a date
    /// that moves or a citation that is re-checked is shown as it is now.
    obligation: Option<String>,
}
/// What the shell needs to know about this application.
fn meta() -> AppMeta {
    AppMeta {
        brand: brand::BRAND,
        app_id: "vn-finance",
        version: env!("CARGO_PKG_VERSION"),
    }
}

impl App {
    /// The chrome for a page and a palette.
    fn chrome_for(&self, page: Page, dark: bool) -> Chrome {
        Chrome::new(
            meta(),
            page,
            &WindowPrefs {
                screen: page.slug().to_owned(),
                dark,
            },
        )
    }

    /// Build the window from an open session.
    #[must_use]
    pub fn new(cc: &eframe::CreationContext<'_>, session: Session, today: &str, year: i64) -> Self {
        // The palette the vault says, before the first frame. The model is read here — it
        // does not need a window — so the window opens in the theme its owner chose
        // instead of guessing the default and repainting: a guess flashes the wrong
        // palette at every launch of a light window, and the first frame is also the one
        // whose title-bar message is the hardest to correct.
        let app = Self::build(session, today, year);
        // The typefaces, the brand and the palette, before the first frame. `set_fonts`
        // lands on the next pass, and the chrome sets its headings in the kit's semibold
        // family from frame zero.
        brand::install(&cc.egui_ctx, app.theme().is_dark());
        app
    }

    /// Build the window without a graphics context, which is what a render test does.
    #[must_use]
    pub fn build(session: Session, today: &str, year: i64) -> Self {
        let mut app = Self {
            session,
            model: None,
            problem: None,
            page: Page::Painel,
            today: today.to_owned(),
            year,
            chrome: None,
            goto: None,
            status: None,
            filter: agenda::Filter::default(),
            quarter: pages::painel::current_quarter(today),
            receipt: receipt_form::Form::default(),
            profile: profile::Form::default(),
            obligation: None,
        };
        app.reload();
        let dark = app.theme().is_dark();
        app.chrome = Some(app.chrome_for(Page::Painel, dark));
        app
    }

    /// The palette the window is drawing in: the vault's choice, or the default (the dark
    /// window) when the model could not be read at all.
    ///
    /// Public because a render test has to install the same palette on the context it
    /// lends the window: egui's style is per context, and a test that drew the window on
    /// a context still wearing the default style would be measuring a different product.
    #[must_use]
    pub fn theme(&self) -> vnf_store::settings::Theme {
        self.model
            .as_ref()
            .map(|model| model.settings.theme)
            .unwrap_or_default()
    }

    /// Rebuild the model, keeping the page it was showing.
    pub fn reload(&mut self) {
        match self.session.reload(&self.today, self.year) {
            Ok(model) => {
                self.model = Some(model);
                self.problem = None;
            }
            Err(error) => {
                self.model = None;
                self.problem = Some(error.to_string());
            }
        }
    }

    /// The page the rail should highlight.
    #[must_use]
    pub fn page(&self) -> Page {
        self.page
    }

    /// The receipt form, for a test that drives the import flow.
    #[must_use]
    pub fn receipt_form(&self) -> &receipt_form::Form {
        &self.receipt
    }

    /// Which obligation's detail is open, for a test that drives the flow.
    #[must_use]
    pub fn open_obligation(&self) -> Option<&str> {
        self.obligation.as_deref()
    }

    /// The model the window is showing, if it has one.
    #[must_use]
    pub fn model(&self) -> Option<&DashboardModel> {
        self.model.as_ref()
    }

    /// Show a page.
    ///
    /// The chrome owns navigation, so the request is remembered and the chrome rebuilt at
    /// the end of this frame. Calling it from a test does the same thing a click does.
    pub fn go(&mut self, page: Page) {
        self.page = page;
        self.goto = Some(page);
    }

    /// Open the profile form, filled from what the vault holds.
    pub fn open_profile(&mut self) {
        let current = self.model.as_ref().and_then(|model| model.profile.as_ref());
        self.profile = profile::Form::from_profile(current);
        self.profile.open = true;
    }

    /// Read a PDF, archive it, and show what it said.
    ///
    /// The document is archived BEFORE the fields are confirmed, because the archive is
    /// what proves the invoice exists later: an invoice recorded with no document is a
    /// claim, and the point of the Cofre is that the claim has evidence.
    fn parse_receipt(&mut self, path: &str) {
        let source = std::path::Path::new(path);
        if !source.is_file() {
            self.receipt.problems = vec![format!("Não encontrei nenhum ficheiro em {path}.")];
            self.receipt.open = true;
            self.receipt.stage = receipt_form::Stage::Idle;
            return;
        }
        let bytes = match std::fs::read(source) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.receipt = receipt_form::Form::starting();
                self.receipt.problems = vec![format!("Não consegui ler o ficheiro: {error}")];
                return;
            }
        };
        let now = vnf_store::now_iso8601();
        let document_file = match self.session.vault().add_document(
            source,
            vnf_store::documents::DocumentMeta {
                kind: Some("fatura"),
                obligation_id: None,
                invoice_id: None,
            },
            &now,
        ) {
            Ok(document) => Some(document.file),
            Err(error) => {
                self.status = Some(format!("O documento não foi arquivado: {error}"));
                None
            }
        };
        let pdf = vnf_core::pdf::extract_pdf_text(&bytes);
        let draft = vnf_core::receipt::parse_receipt(&pdf);
        let mut form = receipt_form::Form::starting();
        form.read(draft, document_file);
        self.receipt = form;
        self.reload();
    }

    /// Register what the form confirmed.
    fn save_receipt(&mut self, confirmation: &vnf_core::receipt::ReceiptConfirmation) {
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let (Some(draft), Some(profile)) = (self.receipt.draft.as_ref(), model.profile.as_ref()) else {
            self.receipt.problems =
                vec!["Falta o perfil ou o documento lido: não há fatura para registar.".to_owned()];
            return;
        };
        let now = vnf_store::now_iso8601();
        let count = model.invoices.len() + 1;
        let result = vnf_core::receipt::invoice_from_receipt(&vnf_core::receipt::ReceiptInvoiceInput {
            draft,
            pack: &self.session.pack().pack,
            profile,
            confirmed: confirmation,
            id: format!(
                "inv_{count}_{}",
                now.chars()
                    .filter(char::is_ascii_digit)
                    .take(14)
                    .collect::<String>()
            ),
            document_file: self.receipt.document_file.clone(),
            fallback_number: format!("S/N {count}"),
        });
        self.receipt.warnings = result.warnings.clone();
        if result.invoice.is_none() {
            self.receipt.problems = result.problems.clone();
            return;
        }
        if !result.problems.is_empty() {
            self.receipt.problems = result.problems.clone();
            return;
        }
        let Some(invoice) = result.invoice else {
            return;
        };
        // The PDF was archived before the invoice existed, so the index does not know
        // what it belongs to. Now it does: the document the invoice table shows is the
        // one this invoice was read from.
        let document_file = self.receipt.document_file.clone();
        match self.session.vault().append_invoice(&invoice, &now) {
            Ok(()) => {
                let linked = match &document_file {
                    Some(file) => self
                        .session
                        .vault()
                        .link_document_to_invoice(file, &invoice.id, &now),
                    None => Ok(false),
                };
                self.receipt = receipt_form::Form::default();
                self.reload();
                self.status = Some(match linked {
                    Ok(true) => format!(
                        "Fatura {} registada no livro, e o PDF ligado no cofre.",
                        invoice.number
                    ),
                    Ok(false) => format!("Fatura {} registada no livro.", invoice.number),
                    Err(error) => format!(
                        "Fatura {} registada no livro; o PDF não ficou ligado: {error}",
                        invoice.number
                    ),
                });
            }
            Err(error) => {
                self.receipt.problems = vec![error.to_string()];
            }
        }
    }

    /// What each rail item counts, from the one model.
    fn counters(&self) -> Counters {
        let Some(model) = &self.model else {
            return Counters::default();
        };
        let actionable = model
            .agenda
            .iter()
            .filter(|instance| {
                !matches!(
                    instance.status,
                    vnf_core::types::InstanceStatus::Done
                        | vnf_core::types::InstanceStatus::Untracked
                        | vnf_core::types::InstanceStatus::NotApplicable
                )
            })
            .count();
        let prefix = format!("{}-", self.year);
        Counters {
            agenda: Some(actionable),
            invoices: Some(
                model
                    .invoices
                    .iter()
                    .filter(|invoice| invoice.date.starts_with(&prefix))
                    .count(),
            ),
            cofre: Some(
                model
                    .agenda
                    .iter()
                    .filter(|instance| {
                        !instance.documents_to_keep.is_empty()
                            && matches!(
                                instance.status,
                                vnf_core::types::InstanceStatus::Overdue
                                    | vnf_core::types::InstanceStatus::DueSoon
                            )
                    })
                    .count(),
            ),
            regras: Some(model.pack.summary.obligations),
            diagnostico: Some(
                model
                    .profile_problems
                    .iter()
                    .filter(|problem| problem.level == ProblemLevel::Error)
                    .count()
                    + usize::from(model.meta.data_dir_risk.level == RiskLevel::Fatal),
            ),
        }
    }
    /// The body of one page, below the chrome's header.
    ///
    /// A page borrows the model immutably and returns what it wants done; the window
    /// performs it after the frame and rebuilds. Nothing here writes to the vault.
    fn page_actions(&mut self, ui: &mut egui::Ui, page: Page) -> Vec<pages::Action> {
        let mut actions = Vec::new();
        if let Some(problem) = self.problem.clone() {
            widgets::accented_card(ui, Tone::Danger, |ui| {
                ui.label(
                    egui::RichText::new("O cofre não pôde ser lido")
                        .size(theme::BODY)
                        .strong(),
                );
                ui.label(egui::RichText::new(problem).size(theme::BODY_SMALL));
            });
            return actions;
        }
        let year = self.year;
        let today = self.today.clone();
        // A page whose figures need the profile says so once, here, rather than each
        // page rendering its own version of the same paragraph.
        let needs_profile = self
            .model
            .as_ref()
            .is_some_and(|model| model.profile.is_none() && page.needs_profile());
        if needs_profile {
            let mut action = None;
            pages::needs_profile(ui, page, &mut action);
            actions.extend(action);
            return actions;
        }
        let Some(model) = self.model.as_ref() else {
            return actions;
        };
        let filter = self.filter;
        let quarter = self.quarter;
        let action = match page {
            Page::Painel => pages::painel::show(ui, model, &today, year),
            Page::Agenda => pages::agenda::show(ui, model, filter, &today),
            Page::Recibos => pages::recibos::show(ui, model, year),
            Page::SegurancaSocial => pages::seguranca_social::show(ui, model, &today, quarter),
            Page::Iva => pages::iva::show(ui, model, &today),
            Page::Irs => pages::irs::show(ui, model),
            Page::Cofre => pages::cofre::show(ui, model),
            Page::Regras => pages::regras::show(ui, model),
            Page::Diagnostico => pages::diagnostico::show(ui, model),
            Page::Definicoes => pages::definicoes::show(ui, model),
            Page::Sobre => pages::sobre::show(ui, model),
        };
        actions.extend(action);
        actions
    }
    /// Do one thing a page asked for.
    ///
    /// Public because it is the window's one write path: a page returns a
    /// [`pages::Action`] and this performs it, which is what lets a test drive a write
    /// the way a click does — through the session, never around it.
    pub fn perform(&mut self, action: pages::Action) {
        match action {
            pages::Action::Reload => self.reload(),
            pages::Action::GoTo(page) => self.go(page),
            pages::Action::Notice(message) => self.status = Some(message),
            pages::Action::SetFilter(filter) => self.filter = filter,
            pages::Action::SetQuarter(quarter) => self.quarter = quarter.clamp(1, 4),
            pages::Action::OpenProfile => self.open_profile(),
            pages::Action::CloseProfile => {
                self.profile.open = false;
                self.profile.message = None;
            }
            pages::Action::OpenReceipt => {
                self.receipt = receipt_form::Form::starting();
            }
            pages::Action::ParseReceipt { path } => self.parse_receipt(&path),
            pages::Action::SaveReceipt { confirmation } => self.save_receipt(&confirmation),
            pages::Action::CloseReceipt => {
                self.receipt = receipt_form::Form::default();
            }
            pages::Action::Complete {
                id,
                rule_id,
                due_date,
            } => {
                let now = vnf_store::now_iso8601();
                match self
                    .session
                    .vault()
                    .mark_completed(&id, &rule_id, &due_date, None, &now)
                {
                    Ok(()) => {
                        self.reload();
                        // The modal it was opened from has done its job; leaving it over
                        // a page that now says "tratada" would be a stale copy.
                        self.obligation = None;
                        self.status = Some(format!("Registado como tratado: {id}"));
                    }
                    Err(error) => self.status = Some(error.to_string()),
                }
            }
            pages::Action::SaveProfile {
                draft,
                coefficient_bp,
            } => {
                let current = self.session.vault().load_profile().ok().flatten();
                match vnf_core::profile::build_profile(&draft, current.as_ref(), Some(coefficient_bp)) {
                    Ok(profile) => {
                        let problems = vnf_core::profile::validate_profile(&profile, &self.today);
                        let errors: Vec<&vnf_core::profile::ProfileProblem> = problems
                            .iter()
                            .filter(|problem| problem.level == ProblemLevel::Error)
                            .collect();
                        if let Some(first) = errors.first() {
                            self.profile.message = Some((first.message.clone(), Tone::Danger));
                            return;
                        }
                        match self.session.vault().save_profile(&profile) {
                            Ok(()) => {
                                self.profile.open = false;
                                self.profile.message = None;
                                self.reload();
                                self.status = Some("Perfil guardado no cofre.".to_owned());
                            }
                            Err(error) => {
                                self.profile.message = Some((error.to_string(), Tone::Danger));
                            }
                        }
                    }
                    Err(error) => {
                        self.profile.message = Some((error.to_string(), Tone::Danger));
                    }
                }
            }
            pages::Action::ChooseVault => {
                self.status = Some(
                    "Escolher outra pasta chega com o seletor de ficheiros, na próxima etapa.".to_owned(),
                );
            }
            pages::Action::SetTheme(chosen) => {
                // A preference, written like every other write: through the session, then
                // the model is rebuilt from what the vault now holds. If the write fails
                // the window keeps drawing the theme it had, and the status line says why
                // rather than the chip claiming a change that did not happen.
                match self
                    .session
                    .vault()
                    .save_settings(&vnf_store::Settings { theme: chosen })
                {
                    Ok(()) => {
                        self.reload();
                        self.status = Some(format!(
                            "Tema {} guardado.",
                            pages::definicoes::label(chosen).to_lowercase()
                        ));
                    }
                    Err(error) => {
                        self.status = Some(format!("O tema não foi guardado: {error}"));
                    }
                }
            }
            pages::Action::OpenObligation { id } => {
                self.obligation = Some(id);
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl App {
    /// Draw the whole window into a UI.
    ///
    /// Separate from the `eframe::App` implementation so a test can draw the window
    /// with no graphics context at all — `Context::run_ui` is enough, and "it drew
    /// thousands of shapes and did not panic" is the one thing a headless test can
    /// honestly assert about a layout.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // The suite's kit draws from the brand the application installs; `App::new`
        // installs it with the fonts, and this covers a context a test lent the window.
        theme::install(&ctx, brand::BRAND);

        // The chrome owns the screen and the palette. It is rebuilt only when something
        // underneath it moved: a page asked to go elsewhere, or the vault was told a new
        // theme on the Definições page.
        let wanted_dark = self.theme().is_dark();
        let goto = self.goto.take();
        let stale = match self.chrome.as_ref() {
            Some(chrome) => goto.is_some() || chrome.is_dark() != wanted_dark,
            None => true,
        };
        if stale {
            let current = self
                .chrome
                .as_ref()
                .and_then(|chrome| Page::from_slug(chrome.screen_slug()))
                .unwrap_or(self.page);
            let page = goto.unwrap_or(current);
            self.page = page;
            self.chrome = Some(self.chrome_for(page, wanted_dark));
        }
        let Some(mut chrome) = self.chrome.take() else {
            return;
        };

        // The counts are read before the page callback borrows `self` mutably; the
        // closure captures the `Copy` value, not the window.
        let counters = self.counters();
        let badges = move |page: Page| counters.count_for(page);
        // The profile used to be the last row of the rail. The chrome's rail is the
        // suite's and has no application slot, so it is the page header's tool — the one
        // place a page can put an action without drawing its own title.
        let open_profile = std::cell::Cell::new(false);
        let tools = |ui: &mut egui::Ui| {
            if widgets::chip(ui, false, "Perfil").clicked() {
                open_profile.set(true);
            }
        };
        let notice = self.status.clone().map(Notice::info);
        let view = View::<Page> {
            badges: Some(&badges),
            header_tools: Some(&tools),
            notice,
            ..Default::default()
        };
        let output = chrome.show(ui, &view, &mut |ui, page| {
            self.page = page;
            self.page_actions(ui, page)
        });

        for event in output.events {
            match event {
                ShellEvent::SetScreen(page) => self.page = page,
                ShellEvent::SetDark(dark) => {
                    let theme = if dark {
                        vnf_store::settings::Theme::Dark
                    } else {
                        vnf_store::settings::Theme::Light
                    };
                    self.perform(pages::Action::SetTheme(theme));
                }
                ShellEvent::DismissNotice => self.status = None,
            }
        }
        if open_profile.get() {
            self.open_profile();
        }
        for action in output.actions {
            self.perform(action);
        }

        // The forms float above the page, so they can be opened from any of them.
        if let Some(action) = pages::profile::show(&ctx, &mut self.profile) {
            self.perform(action);
        }
        if let Some(action) = pages::receipt_form::show(&ctx, &mut self.receipt) {
            self.perform(action);
        }
        // The obligation detail floats like the forms do. It is passed the model and the
        // id it should show; the id is a field of this window, so the two borrows are of
        // different fields and neither outlives the call.
        let obligation = match self.model.as_ref() {
            Some(model) => pages::obligation::show(&ctx, model, &mut self.obligation),
            None => None,
        };
        if let Some(action) = obligation {
            self.perform(action);
        }

        // A page may have asked for another one, or the vault preference may have moved
        // under the chrome's own switch. Honour both, once, with the palette the model now
        // holds.
        let pending = self.goto.take();
        let wanted_dark = self.theme().is_dark();
        let current = Page::from_slug(chrome.screen_slug()).unwrap_or(self.page);
        let target = pending.unwrap_or(current);
        if pending.is_none() && chrome.is_dark() == wanted_dark {
            self.chrome = Some(chrome);
        } else {
            self.page = target;
            self.chrome = Some(self.chrome_for(target, wanted_dark));
        }
    }
}

/// What the rail shows beside each page.
///
/// The shell's badge is one count, so the urgent flag the old rail used to colour its
/// number is gone with the rail; a count of zero draws no badge at all.
#[derive(Debug, Clone, Copy, Default)]
struct Counters {
    agenda: Option<usize>,
    invoices: Option<usize>,
    cofre: Option<usize>,
    regras: Option<usize>,
    diagnostico: Option<usize>,
}

impl Counters {
    fn count_for(&self, page: Page) -> Option<usize> {
        match page {
            Page::Agenda => self.agenda,
            Page::Recibos => self.invoices,
            Page::Cofre => self.cofre,
            Page::Regras => self.regras,
            Page::Diagnostico => self.diagnostico,
            _ => None,
        }
    }
}

/// The window shown when the vault cannot be opened at all.
///
/// A refusal has to be readable in the window: this build has no console to print to,
/// and a launch that silently does nothing would be the worst failure of all.
pub struct Failure {
    message: String,
    today: String,
    /// Whether the light palette has been applied: the refusal window is white too.
    theme_applied: bool,
}

impl Failure {
    /// Build the window around a message.
    #[must_use]
    pub fn new(cc: &eframe::CreationContext<'_>, message: String, today: &str) -> Self {
        brand::install(&cc.egui_ctx, false);
        Self {
            message,
            today: today.to_owned(),
            theme_applied: true,
        }
    }

    /// Build it without a graphics context, for the render test.
    #[must_use]
    pub fn for_test(message: String, today: &str) -> Self {
        Self {
            message,
            today: today.to_owned(),
            theme_applied: false,
        }
    }

    /// Draw the window.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !self.theme_applied {
            theme::install(&ctx, brand::BRAND);
            theme::apply(&ctx, false);
            self.theme_applied = true;
        }
        theme::refresh_window_theme(&ctx);
        let palette = theme::palette(&ctx);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.bg)
                    .inner_margin(egui::Margin::symmetric(28, 22)),
            )
            .show(ui, |ui| {
                ui.set_max_width(880.0);
                widgets::section(
                    ui,
                    "vn-finance",
                    Some(&self.today),
                    Some("Esta janela não conseguiu abrir o teu cofre."),
                );
                widgets::accented_card(ui, Tone::Danger, |ui| {
                    ui.label(
                        egui::RichText::new("O cofre não pôde ser aberto")
                            .size(theme::BODY)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(&self.message).size(theme::BODY_SMALL));
                });
                ui.add_space(14.0);
                widgets::footnote(
                    ui,
                    "Nada foi alterado. Fecha a outra janela do vn-finance, ou move o cofre para \
                     fora do repositório da aplicação, e abre esta de novo.",
                );
            });
    }
}

impl eframe::App for Failure {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_eleven_pages_and_every_one_says_what_it_is_for() {
        assert_eq!(Page::ALL.len(), 11);
        for page in Page::ALL {
            assert!(!page.label().is_empty());
            // The lead is not decoration: it is the sentence that teaches a first-time
            // reader what the page is about.
            assert!(page.subtitle().len() > 10, "{} needs a subtitle", page.label());
            assert!(!page.group().is_empty());
        }
    }

    #[test]
    fn only_five_pages_need_a_profile() {
        let needing: Vec<&str> = Page::ALL
            .iter()
            .filter(|page| page.needs_profile())
            .map(|page| page.label())
            .collect();
        assert_eq!(
            needing,
            vec![
                "Agenda fiscal",
                "Faturas emitidas",
                "Segurança Social",
                "IVA",
                "IRS"
            ]
        );
    }

    #[test]
    fn the_alert_strip_has_exactly_two_homes() {
        let showing: Vec<&str> = Page::ALL
            .iter()
            .filter(|page| page.shows_alerts())
            .map(|page| page.label())
            .collect();
        assert_eq!(showing, vec!["Resumo", "Agenda fiscal"]);
    }

    #[test]
    fn the_window_opens_bigger_than_the_smallest_it_allows() {
        // The start size is a decision, not a leftover: a window that opened at its own
        // minimum had no room for the invoices table and the four figures above it, and
        // the first thing a person did with it was resize it. Compared through
        // parameters so the check is not a constant expression clippy can fold away.
        opens_above(WINDOW_START[0], WINDOW_MIN[0], "wider than the minimum");
        opens_above(WINDOW_START[1], WINDOW_MIN[1], "taller than the minimum");
        opens_above(WINDOW_START[0], 1360.0, "the reviewed width");
        opens_above(WINDOW_START[1], 860.0, "the reviewed height");
    }

    /// Whether the window opens above a floor, with the sizes passed in.
    fn opens_above(start: f32, floor: f32, why: &str) {
        assert!(
            start > floor,
            "{why}: the window opens at {start}, the floor is {floor}"
        );
    }

    #[test]
    fn the_rail_groups_cover_every_page() {
        let groups: std::collections::BTreeSet<&str> = Page::ALL.iter().map(|page| page.group()).collect();
        assert_eq!(groups.len(), 3);
        assert_eq!(
            groups.into_iter().collect::<Vec<&str>>(),
            vec!["Arquivo e apoio", "Faturação e obrigações", "Geral"]
        );
    }

    #[test]
    fn every_page_has_a_slug_and_the_rail_reaches_all_of_them() {
        // Eleven pages and a grouped rail; Ctrl/Cmd+1..9 walks the first nine (the
        // shell's keyboard map), and the last two are reached from the rail itself. The
        // slug is what the preferences file remembers, so it must be unique and stable.
        assert_eq!(Page::ALL.len(), 11);
        let mut slugs = std::collections::BTreeSet::new();
        for page in Page::ALL {
            assert!(slugs.insert(page.slug()), "duplicate slug {}", page.slug());
        }
        assert_eq!(slugs.len(), 11);
        assert_eq!(Page::ALL.last().map(|page| page.label()), Some("About"));
    }
}
