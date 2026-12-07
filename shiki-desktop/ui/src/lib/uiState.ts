// Persisted desktop UI state: where the last session was and the view
// toggles worth remembering. Deliberately localStorage and not config.toml,
// for three reasons: it's per-machine UI residue (not user configuration),
// it changes constantly (every note you open), and nothing here may ever
// fail a command when it can't be written. Only names and paths are stored
// — never note content.

export interface UiState {
  notebook?: string;
  note?: string;
  sortOrder?: string;
  showDates?: boolean;
}

const KEY = "shiki.ui-state";

export function loadUiState(): UiState {
  try {
    const raw = localStorage.getItem(KEY);
    return raw ? (JSON.parse(raw) as UiState) : {};
  } catch {
    return {};
  }
}

/// Merges `patch` into the saved state. Storage failures (private mode, full
/// quota) are silently ignored: losing the cursor position is not worth an
/// error anywhere.
export function patchUiState(patch: UiState) {
  try {
    localStorage.setItem(KEY, JSON.stringify({ ...loadUiState(), ...patch }));
  } catch {
    // ignore
  }
}
