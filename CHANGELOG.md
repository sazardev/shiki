# Changelog

All notable changes to shiki are documented here. Format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); this project doesn't follow strict
semver yet (pre-1.0), but version bumps are still meaningful and tracked here.

## [Unreleased]

### Added

- **`shiki notebook upgrade <name>`** converts an encrypted notebook from the legacy per-note
  passphrase format to the notebook-key format using the same passphrase. It writes the new canary
  atomically before re-encrypting notes, leaves a mixed notebook readable if interrupted, and is
  safe to re-run (already-converted notes keep working under the same key).

### Changed

- **Encrypted notebooks no longer pay a full key derivation per note.** Every note used to be its
  own `age` passphrase blob, and each blob carries its own scrypt salt, so opening a folder of
  encrypted notes ran one scrypt (about 1.8 s in a release build) *per note* on the UI thread —
  a 12-note folder took 22 s, every time. `shiki notebook encrypt` now writes a *notebook key*: a
  random `age` post-quantum identity stored inside the canary (`.shiki-encryption`), wrapped by the
  passphrase, with notes encrypted to its public key. The passphrase is derived once per session;
  the same 12-note folder lists in about 14 ms after that. Existing notebooks keep working
  unchanged in the old format; `shiki notebook upgrade <name>` converts one. The canary is now part
  of the key in the new format, so keep it — it is committed with the notes. The TUI and desktop
  keep the unlocked crypto object per notebook instead of re-creating it from the passphrase on
  every call (#136).
- **`shiki notebook rekey <name>` on the notebook-key format only re-wraps the stored key in the
  canary** — no note is rewritten, so interrupting it cannot lose the key. Legacy notebooks keep the
  old re-encrypt-with-new-passphrase behaviour until upgraded.
- **Encrypted notebooks keep note names out of commit history and hold secrets in zeroizing memory
  (#137).** Auto-generated commit messages for encrypted notebooks use a generic `shiki: update`
  summary instead of listing changed files. Passphrases live in zeroizing `SecretString`s shared by
  the session's `NotebookCrypto` handles, the resolved notebook-key canary plaintext is zeroized on
  drop, and `SHIKI_PASSPHRASE`/`SHIKI_NEW_PASSPHRASE` are stripped from external editors, ssh and
  publish child processes.

### Fixed

- **Desktop: notes in subfolders are listed, and unlocked encrypted notebooks can be read and
  edited (#138).** `list_notes`/`search_notes`/links now walk the whole notebook recursively,
  `read_note`/`save_note`/`render_note`/`get_links` use the unlocked notebook crypto (and encrypt
  saves) instead of rejecting every encrypted notebook, and mutating/reading commands reject a
  locked encrypted notebook instead of risking plaintext writes. The sidebar lock icon now shows
  whether an encrypted notebook is unlocked for the session, the notes pane says when a notebook is
  locked, and the external editor is blocked for encrypted notebooks until it can edit through the
  crypto layer.

## [0.11.2] - 2026-12-15

### Fixed

- **External editor on Windows now opens `.cmd`-shim editors — `code` (VS Code) with `E` works
  again.** `std` only omits the `.exe` extension when spawning, so a bare `code` looked for
  `code.exe` and never found VS Code's `code.cmd` shim (`notepad` worked only because
  `notepad.exe` really exists). The editor command now resolves a bare program name through
  `$PATH`/`$PATHEXT` before spawning, handing `std` the resolved path (which spawns batch files
  itself, with the BatBadBut argument validation). The TUI also stopped swallowing the failure:
  an editor that cannot be run or exits with an error now reports it on the status line instead
  of `E` silently doing nothing (#132).

### Changed

- **Dependency updates:** `rmcp`/`rmcp-macros` aligned at 3.15.0, `comrak` 1.4.0 (carrying its
  1.3.0 security fixes), `serde_json` 1.0.157, and `p521` 0.14.1 (patches RUSTSEC-2026-0662).

## [0.11.1] - 2026-12-06

### Added

- **The desktop app can open encrypted notebooks.** Selecting one prompts for its passphrase,
  verified against the notebook's canary file and held only in the Rust process's memory for the
  session (never sent back to the webview, never logged). Every note command resolves through that
  cache, and cross-notebook views (search, tasks, queries) skip notebooks that are still locked
  instead of failing.
- **Optional "remember in the system keyring"** on unlock, via libsecret's `secret-tool` (no new
  Rust dependency), with a "Use system keyring" shortcut and a way to forget a saved passphrase.
  Real WebAuthn passkeys aren't available to a WebKitGTK webview, so the OS keyring is the closest
  honest integration.
- **Idle auto-lock for the desktop app.** After five minutes without input the cached passphrases
  are dropped and a full-window lock screen asks for them again (or unlocks from the keyring); a
  per-notebook lock button does the same on demand.
- **Desktop command palette.** `?` or `Ctrl/Cmd+K` now runs any action, jumps to a note or switches
  notebook from one filterable list, and `j`/`k` keep the selected row in view.
- **Desktop session state and caching.** The last notebook and note, sort order and "show dates"
  are restored on the next launch; notes lists and rendered notes are cached with
  stale-while-revalidate, and long lists paginate in as you scroll instead of mounting every row.
- **The dataview query panel** now shows each row's title, location and frontmatter fields, a row
  count, and context-aware syntax completion (Tab).
- **System → auto row in the desktop theme picker**, so `theme.name = "auto"` can be selected again
  after picking a concrete theme.

### Changed

- **Desktop startup is non-blocking.** IO-heavy Tauri commands run off the window thread (the
  window no longer freezes while a notebook loads, a pull runs or a passphrase is derived), the
  shell paints as soon as the notebook list arrives, notes stream in right after (preloaded in
  parallel), and the update check and editor preload wait for idle time.
- **Desktop theming is precise now.** `[theme.overrides]`, per-notebook `theme_name`/
  `theme_overrides` and `theme.name = "auto"` are honored by the window (previously ignored), the
  picker opens on the effective theme, and the last palette is painted before the UI mounts so
  startup doesn't flash the fallback theme.
- The docs site was redesigned, with dedicated themes, templates and contributors pages and a
  custom-domain route declared in `wrangler.jsonc`.
- Routine Cargo and Tauri JS dependency updates.

### Fixed

- **Image paste now works with the default config and on Windows Terminal.** `paste_images` no
  longer depends on `os_clipboard` being enabled, so `Ctrl+V` with a screenshot works out of the
  box wherever the terminal forwards that key. Windows Terminal always consumes `Ctrl+V` as its
  own paste action (the key event never reaches the app), so new **`Alt+V`** and **`F9`** shortcuts
  paste the clipboard image there — they are image-only and ignore clipboard text; `F9` covers
  builds that swallow `Alt+V` as well. An empty bracketed paste still probes for an image on Unix
  terminals that send one. Text still wins over an image on the `Ctrl+V` path, and the real
  note-only gating is unchanged (#122).
- **Git SSH authentication** now passes key files and honors `ssh -G` config (#127).
- **Desktop interaction bugs:** opening the Metadata panel no longer hangs the window, Escape
  closes the text prompts, the keypress that opens a panel isn't handled twice by it, global
  shortcuts no longer act behind Settings, and fast note/notebook switching can't show a stale
  note. The editor also opens with the cursor on the first body line instead of before the
  frontmatter (typing used to corrupt it).

### Security

- Updated `age` and `self_update` for RUSTSEC-2026-0620, and `cookie`/`url` for
  RUSTSEC-2026-0594/0592.
- The desktop window now ships a strict CSP (no inline scripts) and the asset protocol is limited
  to shiki's data directory plus registered notebook paths instead of a blanket `**`.

## [0.11.0] - 2026-11-19

### Added

- **`shiki-mcp` now ships with `shiki` everywhere.** The release tarballs/zip, both AUR packages,
  the Homebrew formula and both Scoop manifests install both binaries, so `shiki agent connect`
  works out of the box instead of pointing at a server the user still has to `cargo install`
  separately. `shiki-mcp --version`/`--help` work before any config is loaded, and a new CI
  `package-smoke` job builds both release binaries on every push.
- **`dry_run: true` previews on the multi-file/destructive MCP tools.** `rename_note` reports the
  new path plus every note whose `[[wikilinks]]` would be rewritten; `move_note`/`move_folder`
  report the resolved destinations and collisions; `delete_folder`/`delete_notebook` report the
  notes that would be destroyed. Dry runs never write and don't require `confirm`.
- **MCP resources and prompts.** `shiki://index`, `shiki://notebook/<name>` and
  `shiki://note/<notebook>/<path>` expose read-only notes to clients that support resources;
  `weekly_review` and `inbox_triage` prompts preload open tasks/daily notes or captures.
- **Four more `shiki agent connect` clients:** Gemini CLI (`~/.gemini/settings.json`,
  `GEMINI.md` guidance), Zed (`context_servers` in `settings.json`), Codex
  (`~/.codex/config.toml`, format-preserving TOML merge) and VS Code's current Copilot harness
  (`mcp-config.json`/`.mcp.json` with `"type": "stdio"`).
- **19 `shiki-mcp` tests**, including an in-process `tokio::io::duplex` MCP round trip covering
  `tools/list`, resources, prompts and a real tool call.
- **Version-skew detection:** `shiki doctor` and `shiki agent status` compare the `shiki-mcp` on
  `$PATH` against the running `shiki` and warn when a partial upgrade left them out of sync.

### Changed

- `shiki agent connect --all` now includes Gemini CLI, Zed, Codex and VS Code; guidance is written
  to `GEMINI.md` for Gemini and `AGENTS.md` for everyone else.
- `shiki agent connect codex` is user-scope only (Codex only reads a project `.codex/config.toml`
  for trusted projects). `vscode` targets the current Copilot config rather than the deprecated
  editor-managed `.vscode/mcp.json` format.

## [0.10.6] - 2026-11-15

### Security

- **Dependency and `cargo audit` fixes.** Updated `rmcp` to 3.10.0 (addresses RUSTSEC-2026-0462),
  refreshed compatible dependency patches in `Cargo.lock` (including `rustix`, `lru`, `notify-rust`,
  `zip`, and others), and allowlisted transitive `glib` 0.18.5 (RUSTSEC-2024-0429) in
  `.cargo/audit.toml` because the GTK3/tauri desktop stack cannot move to glib >= 0.20 as a patch
  release and shiki does not use `glib::VariantStrIter` directly.

## [0.10.5] - 2026-11-15

### Fixed

- **A malformed terminal color reply can no longer crash the TUI.** The OSC 10/11 parser's
  `#RRGGBB` branch sliced the reply by byte index; a non-ASCII six-byte payload could split a
  multi-byte character and panic. Non-ASCII hex payloads are now rejected up front (and the query
  buffer/drain are capped so a flooding tty can't grow them without bound).
- **Live reload now also reacts to backend rescan events.** An inotify overflow or FSEvents
  history gap arrives as a path-less rescan event; it now schedules the same debounced reload as
  a real write instead of waiting for the next file change.

## [0.10.4] - 2026-11-07

### Added

- **Live system light/dark theme (`[theme] name = "auto"`).** shiki now follows the terminal's
  own color scheme in real time instead of needing a restart: `auto_dark` (default
  `gruvbox-dark`) is used while the terminal background is dark and `auto_light` (default
  `gruvbox-light`) while it is light. The TUI re-reads the background over OSC 11 roughly every
  1.5 s, only after ~400 ms with no input and only on the main thread between crossterm polls —
  a background reader would race crossterm for the reply and corrupt keystrokes, and querying
  while typing could swallow one. Terminals that don't answer (tmux without passthrough, non-VT
  consoles, Windows) back off to one probe every 30 s and stay on the dark half. `auto` is
  selectable from the theme picker (System group) and `shiki theme set auto`; per-notebook
  `theme_name` overrides still win, and a concrete theme name ignores the detected scheme
  entirely. The status line confirms each live switch
  (`theme: gruvbox-light (auto · light)`), and `shiki doctor` validates both configured halves.
- **Code fences in the `default` (terminal-inherit) theme now use the terminal's own palette.**
  Its ANSI names/`"reset"` slots used to be approximated with fixed RGB values before reaching
  syntect, so code highlighting never matched the rest of the inherited UI. Non-RGB slots are
  now carried through the highlighter as a sentinel and decoded back to native
  `ratatui::Color`s — keywords use the terminal's blue, strings its green, comments its
  dark-gray, etc., and plain code text defers to `Reset`. Hex-based themes are unchanged.
- **`scripts/theme-demo.sh`**, a one-command live-theme demo: it builds the release binary, seeds
  a throwaway multi-notebook dataset in an isolated XDG environment with `theme.name = "auto"`
  enabled, and launches it (`--launch`), so switching the terminal's light/dark theme can be seen
  without touching real notebooks or config.

### Fixed

- **PREVIEW no longer flickers while a note is open.** The `notify`-based live-reload watcher
  (`shiki-tui/src/fs_watch.rs`) watched `OPEN` events as well as real writes, and shiki itself
  opens every note when listing a directory. That made a feedback loop: list notes → `Open`
  events → reload after the 300 ms debounce → list again → more `Open` events, with PREVIEW's
  cache dropped on every reload and visibly clearing/redrawing about every 0.4 s. Read-side
  access events (`Open`, `Close(Read)`, …) are now ignored; `Modify`, `Create`, `Remove` and
  `Close(Write)` still trigger a reload, so external edits keep showing up live.

## [0.10.3] - 2026-10-30

### Fixed

- **macOS: startup no longer opens the Rename dialog with the terminal's OSC 10/11 reply in the
  input.** Darwin's `poll(2)` reports `POLLNVAL` for `/dev/tty` (and other tty/pty fds), so the
  startup color query returned before reading either answer; crossterm then parsed the late bytes
  as `Alt+]` plus stray characters — with NOTES focused, the `r` in `rgb:` triggered Rename. The
  readiness wait now uses `select(2)` on macOS (`shiki-tui/src/term_colors.rs`), the same
  workaround crossterm's `filedescriptor` dependency uses, and the `"auto"` selection band resolves
  correctly there instead of always falling back to `darkgray`. (#114)

## [0.10.2] - 2026-10-29

### Security

- **Dependency updates for new RUSTSEC advisories** (CI's `cargo audit` job had started failing).
  Bumped the patched, semver-compatible crates — `pulldown-cmark` 0.13.5 (exponential event growth
  with wikilinks enabled), `quinn-proto` 0.11.19, `rustls` 0.23.46, `rustls-webpki` 0.103.16,
  `webpki-roots`/`webpki-root-certs` 1.0.11, `libz-sys` 1.1.31, `tokio` 1.54.1 — and moved the
  direct `zip` dependency (Notion import) from 8 to 9. Advisories only upstream can fix (transitive
  `zip` <9 via `self_update`, `crypto-bigint` via `age`) are allowlisted in `.cargo/audit.toml` with
  the condition for removing each entry.

## [0.10.1] - 2026-10-29

### Added

- **Live reload when notes change on disk.** shiki now watches the selected notebook's directory
  (`notify`, `shiki-tui/src/fs_watch.rs`) and re-lists NOTES when a file is created, edited, or
  deleted by something else — another editor, a `git pull` from a shell, a sync tool — instead of
  needing a manual reload. Events are debounced (300 ms) so a burst costs one reload, anything under
  `.git` is ignored, and the reload only runs in Normal mode: a change that lands mid-edit,
  mid-prompt, or mid-Visual-selection is held and applied once you're back, so it can't shuffle
  indices out from under what you're doing. The selection is preserved across the reload. (#105)

### Fixed

- **AltGr key combinations (`[`, `#`, `@`, `{`, …) now type on layouts that need them.** Windows
  terminals report AltGr as Ctrl+Alt, so those characters arrived with both modifiers set and every
  handler — plus the inline editor, which only inserts unmodified characters — treated them as
  shortcuts and dropped them. `keybindings::normalize_altgr` strips Ctrl+Alt from printable
  non-letter characters at the one point key events enter the app; ASCII letters are left alone so
  real Ctrl+Alt+letter bindings (e.g. Ctrl+Alt+I) still work. (#108)
- **The cursor in text prompts (rename, new note, …) is placed correctly after wide Unicode
  characters.** It was offset by the character count; CJK and emoji occupy two terminal cells, so
  the cursor sat to the left of where the text actually ended. It now uses display width (masked
  passphrase boxes still count one `*` per character). (#103)

### Added

- **Document-format compatibility patch**: notebooks now tolerate `.qmd` (Quarto), `.rmd` (R
  Markdown, Quarto's direct predecessor), and `.markdown` (the verbose spelling some static-site
  generators default to) files alongside `.md`/`.mdx`/`.txt` when listing/reading notes
  (`Notebook::list_dir`'s `NOTE_EXTENSIONS`), the same way `.mdx`/`.txt` support for Obsidian
  vaults landed in 0.9.0 — a notebook pointed at an existing Quarto/R-Markdown/Jekyll project now
  shows those files instead of silently hiding them. All of these are just Markdown with optional
  YAML frontmatter under a different name, so no new per-format parsing was needed. The extension
  match is now case-insensitive, since R Markdown's real-world convention is capital-R `.Rmd`, not
  `.rmd` — without that, adding `.rmd` to the list wouldn't have actually recognized the files it
  was for. New notes are still always created as `.md`; renaming a non-`.md` note preserves its
  original extension, original case included, instead of converting it to `.md`. (#96)

- **`general.note_extra_extensions`** — a new Settings modal (GENERAL tab) option letting a
  notebook treat arbitrary extra file extensions (source code, plain text, anything else shaped
  like content with optional YAML frontmatter) as notes too, on top of the built-in
  `md`/`mdx`/`txt`/`qmd`/`rmd`/`markdown` list — e.g. `py, org` to also pick up Python scripts or
  Org-mode files. Empty by default (this is for genuinely user-chosen formats, not something shiki
  opts a notebook into on its own), matched case-insensitively, edited as a comma-separated list
  the same way every other GENERAL text field already is. `Notebook::with_extra_extensions`/
  `NotebookStore::extra_extensions` propagate it to every `Notebook` a store hands out, and editing
  it in the Settings modal takes effect immediately — no restart needed. (#96)

## [0.10.0] - 2026-09-22

### Added

- **`shiki agent status`/`connect <client|--all>`/`disconnect`** — one-command auto-connect for
  agentic coding tools. Registers `shiki-mcp` (see below) straight into **Claude Code**, **Claude
  Desktop**, **OpenCode**, **Cursor**, **Windsurf**, and **Continue**'s own MCP config, plus
  `connect generic` for anything else (prints the plain snippet, writes nothing). Every config
  merge only ever touches the one JSON key it owns (`mcpServers.shiki`, or `mcp.shiki` for
  OpenCode) — every other key round-trips untouched — and refuses to touch a file at all if it
  doesn't parse as clean JSON, printing the exact snippet to paste by hand instead; Continue gets
  its own dedicated `.continue/mcpServers/shiki.yaml` file rather than a merge, since that's a
  YAML config that could carry comments/anchors this has no business parsing. Usage guidance
  travels with the connection — a real Claude Code Skill, or an idempotent marked section appended
  to `AGENTS.md` for everyone else — covering pagination, calling `sync_notebook` after a batch of
  changes, and the encrypted-notebook passphrase env vars, so a newly-connected agent discovers how
  to use the tools well, not just that they exist. Each client defaults to its user/global config
  scope (shiki notebooks aren't bound to any one project) except Continue, which is project-only by
  its own convention; `--project` opts into project scope where a client supports it. `shiki-mcp`
  itself is now published to crates.io alongside the other four crates, so `cargo install
  shiki-mcp` actually works.

- **`shiki-mcp` — a real MCP (Model Context Protocol) server**, a new workspace member (sibling to
  `shiki-native-host`/`shiki-desktop`, depends on `shiki-core`/`shiki-config` only, not
  `shiki-cli`). Exposes **28 typed tools** over stdio, so an MCP client (Claude Desktop, Claude
  Code, etc.) calls shiki directly with structured, schema-validated JSON arguments instead of
  shelling out to the CLI and quoting/parsing text — full parity with the CLI's own command set:
  note/folder CRUD (`list_notes`, `show_note`, `search_notes`, `query_notes`, `new_note`,
  `edit_note`, `delete_note`, `rename_note`, `move_note`, `tag_note`, `set_field`,
  `create_folder`/`delete_folder`/`move_folder`), `list_tasks`, `index`, `daily_note`, git
  (`sync_notebook`, `diff_notebook`, `log_notebook`), notebook management (`list_notebooks`,
  `create_notebook`, `rename_notebook`, `delete_notebook`, `encrypt_notebook`, `decrypt_notebook`,
  `rekey_notebook`), and `doctor`. Calls straight into `shiki-core`, never the `shiki` binary. Same
  pagination (`limit`/`offset`/`no_limit`, default 50) and `{total, offset, limit, returned,
  has_more, items}` response shape as the CLI's own paginated commands; destructive tools require
  an explicit `confirm: true` argument. **Writes are never auto-committed to git** (same as the
  CLI) — `sync_notebook` is what actually commits/pushes, and the server's own tool descriptions
  tell the calling AI to call it after a batch of changes. Encrypted notebooks resolve their
  passphrase from `SHIKI_PASSPHRASE`/`SHIKI_NEW_PASSPHRASE` in the server's environment (no TTY
  ever available to a headless MCP server); the server holds its config behind an `RwLock` so
  `encrypt_notebook`/`decrypt_notebook`/`rekey_notebook` (which persist to `config.toml`) are
  immediately visible to every other tool call in the same running server, not just after a
  restart. `find_note`/`get_notebook`/the pagination helpers were promoted from `shiki-cli` down
  into `shiki-core` (`shiki_core::notebook`/`shiki_core::pagination`) so both the CLI and the MCP
  server share one implementation instead of parallel copies.

- **Full non-interactive note/folder CRUD at the CLI** — `shiki edit --body/--stdin/--append/
  --append-stdin`, `shiki delete`, `shiki rename` (rewrites inbound `[[wikilinks]]` by default),
  `shiki move`/`shiki folder move` (with `--copy`), `shiki tag --add/--remove`, `shiki field
  --set/--unset` (custom frontmatter, the same map `shiki query` reads), and `shiki folder
  create/delete`. Closes the gap where the CLI could create and read notes non-interactively but
  every update/delete/rename/move/tag operation required either `$EDITOR` or the TUI — the explicit
  goal being that a script or an AI agent can now drive shiki end to end. Encrypted notebooks no
  longer block forever on an interactive passphrase prompt in a non-TTY context: `SHIKI_PASSPHRASE`
  (and `SHIKI_NEW_PASSPHRASE` for `notebook encrypt`/`rekey`) are read first, falling back to an
  interactive prompt only when stdin is genuinely a TTY, else a clear error. Also fixes a
  pre-existing bug where `list`/`show`/`search`/`edit`/`log`/`diff` silently mishandled encrypted
  notebooks (no crypto ever attached, so ciphertext got parsed as a plain-body note instead of
  being decrypted or erroring). Every `--json` output across the CLI (existing commands included)
  is now compact, single-line JSON instead of pretty-printed — no functional change, just fewer
  tokens for a script or agent parsing it (~30% smaller on multi-item output like `shiki list
  --json`). See `IDEA.md`'s CLI commands section or `shiki <command> --help` for the full reference.

- **Result-list CLI commands are paginated by default** — `shiki list`/`search`/`query`/`tasks`/
  `log` now cap at 50 items unless `--limit <N>`/`--offset <N>`/`--no-limit` say otherwise, so a
  large notebook or a wide cross-notebook query can't dump everything into a script's or an AI
  agent's context by accident. Their `--json` output now wraps the array as `{"total", "offset",
  "limit", "returned", "has_more", "items"}` instead of a bare array, so a caller always knows
  whether to page further; plain-text output prints a `— showing 1–50 of 532 — continue with
  --offset 50 …` footer under a truncated page. `shiki log` also gained `--json` (it had none
  before). New: `shiki index [-n <notebook>]` — a structural overview (note count, busiest folders,
  busiest tags; never bodies or titles) meant as the first call for an agent orienting itself in an
  unfamiliar shiki setup, itself bounded (top 25 folders/tags) so it can never become the thing
  that needs paginating.

- **Task due-date reminders** — a background thread (`general.enable_reminders`, on by default)
  periodically scans every notebook for `@due(...)` checkbox tasks that are due today or overdue
  and fires a real OS desktop notification for each, once per calendar day. Works in an
  already-running TUI and headless via `shiki daemon` alike, so it doesn't depend on the TUI being
  open. `reminder_check_interval_secs` (default 300s) controls the scan frequency and applies live
  to an already-running checker with no restart; `shiki doctor` reports whether OS notification
  delivery is likely to work on the current machine.

- **`@` in the inline editor opens a due-date/recurrence suggestion menu** (`general.
  due_date_autocomplete`, on by default) — 14 curated entries (`@due(today)`, `@due(tomorrow)`,
  every weekday, `@due(+1w)`, and `@every(day/week/month/year)`), anchored under the cursor the
  same way `[[wikilink]]` autocomplete and the `/`-menu already are. The same 14 entries are also
  regular `/`-menu commands, searchable and overridable via `[snippets.<trigger>]` like any other
  snippet — so `/due` finds them too, not just `@`.

## [0.9.7] - 2026-09-21

### Added

- **Full per-notebook theme customization** — every notebook can now have its own base theme,
  all 19 individual color-slot overrides, and its own icons toggle, not just the base theme name
  (`[theme.notebooks]`, the only per-notebook thing that existed before). Set via the theme picker
  (`leader` then `c`, while that notebook is selected), `shiki theme set <theme> --notebook <name>`,
  or `shiki theme create --from <theme> --notebook <name>` (scaffolds all 19 color keys at once,
  same as the existing global scaffold command); Settings → NOTEBOOKS → (notebook) gains an `icons`
  3-state cycle (unset/on/off) and a `theme_overrides` row showing how many of the 19 slots are set.
  A new "apply to all" action (`A`, from that same Settings drill-down) clones one notebook's
  fully-resolved theme — base name, colors, and icons, whether inherited or already customized —
  onto every other notebook in one shot, for broadcasting a look everywhere instead of repeating the
  setup per notebook. Lives in the same `[notebooks.<name>]` table git/path/hidden/encrypt overrides
  already use (new `theme_name`/`theme_icons`/color-slot fields), not a new table — the legacy
  `[theme.notebooks]` name-only map is still read for configs written before this, just never
  written to anymore.

- **New notebook (`a`) opens a "where from?" menu first, before asking for anything else** — Local /
  GitHub / GitLab / Generic Git URL / SSH, instead of always asking for a plain name up front.
  GitHub and GitLab only ask for `owner/repo`: shiki builds the full URL, derives the notebook's
  name from the repo, sets the remote, and pulls immediately — no separate name question at all.
  SSH takes `host:path` or `user@host:path` (defaults the user to `git`) and warns (non-blocking) if
  no SSH key/agent is detected. Generic Git URL is the same free-text URL-or-local-path prompt this
  flow always had, just reached via an explicit menu choice now; Local asks for a name exactly like
  before. Picking GitHub also runs a silent, backgrounded `gh auth status`/`gh repo view`
  reachability check and surfaces a warning if something looks wrong — advisory only, never blocks
  the actual clone attempt. A failed attempt on any of these reopens the same prompt prefilled with
  what was typed, instead of losing it — and now shows the actual error right below the input box,
  in the theme's error color, instead of only in the (easily-missed, truncatable) footer status
  line; the notebook itself is never at risk either way, since it isn't created until the prompt
  actually succeeds. **The actual clone/pull no longer freezes the whole app with no feedback while
  it runs** — it's backgrounded through the same spinner mechanism manual pull (`p`) already uses,
  so a bad or slow remote shows "cloning '⟨name⟩'…" immediately, an animated spinner in the footer
  for as long as it's actually trying, and a clear final message either way, instead of looking
  indistinguishable from a hang or a crash. The spinner (shared by manual `s`/`u`/`p`/`P` too) now
  also shows elapsed seconds (`⠙ syncing 'x' (34s)…`), so a genuinely large clone/pull reads as
  "still working, 34 seconds in" instead of leaving that ambiguous.

- **`Ctrl+C` cancels an in-flight sync/pull/clone**, and notebooks can now optionally keep
  themselves fresh on their own. `Ctrl+C` while the footer spinner is showing detaches from
  whatever's running (manual `s`/`u`/`p`/`P`, an auto-pull, or a new-notebook clone) and frees the
  "one op at a time" slot immediately — the underlying network call can't be safely force-killed
  mid-flight, so the abandoned attempt may still finish quietly in the background, its result
  simply discarded. Separately, `[general] auto_pull_on_switch` (off by default) pulls a notebook
  automatically the first time it's selected each session, provided it has a remote configured —
  silent when there's nothing to do (no remote, already pulled this session, something else already
  syncing), visible through the same spinner as manual `p` only when a real pull actually starts.

### Changed

- **`shiki-core`/`shiki-config` are now genuinely portable to a non-native target, not just
  decoupled from `shiki-tui`.** `git2`, `self_update`, `libc`, and `directories` are real optional
  Cargo features on `shiki-core` (`git2-backend`/`self-update`/`unix-process-check`/
  `home-dir-expand`, all default-on — every existing consumer is unaffected). Filesystem access and
  git-repo detection/init are injectable via new `fs::FileStore`/`vcs::VcsPort` traits
  (`NotebookStore::new_with_backends`), with `LocalFs`/`NativeVcs` as the unchanged default; the
  same seam was added to `shiki-config` (`ConfigFileStore`) independently, without adding a
  cross-crate dependency between the two. `cargo check -p shiki-core --no-default-features` and
  `-p shiki-config`, both `--target wasm32-unknown-unknown`, now compile clean and are enforced by a
  dedicated CI job — fixed two real incompatibilities found getting there (`age`'s transitive
  `getrandom` needing its `js` feature; `comrak`'s default `syntect-onig` pulling in Oniguruma, a C
  library that can't cross-compile to wasm) and one real gap (`browser::open_url` had no fallback
  branch for a platform that isn't Linux/macOS/Windows). Removed `shiki-tui`'s long-unused `comrak`
  dependency in the process (never actually called from its source).

## [0.9.6] - 2026-09-20

### Added

- **The `default` (terminal-inherit) theme's selected-row highlight now adapts to the terminal's own
  color scheme** instead of a fixed ANSI `darkgray` that could be invisible against one palette and
  drown out the row's accent text on another (on Ghostty's *Aether* it resolved to `#ad2222` on
  `#4b515b`, ~1.15:1). `selection` accepts a new `"auto"` value — a 20%-alpha blend of the theme's
  `fg` over its `bg`, precomputed because SGR has no alpha — which `default` now uses; since both
  its `fg`/`bg` slots are `"reset"`, the app queries the terminal's real fg/bg over OSC 10/11 once
  at startup (`/dev/tty`, 120 ms budget, late replies drained so they can't leak in as keystrokes)
  and falls back to the previous fixed gray when the terminal doesn't answer (tmux without
  passthrough, non-VT consoles, Windows). Selected-row text on that theme now uses `fg` instead of
  `accent`, which is readable on a band derived from `fg` by construction. Every hex palette keeps
  its own hand-picked `selection` untouched, and an explicit `theme.overrides.selection` still
  wins.

### Changed

- **The capture pipeline now lives once in `shiki-core::capture`** — the CLI, the in-TUI daemon and
  the browser-extension native host each carried near-identical private copies of
  `with_source`/`build_capture_request`/`capture_into_new_note`/`capture_into_templated`/
  `capture_into_daily` (88–97% identical bodies). `LastCapture` moved to `shiki-core` alongside it
  (`Config::default_last_capture_path` stays in `shiki-config`), and tilde expansion
  (`process::expand_home`), YAML scalar rendering (`query::yaml_value_to_string`) and pid/port-file
  parsing each have a single implementation now.
- **Preview images render off the UI thread**: `chafa` runs on background threads with a
  width-keyed cache, showing the icon+alt fallback until the art arrives instead of blocking the
  next frame.
- **The footer's revision count walks git history on a background thread** (same `std::thread` +
  `mpsc` shape as sync/self-update), instead of a full revwalk per selected note on the UI thread.

### Fixed

- **`shiki capture` from the browser extension now actually finds the running TUI daemon**: the
  native host parsed the port file (`"{port} {pid}"`) as a bare number, so the parse always failed
  and every capture silently fell back to a direct write. Parsing is shared and tested against the
  real two-token format now.
- **Editing `config.toml` can no longer truncate it**: a failed read used to open an empty editor
  buffer, and saving then overwrote the real file — an unreadable config now aborts the edit with a
  status message instead.
- **A failed notebook listing no longer looks like "no notebooks configured"**: `store.list()` and
  per-folder listing errors are surfaced as status messages, and a failed per-note git status folds
  into the existing `status_error` the footer/git panel render.
- **Commits/merges no longer panic on an invalid system clock** — the `Signature::now` fallback
  propagates as a normal error.
- **The native host's `list_tags`/`search`/`recent` return `{"ok": false, "error": …}` instead of a
  successful empty list** when the notebook walk fails (e.g. a locked encrypted notebook).
- **Whisper model downloads are verified fail-closed**: the model's sha256/size are read from
  Hugging Face's git-lfs pointer and checked before install; `--model` values are restricted to a
  bare `ggml-*.bin` filename (no path traversal).
- **Release page for v0.9.3 added** (it had been skipped by the release-automation fallback), plus
  the regenerated `sitemap.xml`/`feed.xml`.

### Security

- **Updated `rustls` 0.23.43 → 0.23.45** (transitive via `reqwest`/`self_update`) to clear
  RUSTSEC-2026-0285 — TLS 1.3 handshake messages incorrectly accepted across encryption-level
  boundaries (medium). Its `aws-lc-rs`/`rustls-webpki` transitive deps moved with it.
- Verified whisper model downloads (sha256) instead of renaming an unchecked 148 MB download into
  place.

### CI

- `--locked` on `check`/`test`/`clippy` (the lockfile is committed on purpose), explicit
  `contents: read` permissions on the desktop/nix workflows, and desktop builds fall back to an
  unsigned build when the Tauri signing secrets aren't available (which made every Dependabot PR
  red).

## [0.9.5] - 2026-08-27

### Added

- **shiki Desktop reaches full keyboard-driven feature parity with the TUI**: which-key, global
  search, outline, tags, tree view, query, git dashboard, tasks, links, history, logs, settings,
  theme picker, and the notebook drawer are all now reachable by keyboard in the desktop app, plus
  every previously-missing action — scratchpad, visual-mode batch operations, external editor,
  working-diff view, export/publish, and notebook rename/delete/pull. A mock backend lets the
  whole desktop UI be driven in a plain browser tab without the native Tauri shell.
- **shiki Desktop: new-notebook flow improvements** — pasting a git URL now auto-detects and
  clones (mirrors the TUI's URL-paste behavior, reusing already-configured git credentials), and a
  new "Import an existing folder…" action opens the real native OS folder picker and adopts it as
  a notebook, confirming before initializing git if it isn't already a repo.

### Fixed

- **shiki Desktop: theme selection didn't persist across a webview reload that didn't restart the
  whole process** — the in-memory config was loaded once at startup and never mutated, so
  `set_theme`/`save_full_config`/`toggle_favorite_editor` wrote `config.toml` correctly but a
  reload kept showing the stale in-memory theme. Config/store are now mutex-wrapped so a change
  touches memory and disk together.
- **Capture daemon: the port file is now PID-aware and detects stale entries** — a crashed TUI
  process used to leave a `capture.port` pointing at a port nobody was listening on, requiring the
  client to time out before falling back; the file now also records the writer's PID, and both
  `shiki capture` and `shiki doctor` check the PID's liveness first, cleaning up and falling back
  immediately when it's stale instead of hanging.

## [0.9.4] - 2026-08-26

### Added

- **shiki Desktop is now actually usable** — the Tauri + Svelte 5 GUI
  (`shiki-desktop`) gained its first real working surface on top of the
  F0 scaffold, reusing the same `shiki-core` primitives as the TUI:
  - **Notes pane**: notes listed per notebook (sorted by date, mtime
    shown), filtered live by title or tag; create notes with any of the 12
    built-in templates (`default`/`daily`/`meeting`/`bug`/`spec`/`review`/
    `postmortem`/`standup`/`retro`/`1on1`/`weekly`/`brainstorm`), open
    today's daily note, rename (with the same inbound-`[[wikilink]]`-safe
    rename as the TUI) and delete.
  - **PREVIEW pane**: markdown rendered server-side with comrak (same
    extension set as the TUI — tables, task lists, strikethrough,
    autolinks, `[[wikilinks]]`, raw `<details>`), images resolved through
    Tauri's asset protocol, and code fences highlighted with highlight.js
    colored from the active theme's palette.
  - **Editor**: CodeMirror 6 in markdown mode with the active theme's
    colors; `Ctrl+S` saves, `Esc` cancels.
  - **Git**: pending-changes indicator (● + count, same color scheme as
    the TUI's note-title marker) and a one-click commit button.
  - **Onboarding**: when no notebooks exist the app shows a welcome screen
    with a notebook-creation form and import pointers instead of an empty
    sidebar.
  - **Branded installer**: the Windows MSI/NSIS now ship with generated
    WiX banner/dialog images and an NSIS sidebar + installer icon built
    from the shiki logo — the install experience matches the app itself.

### Fixed

- The desktop crate's image-path unit test was platform-dependent (Linux
  vs Windows path separators) and failed on the Windows CI matrix; it now
  asserts against the same single-join behavior the renderer uses.

## [0.9.3] - 2026-08-26

### Added

- **Git onboarding**: creating a plain notebook in the TUI (when
  `git.remote_template` isn't configured) now asks once — "Git remote
  (URL or local path, empty = skip)" — so backup/sync gets set up on day
  one instead of never. `shiki notebook create <name> --remote <url>`
  does the same from the CLI, credentials redacted in all output.
- **`shiki doctor` git health checks**: warns when `user.name`/
  `user.email` aren't set anywhere (every sync would fail at commit time)
  — but only once notebooks exist; flags notebooks left with an
  unresolved merge, notebook directories without a git repo, and
  configured remote URLs in a form that can't be one (paste accidents
  like `git clone https://…`); and registers the new `git_dash`/`diff`
  bindings in the keybinding-collision scan.
- **Pending-changes marker on note titles**: a note with uncommitted
  changes now shows a `●` after its title in NOTES, colored by change type
  (same scheme as before — new/modified/deleted). The glyph survives the
  selected row's highlight repaint, so the dirty cue no longer vanishes
  exactly where you're looking; falls back to a plain bullet when Nerd
  Font icons are off.
- **Git dashboard (`G` in NOTEBOOKS)**: every notebook's sync state in one
  read-only modal, phrased in plain language instead of git jargon —
  "all synced", "2 uncommitted · 3 on remote — s saves, p pulls", "merge
  in progress — resolve conflicts first" — with each notebook's latest
  commits listed underneath and `j`/`k` navigation between notebooks.
  Configurable via `[keybindings.notebooks] git_dash` (default `"G"`).
- **Pending-changes diff (`d` in PREVIEW)**: pressing `d` on a note with
  uncommitted edits now shows them in a "Working changes" popup — working
  tree vs last commit, same +/- pane as the history modal's diff view
  (without `r revert`, since there's nothing to revert to yet). On a clean
  note `d` opens the version history instead, so the key always answers
  "what changed here". Configurable via `[keybindings.preview] diff`
  (default `"d"`). Encrypted notebooks are refused (both sides would be
  ciphertext).
- **`shiki diff [note]` and `shiki log [note]`**: the same git visibility
  on the command line. `diff` without a note prints every pending change
  in the notebook with per-file +/− stats; `log` lists recent commits, or
  every commit that touched one specific note.
- **Rename updates every inbound `[[wikilink]]`**: renaming a note (the `r`
  prompt in NOTES) no longer silently breaks the links other notes hold to
  it. When the note has backlinks, a confirm asks first — `y` renames *and*
  rewrites every matching link across every notebook (`[[old title]]`,
  `[[old-slug]]`, preserving `|display` aliases and `#heading`/`^block`
  suffixes, skipping fenced code), `n` renames without touching anything,
  `Esc` cancels. Rewrites go through raw-text surgery per file (frontmatter
  skipped, never synthesized into plain notes) and respect encrypted
  notebooks via their cached passphrase; locked ones are skipped rather
  than half-touched.
- **`aliases:` frontmatter support** — an optional list of alternate names
  that resolve exactly like the title does (same case-insensitive +
  slug fallback) in wikilink resolution, backlinks, and the graph, so a
  renamed note's old name keeps working even where a rewrite missed (an
  edit in flight on another machine). The key is the same one Obsidian
  writes, so imported vaults carry theirs over untouched; empty is omitted
  from serialization entirely, so existing notes round-trip byte-stable.
- **`[[note#heading]]` / `[[note^block]]` compatibility** — Obsidian-style
  sub-addresses now parse as links to `note` everywhere (resolution,
  backlinks, graph edges, outgoing-links panel); the suffix is stripped
  before matching instead of being treated as part of the target text.
- **`![[embed]]` images render in PREVIEW** — an Obsidian-style embed line
  draws as terminal art (chafa) just like `![alt](path)` does, resolving by
  bare file name anywhere in the notebook's immediate subfolders (the usual
  `attachments/` layout of imported vaults) after the ordinary relative-
  path chain misses. Alias/sub-address parts don't change which file is meant.
- **Image paste (`Ctrl+V`) saves attachments**: with an image (screenshot)
  on the clipboard while editing a note, it's saved as a PNG under the
  current notebook's `[general] attachments_dir` (default `attachments/`,
  resolved against the notebook root so the inserted
  `![pasted-…](attachments/…)` link renders from any folder depth) and the
  markdown link lands at the cursor as one undo step. Text pastes are
  unaffected; `[editor] paste_images` (on) gates it, and it only engages
  for real note edits — not config.toml, snippet bodies, the scratchpad,
  or conflict files. Both toggles live in Settings (GENERAL/EDITOR).
- **`shiki import obsidian <vault>`** — adopts an existing Obsidian vault
  as a notebook: in-place by default (registered under
  `[notebooks.<name>] path`, files stay put, `--git-init` runs git init
  when the vault isn't already a repo) or copied into the data dir with
  `--copy`. `--tags` merges inline `#hashtags` into each note's
  frontmatter tags through a raw-YAML edit that preserves foreign
  frontmatter verbatim (Obsidian doesn't write shiki's `notebook:`/
  `date:` keys, and parsing through the strict struct would have
  synthesized replacements); plain notes without frontmatter are left
  untouched.
- **`shiki import notion <export.zip | folder>`** — converts a Notion
  markdown export into a fresh notebook: the `<Page> <32-hex-uuid>` name
  suffixes are stripped from pages and folders, internal page links
  (URL-percent-encoded, relative or nested) become `[[wikilinks]]` with
  display aliases preserved when they differ from the target's name, and
  CSV databases plus non-markdown assets are counted and reported as
  skipped. Accepts the raw `.zip` or an already-extracted directory.
- **OS Capture supreme — `shiki capture` as system daemon**: `general.enable_capture_daemon` is now
  **on by default** (was off), so a running TUI is live by construction. The capture wire protocol
  gains `template=`, `url=`, `title=`, `source=` headers; the daemon (`shiki-tui/src/capture.rs`)
  centralizes `Source: [title](url)` appending so every client (CLI, `shiki-native-host`, rofi/waybar pipes)
  gets the same provenance footer. CLI gains `shiki capture --clip` (OS clipboard via `arboard`, Wayland/X11/macOS),
  `--url`/`--title` (appended once as `Source:`), `--template <name>` (render through any `{{title}}`/`{{date}}`/`{{body}}`
  template), and `--source` (origin marker for logs). The browser extension and `shiki-native-host` now send
  those headers instead of pre-appending. Plus `scripts/rofi-capture.sh` (rofi/wofi/dmenu), `scripts/waybar-shiki.sh`
  (Waybar/Polybar overdue + daemon dot, `shiki tasks --overdue --count` + `shiki capture --check`), `scripts/clip-capture.sh`,
  and `contrib/` examples (Hyprland, Waybar, Raycast). One command powers every hotkey: `shiki capture`.
- **Headless capture daemon (`shiki daemon`)** — the same loopback-port capture daemon the TUI runs,
  standalone with no UI: `shiki capture`/`--undo`/`--check` work identically (same `capture.port` +
  wire protocol), every request is appended to the shared `shiki.log`, and encrypted-locked notebooks
  reply `locked:` instead of prompting a background process. `contrib/shiki-daemon.service` wires it
  to `systemctl --user`, so capture stays live from boot with no TUI ever opened. `shiki doctor`
  now reports daemon reachability.
- **Voice capture (`shiki capture --voice`)** — records the microphone (`arecord` → `ffmpeg` → `sox`,
  watchdog-timed so a missing audio device fails fast instead of hanging) and transcribes locally via
  whisper.cpp: `whisper-cli` is auto-fetched from ggml-org/whisper.cpp's release on first use (same
  pattern as `pretty-pdf`), and the model (`ggml-base.en.bin` by default, `--model` to change) is
  downloaded once from Hugging Face into `{data_dir}/bin/models/`. Nothing leaves the machine.
  `--seconds N` sets the recording length; works with every other capture flag (`--daily`,
  `--tags`, `--folder`, `-n`). `shiki doctor` reports recorder + whisper availability.
- **shiki Desktop — a native GUI app** (`shiki-desktop`, new workspace member):
  the same notebooks, config and themes as the TUI, in a Tauri 2 + Svelte 5
  window (Windows/MSI + NSIS installers, Linux/macOS builds follow the same
  pipeline). Reads the real `config.toml` and data dir, lists notebooks with
  their encryption state, and paints the active theme via the same hex
  palettes the TUI uses. Ships a signed installer in every release
  (`.msi` + `-setup.exe` + minisign `.sig`), plus an in-app auto-update:
  the UI checks GitHub Releases on startup and offers a one-click "Update"
  button that downloads, verifies and installs the new version (passive
  mode on Windows, app relaunches itself).

### Fixed

- **CLI no longer panics when piped into `head`/`less`**: closing stdout
  mid-output (`shiki diff | head`) used to print a raw `failed printing
  to stdout: Broken pipe` panic. The process now exits silently on
  SIGPIPE like every other Unix tool (no effect on Windows).
- A notebook untracked via delete's "keep files, just untrack" answer came
  back on every relaunch: startup (`App::new`) listed notebooks straight
  from disk without applying the `hidden` filter only `reload_notebooks`
  had. One shared filter (`visible_notebooks`) decides for both now.
  `shiki notebook list` hides them too (with a new `--all` flag showing
  them marked `(hidden)`), and the browser extension's notebook picker
  applies the same rule so untracked notebooks stop being capturable.
- Every CLI subcommand launched the TUI instead of running: the
  pre-config extension check called `cli.command.take()` unconditionally,
  consuming whatever command was parsed and leaving `None` behind — which
  the dispatch reads as "no args, launch TUI". The take is now guarded so
  only a genuine `Extension` command is consumed.
- The merge-conflict resolver modal (auto-opened when a pull comes back
  with conflicts, reopenable any time with `p` while mid-merge) gained
  `i` — edit inline: loads the conflicted file's raw content into the
  normal inline editor, and saving writes it back and stages it as that
  file's resolution, the same bookkeeping `o`/`t`/`e` trigger. Removing
  conflict markers no longer requires an external editor.

## [0.9.2] - 2026-08-20

### Added

- The theme picker (leader+`c`) grew a live filter box: type to narrow the list
  case-insensitively (same behavior as the which-key modal), `Esc` clears the query before
  cancelling, `Enter` is a no-op on zero matches, and `PageUp`/`PageDown`/`Home`/`End` join
  `j`/`k` — handy now that the catalog is 37 themes. Input boxes across modals also render the
  active theme's background instead of the terminal default.
- 23 new palettes in the theme catalog, in three groups:
  - **League of Legends champions** (`LoL (Jinx)`, `LoL (Teemo)`, `LoL (Ahri)`) — neon pink/
    electric-blue, scout-green/mushroom-yellow, and magenta/purple fox-tail palettes.
  - **Video games** — Pokémon (Pikachu/Charizard/Gengar), Zelda, Portal (the one light
    "Aperture laboratory" palette), Super Mario and Luigi, Overwatch, Halo, Stardew Valley.
  - **Hacker / cyberpunk** — Matrix, Cyberpunk 2077, Arasaka, Synthwave, Tron, Fallout
    Terminal, Blade Runner, Doom, Ghost in the Shell, Mr. Robot.
  Plus Gruvbox's official **hard/soft contrast variants** (dark and light).
- The catalog was trimmed to 37 themes to stay browsable: one Catppuccin (Mocha), one Tokyo
  Night (Night), one Solarized (Dark), and the list is alphabetical in the picker (`default`
  stays last).
- The homepage's hero demo is now an mp4 `<video>` (autoplays reliably, ~3x smaller than the
  GIF it replaced), and it's **theme-aware**: each theme with a committed recording
  (`docs/assets/demo/{id}.mp4`) swaps the hero video to match, falling back to the default
  gruvbox-dark recording otherwise — the site probes for the file at runtime, so the whole
  37-theme catalog is covered as recordings get committed. `scripts/demo-gif.sh` gained a
  `THEME` env var so the same recording can be shot per theme, and reduced-motion users still
  get a static screenshot.
- The theme picker now **groups by family** (`── Classic ──`/`── LoL ──`/`── Games ──`/
  `── Hacker ──` headers) and its filter matches family too (type `hack`/`pok`/`lol`);
  `shiki theme list` shows the same grouped order, and the site's "Make it yours" section got
  family filter tabs. Themes carry a `family` field backed by validation tests.
- **Per-notebook themes**: `[theme.notebooks]` maps a notebook name to a theme that takes
  effect while that notebook is focused — the picker writes there when a notebook is selected,
  the CLI sets it with `shiki theme set <theme> --notebook <name>`, and Settings shows the
  effective theme.
- Theme validation tests now guard the whole catalog (every color slot parses, names unique,
  alphabetical order with `default` last, `by_name` resolves all 37), and the 12 palette files
  were rewritten over a `theme!` macro to cut the per-palette boilerplate.
- The release workflow's screenshot/demo job was split into parallel matrix jobs so it fits
  under the timeout with the 37-theme catalog.

- `Ctrl+D` in the inline editor inserts today's date (`YYYY-MM-DD`) at the cursor, anywhere in
  the buffer, as a single undo step — the `/date` slash-menu snippet only works at line start.
  `[editor] timestamp_with_time` (off by default) appends the current time
  (`YYYY-MM-DD HH:MM`); `[editor] insert_timestamp` (on by default) gates the whole feature.
- The outline modal (`o` in PREVIEW, `Ctrl+O` while editing) now has a live filter box: typing
  narrows the heading list case-insensitively (the same filter behavior as the which-key modal),
  `Enter` jumps to the filtered heading, `Esc` closes and resets. Navigation is arrow keys/
  `PageUp`/`PageDown`/`Home`/`End` — every letter is typeable into the filter.
- Spell-check for the inline editor (`[editor] spellcheck`, off by default): `Ctrl+E` runs a pass
  by shelling out to `hunspell` (the same external-binary pattern as `pretty-pdf`), underlines
  misspelled words in the editor and lists them in a popup with a `▸` cursor on the selected word
  (`j`/`k` move it) — `Enter` opens a suggestions submenu to pick which correction to apply, the
  replaced word flashes in the theme's success color for a moment (a visible confirmation
  alongside the footer's `'old' → 'new'` message), `r` re-runs the pass. `[editor]
  spellcheck_lang` selects the dictionary (`-d`, e.g. `es_ES`); rows edited after a pass stop
  being underlined instead of repainting stale ranges. `shiki doctor` reports whether `hunspell`
  is installed.
- `![alt](path)` images that stand alone on their own line render as real terminal art in PREVIEW
  via `chafa` (external binary, ANSI-colored half-block output parsed into styled rows that
  scroll with the panel). `[general] preview_images` (on by default), `chafa_path` (absolute path
  when it isn't on `$PATH`), and `preview_image_scale` (fraction of the panel width) control it;
  paths resolve against the note's folder, the notebook root, then `data_dir`. When `chafa` is
  missing or the file doesn't exist, the previous icon+alt rendering is kept, and an image
  embedded mid-line always stays that way. `shiki doctor` reports whether `chafa` is available.
- Three new built-in themes from League of Legends champion palettes (`shiki theme list` shows
  them, the theme picker live-previews them): **LoL (Jinx)** (neon-pink/electric-blue with a
  Zaun-night background), **LoL (Teemo)** (scout green with yellow scarf accents, Bandle-forest
  background), and **LoL (Ahri)** (magenta fox tails with purple essence-orb accents, Ionia-
  twilight background). The marketing site's theme swatches cover all three (CSS-only mockups
  until screenshots are captured).

## [0.9.1] - 2026-08-13

### Added

- `<details>`/`<summary>` blocks in a note's body are now truly collapsible in PREVIEW: a
  collapsed block shows only its summary (`▸` plus a hidden-line count) and hides everything
  inside it — a plain mouse click on the summary row toggles it (instead of entering edit mode
  there), and the fold state is kept per note for the session (not persisted to `config.toml`).
  Previously every `<details>` block rendered fully expanded with no way to fold it.
- `shiki notebook rekey <name>`: changes an encrypted notebook's passphrase in one step —
  verifies the old one against the canary, prompts for a new one twice, and re-encrypts every
  note in place, never writing plaintext to disk mid-operation (the old `decrypt` then
  `encrypt` two-step still works but leaves notes unencrypted in between).
- Hidden notebooks can now be restored from Settings → NOTEBOOKS: the list includes notebooks
  that were untracked via the notebook-delete dialog's "just remove the reference" answer
  (marked `(hidden)`), and drilling into one has a `hidden` field whose `Enter` clears the flag
  and brings the notebook back — previously the only way to un-hide was hand-editing
  `config.toml`.
- Cross-notebook `[[wikilink]]` resolution: a link that doesn't match any note in the current
  notebook now falls back to every other notebook (local resolution always wins, so
  same-titled notes in different notebooks still resolve to the current one). Both Ctrl+click in
  PREVIEW and the links modal use it, and jumping to a cross-notebook result switches notebooks
  automatically — this fixes the daily-note "Due today" agenda's links to tasks living in other
  notebooks, which previously reported "doesn't match any note".
- Code fences in PREVIEW now render as real code blocks instead of literal ` ``` ` markers: the
  opening fence becomes a header row (`▌ rust  main.rs` — accent-colored `▌` + language tag, with
  an optional `file:<path>` token from the fence line shown muted after it), the closing fence
  renders nothing, and the code body keeps its per-token syntax highlighting. The `file:` token is
  shown exactly as written (only the language tag is lowercased), so a real path like `App.tsx`
  isn't mangled; an untagged fence gets a plain `▌ code` header.
- Code-fence colors now adapt to the active shiki theme instead of two fixed bundled syntect
  palettes: a `Theme` is built in memory from the active theme's own color slots
  (`accent`/`success`/`warning`/`link`/`tag`/`muted`/`fg`), so switching themes changes code-block
  colors too — gruvbox's code now looks gruvbox. Language coverage also comes from `two-face`'s
  extra syntax bundle on top of syntect's defaults, which adds ~150 more languages including
  TypeScript/TSX — a ```tsx fence previously rendered as flat dimmed text because plain syntect
  doesn't bundle it at all.
- `$$...$$` math blocks in PREVIEW no longer show the literal `$$` delimiters — a single-line
  block like `$$E = mc^2$$` renders just the formula (accent/italic), and a multi-line block's
  bare `$$` opener/closer lines produce no rows at all. This also fixes a real bug where a
  single-line `$$...$$` block left the math state on, silently styling the following paragraphs
  as math until the next `$$` line.
- `$$...$$` math content is now prettified to readable Unicode instead of raw LaTeX source
  (`shiki-tui/src/mathfmt.rs`): `\frac{a}{b}` → `a/b`, `\sqrt{x}` → `√x`, `^2` → `²`, `_0` → `₀`,
  `\pi` → `π`, `\int` → `∫`, `\infty` → `∞`, `\times` → `×`, Greek letters and common operators —
  so `$$\int_0^\infty e^{-x^2} dx = \frac{\sqrt{\pi}}{2}$$` renders as `∫₀^∞ e⁻ˣ² dx = √π/2`
  instead of the markup verbatim. A lightweight hand-rolled converter, not a TeX engine: anything
  it doesn't recognize passes through unchanged. Inline `$$...$$` mid-line (e.g. "Inline math
  $$a^2 + b^2 = c^2$$ stays on its line.") gets the same prettification as full blocks.
- ` ```mermaid ` fences now render as real diagrams in PREVIEW instead of flat accent-colored text
  (`shiki-tui/src/mermaid.rs`, a small hand-rolled parser): flowcharts (`graph TD`/`flowchart LR`
  …) are laid out as an indented tree with box-drawing connectors, node shapes
  (`A[Label]`/`A(Label)`/`A{Label}`/`A((Label))`/`A[[Label]]`) and edge labels, and sequence
  diagrams (`sequenceDiagram` with `participant` + `->>`/`-->>`/`->`/`--x` messages) render as
  participant columns with arrows drawn between them. A diagram that can't be parsed falls back to
  the previous flat styling rather than breaking.
- PREVIEW's Markdown renderer now handles nested lists, nested blockquotes, strikethrough, and
  indented code blocks, which previously rendered as literal text: list items at any nesting depth
  (leading spaces then `- `/`* `/`+ ` or `N. `) indent and step the bullet glyph `•` → `◦` → `▪`;
  `>> nested quote` repeats the `▏` gutter per level; `~~struck~~` renders crossed-out; a line
  with 4+ leading spaces that isn't a list/quote renders dim like fenced code.
- Code fences in PREVIEW now show a line-number gutter: each code row is prefixed with a right-
  aligned `N │ ` (muted, not the italic dim of the code itself) that resets per fence — so reading
  a highlighted block references "line 3" the same way a real editor would, and the header row
  (`▌ rust  main.rs`) plus gutter make the block read as one unit.
- `shiki capture "text"`: near-instant note capture with no `$EDITOR` and no TUI drawn — meant for
  scripts, launchers (rofi/waybar/Raycast/AutoHotkey), or an OS hotkey. Targets
  `general.default_notebook` by default (`-n <notebook>` overrides), auto-generates a timestamped
  title. `general.enable_capture_daemon` (off by default, toggle from Settings → GENERAL) lets a
  running TUI pick up captures live over a local loopback socket instead of only writing to disk;
  `shiki capture` always works with or without it. Also supports: reading the text from stdin when
  no argument is given; `--tags` (same format as `shiki new --tags`); `--daily` (append as a bullet
  to today's daily note instead of creating a new one); `--json` (machine-readable output); and
  `--check` (reports whether a daemon is reachable, for status-bar modules, exits non-zero if not);
  `--folder` (create the note inside a subfolder instead of the notebook root); content-prefix
  routing (`shiki capture "work: call Ana"` routes into the `work` notebook automatically when no
  `-n` is given); and `--undo` (reverses the single most recent capture — trash for a plain note,
  strips the bullet back off for a `--daily` append). Every daemon-handled capture is also recorded
  in the TUI's log history (`leader` then `l`).
- Writing-comfort improvements to the native note editor (`Mode::Edit`), each independently
  toggleable from the EDITOR tab in Settings (`leader` then `s`): list/checkbox auto-continuation
  on `Enter` (with ordered-list auto-increment, empty-item exit, and `Backspace` cleanup),
  bold/italic wrap shortcuts (`Ctrl+B`/`Ctrl+Alt+I`), bracket/quote auto-pairing
  (`(`, `` ` ``, `"`), pasting a bare URL over a selection as a markdown link, move line
  (`Alt+↑`/`Alt+↓`), duplicate line (`Alt+D`), block indent/outdent on a selection
  (`Tab`/`Shift+Tab`), snippet expansion via trigger + `Tab`, and opt-in typewriter scrolling.
- Zen mode (`leader` then `z`): forces the full-screen single-panel layout for distraction-free
  writing.
- Outline modal (PREVIEW `o`, or `Ctrl+O` while editing): jump to any heading in the note.
- `[editor]` config gained `move_line`, `duplicate_line`, and `block_indent_select` toggles (all
  on by default) so the move/duplicate/block-indent behaviors above can be turned off the same
  way every other editor convenience already can.
- `[export]` gained `export_dir` (where PDFs are saved — empty means the app's own data dir) and
  `ask_export_path` (prompt for the exact save path on every publish instead of using it
  silently), both editable from the EXPORT tab in Settings.
- `[theme].icons` (Settings, THEME tab): turn off to fall back to plain text everywhere instead
  of Nerd Font glyphs, for a terminal font that isn't Nerd-Fonts-patched.
- Six new `[general]` toggles, all editable from the GENERAL tab in Settings: `show_coffee_link`
  (hide the footer's Buy Me a Coffee segment), `skip_delete_confirm` (delete a note/folder
  immediately, still restorable via `leader`+`u`), `show_dates` (persists the notes-scope `D`
  toggle instead of resetting every launch), `wikilink_autocomplete` (disable the `[[` menu),
  `daily_agenda` (skip the "Due today" section on new daily notes), and `compact_footer` (hide
  char/word count and reading time, leaving just the essentials).
- Eight more `[general]` tuning knobs, all editable from the GENERAL tab in Settings:
  `status_message_timeout_secs` (how long a footer message stays visible), `drawer_width` (the
  notebook drawer's width in columns), `tasks_show_done_default` (whether the tasks view starts
  showing done tasks too), `default_note_sort` (which order NOTES sorts by on launch —
  `"filename"`/`"title"`/`"date"`), `log_history_limit` (max entries kept in the logs modal/file),
  `trash_retention_days` (auto-purge trash older than N days at startup — `0` means never),
  `reading_wpm` (words-per-minute for the "N min read" estimate), and `page_step` (how many rows
  `PageUp`/`PageDown` move at once, everywhere).
- The which-key modal (`?`) now doubles as a unified command palette: once the filter query is
  non-empty, it also fuzzy-matches notes across every notebook (title/body/notebook name, same
  scoring the standalone global search modal uses) and lists up to 8 under a "notes" section —
  `Enter` on one jumps straight to it, same as it already runs the highlighted action on a
  keybinding row. Replaces `shiki-tui/src/command.rs`'s `CommandPalette`, which was unused dead
  code that only duplicated the existing title-only note search (`/`, `leader`+`g`) without ever
  being wired up to anything — removed rather than kept alongside the real thing.
- The `/`-menu gained two more ready-to-insert blocks, `bold` and `italic` — type `/bold` (or
  `/italic`), and the wrapped `**text**`/`*text*` around wherever the cursor sits is inserted, same
  as every other block command. Contributed by @elsieej (#63).
- Note templates and snippets gained two more substitution variables, `{{time}}` and
  `{{notebook}}`, alongside the existing `{{title}}`/`{{date}}`/`{{cursor}}` — available in note
  templates (`a`, the `@`-dropdown), the daily note, and `/`-menu snippets alike.
- Note history (PREVIEW `H`) gained a real diff view: `d` on a revision shows a unified diff
  against its parent (colored `-`/`+` lines, computed by libgit2 itself) instead of the full file
  content — "what did this commit actually change here," the same thing `git log -p` shows for one
  commit. Works from either the revision list or the existing full-content view; `r` (revert)
  still acts on whichever revision is currently being looked at, in either view.
- Recurring tasks: an `@every(<spec>)` tag (`day`/`daily`, `week`/`weekly`, `month`/`monthly`,
  `year`/`yearly`, or `Nd`/`Nw`/`Nm`) marks a checkbox task as recurring. Completing one (never
  un-completing) inserts its next occurrence right below it, unchecked, with `@due` advanced by
  that interval from the task's existing due date (or from today if it had none) — a repeat icon
  plus the raw spec shows next to the task text in the tasks view.
- Dataview-style queries over note frontmatter: `shiki query 'where status = pending sort due
  asc'` filters/sorts notes across every notebook from the CLI, and leader+`q` opens the same
  live-editable query modal in the TUI (type the DSL at the top, matching notes render as a
  table below). Both share one parser/evaluator (`shiki_core::query`), so a query means the
  same thing in either place. `--count`/`--json`/`--notebook` are there for status bars and
  scripting, and DSL strings can be saved by name under `[queries]` and run with `shiki query
  --saved <name>`.
- Per-notebook encryption at rest (`age::scrypt`, passphrase-based): `shiki notebook encrypt
  <name>` re-encrypts every note as an age-armored blob (still plain ASCII text, so `git diff`
  doesn't flip to "binary files differ") and writes an encrypted `.shiki-encryption` canary used
  to verify a passphrase attempt without risking a real note; `shiki notebook decrypt <name>`
  reverses it. The TUI unlocks a locked notebook by sniffing the age armor header and prompting
  for the passphrase, regardless of what any machine's config says. The passphrase itself is
  never stored anywhere — not in `config.toml`, not in the repo. Write paths (`shiki new`/`shiki
  daily`) prompt for it; non-interactive read commands (`list`/`tasks`/`graph`/`show`/`search`)
  fail with a clear error against a locked notebook instead of printing garbage.
- Metadata editor (notes-scope/preview-scope `M`): view and edit a note's tags and custom
  frontmatter fields (`status`, `priority`, `due`, or anything else) without leaving the TUI —
  `a` adds a field, `Enter` edits the selected one, `d` deletes it. PREVIEW also gained a
  read-only header showing the same tags/fields above the note body, so they're visible without
  opening the editor. Field-value prompts show a suggestions dropdown: built-in defaults for
  `status`/`priority`/`due`, plus every value already used for that field anywhere in the vault;
  the `Tags` prompt suggests every tag already in use — `Tab` accepts one and keeps typing,
  `Enter` still saves the full comma-separated list as typed.
- Query mode (leader+`q`, or leader+`g` then `!`) now opens straight into a "here's what you can
  ask" suggestions list generated from your own notes — every distinct value per field, both sort
  directions, and relative-date variants (`today`, overdue, upcoming, this week, this month) —
  instead of a blank box, and narrows live as you type. Queries can now be saved from the TUI
  itself: `Ctrl+S` on a valid query prompts for a name and writes it to `config.toml`'s
  `[queries]` table (already supported by `shiki query --saved`, but previously CLI-only to
  manage); saved queries show up first in the suggestions list with a `★`, and `Ctrl+D` on one
  deletes it.
- Tag rename/merge (`r` in the tags modal, leader+`T`, level 1): renames a tag across every note
  in every notebook, not just the current directory being browsed — typing an existing tag's name
  merges into it instead of creating a duplicate.
- `scripts/query-demo.sh`: seeds an isolated "demo" notebook with example notes carrying varied
  frontmatter, for trying out query mode without touching real data.

### Fixed

- The notebook drawer (`leader+b`) no longer hides the left edge of the panel underneath it:
  while the drawer is open the panels are pushed right by `drawer_width` instead of being covered
  by the overlay. Previously a pure left-anchored overlay sat on top of the panels, so the first
  ~28 columns of every PREVIEW line — the first half of a long math formula, the start of a code
  fence, the beginning of any wrapped line — disappeared behind the drawer the moment it opened.
- The template picker's `{{cursor}}` marker (`a` → title → pick a template) was never actually
  handled — it saved the literal text `{{cursor}}` into the new note's file and always opened the
  editor at the top, unlike the identical marker in `/`-menu snippets, which already worked
  correctly. Fixed to split it out before saving (so it's never written to disk) and jump the
  cursor to exactly where it was in the template, same as snippets already do.
- Pressing `i` in PREVIEW used to open the editor at line 1 no matter where you were reading —
  the scroll offset that was the only positional context in the read-only view was thrown away.
  It now jumps the cursor to whichever line was at the top of the preview viewport, reusing the
  same source-line mapping click-to-edit already uses.
- shiki-managed git repos now force `core.autocrlf` off (per-repo config, not a global setting).
  Git for Windows commonly defaults it to `true` globally, which made libgit2 rewrite committed
  `\n` into `\r\n` on disk — silently corrupting real notebooks on Windows, where every note is
  parsed and written assuming plain `\n` line endings.

## [0.9.0] - 2026-08-04

### Added

- `shiki tasks` — the tasks view as a scriptable CLI command: pending tasks across every notebook,
  urgency-sorted, with `--overdue`/`--today`/`--all`/`--notebook` filters, `--json` for scripting,
  and `--count` (just the number) made for waybar/polybar/tmux status modules — e.g.
  `shiki tasks --overdue --count` as a "2 overdue" bar widget.
- `shiki graph` — the `[[wikilink]]` connection graph drawn right in the terminal: a deterministic
  force-directed layout (Fruchterman–Reingold on a char canvas) where hubs (`◉`) pull their linked
  notes around them, edges render as `╱╲─│` lines, and orphans (`○`, notes with no links in or
  out) drift free and are listed below. `--notebook` scopes it, `--width` overrides the canvas,
  `--json` emits nodes/edges/orphans for graphviz/d3/gephi, and graphs past 60 notes show the
  most-connected ones rather than an unreadable hairball.
- Daily notes now open with today's agenda: on first creation each day, a "## Due today" section
  is appended after the template listing every pending task due today or overdue across every
  notebook — plain bullets with a `[[wikilink]]` back to each task's source note (deliberately not
  checkbox copies, which would double-count in the tasks view). Reopening an existing daily never
  re-injects or duplicates it. Works in both the TUI (`t`) and `shiki daily`.
- Relative due dates: `@due(tomorrow)`, `@due(+3d)`, `@due(+2w)`, `@due(fri)` (next such weekday)
  are pinned to their resolved `@due(YYYY-MM-DD)` form the moment the note is saved — inline or
  external editor — since a relative spec is relative to the day it was written. ISO dates and
  unrecognized specs are left byte-for-byte untouched.
- `c` in the links modal on a "Mentions (unlinked)" row repairs the missed link: the mentioning
  note's plain-text mention is wrapped into a real `[[wikilink]]` in place (preserving its casing,
  skipping text already inside links), and the row visibly migrates to Backlinks.
- `shiki publish` (also leader+`P` in the TUI) renders a whole notebook to a themed PDF via
  [`go-pretty-pdf`](https://github.com/sazardev/go-pretty-pdf), a separate Go binary shelled out to
  as an external process — the first run fetches and caches it automatically, so this never needs a
  manual install step. One of 17 built-in themes, picked via `--theme` or the new Settings → EXPORT
  tab's `pdf_theme` field (defaults to `"default"`).
- Clicking a row in NOTEBOOKS or NOTES now selects it and does exactly what `Enter`/`l` would —
  jumps focus into NOTES (from NOTEBOOKS) or PREVIEW (from a note), or descends into a folder —
  instead of doing nothing. Restricted to `Mode::Normal` with no modal open, same guard the
  existing PREVIEW click-to-edit already uses.
- Global tasks view (leader+`t`): every `- [ ]` checkbox task across every notebook in one modal,
  sorted by urgency (overdue first, then due today, then future, then undated), each row showing
  its location (`notebook/folders…/note title`) muted alongside the task so it's never lost while
  scrolling. `Enter`/`space` toggles a task directly in its source file (the edit flows through
  the same git/auto-sync machinery as any other note change), `l`/`o` jumps to the note it lives
  in, `a` also shows already-completed tasks. Tasks support an optional `@due(YYYY-MM-DD)` tag —
  overdue dates render in the theme's error color, today's in warning, future ones muted.
- `shiki doctor` now includes the new `links`/`tasks_panel` global keybindings in its collision
  check — a config that customized `theme_picker = "t"` (colliding with the new tasks default)
  gets flagged instead of one of the two actions silently not working.
- Unlinked mentions in the links modal: notes that mention the current note's title in plain text
  without actually `[[linking]]` to it get their own "Mentions (unlinked)" section under
  Backlinks — candidate links you probably meant to make, jumpable like any backlink.
- The links modal is now reachable globally via leader+`B` from any panel, not only through
  PREVIEW's own `L` binding.
- `shiki notebook delete <name> --yes` — the CLI had no way to delete a notebook at all, despite
  the TUI supporting it; `--yes` is required (mirrors the TUI's own confirm dialog) since this
  permanently removes the notebook's directory and every note in it.
- `shiki doctor` now also checks: unrecognized keys anywhere in `config.toml` (a generic diff
  against `Config::default()`'s own shape, so it can't drift out of sync with the struct fields the
  way a hand-maintained list of "known keys" would); `general.default_notebook` actually matching an
  existing notebook; `data_dir` being a real directory, not just existing; two notebooks resolving to
  the same path on disk; `git.remote_template` containing its `{notebook}` placeholder; and
  `git.sign_commits` having an actual signing key configured.
- `shiki-core`/`shiki-config` test coverage: `note.rs`, `tags.rs`, `daily.rs`, and `session.rs` had
  zero tests despite being pure, easily-testable logic — added coverage for frontmatter parsing
  (including the CRLF and YAML-block-scalar fixes below), slugify, tag indexing, daily-note
  creation, and session-path sanitization.
- CI: a `cargo audit` job (with a `.cargo/audit.toml` ignore-list mechanism for a known,
  not-yet-fixable transitive advisory) and a real `cargo test --workspace` job, both missing before.
- Real syntax highlighting for fenced code blocks in the PREVIEW panel (`shiki-tui/src/syntax.rs`),
  via `syntect` — a workspace dependency that, until now, wasn't actually used anywhere. Every code
  fence used to render as flat dimmed text regardless of its language tag; ` ```lang ` fences with a
  language `syntect`'s bundled syntax defs recognize now get real per-token coloring, picked to match
  the active theme's light/dark bias (`render::is_dark_color`) so a light theme like
  catppuccin-latte doesn't get a dark-on-dark syntect theme. ` ```mermaid ` fences render in a
  distinct accent color (a terminal can't render an actual diagram) instead of being visually
  indistinguishable from a blockquote.
- `shiki list`/`shiki search`/`shiki show`/`shiki notebook list` all gained a `--json` flag, emitting
  structured output instead of plain text — none of the CLI's read commands had a machine-readable
  format before, which made them unusable from scripts/other programs without fragile text parsing.
- `shiki new` gained `--body <text>`/`--stdin` (reads the note body from stdin) and `--tags`, so a
  note can be created fully non-interactively — every content-producing CLI command used to
  unconditionally spawn `$EDITOR` and block on it, with no way to script note creation at all.
- `shiki export --notebook <name> --out <path> --format html|md` — a new command bundling every note
  in a notebook into a single file. `--format html` (the default) is real Markdown-to-HTML via
  `pulldown-cmark` (another previously-declared-but-unused workspace dependency) with a small
  embedded stylesheet (light/dark aware, no external assets); `--format md` is a plain concatenated
  Markdown bundle. There was previously no export path of any kind.
- Notebooks now tolerate `.txt` and `.mdx` files alongside `.md` when listing/reading notes
  (`Notebook::list_dir`'s `NOTE_EXTENSIONS`) — a notebook pointed at an existing Obsidian vault
  commonly has both, and they used to be silently invisible to shiki (not deleted, just never
  listed). New notes are still always created as `.md`; renaming a `.txt`/`.mdx` note now preserves
  its original extension instead of silently converting it to `.md`.

### Changed

- `shiki sync` (CLI) now resolves `auto_push`/`auto_commit` per-notebook (`Config::sync_for`)
  instead of always reading the global `[git]` defaults, matching the TUI's `s`/`u` behavior; it also
  now writes the same file-named commit message the TUI does (`git::diff_summary`) instead of a bare
  `"{prefix}sync"`, and gives a clear error instead of a raw libgit2 one when no remote is configured.
- `shiki search`/`shiki list`/`shiki notebook list`'s note counts now walk every folder
  (`all_notes_recursive`), not just the notebook root — a note nested in a subfolder used to be
  invisible to these commands while still being editable by name via `shiki edit`.
- `shiki new`/`shiki edit`/`shiki daily` now respect `general.use_favorite_editor` the same way the
  TUI's `i` binding does, instead of always using the plain configured `general.editor`.
- The self-updater (leader+`U`) now installs the *exact* version its confirm dialog showed, rather
  than re-resolving "latest" a second time — a new release landing in the gap between check and
  confirmation could previously install a different version than what was displayed.
- CI's `fmt-and-clippy` job is now matrixed across all three OSes (fmt itself still only runs once,
  on Linux) so clippy actually lints the `#[cfg(target_os = "macos"/"windows")]` blocks in
  `shiki-core/src/editor.rs`; the old separate `build` job was folded into `test` (it was paying for
  close to the same compilation a second time on every push).
- Every workflow job across all 5 `.github/workflows/*.yml` files now has a `timeout-minutes`, and
  `release.yml`'s `contents: write` permission is scoped to just the `release` job instead of the
  whole workflow.
- The marketing site: a working hamburger menu below 900px (the nav used to just disappear with no
  replacement), with a real focus trap and no lingering stale popover state when it closes; `.ref-table`
  now scrolls horizontally in its own container instead of the whole page; TOC/search jumps in
  `documentation.html` no longer land headings underneath the sticky top bars; the 12 per-theme
  gallery screenshots no longer double-download (wrong theme, then the right one) on load; the hero
  GIF respects `prefers-reduced-motion`; `loadLatestRelease`'s fetch has a timeout.

### Fixed

- On macOS, `NotebookStore::list()` could pick up the `templates` directory as if it were a real
  notebook. `directories::ProjectDirs` resolves `config_dir()` and `data_dir()` to the exact same
  path on macOS (unlike Linux/Windows), so `default_templates_dir()`'s plain, non-git `templates/`
  folder ended up sitting directly inside the data dir alongside real notebooks. Auto-discovered
  subdirectories of the data dir now require a `.git` directory to count as a notebook — a real
  distinction, not a heuristic, since every notebook is git-initialized immediately on creation.
- The empty NOTEBOOKS panel's hint said `press \`A\` to create one`, but the actual default
  keybinding for it is lowercase `a` (found by actually using the freshly-built app, not just
  reading the diff).
- A note's frontmatter parser used to truncate at the *first* line reading exactly `---` anywhere in
  the file — a YAML block scalar that legitimately contained such a line lost every field after it.
  It now requires that line to be the real closing delimiter.
- Frontmatter written with CRLF line endings (round-tripped through an external editor on Windows)
  used to fail to parse entirely, falling back to a synthesized title as if the note had no
  frontmatter at all.
- `create_note_in`/`rename_note_at` could silently overwrite another note whose title slugified to
  the same filename (e.g. "Q3 Report" vs. "Q3, Report!"); both now dedupe with a `-2`/`-3` suffix, and
  a symbol/emoji-only title falls back to a timestamp-based slug instead of an empty one.
- `Notebook::collect_notes`'s recursive walk had no guard against a self-referential symlink inside a
  notebook, which could stack-overflow global search.
- `Template::render` (used by note templates and the `/`-menu) did naive sequential
  find-and-replace per placeholder, so a variable's value containing another placeholder's literal
  text (e.g. a title like "Meeting {{date}} notes") got that text substituted again on the next pass.
  It now does a single left-to-right scan.
- `editor::command_for` split an editor command on plain whitespace with no quoting support, breaking
  any configured/detected editor whose path contains a space (common on Windows).
- `git::redact_credentials` treated the *first* `@` anywhere in a URL as credentials to redact — a
  self-hosted remote with a legitimate `@` in its path (e.g. `.../notes@backup.git`) got silently
  mangled in logs.
- `general.daily_template` was a fully documented, Settings-editable config field that
  `daily::create_or_open` never actually read — it always hardcoded `"daily"` regardless. Both the
  CLI (`shiki daily`) and the TUI now pass the configured value through.
- `copy_folder_to`/`move_folder_to` had no guard against a destination that is the source itself, or
  nested inside it — reachable through the `m` (move) prompt's prefilled address — which used to
  recurse forever creating nested copies of the folder inside itself.
- `git::status()` reported a notebook as clean (`dirty_count = 0`) even when the underlying
  `repo.statuses(None)` call itself failed (locked index, permissions, a corrupted repo); the footer
  and drawer now show a distinct "status?" indicator instead.
- Applying a slash-command or a `[[wikilink]]` selection while multiple cursors were active only
  ever edited the primary cursor's text, leaving every secondary cursor with its own unconsumed
  literal text and a desynced position for the rest of the editing session. Both now collapse to a
  single cursor before applying.
- `p` (pull one notebook) reset the NOTES selection and preview scroll back to the top whenever the
  pulled notebook was still selected, even if the user had since navigated to a different note/folder
  within it — same bug already fixed for `P` (pull all), now fixed for the single-notebook case too.
- A hand-edited or corrupted `session.toml` with `notes_path` containing `".."` components could
  make the NOTES panel navigate outside the notebook (and the data directory) on restore; path
  components are now sanitized on load.
- `find_note` (used by `edit`/`show`/`daily`/`new`) could silently resolve to the wrong note when two
  notes in different folders shared a title/slug, a possible ambiguity introduced when note lookup
  became recursive; it now errors with both folders listed instead of guessing.
- `TagIndex::build` was rebuilt on every draw tick while the tags modal was open, and even after
  being cached, `App::tag_index()` still cloned the whole cached index on every draw call — both are
  now a real cache hit with no per-frame rebuild or clone.
- `wikilinks::backlinks` re-scanned every note (with a fresh `slugify` call) once per link per note,
  making it cost O(notes × total links in the notebook); it now builds a title/slug index once.
- `search_text` (global search) allocated a fresh scratch buffer per note on every keystroke instead
  of reusing one across the scan.

## [0.8.10] - 2026-07-31

### Added

- `[[wikilink]]` autocomplete in the inline editor: typing `[[` opens an Obsidian-style fuzzy note
  picker (reusing the existing `SearchEngine`, same fuzzy match `/` notebook-jump and global search
  already use), showing each candidate's folder breadcrumb so notes with duplicate titles in
  different folders stay distinguishable. Candidates are snapshotted once when the menu opens
  (excluding the note being edited) and re-scored per keystroke, the same "expensive walk once,
  cheap re-score" shape the `/`-command menu and global search already use. In PREVIEW, Ctrl+Click
  on a rendered `[[wikilink]]` jumps straight to the linked note; a plain click still enters edit
  mode everywhere, including on a wikilink, so this is purely additive.

### Changed

- Deleting a notebook (notebooks-scope `d`) now asks a real question instead of always destroying
  the directory: `[d]` deletes the notebook's files for real, `[r]` only stops tracking it as a
  notebook and leaves the directory completely untouched on disk, `[Esc]` cancels. Previously this
  confirm dialog was a plain "delete notebook and all its notes? (y/n)" that unconditionally called
  `remove_dir_all` on `y` — dangerous for a notebook adopted from an external directory (an
  Obsidian vault, an existing repo) where the folder was never shiki's to destroy in the first
  place. "Just untrack" sets a new `[notebooks.<name>] hidden = true` in `config.toml`; there's no
  in-app way to undo that yet, so reversing it means clearing the flag by hand and relaunching.
- Gruvbox's `accent`/`link` now use the palette's iconic yellow (`#fabd2f` dark, `#b57614` light)
  instead of blue, matching every other included theme's own convention of `accent == link`. All
  panel/modal borders switched from Rounded to Plain when unfocused for a fully square look, and
  PREVIEW gets a new thinner Plain (not Thick) accent-colored border specifically while reading a
  note's body — a full-width Thick border around a wall of text read as visually louder than the
  same emphasis on a narrow list panel. The marketing site's `docs/css`/`docs/js` theme copies were
  updated to match, per this project's own "keep both in sync" convention.

### Fixed

- Creating a note (`a` in Notes) now switches focus to Preview instead of leaving it on Notes: the
  fresh note's editor used to only get the collapsed 1-column sliver on narrow/short terminals
  (`single` layout tier renders only the focused panel), so it looked like nothing happened until
  the terminal was resized wider.
- Saving the scratchpad (leader+`p`, Ctrl+S) as a note no longer opens the template picker: since
  the scratchpad body always won over a rendered template anyway, picking a real template there
  previously created a note whose body was just the raw scratchpad text but whose `template:`
  frontmatter field named a template that was never actually applied. It now skips straight to a
  blank note using the scratchpad's own text, and `create_note_with_template` no longer stamps
  `frontmatter.template` in any path unless that template's render genuinely became the note's body.

## [0.8.9] - 2026-07-30

### Added

- `general.remember_last_session` (on by default): quitting the TUI now saves exactly where you
  were — the selected notebook, the folder inside it, the selected note or folder, and which panel
  (NOTEBOOKS/NOTES/PREVIEW) had focus — and the next launch restores it verbatim instead of always
  starting at the first notebook's root. Toggleable from the GENERAL tab in Settings (leader+`s`)
  or by hand-editing `config.toml`. A renamed/deleted notebook or a moved note is silently ignored
  rather than erroring — the app just falls back to its normal default startup state.
- Homebrew tap support: `brew tap sazardev/shiki && brew install shiki` installs a prebuilt binary
  on macOS (Intel and Apple Silicon). `packaging/homebrew/shiki.rb` is regenerated from each
  release's checksums and pushed to the `sazardev/homebrew-shiki` tap automatically on every
  tagged release, the same automation shape `release.yml` already used for the AUR/Scoop
  manifests. Documented on the marketing site and in `README.md`.

### Changed

- 5 dependencies bumped to their latest compatible versions: `comrak`, `toml`, `thiserror`,
  `directories`, `base64` — no behavior change.

### Security

- `ratatui` bumped 0.29 → 0.30 and `tui-textarea` swapped for `ratatui-textarea` 0.9 (its
  maintained successor under the ratatui org), closing the Dependabot alert on `lru`
  (GHSA-rhfx-m35p-ff5j, an `IterMut` soundness issue) pulled in transitively via `ratatui` —
  `tui-textarea` 0.7 never moved off the vulnerable `ratatui`/`lru` line, so the fix required
  moving the whole editor widget, not just bumping a version number. `crossterm` bumped 0.28 →
  0.29 alongside it to stay unified with what `ratatui` 0.30 itself pulls in. Fallout from both
  bumps is fixed throughout: `TextArea::cursor()` now returns a `DataCursor` struct instead of a
  plain tuple, `List::highlight_symbol` no longer accepts `&String`, and ratatui's `Backend` trait
  gained an associated `Error` type.

## [0.8.8] - 2026-07-29

### Added

- In-memory scratchpad (`leader+p`) for temporary writing. `Ctrl+S` saves its contents as a real
  note through the existing new-note flow; closing it with `Esc` discards the buffer.

- New `[editor]` config section (EDITOR tab in Settings, leader+`s`) — six independently toggleable
  behaviors for the native note editor's mouse/keyboard UX: `mouse_selection`, `find_replace`,
  `os_clipboard`, `select_all_ctrl_a`, `line_numbers`, `multi_cursor`.
- `editor.mouse_selection` (on by default): click to position the cursor inside the note editor,
  click-and-drag to select, double-click to select a word, triple-click to select a line — the
  editor had no mouse support at all before this.
- `editor.line_numbers` (off by default): a line-number gutter in the editor.
- `editor.find_replace` (on by default): Ctrl+F opens a find/replace bar inside the editor —
  live search-as-you-type, Enter/Shift+Enter for next/previous match, Ctrl+Enter to replace the
  current match and advance, Ctrl+Alt+Enter to replace every occurrence.
- `editor.os_clipboard` (off by default): Ctrl+C/X/V in the editor use the real OS clipboard
  (via `arboard`), falling back automatically to the existing OSC 52 mechanism when there's no
  display server to reach (e.g. headless SSH). Bracketed-paste is now enabled unconditionally so
  a terminal paste anywhere in the app lands as one atomic insert instead of a burst of keystrokes.
- `editor.select_all_ctrl_a` (off by default): Ctrl+A selects the whole buffer instead of
  tui-textarea's default Emacs-style "move to start of line".
- `editor.multi_cursor` (off by default): full multi-cursor editing. Alt+Click adds a cursor
  (dedups against existing ones); Ctrl+Alt+Up/Down adds one at the same column one row up/down
  from whichever cursor sits furthest in that direction (VS Code's own "Add Cursor Above/Below",
  a keyboard-only alternative added after Alt+Click alone felt uncomfortable in practice); Ctrl+D
  selects the word under the primary cursor and, on each further press, adds the next occurrence
  as its own independently-selecting cursor, wrapping around the buffer and reporting "no more
  occurrences" once every match already has a cursor. Every keystroke (typing, Backspace/Delete,
  Enter, navigation) replays across the primary and every secondary cursor via a new
  `multicursor` module built specifically because tui-textarea itself has no multi-cursor concept
  at all — see the Fixed section below for the real bugs this uncovered along the way. Ctrl+U/
  Ctrl+R undo/redo a multi-cursor edit as one action (however many cursors it actually mutated),
  not one step per cursor. Esc collapses back to a single cursor first (VS Code's own
  convention); a second Esc then saves and exits as usual. Secondary cursors render as a solid
  accent-colored block, distinct from the primary's plain reverse-video.
- A plain (non-dragged) mouse click on a PREVIEW row now jumps straight into `Mode::Edit` with the
  cursor on that clicked line — a mouse-only alternative to `i`/vim motions for anyone reading a
  note who wants to start editing it. Click-and-drag still selects text and copies it to the
  clipboard on release, same as before; only the plain-click case changed, gated behind the same
  existing `mouse_drag_selection` toggle. Contributed by @elsieej (#23).

### Fixed

- Mouse wheel scroll was never handled anywhere at all — reported live: scrolling over PREVIEW or
  the editor did nothing. Now scrolls the editor's cursor (`Mode::Edit`, which in turn scrolls the
  view — see the next entry) or reuses `move_selection`'s existing delta logic (`Mode::Normal`/
  `Visual`, covers NOTEBOOKS/NOTES/PREVIEW the same way `j`/`k` already do), gated behind the same
  "no modal is open" guard mouse clicks already use.
- `PageUp`/`PageDown` did nothing at all inside the note editor (`Mode::Edit`) — reported live
  alongside the mouse-scroll gap. Root cause: forwarding them to `tui-textarea` reaches
  `Scrolling::PageUp/PageDown`, which scrolls its *internal* `Viewport` — but that viewport is
  only ever populated by `tui-textarea`'s own `Widget` impl, and `InlineEditor::render`
  deliberately bypasses that entirely (word-wrap support, see the struct's own doc comment), so
  the viewport being scrolled is permanently zero-sized and the cursor never actually moves.
  Fixed by moving the cursor directly instead, which `InlineEditor`'s own scroll-follow (driven
  purely by cursor position) then scrolls the view to match.
- Added Ctrl+Home/Ctrl+End to jump to the very start/end of the note — plain Home/End already
  worked correctly (`tui-textarea`'s own start/end-of-*current-line*, no viewport dependency
  involved), but there was no way to jump to the start/end of the whole document at all.
- Multi-cursor's own replay algorithm initially processed cursors bottom-to-top on the assumption
  that this alone avoids invalidating other cursors' positions — caught by a failing unit test
  before it ever reached a person: an edit that changes row count (Enter, or backspace-merging two
  rows) *does* still invalidate an already-processed cursor's recorded result once a later
  (higher, "more top") edit shifts rows below it. Replaced with the standard top-to-bottom
  algorithm that tracks a running row/column delta instead, derived from `lines().len()`/cursor
  position before and after each per-cursor edit rather than reimplementing tui-textarea's own
  insert/delete arithmetic by hand.
- A single `tui_textarea::TextArea::input()` call can silently push *two* separate undo-history
  entries, not always one — verified directly against the vendored crate: typing a character over
  an active selection is "delete the selection, then insert the character" (2 entries), while
  Backspace over that same selection is just "delete" (1 entry). Assuming a flat count per
  keystroke (as an earlier version of this work did) left Ctrl+U undoing only half of a
  multi-cursor edit that replaced a selection, e.g. after Ctrl+D-selecting three occurrences and
  typing a replacement. Fixed by measuring the real count directly — undo repeatedly until the
  pre-edit content reappears, then redo back to the post-edit state — instead of guessing per key.
- Secondary cursors reused `cursor_style()` (tui-textarea's default `Modifier::REVERSED`, the same
  style the primary cursor uses) and had no fallback for sitting past the last character of a
  line — reported live: "solo hay 1 visualmente, no parpadean varios cursores." A terminal can
  only ever blink one real caret, so secondary cursors were never going to blink like the primary
  regardless of styling, but reusing the *exact same* subtle reverse-video look made them easy to
  miss entirely, and a cursor landing at end-of-line (the common case right after typing) had
  nothing to render at all. Fixed with a distinct solid accent-colored block style plus the
  missing end-of-line fallback.

- `arboard`'s clipboard handle is now kept alive for the process's lifetime instead of being
  constructed and dropped on every copy/paste — the previous per-call pattern hit arboard's own
  X11 "clipboard was dropped very quickly" guard, which `eprintln!`s a warning straight to the
  real terminal underneath ratatui's alternate screen, visibly corrupting the TUI on every
  Ctrl+C/Ctrl+V. Caught live by checking the real system clipboard (`wl-copy`/`wl-paste`) around
  a Ctrl+C, not just by reasoning about the code.

## [0.8.7] - 2026-07-28

### Added

- New-notebook (`a`) now accepts a filesystem path (`/abs/path`, `~/docs`, `./relative`) as a
  third fast path alongside a plain name (create empty) and a git URL (clone): it adopts that
  existing directory as a notebook instead, deriving the name from the last path segment. If the
  directory has no `.git` yet, it asks for confirmation before initializing one, keeping the
  existing rule that every notebook in shiki is git-managed; if it's already a repo, it's adopted
  immediately. Registered via the same `[notebooks.<name>] path` config field the existing
  "point at an Obsidian vault subfolder" feature already used, so it's picked up on every future
  launch too. Existing notes already inside the adopted folder show up right away.
- `general.show_hints` (on by default, toggleable from Settings' GENERAL tab) shows a small muted
  hint line under the input box for prompts whose behavior isn't obvious from the title alone —
  currently just new-notebook, explaining both the git-URL-clones and path-adopts fast paths.

## [0.8.6] - 2026-07-28

### Added

- Configurable notebooks root directory and per-notebook custom paths, so shiki can point at an
  existing collection of markdown notes (e.g. an Obsidian vault) instead of only ever living
  under its own data directory:
  - `[general] data_dir` overrides the default notebooks root — every notebook without its own
    `path` lives under this directory instead of the platform default.
  - `[notebooks.<name>] path` points an individual notebook at any absolute directory on disk,
    independent of `data_dir` — multiple notebooks can each link to different external directory
    trees (e.g. separate Obsidian vault subfolders) without moving or symlinking a single file.
  - `shiki doctor` warns when a configured `path` isn't absolute, since a relative one would
    otherwise resolve against whatever directory the process happened to be launched from
    (terminal vs. desktop entry vs. cron) rather than a stable location.
- Mouse drag-to-select and copy in PREVIEW: click-and-drag over a note's rendered body highlights
  the dragged rows (using the theme's `selection` color) and copies them to the clipboard
  (OSC 52) the instant the mouse button is released — no extra keypress needed, same mechanism
  the logs modal's `y`/`c` already uses. Toggle via the new `general.mouse_drag_selection` config
  key (`true` by default), also editable from Settings' GENERAL tab.

### Fixed

- Renaming a notebook with a custom `path` used to silently move its directory into shiki's own
  data directory instead of keeping it where it actually lived (e.g. inside an Obsidian vault) —
  it now stays in place unless the new name has its own configured `path`.

## [0.8.5] - 2026-07-27

### Changed

- Settings screen (leader+`s`) is now fully interactive instead of read-only — every tab lets you
  edit values in place with no need to drop into `config.toml` by hand:
  - Paged by tab (`←`/`→` switches GENERAL/THEME/GIT/NOTEBOOKS/SNIPPETS) instead of one long scroll.
  - GENERAL/GIT: booleans (`use_favorite_editor`, `auto_commit`/`auto_push`/`sign_commits`/
    `auto_sync`) toggle in place on `Enter`; every other field opens a prompt prefilled with its
    current value.
  - THEME: `name` opens the existing theme picker (live preview, same as leader+`c`); `overrides`
    stays informational, pointing at leader+`c`/`shiki theme create --from` instead.
  - NOTEBOOKS: the list now shows every notebook's actual git remote (redacted), not just ones with
    a config override — previously there was no way to see, let alone change, which repo a notebook
    was synced to from Settings at all. `Enter` drills into a notebook to edit its remote and its
    `auto_push`/`auto_sync`/`auto_sync_every` overrides (booleans cycle inherit → true → false →
    inherit; the notebook's `[notebooks.<name>]` table is removed automatically once every override
    is back to inherit).
  - SNIPPETS: `a` creates a new snippet (prompts for a trigger), `d` deletes one (with
    confirmation); drilling into one edits its `label` and its full multi-line `body` through the
    same inline editor a note's own body uses.
  - `i`/`E` still jump straight to editing `config.toml` itself for anything not covered above.

## [0.8.4] - 2026-07-27

### Added

- Settings screen (leader+`s`) — a read-only, near-full-screen summary of the current config
  (general/theme/git/per-notebook overrides/snippets), grouped by section, scrollable with
  `j`/`k`/`PageUp`/`PageDown`/`Home`/`End`. `i`/`E` jump straight to editing `config.toml` itself
  (inline or externally, same convention as editing a note); on save the config is re-parsed,
  applied immediately (theme, keybindings, favorite editor — no restart), and an invalid edit is
  reported without being written or applied, keeping the previous config running.
- A fresh install's `config.toml` is now fully commented, section by section — generated from the
  real `Config::default()` values (never hand-duplicated, so a comment can go stale but a default
  value never can) with prose explaining each table.
- 7 more built-in `/`-menu commands, so more of it is useful out of the box with zero config:
  `bullet`/`numbered` list items, `link`, `image`, `note`/`warning` callouts, and a collapsible
  `details` section — alongside the existing headers/code/math/table/checklist/quote/divider/
  date/tags/frontmatter, for 19 built-ins total.
- `shiki doctor` now flags configuration mistakes that used to fail silently: two keybindings in
  the same scope bound to the same key (only one ever actually works), a keybinding that collides
  with `leader` or `quit` (always loses to them, so it can never trigger), a keybinding string that
  doesn't parse to any real key, and two `/`-menu snippet triggers that collide case-insensitively
  (e.g. `[snippets.H1]` next to `[snippets.h1]`).
- 3 more built-in themes: **Dracula**, **One Dark**, and **Monokai** — 15 total now. Palettes taken
  from each project's own official/canonical values, same standard as every other included theme.

### Fixed

- `config.toml` tables missing an individual key (e.g. `[general]` with only `default_notebook`
  set) used to fail parsing the *entire* config instead of falling back to that one field's
  default — now every field across every table has its own default, so a partial hand-edit (more
  likely now that Settings invites editing this file directly) never takes down the whole app.
- Two `/`-menu snippet triggers colliding case-insensitively (`[snippets.H1]` and `[snippets.h1]`
  in the same config) used to resolve to whichever one `HashMap` iteration happened to visit last
  — different, unpredictably, between runs of the exact same config. Now sorted deterministically,
  so the outcome (while still worth fixing — `shiki doctor` reports it) is at least reproducible.
- PREVIEW's Markdown renderer never actually rendered `**bold**`/`*italic*`/`` `code` `` (the
  asterisks/backticks showed up literally), tables, `$$math$$` blocks, `<details>`/`<summary>`,
  ordered lists, horizontal rules, or `[text](url)`/`![alt](url)` links/images — so several of the
  `/`-menu's own blocks (table, math, note/warning callouts, details, link, image) looked broken
  the moment you left edit mode, since a callout's `> **Warning:** ...` showed the bold markers
  raw instead of bolding the text. All of the above are now recognized and styled; `<details>` is
  shown fully expanded (a static preview pane has no fold state to toggle against) rather than
  actually collapsing.

## [0.8.3] - 2026-07-27

### Added

- `/`-menu in the inline editor: typing `/` as the first character of a line opens a small
  searchable menu (filters as you keep typing, `↑`/`↓` navigates, `Enter` inserts, `Esc` closes the
  menu without leaving edit mode) with ready-to-insert blocks — `h1`/`h2`/`h3`, a code fence, a math
  block, a table, a checklist item, a quote, a divider, today's date, a tags line, and a YAML
  frontmatter block. `/` anywhere else on the line (a URL, a fraction) is still a plain character.
- `/`-menu commands are fully customizable via `[snippets.<trigger>]` in `config.toml` — each entry
  can add a new block or redefine an existing one (same trigger, case-insensitive). Supports
  `{{title}}`/`{{date}}` (same as note templates) and a `{{cursor}}` marker for where the cursor
  lands after insertion.
- `@` dropdown in the new-note title prompt (`a`): typing `@` after the title (or alone, with no
  title) opens a dropdown with `today`/`yesterday`/`tomorrow` (a computed date, no template) plus
  every available template — filters as you type, `Enter` creates the note and jumps straight to
  editing, skipping the normal "title → Enter → pick a template" flow.
- 9 new templates alongside the existing 3 (`default`/`daily`/`meeting`): `bug`, `spec`, `review`,
  `postmortem` (dev), `standup`, `retro`, `1on1`, `weekly` (productivity/meetings), and `brainstorm`
  (general) — generated automatically in `~/.config/shiki/templates/` on next launch, without
  touching any template you've already customized.
- The inline editor shows a placeholder ("Type '/' for quick blocks...") when the note is empty, so
  the `/`-menu is discoverable without reading the docs.

### Fixed

- The inline editor now wraps long lines to the panel's width (same as PREVIEW) instead of
  scrolling them off-screen horizontally — `tui-textarea` has no wrap support in any published
  version, so the editor's rendering is now computed by hand (the same wrap math is reused both to
  draw the text and to place the cursor, so the two can never disagree), while all real editing
  (insert/delete/undo/selection) still goes through `tui-textarea` unchanged.

## [0.8.2] - 2026-07-24

### Fixed

- The CLI's `find_note` now searches subfolders recursively (`all_notes_recursive`), not just the
  notebook's root — `shiki edit`/`shiki show` now find nested notes.
- `synthesize_frontmatter` now assigns the correct notebook name for notes with no YAML frontmatter
  that live several levels deep inside the notebook (it used to use the intermediate folder).
- `apply_pending_batch` reports the actual error message instead of a generic "already exists
  there?" when a move/copy fails.
- A potential `unwrap()` in `start_move_or_copy` replaced with `let Some(nb) = ... else`.
- `render_global_search` checks bounds before indexing `global_search_pool`, avoiding a panic if a
  reload happens between the search and the render.

### Changed

- 4 dead dependencies removed from `shiki-core`: `notify`, `pulldown-cmark`, `anyhow`, `uuid` (none
  were used anywhere in the source).
- `app.rs` split into 4 modules (`draw.rs`, `sync.rs`, `key_handlers.rs`, `app.rs`): went from 4057
  to 1508 lines. No behavior change, reorganization only.

## [0.8.1] - 2026-07-23

### Added

- Footer now shows a clickable "☕ Support" link (`buymeacoffee.com/sazarcode`) — opens in the
  default browser cross-platform via a new `shiki_core::browser::open_url`.
- Scripted, reproducible demo GIF (`scripts/demo-gif.sh`, recorded with VHS) covering global and
  in-notebook fuzzy search (with a real cross-notebook jump), tags, real multi-select with a batch
  delete, creating and moving folders, writing a full note from scratch in the inline editor, a
  git commit, and live theme switching — featured in the hero of the marketing site (playing on
  page load) and in a dedicated Demo section, plus `README.md`.
- Links modal (`L` in PREVIEW) — the selected note's outgoing `[[wikilinks]]` (resolved against
  every note in the notebook, any folder depth — not just its own directory) plus every other note
  that links back to it, with `Enter` jumping straight to either. `shiki_core::wikilinks` already
  had `extract`/`resolve` written but nothing called them; `resolve` is also fixed to search the
  whole notebook recursively instead of only a note's own directory.
- Deleting a note or folder now moves it to a trash directory (`~/.config/shiki/trash/`) instead
  of removing it permanently; leader+`u` restores the most recently deleted note/folder (or whole
  batch, from a Visual-mode delete) — one level of undo, not a full history.
- `a` (new note) now opens a template picker after the title — every `.md` file in
  `~/.config/shiki/templates/` plus a "blank" option — instead of always starting from an empty
  body. The chosen template's name is recorded in the note's own `template` frontmatter field.
- Footer's character count (NOTES/PREVIEW, a note selected) now also shows word count and an
  estimated reading time (200wpm).

### Changed

- Fresh installs now default to the `gruvbox-dark` theme instead of `catppuccin-mocha`.
- Delete confirmation prompts no longer say "this can't be undone" — it can now, via leader+`u`.

## [0.8.0] - 2026-07-23

### Added

- Notes-scope `v` enters real multi-select (`Mode::Visual` — declared long ago but never wired
  up): `j`/`k` extend a selection range, shown highlighted in the list and as `VISUAL (n
  selected)` in the footer. `d`/`m` then act on every selected item at once (delete, move);
  `y` copies the whole selection to a prompted target, leaving the originals in place.
- `d` (delete) and `m` (move) now work on folders, not just notes — a folder delete removes
  everything inside it (with confirmation); previously selecting a folder and pressing either key
  silently did nothing.
- `m`'s prompt is now `notebook/path/within/it`, prefilled with the current location — edit the
  trailing segments to move within the same notebook (missing folders are created automatically),
  or replace the first segment to move to a different notebook entirely. The target notebook must
  already exist (errors clearly otherwise — a notebook is a new git repo, so one is never silently
  created from a typo).
- 4 new `shiki-core` primitives backing all of the above: `copy_note_to`/`move_note_to` (rewriting
  a note's `frontmatter.notebook` when it actually crosses notebooks) and
  `copy_folder_to`/`move_folder_to` (recursive, preserving nested structure and empty subfolders),
  plus `delete_folder_at`. All error rather than silently overwriting if the destination already
  has something there. 7 new unit tests.

## [0.7.0] - 2026-07-23

### Added

- Tags modal (leader+`T`) is now real, two-level navigation instead of a read-only list: `j`/`k`
  browse tags, `Enter`/`l` drills into the notes carrying one, `Enter`/`l` there jumps straight to
  it, `h`/`Esc`/`Backspace` goes back a level.
- `git.remote_template` config option: auto-configures a notebook's remote on creation (plain
  name, not a pasted URL) from a template like `"git@git.example.com:notes/{notebook}.git"` —
  the remote still has to already exist on that server; this doesn't create one via any hosting
  provider's API. Doesn't push immediately (nothing to push yet on an empty notebook); the
  existing `auto_push`/`auto_sync` machinery picks it up naturally.
- Persistent, on-disk log history (`~/.config/shiki/shiki.log`) — the logs modal (leader+`l`) now
  survives restarts instead of resetting every session, and a new `x` (behind a confirmation)
  clears both the in-memory and on-disk history.
- `shiki theme create [--from <name>]`: scaffolds all 19 theme color slots into config.toml's
  `[theme.overrides]` at once, copied from a real palette, instead of hand-typing hex codes with
  no example to copy from.
- First unit tests in `shiki-core` (`git::tests`) and `shiki-config` (`config::tests`).

### Changed

- All 19 of a theme's color slots are now overridable in `[theme.overrides]`, not just 5
  (`bg`/`fg`/`accent`/`selection`/`border`) — `error`/`warning`/`success`/`tag`/`link`/`cursor`
  and 8 others had no override path at all before.
- Git remote URLs are redacted (`user:token@` → `***@`) before they ever reach a status message —
  closes a real exposure: a URL with embedded credentials (common for GitHub/GitLab personal
  access tokens) used to land in plaintext in the logs modal and clipboard, and would now also
  have been persisted to disk.

### Fixed

- The theme picker's `Enter` and `shiki theme set` no longer wipe custom color overrides when
  re-confirming/re-setting the theme that was already active with no actual change — previously
  they reset `[theme.overrides]` unconditionally on every confirm, silently discarding any
  hand-written custom colors even when nothing was actually being switched.

## [0.6.0] - 2026-07-23

### Added

- Notebook drawer (`leader+b`): a collapsible left-side sidebar listing every notebook's git
  status in color (dirty count, ahead/behind), separate from the always-visible NOTEBOOKS panel —
  `j`/`k`/`Enter` or a mouse click jumps to a notebook, `n`/`i` (or clicking the minimal "New"/
  "Import" buttons at the bottom) open the same new-notebook prompt that already detects a pasted
  git URL and clones instead of creating a plain notebook.
- Per-note coloring in NOTES: each note's title is tinted by its actual git status (new → green,
  modified/renamed → the warning color, deleted → the error color) instead of only being visible
  as an aggregate count in the footer — `shiki_core::git::file_statuses`.
- A spinner (`⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`) in the footer while a sync/push/pull is running in the background,
  replacing the git-status segment for the duration — visible feedback that something's actually
  happening on a slow network call instead of the UI just looking idle.
- First unit tests in `shiki-tui` (`panel_drawer::tests`), covering the drawer's mouse
  hit-testing math — caught a real off-by-one in the button row's coordinates before it shipped.

### Changed

- `sync`/`push`/`pull`/`pull all` now run on a background thread (the same `std::thread` + `mpsc`
  pattern already used by the in-TUI self-updater) instead of blocking the render loop for the
  duration of the git/network call. Only one operation runs at a time; a second request while one
  is in flight is reported and dropped rather than queued. Verified live against a real local
  bare-repo remote (successful push) and an unreachable one (commit succeeds, push fails cleanly,
  state refreshes correctly) — the UI never freezes in either case.

## [0.5.1] - 2026-07-23

### Added

- `scripts/benchmark.sh`: an automated, transparent CPU/RAM/responsiveness benchmark that drives
  the real release binary headlessly via tmux across seven scenarios, from an empty notebook up to
  100,000 notes in one folder, 200 levels of nested folders, and a single 300,000-line note —
  samples real `/proc/<pid>/stat`/`status` numbers (CPU ticks, VmRSS, wall-clock time to first
  rendered frame) rather than estimating anything, so it doubles as a freeze/hang check.

### Changed

- PREVIEW's note view and folder-peek now cache their formatted output (`App::note_preview_cache`/
  `folder_preview_cache`) instead of re-formatting on every ~100ms draw tick, and borrow rather than
  clone that cached text into the `Paragraph` (`render::borrow_lines`). Previously, a selected
  note's entire body was reformatted via `markdown_to_lines` on every redraw regardless of size,
  and a selected-but-not-entered folder re-listed the directory and re-parsed every note's
  frontmatter on every redraw regardless of folder size — both scaled with content size at ~10Hz
  whether or not anything had actually changed. Verified via `scripts/benchmark.sh`'s aggressive
  scenarios: a 100,000-note folder now costs ~4.7% idle CPU (found via the same benchmark to be in
  the double digits before formatted-output caching was added) and a 300,000-line note ~9.9%, both
  with a sub-second first frame and zero measured RSS drift.

## [0.5.0] - 2026-07-23

### Added

- Notes-scope `f` creates a new (empty) subfolder at the current breadcrumb depth — previously
  folders could only be navigated, never created from the TUI; the only way to get one was to
  already have it on disk (an imported repo, or made outside shiki entirely).

## [0.4.2] - 2026-07-23

### Added

- In-TUI self-update (leader+`U`): checks GitHub Releases for a newer version without downloading
  anything, shows "Update available: vX.Y.Z → vA.B.C" if one exists, and on `enter` downloads,
  verifies (against GitHub's own per-asset sha256 digest), and installs it in place of the running
  binary — then automatically relaunches into it, no manual restart needed. Runs on a background
  thread so the TUI never freezes on the network call. Verified live end-to-end against the real
  repo: detects an available update, declines to re-flag when already current, and a full
  download → verify → install → relaunch round trip that lands on the new version's footer.

### Security

- `git2` bumped 0.19 → 0.21, closing 3 `cargo audit` "unsound" advisories
  (`Remote::list()`/`BlameHunk` signature/`Buf` dereference UB) — shiki's code never called any of
  the affected APIs, but they showed up in every audit regardless while pinned to 0.19.
  `Commit::summary()`/`Reference::shorthand()`/`Reference::name()`/`Remote::url()` all changed from
  `Option`-returning to `Result`-returning between these versions; every call site in `git.rs` was
  updated to match. `ssh`/`https` are now explicit features (git2 0.21's `default-features` became
  empty, whereas 0.19 defaulted to them) — without this, SSH remotes and `Cred::credential_helper`
  would've silently stopped working. Verified live: full push → remote commit → pull-into-fresh-
  notebook → note-history round trip against a local bare repo. `cargo audit` is down to 4
  warnings, all transitive via `syntect`/`ratatui` and not fixable from shiki's own `Cargo.toml`.
- `.github/workflows/ci.yml` now declares `permissions: contents: read` explicitly instead of
  inheriting the repo's default token permissions — it only builds/lints, never needs write access.

## [0.4.1] - 2026-07-23

### Added

- `shiki-core`/`shiki-config`/`shiki-tui`/`shiki-cli` are now published to
  [crates.io](https://crates.io/crates/shiki-cli) — `CARGO_REGISTRY_TOKEN` is configured, so
  `cargo install shiki-cli` works directly, no `--git`/`--path` needed. This is the release that
  verifies the `publish-crates` job actually publishes for real (previous tags skipped it since the
  secret wasn't set yet).

## [0.4.0] - 2026-07-22

### Added

- Automated release packaging: `.github/workflows/ci.yml` runs fmt/clippy/build on a Linux +
  Windows + macOS matrix on every push/PR; `.github/workflows/release.yml` builds release binaries
  for all four platform targets on every `v*` tag, publishes them (with checksums) as a GitHub
  Release, auto-updates the AUR (`packaging/aur/PKGBUILD`, `shiki-bin`) and
  Scoop (`packaging/scoop/shiki.json`) manifests with the new version/hashes, and (behind
  `CARGO_REGISTRY_TOKEN`/`AUR_SSH_PRIVATE_KEY` secrets, not yet configured) publishes to crates.io
  and pushes to the real AUR git repo.
- Installable via `yay`/`paru` (`shiki-bin`, once published to the AUR — requires a one-time
  manual AUR account/SSH key setup that only the repo owner can do), `scoop` (direct manifest URL,
  no bucket needed), a prebuilt binary from GitHub Releases, or `cargo install --path shiki-cli`
  from source — see the README's expanded Install section.

### Changed

- `git2` now builds with `vendored-libgit2`/`vendored-openssl`, statically linking libgit2/OpenSSL
  instead of depending on whatever (if anything) is installed on the system — required for
  reliable Windows builds (no system libgit2 there) and makes Linux/macOS builds portable too.
- Workspace path-dependencies (`shiki-core`, `shiki-config`, `shiki-tui`) now carry an explicit
  `version` alongside `path`, required for `cargo package`/`cargo publish` to succeed (previously
  failed with "dependency does not specify a version").

## [0.3.0] - 2026-07-22

### Changed

- Footer status messages now clear themselves after 2 seconds instead of sitting there until the
  next action happens to overwrite them, and are truncated to whatever footer space is actually
  left instead of overflowing. Nothing is lost either way — every message is still recorded in
  full in the logs modal (leader+`l`) regardless of how briefly or how much of it the footer shows.
- A bit more padding around the right-aligned `? help  vX.Y.Z` in the footer, so it doesn't sit
  flush against the terminal edge or the rest of the footer content.

## [0.2.0] - 2026-07-22

### Added

- Note version history (PREVIEW-scope `H`): every commit that changed the specific note being
  read, newest first — real git history, not a separate versioning system. `Enter` views a
  revision's full content, `r` reverts to it (behind a confirmation). A revert doesn't commit by
  itself; it becomes a normal pending change picked up by `s`/`u`/`auto_sync` like any other edit.
  The footer shows the count while reading a note (`{n} changes`).
- `D` (notes-scope) toggles each note's date next to its title in the NOTES list, off by default.
- The 3-panel layout is now responsive to terminal size instead of one fixed arrangement: wide
  terminals keep the original side-by-side columns; narrow-but-tall or square terminals stack the
  same panels vertically instead (still full-width, just not side-by-side); very small terminals
  show only the focused panel, full screen, with no collapsed siblings. Navigation (`hjkl`/`tab`)
  works identically at every size. Verified by resizing an actual terminal from 200×50 down to
  20×8 with no crash or broken rendering at any point.
- Footer now shows which editor mode is active — the resolved favorite editor's name (e.g. `nvim`)
  when `general.use_favorite_editor` is on, `native` (the built-in inline editor) when it's off —
  plus a new leader+`e` shortcut to toggle it on/off and persist the change immediately, instead of
  hand-editing config.toml.
- `shiki doctor`: an environment health check (config validity, data/templates dirs, `git`/`gh`
  on `$PATH`, terminal truecolor support, configured editor, notebook/remote summary). Works even
  when `config.toml` is malformed — unlike every other command, it diagnoses that instead of
  failing outright.
- `README.md` and `LICENSE` (MIT) — install (`cargo install --path shiki-cli`), update, and
  verify (`shiki --version`, `shiki doctor`) instructions for installing from a clone, since this
  isn't published to crates.io yet. Every crate's `Cargo.toml` now also carries `repository`
  (previously only set at the workspace level but never actually inherited by any crate),
  `keywords`, `categories`, and a `readme` pointing at it.
- `auto_sync`: a notebook can sync itself (commit, + push if `auto_push`) automatically every
  `auto_sync_every` note changes, instead of only on manual `s`. Push failures (no internet, auth,
  etc.) never block — the commit already happened locally, and the next attempt just retries.
- `u`: commits and always pushes, regardless of `auto_push`/`auto_sync` — the explicit "sync right
  now" override.
- Which-key (`?`) is now a near-full-screen searchable list instead of a small centered popup: type
  to filter by key/action/scope, `↑`/`↓`/`PageUp`/`PageDown`/`Home`/`End` to move the selection,
  `Enter` runs the highlighted action immediately — doubles as a fast command palette.

### Changed

- Selecting a folder (not a note) in NOTES now previews what's actually inside it in PREVIEW
  (subfolders, then notes, or "Empty folder.") instead of a static "press enter to open this
  folder" hint — same spirit as selecting a note already showing its content.
- Collapsed (out-of-focus) panels are now 1 column wide instead of 3 — just the border line,
  since that's already enough to show there's a collapsed panel there.
- Status bar footer redesigned: no background fill, no "NORMAL" mode label (only INSERT/EDIT/
  VISUAL are shown), no theme name. Shows contextual metadata instead (character count of the note
  being read, or note count while browsing notebooks), the current git branch with a dirty/needs-
  pull indicator, and groups `? help` with the version on the right.
- Notebook sync is smarter and per-notebook: commit messages are now auto-built from the diff
  (e.g. "shiki: 2 updated, 1 added") instead of a fixed generic message, so nothing needs to be
  typed by hand. `auto_push`/`auto_sync`/`auto_sync_every` can be overridden per notebook under
  `[notebooks.<name>]`, falling back to the global `[git]` defaults.
- Footer git status now shows actual counts instead of a bare marker: `+N` uncommitted files,
  `↑N` commits not yet pushed, `↓N` commits not yet pulled in — all three at once if applicable
  (e.g. a diverged branch), instead of just one dirty/clean indicator.
- The note-preview title no longer shows a `[j/k scroll]` hint (redundant once scrolling — and
  now `PageUp`/`PageDown`/`Home`/`End` — is the obvious way to move around); shows the note's date
  in a muted tone instead.

### Fixed

- Every theme's `selection` color was defined but never actually rendered anywhere — every list
  (notebooks, notes, tree, logs, global search, theme picker, which-key) only bold-colored the
  selected row's text, with no highlighted background band, making every theme look flatter/less
  faithful than it should. Selection now gets a real background highlight in each theme's own
  `selection` color.
- Notebook-level git shortcuts (`s` sync, `u` push, `p`/`P` pull, `R` set remote) previously only
  worked while the NOTEBOOKS panel had focus — pressing `u` while reading a note in PREVIEW did
  nothing at all, with no error or explanation. They now work from any panel, since they act on the
  selected notebook, not the focused panel.
- `push` failed with "src refspec 'refs/heads/main' does not match any existing object" on any
  notebook whose real branch isn't the globally configured one (e.g. `master`, via `pull`'s
  branch-fallback) — it now pushes whatever branch `HEAD` actually points at instead of a fixed
  configured name.
- `push` reported success even when a rejection only surfaced through the remote's per-ref status
  (e.g. a rejecting server-side hook) rather than as an outright transport error — now verified via
  `push_update_reference` and turned into a real, reported error.
- `u` used to push only, without committing first — repeatedly pressing it on a notebook with
  uncommitted notes reported "pushed" every time while the dirty count never moved, since nothing
  had actually been committed. `u` now commits (same as `s`) and always pushes; every step (commit
  outcome, then push outcome including confirmation) is reported explicitly instead of a terse
  "pushed".
- `PageUp`/`PageDown`/`Home`/`End` didn't work anywhere in the app — not while reading a note in
  PREVIEW, and not in the which-key popup, logs, global search, or tree view. They now work
  everywhere: a bigger jump (10 at a time) or first/last, using the same list or scroll each modal
  already navigates with `j`/`k`.
- Which-key (`?`) had no scrolling at all — content that didn't fit the small centered popup was
  silently clipped with no way to see the rest, and any keypress just closed it (so it couldn't be
  typed into either).

## [0.1.0] - 2026-07-22

Initial release.

### Added

- Three-pane TUI (Notebooks / Notes / Preview), Yazi-inspired: collapsing Miller-columns layout,
  modal navigation (`hjkl`/arrows, `tab`, leader key), no exterior padding.
- Notes are plain Markdown with YAML frontmatter; notebooks are directories, each its own git
  repo, nestable in folders to any depth (like `nb`).
- Frontmatter is optional on read: a `.md` file with no (or malformed) frontmatter — from `nb`, an
  imported repo, or a manual edit — still shows up, with title/date synthesized instead of being
  skipped.
- Config-driven keybindings, scoped by focus (`[keybindings.global/notebooks/notes/preview]` in
  `config.toml`), with a leader key for actions that aren't tied to one panel.
- Six built-in themes (catppuccin, tokyo-night, gruvbox, nord, solarized, and a terminal-native
  default that inherits the terminal's own colors) with a live-preview picker modal (leader+`c`).
- Nerd Font icon set throughout the UI.
- Per-notebook git integration: sync (commit + optional push), pull (fast-forward only, safe
  against local commits), pull-all, and set-remote — plus a fast path where pasting a git URL as
  the new-notebook name clones and imports it in one step.
- Robust git authentication (SSH agent or the system's own credential store, so it reuses
  whatever `git`/`gh` already have cached) and automatic fallback to the remote's actual default
  branch when it isn't the one configured.
- Global fuzzy search across every notebook (leader+`g`) and in-notebook fuzzy jump (`/`).
- Tags panel, daily notes, moving a note between notebooks, cycling sort order.
- Notebook tree view (`T`): every folder and note in a notebook, fully expanded in one overview,
  with jump-to-note.
- Logs modal (leader+`l`): a scrollback of every status-bar message (so errors aren't lost the
  instant the next one overwrites the status bar), with a clipboard-copy shortcut.
- Inline editor (inside the TUI) and external-editor integration (`$EDITOR`, or the OS-detected
  favorite editor).
- CLI commands alongside the TUI: `new`, `list`, `edit`, `show`, `search`, `daily`, `sync`,
  `config`, `notebook`, `theme`.
- App version shown in the status bar footer.
