// One job: take files, ask the engine to shrink them, show what happened.
// There are no modes, presets or per-file settings — the engine decides how
// far it can go while keeping the result easy to read.

const bridge = window.__TAURI__;
const invoke = bridge?.core?.invoke?.bind(bridge.core);
const listen = bridge?.event?.listen?.bind(bridge.event);

const $ = (selector) => document.querySelector(selector);

const state = {
  files: [],
  rows: new Map(),
  /// Size of each file at the moment it was added, so the table shows a real
  /// number before Compress is pressed.
  sizes: new Map(),
  selected: new Set(),
  running: false,
};

function basename(path) {
  const parts = String(path).split(/[\\/]/);
  return parts[parts.length - 1] || String(path);
}

function fmtBytes(bytes) {
  if (bytes == null) return "—";
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB"];
  let value = bytes / 1024;
  let index = 0;
  while (value >= 1024 && index < units.length - 1) {
    value /= 1024;
    index += 1;
  }
  return `${value.toFixed(value >= 100 ? 0 : 1)} ${units[index]}`;
}

function fmtPercent(fraction) {
  const pct = fraction * 100;
  return `${pct.toFixed(pct >= 10 ? 0 : 1)}%`;
}

function pill(kind, text, title) {
  const span = document.createElement("span");
  span.className = `pill ${kind}`;
  span.textContent = text;
  if (title) span.title = title;
  return span;
}

function resultPill(row) {
  if (!row) return pill("pending", "Waiting", "Not started yet.");

  if (row.outcome === "compressed") {
    const detail =
      row.score != null
        ? `Quality checked: score ${row.score.toFixed(1)}, minimum ${row.floor.toFixed(1)}.`
        : "The pixels are exactly the same as in the original.";
    return pill("good", "Done", detail);
  }

  if (row.outcome === "already-optimal") {
    return pill("muted", "Already small", row.notes.join(" ") || "Nothing smaller could be made.");
  }

  return pill("bad", "Could not compress", row.notes.join(" ") || "Unknown reason.");
}

function numCell(text) {
  const td = document.createElement("td");
  td.className = "num";
  td.textContent = text;
  return td;
}

function renderRow(path, row) {
  const tr = document.createElement("tr");

  const selectCell = document.createElement("td");
  selectCell.className = "check";
  const check = document.createElement("input");
  check.type = "checkbox";
  check.className = "row-check";
  check.checked = state.selected.has(path);
  check.disabled = state.running;
  check.setAttribute("aria-label", `Select ${basename(path)}`);
  check.addEventListener("change", () => {
    if (check.checked) state.selected.add(path);
    else state.selected.delete(path);
    syncSelection();
  });
  selectCell.appendChild(check);
  tr.appendChild(selectCell);

  const fileCell = document.createElement("td");
  const file = document.createElement("div");
  file.className = "file";

  const name = document.createElement("span");
  name.className = "name";
  name.textContent = basename(path);
  name.title = String(path);
  file.appendChild(name);

  if (row?.notes?.length) {
    const note = document.createElement("span");
    note.className = "note";
    note.textContent = row.notes.join(" ");
    note.title = row.notes.join("\n");
    file.appendChild(note);
  }

  fileCell.appendChild(file);
  tr.appendChild(fileCell);

  // The row's measured size wins; the size captured on load is used until the
  // run reaches this file. Either way the Current size column is never blank.
  const sourceBytes = row?.sourceBytes ?? state.sizes.get(path) ?? null;
  tr.appendChild(numCell(fmtBytes(sourceBytes)));

  const saved = document.createElement("td");
  saved.className = "saved num";
  if (row?.outputBytes != null && row.sourceBytes > 0) {
    tr.appendChild(numCell(fmtBytes(row.outputBytes)));
    saved.textContent = fmtPercent(1 - row.outputBytes / row.sourceBytes);
    saved.classList.add("good");
  } else {
    tr.appendChild(numCell("—"));
    saved.textContent = "—";
  }
  tr.appendChild(saved);

  const result = document.createElement("td");
  result.appendChild(resultPill(row));
  tr.appendChild(result);

  const removeCell = document.createElement("td");
  removeCell.className = "check";
  const remove = document.createElement("button");
  remove.type = "button";
  remove.className = "remove-row";
  remove.textContent = "×";
  remove.title = `Remove ${basename(path)} from the list`;
  remove.setAttribute("aria-label", remove.title);
  remove.disabled = state.running;
  remove.addEventListener("click", () => removeFiles([path]));
  removeCell.appendChild(remove);
  tr.appendChild(removeCell);

  return tr;
}

function renderRows() {
  const table = $("#rows");
  const body = table.querySelector("tbody");
  body.replaceChildren();

  table.hidden = state.files.length === 0;
  $("#drop").hidden = state.files.length > 0;

  for (const path of state.files) {
    body.appendChild(renderRow(path, state.rows.get(path)));
  }

  syncSelection();
}

/// Keep the header checkbox and Remove selected button in step with the rows.
function syncSelection() {
  const all = $("#select-all");
  const chosen = state.files.filter((path) => state.selected.has(path)).length;

  all.checked = state.files.length > 0 && chosen === state.files.length;
  all.indeterminate = chosen > 0 && chosen < state.files.length;
  all.disabled = state.running || state.files.length === 0;

  const button = $("#remove-selected");
  button.disabled = state.running || chosen === 0;
  button.textContent = chosen > 0 ? `Remove selected (${chosen})` : "Remove selected";
}

/// Drop files from the list. Nothing on disk is deleted.
function removeFiles(paths) {
  if (state.running) return;

  const gone = new Set(paths);
  state.files = state.files.filter((path) => !gone.has(path));
  for (const path of gone) {
    state.rows.delete(path);
    state.sizes.delete(path);
    state.selected.delete(path);
  }

  renderRows();
  renderSummary();
  updateRunState();
}

function renderSummary() {
  const el = $("#summary");
  el.replaceChildren();

  if (state.files.length === 0) {
    el.textContent = "";
    return;
  }

  let sourceBytes = 0;
  let outputBytes = 0;
  let done = 0;
  let compressed = 0;
  let optimal = 0;
  let failed = 0;

  for (const path of state.files) {
    const row = state.rows.get(path);
    sourceBytes += row?.sourceBytes ?? state.sizes.get(path) ?? 0;
    if (!row) continue;
    done += 1;
    outputBytes += row.outputBytes ?? row.sourceBytes;
    if (row.outcome === "compressed") compressed += 1;
    else if (row.outcome === "already-optimal") optimal += 1;
    else if (row.outcome === "failed") failed += 1;
  }

  const strong = (text) => {
    const node = document.createElement("strong");
    node.textContent = text;
    return node;
  };

  const parts = [
    strong(
      `${state.files.length} file${state.files.length === 1 ? "" : "s"} · ${fmtBytes(sourceBytes)}`,
    ),
  ];

  if (done > 0) {
    parts.push(document.createTextNode(" · "));
    parts.push(document.createTextNode(`${fmtBytes(sourceBytes)} → ${fmtBytes(outputBytes)} · `));
    parts.push(strong(`${fmtPercent(1 - outputBytes / sourceBytes)} smaller`));
  }

  if (state.running) {
    parts.push(document.createTextNode(` · ${done} of ${state.files.length} done`));
  } else if (done > 0) {
    const detail = [`${compressed} compressed`];
    if (optimal > 0) detail.push(`${optimal} already small`);
    if (failed > 0) detail.push(`${failed} could not be compressed`);
    parts.push(document.createTextNode(` · ${detail.join(" · ")}`));
  }

  parts.push(document.createTextNode(" · drop more files any time"));
  el.append(...parts);
}

function updateRunState() {
  const button = $("#run");
  button.disabled = state.running || state.files.length === 0;
  button.textContent = state.running ? "Compressing…" : "Compress";
  $("#add").disabled = state.running;
  syncSelection();
}

async function addFiles(paths) {
  const seen = new Set(state.files);
  const fresh = [];

  for (const path of paths) {
    if (typeof path !== "string" || path.length === 0) continue;
    if (seen.has(path)) continue;
    seen.add(path);
    state.files.push(path);
    fresh.push(path);
  }

  if (fresh.length === 0) return;

  renderRows();
  renderSummary();
  updateRunState();

  // Ask the shell for sizes on disk so the table shows a real number straight
  // away, before anything is compressed.
  if (!invoke) return;
  try {
    const infos = await invoke("describe_files", { files: fresh });
    for (const info of infos ?? []) state.sizes.set(info.path, info.bytes ?? null);
    renderRows();
    renderSummary();
  } catch (err) {
    console.error("could not read file sizes", err);
  }
}

async function pickFiles() {
  if (!invoke || state.running) return;
  try {
    await addFiles((await invoke("pick_files")) ?? []);
  } catch (err) {
    console.error("file picker failed", err);
  }
}

async function run() {
  if (!invoke || state.running || state.files.length === 0) return;

  state.rows.clear();
  renderRows();
  renderSummary();
  state.running = true;
  updateRunState();

  try {
    const report = await invoke("compress", { files: [...state.files] });
    for (const row of report.rows) state.rows.set(row.source, row);
    renderRows();
  } catch (err) {
    const el = $("#summary");
    el.replaceChildren();
    el.textContent = `The run could not start: ${err}`;
  } finally {
    state.running = false;
    // Rows were rendered while the run was still active, so their checkboxes
    // and remove buttons were disabled. Rebuild them now that it is over.
    renderRows();
    updateRunState();
    renderSummary();
  }
}

function wire() {
  $("#add").addEventListener("click", pickFiles);
  $("#drop").addEventListener("click", pickFiles);
  $("#run").addEventListener("click", run);

  $("#select-all").addEventListener("change", (event) => {
    state.selected.clear();
    if (event.target.checked) {
      for (const path of state.files) state.selected.add(path);
    }
    renderRows();
    renderSummary();
  });

  $("#remove-selected").addEventListener("click", () => {
    removeFiles([...state.selected]);
  });

  window.addEventListener("keydown", (event) => {
    if (event.key === "Delete" || event.key === "Backspace") {
      const target = event.target;
      if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) return;
      if (state.selected.size > 0) {
        event.preventDefault();
        removeFiles([...state.selected]);
      }
      return;
    }
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      run();
    }
  });
}

async function init() {
  wire();

  if (!invoke) {
    $("#summary").textContent = "Start the app with `npm run dev` to compress files.";
    renderRows();
    return;
  }

  if (listen) {
    await listen("tauri://drag-enter", () => $("#drop").classList.add("over"));
    await listen("tauri://drag-leave", () => $("#drop").classList.remove("over"));
    await listen("tauri://drag-drop", (event) => {
      $("#drop").classList.remove("over");
      addFiles(event.payload?.paths ?? []);
    });

    await listen("row", (event) => {
      const row = event.payload;
      state.rows.set(row.source, row);
      renderRows();
      renderSummary();
    });
  }

  renderRows();
  renderSummary();
}

init();
