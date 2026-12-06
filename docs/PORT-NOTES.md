# Port notes — vn-finance on vn-core v0.3.0

| | |
| --- | --- |
| Branch | `port/vn-core-0.3.0` (cut from `dev`) |
| Application version | **0.1.8** (was 0.1.7) |
| Shared foundation | `vn-core`, `vn-platform`, `vn-ui`, `vn-shell`, all pinned at `tag = "v0.3.0"` |
| Not taken | `vn-net` — absent from `Cargo.toml` **and** from `Cargo.lock` |
| Gate | `cargo xtask ci` (fmt, clippy `-D warnings`, tests, source audit, lockfile audit, notices) |
| Later | 0.1.9 moves the same tree to `v0.3.5`; the port record above is unchanged |

The promise this port is held to is the one the application has always made: **no socket
at all**. `cargo tree -p vnfin` contains no `ureq`, `rustls`, `reqwest`, `hyper`,
`native-tls`, `openssl`, `curl` or `vn-net`, and `xtask` now refuses `vn-net` by name in
`Cargo.lock` as well.

## What was deleted

| File | Lines | Replaced by |
| --- | ---: | --- |
| `crates/ui/src/theme.rs` | 651 | `vn_ui::theme` (`Theme`, `Palette`, `Brand`, `TypeScale`, `Spacing`, `Radii`) |
| `crates/ui/src/widgets.rs` | 1 174 | `vn_ui::widgets` (same vocabulary, plus icon buttons and a search field) |
| `crates/ui/src/icons.rs` | 192 | `vn_ui::icons` |
| `crates/store/src/atomic.rs` | 287 | `vn_platform::store::{write_atomic, JsonFile}` for the replace; the synced JSONL append stays in `vault.rs` because the suite has no append writer |
| `crates/store/src/lock.rs` | 91 | `vn_platform::instance::InstanceGuard` |
| `crates/store/src/clock.rs` | 99 | `vn_platform::store::now_unix_millis` + `vn_core::time::format_unix_millis` (one helper, `vnf_store::now_iso8601`) |
| `crates/store/src/location.rs` | 580 | `vn_platform::paths` for the writability probe; the vault's own pointer/remembered-folder contract moved to `crates/store/src/place.rs` (about 320 lines of policy, no directory chooser) |
| `crates/ui/src/app.rs` — the chrome half | 445 removed, 236 added | `vn_shell::chrome::{Chrome, View, ShellEvent}` |
| `crates/ui/src/brand.rs` — the drawing half | 47 removed, 32 added | `vn_ui::theme` and `vn_ui::brand`; only `TILE` (the window-icon bytes) and the `Brand` stay |
| `crates/core/src/dates.rs` — civil arithmetic | 46 removed, 12 added | `vn_core::time::{days_from_civil, civil_from_days, weekday}` |

About **3 600 lines** of duplicate foundation are gone; the pages themselves changed only
where the shared `Kpi` gained a field, and one test's expectation of the old joined
header string.

## What stayed, and why

- **The domain stays whole:** `money`, `nif`, `calendar`, `conditions`, `estimate`,
  `profile`, `receipt`, `rollover`, `rules`, `sources`, `types`, `flags`, `pdf`, and the
  `countries` table. None of it has a second consumer, and `money` remains this
  repository's own by the two-consumer rule.
- **The vault stays finance's:** `vault`, `model`, `pack`, `corpus`, `documents`, `risk`,
  `settings`. Its file shapes are the contract with the TypeScript reference.
- **The Lisbon DST rule stays** in `apps/vnfin/src/clock.rs`: one city's rule is not a
  suite primitive.
- **`settings.json` keeps its shape** (`{ "theme": "dark" }`) and the default is still
  dark. `Theme` is unchanged, so an existing settings file opens as it did.
- **The default vault folder is still `~/.vn-finance`** (`%USERPROFILE%\.vn-finance` on
  Windows). `vn_platform::paths` supplies the writability probe and the platform data
  folder as a fallback, but changing the default would be a migration rather than a
  port. Every existing vault, including the one written by the reference, opens.
- **The eleven pages are unchanged.** Their labels, subtitles, groups, icons and content
  are the same; `Page` now implements `vn_ui::screen::Screen` so the shell can draw them.

## What visibly changed

These are consequences of using the suite's chrome, not restyling done here:

1. **The accent moved from the hand-written blue to the suite's tested `CRIMSON` family**
   — the accountant's family in `docs/UI.md`. The kit's contrast tests cover it; this
   repository no longer has a palette of its own to test.
2. **The top bar is the suite's**: mark, `vn-finance`, the tagline
   *"A local tax assistant."*, and a light/dark chip. The page header below it carries
   the page's label, subtitle and tools.
3. **The profile button moved from the foot of the rail to the page header** (`Perfil`).
   The suite's rail has no application slot, so a page-level action belongs in the page
   header.
4. **The status line became the shell's notice**: the same sentence, one toast, one
   `dismiss` instead of a bottom bar with `fechar`.
5. **Ctrl/Cmd+1..9** selects the first nine pages (the shell's map). The old Ctrl+0 for
   the tenth page is gone; the last two pages are reached from the rail.
6. **Rail badges are one count**, so the old urgent red tint and the `—` for an empty
   count are gone; a zero count draws no badge.
7. **No Logs page was added.** The application has no background job or logger to watch;
   adding `vn_shell::logs::Logs` would have been a page with nothing to put in it. The
   logger itself is not installed, so `vn_platform::log` is not in the graph.

## How it was verified

- `cargo xtask ci` — see the gate's last lines in the port report.
- `cargo tree -p vnfin` filtered for `ureq|rustls|reqwest|hyper|native-tls|openssl|curl|
  isahc|surf|vn-net` is empty; `Cargo.lock` contains no `vn-net`.
- `cargo test -p vnf-store --test legacy_vault` — the four tests over
  `crates/store/tests/fixtures/vault-ts/`, **unchanged**, pass: the reference's profile,
  both ledger lines, the completion, the audit trail, the document index, the archived
  bytes and the model built from them.
- `cargo test -p vnf-ui --test render` — every page draws in both palettes, at the
  smallest and the reviewed window, with and without a profile, through the real
  `Chrome`.
- `cargo xtask rules scaffold|diff` still runs; the domain's own two functions were not
  touched.

## Bumping the pin

The four lines live in `[workspace.dependencies]` of the root `Cargo.toml`. Change the
`tag` in all four (never a branch or a path), run `cargo update -p vn-core -p vn-platform
-p vn-ui -p vn-shell`, regenerate `THIRD-PARTY-NOTICES.md` with `cargo xtask notices`, and
run `cargo xtask ci`.
