// Search / command palette for documentation.html only (this file isn't
// loaded by any other page). Indexes the page's own DOM at load time —
// every section heading and every keybinding/config-table row — rather
// than a hand-maintained index that could drift from the actual content
// above it. Pure client-side filtering; no build step, no search service,
// consistent with the rest of this site.

function buildDocSearchIndex() {
  const entries = [];

  document.querySelectorAll(".doc-page section[id]").forEach((section) => {
    const heading = section.querySelector("h2");
    if (!heading) return;
    const sectionLabel = heading.textContent.trim();

    entries.push({
      type: "Section",
      label: sectionLabel,
      detail: "",
      target: heading,
      haystack: sectionLabel.toLowerCase(),
    });

    section.querySelectorAll("h3[id], h3").forEach((h3) => {
      const label = h3.textContent.trim();
      entries.push({
        type: sectionLabel,
        label,
        detail: "",
        target: h3,
        haystack: `${sectionLabel} ${label}`.toLowerCase(),
      });
    });

    section.querySelectorAll(".ref-table tbody tr").forEach((row) => {
      const cells = row.querySelectorAll("td");
      if (cells.length < 2) return;
      const key = cells[0].textContent.trim();
      // The description is whichever cell is last (2 columns for plain
      // keybinding tables, 3 for the config tables that also show a
      // Default column) — always the descriptive one worth matching on.
      const detail = cells[cells.length - 1].textContent.trim();
      entries.push({
        type: "Keybinding/option",
        label: key,
        detail: detail.length > 140 ? `${detail.slice(0, 140)}…` : detail,
        target: row,
        haystack: `${key} ${detail}`.toLowerCase(),
      });
    });

    section.querySelectorAll(".doc-callout").forEach((callout) => {
      const title = callout.querySelector("strong");
      if (!title) return;
      const label = title.textContent.trim();
      entries.push({
        type: "How to",
        label,
        detail: "",
        target: callout,
        haystack: `${sectionLabel} ${label}`.toLowerCase(),
      });
    });
  });

  return entries;
}

function flashTarget(el) {
  const row = el.closest("tr") || el;
  row.classList.add("doc-search-highlight");
  row.scrollIntoView({ behavior: "smooth", block: "center" });
  setTimeout(() => row.classList.remove("doc-search-highlight"), 1600);
}

function escapeRegExp(str) {
  return str.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function queryTokens(query) {
  return query.trim().toLowerCase().split(/\s+/).filter(Boolean);
}

// Escapes the text, then wraps every occurrence of any query token in
// <mark>, so a result shows *why* it matched instead of leaving the
// visitor to scan the whole row.
function highlightMatches(text, tokens) {
  if (tokens.length === 0) return escapeHtml(text);
  const pattern = new RegExp(`(${tokens.map(escapeRegExp).join("|")})`, "gi");
  return text
    .split(pattern)
    .map((part, i) => (i % 2 === 1 ? `<mark>${escapeHtml(part)}</mark>` : escapeHtml(part)))
    .join("");
}

// Cheap relevance ranking: a hit in the entry's own label beats one buried
// in its description, and a prefix beats a mid-word match. Multi-word
// queries must match every token somewhere (AND), like most palettes.
function scoreEntry(entry, tokens) {
  const label = entry.label.toLowerCase();
  const detail = entry.detail.toLowerCase();
  const type = entry.type.toLowerCase();
  let score = 0;
  for (const token of tokens) {
    if (label.startsWith(token)) score += 20;
    else if (label.includes(token)) score += 10;
    if (detail.includes(token)) score += 3;
    if (type.includes(token)) score += 1;
  }
  return score;
}

function initDocSearch() {
  const input = document.getElementById("doc-search-input");
  const resultsBox = document.getElementById("doc-search-results");
  if (!input || !resultsBox) return; // only present on documentation.html

  input.setAttribute("role", "combobox");
  input.setAttribute("aria-expanded", "false");
  input.setAttribute("aria-controls", "doc-search-results");
  input.setAttribute("aria-autocomplete", "list");
  resultsBox.setAttribute("role", "listbox");

  const index = buildDocSearchIndex();
  let activeIndex = -1;
  let currentMatches = [];

  const hide = () => {
    resultsBox.hidden = true;
    input.setAttribute("aria-expanded", "false");
  };

  function render(matches, tokens) {
    currentMatches = matches;
    activeIndex = matches.length > 0 ? 0 : -1;
    input.setAttribute("aria-expanded", "true");
    resultsBox.hidden = false;

    if (matches.length === 0) {
      resultsBox.innerHTML = '<p class="doc-search-empty">No matches.</p>';
      return;
    }

    const shown = matches.slice(0, 20);
    resultsBox.innerHTML =
      `<div class="doc-search-count">${matches.length} result${matches.length === 1 ? "" : "s"}</div>` +
      shown
        .map(
          (m, i) => `
        <a href="#" class="doc-search-result${i === 0 ? " active" : ""}" data-index="${i}"
           role="option" aria-selected="${i === 0 ? "true" : "false"}">
          <div class="result-section">${escapeHtml(m.type)}</div>
          <div class="result-text"><code>${highlightMatches(m.label, tokens)}</code>${m.detail ? " — " + highlightMatches(m.detail, tokens) : ""}</div>
        </a>`
        )
        .join("") +
      `<div class="doc-search-hint">↑↓ navigate · Enter jump · Esc close</div>`;
  }

  function updateActive(newIndex) {
    const items = resultsBox.querySelectorAll(".doc-search-result");
    if (items.length === 0) return;
    activeIndex = (newIndex + items.length) % items.length;
    items.forEach((item, i) => {
      item.classList.toggle("active", i === activeIndex);
      item.setAttribute("aria-selected", String(i === activeIndex));
    });
    items[activeIndex].scrollIntoView({ block: "nearest" });
  }

  function selectActive() {
    const match = currentMatches[activeIndex];
    if (!match) return;
    // Hide the dropdown and blur *before* scrolling, not after — closing
    // the dropdown shrinks the page above the target, and doing that
    // mid-flight during a smooth scrollIntoView cancelled the animation
    // outright (confirmed live: the scroll consistently stalled at the
    // same ~60px, matching the dropdown's own height, instead of reaching
    // the target). Nothing about the target's position is still moving by
    // the time flashTarget runs this way.
    hide();
    input.blur();
    flashTarget(match.target);
  }

  input.addEventListener("input", () => {
    const tokens = queryTokens(input.value);
    if (tokens.length === 0) {
      hide();
      return;
    }
    const matches = index.filter((e) => tokens.every((t) => e.haystack.includes(t)));
    matches.sort((a, b) => scoreEntry(b, tokens) - scoreEntry(a, tokens));
    render(matches, tokens);
  });

  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      updateActive(activeIndex + 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      updateActive(activeIndex - 1);
    } else if (e.key === "Enter") {
      e.preventDefault();
      selectActive();
    } else if (e.key === "Escape") {
      hide();
      input.blur();
    }
  });

  resultsBox.addEventListener("click", (e) => {
    const item = e.target.closest(".doc-search-result");
    if (!item) return;
    e.preventDefault();
    activeIndex = Number(item.dataset.index);
    selectActive();
  });

  document.addEventListener("click", (e) => {
    if (!e.target.closest(".doc-search")) hide();
  });

  // Global "/" focuses search, same convention GitHub/most docs sites use
  // — guarded so it doesn't hijack "/" while already typing somewhere else
  // (a config example's own text, a keybinding row that happens to contain
  // "/" as a literal key, etc.).
  document.addEventListener("keydown", (e) => {
    if (e.key !== "/") return;
    const active = document.activeElement;
    const isTyping =
      active && (active.tagName === "INPUT" || active.tagName === "TEXTAREA" || active.isContentEditable);
    if (isTyping) return;
    e.preventDefault();
    input.focus();
  });
}

// Sticky-TOC scroll-spy plus the thin reading-progress line at the very top.
// Only documentation.html has the grouped sidebar (body.doc-reference);
// every other page that loads this script keeps a plain TOC with no spy.
function initDocReading() {
  const progress = document.getElementById("reading-progress");
  const toc = document.querySelector(".doc-toc");
  if (!toc) return;

  const links = Array.from(toc.querySelectorAll('a[href^="#"]'));
  const targets = links
    .map((link) => ({ link, el: document.getElementById(decodeURIComponent(link.hash.slice(1))) }))
    .filter((target) => target.el);
  if (targets.length === 0) return;

  let ticking = false;
  const update = () => {
    ticking = false;
    const doc = document.documentElement;
    const max = doc.scrollHeight - doc.clientHeight;
    if (progress) {
      progress.style.transform = `scaleX(${max > 0 ? Math.min(1, doc.scrollTop / max) : 0})`;
    }

    // The active entry is the last heading that has crossed the sticky
    // bars, which stays correct while scrolling in either direction.
    const offset = 130;
    let current = targets[0];
    for (const target of targets) {
      if (target.el.getBoundingClientRect().top <= offset) current = target;
    }
    links.forEach((link) => link.classList.toggle("active", link === current.link));
  };

  const onScroll = () => {
    if (ticking) return;
    ticking = true;
    requestAnimationFrame(update);
  };

  document.addEventListener("scroll", onScroll, { passive: true });
  window.addEventListener("resize", onScroll);
  update();
}

// Hover-permalink on every anchored subheading ("#" appears on hover).
function initHeadingAnchors() {
  document.querySelectorAll(".doc-content h3[id]").forEach((heading) => {
    const anchor = document.createElement("a");
    anchor.className = "heading-anchor";
    anchor.href = `#${heading.id}`;
    anchor.textContent = "#";
    anchor.tabIndex = -1;
    anchor.setAttribute("aria-hidden", "true");
    heading.appendChild(anchor);
  });
}

// Copy button on every `pre.code` reference block, reusing the landing
// page's .copy-btn look. The text is captured before the button is added,
// so copying never includes the button's own label.
function initCodeCopyButtons() {
  document.querySelectorAll("pre.code").forEach((pre) => {
    const text = pre.textContent;
    const button = document.createElement("button");
    button.type = "button";
    button.className = "copy-btn code-copy";
    button.textContent = "Copy";
    button.setAttribute("aria-label", "Copy code");
    button.addEventListener("click", async () => {
      if (!(await copyTextToClipboard(text))) {
        return; // clipboard blocked entirely — the code is still selectable by hand.
      }
      button.textContent = "Copied!";
      button.classList.add("copied");
      setTimeout(() => {
        button.textContent = "Copy";
        button.classList.remove("copied");
      }, 1500);
    });
    pre.appendChild(button);
  });
}

document.addEventListener("DOMContentLoaded", () => {
  initDocSearch();
  initDocReading();
  initHeadingAnchors();
  initCodeCopyButtons();
});
