<script lang="ts">
  import { onMount } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { check } from "@tauri-apps/plugin-updater";
  import { highlightPreviewCode } from "./lib/hljsLazy";
  import { api, pickFolder } from "./lib/api";
  import type { NotebookInfo, NoteInfo, RenderedNote, GitStatus } from "./lib/api";
  import Onboarding from "./lib/Onboarding.svelte";
  import type { Component } from "svelte";
  import WhichKey from "./lib/WhichKey.svelte";
  import Dropdown from "./lib/Dropdown.svelte";
  import GlobalSearch from "./lib/GlobalSearch.svelte";
  import Outline from "./lib/Outline.svelte";
  import ThemePicker from "./lib/ThemePicker.svelte";
  import TagsPanel from "./lib/TagsPanel.svelte";
  import GitDashboard from "./lib/GitDashboard.svelte";
  import TasksPanel from "./lib/TasksPanel.svelte";
  import LinksPanel from "./lib/LinksPanel.svelte";
  import HistoryPanel from "./lib/HistoryPanel.svelte";
  import Drawer from "./lib/Drawer.svelte";
  import DiffPanel from "./lib/DiffPanel.svelte";
  import TreeView from "./lib/TreeView.svelte";
  import MetadataPanel from "./lib/MetadataPanel.svelte";
  import LogsPanel from "./lib/LogsPanel.svelte";
  import QueryPanel from "./lib/QueryPanel.svelte";
  import Settings from "./lib/Settings.svelte";
  import type { DiffLineInfo } from "./lib/api";
  import { input, initKeyMaps, handleKey, nextFocus } from "./lib/input.svelte";
  import { dispatchAction } from "./lib/actions";
  import type { ActionHandlers } from "./lib/actions";
  import type { Action, Focus } from "./lib/keymaps";
  import { wordCount, readingTimeMinutes, gitStatusKind, gitStatusSuffix } from "./lib/statusBar";
  import { invalidateWikilinkCache } from "./lib/wikilinkCompletion";
  import { loadUiState, patchUiState } from "./lib/uiState";

  // ---- app state ----
  let config: any = $state(null);
  let loadError: string = $state("");
  let notebooks: NotebookInfo[] = $state([]);
  let activeNb: string | null = $state(null);
  let notes: NoteInfo[] = $state([]);
  let searchQuery: string = $state("");
  let selectedPath: string | null = $state(null);
  let rendered: RenderedNote | null = $state(null);
  let previewError: string = $state("");
  let editing: boolean = $state(false);
  let editorContent: string = $state("");
  let git: GitStatus | null = $state(null);
  let statusMsg: string = $state("");
  let appVersion: string = $state("");
  // False until the notebook list has been read once: without it the empty
  // initial `notebooks` array made the Onboarding card flash on every
  // launch, before the first IPC call had even answered.
  let booted: boolean = $state(false);

  // ---- encrypted notebooks / app lock ----
  // Mirrors the Rust-side passphrase cache: this map only decides what the
  // UI shows (lock prompt, lock icons). The secret itself lives in the Rust
  // process and never comes back out to the webview.
  let unlockedNbs: Record<string, boolean> = $state({});
  let unlockOpen = $state(false);
  let unlockTarget: string | null = $state(null);
  let unlockValue = $state("");
  let unlockError = $state("");
  let unlockRemember = $state(false);
  let unlockKeyringAvailable = $state(false);
  let unlockKeyringHas = $state(false);
  // Idle lock: covers the app and drops every cached passphrase. Only arms
  // when a notebook is actually unlocked (nothing to protect otherwise; the
  // OS screen lock is the right tool for the rest).
  let locked = $state(false);
  let lockValue = $state("");
  let lockError = $state("");
  let lockKeyringHas = $state(false);
  const IDLE_LOCK_MS = 5 * 60_000;
  let idleTimer: ReturnType<typeof setTimeout> | undefined;
  let lastActivity = 0;

  // ---- lazy-loaded editor (CodeMirror + all its language/completion
  // extensions is the single biggest chunk in the whole app — deferring it
  // out of the main bundle means browsing/reading notes doesn't pay for it
  // at all until an edit is actually about to happen) ----
  let EditorPane: Component<any> | null = $state(null);
  let editorPanePromise: Promise<Component<any>> | null = null;
  function ensureEditorPane(): Promise<Component<any>> {
    if (!editorPanePromise) {
      editorPanePromise = import("./lib/EditorPane.svelte").then((m) => {
        EditorPane = m.default as Component<any>;
        return EditorPane;
      });
    }
    return editorPanePromise;
  }

  // ---- keyboard navigation state (mirrors shiki-tui's Focus + selection) ----
  let notebooksSelected = $state(0);
  let notesSelected = $state(0);
  let searchInputEl: HTMLInputElement | undefined = $state();
  let previewEl: HTMLDivElement | undefined = $state();
  let notesListEl: HTMLUListElement | undefined = $state();
  let notebooksListEl: HTMLUListElement | undefined = $state();

  // j/k moves the selection, not the scroll position — keep the selected
  // row in view when it walks past the edge of the list (the TUI does this
  // as part of its own list rendering).
  $effect(() => {
    void notesSelected;
    notesListEl?.querySelector<HTMLElement>("li.selected")?.scrollIntoView({ block: "nearest" });
  });
  $effect(() => {
    void notebooksSelected;
    notebooksListEl?.querySelector<HTMLElement>("li.selected")?.scrollIntoView({ block: "nearest" });
  });

  // Any real input resets the idle clock; if a notebook's passphrase is
  // cached when it runs out, the app locks itself (see `idleLock`). Set up
  // once, torn down with the component.
  $effect(() => {
    const events = ["keydown", "mousedown", "mousemove", "wheel", "touchstart", "focus"] as const;
    for (const ev of events) window.addEventListener(ev, onActivity, { passive: true });
    resetIdleTimer();
    return () => {
      for (const ev of events) window.removeEventListener(ev, onActivity);
      if (idleTimer) clearTimeout(idleTimer);
    };
  });

  // ---- persisted UI state (last notebook/note, view toggles) ----
  const savedUi = loadUiState();
  // One-shot: the note saved from the last session is re-selected once its
  // notebook's list arrives.
  let restorePending = false;

  // ---- view-only toggles (Action::ToggleZenMode / SortNotes / ToggleDates) ----
  let zenMode = $state(false);
  const SORT_ORDERS = ["date-desc", "date-asc", "title-asc", "title-desc"] as const;
  type SortOrder = (typeof SORT_ORDERS)[number];
  let sortOrder: SortOrder = $state(
    SORT_ORDERS.includes(savedUi.sortOrder as SortOrder) ? (savedUi.sortOrder as SortOrder) : "date-desc",
  );
  let showDates = $state(savedUi.showDates ?? true);

  function toggleZenMode() {
    zenMode = !zenMode;
    if (zenMode) input.focus = "preview"; // the only panel still visible
  }

  function cycleSortOrder() {
    const i = SORT_ORDERS.indexOf(sortOrder);
    sortOrder = SORT_ORDERS[(i + 1) % SORT_ORDERS.length];
    patchUiState({ sortOrder });
    setStatus(`sorted by ${sortOrder.replace("-", " ")}`);
  }

  function toggleShowDates() {
    showDates = !showDates;
    patchUiState({ showDates });
  }

  function sortNotesBy(list: NoteInfo[], order: SortOrder): NoteInfo[] {
    const sorted = [...list];
    switch (order) {
      case "date-desc":
        return sorted.sort((a, b) => b.date.localeCompare(a.date));
      case "date-asc":
        return sorted.sort((a, b) => a.date.localeCompare(b.date));
      case "title-asc":
        return sorted.sort((a, b) => a.title.localeCompare(b.title));
      case "title-desc":
        return sorted.sort((a, b) => b.title.localeCompare(a.title));
    }
  }

  function setStatus(msg: string) {
    statusMsg = msg;
    // Same "every status message funnels through one place" convention the
    // TUI's own `App::set_status` has — persisted so a message that
    // already scrolled past the footer is still readable in the logs
    // modal. Fire-and-forget: a failed write shouldn't block anything the
    // status message itself was reporting.
    void api.appendLog(msg);
  }

  function clamp(n: number, lo: number, hi: number): number {
    return Math.max(lo, Math.min(hi, n));
  }

  function setFocus(f: Focus) {
    input.focus = f;
  }

  function moveSelection(delta: number) {
    if (input.focus === "notebooks") {
      if (notebooks.length === 0) return;
      const next = clamp(notebooksSelected + delta, 0, notebooks.length - 1);
      // Also select on a same-index move: the very first j/k press on a
      // freshly loaded panel has next === current (nothing to move to, e.g.
      // a single-item list) but nothing may be selected yet either — that
      // first press must still select, not silently no-op.
      if (next !== notebooksSelected || activeNb !== notebooks[next].name) void selectNotebook(notebooks[next].name);
    } else if (input.focus === "notes") {
      if (filteredNotes.length === 0) return;
      const next = clamp(notesSelected + delta, 0, filteredNotes.length - 1);
      // Grow the materialized window before selecting a row it doesn't
      // include yet (j/k can outrun the scroll sentinel).
      if (next >= notesLimit) notesLimit = Math.min(filteredNotes.length, next + NOTES_PAGE);
      if (next !== notesSelected || selectedPath !== filteredNotes[next].path) void selectNote(filteredNotes[next].path);
    } else {
      previewEl?.scrollBy({ top: delta * 60 });
    }
  }

  function movePage(dir: 1 | -1) {
    if (input.focus === "preview") {
      previewEl?.scrollBy({ top: dir * (previewEl.clientHeight * 0.9 || 400) });
    } else {
      moveSelection(dir * 10);
    }
  }

  function moveSelectionHome() {
    if (input.focus === "notebooks" && notebooks.length) void selectNotebook(notebooks[0].name);
    else if (input.focus === "notes" && filteredNotes.length) void selectNote(filteredNotes[0].path);
    else previewEl?.scrollTo({ top: 0 });
  }

  function moveSelectionEnd() {
    if (input.focus === "notebooks" && notebooks.length) void selectNotebook(notebooks[notebooks.length - 1].name);
    else if (input.focus === "notes" && filteredNotes.length) {
      notesLimit = filteredNotes.length; // the last row must exist to be selected
      void selectNote(filteredNotes[filteredNotes.length - 1].path);
    } else previewEl?.scrollTo({ top: previewEl.scrollHeight });
  }

  function focusForward() {
    if (zenMode || input.mode === "visual") return; // entering/leaving a
    // folder or panel reloads the underlying list out from under the
    // visual anchor — same reasoning the TUI's own Mode::Visual guard has.
    if (input.focus === "notebooks") input.focus = "notes";
    else if (input.focus === "notes" && selectedPath) input.focus = "preview";
  }

  function focusBackward() {
    if (zenMode || input.mode === "visual") return;
    if (input.focus === "preview") input.focus = "notes";
    else if (input.focus === "notes") input.focus = "notebooks";
  }

  function cycleFocus() {
    if (zenMode || input.mode === "visual") return;
    input.focus = nextFocus(input.focus);
  }

  function actionHandlers(): ActionHandlers {
    return {
      NewNotebook: newNotebookPrompt,
      NewNote: () => {
        if (!activeNb) return;
        input.mode = "insert";
        newNoteOpen = true;
      },
      RenameNote: openRename,
      DeleteNote: askDelete,
      DailyNote: () => void daily(),
      JumpSearch: () => searchInputEl?.focus(),
      EditInline: () => {
        if (selectedPath) void openEditor();
      },
      SyncNotebook: () => void gitCommit(),
      PushNotebook: () => void gitPush(),
      CheckForUpdate: () => void checkForUpdate(),
      ToggleZenMode: toggleZenMode,
      SortNotes: cycleSortOrder,
      ToggleDates: toggleShowDates,
      GlobalSearch: () => (input.overlay = "globalSearch"),
      ShowOutline: () => {
        if (selectedPath) input.overlay = "outline";
      },
      ThemePicker: () => (input.overlay = "themePicker"),
      ToggleTags: () => (input.overlay = "tags"),
      ShowGitDash: () => (input.overlay = "gitDash"),
      PullNotebook: () => void pullNotebook(),
      PullAllNotebooks: () => void pullAllNotebooks(),
      SetRemote: openSetRemote,
      ToggleTasks: () => (input.overlay = "tasks"),
      ShowLinks: () => {
        if (selectedPath) input.overlay = "links";
      },
      ShowHistory: () => {
        if (selectedPath) input.overlay = "history";
      },
      ShowWorkingDiff: () => void showWorkingDiff(),
      UndoDelete: () => void undoDelete(),
      NewFolder: openNewFolder,
      MoveNote: openMoveNote,
      RenameNotebook: openRenameNotebook,
      DeleteNotebook: askDeleteNotebook,
      ToggleDrawer: () => (input.showDrawer = !input.showDrawer),
      EditExternal: () => void openExternalEditor(),
      ToggleFavoriteEditor: () => void toggleFavoriteEditor(),
      ToggleTreeView: () => (input.overlay = "tree"),
      EditMetadata: () => {
        if (selectedPath) input.overlay = "metadata";
      },
      ToggleVisual: toggleVisualMode,
      CopyEntries: openCopyEntries,
      Scratchpad: openScratchpad,
      ShowLogs: () => (input.overlay = "logs"),
      ToggleQuery: () => (input.overlay = "query"),
      ExportNotebook: openExport,
      PublishNotebook: () => void publishNotebook(),
      ToggleSettings: () => (input.showSettings = !input.showSettings),
    };
  }

  function onSettingsSaved(newConfig: any) {
    config = newConfig;
    setStatus("settings saved");
  }

  async function onMetadataSaved() {
    setStatus("metadata saved");
    await refresh();
    if (selectedPath) await selectNote(selectedPath);
  }

  async function onNoteReverted() {
    if (!selectedPath) return;
    setStatus("reverted");
    await refresh();
    await selectNote(selectedPath);
  }

  let diffLines: DiffLineInfo[] = $state([]);

  async function showWorkingDiff() {
    if (!activeNb || !selectedPath) return;
    try {
      const lines = await api.workingDiff(activeNb, selectedPath);
      if (lines.length === 0) {
        // Same "d always answers what changed here, either way" the TUI's
        // own ShowWorkingDiff does — nothing pending means history is the
        // more useful answer than an empty diff popup.
        input.overlay = "history";
        return;
      }
      diffLines = lines;
      input.overlay = "diff";
    } catch (e) {
      setStatus(String(e));
    }
  }

  async function jumpToGlobalHit(notebook: string, path: string) {
    if (notebook !== activeNb) await selectNotebook(notebook);
    if (activeLocked) return; // the unlock prompt is up; re-run the jump after
    await selectNote(path);
    input.focus = "preview";
  }

  async function jumpToNoteInCurrentNotebook(path: string) {
    await selectNote(path);
    input.focus = "preview";
  }

  function jumpToOutlineHeading(index: number) {
    const heading = previewEl?.querySelectorAll("h1, h2, h3, h4, h5, h6")[index];
    heading?.scrollIntoView({ block: "start" });
  }

  function dispatch(action: Action) {
    dispatchAction(action, { handlers: actionHandlers(), setStatus });
  }

  // One Escape priority order for the whole app, mirroring the TUI where Esc
  // always backs out of the innermost thing first: an open text prompt (they
  // all run in "insert" mode, where the global dispatcher deliberately
  // ignores keys, so without this Escape did nothing at all in them) → the
  // notes filter box. Overlays handle their own Escape.
  function cancelActiveModal(): boolean {
    if (unlockOpen) {
      closeUnlock();
      return true;
    }
    if (newNoteOpen) {
      closeNewNote();
      return true;
    }
    if (renameOpen) {
      closeRename();
      return true;
    }
    if (confirmOpen) {
      closeConfirm();
      return true;
    }
    if (newNotebookOpen) {
      closeNewNotebook();
      return true;
    }
    if (renameNotebookOpen) {
      closeRenameNotebook();
      return true;
    }
    if (setRemoteOpen) {
      closeSetRemote();
      return true;
    }
    if (newFolderOpen) {
      closeNewFolder();
      return true;
    }
    if (moveNoteOpen) {
      closeMoveNote();
      return true;
    }
    if (copyEntriesOpen) {
      closeCopyEntries();
      return true;
    }
    if (exportOpen) {
      closeExport();
      return true;
    }
    return false;
  }

  function onWindowKeydown(e: KeyboardEvent) {
    if (e.isComposing) return; // never steal Escape/keys from an IME
    if (e.key === "Escape" && input.mode === "insert" && !input.overlay) {
      if (document.activeElement === searchInputEl) {
        e.preventDefault();
        // First Escape clears the filter, a second one leaves the field —
        // same two-step back-out a browser's own search input gives.
        if (searchQuery) searchQuery = "";
        else {
          searchInputEl?.blur();
          input.mode = "normal";
        }
        return;
      }
      if (cancelActiveModal()) {
        e.preventDefault();
        return;
      }
    }
    handleKey(e, {
      moveSelection,
      moveSelectionHome,
      moveSelectionEnd,
      movePage,
      focusForward,
      focusBackward,
      cycleFocus,
      dispatch,
      cancelVisual,
    });
  }

  // ---- Visual mode (notes-scope v) ----
  let notesVisualAnchor: number | null = $state(null);

  function toggleVisualMode() {
    if (input.mode === "visual") {
      cancelVisual();
      return;
    }
    if (input.focus !== "notes" || filteredNotes.length === 0) return;
    notesVisualAnchor = notesSelected;
    input.mode = "visual";
  }

  function cancelVisual() {
    if (input.mode !== "visual") return;
    input.mode = "normal";
    notesVisualAnchor = null;
  }

  const visualRange = $derived.by((): [number, number] | null => {
    if (input.mode !== "visual" || notesVisualAnchor === null) return null;
    return [Math.min(notesVisualAnchor, notesSelected), Math.max(notesVisualAnchor, notesSelected)];
  });

  function isInVisualRange(i: number): boolean {
    return visualRange !== null && i >= visualRange[0] && i <= visualRange[1];
  }

  // ---- copy entries (Mode::Visual-only, notes-scope y) ----
  let copyEntriesOpen = $state(false);
  let copyEntriesValue = $state("");
  let copyEntriesPaths: string[] = $state([]);

  function openCopyEntries() {
    if (input.mode !== "visual" || !visualRange || !activeNb) return;
    const [lo, hi] = visualRange;
    copyEntriesPaths = filteredNotes.slice(lo, hi + 1).map((n) => n.path);
    copyEntriesValue = `${activeNb}/`;
    copyEntriesOpen = true;
    cancelVisual();
    input.mode = "insert";
  }

  function closeCopyEntries() {
    copyEntriesOpen = false;
    input.mode = "normal";
  }

  async function confirmCopyEntries() {
    if (!activeNb) return;
    const dest = copyEntriesValue.trim();
    if (!dest) return;
    let ok = 0;
    let failed = 0;
    for (const path of copyEntriesPaths) {
      try {
        await api.copyNote(activeNb, path, dest);
        ok++;
      } catch {
        failed++;
      }
    }
    setStatus(`copied ${ok} note(s) to ${dest}${failed ? `, ${failed} failed` : ""}`);
    closeCopyEntries();
    await refresh();
  }

  const TEMPLATE_OPTIONS = [
    { value: "default", label: "default" },
    { value: "daily", label: "daily" },
    { value: "meeting", label: "meeting" },
    { value: "bug", label: "bug" },
    { value: "spec", label: "spec" },
    { value: "review", label: "review" },
    { value: "postmortem", label: "postmortem" },
    { value: "standup", label: "standup" },
    { value: "retro", label: "retro" },
    { value: "1on1", label: "1on1" },
    { value: "weekly", label: "weekly" },
    { value: "brainstorm", label: "brainstorm" },
    { value: "", label: "(empty)" },
  ];

  const EXPORT_FORMAT_OPTIONS = [
    { value: "html", label: "HTML" },
    { value: "md", label: "Markdown" },
  ];

  // ---- export notebook (leader+x) ----
  let exportOpen = $state(false);
  let exportFormat = $state("html");

  function openExport() {
    if (!activeNb) return;
    exportFormat = "html";
    exportOpen = true;
    input.mode = "insert";
  }

  function closeExport() {
    exportOpen = false;
    input.mode = "normal";
  }

  async function publishNotebook() {
    if (!activeNb) return;
    setStatus(`publishing '${activeNb}' to PDF…`);
    try {
      const path = await api.publishNotebook(activeNb);
      setStatus(`published to ${path}`);
    } catch (e) {
      setStatus(`publish error: ${String(e)}`);
    }
  }

  async function confirmExport() {
    if (!activeNb) return;
    try {
      const path = await api.exportNotebook(activeNb, exportFormat as "html" | "md");
      setStatus(`exported to ${path}`);
      closeExport();
    } catch (e) {
      setStatus(String(e));
    }
  }

  // ---- modal state ----
  let newNoteOpen = $state(false);
  let newNoteTitle = $state("");
  let newNoteTemplate = $state("default");
  let renameOpen = $state(false);
  let renameValue = $state("");
  let confirmOpen = $state(false);
  let confirmAction = $state<() => void>(() => {});
  let confirmLabel = $state("");
  // Every existing call site is a destructive delete and never sets these,
  // so the defaults preserve that behavior exactly — only the folder-import
  // git-init confirmation (a non-destructive "yes, set this up" prompt)
  // overrides them.
  let confirmButtonLabel = $state("Delete");
  let confirmDanger = $state(true);
  let newNotebookOpen = $state(false);
  let newNotebookName = $state("");
  // An array even for a single delete — `Mode::Visual`'s batch delete needs
  // to undo the *whole* batch, same as the TUI's `last_trash: Option<Vec<TrashedEntry>>`.
  let lastDeleted: { notebook: string; path: string; trashPath: string }[] = $state([]);
  let newFolderOpen = $state(false);
  let newFolderName = $state("");
  let moveNoteOpen = $state(false);
  let moveNoteValue = $state("");
  let renameNotebookOpen = $state(false);
  let renameNotebookValue = $state("");

  // ---- scratchpad (leader+p) ----
  let scratchpadOpen = $state(false);
  let scratchpadContent = $state("");
  let scratchpadStagedContent: string | null = $state(null);

  function openScratchpad() {
    scratchpadContent = "";
    scratchpadOpen = true;
    input.mode = "edit";
    void ensureEditorPane();
  }

  function discardScratchpad() {
    scratchpadOpen = false;
    input.mode = "normal";
  }

  function stageScratchpad(content: string) {
    scratchpadOpen = false;
    input.mode = "normal";
    scratchpadStagedContent = content;
    newNoteTitle = "";
    newNoteOpen = true;
    input.mode = "insert";
  }

  const defaultNotebook = $derived(config?.general?.default_notebook ?? "…");
  const activeNbInfo = $derived(notebooks.find((n) => n.name === activeNb) ?? null);
  const activeLocked = $derived(!!activeNbInfo?.encrypted && !unlockedNbs[activeNbInfo.name]);
  const filteredNotes = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    // Path as well as title/tags: a note filed under a folder is often
    // easier to find by where it lives ("meetings/2026") than by its title.
    const list = q
      ? notes.filter(
          (n) =>
            n.title.toLowerCase().includes(q) ||
            n.path.toLowerCase().includes(q) ||
            n.tags.some((t) => t.toLowerCase().includes(q)),
        )
      : notes;
    return sortNotesBy(list, sortOrder);
  });

  // ---- session caches + paginated notes list ----
  // Stale-while-revalidate: every list/render below paints the cached copy
  // immediately and then replaces it with the fresh answer, so revisiting a
  // notebook or note is instant without keeping stale content on screen
  // longer than one round trip. Cleared whenever secrets are locked.
  const notesCache = new Map<string, NoteInfo[]>();
  const renderCache = new Map<string, RenderedNote>();
  const RENDER_CACHE_MAX = 80;

  function cacheRender(key: string, value: RenderedNote) {
    if (renderCache.size >= RENDER_CACHE_MAX) {
      const oldest = renderCache.keys().next().value;
      if (oldest !== undefined) renderCache.delete(oldest);
    }
    renderCache.set(key, value);
  }

  /// Drops every cached plaintext artifact for one notebook (locking it).
  function dropCachesFor(name: string) {
    notesCache.delete(name);
    for (const key of [...renderCache.keys()]) {
      if (key.startsWith(`${name}:`)) renderCache.delete(key);
    }
  }

  // Only this many notes are materialized in the DOM at once; the sentinel
  // at the end of the list grows the window as it scrolls into view. The
  // underlying arrays stay complete, so selection/visual mode/actions still
  // operate over every note.
  const NOTES_PAGE = 150;
  let notesLimit = $state(NOTES_PAGE);
  let loadMoreEl: HTMLLIElement | undefined = $state();
  const visibleNotes = $derived(filteredNotes.slice(0, notesLimit));

  $effect(() => {
    void filteredNotes;
    notesLimit = NOTES_PAGE;
  });

  $effect(() => {
    const el = loadMoreEl;
    if (!el) return;
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          notesLimit = Math.min(filteredNotes.length, notesLimit + NOTES_PAGE);
        }
      },
      { root: notesListEl ?? null, rootMargin: "300px" },
    );
    io.observe(el);
    return () => io.disconnect();
  });

  const footerModeLabel = $derived(
    input.mode === "insert"
      ? "INSERT"
      : input.mode === "edit"
        ? "EDIT"
        : input.mode === "visual"
          ? `VISUAL${visualRange ? ` (${visualRange[1] - visualRange[0] + 1} selected)` : ""}`
          : null,
  );

  const footerMeta = $derived.by(() => {
    if (selectedPath && (input.focus === "notes" || input.focus === "preview") && rendered) {
      // Estimated from the rendered HTML (tags stripped), the same "good
      // enough for an estimate, not a publishing-grade counter" spirit as
      // shiki-tui's own word_count — the desktop app doesn't keep the raw
      // markdown body in memory outside of edit mode, only the rendered
      // preview, so this counts words, not markdown source.
      const text = rendered.html.replace(/<[^>]+>/g, " ");
      const words = wordCount(text);
      const wpm = (config?.general?.reading_wpm as number | undefined) ?? 200;
      return `${text.trim().length} chars · ${words} words · ${readingTimeMinutes(words, wpm)} min read`;
    }
    return `${notes.length} notes`;
  });

  const gitKind = $derived(git ? gitStatusKind(git) : "clean");
  const gitSuffix = $derived(git ? gitStatusSuffix(git) : "");
  const gitColorVar = $derived(
    gitKind === "dirty" ? "warning" : gitKind === "diverged" ? "accent" : "success",
  );

  // ---- theme (also used for the theme picker's live preview) ----
  let themeStyleEl: HTMLStyleElement | undefined;
  // Arrow-key browsing fires one preview request per move; only the newest
  // answer may paint, or a slow earlier one could land last and leave the
  // wrong palette on screen.
  let themeSeq = 0;

  async function applyTheme(name?: string) {
    // `activeNb` matters: per-notebook `theme_name`/`theme_overrides` layer on
    // top of the global theme, so the same call resolves differently after a
    // notebook switch.
    const mySeq = ++themeSeq;
    let css: string;
    try {
      css = await api.getThemeCss(name, activeNb);
    } catch {
      return; // keep the last good palette rather than painting nothing
    }
    if (mySeq !== themeSeq) return;
    if (!themeStyleEl) {
      themeStyleEl = document.createElement("style");
      themeStyleEl.setAttribute("data-shiki-theme", "active");
      document.head.appendChild(themeStyleEl);
    }
    themeStyleEl.textContent = css;
    // Repaint instantly on the next launch (main.ts reads this before mount)
    // instead of flashing the fallback palette while IPC answers.
    try {
      localStorage.setItem("shiki.theme-css", css);
    } catch {
      // Private mode / storage disabled: skip the cache, not the theme.
    }
    // Keep the native window/meta chrome in step with the palette instead of
    // leaving index.html's hardcoded color forever.
    const bg = /--bg:([^;]+);/.exec(css)?.[1];
    if (bg) document.querySelector('meta[name="theme-color"]')?.setAttribute("content", bg);
  }

  async function confirmTheme(name: string) {
    try {
      await api.setTheme(name);
      if (config) config.theme = { ...config.theme, name };
      await applyTheme(name);
      setStatus(`theme set: ${name}`);
    } catch (e) {
      setStatus(String(e));
    }
  }

  // Runs `task` once the browser is idle (with a hard timeout so it still
  // happens if the app never goes idle). Used for work that must not compete
  // with startup: the update check and the editor-chunk preload.
  function scheduleIdle(task: () => void) {
    if ("requestIdleCallback" in window) {
      window.requestIdleCallback(() => task(), { timeout: 5000 });
    } else {
      setTimeout(task, 1500);
    }
  }

  // ---- lifecycle ----
  onMount(async () => {
    try {
      // The three calls are independent (theme CSS, config, version) — one
      // round trip instead of three sequential awaits before the app is
      // interactive.
      const [, cfg, ver] = await Promise.all([applyTheme(), api.getConfig(), api.getAppVersion()]);
      config = cfg;
      appVersion = ver;
      if (config?.keybindings) initKeyMaps(config.keybindings);
      // Only the notebook list is awaited: the shell paints as soon as it
      // exists, and the first notebook's notes stream in after (see
      // `loadNotebooks`/`loadNotebookContent`).
      restorePending = true;
      await loadNotebooks({ deferSelection: true, preferSaved: true });
    } catch (e) {
      loadError = String(e);
    }
    booted = true;
    scheduleIdle(checkForUpdate);
    // Idle-time preload: the editor chunk isn't needed for the initial
    // browse-notes view at all, but fetching it while nothing else is
    // happening means even the *first* edit is instant instead of eating
    // the import cost.
    scheduleIdle(() => void ensureEditorPane());
  });

  // ---- notebooks ----
  async function loadNotebooks(opts: { deferSelection?: boolean; preferSaved?: boolean } = {}) {
    const wanted = (opts.preferSaved ? savedUi.notebook : undefined) ?? config?.general?.default_notebook ?? "";
    // Both reads are disk-heavy and independent: warm the default
    // notebook's note list while the notebook list itself is still loading.
    const preload = wanted ? api.listNotes(wanted).catch(() => null) : null;
    notebooks = await api.listNotebooks();
    if (notebooks.length === 0) return;
    const pick = notebooks.find((n) => n.name === wanted) ?? notebooks[0];
    const notesPromise = pick.name === wanted ? preload : null;
    if (opts.deferSelection) void selectNotebook(pick.name, notesPromise);
    else await selectNotebook(pick.name, notesPromise);
  }

  async function selectNotebook(name: string, preloadedNotes: Promise<NoteInfo[] | null> | null = null) {
    activeNb = name;
    // A notebook can carry its own `theme_name`/`theme_overrides` (or a
    // different `"auto"` resolution) — repaint from the backend's own
    // resolution instead of assuming the global palette still applies.
    void applyTheme();
    selectedPath = null;
    rendered = null;
    editing = false;
    git = null;
    notebooksSelected = Math.max(0, notebooks.findIndex((n) => n.name === name));
    notesSelected = 0;
    patchUiState({ notebook: name });
    const info = notebooks.find((n) => n.name === name);
    const cachedNotes = notesCache.get(name);
    // Paint the last known list instantly on a revisit… but never surface
    // cached plaintext for a notebook that is locked now.
    if (cachedNotes && (!info?.encrypted || isUnlocked(name))) notes = cachedNotes;
    if (info?.encrypted && !isUnlocked(name)) {
      // Don't even ask the backend to list it: without a passphrase every
      // read is an error. Prompt instead, and leave the pane in its locked
      // placeholder if the prompt is cancelled.
      listSeq++; // invalidate any listing still in flight for the old notebook
      notes = [];
      void openUnlock(name);
      return;
    }
    await loadNotebookContent(name, preloadedNotes);
    // Resume where the last session left off — startup only, one shot, and
    // only if the note still exists in this notebook.
    if (restorePending && savedUi.notebook === name) {
      restorePending = false;
      if (savedUi.note && notes.some((n) => n.path === savedUi.note)) await selectNote(savedUi.note);
    }
  }

  /// Notes + git status for `name`, newest request wins. Both reads start
  /// together, but the notes paint as soon as they land: git status only
  /// feeds the footer and must never delay the content. A failed listing
  /// reports through the status bar (like the TUI) instead of throwing into
  /// whatever fire-and-forget caller triggered it.
  async function loadNotebookContent(name: string, preloadedNotes: Promise<NoteInfo[] | null> | null = null) {
    const mySeq = ++listSeq;
    const gitPromise = api.gitStatus(name).catch(() => null);
    let listed: NoteInfo[] | null = null;
    let listError: unknown = null;
    try {
      listed = preloadedNotes ? await preloadedNotes : await api.listNotes(name);
      // A preload that ran before the notebook was unlocked fails; retry for
      // real now that it is.
      if (listed === null) listed = await api.listNotes(name);
    } catch (e) {
      listError = e;
    }
    if (mySeq !== listSeq || activeNb !== name) return;
    if (listed) {
      notes = listed;
      notesCache.set(name, listed);
    } else {
      notes = [];
      if (listError) setStatus(String(listError));
    }
    const status = await gitPromise;
    if (mySeq !== listSeq || activeNb !== name) return;
    git = status;
  }

  async function newNotebook(name: string) {
    await api.createNotebook(name);
    setStatus(`notebook "${name}" created`);
    await loadNotebooks();
  }

  // ---- notes ----
  // Monotonic request ids: selecting A then quickly B leaves A's slower
  // render response in flight; without this it could land after B's and
  // show A's content under B's selection. The last request always wins.
  let noteSeq = 0;
  let listSeq = 0;

  async function selectNote(path: string) {
    if (!activeNb) return;
    if (activeLocked) return; // locked notebook has no readable notes
    selectedPath = path;
    editing = false;
    previewError = "";
    patchUiState({ notebook: activeNb, note: path });
    notesSelected = Math.max(0, filteredNotes.findIndex((n) => n.path === path));
    // Keyboard selection can run past the materialized window before the
    // sentinel below ever scrolls into view.
    if (notesSelected >= notesLimit) {
      notesLimit = Math.min(filteredNotes.length, notesSelected + NOTES_PAGE);
    }
    const cacheKey = `${activeNb}:${path}`;
    const cached = renderCache.get(cacheKey);
    if (cached) {
      rendered = cached;
      highlightCode();
    }
    const mySeq = ++noteSeq;
    try {
      const result = await api.renderNote(activeNb, path);
      if (mySeq !== noteSeq) return;
      cacheRender(cacheKey, result);
      // The cached copy already painted this exact content; only touching
      // `rendered` when something changed avoids a pointless keyed re-render.
      if (cached?.html === result.html) return;
      rendered = result;
      highlightCode();
    } catch (e) {
      if (mySeq !== noteSeq) return;
      rendered = null;
      previewError = String(e);
    }
  }

  function highlightCode() {
    requestAnimationFrame(() => {
      // Scope every pass to the preview pane instead of the whole document:
      // overlays (palette, settings, panels) can hold hundreds of their own
      // code/pre nodes, and re-walking them on each note switch is pure
      // waste. `previewEl` is the only subtree this ever needs to touch.
      const root: ParentNode = previewEl ?? document;
      // Fire-and-forget: each fence's language module loads independently
      // and paints in as soon as it's ready, instead of blocking the
      // (synchronous, and far more common) image-src-rewrite + copy-button
      // wiring below on a network/disk-free but still async dynamic import.
      void highlightPreviewCode(root);
      root.querySelectorAll("img").forEach((img) => {
        const src = img.getAttribute("src");
        if (src && !src.startsWith("http") && !src.startsWith("data:") && !src.startsWith("asset:")) {
          img.setAttribute("src", convertFileSrc(src));
        }
      });
      enhanceCodeBlocks(root);
    });
  }

  // Quick-copy for both fenced (```) and inline (`) code, mirroring what
  // GitHub/VS Code's own rendered-markdown views do — the fast, low-friction
  // way to grab a snippet without first entering edit mode and selecting it
  // by hand. `{@html rendered.html}` is raw server-rendered HTML, so this
  // wires plain DOM listeners onto it (same pattern `highlightCode` already
  // uses for hljs/image-src rewriting) rather than anything Svelte-templated.
  // `root` is the preview subtree, not the whole document.
  function enhanceCodeBlocks(root: ParentNode) {
    root.querySelectorAll("pre").forEach((pre) => {
      const el = pre as HTMLElement;
      if (el.querySelector(":scope > .copy-code-btn")) return; // already wired
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "copy-code-btn";
      btn.textContent = "copy";
      btn.title = "Copy code";
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        const text = el.querySelector("code")?.textContent ?? "";
        void navigator.clipboard.writeText(text).then(() => {
          btn.textContent = "copied";
          btn.classList.add("copied");
          setTimeout(() => {
            btn.textContent = "copy";
            btn.classList.remove("copied");
          }, 1200);
        });
      });
      el.appendChild(btn);
    });

    root.querySelectorAll("code").forEach((code) => {
      const el = code as HTMLElement;
      if (el.parentElement?.tagName === "PRE" || el.dataset.copyWired) return; // fenced code: handled above
      el.dataset.copyWired = "1";
      el.classList.add("copyable-inline-code");
      el.title = "Click to copy";
      el.addEventListener("click", (e) => {
        e.stopPropagation();
        void navigator.clipboard.writeText(el.textContent ?? "").then(() => {
          el.classList.add("copied-flash");
          setTimeout(() => el.classList.remove("copied-flash"), 500);
        });
      });
    });
  }

  // TUI parity: a plain click on PREVIEW enters edit mode "everywhere,
  // including on top of a wikilink" (CLAUDE.md) — real `<a>` links, the
  // copy affordances above, and (if ever wired) task checkboxes are the
  // only carve-outs, so clicking them still does their own thing instead of
  // being swallowed into "start editing."
  function handlePreviewClick(e: MouseEvent) {
    const target = e.target as HTMLElement;
    if (target.closest("a, input, button, summary, .copyable-inline-code")) return;
    void openEditor();
  }

  async function openEditor() {
    if (!activeNb || !selectedPath) return;
    const nb = activeNb;
    const path = selectedPath;
    // Same "i opens the favorite editor instead when the setting is on"
    // behavior the TUI has — `E` (openExternalEditor) always uses the
    // statically configured editor regardless of this toggle.
    if (config?.general?.use_favorite_editor) {
      try {
        await api.openFavoriteEditor(nb, path);
        renderCache.clear(); // the favorite editor may rewrite the note
        setStatus("opened in favorite editor");
      } catch (e) {
        setStatus(String(e));
      }
      return;
    }
    try {
      // Runs concurrently with the IPC round trip rather than after it —
      // by the time the note content comes back, the editor chunk has
      // usually already finished loading too, so there's no added delay
      // in the common case despite the import being "on demand."
      const [note] = await Promise.all([api.readNote(nb, path), ensureEditorPane()]);
      // The selection moved while the read was in flight (fast j/k, a
      // palette jump) → opening this buffer now would edit the wrong note.
      if (activeNb !== nb || selectedPath !== path) return;
      editorContent = note.content;
      editing = true;
      input.mode = "edit";
    } catch (e) {
      setStatus(String(e));
    }
  }

  async function openExternalEditor() {
    if (!activeNb || !selectedPath) return;
    try {
      await api.openExternalEditor(activeNb, selectedPath);
      renderCache.clear(); // the external editor may rewrite the note
      setStatus("opened in external editor");
    } catch (e) {
      setStatus(String(e));
    }
  }

  async function toggleFavoriteEditor() {
    try {
      const enabled = await api.toggleFavoriteEditor();
      if (config) config.general = { ...config.general, use_favorite_editor: enabled };
      setStatus(`favorite editor ${enabled ? "on" : "off"}`);
    } catch (e) {
      setStatus(String(e));
    }
  }

  async function saveEditor(content: string) {
    if (!activeNb || !selectedPath) return;
    try {
      await api.saveNote(activeNb, selectedPath, content);
      editing = false;
      input.mode = "normal";
      setStatus("saved ✓");
      await refresh();
      await selectNote(selectedPath);
    } catch (e) {
      setStatus(String(e));
    }
  }

  async function createNote() {
    if (!activeNb) return;
    try {
      const tpl = newNoteTemplate || null;
      const info = await api.createNote(activeNb, newNoteTitle.trim(), tpl, null);
      newNoteOpen = false;
      newNoteTitle = "";
      // Reset here, not left to whichever branch runs next — the
      // scratchpad-staged branch below doesn't call `openEditor()` (which
      // is what used to reset it to "edit"), so mode was silently stuck on
      // "insert" after a scratchpad save with no further keys working.
      input.mode = "normal";
      await refresh();
      await selectNote(info.path);
      if (scratchpadStagedContent !== null) {
        // The scratchpad's own body replaces whatever the template just
        // wrote — Ctrl+S in the scratchpad means "this exact text becomes
        // the note," the title prompt only exists to name/place it.
        await api.saveNote(activeNb, info.path, scratchpadStagedContent);
        scratchpadStagedContent = null;
        await selectNote(info.path);
        setStatus("scratchpad saved as new note");
      } else {
        await openEditor();
      }
    } catch (e) {
      setStatus(String(e));
    }
  }

  async function daily() {
    if (!activeNb) return;
    try {
      const info = await api.dailyNote(activeNb);
      await refresh();
      await selectNote(info.path);
      setStatus("daily note opened");
    } catch (e) {
      setStatus(String(e));
    }
  }

  async function renameNote() {
    if (!activeNb || !selectedPath) return;
    try {
      await api.renameNote(activeNb, selectedPath, renameValue.trim());
      renameOpen = false;
      input.mode = "normal";
      setStatus("renamed (wikilinks updated)");
      await refresh();
      await selectNote(selectedPath);
    } catch (e) {
      setStatus(String(e));
    }
  }

  async function deleteNote() {
    if (!activeNb || !selectedPath) return;
    const trashPath = await api.deleteNote(activeNb, selectedPath);
    lastDeleted = trashPath ? [{ notebook: activeNb, path: selectedPath, trashPath }] : [];
    confirmOpen = false;
    input.mode = "normal";
    selectedPath = null;
    rendered = null;
    setStatus(trashPath ? "note deleted (u to undo)" : "note deleted");
    await refresh();
  }

  async function deleteBatch(paths: string[]) {
    if (!activeNb) return;
    const entries: typeof lastDeleted = [];
    let ok = 0;
    for (const path of paths) {
      const trashPath = await api.deleteNote(activeNb, path);
      if (trashPath) entries.push({ notebook: activeNb, path, trashPath });
      ok++;
    }
    lastDeleted = entries;
    confirmOpen = false;
    input.mode = "normal";
    selectedPath = null;
    rendered = null;
    setStatus(`deleted ${ok} note(s)${entries.length ? " (u to undo)" : ""}`);
    await refresh();
  }

  async function undoDelete() {
    if (lastDeleted.length === 0) {
      setStatus("nothing to undo");
      return;
    }
    const entries = lastDeleted;
    lastDeleted = [];
    try {
      for (const { notebook, path, trashPath } of entries) {
        await api.undoDeleteNote(notebook, path, trashPath);
      }
      setStatus(`restored ${entries.length} note(s)`);
      if (entries.some((e) => e.notebook === activeNb)) {
        await refresh();
        // Re-select the restored note (single-item undo only — a batch
        // restore has no one obvious note to land on) so an immediate
        // follow-up action (edit, external editor, ...) has something to
        // act on instead of silently no-op'ing on a null selection.
        if (entries.length === 1 && entries[0].notebook === activeNb) {
          await selectNote(entries[0].path);
        }
      }
    } catch (e) {
      setStatus(String(e));
    }
  }

  async function refresh() {
    if (!activeNb) return;
    const nb = activeNb;
    const mySeq = ++listSeq;
    invalidateWikilinkCache();
    // Anything on disk may have changed (a save, a pull, an external
    // editor), so cached renders are dropped before re-listing.
    renderCache.clear();
    const [notesResult, gitResult] = await Promise.allSettled([api.listNotes(nb), api.gitStatus(nb)]);
    // Superseded by a newer refresh/notebook switch (or the notebook changed
    // while this was in flight) → drop the stale answer.
    if (mySeq !== listSeq || activeNb !== nb) return;
    if (notesResult.status === "fulfilled") {
      notes = notesResult.value;
      notesCache.set(nb, notesResult.value);
    }
    git = gitResult.status === "fulfilled" ? gitResult.value : null;
  }

  async function gitCommit() {
    if (!activeNb) return;
    try {
      const msg = await api.gitCommit(activeNb, "desktop edit");
      setStatus(msg);
      await refresh();
    } catch (e) {
      setStatus(String(e));
    }
  }

  // The explicit "push now" override (leader-bound PushNotebook) — commit +
  // push regardless of the notebook's auto_push policy.
  async function gitPush() {
    if (!activeNb) return;
    try {
      const msg = await api.gitPush(activeNb, "desktop edit");
      setStatus(msg);
      await refresh();
    } catch (e) {
      setStatus(String(e));
    }
  }

  // ---- encrypted notebooks / app lock ----

  function isUnlocked(name: string): boolean {
    return unlockedNbs[name] === true;
  }

  async function openUnlock(name: string) {
    unlockTarget = name;
    unlockValue = "";
    unlockError = "";
    unlockRemember = false;
    unlockOpen = true;
    input.mode = "insert";
    try {
      unlockKeyringAvailable = await api.keyringAvailable();
      unlockKeyringHas = unlockKeyringAvailable && (await api.keyringHas(name));
    } catch {
      unlockKeyringAvailable = false;
      unlockKeyringHas = false;
    }
  }

  function closeUnlock() {
    unlockOpen = false;
    unlockTarget = null;
    unlockValue = "";
    unlockError = "";
    input.mode = "normal";
  }

  async function finishUnlock(name: string) {
    unlockedNbs = { ...unlockedNbs, [name]: true };
    unlockOpen = false;
    unlockTarget = null;
    input.mode = "normal";
    resetIdleTimer();
    if (activeNb === name) await loadNotebookContent(name);
  }

  async function submitUnlock() {
    if (!unlockTarget || !unlockValue) return;
    const name = unlockTarget;
    const passphrase = unlockValue;
    const remember = unlockRemember;
    unlockValue = ""; // never keep the secret in JS state after sending it
    unlockError = "";
    try {
      await api.unlockNotebook(name, passphrase, remember);
      await finishUnlock(name);
    } catch (e) {
      unlockError = String(e);
    }
  }

  async function unlockFromKeyring() {
    if (!unlockTarget) return;
    const name = unlockTarget;
    unlockError = "";
    try {
      await api.unlockNotebookFromKeyring(name);
      await finishUnlock(name);
    } catch (e) {
      unlockError = String(e);
    }
  }

  async function forgetKeyring() {
    if (!unlockTarget) return;
    try {
      if (await api.keyringForget(unlockTarget)) unlockKeyringHas = false;
    } catch (e) {
      unlockError = String(e);
    }
  }

  async function lockNotebookNow(name: string) {
    if (!(await api.lockNotebook(name))) return;
    const next = { ...unlockedNbs };
    delete next[name];
    unlockedNbs = next;
    dropCachesFor(name); // no cached plaintext outlives the passphrase
    setStatus(`locked '${name}'`);
    if (activeNb === name) {
      notes = [];
      selectedPath = null;
      rendered = null;
      void openUnlock(name);
    }
  }

  function resetIdleTimer() {
    if (idleTimer) clearTimeout(idleTimer);
    idleTimer = setTimeout(() => void idleLock(), IDLE_LOCK_MS);
  }

  function onActivity() {
    if (locked) return;
    const now = Date.now();
    if (now - lastActivity < 1000) return; // throttle mousemove/wheel
    lastActivity = now;
    resetIdleTimer();
  }

  async function idleLock() {
    if (locked) return;
    const unlocked = await api.unlockedNotebooks().catch(() => [] as string[]);
    const count = await api.lockAllNotebooks().catch(() => 0);
    if (count === 0) return;
    unlockedNbs = {};
    notesCache.clear();
    renderCache.clear();
    const name = activeNb;
    // Only cover the screen when what's on screen was actually secret.
    if (!name || !unlocked.includes(name)) return;
    locked = true;
    lockValue = "";
    lockError = "";
    input.mode = "insert";
    try {
      lockKeyringHas = (await api.keyringAvailable()) && (await api.keyringHas(name));
    } catch {
      lockKeyringHas = false;
    }
    setStatus("app locked after inactivity");
  }

  async function finishLockUnlock(name: string) {
    unlockedNbs = { ...unlockedNbs, [name]: true };
    locked = false;
    input.mode = "normal";
    resetIdleTimer();
    await loadNotebookContent(name);
  }

  async function submitLockUnlock() {
    if (!activeNb || !lockValue) return;
    const name = activeNb;
    const passphrase = lockValue;
    lockValue = "";
    lockError = "";
    try {
      await api.unlockNotebook(name, passphrase, false);
      await finishLockUnlock(name);
    } catch (e) {
      lockError = String(e);
    }
  }

  async function lockUnlockFromKeyring() {
    if (!activeNb) return;
    const name = activeNb;
    lockError = "";
    try {
      await api.unlockNotebookFromKeyring(name);
      await finishLockUnlock(name);
    } catch (e) {
      lockError = String(e);
    }
  }

  async function pullNotebook() {
    if (!activeNb) return;
    try {
      setStatus(await api.pullNotebook(activeNb));
      await refresh();
    } catch (e) {
      setStatus(String(e));
    }
  }

  async function pullAllNotebooks() {
    try {
      const results = await api.pullAllNotebooks();
      const failed = results.filter((r) => !r.ok).length;
      setStatus(`pulled ${results.length} notebook(s), ${failed} failed`);
      await refresh();
    } catch (e) {
      setStatus(String(e));
    }
  }

  // ---- set remote modal ----
  let setRemoteOpen = $state(false);
  let setRemoteValue = $state("");

  function openSetRemote() {
    if (!activeNb) return;
    setRemoteValue = git?.remote ?? "";
    setRemoteOpen = true;
    input.mode = "insert";
  }

  function closeSetRemote() {
    setRemoteOpen = false;
    input.mode = "normal";
  }

  async function confirmSetRemote() {
    if (!activeNb) return;
    const url = setRemoteValue.trim();
    if (!url) return;
    try {
      await api.setNotebookRemote(activeNb, url);
      setStatus("remote set");
      closeSetRemote();
      await refresh();
    } catch (e) {
      setStatus(String(e));
    }
  }

  // ---- auto-update (same as before) ----
  let update: any = $state(null);
  let updStatus: "idle" | "checking" | "ready" | "downloading" | "installing" | "done" | "error" =
    $state("idle");
  let updProgress: number = $state(0);
  let updError: string = $state("");

  async function checkForUpdate() {
    updStatus = "checking";
    try {
      const found = await check();
      if (found) {
        update = found;
        updStatus = "ready";
      } else {
        updStatus = "idle";
      }
    } catch {
      updStatus = "idle";
    }
  }

  async function installUpdate() {
    if (!update) return;
    updStatus = "downloading";
    updProgress = 0;
    try {
      await update.downloadAndInstall((event: any) => {
        switch (event.event) {
          case "Progress": {
            const { chunkLength, contentLength } = event.data;
            if (contentLength > 0) updProgress = Math.round((chunkLength / contentLength) * 100);
            break;
          }
          case "Finished":
            updStatus = "installing";
            break;
        }
      });
      updStatus = "done";
    } catch (e) {
      updStatus = "error";
      updError = String(e);
    }
  }

  // ---- modals ----
  function openRename() {
    if (!selectedPath) return;
    const note = notes.find((n) => n.path === selectedPath);
    renameValue = note?.title ?? selectedPath.replace(/\.md$/, "");
    renameOpen = true;
    input.mode = "insert";
  }

  function askDelete() {
    if (input.mode === "visual" && visualRange) {
      const [lo, hi] = visualRange;
      const paths = filteredNotes.slice(lo, hi + 1).map((n) => n.path);
      cancelVisual();
      confirmLabel = `Delete ${paths.length} note(s)? (git history keeps them recoverable)`;
      confirmAction = () => void deleteBatch(paths);
      confirmOpen = true;
      input.mode = "insert";
      return;
    }
    if (!selectedPath) return;
    confirmLabel = "Delete this note? (git history keeps it recoverable)";
    confirmAction = deleteNote;
    confirmOpen = true;
    input.mode = "insert";
  }

  function newNotebookPrompt() {
    newNotebookName = "";
    newNotebookOpen = true;
    input.mode = "insert";
  }

  // Same detection shiki-tui's new-notebook prompt uses to decide whether a
  // pasted value is a git URL to clone rather than a plain name — the
  // desktop's single name field auto-detects this exactly like the TUI's
  // does, so pasting a URL there is enough; no separate "clone" mode to
  // switch into first.
  function looksLikeGitUrl(s: string): boolean {
    return (
      s.startsWith("http://") ||
      s.startsWith("https://") ||
      s.startsWith("git@") ||
      s.startsWith("ssh://") ||
      s.startsWith("git://")
    );
  }
  const newNotebookIsUrl = $derived(looksLikeGitUrl(newNotebookName.trim()));

  async function createNotebookFromModal() {
    const value = newNotebookName.trim();
    if (!value) return;
    if (looksLikeGitUrl(value)) {
      setStatus(`cloning '${value}'…`);
      try {
        const result = await api.createNotebookFromUrl(value);
        setStatus(result.message);
        closeNewNotebook();
        await loadNotebooks();
        await selectNotebook(result.name);
      } catch (e) {
        setStatus(String(e));
      }
      return;
    }
    await newNotebook(value);
    closeNewNotebook();
  }

  function closeNewNotebook() {
    newNotebookOpen = false;
    input.mode = "normal";
  }

  // ---- import an existing folder as a notebook ----
  async function importNotebookFolder() {
    const path = await pickFolder();
    if (!path) return;
    // Close the new-notebook modal first, not after — both it and the
    // confirm dialog are independent `<svelte:window onkeydown>`-driven
    // modals (same shape as Settings/ThemePicker), so leaving both mounted
    // at once risks the exact same double-handler collision fixed there.
    newNotebookOpen = false;
    await adoptNotebookFolder(path, false);
  }

  async function adoptNotebookFolder(path: string, initGitIfMissing: boolean) {
    try {
      const result = await api.adoptNotebookFolder(path, initGitIfMissing);
      if (result.status === "NeedsGitInitConfirm") {
        confirmLabel = `'${path}' has no git repo — initialize one and import it as a notebook?`;
        confirmButtonLabel = "Initialize & Import";
        confirmDanger = false;
        confirmAction = () => void adoptNotebookFolder(path, true);
        confirmOpen = true;
        input.mode = "insert";
        return;
      }
      setStatus(`imported '${result.name}' from ${path}`);
      closeConfirm();
      await loadNotebooks();
      await selectNotebook(result.name);
    } catch (e) {
      setStatus(String(e));
    }
  }

  function openNewFolder() {
    if (!activeNb) return;
    newFolderName = "";
    newFolderOpen = true;
    input.mode = "insert";
  }

  function closeNewFolder() {
    newFolderOpen = false;
    input.mode = "normal";
  }

  async function confirmNewFolder() {
    if (!activeNb) return;
    const name = newFolderName.trim();
    if (!name) return;
    try {
      await api.createFolder(activeNb, name);
      setStatus(`folder "${name}" created`);
      closeNewFolder();
    } catch (e) {
      setStatus(String(e));
    }
  }

  let moveNotePaths: string[] = $state([]);

  function openMoveNote() {
    if (!activeNb) return;
    if (input.mode === "visual" && visualRange) {
      const [lo, hi] = visualRange;
      moveNotePaths = filteredNotes.slice(lo, hi + 1).map((n) => n.path);
      cancelVisual();
    } else {
      if (!selectedPath) return;
      moveNotePaths = [selectedPath];
    }
    moveNoteValue = `${activeNb}/`;
    moveNoteOpen = true;
    input.mode = "insert";
  }

  function closeMoveNote() {
    moveNoteOpen = false;
    input.mode = "normal";
  }

  async function confirmMoveNote() {
    if (!activeNb || moveNotePaths.length === 0) return;
    const dest = moveNoteValue.trim();
    if (!dest) return;
    let ok = 0;
    let failed = 0;
    for (const path of moveNotePaths) {
      try {
        await api.moveNote(activeNb, path, dest);
        ok++;
      } catch {
        failed++;
      }
    }
    setStatus(`moved ${ok} note(s) to ${dest}${failed ? `, ${failed} failed` : ""}`);
    closeMoveNote();
    selectedPath = null;
    rendered = null;
    await refresh();
  }

  function openRenameNotebook() {
    if (!activeNb) return;
    renameNotebookValue = activeNb;
    renameNotebookOpen = true;
    input.mode = "insert";
  }

  function closeRenameNotebook() {
    renameNotebookOpen = false;
    input.mode = "normal";
  }

  async function confirmRenameNotebook() {
    if (!activeNb) return;
    const newName = renameNotebookValue.trim();
    if (!newName || newName === activeNb) {
      closeRenameNotebook();
      return;
    }
    try {
      await api.renameNotebook(activeNb, newName);
      closeRenameNotebook();
      setStatus(`renamed to ${newName}`);
      await loadNotebooks();
      await selectNotebook(newName);
    } catch (e) {
      setStatus(String(e));
    }
  }

  function askDeleteNotebook() {
    if (!activeNb) return;
    const name = activeNb;
    confirmLabel = `Delete notebook "${name}"? This removes it and its git history entirely.`;
    confirmAction = () => void deleteNotebookConfirmed(name);
    confirmOpen = true;
    input.mode = "insert";
  }

  async function deleteNotebookConfirmed(name: string) {
    try {
      await api.deleteNotebook(name);
      confirmOpen = false;
      input.mode = "normal";
      setStatus(`notebook "${name}" deleted`);
      activeNb = null;
      selectedPath = null;
      rendered = null;
      await loadNotebooks();
    } catch (e) {
      setStatus(String(e));
    }
  }

  function closeNewNote() {
    newNoteOpen = false;
    input.mode = "normal";
  }

  function closeRename() {
    renameOpen = false;
    input.mode = "normal";
  }

  function closeConfirm() {
    confirmOpen = false;
    confirmButtonLabel = "Delete";
    confirmDanger = true;
    input.mode = "normal";
  }
</script>

<svelte:window onkeydown={onWindowKeydown} />

{#if input.maps}
  <WhichKey
    maps={input.maps}
    onDispatch={dispatch}
    notes={notes}
    notebooks={notebooks}
    activeNotebook={activeNb}
    onJumpNote={(path) => void jumpToNoteInCurrentNotebook(path)}
    onJumpNotebook={(name) => void selectNotebook(name)}
  />
{/if}
<GlobalSearch onJump={jumpToGlobalHit} />
<Outline notebook={activeNb} path={selectedPath} onJump={jumpToOutlineHeading} />
<ThemePicker
  notebook={activeNb}
  onPreview={(name) => void applyTheme(name)}
  onConfirm={(name) => confirmTheme(name)}
  onRevert={() => void applyTheme()}
/>
<TagsPanel {notes} onJump={jumpToNoteInCurrentNotebook} />
<GitDashboard {notebooks} />
<TasksPanel onJump={jumpToGlobalHit} />
<LinksPanel notebook={activeNb} path={selectedPath} onJump={jumpToNoteInCurrentNotebook} />
<HistoryPanel notebook={activeNb} path={selectedPath} onReverted={onNoteReverted} />
<DiffPanel lines={diffLines} />
<TreeView notebook={activeNb} onJump={jumpToNoteInCurrentNotebook} />
<MetadataPanel notebook={activeNb} path={selectedPath} onSaved={onMetadataSaved} />
<LogsPanel />
<QueryPanel onJump={jumpToGlobalHit} />
<Settings {config} notebookNames={notebooks.map((n) => n.name)} onSaved={onSettingsSaved} />

<div class="shell">
  {#if loadError}
    <div class="banner banner-error" role="alert">config problem: {loadError}</div>
  {/if}

  {#if update}
    <div class="banner banner-update" role="status">
      {#if updStatus === "ready"}
        <span><b>v{update.version}</b> available</span>
        <button type="button" class="upd-btn" onclick={installUpdate}>Update</button>
      {:else if updStatus === "downloading"}
        <span><b>v{update.version}</b> — downloading… {updProgress}%</span>
        <span class="upd-progress"><span class="upd-bar" style="width:{updProgress}%"></span></span>
      {:else if updStatus === "installing"}
        <span>Installing… shiki will relaunch.</span>
      {:else if updStatus === "done"}
        <span>Updated to v{update.version} ✓</span>
      {:else if updStatus === "error"}
        <span class="upd-error">Update failed: {updError}</span>
      {/if}
    </div>
  {/if}

  {#if !booted}
    <div class="boot" aria-label="Loading shiki">
      <div class="boot-glyph">私記</div>
      <div class="boot-bar"><span></span></div>
    </div>
  {:else if notebooks.length === 0 && !loadError}
    <Onboarding onCreate={newNotebook} onImport={importNotebookFolder} />
  {:else}
    <div class="columns" class:zen={zenMode}>
      {#if !zenMode}
        <Drawer {notebooks} {activeNb} onSelect={(name) => void selectNotebook(name)} />
      {/if}
      <!-- Locked (not just visually dimmed) while editing: the TUI's Mode::Edit
           never routes a keystroke anywhere but the editor, so switching notes/
           notebooks mid-edit isn't a real option there either — blocking clicks
           here avoids silently discarding editorContent by racing a reload. -->
      <aside
        class:focused={input.focus === "notebooks"}
        class:zen-hidden={zenMode}
        class:locked={editing}
        onclick={() => !editing && setFocus("notebooks")}
      >
        <h2>NOTEBOOKS <span class="panel-count">{notebooks.length}</span></h2>
        <ul bind:this={notebooksListEl}>
          {#each notebooks as nb, i (nb.name)}
            <li class:selected={activeNb === nb.name} title={nb.path}>
              <button
                type="button"
                disabled={editing}
                onclick={() => {
                  setFocus("notebooks");
                  notebooksSelected = i;
                  selectNotebook(nb.name);
                }}
              >
                <span class="name">{nb.name}</span>
                {#if nb.encrypted}
                  <span
                    class="lock"
                    title={isUnlocked(nb.name) ? "encrypted (unlocked this session)" : "encrypted (locked)"}
                    >{isUnlocked(nb.name) ? "🔓" : "🔒"}</span
                  >
                {/if}
              </button>
            </li>
          {/each}
        </ul>
        <button type="button" class="side-btn" disabled={editing} onclick={newNotebookPrompt}>+ notebook</button>
      </aside>

      <section
        class="notes-col"
        class:focused={input.focus === "notes"}
        class:zen-hidden={zenMode}
        class:locked={editing}
        onclick={() => !editing && setFocus("notes")}
      >
        <div class="notes-head">
          <h2>NOTES <span class="panel-count">{filteredNotes.length}</span></h2>
          <div class="notes-head-actions">
            {#if activeNbInfo?.encrypted}
              {#if activeLocked}
                <button
                  type="button"
                  class="sort-btn lock-btn"
                  title="Unlock notebook"
                  onclick={() => activeNbInfo && openUnlock(activeNbInfo.name)}>🔒 unlock</button
                >
              {:else}
                <button
                  type="button"
                  class="sort-btn lock-btn"
                  title="Lock notebook now (drops the passphrase from memory)"
                  onclick={() => activeNbInfo && lockNotebookNow(activeNbInfo.name)}>🔓 lock</button
                >
              {/if}
            {/if}
            <button
              type="button"
              class="sort-btn"
              disabled={editing}
              onclick={cycleSortOrder}
              title="Cycle sort order (bound to o)"
            >
              {sortOrder.replace("-", " ")} ⇅
            </button>
          </div>
        </div>
        <div class="notes-toolbar">
          <input
            type="search"
            placeholder="filter notes…"
            bind:value={searchQuery}
            bind:this={searchInputEl}
            title="Filter by title or tag"
            disabled={editing}
            onfocus={() => (input.mode = "insert")}
            onblur={() => (input.mode = "normal")}
          />
          <button type="button" class="tool-btn" disabled={editing} onclick={() => { newNoteOpen = true; input.mode = "insert"; }} title="New note">+ note</button>
          <button type="button" class="tool-btn" disabled={editing} onclick={daily} title="Today's daily note">daily</button>
        </div>
        <ul class="notes-list" bind:this={notesListEl}>
          {#each visibleNotes as n, i (n.path)}
            <li
              class:selected={selectedPath === n.path}
              class:visual-selected={isInVisualRange(i)}
              onclick={() => {
                if (editing) return;
                setFocus("notes");
                notesSelected = i;
                selectNote(n.path);
              }}
              ondblclick={() => !editing && openEditor()}
              title={n.tags.join(", ")}
            >
              <div class="note-title">{n.title}</div>
              {#if showDates}
                <div class="note-meta">
                  <span class="note-date">{n.date}</span>
                  {#if n.tags.length}
                    <span class="tags">
                      {#each n.tags.slice(0, 3) as t (t)}<span class="tag-chip">#{t}</span>{/each}
                    </span>
                  {/if}
                </div>
              {/if}
            </li>
          {:else}
            <li class="empty">
              {#if activeLocked}
                locked — unlock to view notes
              {:else}
                no notes{searchQuery ? ` matching "${searchQuery}"` : ""} — + note
              {/if}
            </li>
          {/each}
          {#if filteredNotes.length > visibleNotes.length}
            <li class="load-more" bind:this={loadMoreEl}>
              {filteredNotes.length - visibleNotes.length} more… scroll to load
            </li>
          {/if}
        </ul>
      </section>

      <!-- Only this rect's content is conditional on `editing` — mirrors
           shiki-tui's draw.rs, where NOTEBOOKS/NOTES render unconditionally
           every frame and only the PREVIEW rect swaps to the editor widget. -->
      <main
        class="preview-col"
        class:focused={input.focus === "preview"}
        class:editing
        onclick={() => !editing && setFocus("preview")}
      >
        {#if scratchpadOpen && EditorPane}
          <EditorPane
            value={scratchpadContent}
            title="Scratchpad"
            onSave={stageScratchpad}
            onCancel={discardScratchpad}
            escDiscards
          />
        {:else if editing && EditorPane}
          <EditorPane
            value={editorContent}
            title={selectedPath ?? ""}
            {config}
            notebook={activeNb}
            path={selectedPath}
            onSave={saveEditor}
            onCancel={() => {
              editing = false;
              input.mode = "normal";
            }}
          />
        {:else if scratchpadOpen || editing}
          <!-- Only reachable the very first time an edit is triggered
               before the idle preload (onMount) has finished — every
               later edit already has `EditorPane` resolved by the time
               `editing`/`scratchpadOpen` flips true. -->
          <div class="placeholder">
            <p>Loading editor…</p>
          </div>
        {:else if activeLocked}
          <div class="placeholder">
            <div class="placeholder-glyph">🔒</div>
            <p>“{activeNb}” is locked.</p>
            <p class="hint">Unlock the notebook to read and edit its notes.</p>
            <button type="button" class="tool-btn" onclick={() => activeNb && openUnlock(activeNb)}>
              Unlock notebook
            </button>
          </div>
        {:else if !selectedPath}
          <div class="placeholder">
            <div class="placeholder-glyph">私記</div>
            <p>Select a note to preview it.</p>
            <p class="hint">
              <span class="kbd">j</span><span class="kbd">k</span> move ·
              <span class="kbd">enter</span> open ·
              <span class="kbd">i</span> edit ·
              <span class="kbd">?</span> palette
            </p>
          </div>
        {:else if previewError}
          <div class="placeholder">
            <p class="error-text">{previewError}</p>
          </div>
        {:else if rendered}
          <div class="preview-toolbar">
            <button type="button" class="tool-btn primary-btn" onclick={openEditor}>✎ edit</button>
            <button type="button" class="tool-btn" onclick={openRename}>rename</button>
            <button type="button" class="tool-btn danger-btn" onclick={askDelete}>delete</button>
            <span class="spacer"></span>
            {#if git?.dirty}
              <span class="dirty" title="uncommitted changes">● {git.changed} uncommitted</span>
              <button type="button" class="tool-btn" onclick={gitCommit}>commit</button>
            {/if}
          </div>
          <!-- Keyed on `rendered` so switching notes replays the short
               fade-in instead of the container mutating in place with no
               transition at all. -->
          {#key rendered}
            <div class="preview scroll" bind:this={previewEl} onclick={handlePreviewClick}>
              <!-- eslint-disable-next-line svelte/no-at-html-tags -->
              {@html rendered.html}
            </div>
          {/key}
        {/if}
      </main>
    </div>
  {/if}

  <footer>
    <div class="footer-left">
      {#if footerModeLabel}
        <span class="footer-mode">{footerModeLabel}</span>
        <span class="sep">│</span>
      {/if}
      <span>{activeNb ?? "-"}</span>
      <span class="sep">│</span>
      <span>{footerMeta}</span>
      {#if git}
        <span class="sep">│</span>
        <span class="footer-git" style="color: var(--{gitColorVar})">{git.branch ?? "?"}{gitSuffix}</span>
      {/if}
      {#if input.leaderPending}
        <span class="sep">│</span>
        <span class="footer-leader">leader…</span>
      {/if}
      {#if statusMsg}
        <span class="sep">│</span>
        <span>{statusMsg}</span>
      {/if}
    </div>
    <div class="footer-right">
      <span class="kbd">?</span> palette &nbsp; <span class="kbd">ctrl</span>+<span class="kbd">k</span>
      &nbsp;&nbsp;v{appVersion}
    </div>
  </footer>

  {#if newNoteOpen}
    <div class="modal-backdrop" onclick={(e) => e.target === e.currentTarget && closeNewNote()}>
      <div class="modal">
        <h3>New note</h3>
        <input
          placeholder="Title"
          bind:value={newNoteTitle}
          onkeydown={(e) => e.key === "Enter" && createNote()}
          autofocus
        />
        <label>Template</label>
        <Dropdown bind:value={newNoteTemplate} options={TEMPLATE_OPTIONS} />
        <div class="modal-actions">
          <button type="button" class="primary-btn" onclick={createNote} disabled={!newNoteTitle.trim()}>Create</button>
          <button type="button" class="tool-btn" onclick={closeNewNote}>Cancel</button>
        </div>
      </div>
    </div>
  {/if}

  {#if exportOpen}
    <div class="modal-backdrop" onclick={(e) => e.target === e.currentTarget && closeExport()}>
      <div class="modal">
        <h3>Export {activeNb} to…</h3>
        <Dropdown bind:value={exportFormat} options={EXPORT_FORMAT_OPTIONS} />
        <div class="modal-actions">
          <button type="button" class="primary-btn" onclick={confirmExport}>Export</button>
          <button type="button" class="tool-btn" onclick={closeExport}>Cancel</button>
        </div>
      </div>
    </div>
  {/if}

  {#if renameOpen}
    <div class="modal-backdrop" onclick={(e) => e.target === e.currentTarget && closeRename()}>
      <div class="modal">
        <h3>Rename note</h3>
        <input
          bind:value={renameValue}
          onkeydown={(e) => e.key === "Enter" && renameNote()}
          autofocus
        />
        <div class="modal-actions">
          <button type="button" class="primary-btn" onclick={renameNote}>Rename (updates wikilinks)</button>
          <button type="button" class="tool-btn" onclick={closeRename}>Cancel</button>
        </div>
      </div>
    </div>
  {/if}

  {#if confirmOpen}
    <div class="modal-backdrop" onclick={(e) => e.target === e.currentTarget && closeConfirm()}>
      <div class="modal">
        <h3>{confirmLabel}</h3>
        <div class="modal-actions">
          <button
            type="button"
            class={confirmDanger ? "danger-btn" : "primary-btn"}
            onclick={confirmAction}>{confirmButtonLabel}</button
          >
          <button type="button" class="tool-btn" onclick={closeConfirm}>Cancel</button>
        </div>
      </div>
    </div>
  {/if}

  {#if newNotebookOpen}
    <div class="modal-backdrop" onclick={(e) => e.target === e.currentTarget && closeNewNotebook()}>
      <div class="modal">
        <h3>New notebook</h3>
        <input
          placeholder="Notebook name — or paste a git URL to clone it"
          bind:value={newNotebookName}
          onkeydown={(e) => e.key === "Enter" && createNotebookFromModal()}
          autofocus
        />
        {#if newNotebookIsUrl}
          <p class="nb-hint">Will clone this repo as a new notebook.</p>
        {/if}
        <div class="modal-actions">
          <button
            type="button"
            class="primary-btn"
            onclick={createNotebookFromModal}
            disabled={!newNotebookName.trim()}>{newNotebookIsUrl ? "Clone" : "Create"}</button
          >
          <button type="button" class="tool-btn" onclick={closeNewNotebook}>Cancel</button>
        </div>
        <div class="nb-divider"><span>or</span></div>
        <button type="button" class="tool-btn nb-import-btn" onclick={importNotebookFolder}>
          Import an existing folder…
        </button>
      </div>
    </div>
  {/if}

  {#if renameNotebookOpen}
    <div class="modal-backdrop" onclick={(e) => e.target === e.currentTarget && closeRenameNotebook()}>
      <div class="modal">
        <h3>Rename notebook</h3>
        <input
          bind:value={renameNotebookValue}
          onkeydown={(e) => e.key === "Enter" && confirmRenameNotebook()}
          autofocus
        />
        <div class="modal-actions">
          <button type="button" class="primary-btn" onclick={confirmRenameNotebook} disabled={!renameNotebookValue.trim()}>Rename</button>
          <button type="button" class="tool-btn" onclick={closeRenameNotebook}>Cancel</button>
        </div>
      </div>
    </div>
  {/if}

  {#if setRemoteOpen}
    <div class="modal-backdrop" onclick={(e) => e.target === e.currentTarget && closeSetRemote()}>
      <div class="modal">
        <h3>Set git remote — {activeNb}</h3>
        <input
          placeholder="git@host:owner/repo.git"
          bind:value={setRemoteValue}
          onkeydown={(e) => e.key === "Enter" && confirmSetRemote()}
          autofocus
        />
        <div class="modal-actions">
          <button type="button" class="primary-btn" onclick={confirmSetRemote} disabled={!setRemoteValue.trim()}>Set</button>
          <button type="button" class="tool-btn" onclick={closeSetRemote}>Cancel</button>
        </div>
      </div>
    </div>
  {/if}

  {#if newFolderOpen}
    <div class="modal-backdrop" onclick={(e) => e.target === e.currentTarget && closeNewFolder()}>
      <div class="modal">
        <h3>New folder</h3>
        <input
          placeholder="Folder name"
          bind:value={newFolderName}
          onkeydown={(e) => e.key === "Enter" && confirmNewFolder()}
          autofocus
        />
        <div class="modal-actions">
          <button type="button" class="primary-btn" onclick={confirmNewFolder} disabled={!newFolderName.trim()}>Create</button>
          <button type="button" class="tool-btn" onclick={closeNewFolder}>Cancel</button>
        </div>
      </div>
    </div>
  {/if}

  {#if moveNoteOpen}
    <div class="modal-backdrop" onclick={(e) => e.target === e.currentTarget && closeMoveNote()}>
      <div class="modal">
        <h3>Move {moveNotePaths.length > 1 ? `${moveNotePaths.length} notes` : "to"}…</h3>
        <input
          placeholder="notebook/folder/path"
          bind:value={moveNoteValue}
          onkeydown={(e) => e.key === "Enter" && confirmMoveNote()}
          autofocus
        />
        <div class="modal-actions">
          <button type="button" class="primary-btn" onclick={confirmMoveNote} disabled={!moveNoteValue.trim()}>Move</button>
          <button type="button" class="tool-btn" onclick={closeMoveNote}>Cancel</button>
        </div>
      </div>
    </div>
  {/if}

  {#if copyEntriesOpen}
    <div class="modal-backdrop" onclick={(e) => e.target === e.currentTarget && closeCopyEntries()}>
      <div class="modal">
        <h3>Copy {copyEntriesPaths.length} note(s) to…</h3>
        <input
          placeholder="notebook/folder/path"
          bind:value={copyEntriesValue}
          onkeydown={(e) => e.key === "Enter" && confirmCopyEntries()}
          autofocus
        />
        <div class="modal-actions">
          <button type="button" class="primary-btn" onclick={confirmCopyEntries} disabled={!copyEntriesValue.trim()}>Copy</button>
          <button type="button" class="tool-btn" onclick={closeCopyEntries}>Cancel</button>
        </div>
      </div>
    </div>
  {/if}

  {#if unlockOpen}
    <div class="modal-backdrop" onclick={(e) => e.target === e.currentTarget && closeUnlock()}>
      <div class="modal">
        <h3>Unlock “{unlockTarget}”</h3>
        <p class="nb-hint">
          This notebook is encrypted. The passphrase is kept in memory for this session only.
        </p>
        <input
          type="password"
          placeholder="Passphrase"
          bind:value={unlockValue}
          onkeydown={(e) => e.key === "Enter" && submitUnlock()}
          autofocus
        />
        {#if unlockError}<div class="modal-error">{unlockError}</div>{/if}
        {#if unlockKeyringAvailable}
          <label class="remember-row">
            <input type="checkbox" bind:checked={unlockRemember} />
            remember in the system keyring
          </label>
        {/if}
        <div class="modal-actions">
          <button type="button" class="primary-btn" onclick={submitUnlock} disabled={!unlockValue}>Unlock</button>
          {#if unlockKeyringHas}
            <button type="button" class="tool-btn" onclick={unlockFromKeyring}>Use system keyring</button>
            <button type="button" class="tool-btn" title="Forget the passphrase saved in the system keyring" onclick={forgetKeyring}>Forget saved</button>
          {/if}
          <button type="button" class="tool-btn" onclick={closeUnlock}>Cancel</button>
        </div>
      </div>
    </div>
  {/if}

  {#if locked}
    <div class="lock-backdrop" role="dialog" aria-modal="true" aria-label="shiki locked">
      <div class="lock-panel">
        <div class="lock-glyph">私記</div>
        <h3>shiki is locked</h3>
        <p class="lock-sub">
          Locked after inactivity. Enter the passphrase for <b>{activeNb ?? "…"}</b> to continue.
        </p>
        <input
          type="password"
          placeholder="Passphrase"
          bind:value={lockValue}
          onkeydown={(e) => e.key === "Enter" && submitLockUnlock()}
          autofocus
        />
        {#if lockError}<div class="modal-error">{lockError}</div>{/if}
        <div class="lock-actions">
          <button type="button" class="primary-btn" onclick={submitLockUnlock} disabled={!lockValue}>Unlock</button>
          {#if lockKeyringHas}
            <button type="button" class="tool-btn" onclick={lockUnlockFromKeyring}>Use system keyring</button>
          {/if}
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .shell {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  /* Pre-first-data screen: structure is known, content isn't yet. A short
     branded beat instead of the Onboarding card flashing for one frame. */
  .boot {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 1.2rem;
  }
  .boot-glyph {
    font-size: 2.6rem;
    color: var(--accent);
    animation: boot-pulse 1.4s ease-in-out infinite;
  }
  .boot-bar {
    width: 160px;
    height: 2px;
    background: var(--border);
    overflow: hidden;
  }
  .boot-bar span {
    display: block;
    width: 40%;
    height: 100%;
    background: var(--accent);
    animation: boot-slide 1.1s ease-in-out infinite;
  }
  @keyframes boot-pulse {
    50% {
      opacity: 0.45;
    }
  }
  @keyframes boot-slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(350%);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .boot-glyph,
    .boot-bar span {
      animation: none;
    }
  }
  footer span {
    font-size: 0.8rem;
    color: var(--muted);
  }
  .banner {
    padding: 0.5rem 1rem;
    font-size: 0.85rem;
  }
  .banner-error {
    background: var(--error);
    color: var(--bg);
  }
  .banner-update {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    background: var(--highlight);
    color: var(--fg);
    border-bottom: 1px solid var(--accent);
  }
  .banner-update b {
    color: var(--accent);
  }
  .upd-btn,
  .primary-btn {
    background: var(--accent);
    color: var(--bg);
    border: none;
    border-radius: 4px;
    padding: 0.25rem 0.9rem;
    font-weight: 600;
    cursor: pointer;
  }
  .upd-btn:hover,
  .primary-btn:hover {
    filter: brightness(1.12);
  }
  .upd-progress {
    flex: 1;
    height: 8px;
    background: var(--inactive);
    border-radius: 4px;
    overflow: hidden;
  }
  .upd-bar {
    display: block;
    height: 100%;
    background: var(--accent);
    transition: width 0.2s ease;
  }
  .upd-error {
    color: var(--error);
  }
  .columns {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  /* Zen mode forces full-screen single-panel preview, hiding
     NOTEBOOKS/NOTES entirely — same "distraction-free writing" the TUI's
     ToggleZenMode does regardless of terminal size. */
  .zen-hidden {
    display: none !important;
  }
  /* NOTEBOOKS/NOTES stay visible but inert while editing, rather than being
     hidden — matches the TUI's actual constraint (only handle_edit_key sees
     keystrokes in Mode::Edit) without literally removing the panels, which
     is what "no page pops up just to write" means in a mouse-driven app. */
  aside.locked,
  .notes-col.locked {
    opacity: 0.6;
    pointer-events: none;
  }
  aside {
    width: 200px;
    border-right: 2px solid var(--border);
    overflow-y: auto;
    padding: 0.5rem 0;
    display: flex;
    flex-direction: column;
  }
  /* Focused-panel treatment mirrors the TUI's focused (Thick) vs unfocused
     (Plain) border convention, so Tab-driven navigation is legible. */
  aside.focused,
  .notes-col.focused,
  .preview-col.focused {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  /* Entering edit mode drops the ordinary focus outline in favor of a
     slim accent top edge — mirrors style_inline_editor hardcoding
     `focused = true` in the TUI (panel_block's Thick/accent border), but a
     full 4px box around the whole pane read as heavy/loud rather than
     clean; EditorPane's own tab bar (the dot + title) already carries most
     of the "you're editing" signal, so this only needs to be a quiet
     accent, not a shout. */
  .preview-col.editing {
    outline: none;
    box-shadow: inset 0 2px 0 var(--accent);
  }
  aside h2,
  .notes-col h2 {
    font-size: 0.72rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--panel-title);
    margin: 0.4rem 0.9rem;
  }
  aside ul,
  .notes-list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  aside li button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 0.4rem 0.9rem;
    background: none;
    border: none;
    border-left: 2px solid transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  aside li button:hover {
    background: color-mix(in srgb, var(--fg) 8%, transparent);
  }
  aside li.selected button {
    background: var(--selection);
    border-left-color: var(--accent);
  }
  .side-btn {
    margin: auto 0.6rem 0.4rem;
    padding: 0.35rem;
    background: transparent;
    border: 1px dashed var(--border);
    border-radius: 4px;
    color: var(--muted);
    cursor: pointer;
  }
  .lock {
    font-size: 0.75rem;
  }
  .notes-col {
    width: 260px;
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .notes-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0.45rem 0.5rem 0.35rem;
    border-bottom: 1px solid var(--border);
  }
  .notes-head h2 {
    margin: 0;
  }
  .panel-count {
    margin-left: 0.25rem;
    color: var(--muted);
    letter-spacing: 0;
  }
  .sort-btn {
    background: none;
    border: none;
    padding: 0.15rem 0.3rem;
    color: var(--muted);
    font-size: 0.72rem;
    cursor: pointer;
  }
  .sort-btn:hover {
    color: var(--accent);
  }
  .sort-btn:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .notes-toolbar {
    display: flex;
    gap: 0.35rem;
    padding: 0.5rem;
    border-bottom: 1px solid var(--border);
  }
  .notes-toolbar input {
    flex: 1;
    min-width: 0;
    padding: 0.3rem 0.5rem;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 4px;
    color: var(--fg);
    outline: none;
  }
  .notes-toolbar input:focus {
    border-color: var(--accent);
  }
  .tool-btn {
    background: transparent;
    border: 1px solid var(--border);
    border-radius: 4px;
    color: var(--fg);
    padding: 0.3rem 0.55rem;
    font-size: 0.78rem;
    cursor: pointer;
    white-space: nowrap;
  }
  .tool-btn:hover {
    border-color: var(--accent);
    color: var(--accent);
  }
  .danger-btn {
    background: transparent;
    border: 1px solid var(--error);
    border-radius: 4px;
    color: var(--error);
    padding: 0.3rem 0.55rem;
    font-size: 0.78rem;
    cursor: pointer;
  }
  .danger-btn:hover {
    background: color-mix(in srgb, var(--error) 15%, transparent);
  }
  .notes-list {
    flex: 1;
    overflow-y: auto;
  }
  .notes-list li {
    padding: 0.45rem 0.7rem;
    cursor: pointer;
    border-left: 2px solid transparent;
    /* Off-screen rows skip layout/paint entirely. Long notebooks render
       every note otherwise; the intrinsic size keeps the scrollbar stable
       until a row is measured for real. */
    content-visibility: auto;
    contain-intrinsic-size: auto 46px;
  }
  .notes-list li:hover {
    background: color-mix(in srgb, var(--fg) 8%, transparent);
  }
  .notes-list li.selected {
    background: var(--selection);
    border-left-color: var(--accent);
  }
  .notes-list li.visual-selected {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    border-left-color: var(--accent);
  }
  .note-title {
    font-size: 0.9rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .note-meta {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.72rem;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .note-date {
    flex-shrink: 0;
  }
  .tags {
    display: inline-flex;
    gap: 0.25rem;
    overflow: hidden;
    color: var(--tag);
  }
  .tag-chip {
    color: var(--tag);
    border: 1px solid color-mix(in srgb, var(--tag) 35%, transparent);
    padding: 0 0.3em;
    font-size: 0.66rem;
    line-height: 1.4;
    white-space: nowrap;
  }
  .load-more {
    padding: 0.5rem 0.7rem;
    color: var(--muted);
    font-size: 0.75rem;
    text-align: center;
    cursor: default;
  }
  li.empty {
    padding: 0.7rem;
    font-size: 0.8rem;
    color: var(--muted);
  }
  .preview-col {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .preview-toolbar {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.5rem;
    border-bottom: 1px solid var(--border);
  }
  .spacer {
    flex: 1;
  }
  .dirty {
    font-size: 0.78rem;
    color: var(--warning);
  }
  .preview {
    flex: 1;
    overflow-y: auto;
    padding: 1rem 1.4rem;
    font-size: 0.95rem;
    line-height: 1.6;
    animation: preview-in 140ms ease-out;
  }
  @keyframes preview-in {
    from {
      opacity: 0;
      transform: translateY(3px);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  .placeholder {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.2rem;
    color: var(--muted);
  }
  .placeholder-glyph {
    font-size: 2.2rem;
    color: var(--accent);
    opacity: 0.75;
    margin-bottom: 0.4rem;
  }
  .placeholder .hint {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 0.25rem 0.35rem;
    max-width: 34rem;
    text-align: center;
  }
  .placeholder .kbd {
    font-size: 0.72rem;
  }
  .error-text {
    color: var(--error);
  }
  .hint {
    font-size: 0.8rem;
  }
  /* No background — shiki-tui's own status bar paints none either (spans
     just carry themed fg colors over the terminal's own background), so
     the desktop footer doesn't paint one either. */
  footer {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    padding: 0.35rem 1rem;
    border-top: 1px solid var(--border);
    font-size: 0.78rem;
    overflow: hidden;
    white-space: nowrap;
    color: var(--muted);
  }
  .footer-left {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .footer-right {
    color: var(--muted);
    flex-shrink: 0;
  }
  footer .sep {
    color: var(--muted);
    opacity: 0.6;
  }
  .footer-mode {
    color: var(--accent);
    font-weight: 700;
  }
  .footer-leader {
    color: var(--accent);
    font-weight: 700;
  }
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.5);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
  }
  .modal {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 1.2rem 1.4rem;
    min-width: 320px;
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    animation: modal-in 120ms ease-out;
  }
  @keyframes modal-in {
    from {
      opacity: 0;
      transform: translateY(-6px) scale(0.985);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .modal,
    .preview {
      animation: none;
    }
  }
  .modal h3 {
    margin: 0;
    font-size: 1rem;
    color: var(--accent);
  }
  .modal input {
    padding: 0.45rem 0.6rem;
    background: var(--bg);
    border: 1px solid var(--border);
    color: var(--fg);
  }
  .modal input:focus {
    border-color: var(--accent);
  }
  .modal label {
    font-size: 0.75rem;
    color: var(--muted);
  }
  .modal-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    justify-content: flex-end;
  }
  .nb-hint {
    margin: -0.4rem 0 0;
    font-size: 0.78rem;
    color: var(--accent);
  }
  .nb-divider {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    margin: 0.4rem 0;
    color: var(--muted);
    font-size: 0.75rem;
  }
  .nb-divider::before,
  .nb-divider::after {
    content: "";
    flex: 1;
    height: 1px;
    background: var(--border);
  }
  .nb-import-btn {
    width: 100%;
    text-align: center;
  }
  .notes-head-actions {
    display: flex;
    align-items: center;
    gap: 0.15rem;
  }
  .lock-btn {
    color: var(--accent);
  }
  .modal-error {
    color: var(--error);
    font-size: 0.8rem;
  }
  .remember-row {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.78rem;
    color: var(--muted);
    cursor: pointer;
  }
  /* Full-window idle lock: hides everything behind a palette-colored
     sheet, so nothing of the note underneath shows through a gap. */
  .lock-backdrop {
    position: fixed;
    inset: 0;
    z-index: 300;
    background: var(--bg);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .lock-panel {
    width: 380px;
    max-width: 90vw;
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
    padding: 2rem 1.6rem;
    border: 1px solid var(--accent);
    background: var(--bg);
    text-align: center;
    animation: modal-in 120ms ease-out;
  }
  .lock-glyph {
    font-size: 2.4rem;
    color: var(--accent);
  }
  .lock-panel h3 {
    margin: 0;
    color: var(--fg);
    font-size: 1.1rem;
  }
  .lock-sub {
    margin: 0;
    color: var(--muted);
    font-size: 0.85rem;
    line-height: 1.5;
  }
  .lock-panel input {
    padding: 0.5rem 0.7rem;
    background: var(--bg);
    border: 1px solid var(--border);
    color: var(--fg);
    text-align: center;
  }
  .lock-panel input:focus {
    border-color: var(--accent);
  }
  .lock-actions {
    display: flex;
    gap: 0.5rem;
    justify-content: center;
    flex-wrap: wrap;
  }
</style>