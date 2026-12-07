<script lang="ts">
  // The which-key / command-palette overlay — mirrors shiki-tui's
  // `which.rs` + `App::handle_which_key_key`: near-fullscreen, filterable,
  // arrow/page/home/end navigation (deliberately not j/k — those are things
  // a user might type into the filter), Enter dispatches a bound action and
  // closes, Esc closes and resets the query.
  //
  // On top of the TUI's keybinding list it also indexes the current
  // notebook's notes and every notebook, so one fuzzy box covers "run a
  // command", "jump to a note" and "switch notebook" without a separate
  // quick-switcher. Notes only join the list once the query is non-empty:
  // an unfiltered 500-note notebook would drown the commands it shares the
  // list with.
  import { entries, navRows, actionLabel } from "./keymaps";
  import type { Action, KeyMaps } from "./keymaps";
  import { input } from "./input.svelte";
  import type { NoteInfo, NotebookInfo } from "./api";

  interface Props {
    maps: KeyMaps;
    onDispatch: (action: Action) => void;
    notes?: NoteInfo[];
    notebooks?: NotebookInfo[];
    activeNotebook?: string | null;
    onJumpNote?: (path: string) => void;
    onJumpNotebook?: (name: string) => void;
  }
  let {
    maps,
    onDispatch,
    notes = [],
    notebooks = [],
    activeNotebook = null,
    onJumpNote,
    onJumpNotebook,
  }: Props = $props();

  type Row =
    | { kind: "bound"; scope: string; key: string; action: Action; label: string }
    | { kind: "nav"; scope: string; key: string; label: string }
    | { kind: "note"; scope: string; key: string; label: string; path: string }
    | { kind: "notebook"; scope: string; key: string; label: string; name: string };

  let query = $state("");
  let selected = $state(0);
  let inputEl: HTMLInputElement | undefined = $state();
  let listEl: HTMLDivElement | undefined = $state();

  const allRows = $derived.by((): Row[] => {
    const rows: Row[] = [
      ...entries(maps).map((e) => ({
        kind: "bound" as const,
        scope: e.scope.replace(" (leader)", "") === "GLOBAL" ? "ACTION" : e.scope,
        key: e.key,
        action: e.action,
        label: actionLabel[e.action],
      })),
    ];
    if (query.trim()) {
      rows.push(
        ...notes.map((n) => ({
          kind: "note" as const,
          scope: "NOTE",
          key: n.date,
          label: n.title,
          path: n.path,
        })),
      );
    }
    rows.push(
      ...notebooks.map((nb) => ({
        kind: "notebook" as const,
        scope: "NOTEBOOK",
        key: nb.name === activeNotebook ? "●" : "",
        label: nb.name,
        name: nb.name,
      })),
    );
    rows.push(...navRows(maps).map((n) => ({ kind: "nav" as const, scope: n.scope, key: n.key, label: n.label })));
    return rows;
  });

  const MAX_NOTE_ROWS = 60;

  const filtered = $derived.by((): Row[] => {
    const q = query.trim().toLowerCase();
    const list = q
      ? allRows.filter(
          (r) =>
            r.key.toLowerCase().includes(q) || r.label.toLowerCase().includes(q) || r.scope.toLowerCase().includes(q),
        )
      : allRows;
    // A 5k-note notebook would otherwise put 5k buttons in the palette; the
    // filter box is the way to narrow further.
    let noteRows = 0;
    return list.filter((r) => r.kind !== "note" || ++noteRows <= MAX_NOTE_ROWS);
  });

  $effect(() => {
    if (selected >= filtered.length) selected = Math.max(0, filtered.length - 1);
  });

  $effect(() => {
    if (input.overlay === "whichKey") {
      query = "";
      selected = 0;
      // Synchronous — see GlobalSearch.svelte's identical fix: rAF gets
      // throttled in a backgrounded/inactive tab and silently never fires.
      inputEl?.focus();
    }
  });

  $effect(() => {
    void selected;
    listEl?.querySelector<HTMLElement>(".wk-row.selected")?.scrollIntoView({ block: "nearest" });
  });

  function close() {
    input.overlay = null;
    query = "";
    selected = 0;
  }

  function accept(i: number) {
    const row = filtered[i];
    if (!row) return;
    close();
    switch (row.kind) {
      case "bound":
        onDispatch(row.action);
        break;
      case "note":
        onJumpNote?.(row.path);
        break;
      case "notebook":
        onJumpNotebook?.(row.name);
        break;
      // Nav rows are informational only — no Action behind them to dispatch.
    }
  }

  function onKeydown(e: KeyboardEvent) {
    // stopPropagation, not just preventDefault: this Enter/Escape/arrow is
    // still bubbling to `window` right now, and the action it dispatches may
    // have just opened another overlay whose own window-level keydown
    // listener would otherwise handle the *same* keypress a second time
    // (opening the tags panel and immediately drilling into the first tag,
    // for example).
    const handled = (fn: () => void) => {
      e.preventDefault();
      e.stopPropagation();
      fn();
    };
    switch (e.key) {
      case "Escape":
        return handled(close);
      case "Enter":
        return handled(() => accept(selected));
      case "ArrowDown":
        return handled(() => (selected = Math.min(selected + 1, filtered.length - 1)));
      case "ArrowUp":
        return handled(() => (selected = Math.max(selected - 1, 0)));
      case "PageDown":
        return handled(() => (selected = Math.min(selected + 10, filtered.length - 1)));
      case "PageUp":
        return handled(() => (selected = Math.max(selected - 10, 0)));
      case "Home":
        return handled(() => (selected = 0));
      case "End":
        return handled(() => (selected = Math.max(0, filtered.length - 1)));
    }
  }
</script>

{#if input.overlay === "whichKey"}
  <div
    class="wk-backdrop"
    role="dialog"
    aria-modal="true"
    aria-label="Command palette"
    tabindex="-1"
    onclick={(e) => e.target === e.currentTarget && close()}
    onkeydown={(e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        close();
      }
    }}
  >
    <div class="wk-panel">
      <input
        bind:this={inputEl}
        bind:value={query}
        onkeydown={onKeydown}
        placeholder="Run a command, jump to a note or notebook…"
        class="wk-input"
      />
      <div class="wk-list" bind:this={listEl}>
        {#each filtered as row, i (row.scope + row.key + row.label)}
          <button
            type="button"
            class="wk-row"
            class:selected={i === selected}
            class:nav={row.kind === "nav"}
            class:jump={row.kind === "note" || row.kind === "notebook"}
            onclick={() => accept(i)}
            onmouseenter={() => (selected = i)}
          >
            <span class="wk-scope">{row.scope}</span>
            <span class="wk-key">{row.key}</span>
            <span class="wk-label">{row.label}</span>
          </button>
        {:else}
          <div class="wk-empty">no matches</div>
        {/each}
      </div>
      <div class="wk-hint">
        <span><span class="kbd">↑</span><span class="kbd">↓</span> move</span>
        <span><span class="kbd">enter</span> run</span>
        <span><span class="kbd">esc</span> close</span>
      </div>
    </div>
  </div>
{/if}

<style>
  .wk-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.55);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 200;
    padding: 5% 8%;
  }
  .wk-panel {
    width: 100%;
    height: 100%;
    max-width: 900px;
    background: var(--bg);
    border: 1px solid var(--accent);
    border-radius: 8px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .wk-input {
    padding: 0.7rem 0.9rem;
    background: var(--bg);
    border: none;
    border-bottom: 1px solid var(--accent);
    color: var(--fg);
    font-size: 0.95rem;
    outline: none;
  }
  .wk-list {
    flex: 1;
    overflow-y: auto;
    padding: 0.3rem;
  }
  .wk-row {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    width: 100%;
    padding: 0.35rem 0.6rem;
    background: none;
    border: none;
    border-radius: 4px;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .wk-row.selected {
    background: var(--selection);
  }
  .wk-row.nav .wk-label {
    color: var(--muted);
  }
  .wk-row.jump .wk-label {
    color: var(--link);
  }
  .wk-row.jump .wk-key {
    color: var(--muted);
  }
  .wk-scope {
    flex: 0 0 130px;
    font-size: 0.7rem;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--panel-title);
  }
  .wk-key {
    flex: 0 0 90px;
    font-family: ui-monospace, monospace;
    color: var(--accent);
  }
  .wk-label {
    flex: 1;
  }
  .wk-empty {
    padding: 1rem;
    color: var(--muted);
    font-size: 0.85rem;
  }
  .wk-hint {
    display: flex;
    gap: 1.2rem;
    padding: 0.45rem 0.9rem;
    border-top: 1px solid var(--border);
    color: var(--muted);
    font-size: 0.75rem;
  }
</style>
