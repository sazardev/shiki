<script lang="ts">
  // Query modal (leader+q) — a Dataview-style `where ... sort ...` DSL over
  // frontmatter, live across every notebook (`shiki_core::query`). Parse
  // errors surface inline rather than silently showing stale/empty
  // results, since a query typo looking identical to "no matches" would be
  // confusing.
  import { api } from "./api";
  import type { QueryRowInfo } from "./api";
  import { input } from "./input.svelte";

  interface Props {
    onJump: (notebook: string, path: string) => void;
  }
  let { onJump }: Props = $props();

  let query = $state("");
  let rows: QueryRowInfo[] = $state([]);
  let selected = $state(0);
  let error = $state("");
  let inputEl: HTMLInputElement | undefined = $state();
  let listEl: HTMLDivElement | undefined = $state();
  let seq = 0;

  // Rows carry arbitrary frontmatter; rendering a whole giant result set as
  // buttons is what makes the panel janky, so the list is windowed and each
  // row shows only its first few fields.
  const MAX_ROWS = 500;
  const MAX_FIELDS = 4;
  const visible = $derived(rows.slice(0, MAX_ROWS));

  // ---- syntax completion (Tab accepts the first suggestion) ----
  // Mirrors shiki-core/src/query.rs's grammar:
  //   [where <expr>] [sort <field> [asc|desc]]
  //   expr := cmp (and cmp)* | (expr or expr) | (expr) | contains "text"
  //   cmp  := <field> (=|!=|>|<|>=|<=|~) <value>
  const OPS = ["=", "!=", ">", "<", ">=", "<=", "~"];
  const BASE_FIELDS = ["title", "date", "notebook", "tags", "template"];

  // Field names seen so far in this panel session (custom frontmatter keys
  // included), plus the static core ones. Sticky on purpose: narrowing the
  // query shouldn't shrink what can be suggested next.
  let seenFields: string[] = $state([...BASE_FIELDS].sort());

  function poolFor(parts: string[], idx: number): string[] {
    const prev = idx > 0 ? parts[idx - 1].toLowerCase() : "";
    const prevPrev = idx > 1 ? parts[idx - 2].toLowerCase() : "";
    if (idx === 0) return ["where", "sort"];
    if (prev === "where" || prev === "and" || prev === "or" || prev === "(") return seenFields;
    if (prev === "sort") return seenFields;
    if (prevPrev === "sort" && seenFields.includes(prev)) return ["asc", "desc"];
    if (OPS.includes(prev)) return ["today", '"..."'];
    if (seenFields.includes(prev)) return OPS;
    if (prev === "asc" || prev === "desc") return [];
    return ["and", "or"]; // right after a value
  }

  const completions = $derived.by((): string[] => {
    const endsSpace = /\s$/.test(query);
    const parts = query.trim().split(/\s+/).filter(Boolean);
    const idx = endsSpace || parts.length === 0 ? parts.length : parts.length - 1;
    const prefix = (!endsSpace && parts.length > 0 ? parts[parts.length - 1] : "").toLowerCase();
    return poolFor(parts, idx)
      .filter((c) => c.toLowerCase().startsWith(prefix) && c.toLowerCase() !== prefix)
      .slice(0, 10);
  });

  function complete(token: string) {
    const endsSpace = /\s$/.test(query);
    query = endsSpace ? `${query}${token} ` : `${query.replace(/\S*$/, token)} `;
    inputEl?.focus();
  }

  function onInputKeydown(e: KeyboardEvent) {
    if (e.key === "Tab" && completions.length > 0) {
      e.preventDefault();
      complete(completions[0]);
    }
  }

  async function runQuery(q: string) {
    const mySeq = ++seq;
    try {
      const result = await api.runNoteQuery(q);
      if (mySeq === seq) {
        rows = result;
        error = "";
        // Remember every frontmatter key this session produced, for the
        // completion pool below.
        const names = result.flatMap((r) => Object.keys(r.fields));
        if (names.length > 0) seenFields = [...new Set([...seenFields, ...names])].sort();
      }
    } catch (e) {
      if (mySeq === seq) {
        rows = [];
        error = String(e);
      }
    }
  }

  $effect(() => {
    void runQuery(query);
  });

  $effect(() => {
    void query;
    selected = 0;
  });

  $effect(() => {
    void selected;
    listEl?.querySelector<HTMLElement>(".qr-row.selected")?.scrollIntoView({ block: "nearest" });
  });

  $effect(() => {
    if (selected >= visible.length) selected = Math.max(0, visible.length - 1);
  });

  $effect(() => {
    if (input.overlay === "query") {
      query = "";
      inputEl?.focus();
    }
  });

  function close() {
    input.overlay = null;
  }

  function accept(i: number) {
    const row = rows[i];
    if (!row) return;
    close();
    onJump(row.notebook, row.path);
  }

  function onKeydown(e: KeyboardEvent) {
    switch (e.key) {
      case "Escape":
        e.preventDefault();
        close();
        return;
      case "Enter":
        e.preventDefault();
        accept(selected);
        return;
      case "ArrowDown":
        e.preventDefault();
        selected = Math.min(selected + 1, visible.length - 1);
        return;
      case "ArrowUp":
        e.preventDefault();
        selected = Math.max(selected - 1, 0);
        return;
      case "PageDown":
        e.preventDefault();
        selected = Math.min(selected + 10, visible.length - 1);
        return;
      case "PageUp":
        e.preventDefault();
        selected = Math.max(selected - 10, 0);
        return;
      case "Home":
        e.preventDefault();
        selected = 0;
        return;
      case "End":
        e.preventDefault();
        selected = Math.max(0, visible.length - 1);
        return;
    }
  }
</script>

<svelte:window onkeydown={input.overlay === "query" ? onKeydown : undefined} />

{#if input.overlay === "query"}
  <div class="qr-backdrop" onclick={(e) => e.target === e.currentTarget && close()}>
    <div class="qr-panel">
      <input
        bind:this={inputEl}
        bind:value={query}
        onkeydown={onInputKeydown}
        placeholder="where status = pending sort due asc"
        class="qr-input"
      />
      {#if completions.length > 0}
        <div class="qr-sugg">
          {#each completions as c (c)}
            <button type="button" class="qr-sugg-item" onclick={() => complete(c)}>{c}</button>
          {/each}
          <span class="qr-sugg-hint"><span class="kbd">tab</span></span>
        </div>
      {/if}
      {#if error}
        <div class="qr-error">{error}</div>
      {/if}
      <div class="qr-list" bind:this={listEl}>
        {#each visible as row, i (row.notebook + row.path)}
          <button
            type="button"
            class="qr-row"
            class:selected={i === selected}
            onclick={() => accept(i)}
            onmouseenter={() => (selected = i)}
          >
            <span class="qr-title">{row.note_title}</span>
            <span class="qr-loc">{row.location}</span>
            {#if Object.keys(row.fields).length > 0}
              <span class="qr-fields">
                {#each Object.entries(row.fields).slice(0, MAX_FIELDS) as [k, v] (k)}
                  <span class="qr-field">{k}: {v}</span>
                {/each}
              </span>
            {/if}
          </button>
        {:else}
          {#if !error}<div class="qr-empty">no matches</div>{/if}
        {/each}
        {#if rows.length > visible.length}
          <div class="qr-empty">{rows.length - visible.length} more rows — narrow the query</div>
        {/if}
      </div>
      <div class="qr-foot">{error ? "invalid query" : `${rows.length} row(s)`}</div>
    </div>
  </div>
{/if}

<style>
  .qr-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.55);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 200;
    padding: 10% 15%;
  }
  .qr-panel {
    width: 100%;
    max-height: 70vh;
    background: var(--bg);
    border: 1px solid var(--accent);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .qr-input {
    padding: 0.7rem 0.9rem;
    background: var(--bg);
    border: none;
    border-bottom: 1px solid var(--accent);
    color: var(--fg);
    font-size: 0.95rem;
  }
  .qr-sugg {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.35rem;
    padding: 0.3rem 0.9rem;
    border-bottom: 1px solid var(--border);
  }
  .qr-sugg-item {
    background: var(--highlight);
    border: 1px solid var(--border);
    color: var(--fg);
    font: inherit;
    font-size: 0.75rem;
    padding: 0.05rem 0.45rem;
    cursor: pointer;
  }
  .qr-sugg-item:hover {
    border-color: var(--accent);
    color: var(--accent);
  }
  .qr-sugg-hint {
    margin-left: auto;
    color: var(--muted);
    font-size: 0.7rem;
  }
  .qr-error {
    padding: 0.4rem 0.9rem;
    color: var(--error);
    font-size: 0.82rem;
  }
  .qr-list {
    overflow-y: auto;
    padding: 0.3rem;
  }
  .qr-row {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.1rem;
    width: 100%;
    padding: 0.35rem 0.6rem;
    background: none;
    border: none;
    color: var(--fg);
    text-align: left;
    cursor: pointer;
  }
  .qr-title {
    font-size: 0.88rem;
  }
  .qr-loc {
    color: var(--muted);
    font-size: 0.75rem;
  }
  .qr-fields {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  .qr-field {
    color: var(--tag);
    border: 1px solid color-mix(in srgb, var(--tag) 35%, transparent);
    padding: 0 0.3em;
    font-size: 0.7rem;
  }
  .qr-foot {
    padding: 0.3rem 0.9rem;
    border-top: 1px solid var(--border);
    color: var(--muted);
    font-size: 0.72rem;
  }
  .qr-row.selected {
    background: var(--selection);
  }
  .qr-empty {
    padding: 1rem;
    color: var(--muted);
    font-size: 0.85rem;
  }
</style>
