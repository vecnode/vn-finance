# The interface

The window's rules, in one place. `crates/ui/src/theme.rs` holds the values and
`crates/ui/src/widgets.rs` the shapes they are used in; this file says what those values
are for and why they are what they are, so a change to one of them is a decision somebody
can read rather than a number that drifted.

The colours, spacing and type began as a transcription of the reviewed mockup in
`assets/design/`, and the four places the window deliberately differs from it are listed
in `theme.rs`. Everything below is later than the mockup: the window was reviewed, and
these are the answers.

## Two palettes, one product

The window draws in the light palette or the dark one, and the choice is a preference:
it is made on **Definições**, stored in the vault (`settings.json`), and read back by the
next launch. **Dark is the default** — it is the window's own choice, not the desktop's,
so a new vault opens dark on a light machine and stays dark on a dark one until somebody
chooses otherwise. `theme::apply` sets the egui *theme preference* as well as the visuals,
so the desktop's own mode cannot repaint a window that was asked to be the other one.

Both palettes are measured by the same tests: 4.5:1 for every text pair and 3:1 for a
control boundary and the scroll bar (`theme::tests` fails the build if a pair is added
that does not). The dark palette used to live in the file unrendered, kept honest by
those tests; now that a person can select it, it is rendered on every page and on the
forms as well.

The **window title bar** is the one piece of chrome the application draws no pixels on, and
it takes the palette too: `theme::apply` sets the theme preference, and egui tells the
native window, so a dark window has a dark title bar on a light desktop. The message that
travels with the *first* frame arrives while the window is still coming up, though, and
Windows applies it to the title and not to the caption — a white title on a white bar until
the palette is chosen again by hand. So the window says it once more, on the first frame it
draws while it is up and focused (`theme::refresh_window_theme`), and that is what makes the
top bar readable from the moment the window opens. It is written here because it is the one
colour in the window that does not come from the palette being painted: it comes from the
palette being *reported*.

## Type

| Token | Size | What it is for |
| --- | --- | --- |
| `FIGURE` | 24 | The one number a page is about: the quarter's contribution. |
| `FIGURE_SMALL` | 18 | A figure a step down, inside a card. |
| `FIGURE_ROW` | 16 | One of several figures listed in a column (see *Figures are rows*). |
| `SECTION_TITLE` | 17 | A section heading on a page. |
| `PAGE_TITLE` | 16 | The application's name in the window header. |
| `BODY` | 13.5 | Prose, and the subject of a table row. |
| `BODY_SMALL` | 12.5 | Secondary prose, a table's caption line. |
| `CAPTION` | 12 | A note under something. |
| `MICRO` | 11 | Uppercase, tracked: headings of tables, and labels of figures. |
| `MONO` | 11.5 | Identifiers, hashes and stored file names — values compared character by character. |

Nothing is set below 11 points — the stylesheet this was ported from says so in its own
header and then used 9.5 in six places.

**Money is not set in the monospace face.** It was, on the argument that a column of
figures lines up digit for digit; the effect was a table in two alphabets, where the
number beside a client's name was smaller than the name and looked pasted in. A quantity
is aligned by its right edge, and a table is read along its row, so money and dates take
`BODY` like the rest of the row and a date gives up emphasis (the second ink) rather than
size. Monospace is kept for what a person compares character by character: a hash, a
source id, a stored file name.

Consistency rule: a figure is never larger than the thing it is a figure *of*. If a number
appears in a list with others it is `FIGURE_ROW`; if it is the page's answer it is
`FIGURE`; if it is one value of a table row it is `BODY`, the size of the row it sits in.

## Layout

- **The header** is the application mark and two lines: `vn-finance`, then
  `Page — subtitle`. Nothing else lives there: the folder, the exercise year, the pack's
  counts and today's date are on Diagnóstico, where somebody asking about them can read
  them properly. The mark is a `theme::MARK`-point square from `brand.rs`, drawn from the
  same bytes as the window icon; it is the application tile and not the bare crystal,
  because a tile reads at that size and needs no second piece of artwork for the theme
  (`assets/logo/BRAND.md`).
- **The rail** lists the pages in three groups, ends with **Perfil**, and does not scroll.
  It is 264 points wide. The privacy lines stay pinned at its foot. Eleven pages, ten
  digits: `Ctrl+1…9` and `Ctrl+0` walk the first ten and the last one (About) is reached
  from the rail — an omission that is written down in `app.rs` rather than discovered.
- **A page starts with its own heading** — except where the window's header already states
  it, as on IVA, where the page would otherwise say "IVA" twice in two centimetres.
- **A page is never wider than its column.** The window scrolls down and never sideways.
  Tables scale their columns, long headings truncate, and prose wraps; a horizontal
  scrollbar is not a way of hiding a layout that does not fit. `no_page_paints_past_the_
  right_edge` measures every page's words at the smallest window and at a maximised one,
  and `no_painted_box_reaches_past_the_right_edge` measures the boxes, the panel and the
  scroll bar: the words can be clipped to a page that has grown underneath them.
- **Prose never sits directly in a horizontal row.** egui sets a horizontal layout's text
  wrap mode to `Extend`, so a label there is one line however narrow its `max_width` is
  made — `set_max_width` does not make it wrap. In a row, prose goes into a vertical child
  of a fixed width: `widgets::capped` (a paragraph beside a mark or a tag) or
  `widgets::notes` (a list of sentences). One page's twenty-one open questions became
  twenty-one lines of four to six thousand points this way, and the scroll area followed
  them out of the window.
- **The scroll bar is solid, 8 points wide, four points inside the page's right margin**,
  and its handle clears 3:1 against the page and against a card
  (`the_scroll_bar_can_be_found`). It is the only sign that a page continues below the
  window, so it is chrome that has to be found rather than a faint grey that has to be
  looked for — the first version was 1.4:1 and read as absent.
- **The window opens at 1400 × 900** and its minimum is 920 × 740. The minimum's height is
  measured from the rail's own list (`the_rail_fits_in_the_smallest_window`), not guessed:
  add a page and that test fails before the twelfth button hides under the foot of the
  rail. The start size is the other half of the same decision — at 1180 × 780 the widest
  table dropped two columns and every page needed a scroll before its first row.
- Page margins are 20 points (`CONTENT_MARGIN`); the content is capped at 1440 points on a
  very wide screen.

## Tables

`widgets::table` is the only table in the window, and it has rules worth keeping:

- **Columns are fixed widths** taken from the page. A flexible column (`Column::new`) takes
  what is left, and the client or obligation column is usually the flexible one.
- **12 points of gutter** between columns. The widths are computed from the space left
  after the gutters, so a row's cells and its heading line up to the point.
- **Every cell starts at the top of its row** (`horizontal_top`). A row whose client name
  carries a second line does not push its money to the middle.
- **The whole set scales** when the window is narrow, in proportion, rather than
  overflowing.
- **Optional columns step out** (`Column::optional`) when keeping them would shrink every
  column past three quarters of its authored width. The invoices table drops IVA and
  Retenção on a small window; both are already in the figures above it.
- Headings are `MICRO`, uppercase and tracked. Money is right-aligned, in the body face
  and the row's own size; the figure a row adds up to is the same size in the strong
  weight. Legal citations are clipped to one line with the rest on hover — a decree that
  amended another decree three times is nine lines in a column with room for two.
- **Rows are drawn in the order the model presents them**, never in the order the ledger
  recorded them. An append-only ledger's order is the order things were typed in, which
  stops being an order the first time a document is registered late: the invoices table
  and the Cofre both therefore read newest first, and the pages do not sort. A page that
  reordered a list it shows whole would disagree with every other page over the same list.
  The one page that reorders is IVA: its card is a *subset* of the agenda, presented by
  proximity to today, because the question there is "which declaration is nearest" and
  not "what happens next in the year" — and the card's own heading says so.

## Figures are rows, not cards

A page that states several numbers states them as rows inside one bordered block: the name
in a `MICRO` label, the sentence saying what the number counts, where it came from in a
caption on the left, and the number alone at `FIGURE_ROW`, right-aligned, in a column of
its own so the numbers line up with each other.

They were five cards side by side, which read as five competing headlines, squeezed their
labels into each other on a narrow window, and put the shorter answers under longer
questions.

**Four figures or fewer take two rows, two to a row** (`widgets::kpi_grid`, on Faturas
emitidas): the same vocabulary — label, sentence, provenance, figure — inside one block
whose hairlines form a cross. The figure sits at the top right *beside* the words, not
under them: stacked, each tile was four lines tall and two rows of them were as tall as
the four rows the grid replaced. It keeps its natural width, so a seven-figure sum
narrows the label column instead of wrapping the money.

## Small vocabulary

- **chip** — a filter or a choice, clickable, 24 points high.
- **pill** — a status, read-only, in a table cell.
- **badge** — metadata, smaller and quieter than a pill (an id, a verification state).
- **severity** — the tag that opens an alert row: a painted mark (diamond for urgent,
  triangle for attention, dot for everything fine) and a word. The mark is a shape, not a
  character: the window's fonts have no dependable coverage for `▲`, and a missing glyph is
  drawn as a box.
- **defs** — a two-column definition list, 172 points of labels.
- **accented card** — a card tinted by tone, for the one thing worth saying first.

## Dialogs

A modal — the profile form, the PDF import, an obligation's detail — is a form, not a
menu: it carries 28 × 24 points of inner padding, so the text is never against the border,
and it is the only place the window uses a shadow. A long title in one wraps: a label in a
horizontal row does not, which is why `section` lays a title with no hint beside it as a
vertical label.

The **obligation detail** (opened from an agenda row's title, which is a link) is the one
place the citation layer is shown for a single obligation: every article, each cited
source with the state of its local copy, the documents to keep, what the pack flags, and
the penalty. It scrolls its body under a fixed header and footer, so the buttons stay
reachable on the smallest window, and it reads the model rather than a copy taken when it
opened.

## What the window does not do

No network code, no telemetry, no account, no server: the promise is in the rail's foot and
the About page, and it is kept by the dependency tree rather than by a setting. The
interface cannot write: a page returns an `Action` and the window performs it.
