# shiki (私記 / しき)

> **Personal notes, private log.**
> TUI note-taking app in Rust — fast, configurable, with Git sync,
> inline and external editor, themes, and Yazi-style navigation.

---

## Motivation

I couldn't find any terminal note-taking tool that covered **everything** I wanted:

- Modern, responsive TUI
- Notebooks as folders (`nb`-like)
- Integrated Git sync (no external scripts)
- Inline **and** external editor (nvim) — usable interchangeably
- Markdown with frontmatter, tags, wikilinks
- Popular themes (Catppuccin, Tokyo Night, Gruvbox, Nord, Solarized…)
- Customizable keybindings (vi-mode)
- Fast fuzzy search
- Daily notes with templates
- CLI + TUI: quick commands without opening the interface
- The whole experience configurable via TOML
- Built in **Rust** — fast, reliable, a single binary

So **shiki** (私記) was born: "personal notes" or "private log" in Japanese.
A single binary that covers all of this, from the start, no phases.

---

## Tech stack

| Category | Crate |
|---|---|
| **TUI framework** | `ratatui` 0.30 + `crossterm` |
| **Git bindings** | `git2` |
| **Markdown parsing** | `comrak` |
| **Syntax highlighting** | `syntect` (note preview) |
| **Inline editor** | `ratatui-textarea` 0.9 |
| **Fuzzy search** | `nucleo-matcher` (same as Helix) |
| **Config / themes** | `serde` + `toml` |
| **CLI parsing** | `clap` v4 |
| **Dates** | `chrono` |
| **Frontmatter** | `serde_yaml` |
| **Logging** | `tracing` + `tracing-subscriber` |
| **Wikilinks** | regex + `pulldown-cmark` |

---

## Architecture

Workspace with 4 crates:

```
shiki/
├── Cargo.toml                     # workspace root
├── IDEA.md                        # this document
│
├── shiki-core/                    # pure logic (no TUI)
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── notebook.rs            # Notebook struct, notebook CRUD
│       ├── note.rs                # Note struct, frontmatter, body
│       ├── search.rs              # fuzzy search engine (nucleo-matcher)
│       ├── git.rs                 # git2: init, commit, push, pull, status
│       ├── templates.rs           # template system
│       ├── daily.rs               # daily notes: create by date
│       ├── tags.rs                # tag indexing
│       └── wikilinks.rs           # parse [[links]] and resolve them
│
├── shiki-config/                  # TOML config parsing + themes
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── config.rs              # Config struct, load/save
│       ├── theme.rs               # Theme struct, palettes
│       └── themes/
│           ├── mod.rs
│           ├── catppuccin.rs      # mocha
│           ├── tokyo_night.rs     # night
│           ├── gruvbox.rs         # dark, light + hard/soft variants
│           ├── nord.rs
│           ├── solarized.rs       # dark
│           ├── dracula.rs
│           ├── one_dark.rs
│           ├── monokai.rs
│           ├── lol.rs             # LoL (Jinx), LoL (Teemo), LoL (Ahri)
│           ├── games.rs           # Pokémon, Zelda, Portal, Mario, Overwatch, Halo, Stardew
│           └── hacker.rs          # Matrix, Cyberpunk 2077, Arasaka, Tron, Doom, ...
│
├── shiki-tui/                     # the interface
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── app.rs                 # App state, event loop
│       ├── layout.rs              # panel layout
│       ├── panel_notebooks.rs     # left panel
│       ├── panel_notes.rs         # center panel
│       ├── panel_preview.rs       # right panel (rendered markdown)
│       ├── panel_tags.rs          # tag filter
│       ├── editor.rs              # inline editor (ratatui-textarea)
│       ├── status_bar.rs          # bottom status bar
│       ├── which.rs               # keybindings popup + command palette (like Yazi)
│       ├── confirm.rs             # confirmation dialog
│       ├── input.rs               # simple text input
│       ├── keybindings.rs         # configurable key map
│       └── render.rs              # render helpers
│
└── shiki-cli/                     # binary entrypoint
    ├── Cargo.toml
    └── src/
        ├── main.rs                # entrypoint: clap CLI + TUI launch
        ├── commands/
        │   ├── mod.rs
        │   ├── new.rs             # shiki new <title>
        │   ├── list.rs            # shiki list [notebook]
        │   ├── edit.rs            # shiki edit <note>
        │   ├── show.rs            # shiki show <note>
        │   ├── search.rs          # shiki search <query>
        │   ├── daily.rs           # shiki daily
        │   ├── sync.rs            # shiki sync [notebook]
        │   ├── config.rs          # shiki config (show/edit path)
        │   └── notebook.rs        # shiki notebook (create/list/rename)
        └── tui.rs                 # launch TUI from CLI
```

---

## TUI behavior

### Layout (3 panels, Yazi-inspired)

```
┌──────────────┬───────────────────────────────────────┬─────────────────────────────┐
│  NOTEBOOKS   │  NOTES                                │  PREVIEW                    │
│              │                                       │                             │
│  > personal  │  > 2026-07-22-daily                   │  # 2026-07-22 Daily         │
│    work      │    meeting-q3-planning                │                             │
│    projects  │    rust-ideas                         │  ## Tasks                   │
│              │    shiki-todo-list                    │  - [ ] Review PR            │
│  [1/3]       │    book-notes-atomic-habits           │  - [ ] Write docs           │
│              │                                       │                             │
│              │  20 notes  |  [/] to search           │                             │
├──────────────┴───────────────────────────────────────┴─────────────────────────────┤
│  NORMAL  │  personal  │  synced ✓  │  ? for help                                  │
└────────────────────────────────────────────────────────────────────────────────────┘
```

Panels behind the current focus collapse to a thin strip (Miller-columns style, like
Yazi): browsing NOTEBOOKS shows all three panels at their normal width; moving into
NOTES collapses NOTEBOOKS down; moving into PREVIEW collapses both NOTEBOOKS and NOTES
so the note has (almost) the full width to read comfortably.

This layout is responsive to the terminal's actual size, not just one fixed arrangement:

- **Wide** (≥70 columns): the 3-column layout above.
- **Narrow but tall, or square** (46–70 columns wide): the same panels, same
  focused/collapsed proportions, just stacked top-to-bottom instead of side-by-side — a
  portrait window or a many-way terminal split still gets a usable full-width panel
  instead of three unreadably thin columns.
- **Very small** (<46 columns or <14 rows): only the focused panel is shown, full screen —
  no collapsed siblings at all. `h`/`l`/`tab` still move between panels exactly as always;
  at this size that just means switching which one is on screen, one at a time.

### Modes (vi-like)

| Mode | Description |
|---|---|
| `NORMAL` | Navigation, single-key shortcuts |
| `INSERT` | Typing in search / input |
| `EDIT` | Inline editor active (ratatui-textarea) |
| `VISUAL` | Multi-note selection |

### Keybindings: segmented by focus

Keybindings aren't one flat list — they're scoped to *what's focused*, so the
same physical key can mean something different (but locally sensible) in
each panel. Navigation is hardcoded (not configurable, since it behaves the
same everywhere); everything else lives in its own editable `config.toml`
table: `[keybindings.global]` (needs the leader key first),
`[keybindings.notebooks]`, `[keybindings.notes]`, `[keybindings.preview]`.

#### Navigation (hardcoded, works everywhere)

| Key | Action |
|---|---|
| `j` / `k` / `↓` / `↑` | Navigate lists (down / up); scrolls the note while PREVIEW is focused |
| `PageDown` / `PageUp` | Jump 10 at a time — same lists/scroll as `j`/`k`, just a bigger step |
| `Home` / `End` | Jump to the first/last notebook or note, or the top/bottom of the note in PREVIEW |
| `l` / `→` / `enter` | Go one level deeper (Yazi-style): NOTEBOOKS → NOTES → PREVIEW |
| `h` / `←` | Go back one level (Yazi-style) |
| `tab` | Cycle focus between panels |
| `?` | Which-key — near-full-screen list of every binding, doubling as a command palette: type to filter (by key, action, or scope) — once the query is non-empty, it also fuzzy-matches notes across every notebook (title/body/notebook name) and lists up to 8 under a "notes" section — `↑`/`↓`/`PageUp`/`PageDown`/`Home`/`End` move the selection, `enter` runs the highlighted action or jumps straight to the highlighted note, `Esc` just closes |
| `q` | Quit |
| `Esc` | Back to NORMAL / close popup / cancel leader |

`PageUp`/`PageDown`/`Home`/`End` also work inside every scrollable modal (which-key, logs, global
search, tree view) using the same list/selection they already navigate with `j`/`k`.

#### `[keybindings.global]` — press `leader` (default `space`), then:

| Key | Action |
|---|---|
| `c` | Pick a theme — modal, live preview while browsing, Enter confirms; the System group's `auto` row follows the terminal's live light/dark scheme |
| `g` | Search all notes (title + body, every notebook) — modal, Enter/click to jump |
| `T` | Tags panel — `j`/`k` browse tags, `Enter`/`l` drills into the notes carrying one, `Enter`/`l` there jumps to it, `h`/`Esc` goes back a level |
| `l` | Logs — persistent scrollback of every status-bar message (survives restarts, `~/.config/shiki/shiki.log`), including errors that already scrolled past; `j`/`k` scroll, `y`/`c` copies the whole log to the clipboard (OSC 52), `x` clears all logs (confirmation required), `Esc`/`q` closes |
| `b` | Notebook drawer — left-side sidebar, every notebook's git status in color (dirty/ahead/behind); `j`/`k` or click a row to jump to it, `n`/click "New" to create a notebook, `i`/click "Import" to clone from a pasted URL, `Esc`/`b` again closes |
| `e` | Toggle `general.use_favorite_editor` on/off and persist it immediately — no need to hand-edit config.toml. The footer always shows which mode is active: the resolved editor name (e.g. `nvim`) when on, `native` (the built-in inline editor) when off |
| `p` | Scratchpad — open an in-memory editor; `Ctrl+S` saves its contents through the new-note title/template flow, while `Esc` discards it |
| `B` | Links — the same modal as PREVIEW's `L` (outgoing wikilinks / backlinks / unlinked mentions for the selected note), reachable from any panel without focusing PREVIEW first |
| `t` | Tasks — every `- [ ]` checkbox task across every notebook in one flat list, pending-only by default (persisted default: `general.tasks_show_done_default`), sorted by urgency (overdue → due today → future → undated); every row carries its own muted location (`notebook/folders…/note title`) so where a task lives is always visible, even mid-scroll. `Enter`/`space` toggles the task directly in its source file (a normal note edit — flows through auto-sync like any other change) and updates the row in place so it can be immediately un-toggled; `l`/`o` jumps to the note; `a` also shows completed tasks. An optional `@due(YYYY-MM-DD)` tag anywhere in the task text renders the date next to it: overdue in the theme's error color, due today in warning, future in muted. Relative specs — `@due(tomorrow)`, `@due(+3d)`, `@due(+2w)`, `@due(fri)` — are pinned to the real date the moment the note is saved (inline or external editor), since they're relative to the day they were written. An optional `@every(<spec>)` tag (`day`/`daily`, `week`/`weekly`, `month`/`monthly`, `year`/`yearly`, or `Nd`/`Nw`/`Nm`) marks a task as recurring — completing it (not un-completing) inserts its next occurrence right below it, unchecked, with `@due` advanced by that interval from the existing due date (or from today if it had none); a repeat icon plus the raw spec shows next to the task text. Also scriptable as `shiki tasks` (see CLI commands) |
| `q` | Query — Dataview-style filter/sort over frontmatter across every notebook, live-editable: type the DSL at the top (e.g. `where status = pending sort due asc`), matching notes render as a table below; `↑`/`↓`/`PageUp`/`PageDown`/`Home`/`End` move the selection (deliberately no `j`/`k` — those stay typeable into the query), `Enter` jumps to the note, `Esc` closes. Same engine as `shiki query`; DSL strings can also be saved by name under `[queries]` and run with `shiki query --saved <name>` (see CLI commands) |
| `P` | Publish the selected notebook to a themed PDF via `pretty-pdf` (external binary, auto-fetched on first use — see CLI commands), written to `{data_dir}/exports/{notebook}.pdf`, then opened. Same rendering `shiki publish` uses; the theme comes from `export.pdf_theme`, cyclable in Settings → EXPORT |
| `x` | Export the selected notebook to HTML/Markdown — prompts for the output path (prefilled with `{data_dir}/exports/{notebook}.html`); same bundling `shiki export` does (see CLI commands) |
| `U` | Check for updates — modal; checks GitHub Releases in the background (never blocks the UI), shows "update available" if there's a newer version, and `Enter` downloads, verifies (against GitHub's own per-asset checksum), installs, and automatically relaunches into it |
| `u` | Undo the last delete — restores the most recently deleted note/folder (or whole batch, from a Visual-mode delete) from the trash (`~/.config/shiki/trash/`) back to exactly where it came from. A single level of undo, not a full history: only the *most recent* delete is restorable this way; an older one is still on disk in the trash, just no longer reachable from here. With nothing to undo, reports that instead of doing anything |
| `s` | Settings — near-full-screen, paged by tab (`←`/`→` switches GENERAL/THEME/GIT/EDITOR/EXPORT/NOTEBOOKS/SNIPPETS, `j`/`k` moves within one). Doesn't repeat the keybindings tables — `?` (which-key) already covers those live. Every tab is editable with `Enter`: GENERAL/GIT booleans (`use_favorite_editor`, `auto_commit`/`auto_push`/`sign_commits`/`auto_sync`) toggle in place and save immediately; every other GENERAL/GIT field opens a prompt prefilled with its current value; THEME's `name` opens the theme picker (live preview, same as leader+`c`) and `overrides` stays informational; EDITOR is a mix of plain boolean toggles for the native note editor's UX plus one text field
(`spellcheck_lang`, which opens a prefilled prompt like GENERAL's text rows — see `[editor]` below); EXPORT is `pdf_theme` (cycling through `pretty-pdf`'s 17 built-in themes — the default `shiki publish`/leader+`P` fall back to), `export_dir` (a text prompt showing where PDFs land, resolved against the app's data dir when empty), and `ask_export_path` (a plain in-place toggle); NOTEBOOKS lists every notebook's actual git remote (redacted) and drills into one to edit its remote plus its `auto_push`/`auto_sync`/`auto_sync_every` overrides (booleans cycle inherit → true → false → inherit); SNIPPETS supports `a` (new snippet) and `d` (delete, with confirmation), and drilling into one edits its `label` and its full multi-line `body` through the same inline editor a note's own body uses. `i`/`E` still jump straight to editing `config.toml` itself for anything not covered above (inline or externally, same convention as editing a note); on save, the config is re-read, re-applied, and takes effect immediately (no restart) — an invalid edit is reported and neither written nor applied, keeping the previous config running. `h`/`Esc`/`Backspace` backs out of a drilled-into notebook/snippet a level; `Esc`/`q` at the top level closes |
| `z` | Zen mode — forces the full-screen single-panel layout (the same one a very small terminal already falls into) regardless of actual terminal size, hiding NOTEBOOKS/NOTES so only the focused panel shows. A true toggle, same `leader z` both enters and exits it; purely a view state, not persisted to `config.toml` |

#### `[keybindings.notebooks]` — active while NOTEBOOKS is focused

| Key | Action |
|---|---|
| `a` | New notebook — opens a "where from?" menu first: Local / GitHub / GitLab / Generic Git URL / SSH. **Local** asks for a name, same as before (a pasted git URL/path there still works too, as a fallback). **GitHub**/**GitLab** only ask for `owner/repo` — shiki builds the full URL, derives the notebook's name from the repo, sets the remote, and pulls immediately, no separate name question. **Generic Git URL** takes a full URL (`https://`, `git@host:...`, `ssh://`, `git://`) or a local path (`/abs/path`, `~/docs`, `./relative`, adopted as-is — name from the last path segment, asks to `git init` first if it isn't already a repo). **SSH** takes `host:path` or `user@host:path` (`git@` assumed if no user given), warning (non-blocking) if no SSH key/agent is detected. A failed attempt on any of these reopens the same prompt prefilled with what was typed instead of losing it |
| `r` | Rename notebook |
| `d` | Delete notebook (with confirmation) |
| `s` | Git sync — commit (message auto-built from the diff, naming files directly for a small change, e.g. "shiki: added (First note.md)"), + push if the resolved policy's `auto_push` is on |
| `u` | Sync and always push, regardless of `auto_push`/`auto_sync` — the explicit "do it now" override |
| `p` | Git pull (fetch + fast-forward merge from the configured remote) |
| `P` | Git pull for every notebook that has a remote configured |
| `R` | Set the notebook's git remote (URL or local path) |
| `G` | Git dashboard — branches, recent log and working-tree diff of the selected notebook |
| `Ctrl+C` | Cancel whatever git operation (`s`/`u`/`p`/`P`, an auto-pull, or a new-notebook clone) is currently showing in the footer spinner — only intercepted while one is actually running |

The footer spinner shown while any of these run in the background also displays elapsed seconds
(`⠙ syncing 'notebook' (34s)…`), so a large clone/pull reads as "still working" instead of
looking indistinguishable from a hang. `Ctrl+C` doesn't force-kill the underlying network call —
that can't be done safely mid-flight — it just stops waiting for it and frees the "only one op at a
time" slot immediately; the abandoned attempt may still finish quietly on disk, with its result
simply discarded.

Beyond manual `s`, a notebook can sync **itself** in the background: `[git] auto_sync = true` (off by
default) syncs automatically every `auto_sync_every` note changes (new/edited/renamed/deleted/moved),
not just on manual `s`. Since not every notebook should behave the same way — a private work repo
you always want pushed vs. a scratch notebook with no remote at all — `auto_push`, `auto_sync`, and
`auto_sync_every` can all be overridden per notebook under `[notebooks.<name>]` in `config.toml`,
falling back to the global `[git]` values for anything left unset. A failed push (no internet, auth,
etc.) never blocks or loses anything — the commit already happened locally either way, and the next
sync attempt (manual or automatic) just tries the push again.

The other direction — pulling — can also happen automatically: `[general] auto_pull_on_switch =
true` (off by default) pulls a notebook the first time it's selected each session, provided it has
a remote configured. Silent when there's nothing to do (no remote, already pulled this session,
something else already syncing) — only a real pull attempt shows up in the footer, same as manual
`p`.

#### Merge conflicts (the resolver modal)

A pull that can't fast-forward (both sides diverged) leaves the notebook mid-merge and **opens the
conflict resolver automatically** — one file per row, real side-by-side OURS/THEIRS diffs loaded
from libgit2 when you press `enter` on one. Per file: `o` keeps ours, `t` keeps theirs, `i` opens
the conflicted file in the normal inline editor (markers and all — removing them and saving stages
the result as that file's resolution), `e` stages the file as-is on disk (for edits made externally).
`a` aborts the whole merge. Resolving the last file asks "all conflicts resolved — commit this
merge?" (`y` commits with a `shiki: merge <branch>` message). Closing the modal with `Esc` resolves
and aborts nothing — it stays mid-merge, note editing is blocked while so (saving through the normal
path would happily commit markers as content), and pressing `p` again on that notebook reopens the
resolver instead of attempting a second pull.

#### `[keybindings.notes]` — active while NOTES is focused

| Key | Action |
|---|---|
| `a` | New note (empty title stamps today's date). After the title, a template picker opens — every `.md` file in `~/.config/shiki/templates/` plus a "blank" option; `j`/`k` browse, `Enter` picks one and jumps straight to editing (`{{title}}`/`{{date}}`/`{{time}}`/`{{notebook}}` already substituted, and a `{{cursor}}` marker — never saved to disk — leaves the cursor exactly where it was in the template instead of at the top), `Esc`/`q` cancels the note entirely. Typing `@` anywhere in the title prompt (with or without a title before it) opens a quick dropdown instead — `today`/`yesterday`/`tomorrow` (a computed date, no template) plus every available template, fuzzy-filtered as you keep typing; `Enter` creates the note and jumps straight to editing, skipping the title→Enter→pick-a-template two-step entirely |
| `f` | New folder — empty name cancels rather than creating something unnamed. Created at the current breadcrumb depth, so it can be nested arbitrarily by descending first |
| `r` | Rename note. When other notes still link to this one, a confirm appears first: `y` renames **and** rewrites every inbound `[[wikilink]]` (across every notebook — old title and old filename slug both match case-insensitively; `|display` aliases and `#heading`/`^block` suffixes are preserved verbatim, fenced code is skipped), `n` renames without touching any link (frontmatter `aliases:` can rescue stragglers later — see the note-format section below), `Esc` cancels outright. With zero backlinks it renames directly, no dialog |
| `d` | Delete the selected note *or* folder (with confirmation) — a folder deletes everything inside it too. In `v` select mode, deletes every selected item at once. Moved to the trash rather than permanently removed, so leader+`u` can undo it |
| `i` | Edit inline (or the OS favorite editor if `general.use_favorite_editor`) |
| `E` | Edit externally ($EDITOR) |
| `/` | Fuzzy-jump to a note by title anywhere in the current notebook (any folder depth) |
| `t` | New/open today's daily note. On first creation each day (and only if `general.daily_agenda` is on, the default), a "## Due today" section is appended after the template with every pending task due today or overdue, across every notebook — plain bullets with a `[[wikilink]]` back to each task's source note (deliberately not checkbox copies, which would double-count in the tasks view). Reopening later never re-injects or duplicates it |
| `m` | Move the selected note *or* folder — prompts for a `notebook/path/within/it` target, prefilled with the current one; edit the trailing segments to move within the same notebook (missing folders are created), or replace the first segment to move to a different (existing) notebook. In `v` select mode, moves every selected item at once |
| `o` | Cycle sort order (filename / title A-Z / date newest-first) |
| `T` | Tree view — every folder and note in the notebook, fully expanded, in one scrollable overview; `j`/`k` move, `enter`/`l` jumps straight to the selected note, `esc`/`q` closes |
| `D` | Toggle each note's date next to its title in the list (off by default) |
| `v` | Select mode (`Mode::Visual`) — anchors a multi-select range at the current item; `j`/`k` extend/shrink it, `v`/`Esc` cancels. `d`/`m` (above) act on the whole range instead of one item |
| `y` | Select-mode only: copies every selected note/folder to a prompted target (same `notebook/path` syntax as `m`), leaving the originals in place |
| `M` | Metadata editor — the selected note's tags plus every custom frontmatter field (`status`, `priority`, `due`, or anything else), add/edit/delete in place without leaving the TUI. Also on PREVIEW scope |

#### `[keybindings.preview]` — active while PREVIEW is focused

| Key | Action |
|---|---|
| `i` | Edit inline (or the OS favorite editor if `general.use_favorite_editor`) |
| `E` | Edit externally ($EDITOR) |
| `d` | Working-tree diff of the selected note — a real unified diff against its last commit (also available from inside the history view for a specific revision) |
| `H` | Note history — every commit that changed this specific note, newest first, real git history (not a separate versioning system). `j`/`k`/`PageUp`/`PageDown`/`Home`/`End` move, `Enter` views a revision's full content (frontmatter included, since that's what's actually in the commit), `d` views a real unified diff of that revision against its parent instead (colored `-`/`+` lines, computed by libgit2 itself, not a hand-rolled line algorithm — the first commit in a note's history has no parent, so every line comes back as an addition) — `d` also works from inside the full-content view to switch straight to the diff of the same revision, `r` reverts to the highlighted (or currently-viewed, either view) revision — behind a confirmation, since it overwrites the current content. The revert itself doesn't commit; it shows up as a normal pending change, picked up by `s`/`u`/`auto_sync` like any other edit. The footer shows the count while reading a note (`{n} changes`) |
| `L` | Links — the selected note's outgoing `[[wikilinks]]` (resolved against every note in the notebook, any folder depth), every other note that links back to it, and notes that *mention* this note's title in plain text without linking to it ("Outgoing"/"Backlinks"/"Mentions (unlinked)" sections; a section with nothing in it is omitted). `j`/`k`/`PageUp`/`PageDown`/`Home`/`End` move, `Enter` jumps to the selected note (an unresolved outgoing link reports that instead of jumping), `c` on a mention row *repairs* the missed link — it wraps that note's plain-text mention into a real `[[wikilink]]` (preserving its casing) and the row visibly migrates to Backlinks — and `Esc`/`q` closes. Also reachable globally via leader+`B` |
| `o` | Outline — every `#`..`######` heading in the selected note, indented by level. Type to filter the list live (case-insensitive substring, matching the which-key modal's own filter), `j`/`k`/`PageUp`/`PageDown`/`Home`/`End` move, `Enter` scrolls PREVIEW to that heading, `Esc` closes (the filter resets). Also reachable as `Ctrl+O` from inside `Mode::Edit` itself — there, `Enter` moves the editor's own cursor to the heading instead of scrolling PREVIEW, and the headings come from the live, possibly-unsaved buffer rather than the note's last-saved body |
| `M` | Metadata editor — same action as NOTES scope's `M`, bound here too so it works with PREVIEW focused as well |

Mouse: a plain click over a note's rendered body jumps straight into the inline editor with the
cursor on the clicked line — a mouse-only alternative to `i`/vim motions. Click-and-drag instead
selects the dragged rows (highlighted with the theme's `selection` color) and copies them to the
clipboard the moment the button is released — no extra keypress needed, same OSC 52 mechanism as
the logs modal's `y`/`c`. Both are controlled by `general.mouse_drag_selection` (on by default;
toggle it in Settings' GENERAL tab or in `config.toml`).

A `<details>`/`<summary>` block in a note's body renders as a real collapsible section in PREVIEW:
expanded blocks show a `▾` handle (the summary text, the body below it), collapsed ones a `▸`
handle plus a muted hidden-line count (`▸ More  (12 hidden)`) with everything inside omitted — a
plain click on the summary row toggles it (instead of entering edit mode there), and the fold state
is kept per note for the session, so folding a long section once keeps it folded while you browse.
This is the same `<details>`/`<summary>` markup the `/`-menu's `details` block inserts.

A `$$…$$` math block (the `/`-menu's `math` block, or any `$$...$$`/`$$\n...\n$$` in the body)
renders with its content prettified from raw LaTeX to readable Unicode — `\frac{a}{b}` → `a/b`,
`\sqrt{x}` → `√x`, `^2` → `²`, `_0` → `₀`, `\pi` → `π`, `\int` → `∫`, `\infty` → `∞`, Greek
letters and common operators — so `$$\int_0^\infty e^{-x^2} dx = \frac{\sqrt{\pi}}{2}$$` reads as
`∫₀^∞ e⁻ˣ² dx = √π/2`. A lightweight hand-rolled converter, not a TeX engine: constructs it
doesn't recognize pass through unchanged rather than being mangled. Inline `$$...$$` in the middle
of a line ("so $$a^2 + b^2 = c^2$$ and more") is prettified the same way, styled with the math
accent/italic.

A ` ```mermaid ` fence renders as an actual diagram instead of flat text: flowcharts
(`graph TD`/`flowchart LR`, …) become an indented tree with box-drawing connectors, node shapes
(`A[Label]`/`A(Label)`/`A{Label}`/`A((Label))`/`A[[Label]]`), and edge labels; sequence diagrams
(`sequenceDiagram` with `participant` + `->>`/`-->>`/`->`/`--x` messages) render as participant
columns with arrows between them. Same hand-rolled-parser approach as the math converter — a
diagram it can't parse falls back to the previous flat styling rather than breaking.

A `![alt](path)` image that stands alone on its own source line renders as real terminal art in
PREVIEW by shelling out to `chafa` (a terminal image renderer) — the same external-binary pattern
as `pretty-pdf` and `hunspell`, so nothing is bundled. Obsidian's embed syntax works too: a
`![[file]]` line (alias `|text` and `#heading`/`^block` suffixes stripped) renders the same way,
and its file reference resolves by bare name across the notebook's immediate subfolders after the
ordinary relative chain (note's folder → notebook root → data_dir) misses — the usual
`attachments/` layout of imported vaults. The art is drawn at `preview_image_scale` ×
the preview panel's width, is ANSI-SGR-colored half-block art, and scrolls like any other row (a
real terminal-graphics protocol — kitty/sixel — would anchor images to screen coordinates and
break scrolling). The path resolves against the note's own folder, then the notebook root, then
`data_dir`; only local files render. When `chafa` isn't installed (`general.preview_images` toggles
this on/off, `general.chafa_path` points at a binary that isn't on `$PATH`), or the file doesn't
exist, the image keeps the previous single-span `icon + alt text` rendering — and an image embedded
mid-line always stays that way, since multi-row art needs a whole line to itself. `shiki doctor`
reports whether `chafa` is available.

Every code fence renders as a block: a header row (`▌ rust  main.rs`, with an optional `file:`
token), per-token syntax highlighting, and a right-aligned line-number gutter (`N │ `) that resets
per fence — so code in PREVIEW reads like a real editor view, and discussing "line 3" of a
highlighted block is unambiguous. The `default` (terminal-inherit) theme keeps every token color
as a native ANSI color instead of a fixed RGB approximation, so the terminal's own palette decides
how code is highlighted too.

Lists, blockquotes, and code render at any nesting depth: a list item indented two spaces per
level keeps its indentation and steps the bullet glyph `•` → `◦` → `▪` (ordered items keep their
`N.` marker); `>> nested quote` repeats the `▏` gutter once per `>`; a line with 4+ leading
spaces that isn't a list or quote is an indented code block, rendered dim like fenced code.
Inline `~~strikethrough~~` renders crossed-out rather than literally.

#### Inside the inline editor (`i`)

Long lines wrap to the panel's width, the same as PREVIEW — they never scroll off the edge of the
screen. A completely empty note shows a dim placeholder hint ("Type `/` for quick blocks…"),
gone the instant you type anything.

Typing `/` as the very first character of a line (nothing to its left — a `/` anywhere else, e.g.
mid-sentence or in a URL/fraction, is just a literal slash) opens a small searchable menu right
under the cursor: keep typing to filter by name, `↑`/`↓` to move, `Enter` to insert the highlighted
block, `Esc` to dismiss the menu without leaving edit mode (a second `Esc` then saves and exits, as
usual). Built-in blocks: `h1`/`h2`/`h3`, bold/italic text, a code fence, a math (`$$…$$`) block, a
table skeleton, a checklist item, a quote, a divider, today's date, a `Tags:` line, a YAML
frontmatter skeleton, a bullet/numbered list item, a link, an image, a note/warning callout, and a
collapsible (`<details>`) section.

Every command is customizable from `config.toml` under `[snippets.<trigger>]` — see the
Configuration section below. A custom entry with the same trigger as a built-in (case-insensitive)
replaces it instead of adding a duplicate, so nothing here is off-limits to redefine.

The rest of the editor's mouse/keyboard UX is opt-in via `[editor]` (Settings' EDITOR tab, or
`config.toml` directly — see the Configuration section):

- `mouse_selection` (on by default): click to position the cursor, click-and-drag to select,
  double-click to select a word, triple-click to select the whole line.
- `line_numbers` (off by default): a line-number gutter.
- `find_replace` (on by default): `Ctrl+F` opens a find/replace bar — typing live-jumps to the
  nearest match, `Enter`/`Shift+Enter` step to the next/previous match, `Ctrl+Enter` replaces the
  current match and advances, `Ctrl+Alt+Enter` replaces every occurrence, `Tab` switches between
  the find and replace fields, `Esc` closes the bar (a second `Esc` then saves and exits, as usual).
- `os_clipboard` (off by default): `Ctrl+C`/`Ctrl+X`/`Ctrl+V` use the real OS clipboard, falling
  back automatically to the existing OSC 52 mechanism when there's no display server to reach
  (e.g. a headless SSH session).
- `select_all_ctrl_a` (off by default): `Ctrl+A` selects the whole buffer instead of moving to
  the start of the line.
- `multi_cursor` (off by default): full multi-cursor editing. `Alt`+click adds a cursor at the
  clicked position; `Ctrl+Alt+↑`/`Ctrl+Alt+↓` (VS Code's own "Add Cursor Above/Below") adds one
  at the same column one row up/down from whichever cursor already sits furthest in that
  direction — a keyboard-only alternative to Alt+click, extending the same contiguous block on
  each repeated press. `Ctrl+D` selects the word under the cursor, and every further press adds
  the next occurrence as its own cursor (wraps around the buffer, reports "no more occurrences"
  once everything's already selected). Typing, `Backspace`/`Delete`, `Enter`, and navigation all
  replay across every cursor at once — typing over a Ctrl+D-selected occurrence replaces it, same
  as a single cursor would. `Ctrl+U`/`Ctrl+R` undo/redo a multi-cursor edit as one action, however
  many cursors it touched. `Esc` first collapses back to a single cursor (a second `Esc` then
  saves and exits, as usual). Secondary cursors render as a solid accent-colored block (bold,
  distinct from the primary's plain reverse-video) — a terminal can only blink one real caret, so
  this is the compensating visual signal rather than an attempt to actually blink more than one.
- `auto_list_continue` (on by default): `Enter` on a `- item`/`- [ ] task`/`1. item` line carries
  the same prefix onto the next line (checkboxes always reset to `[ ]`, never copy `[x]`; an
  ordered `N.` marker increments — `1.` → `2.` → `3.` … as you keep pressing `Enter`, rather than
  repeating the same number); `Enter` on an already-empty list item exits the list instead of
  continuing it, and `Backspace` right after an empty prefix removes it in one step instead of one
  character at a time. The same setting also gates `Tab`/`Shift+Tab` on a list/checkbox line with
  nothing selected: they nest it one level deeper or back out (adding/removing 2 leading spaces),
  keeping the cursor over the same character.
- `format_shortcuts` (on by default): `Ctrl+B` wraps the current selection in `**bold**`;
  `Ctrl+Alt+I` does the same for `_italic_` (not `Ctrl+I` — that's indistinguishable from `Tab` at
  the terminal level in most emulators). With nothing selected, either inserts an empty pair with
  the cursor left in the middle.
- `auto_pair_brackets` (on by default): typing `(`, `` ` ``, or `"` wraps the current selection in
  the matching pair, or inserts an empty pair with the cursor in the middle. Deliberately excludes
  `[` so it can't interfere with `[[wikilink]]` autocomplete below, which depends on the user
  typing two real `[` characters in a row.
- `paste_url_as_link` (on by default): pasting a bare URL over an active selection wraps it as
  `[selected text](url)` instead of replacing the selection with the raw URL.
- `paste_images` (on by default): `Ctrl+V`, `Alt+V` or `F9` with an *image* on the clipboard saves
  it as a PNG under `[general] attachments_dir` (default `attachments/`, created at the notebook
  root so the inserted `![pasted-…](attachments/…)` link resolves from any note depth) and drops
  the markdown link at the cursor as a single undo step — screenshots straight into notes.
  `Alt+V`/`F9` are the terminal-proof paths: Windows Terminal always consumes `Ctrl+V` (and
  `Ctrl+Shift+V` / `Shift+Insert`) as its own paste action before the app can see it, so on native
  Windows those chords are what reach shiki; they are image-only, so clipboard text is ignored.
  `F9` is the fallback for builds that swallow `Alt+V` too. On
  terminals that forward it, an empty bracketed paste (an image-only clipboard has no text to
  inject) triggers the same `Ctrl+V` path, where text on the clipboard wins over an image.
  Independent of `os_clipboard`, which only opts into OS-clipboard *text*. Only engages for real
  note edits (not config.toml/snippet/scratchpad/conflict-file buffers), and only when the
  clipboard actually holds an image.
- `snippet_expand_tab` (on by default): `Tab`, when the text immediately before the cursor matches
  a configured snippet trigger, replaces that trigger text with the snippet's body instead of
  inserting a literal tab.
- `typewriter_scroll` (off by default): keeps the cursor's line vertically centered in the editor
  viewport while typing, instead of only scrolling once the cursor reaches the edge.
- `move_line` (on by default): `Alt+↑`/`Alt+↓` move the current line past its neighbor.
- `duplicate_line` (on by default): `Alt+D` duplicates the current line directly below itself.
- `block_indent_select` (on by default): `Tab`/`Shift+Tab` with an active selection indent/outdent
  every line the selection spans — a plain block-indent, not list-specific. With this off, `Tab`
  on a selection falls through to whatever else applies (snippet expansion, list nesting, or a
  literal tab).
- `insert_timestamp` (on by default): `Ctrl+D` inserts today's date (`YYYY-MM-DD`) at the cursor,
  anywhere in the buffer, as a single undo step — the `/date` slash-menu snippet only works at
  the start of a line. With `timestamp_with_time` also on, the current time is appended
  (`YYYY-MM-DD HH:MM`).
- `spellcheck` (off by default): `Ctrl+E` runs a spell-check pass over the buffer by shelling out
  to `hunspell` (the same external-binary pattern as `pretty-pdf`; `shiki doctor` reports whether
  it's installed). Misspelled words are underlined in the editor and listed in a popup — the
  selected word is marked with a `▸` cursor (plus the theme's selection background) and `j`/`k`
  moves it. `Enter` on a word opens a suggestions submenu listing every correction candidate; pick
  one with `j`/`k` and `Enter` applies it (or `Esc` to go back to the word list). The just-replaced
  word is highlighted in the theme's `success` color for a moment (the visible "this is what
  changed" cue, alongside the footer's `'old' → 'new'` message). `r` re-runs the pass, `Esc`/`q`
  closes the popup (the underlines stay until the next edit or pass). `spellcheck_lang`
  (`-d` dictionary, e.g. `es_ES`; empty uses the system default) selects which dictionary to
  check against. The check is a discrete manual action (each pass is a subprocess invocation), not
  per-keystroke, so rows edited after a pass stop being underlined rather than repainting stale
  ranges.

`[[wikilink]]` autocomplete (gated by `[general].wikilink_autocomplete`, on by default, not by
`[editor]`): typing `[[` opens an Obsidian-style fuzzy note picker (same fuzzy matching as `/` and
global search), showing each candidate's folder breadcrumb so notes with duplicate titles in
different folders stay distinguishable; picking one inserts `[[Title]]`. Off falls through to a
literal `[[` with no menu. In PREVIEW, `Ctrl`+click on a rendered `[[wikilink]]` jumps straight to
the note it resolves to — a plain click still enters edit mode everywhere, including on top of a
wikilink.

Navigation inside the editor is always on, not gated by `[editor]`: `PageUp`/`PageDown` move the
cursor a page at a time, plain `Home` is "smart" — the first press goes to the line's first
non-whitespace character, pressing it again (or pressing it on a line already at column 0) goes to
column 0 — `End` goes to the end of the current line, `Ctrl+Home`/`Ctrl+End` jump to the very
start/end of the note, and the mouse wheel scrolls too. `PageUp`/`PageDown`/mouse-wheel scrolling
move the cursor itself (there's no independent scroll offset — the editor's word-wrap support
means it bypasses `ratatui-textarea`'s own rendering, and with it, `ratatui-textarea`'s own
viewport-based `PageUp`/`PageDown`, which otherwise does nothing here).

---

## CLI commands

```
shiki                     # launch TUI
shiki new <title>         # create note + open $EDITOR
shiki daily               # create/open today's daily note
shiki list                # list notes in the default notebook
shiki list -n work        # list notes in "work"
shiki show <note>         # show rendered content (ANSI)
shiki edit <note>         # edit with $EDITOR
shiki edit <note> --body "text"           # replace the body non-interactively, no $EDITOR
shiki edit <note> --stdin                 # replacement body piped in instead of --body
shiki edit <note> --append "one more line"  # append instead of replace
shiki edit <note> --append-stdin --json     # append text piped in; emits {"path":..,"title":..}
shiki delete <note> --yes                 # trash-first delete (recoverable from the trash dir)
shiki rename <note> "New title"           # renames + rewrites every inbound [[wikilink]] to it
shiki rename <note> "New title" --no-rewrite-links  # renames only, leaves existing links as-is
shiki move <note> work/meetings           # moves to notebook/path/within, any depth, any notebook
shiki move <note> personal --copy         # copies instead of moving
shiki tag <note> --add work,idea          # adds tags (dedupes)
shiki tag <note> --remove idea            # removes tags
shiki field <note> --set priority=3 --set status=pending  # custom frontmatter, same map `shiki query` reads
shiki field <note> --unset status         # removes a custom field
shiki folder create work/meetings/2026    # empty folder, any depth
shiki folder delete work/meetings/2026 --yes
shiki folder move work/meetings personal --copy
shiki search <query>      # search and show results
shiki search <query> --limit 20 --offset 20  # page 2 of results, 20 at a time
shiki search <query> --no-limit --json       # every result in one call, no cap
shiki capture "quick idea"       # near-instant note capture, no $EDITOR, no TUI drawn
shiki capture "text" -n work     # capture into a specific notebook instead of default_notebook
echo "piped idea" | shiki capture      # reads the text from stdin when no argument is given
shiki capture --clip                  # reads the text from the OS clipboard (Wayland/X11/macOS), no TUI drawn
shiki capture "call Ana" --tags work,idea   # comma-separated tags, same flag as `shiki new`
shiki capture "call Ana" --daily      # appends as a bullet to today's daily note instead of a new note
shiki capture "call Ana" --template meeting  # renders through a template before saving
shiki capture "clip" --url https://x.com --title "X" # appends Source: [title](url)
shiki capture "call Ana" --json       # emits {"path":..,"daemon":..,"daily":..} for scripts
shiki capture --check                 # is a capture daemon reachable right now? exits non-zero if not
shiki capture --voice                 # record the mic + transcribe locally via whisper.cpp, then capture
shiki capture --voice --seconds 10    # longer recording (default 5s)
shiki capture "meeting notes" --folder work/meetings -n work   # into a subfolder, not the notebook root
shiki capture "work: call Ana"        # no -n given -> routed into the "work" notebook automatically
shiki capture --undo                  # reverses the single most recent capture (any kind)
shiki daemon                          # headless capture daemon (no TUI) — for systemd user services
shiki new "title" --body "text"     # create non-interactively, no $EDITOR spawned
shiki new "title" --stdin --tags work,idea  # body piped in, tags attached, still no $EDITOR
shiki list --json         # list/search/show all take --json (show: one object; list/search/query/tasks/log: {total,offset,limit,returned,has_more,items})
shiki list --limit 100 --offset 200  # page through a large notebook 100 at a time
shiki index                # every notebook's note count + busiest folders/tags — no bodies, no titles
shiki index -n work --json # same, scoped to one notebook — the first call for an agent exploring a setup
shiki tasks               # every pending checkbox task across notebooks, urgency-sorted
shiki tasks --overdue --count  # just the number — made for waybar/polybar/tmux status modules
shiki tasks --today --json     # machine-readable, with due/overdue/location per task
shiki tasks --no-limit          # every matching task, no 50-item cap (distinct from --all, which includes done tasks)
shiki graph               # [[wikilink]] connection graph, force-directed, drawn in the terminal
shiki graph -n work --json     # nodes/edges/orphans as JSON, for graphviz/d3/gephi
shiki graph --width 120        # custom canvas width in columns (default: the terminal's own width)
shiki export -n work --out bundle.html            # every note in "work" as one self-contained HTML file
shiki export -n work --out bundle.md --format md  # or a plain concatenated Markdown bundle
shiki publish -n work                     # render "work" to a themed PDF via pretty-pdf (auto-fetched, see below)
shiki publish -n work --out report.pdf --theme dark   # custom path/theme; theme defaults to export.pdf_theme
shiki sync                # git commit+push default notebook
shiki sync -n work        # git sync in "work"
shiki diff                # pending working-tree changes (also `shiki diff <note>` / `-n work`)
shiki log                 # recent commits (also `shiki log <note>` / `-n work`); --json/--limit/--offset/--no-limit too
shiki config              # show config path
shiki notebook create <name>
shiki notebook list --json
shiki notebook rename <old> <new>
shiki notebook delete <name> --yes  # permanently deletes the notebook and every note in it
shiki notebook encrypt <name>       # enable encryption at rest (prompts for a passphrase, twice)
shiki notebook decrypt <name>       # reverse it — decrypts every note back to plain text
shiki notebook upgrade <name>       # convert an old-format notebook to the fast notebook-key format
shiki notebook rekey <name>         # change the passphrase (re-wraps the key; old format re-encrypts notes)
shiki query 'where status = pending sort due asc'   # Dataview-style filter/sort over frontmatter
shiki query 'where due < today' --count             # for status bars, like `shiki tasks --count`
shiki query --saved due-soon                        # run a query saved under [queries] in config.toml
shiki theme list          # list built-in themes + the auto mode, marking the active one
shiki theme set <name>    # switch theme (persisted to config.toml)
shiki theme set auto      # follow the terminal's live light/dark scheme
shiki theme create [--from <name>]  # scaffold all 19 color overrides from a real palette
shiki import obsidian ~/vaults/personal          # adopt a vault in-place as notebook "personal"
shiki import obsidian ~/vaults/work --copy --tags --git-init  # copy in, merge inline #tags, git init
shiki import notion ~/Downloads/Export-....zip   # UUID-stripped, links -> wikilinks
shiki import notion ~/Downloads/export --name work
shiki extension install   # install the browser-extension native host (also status/uninstall/pack)
shiki doctor              # environment check: config, data dir, git, editor, terminal, keybindings, snippets
shiki agent status                    # which agentic tools (Claude Code, Cursor, ...) are connected
shiki agent connect cursor            # registers shiki-mcp + usage guidance with one client
shiki agent connect --all             # every supported client in one go
shiki agent connect cursor --project  # this project's own config instead of the user/global one
shiki agent connect generic           # prints a copy-pasteable MCP snippet, writes nothing
shiki agent disconnect cursor         # reverses connect — removes the MCP entry + guidance
```

`shiki publish` (leader+`P` in the TUI) renders a notebook to a themed PDF through
[`go-pretty-pdf`](https://github.com/sazardev/go-pretty-pdf), a separate Go binary shelled out to
as an external process (never linked into shiki itself) — the first run fetches and caches it
automatically, so using this feature never requires a manual install step. `--theme` picks one of
`pretty-pdf`'s 17 built-in themes; the TUI's Settings → EXPORT tab cycles the same set for
`export.pdf_theme`, the config-level default `shiki publish` falls back to when `--theme` isn't
given.

`shiki doctor` also checks: unrecognized keys anywhere in `config.toml` (a generic diff against
`Config::default()`'s own shape, not a hand-maintained list); `general.default_notebook` actually
matching an existing notebook; `data_dir` being a real directory, not just existing; two notebooks
resolving to the same path on disk; `git.remote_template` containing its `{notebook}` placeholder;
and `git.sign_commits` having an actual signing key configured (`git config user.signingkey`).

**`delete`/`rename`/`move`/`tag`/`field`/`folder` are the CLI's full note/folder CRUD** — every
`shiki-core` primitive the TUI already uses (`delete_note_at`, `rename_note_at` +
`wikilinks::rewrite_links_to`, `move_note_to`/`copy_note_to`, `create_folder_in`/`delete_folder_at`/
`move_folder_to`/`copy_folder_to`) reachable non-interactively, so a script or an AI agent can
create → read → tag/field-set → query → update → move/rename → delete a note end to end without
ever touching `$EDITOR` or the TUI. `field` writes into the same per-note `extra` frontmatter map
`shiki query` filters/sorts on (values parsed as YAML scalars, so `--set priority=3` and
`query 'where priority > 2'` agree on the type) — the six named fields (`title`/`date`/`tags`/
`aliases`/`notebook`/`links`/`template`) are rejected there with a pointer at the command that
actually owns each one. `rename` rewrites inbound `[[wikilinks]]` by default (`--no-rewrite-links`
opts out) since there's no confirm dialog to ask on the command line, unlike the TUI's own rename
flow. See `docs/documentation.html`'s "Built for scripts and AI agents" section, or `shiki
<command> --help`, for the full non-interactive/scripting reference — not `AGENTS.md` at the repo
root, which is a different document for a different audience (instructions for a coding agent
*developing* shiki, not one *using* it to manage notes).

Every command that touches an **encrypted** notebook's actual note content resolves the passphrase
the same way: `SHIKI_PASSPHRASE` env var first (for scripts/agents/`shiki daemon`, no prompt at
all), then an interactive hidden prompt — but only when stdin is genuinely a TTY — otherwise a
clear error instead of hanging forever on a non-interactive stream. `shiki notebook encrypt`/
`rekey` additionally read `SHIKI_NEW_PASSPHRASE` for the passphrase being *set* (taken as-is, no
retype-to-confirm — there's no typo risk in a value that came from a variable). Cross-notebook
commands (`query`/`tasks`/`graph`) are a known gap here: they walk every notebook via
`NotebookStore::all_notes`, which never attaches crypto, so an encrypted notebook's notes show up
garbled rather than decrypted or clearly skipped — there's no single passphrase that could unlock
several differently-encrypted notebooks at once, and this hasn't been solved yet.

**`list`/`search`/`query`/`tasks`/`log` are all paginated, on by default — a large notebook or a
wide cross-notebook query can never dump everything into a script's or an AI agent's context in one
call by accident.** `--limit <N>` (default 50) and `--offset <N>` (default 0) page through results;
`--no-limit` removes the cap entirely when everything really is wanted in one call. `--json` output
for these five wraps the array in `{"total", "offset", "limit", "returned", "has_more", "items"}`
instead of a bare array, so a caller always knows whether to page further without a second request;
plain-text output prints a `— showing 1–50 of 532 — continue with --offset 50 …` footer under a
truncated page. (`shiki tasks --all` is a different flag entirely — "include already-done tasks" —
not a pagination override; use `--no-limit` there for "no cap.") `shiki index [-n <notebook>]` is
the companion piece: a structural overview (note count, busiest folders, busiest tags — never note
bodies or titles) meant as the first call for an agent orienting itself in an unfamiliar shiki
setup before deciding what to actually page through. It's bounded the same way in the other
direction — folders and tags are capped to the busiest 25 each — so the index itself can never
become the thing that gets dumped.

---

## MCP server (`shiki-mcp`)

A separate binary, `shiki-mcp`, exposes the same note/notebook operations as the CLI — but as
typed MCP (Model Context Protocol) tools an AI client calls directly with structured,
schema-validated JSON arguments, over stdio, instead of shelling out to `shiki` and quoting/parsing
text. It calls straight into `shiki-core` (the same domain logic the TUI and CLI already share),
never the `shiki` binary itself — `shiki-mcp` is its own workspace member, siblings with
`shiki-native-host`/`shiki-desktop`, and doesn't depend on `shiki-cli` at all. It ships next to
`shiki` in every release archive, both AUR packages, the Homebrew formula and both Scoop
manifests, so `shiki agent connect` doesn't depend on a second install step.

Register it with any MCP client by pointing at the built binary, stdio transport, no port or daemon
to manage:

```json
{
  "mcpServers": {
    "shiki": { "command": "/path/to/shiki-mcp" }
  }
}
```

Or skip hand-writing that entirely — see `shiki agent connect` below, which writes it (plus usage
guidance) straight into a specific client's own config.

**28 tools**, one per operation, each with a real parameter schema (types, required/optional
fields, per-field descriptions) instead of CLI flags to construct by hand:

- **Read**: `list_notes`, `show_note`, `search_notes`, `query_notes`, `list_tasks`, `index`,
  `list_notebooks`, `diff_notebook`, `log_notebook`, `doctor`.
- **Write**: `new_note`, `edit_note`, `delete_note`, `rename_note`, `move_note`, `tag_note`,
  `set_field`, `create_folder`, `delete_folder`, `move_folder`, `daily_note`.
- **Git**: `sync_notebook` (commit + push, if enabled).
- **Notebook management**: `create_notebook`, `rename_notebook`, `delete_notebook`,
  `encrypt_notebook`, `decrypt_notebook`, `rekey_notebook`.

Pagination (`limit`/`offset`/`no_limit`, default 50) and the `{total, offset, limit, returned,
has_more, items}` response shape are identical to the CLI's own paginated commands — a client that
learns to page through `list_notes` pages through `search_notes`/`query_notes`/`list_tasks`/
`log_notebook` the same way, on either interface. `delete_note`/`delete_folder`/`delete_notebook`
require an explicit `confirm: true` argument, the tool-call equivalent of the CLI's `--yes` gate.
`rename_note`/`move_note`/`move_folder`/`delete_folder`/`delete_notebook` additionally accept
`dry_run: true`: the same core planner reports the new path, every note whose `[[wikilinks]]`
would be rewritten, every note that would move, or the recursive inventory that would be deleted —
without writing or requiring `confirm`. That is the agent-facing answer to "reorganizing my notes
sounds useful and slightly terrifying": preview first, apply second.

Read-only MCP **resources** expose `shiki://index`, `shiki://notebook/<name>` and
`shiki://note/<notebook>/<path>` (a template, path segments percent-encoded); **prompts**
`weekly_review` and `inbox_triage` preload open tasks/daily notes or captures so a client can offer
a one-click starting point. Both use the same `get_and_unlock` passphrase path as the tools.

**Writes are never auto-committed** — same as the CLI, `new_note`/`edit_note`/etc. only write the
file; nothing calls git. `sync_notebook` is what actually commits (and pushes, if that notebook's
resolved sync policy has `auto_push` on) — the server's own tool descriptions tell the calling AI
to call it after a batch of changes, since skipping it silently leaves everything as uncommitted
working-tree state with no separate reminder.

Encrypted notebooks resolve their passphrase from `SHIKI_PASSPHRASE` in the server process's own
environment — the *only* source available here, since an MCP server is spawned headless by its
client and never has a TTY to fall back to a prompt on, unlike the interactive CLI.
`encrypt_notebook`/`rekey_notebook` additionally read `SHIKI_NEW_PASSPHRASE` for the passphrase
being *set*, mirroring the CLI's own env-var scheme exactly.

### Agent auto-connect (`shiki agent`)

`shiki agent status` / `connect <client|--all>` / `disconnect <client|--all>` register `shiki-mcp`
with a specific agentic tool's own MCP config *and* drop in usage guidance, in one command — the
point being that connecting shiki to whichever AI tool someone already uses should be "run one
command," not "find the right config file format and hand-write it."

Supported clients (`shiki agent status` lists all of them with their live connection state):
**Claude Code**, **Claude Desktop**, **OpenCode**, **Cursor**, **Windsurf**, **Continue**,
**Gemini CLI**, **Zed**, **Codex** and **VS Code** — plus `connect generic`, which prints the plain
MCP snippet above and writes nothing, for any client not explicitly supported yet. Each client
defaults to its user/global config scope (shiki notebooks aren't bound to any one project) except
Continue (project-only by its own convention) and Codex (its `.codex/config.toml` is only read for
trusted projects, so writing one would silently do nothing for most users); `--project` overrides
this to the current directory's own config where that client supports it (errors clearly where it
doesn't, e.g. `windsurf --project`/`codex --project`).

Usage guidance travels with the connection, not just the bare MCP registration: **Claude Code**
gets a real Skill (`~/.claude/skills/shiki/SKILL.md`, or the project-local equivalent with
`--project`); **Gemini CLI** gets a marked section in `GEMINI.md` (its default context file);
every other client gets a marked, idempotent section appended to the current directory's
`AGENTS.md` (`<!-- shiki:agent-section -->...<!-- /shiki:agent-section -->` — re-running
`connect` replaces it in place rather than duplicating it) — the convention Codex, Zed, VS Code,
Cursor, Windsurf, OpenCode and Continue already read. All surfaces render the exact same guidance
text (call `index` first, paginate, `dry_run` before multi-file edits, call `sync_notebook` after a
batch of changes, the passphrase env vars), so it can't drift between them.

**Every config merge only ever touches the one key it owns** (`mcpServers.shiki`, `mcp.shiki`,
`context_servers.shiki`, or Codex's `[mcp_servers.shiki]` TOML table) — every other key in the
file, at any depth, is round-tripped untouched. JSON merges use `serde_json`, Codex's uses
`toml_edit` so comments and sibling tables survive. If an existing file doesn't parse cleanly,
it's never touched at all: `connect` aborts and prints the exact snippet to paste in by hand
instead of guessing. VS Code targets the current Copilot harness
(`$COPILOT_HOME/mcp-config.json` or a workspace `.mcp.json`, `type: "stdio"`), not the deprecated
editor-managed `.vscode/mcp.json` format. `continue` doesn't merge into anything — Continue's own MCP config is
a `.continue/mcpServers/shiki.yaml` directory of one-server-per-file YAML, so it just gets a fresh
dedicated file, side-stepping the "is this YAML even safe to parse" question entirely.
`shiki-mcp`'s own binary is resolved from `$PATH` at connect time and embedded as an absolute path
when found (GUI-launched clients commonly inherit a minimal `$PATH`, so a bare command name isn't
reliable there) — when it isn't found yet, the config is still written with the bare command name
`shiki-mcp` and a warning to `cargo install shiki-mcp` is printed; nothing is auto-installed.
`disconnect` reverses both halves — the MCP entry and the guidance (Skill file, `GEMINI.md`, or
`AGENTS.md` section) — leaving every unrelated key/section untouched.

---

## Quick capture (`shiki capture` + optional daemon)

`shiki capture "some text"` creates a note with no ceremony — no `$EDITOR` spawned, no TUI drawn,
just a single line of output. It's meant to be wired into things *outside* shiki entirely: a rofi/
wofi prompt bound to an OS hotkey, a waybar/polybar click action, a Raycast/Alfred script command,
an AutoHotkey shortcut on Windows — anything that can shell out. Shiki doesn't (and can't, from a
terminal app) register a global OS hotkey itself; `shiki capture` is the one command every one of
those launchers just needs to call.

By default it targets `general.default_notebook` (auto-created if it doesn't exist yet, same as
`shiki new`), with an auto-generated title (`Capture 2026-08-10 15:35`, no title prompt) so there's
nothing to type but the note's actual content. `-n <notebook>` overrides the target, same flag as
`shiki new`/`shiki daily`. The text itself is a plain positional argument; omit it entirely and
shiki reads it from stdin instead (`echo "idea" | shiki capture`), for wiring into another
program's own output rather than typing a literal string.

```
shiki capture "buy milk"          # -> personal/capture-2026-08-10-15-35.md
shiki capture "call Ana" -n work  # -> work/capture-....md instead
```

`--tags work,idea` sets tags on the created note, same flag/format as `shiki new --tags`.
`--daily` changes the target entirely: instead of a new note, the text is appended as a `- ` bullet
under today's daily note (created via the same `shiki_core::daily::create_or_open` the `t`
keybinding/`shiki daily` already use — template + agenda section included on first creation, an
already-existing daily is just opened and appended to) — for treating the daily note as a running
inbox for the whole day rather than one note per capture. `--tags` is ignored when `--daily` is
also given, since an appended bullet has no frontmatter of its own to carry tags on.
`--template meeting` renders the capture through that template (`{{title}}`/`{{date}}`/`{{body}}`
already substituted) before saving — ignored when `--daily` is given, since a daily note's path is
always fixed. `--clip` reads the text from the OS clipboard (`arboard`, Wayland/X11/macOS, OSC 52
fallback) instead of the positional argument or stdin — for global hotkeys and `rofi` pipes;
`--clip` cannot be combined with a positional `TEXT`. `--url https://...` + `--title "..."` appends a
`Source: [title](url)` footer (only if the text doesn't already contain the URL) — for browser clips
via `shiki-native-host` or `scripts/rofi-capture.sh` / `scripts/clip-capture.sh`.
`--json` emits `{"path": "...", "daemon": true|false, "daily": true|false}` instead of the plain
sentence, for a script or browser extension that wants to act on the result without string-matching
`"captured (daemon): "`. `--folder work/meetings` creates the note inside that subfolder of the
notebook instead of its root (each path segment validated the same way a notebook/folder name is —
no `..`/empty segments); ignored when `--daily` is given, since a daily note's path is always fixed.

**Content-prefix routing**: if no `-n` was given and the text itself looks like `"<notebook>:
<rest>"` where `<notebook>` case-insensitively matches a real, existing notebook, that notebook is
used automatically and the prefix is stripped from the saved text — `shiki capture "work: call
Ana"` needs no `-n work` at all. An explicit `-n` always wins outright and skips this check
entirely, so a genuine note that happens to start with `"word: "` is never mis-routed as long as a
target was actually given.

**The capture daemon** (`general.enable_capture_daemon`, on by default — toggle it from
`leader+s` → GENERAL → `enable_capture_daemon`) makes a *running* TUI aware of captures the instant
they happen, instead of only writing to disk unnoticed until the next manual reload. With it on,
the TUI listens on a local TCP loopback port (`127.0.0.1`, OS-assigned, recorded in
`~/.config/shiki/capture.port`); `shiki capture` tries that socket first, and if a TUI answers, the
new note appears live in NOTES (when you're already looking at that notebook's root) with no
keypress needed. The command's own output tells you which path it took:

```
$ shiki capture "buy milk"
captured (daemon): /home/you/notes/personal/capture-2026-08-10-15-35.md   # a running TUI picked it up live
$ shiki capture "buy milk"
captured: /home/you/notes/personal/capture-2026-08-10-15-35.md            # written straight to disk, no TUI (or daemon off) noticed
```

Turning the daemon off doesn't turn *capture* off — `shiki capture` always works, with or without
a TUI running; the toggle only controls whether an already-open TUI finds out immediately. Toggling
it back on later reuses the same listener thread rather than restarting anything — the daemon, once
started this session, never actually shuts down; off just means it answers "disabled" to new
connections instead of processing them.

`shiki capture --check` reports whether a daemon is reachable right now without capturing anything
(and without touching stdin) — meant for a status-bar module or launcher script that wants to show
"capture: on"/"capture: off", or decide something differently, before committing to a real capture.
It exits `0` when a daemon answered (regardless of whether it said enabled or disabled — reachable
at all means a TUI process exists) and non-zero otherwise, so `shiki capture --check && ...`
composes naturally in a script; `--json` emits `{"reachable": true|false, "enabled": true|false}`.
Every capture handled by the daemon (not the standalone fallback — there's no running `App` to log
into in that case) is also recorded in the TUI's own log history (`leader` then `l`), so a capture
that happened while nobody was watching the screen still leaves a trace, the same way a background
git sync result does.

**`shiki daemon` runs the same capture daemon headless, with no TUI at all** — the same loopback
port, the same `capture.port` file, the same wire protocol, so `shiki capture` can't tell whether a
TUI or a standalone process answered. It's meant to be managed by a service manager
(`contrib/shiki-daemon.service`, `systemctl --user enable --now shiki-daemon`), which makes the
capture path live from boot even if no TUI is ever opened — rofi/waybar/browser captures just land
on disk and every request is appended to the shared `shiki.log`. `shiki capture --check` reports
"reachable" for either kind of daemon.

**Task due-date reminders** (`general.enable_reminders`, on by default — toggle from `leader+s` →
GENERAL → `enable_reminders`) fire a real OS desktop notification for every checkbox task
(`- [ ] ... @due(YYYY-MM-DD)`) that's due today or newly overdue, exactly once per calendar day per
task — in an already-running TUI *and* headless via `shiki daemon`, so reminders don't depend on
happening to have the TUI open (the same background thread runs in both). A background thread wakes
up every `reminder_check_interval_secs` (default 300 — 5 minutes; edits apply immediately, no
restart) and scans every notebook the same way the tasks view (leader+`t`) and the daily agenda
section do; a tiny on-disk dedup record (`~/.config/shiki/reminders-state.toml`) tracks which tasks
already fired today so the same task doesn't notify again until tomorrow. Delivery goes through the
OS's native notification facility (not a shelled-out `notify-send`/`osascript` string, so arbitrary
task text can never break out of a quoted argument) — `shiki doctor` reports whether it's likely to
actually appear on this machine.

**Typing `@` in the inline editor opens a due-date/recurrence suggestion menu**
(`general.due_date_autocomplete`, on by default), the same "trigger character opens a live-filtered
popup" shape `[[wikilink]]` autocomplete and the `/`-menu already use — anchored under the cursor,
flipping above it when there's no room below. It offers 14 curated entries: `@due(today)`,
`@due(tomorrow)`, `@due(<weekday>)` for every day of the week, `@due(+1w)`, and
`@every(day/week/month/year)` — every relative spec here is already understood by
`shiki_core::tasks::parse_relative_due`/`parse_recurrence` and pinned to a real date the next time
the note is saved, so the menu is purely a discoverability aid over vocabulary that already worked
by hand. These same 14 entries are also regular `/`-menu commands (`slash_menu::date_builtins`,
folded into `slash_menu::builtins`), searchable by trigger (`due-tomorrow`) or label ("Due tomorrow")
and overridable via `[snippets.due-tomorrow]` exactly like any other snippet — so `/due` finds them
too, not just `@`.

**`shiki capture --voice` records the microphone and transcribes it locally with whisper.cpp**
(`whisper-cli`, auto-fetched from ggml-org/whisper.cpp's release the first time it's needed, the
same pattern as `pretty-pdf`), then captures the transcript exactly like any other text — nothing
leaves the machine. Recording uses `arecord` (Linux) → `ffmpeg` → `sox` (each attempt is
watchdog-timed so a missing audio device fails fast instead of hanging); `--seconds N` (default 5)
sets the length and `--model <name>` picks the whisper model (default `ggml-base.en.bin`,
downloaded once from Hugging Face into `{data_dir}/bin/models/`). Works with every other capture
flag (`--daily`, `--tags`, `--folder`, `-n`), and `shiki doctor` reports recorder + whisper
availability.

`shiki capture --undo` reverses the single most recent capture — a plain note is moved to trash
(restorable exactly like any other deleted note); a `--daily` append instead strips exactly the
bullet that was added off the end of the daily note's body, and only if the body still ends with it
verbatim — if the daily note was edited in between, undo refuses rather than risk removing content
you actually meant to keep. This is a *one-slot* undo, not a stack, same simplicity level as
`leader+u` (undo delete): a second `--undo` in a row reports "nothing to undo" rather than reaching
further back. The record backing it (`~/.config/shiki/last-capture.toml`) is shared between the
daemon and the standalone fallback, so undo works the same regardless of which one made the
original capture — it tries the daemon first (for a live TUI refresh if the reverted item was on
screen), then falls back to reversing it directly.

Capturing into an **encrypted** notebook only works through the daemon if that notebook is already
unlocked in the running TUI this session — the background listener thread can't itself pop up a
passphrase prompt, so it replies with a clear "locked" error instead of hanging or writing
plaintext, and `shiki capture` reports that error rather than silently falling back. Run
`shiki capture` from a plain terminal (no daemon involved) against an encrypted, locked notebook
and it prompts for the passphrase interactively instead, same as `shiki new`.

---

## Encryption at rest (per notebook, passphrase-based)

Any notebook can be encrypted independently — `leader+s` → NOTEBOOKS → drill into a notebook →
`encrypted` field, or `shiki notebook encrypt <name>` from the CLI. Every note's full content
(frontmatter + body) is encrypted as one [age](https://age-encryption.org)-armored blob, so the file
on disk is still plain ASCII text (`git diff`/`git log -p` don't flip to "binary files differ"),
just unreadable without the passphrase.

**Notebook-key format (v2).** A new encrypted notebook gets a random age post-quantum identity
(ML-KEM-768 + X25519) stored inside its canary file (`.shiki-encryption`, itself an age
passphrase blob wrapped by the passphrase), and every note is encrypted to that identity's public
key. Unlocking runs `age::scrypt` once on the canary; reading or writing a note after that is a
millisecond-scale public-key operation, so navigation no longer pays a key derivation per note.
The passphrase is still the only thing the user remembers — the notebook key lives inside the
canary, never as a file you manage. The trade-off: in this format **the canary is part of the
key — keep it.** It is committed with the notes, so every clone has it; losing both it and its git
history makes the notes unreadable even with the right passphrase.

**Legacy format (v1).** Notebooks encrypted before notebook keys existed store each note as its
own `age::scrypt` passphrase blob (one key derivation per read, seconds in a release build). They
keep working unchanged; `shiki notebook upgrade <name>` converts one to the notebook-key format
using the same passphrase. The new canary is written atomically before any note is re-encrypted,
both formats can coexist during the conversion, and re-running `upgrade` finishes an interrupted
one. `shiki notebook rekey <name>` changes the passphrase: on v2 it only re-wraps the notebook key
in the canary (no note is rewritten), while on v1 it re-encrypts every note with the new
passphrase. On v1 the canary is only a typo check; on v2 losing it loses the key.

**Metadata and memory.** Note filenames and folder names stay in the clear in the git tree — the
one accepted metadata leak, since opaque filenames would need a bigger redesign — and automatic
commit messages for encrypted notebooks use a generic summary (`shiki: update`) instead of
listing changed files, so note names don't leak into history either. Passphrases and the resolved
notebook key are kept in zeroizing types in memory for the session only; `SHIKI_PASSPHRASE` /
`SHIKI_NEW_PASSPHRASE` are process environment variables (visible to tools that can read the
process environment), stripped from the external editors/ssh/publish commands shiki spawns, and
prefer interactive prompts when a TTY is available.

**There is exactly one passphrase per notebook — not one per machine, not one per person.** It
unlocks the notebook's key (in v2, the wrapped identity in the canary; in v1, the notes
themselves), the same way a password-protected ZIP file or a KeePass database has one password
that opens it anywhere, on any machine. Shiki **never** stores or syncs this passphrase anywhere —
not in `config.toml`, not in the git repo, not in any file. (In v2 the git repo does carry
`.shiki-encryption`, the passphrase-wrapped notebook key; the passphrase itself is never in it.)
You are the only distribution mechanism: write it down in a password manager, remember it,
whatever — just don't lose it. There is no recovery path if you do; nothing in shiki can decrypt a
notebook without the exact passphrase that encrypted or wrapped it.

Walking through it end to end, encrypting `vault` with passphrase `1234567` on one machine and then
opening the same repo on a second machine:

1. **Machine A** (has the plaintext notebook): `shiki notebook encrypt vault` prompts for the
   passphrase twice (typo protection), writes a small canary file (`.shiki-encryption`, a
   passphrase-wrapped notebook key in v2 / a fixed passphrase blob in v1) at the notebook's root,
   re-encrypts every existing note, flips
   `[notebooks.vault] encrypt = true` in **machine A's own** `config.toml`, and commits everything.
   You push as usual — what lands on GitHub/GitLab/wherever is ciphertext notes plus the encrypted
   canary. Nobody who can see the repo (including the hosting provider) can read the content
   without the passphrase.
2. **Machine B** `git clone`s or `git pull`s that repo. It gets the same ciphertext files and the
   canary — but its *own* `config.toml` (which never travels with the git repo; it lives outside it
   entirely, under `~/.config/shiki/`, precisely so the passphrase/flag can't leak through git) has
   no idea this notebook is encrypted at all yet.
3. Opening `vault` on machine B, shiki doesn't consult that config flag to decide whether to prompt
   — it sniffs the *actual file content* for the age armor header, so it notices the encryption
   regardless of what machine B's config says, and asks: `Passphrase — unlock 'vault'`.
4. You type the **same** `1234567` you used on machine A — not a different one, not "machine B's
   own" passphrase. Shiki decrypts the canary with it; if it matches, the notebook key is unlocked
   and every note now shows up decrypted in the UI, and machine B's `config.toml` also gets
   `encrypt = true` written
   into it (so a note you create or edit on machine B from now on encrypts too, instead of silently
   falling back to plain text because that one machine's config didn't know yet).
5. Typing the wrong passphrase at step 4 fails the canary check with a clear error and nothing is
   shown or touched — no corruption, just a re-prompt.

Practical consequences worth knowing:

- **CLI read commands don't prompt for a passphrase** (`shiki list`/`tasks`/`graph`/`show`/`search`)
  — they're built for non-interactive use (status bars, scripts), and blocking on a hidden-input
  prompt mid-script isn't viable. Against an encrypted, locked notebook they fail with a clear error
  instead of hanging or printing garbage; `shiki new`/`shiki daily` (the write paths) do prompt,
  since writing plaintext into what should be an encrypted notebook would be a real correctness bug,
  not just an inconvenience.
- The note-history modal (`H`) degrades gracefully for an encrypted notebook: viewing an old
  revision decrypts it the same way a live read does, but the unified *diff* view (`d`) can't work
  at all — a tree diff of two ciphertext blobs is meaningless noise, so it falls back to showing the
  decrypted full content instead, with a status message explaining why.
- Changing the passphrase is `shiki notebook rekey <name>` — it verifies the old passphrase
  against the canary and sets the new one: on the notebook-key format this only re-wraps the
  stored key (no note is touched), while on a legacy notebook it re-encrypts every note in place
  (no `decrypt` + `encrypt` two-step needed). Upgrading a legacy notebook to the fast format is
  `shiki notebook upgrade <name>` — same passphrase, safe to interrupt and re-run. Every other
  machine needs the new passphrase after a `rekey`.

---

## Filesystem layout

Respects `$XDG_CONFIG_HOME`/`$XDG_DATA_HOME` if you have them set (most people don't, so the
defaults below are what you'll actually see) — resolved via
`directories::ProjectDirs::from("", "", "shiki")`.

### Data (`~/.local/share/shiki/`)

```
~/.local/share/shiki/
├── personal/              # one notebook = one directory
│   ├── .git/              # independent git repo per notebook
│   ├── 2026-07-22-daily.md
│   ├── meeting-q3-planning.md
│   ├── rust-ideas.md
│   └── projects/          # notebooks nest folders arbitrarily deep, like `nb` —
│       └── website/       # the NOTES panel browses them one level at a time
│           └── todo.md    # (l/→/enter opens a folder, h/← goes back up)
├── work/
│   ├── .git/
│   ├── sprint-review.md
│   └── architecture.md
└── projects/
    └── ...
```

Frontmatter is optional on read: a plain `.md` file with no `---` block (from
`nb`, an existing repo, or anywhere else) still shows up as a note — its
title comes from the first `# heading` or the filename, its date from the
file's mtime. It only gains real frontmatter once you touch it through shiki
(rename/edit); until then it's left exactly as it was on disk.

### Config (`~/.config/shiki/`)

```
~/.config/shiki/
├── config.toml            # general configuration (keybindings, theme, git, editor, snippets…)
├── shiki.log              # persistent status/log history (leader+l to view, x to clear)
├── capture.port           # port the capture daemon is listening on (only while a TUI has it enabled)
├── last-capture.toml      # backs `shiki capture --undo` — removed once undone
├── trash/                 # deleted notes/folders, restorable with leader+u (see below)
│   └── <notebook>/
└── templates/             # templates
    ├── default.md
    ├── daily.md
    └── meeting.md
```

Deleting a note or folder (`d` in NOTES scope) moves it here instead of removing it outright, so
leader+`u` can put it right back — see the `[keybindings.global]` table above. Same collision
reasoning as `shiki.log`: this lives in the config dir, not the data dir, since the data dir's top
level is the set of notebooks themselves (user-named directories), so a fixed name placed there
could collide with one.

### Note format (Markdown + YAML frontmatter)

```markdown
---
title: My note
date: 2026-07-22
tags: [rust, tui, ideas]
aliases: [My old title]
notebook: personal
links: [[another-note]], [[third-link]]
template: default
---

# My note

Content in **markdown**.

- List of items
- Code: `let x = 1;`

[[wikilink]] to another note — navigable from the TUI.
```

`aliases` is optional and Obsidian-compatible: every entry resolves like the title does (same
case-insensitive match plus slug fallback) wherever wikilinks are resolved, so links written against
an old name keep working after a rename. The key is omitted entirely from serialization when empty,
so notes that never use aliases round-trip byte-stable.

Wikilinks also tolerate Obsidian's sub-address syntax — `[[note#heading]]` and `[[note^block-id]]`
resolve to `note` everywhere (the suffix is stripped before matching, never treated as part of the
target text).

Notebooks also tolerate `.txt`, `.mdx`, `.qmd`, `.rmd`, and `.markdown` files alongside `.md` when
listing/reading notes — a notebook pointed at an existing non-shiki directory shows those too
instead of silently hiding them: an Obsidian vault commonly has `.txt`/`.mdx`, a Quarto
scientific-publishing project uses `.qmd`, R Markdown (Quarto's direct predecessor, same
community) uses `.rmd`, and some static-site generators (e.g. Jekyll) default to the verbose
`.markdown` spelling. All of these are just Markdown with optional YAML frontmatter under a
different name — the exact shape shiki already parses, no extra format-specific logic. The
extension match is case-insensitive (R Markdown's real convention is capital-R `.Rmd`, not
`.rmd`), but new notes are still always created as `.md`; renaming a non-`.md` note preserves its
original extension, original case included. Dot-directories are never listed or descended into —
beyond shiki's own `.git`, that keeps an adopted vault's `.obsidian/` (settings), `.trash/`, and
friends from showing up as notebook folders.

Beyond that built-in list, `general.note_extra_extensions` (Settings modal → GENERAL →
`note_extra_extensions`, a comma-separated list, e.g. `py, org`) lets a notebook also treat
arbitrary extra file types — source code, plain text, anything else already shaped like "content
with optional YAML frontmatter" — as notes. Matched case-insensitively; a leading dot typed by
habit (`.py` vs `py`) is tolerated. Empty by default: this is for genuinely user-chosen formats,
not something shiki opts a notebook into on its own. Editing it in the Settings modal takes effect
immediately, no restart needed.

---

## Included themes (37 built-in)

- **Catppuccin** — Mocha
- **Tokyo Night** — Night
- **Gruvbox** — Dark, Light, each with Hard/Soft contrast variants
- **Solarized** — Dark
- **Nord**
- **Dracula**
- **One Dark**
- **Monokai**
- **League of Legends** — LoL (Jinx), LoL (Teemo), LoL (Ahri)
- **Video games** — Pokémon (Pikachu/Charizard/Gengar), Zelda, Portal, Super Mario (+ Luigi),
  Overwatch, Halo, Stardew Valley
- **Hacker / cyberpunk** — Matrix, Cyberpunk 2077, Arasaka, Synthwave, Tron, Fallout Terminal,
  Blade Runner, Doom, Ghost in the Shell, Mr. Robot
- **Default** — inherits the terminal's own colors (fallback; `bg`/`fg`/`border` are
  `"reset"`, accents use the terminal's native ANSI colors) instead of imposing a
  fixed palette
- **Auto** — follows the terminal's live light/dark scheme, switching between the
  configured `auto_dark` and `auto_light` palettes without a restart (the TUI
  re-reads the terminal background over OSC 11 while idle; unsupported terminals
  stay on the dark half)

The list is grouped by family in the picker (Classic / Games / Hacker / LoL / System, with
`default` last); the theme picker (leader+`c`) has a live filter box, so with 37 built-in palettes
plus the `auto` mode you just type to narrow it down.

Each theme defines ~20 configurable color slots:
`bg`, `fg`, `accent`, `selection`, `border`, `statusbar`,
`highlight`, `error`, `warning`, `success`, `inactive`,
`scrollbar`, `tab_active`, `tab_inactive`, etc. Slots accept `#rrggbb` hex,
the terminal's native ANSI names (`red`, `blue`, `cyan`, `darkgray`, …), or
`"reset"` to inherit the terminal's own default for that slot. `selection`
additionally accepts `"auto"` — a 20%-alpha blend of `fg` over `bg`; the
`default` theme uses it (querying the terminal's real fg/bg over OSC 10/11,
falling back to a fixed gray when the terminal doesn't answer) so the
selected-row band always matches the system color scheme instead of a fixed
ANSI gray that can clash with it.

---

## Configuration (`config.toml`)

```toml
[general]
default_notebook = "personal"
editor = "nvim"
daily_template = "daily"
# When true, `i` opens the OS's detected favorite editor (env $VISUAL/$EDITOR,
# then the desktop's default text/plain handler) instead of the inline editor.
use_favorite_editor = false
# When true, the TUI listens on a local loopback port so external
# `shiki capture "text"` invocations land here live instead of only
# writing to disk unnoticed. `shiki capture` itself always works either
# way — this only controls whether an already-open TUI finds out
# immediately. On by default; toggle from leader+s -> GENERAL.
enable_capture_daemon = true
# When true, click-and-drag over a note's body in PREVIEW selects text and
# copies it to the clipboard (OSC 52, same mechanism as the logs modal's
# `y`/`c`) as soon as the mouse button is released.
mouse_drag_selection = true
# Optional override for the notebooks root directory. Set this to an
# absolute path to an existing folder of markdown notes (e.g. an Obsidian
# vault) to use it as the notebooks root instead of the platform default
# (~/.local/share/shiki/). Notebooks are subdirectories of this path.
# data_dir = "/Users/me/my-obsidian-vault"
# When true, text-input prompts that have one (e.g. new notebook) show a
# small hint line explaining non-obvious input, like pasting a git URL.
show_hints = true
# When true, quitting the TUI remembers exactly where you were — which
# notebook, which folder inside it, which note/folder was selected, and
# which panel (NOTEBOOKS/NOTES/PREVIEW) had focus — and the next launch
# restores it verbatim instead of always starting at the first notebook's
# root. A renamed/deleted notebook or moved note is silently ignored rather
# than erroring; the app just falls back to the default startup state.
remember_last_session = true
# Shows the "Buy Me a Coffee" segment in the footer (mouse-clickable).
show_coffee_link = true
# When true, deleting a note/folder (including a Visual-mode batch delete)
# skips the confirm dialog and deletes immediately — still restorable via
# leader+`u`. Doesn't apply to notebook delete, which asks a real
# delete-vs-untrack question, not a plain yes/no safety gate.
skip_delete_confirm = false
# Shows each note's date next to its title in the NOTES list (same as the
# notes-scope `D` toggle — this is just its persisted default).
show_dates = false
# Typing `[[` in the inline editor opens the wikilink autocomplete menu.
wikilink_autocomplete = true
# Typing `@` in the inline editor opens a due-date/recurrence suggestion
# menu (@due(today)/@due(tomorrow)/weekday names/@every(...)). The same
# entries always show up under the `/`-menu regardless of this setting.
due_date_autocomplete = true
# Creating a new daily note appends a "## Due today" section listing
# pending/overdue tasks across every notebook (only on creation).
daily_agenda = true
# Hides char/word count, reading time, and note-count detail from the
# footer, leaving just the essentials — notebook, git status, editor mode.
compact_footer = false
# When true (default), every panel/popup draws its themed border. Off
# switches every one of them to no border at all — titles still show, since
# a panel's title reserves its own row independent of whether a border is
# actually drawn.
show_borders = true
# How long a footer status message stays visible before clearing itself.
status_message_timeout_secs = 2
# Width in columns of the notebook drawer (leader+`b`). Clamped against
# the frame's actual width at render time regardless of this value.
drawer_width = 30
# Whether the tasks view (leader+`t`) starts showing every task, including
# already-done ones, instead of just pending.
tasks_show_done_default = false
# "filename", "title", or "date" — which order the NOTES list sorts by on
# a fresh launch. The notes-scope `o` cycle still changes it for the rest
# of the session on top of whichever default this resolves to.
default_note_sort = "filename"
# Max entries kept in the logs modal (leader+`l`) and the persisted log
# file. Lowering this doesn't retroactively trim an existing log file.
log_history_limit = 500
# Days a deleted note/folder stays in the trash before being permanently
# purged at startup. 0 (the default) means never auto-purge.
trash_retention_days = 0
# Words-per-minute used for the footer's "N min read" estimate.
reading_wpm = 200
# How many rows PageUp/PageDown (and the mouse wheel) move at once, across
# every scrollable list/modal in the TUI.
page_step = 10
# When true (default), a `![alt](path)` image on its own line renders as
# terminal art in PREVIEW via `chafa` (external binary) — see the PREVIEW
# rendering section above. Off falls back to the icon+alt form.
preview_images = true
# Absolute path to a `chafa` binary that isn't on $PATH (empty = look it up).
chafa_path = ""
# Fraction of the preview panel's width the art is drawn at (0.0, 1.0].
preview_image_scale = 0.5
# Notebook-root folder pasted images (Ctrl+V, or Alt+V/F9 on terminals that
# reserve Ctrl+V) are saved into; the inserted link resolves from any depth.
attachments_dir = "attachments"
# When true, switching to a notebook that has a remote configured triggers
# a background pull automatically (same spinner as manual `p`), once per
# notebook per session. Off by default: this puts a network call behind
# plain navigation, which otherwise never touches the network at all.
auto_pull_on_switch = false
# When true, a background thread scans every notebook for @due(...) tasks
# due today or overdue and fires a real OS desktop notification for each,
# once per calendar day — works in the TUI and headless via `shiki daemon`.
enable_reminders = true
# How often (seconds) the reminder checker re-scans while enabled.
reminder_check_interval_secs = 300

[keybindings]
leader = "space"
quit = "q"

[keybindings.global]
theme_picker = "c"
global_search = "g"
tags_panel = "T"
logs = "l"
toggle_favorite_editor = "e"
check_update = "U"
drawer = "b"
undo_delete = "u"
settings = "s"
scratchpad = "p"
# Same links modal as [keybindings.preview]'s own binding, from any panel.
links = "B"
# Global tasks view — every checkbox task in every notebook.
tasks_panel = "t"
# Dataview-style query modal over frontmatter — same engine as `shiki query`.
query_panel = "q"
publish = "P"
# Same HTML/Markdown bundling as `shiki export`.
export = "x"
# Full-screen single-panel layout, hiding NOTEBOOKS/NOTES — a true toggle.
zen_mode = "z"

[keybindings.notebooks]
new = "a"
rename = "r"
delete = "d"
sync = "s"
pull = "p"
pull_all = "P"
set_remote = "R"
push = "u"
# Git dashboard — branches, log and diff of the selected notebook.
git_dash = "G"

[keybindings.notes]
new = "a"
new_folder = "f"
rename = "r"
delete = "d"
edit_inline = "i"
edit_external = "E"
search = "/"
daily_note = "t"
move_to_notebook = "m"
sort = "o"
tree_view = "T"
toggle_dates = "D"
visual = "v"
copy_entries = "y"
# Metadata editor — tags plus custom frontmatter fields, add/edit/delete.
metadata = "M"

[keybindings.preview]
edit_inline = "i"
edit_external = "E"
history = "H"
# Working-tree diff of the selected note.
diff = "d"
links = "L"
outline = "o"
# Same metadata editor as NOTES scope, bound here too.
metadata = "M"

[theme]
name = "gruvbox-dark"
icons = true  # false falls back to plain text — no Nerd Font glyphs anywhere
# `name = "auto"` follows the terminal's own light/dark scheme in real time:
# auto_dark is used while the terminal background is dark, auto_light while it
# is light. The TUI re-reads the background over OSC 11 while idle (never while
# you're typing), so switching the terminal/OS theme re-themes shiki without a
# restart. Unsupported terminals stay on auto_dark.
auto_dark = "gruvbox-dark"
auto_light = "gruvbox-light"
# Every one of a theme's 19 color slots can be overridden individually —
# accent, bg, fg, selection, border, statusbar, highlight, error, warning,
# success, inactive, scrollbar, tab_active, tab_inactive, panel_title,
# cursor, link, tag, muted. Override as many or as few as you want; anything
# left unset falls back to `name`'s own value for that slot. A couple of
# examples:
# accent = "blue"
# bg = "#1e1e2e"
# fg = "#cdd6f4"
#
# `shiki theme create [--from <theme>]` scaffolds *all 19* here at once,
# copied from a real palette (defaulting to whichever theme is active) —
# a starting point to edit slot-by-slot instead of hand-typing hex codes
# from scratch with no example to copy from.
#
# Per-notebook theme customization — base theme, all 19 colors, and icons —
# lives under `[notebooks.<name>]` instead (see below), not here: every
# notebook can be fully, independently themed, not just given a different
# base palette name.

[git]
auto_commit = true
auto_push = false
commit_prefix = "shiki: "
remote = "origin"
branch = "main"
sign_commits = false
auto_sync = false
auto_sync_every = 5
# Auto-configures a notebook's remote on creation (plain name, not a pasted
# URL) — "{notebook}" is replaced with the new notebook's name. The remote
# still has to already exist on that server; this doesn't create one via
# any hosting provider's API. Empty (the default) means don't auto-configure
# anything.
remote_template = ""
# remote_template = "git@git.example.com:notes/{notebook}.git"

# Native note editor (Mode::Edit) UX — every key here is independently
# toggleable from the EDITOR tab in Settings (leader+`s`); the mostly-additive
# conveniences default to true, the ones that change existing behavior
# (clipboard wiring, line-number gutter, multi-cursor, Ctrl+A select-all,
# typewriter scrolling) default to false.
[editor]
mouse_selection = true   # click to position, drag/double/triple-click to select
find_replace = true      # Ctrl+F opens a find/replace bar in the editor
os_clipboard = false     # Ctrl+C/X/V use the real OS clipboard (falls back to OSC 52)
select_all_ctrl_a = false  # Ctrl+A selects everything instead of "start of line"
line_numbers = false     # shows a line-number gutter
multi_cursor = false     # Alt+Click adds a cursor, Ctrl+D adds the next occurrence
auto_list_continue = true  # Enter continues a list/checkbox line; empty item exits it
format_shortcuts = true    # Ctrl+B / Ctrl+Alt+I wrap the selection in bold/italic
auto_pair_brackets = true  # typing ( ` " wraps the selection or inserts an empty pair
paste_url_as_link = true   # pasting a URL over a selection wraps it as a markdown link
paste_images = true        # Ctrl+V/Alt+V/F9 with an image saves it to attachments/ and inserts the link
snippet_expand_tab = true  # Tab expands a matching snippet trigger
typewriter_scroll = false  # keeps the cursor's line vertically centered while typing
move_line = true          # Alt+Up/Alt+Down move the current line past its neighbor
duplicate_line = true     # Alt+D duplicates the current line
block_indent_select = true  # Tab/Shift+Tab with a selection indent/outdent every line it spans
insert_timestamp = true   # Ctrl+D inserts today's date (YYYY-MM-DD) at the cursor
timestamp_with_time = false  # Ctrl+D also appends the current time (HH:MM)
spellcheck = false        # Ctrl+E spells-checks the buffer via `hunspell` (external binary)
spellcheck_lang = ""      # hunspell -d dictionary (e.g. "es_ES"); empty = system default

# PDF export (`shiki publish`, leader+`P`) — pdf_theme picks one of
# go-pretty-pdf's 17 built-in themes: default, minimal, modern, classic,
# corporate, dark, academic, editorial, sepia, terminal, blueprint, ivy,
# government, resume, legal, latex, gruvbox. Cyclable from the EXPORT tab
# in Settings. export_dir relocates where PDFs land (empty = the app's own
# data dir); ask_export_path prompts for the exact save path on every
# publish instead of silently writing there.
[export]
pdf_theme = "default"
# export_dir = ""       # save PDFs elsewhere instead of the app's data dir
# ask_export_path = true  # prompt for the save path on every publish

# Optional per-notebook overrides of [git] — anything left unset here falls
# back to the global values above.
#
# Each notebook can also have an independent `path`, pointing it at any
# existing directory on disk instead of the default location under the
# data directory. Useful for linking Obsidian vault subfolders or other
# existing markdown collections as notebooks without moving files.
[notebooks.alcateia]
path = "/Users/me/obsidian-vaults/alcateia"
# Standard git overrides work alongside path:
auto_sync = true

[notebooks.work]
auto_sync = true
auto_sync_every = 3
auto_push = true
# Full per-notebook theme customization — a base theme name, individual
# color-slot overrides (any of the same 19 slots `[theme]` above supports),
# and its own icons toggle, all independent of the global theme and of every
# other notebook. Set via the theme picker (leader+`c`, while this notebook
# is selected), `shiki theme set <theme> --notebook work`, or
# `shiki theme create --from <theme> --notebook work` (scaffolds all 19
# color keys at once, same as the global version). Settings → NOTEBOOKS →
# work → `icons` cycles the icons override in place; unset falls back to
# the global `[theme] icons`. Settings → NOTEBOOKS → work also has an
# "apply to all" action (`A`) that clones this notebook's fully-resolved
# theme — base name, colors, and icons — onto every other notebook at once,
# for "maximum customization, everywhere" in one shot.
theme_name = "nord"
theme_icons = true
# accent = "#88c0d0"
# bg = "#2e3440"
# Encrypts every note at rest with a passphrase (prompted, never stored here
# or anywhere else — see "Encryption at rest" above). No global default to
# inherit from; this is opt-in per notebook, managed via `shiki notebook
# encrypt/decrypt/upgrade/rekey <name>` or Settings → NOTEBOOKS, not by hand-editing
# this.
# encrypt = true
# `hidden` is set automatically when "delete notebook" is answered with "just
# remove the reference": the directory on disk is left untouched, the notebook
# just stops being listed. Un-hide it from Settings → NOTEBOOKS (drill into
# the `(hidden)` entry and clear the flag), not by hand-editing here.

# Custom entries for the inline editor's `/`-menu, keyed by trigger. Empty by
# default — the built-in commands (h1/h2/h3/bold/italic/code/math/table/check/
# quote/divider/date/tags/frontmatter/bullet/numbered/link/image/note/warning/
# details) aren't listed here at all, only your own additions/overrides.
# `label` falls back to the trigger when omitted; `body` supports
# {{title}}/{{date}}/{{time}}/{{notebook}} (substituted the same way note
# templates are) plus a {{cursor}} marker for where the cursor lands after
# insertion.
[snippets.callout]
label = "Info callout"
body = "> **Info:** {{cursor}}"

# Same trigger as a built-in (case-insensitive) replaces it instead of
# adding a duplicate — every command in the menu is customizable this way.
[snippets.h1]
body = "# [{{title}}] {{cursor}}"

# Named, saved `shiki query` DSL strings — run one with `shiki query --saved <name>`.
# Same Dataview-style language as the leader+`q` modal and the literal CLI arg.
[queries]
# due-soon = "where due < today sort due asc"
```

---

## Design principles

1. **A single binary** — `shiki` does everything, CLI and TUI.
2. **Plain text** — notes are `.md` with frontmatter. Nothing proprietary.
3. **Git native** — each notebook is its own repo. Commit, push, pull from the app.
4. **No phases** — everything here is implemented in full. There's no "Phase 2".
5. **Fast** — Rust + ratatui. Sub-millisecond renders.
6. **Configurable** — keybindings, themes, editor, all in TOML.
7. **Yazi-inspired** — three panels, modal, which-key, single-threaded event loop.
