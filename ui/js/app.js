import { api } from "./api.js";
import { TRANSLATIONS } from "./i18n.js";
import { GraphPlotter } from "./graph-canvas.js";

const THEMES = ["dark", "light", "nord", "oled"];
const THEME_NAMES = { dark: "Dark", light: "Light", nord: "Nord", oled: "OLED" };
const GRAPH_COLORS = ["#38BDF8", "#A78BFA", "#34D399", "#FB7185", "#FBBF24"];

const SAMPLE_SCRATCHPAD = `# Smart Scratchpad (Bloco de Cálculos ao Vivo)
salario = 8500
aluguel = 2200
mercado = 1350
reserva = salario * 20%
livre = salario - aluguel - mercado - reserva
sum`;

const state = {
  mode: "scientific",
  theme: "dark",
  lang: "pt",
  angleMode: "deg",
  alwaysOnTop: false,
  lastAns: "0",
  history: [],
  memories: [{ id: "m1", label: "M1", value: "0" }],
  scratchpadText: SAMPLE_SCRATCHPAD,
  // Graphing
  graphFunctions: ["sin(x)", "cos(x)"],
  plotter: null,
  // Programmer
  progRawU64: "0",
  progInputBuffer: "",
  progPendingOp: null,
  progPendingLhs: null,
  progRadix: 16,
  progWordSize: "qword",
  progSigned: true,
  // Converter
  unitCategories: [],
  activeCategory: "length",
};

const $ = (sel) => document.querySelector(sel);
const $$ = (sel) => Array.from(document.querySelectorAll(sel));

function t(path) {
  const parts = path.split(".");
  let cur = TRANSLATIONS[state.lang] || TRANSLATIONS.pt;
  for (const p of parts) {
    if (cur && cur[p] !== undefined) cur = cur[p];
    else return path;
  }
  return cur;
}

function showToast(msg) {
  const el = $("#toast");
  el.textContent = msg || t("calc.copied");
  el.classList.remove("hidden");
  clearTimeout(showToast._timer);
  showToast._timer = setTimeout(() => el.classList.add("hidden"), 1400);
}

async function copyText(text) {
  if (!text) return;
  try {
    await navigator.clipboard.writeText(String(text));
    showToast(t("calc.copied"));
  } catch (_) {
    // Fallback
  }
}

let saveTimer = null;
function schedulePersist() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    api
      .savePersistedData({
        theme: state.theme,
        lang: state.lang,
        angle_mode: state.angleMode,
        scratchpad_text: state.scratchpadText,
        history: state.history.slice(0, 200),
        memories: state.memories,
      })
      .catch(() => {});
  }, 350);
}

function applyTheme(theme) {
  state.theme = THEMES.includes(theme) ? theme : "dark";
  document.documentElement.setAttribute("data-theme", state.theme);
  $("#theme-label").textContent = THEME_NAMES[state.theme];
  if (state.plotter) state.plotter.render();
}

function applyLanguage(lang) {
  state.lang = lang === "en" ? "en" : "pt";
  $("#btn-lang").textContent = state.lang.toUpperCase();
  document.documentElement.lang = state.lang === "pt" ? "pt-BR" : "en";

  $$("[data-i18n]").forEach((el) => {
    const key = el.getAttribute("data-i18n");
    el.textContent = t(key);
  });

  $("#sci-input").placeholder = t("calc.placeholder");
  $("#rpn-input").placeholder = t("rpn.inputPlaceholder");
  $("#history-search").placeholder = t("drawer.searchHistory");
  $("#btn-pin").title = t("header.pinTitle");
  $("#btn-drawer").title = t("header.historyTitle");
  $("#btn-prog-signed").textContent = state.progSigned ? t("prog.signed") : t("prog.unsigned");
  $("#active-mode-badge").textContent = t(`modes.${state.mode}`);

  renderUnitCategories();
  populateUnitSelects(false);
  runUnitConversion();
  runDateCalculations();
  renderHistory();
}

function setAngleMode(angle) {
  state.angleMode = angle;
  $$("#angle-group .seg-btn").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.angle === angle);
  });
  updateScientificPreview();
  if (state.mode === "scratchpad") runScratchpad();
  if (state.mode === "graph") runGraphPlot();
  schedulePersist();
}

function switchMode(mode) {
  state.mode = mode;
  $$(".nav-item").forEach((b) => b.classList.toggle("active", b.dataset.mode === mode));
  $$(".mode-panel").forEach((p) => p.classList.toggle("active", p.id === `panel-${mode}`));
  $("#active-mode-badge").textContent = t(`modes.${mode}`);

  // Auto-close mobile nav overlay on small widths
  if (window.innerWidth <= 640) {
    $("#nav-rail").classList.add("collapsed");
  }

  if (mode === "scientific") {
    $("#sci-input").focus();
  } else if (mode === "scratchpad") {
    runScratchpad();
    $("#sp-editor").focus();
  } else if (mode === "rpn") {
    refreshRpnView();
    $("#rpn-input").focus();
  } else if (mode === "graph") {
    setTimeout(() => {
      state.plotter.resize();
      runGraphPlot();
    }, 20);
  } else if (mode === "programmer") {
    refreshProgrammerView();
  } else if (mode === "converter") {
    runUnitConversion();
  } else if (mode === "finance") {
    runCompoundInterest();
    runLoanCalculation();
    runDateCalculations();
  }
}

/* =========================================================================
   1. SCIENTIFIC & STANDARD CALCULATOR
   ========================================================================= */
function insertAtCursor(inputEl, text) {
  const start = inputEl.selectionStart ?? inputEl.value.length;
  const end = inputEl.selectionEnd ?? inputEl.value.length;
  const before = inputEl.value.slice(0, start);
  const after = inputEl.value.slice(end);
  inputEl.value = before + text + after;
  const nextPos = start + text.length;
  inputEl.setSelectionRange(nextPos, nextPos);
  inputEl.focus();
  updateScientificPreview();
}

async function updateScientificPreview() {
  const expr = $("#sci-input").value.trim();
  const resEl = $("#sci-result");
  const fracBadge = $("#sci-fraction-badge");
  const hexBadge = $("#sci-hex-badge");
  const sciBadge = $("#sci-scientific-badge");

  if (!expr) {
    resEl.textContent = "0";
    resEl.classList.remove("error");
    fracBadge.classList.add("hidden");
    hexBadge.classList.add("hidden");
    sciBadge.classList.add("hidden");
    return;
  }

  try {
    const resp = await api.evalPreview(expr, state.angleMode);
    resEl.textContent = resp.formatted;
    resEl.classList.remove("error");

    if (resp.fraction) {
      fracBadge.textContent = `= ${resp.fraction}`;
      fracBadge.dataset.copy = resp.fraction.split(" ")[0];
      fracBadge.classList.remove("hidden");
    } else {
      fracBadge.classList.add("hidden");
    }

    if (resp.hex_preview) {
      hexBadge.textContent = resp.hex_preview;
      hexBadge.dataset.copy = resp.hex_preview;
      hexBadge.classList.remove("hidden");
    } else {
      hexBadge.classList.add("hidden");
    }

    if (resp.formatted !== "0" && resp.scientific && resp.formatted.length > 7) {
      sciBadge.textContent = resp.scientific;
      sciBadge.dataset.copy = resp.scientific;
      sciBadge.classList.remove("hidden");
    } else {
      sciBadge.classList.add("hidden");
    }
  } catch (_) {
    // Keep last preview subtle while user is mid-typing
  }
}

async function evaluateScientificCommit() {
  const inputEl = $("#sci-input");
  const expr = inputEl.value.trim();
  if (!expr) return;
  const resEl = $("#sci-result");

  try {
    const resp = await api.evalExpr(expr, state.angleMode);
    state.lastAns = resp.formatted;
    resEl.textContent = resp.formatted;
    resEl.classList.remove("error");
    $("#sci-last-expr").textContent = resp.assigned_var
      ? `${resp.assigned_var} = ${resp.formatted}`
      : `${expr} = ${resp.formatted}`;

    addHistoryEntry("scientific", expr, resp.formatted, resp.fraction);
    inputEl.value = resp.formatted;
    inputEl.setSelectionRange(inputEl.value.length, inputEl.value.length);
    updateScientificPreview();
  } catch (err) {
    resEl.textContent = String(err);
    resEl.classList.add("error");
  }
}

/* =========================================================================
   2. SMART SCRATCHPAD / PAPER TAPE
   ========================================================================= */
async function runScratchpad() {
  const editor = $("#sp-editor");
  state.scratchpadText = editor.value;
  const res = await api.evalScratchpad(state.scratchpadText, state.angleMode);

  // Line numbers
  const count = Math.max(res.lines.length, 1);
  $("#sp-gutter").innerHTML = Array.from({ length: count }, (_, i) => `<div>${i + 1}</div>`).join("");

  // Results column
  $("#sp-results").innerHTML = res.lines
    .map((line) => {
      if (line.is_comment_or_empty) {
        return `<div class="sp-res-line"></div>`;
      }
      if (line.error) {
        return `<div class="sp-res-line"><span class="sp-res-err" title="${escapeHtml(line.error)}">⚠</span></div>`;
      }
      const varTag = line.assigned_var ? `<span class="sp-res-var">${escapeHtml(line.assigned_var)} →</span>` : "";
      const fracTitle = line.fraction ? ` (${line.fraction})` : "";
      return `<div class="sp-res-line">${varTag}<span class="sp-res-val" data-copy="${escapeHtml(
        line.formatted || ""
      )}" title="Clique para copiar${escapeHtml(fracTitle)}">${escapeHtml(line.formatted || "")}</span></div>`;
    })
    .join("");

  $("#sp-block-sum").textContent = res.block_sum;
  $("#sp-grand-total").textContent = res.grand_total;
  schedulePersist();
}

/* =========================================================================
   3. ENGINEERING RPN STACK
   ========================================================================= */
function renderRpnState(view) {
  const container = $("#rpn-stack-view");
  if (!view.stack || view.stack.length === 0) {
    container.innerHTML = `<div class="rpn-empty">${escapeHtml(t("rpn.emptyStack"))}</div>`;
    return;
  }
  container.innerHTML = view.stack
    .map((item, idx) => {
      const isTop = idx === view.stack.length - 1;
      const frac = item.fraction ? `<span class="meta-badge accent">${escapeHtml(item.fraction)}</span>` : "";
      return `<div class="rpn-row ${isTop ? "top-x" : ""}">
        <span class="rpn-reg">${escapeHtml(item.register)}:</span>
        <div class="flex-gap">
          ${frac}
          <span class="rpn-val" data-copy="${escapeHtml(item.formatted)}">${escapeHtml(item.formatted)}</span>
        </div>
      </div>`;
    })
    .join("");
  container.scrollTop = container.scrollHeight;
}

async function refreshRpnView() {
  const view = await api.rpnGetState();
  renderRpnState(view);
}

async function rpnEnterOrDup() {
  const input = $("#rpn-input");
  const val = input.value.trim();
  try {
    if (val) {
      const view = await api.rpnPush(val, state.angleMode);
      input.value = "";
      renderRpnState(view);
    } else {
      const view = await api.rpnOp("dup", state.angleMode);
      renderRpnState(view);
    }
  } catch (err) {
    showToast(String(err));
  }
}

async function handleRpnOp(op) {
  const input = $("#rpn-input");
  const pending = input.value.trim();
  try {
    // If user typed a number and immediately clicked `+`, push the number first just like an HP calculator!
    if (pending && !["clear", "undo"].includes(op)) {
      await api.rpnPush(pending, state.angleMode);
      input.value = "";
    }
    const view = await api.rpnOp(op, state.angleMode);
    renderRpnState(view);
  } catch (err) {
    showToast(String(err));
  }
}

/* =========================================================================
   4. 2D FUNCTION GRAPHING
   ========================================================================= */
function renderGraphInputs() {
  const list = $("#graph-func-list");
  list.innerHTML = state.graphFunctions
    .map((fn, idx) => {
      const color = GRAPH_COLORS[idx % GRAPH_COLORS.length];
      const delBtn =
        state.graphFunctions.length > 1
          ? `<button class="func-del" data-del-idx="${idx}" title="Remover">✕</button>`
          : "";
      return `<div class="graph-func-item">
        <span class="func-dot" style="background:${color}"></span>
        <span class="func-prefix">f${idx + 1}(x)=</span>
        <input class="func-input" data-fn-idx="${idx}" value="${escapeHtml(fn)}" spellcheck="false" />
        ${delBtn}
      </div>`;
    })
    .join("");
}

async function runGraphPlot() {
  if (!state.plotter) return;
  const showDeriv = $("#chk-graph-deriv").checked;
  const showIntegral = $("#chk-graph-integral").checked;
  let integralBounds = null;
  if (showIntegral) {
    const a = parseFloat($("#graph-int-a").value) || 0;
    const b = parseFloat($("#graph-int-b").value) || 0;
    integralBounds = [a, b];
  }

  try {
    const resp = await api.plotGraph({
      expressions: state.graphFunctions,
      x_min: state.plotter.xMin,
      x_max: state.plotter.xMax,
      samples: 650,
      angle_mode: state.angleMode,
      show_derivative: showDeriv,
      integral_bounds: integralBounds,
    });
    state.plotter.setData(resp, integralBounds);

    const first = resp.series[0];
    if (showIntegral && first && first.integral_value !== null && first.integral_value !== undefined) {
      $("#graph-int-result").textContent = `∫ ≈ ${Number(first.integral_value.toFixed(6))}`;
    } else {
      $("#graph-int-result").textContent = "";
    }

    const specials = first ? first.special_points || [] : [];
    if (specials.length === 0) {
      $("#graph-specials-list").innerHTML = `<span class="sp-hint">${escapeHtml(t("graph.noSpecial"))}</span>`;
    } else {
      $("#graph-specials-list").innerHTML = specials
        .slice(0, 12)
        .map((sp) => {
          const tag = sp.kind === "root" ? "Raiz/Zero" : sp.kind === "max" ? "Máx" : sp.kind === "min" ? "Mín" : "f(0)";
          return `<span class="meta-badge ${sp.kind === "root" ? "accent" : ""}">${tag}: (${Number(
            sp.x.toFixed(4)
          )}, ${Number(sp.y.toFixed(4))})</span>`;
        })
        .join("");
    }
  } catch (err) {
    showToast(String(err));
  }
}

/* =========================================================================
   5. 64-BIT PROGRAMMER MODE
   ========================================================================= */
function renderProgrammerView(view) {
  state.progRawU64 = view.raw_u64;
  $("#prog-val-hex").textContent = view.hex;
  $("#prog-val-dec").textContent = view.active_dec;
  $("#prog-val-oct").textContent = view.oct;
  $("#prog-val-bin").textContent = view.bin;
  $("#prog-ascii").textContent = view.ascii_preview;
  $("#prog-popcnt").textContent = view.popcount;
  $("#prog-clz").textContent = view.leading_zeros;
  $("#prog-ctz").textContent = view.trailing_zeros;

  // Render 64-bit matrix grouped into 16 nibbles (from bit 63 down to bit 0)
  const maxBit =
    state.progWordSize === "qword"
      ? 64
      : state.progWordSize === "dword"
      ? 32
      : state.progWordSize === "word"
      ? 16
      : 8;

  const nibblesHtml = [];
  for (let nib = 15; nib >= 0; nib--) {
    const hi = nib * 4 + 3;
    const lo = nib * 4;
    let bitsBtns = "";
    for (let b = hi; b >= lo; b--) {
      const bitVal = view.bits[b] || 0;
      const disabled = b >= maxBit ? "disabled" : "";
      bitsBtns += `<button class="bit-btn ${bitVal ? "on" : ""}" data-bit="${b}" ${disabled}>${bitVal}</button>`;
    }
    nibblesHtml.push(`<div class="nibble-box">
      <div class="nibble-bits">${bitsBtns}</div>
      <div class="nibble-idx"><span>${hi}</span><span>${lo}</span></div>
    </div>`);
  }
  $("#prog-bit-grid").innerHTML = nibblesHtml.join("");
  updateProgrammerHexKeys();
}

function updateProgrammerHexKeys() {
  $$("#panel-programmer [data-prog-digit]").forEach((btn) => {
    const d = btn.dataset.progDigit;
    const val = parseInt(d, 16);
    btn.disabled = val >= state.progRadix;
  });
}

async function refreshProgrammerView() {
  const view = await api.progReformat(state.progRawU64, state.progWordSize, state.progSigned);
  renderProgrammerView(view);
}

async function appendProgrammerDigit(digit) {
  state.progInputBuffer += digit;
  try {
    const view = await api.progParse(
      state.progInputBuffer,
      state.progRadix,
      state.progWordSize,
      state.progSigned
    );
    renderProgrammerView(view);
  } catch (err) {
    state.progInputBuffer = state.progInputBuffer.slice(0, -1);
    showToast(String(err));
  }
}

/* =========================================================================
   6. UNIVERSAL UNIT CONVERTER
   ========================================================================= */
function renderUnitCategories() {
  const wrap = $("#conv-categories");
  wrap.innerHTML = state.unitCategories
    .map((c) => {
      const label = state.lang === "en" ? c.name_en : c.name_pt;
      return `<button class="cat-pill ${c.id === state.activeCategory ? "active" : ""}" data-cat="${c.id}">${escapeHtml(
        label
      )}</button>`;
    })
    .join("");
}

function populateUnitSelects(resetDefaults = true) {
  const cat = state.unitCategories.find((c) => c.id === state.activeCategory);
  if (!cat) return;
  const fromSel = $("#conv-from");
  const toSel = $("#conv-to");
  const prevFrom = fromSel.value;
  const prevTo = toSel.value;

  const opts = cat.units
    .map((u) => {
      const name = state.lang === "en" ? u.name_en : u.name_pt;
      return `<option value="${u.id}">${escapeHtml(name)} (${escapeHtml(u.symbol)})</option>`;
    })
    .join("");
  fromSel.innerHTML = opts;
  toSel.innerHTML = opts;

  if (!resetDefaults && cat.units.some((u) => u.id === prevFrom)) {
    fromSel.value = prevFrom;
    toSel.value = prevTo;
  } else if (cat.units.length >= 2) {
    // Pick practical defaults (e.g. m -> km or c -> f)
    const defFrom = cat.id === "length" ? "m" : cat.id === "mass" ? "kg" : cat.id === "data" ? "GiB" : cat.units[0].id;
    const defTo = cat.id === "length" ? "ft" : cat.id === "mass" ? "lb" : cat.id === "data" ? "MiB" : cat.units[1].id;
    fromSel.value = defFrom;
    toSel.value = defTo;
  }
}

async function runUnitConversion() {
  if (!state.unitCategories.length) return;
  const val = parseFloat($("#conv-input").value);
  if (!Number.isFinite(val)) return;
  const fromU = $("#conv-from").value;
  const toU = $("#conv-to").value;
  try {
    const res = await api.convertUnits(state.activeCategory, fromU, toU, val);
    $("#conv-output").textContent = res.primary_formatted;
    $("#conv-all-grid").innerHTML = res.all_units
      .map((u) => {
        const name = state.lang === "en" ? u.name_en : u.name_pt;
        return `<div class="conv-card" data-copy="${escapeHtml(u.formatted)}">
          <div class="conv-card-val">${escapeHtml(u.formatted)} <small>${escapeHtml(u.symbol)}</small></div>
          <div class="conv-card-name">${escapeHtml(name)}</div>
        </div>`;
      })
      .join("");
  } catch (err) {
    $("#conv-output").textContent = "—";
  }
}

/* =========================================================================
   7. FINANCIAL & DATE CALCULATORS
   ========================================================================= */
function fmtMoney(num) {
  return Number(num || 0).toLocaleString(state.lang === "en" ? "en-US" : "pt-BR", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  });
}

async function runCompoundInterest() {
  const principal = parseFloat($("#ci-principal").value) || 0;
  const pmt = parseFloat($("#ci-pmt").value) || 0;
  const rate = parseFloat($("#ci-rate").value) || 0;
  const years = parseInt($("#ci-years").value, 10) || 1;
  const begin = $("#ci-begin").checked;

  try {
    const res = await api.calcCompoundInterest(principal, pmt, rate, years, begin);
    $("#ci-summary").innerHTML = `
      <div class="kpi-card"><small>${t("fin.futureValue")}</small><strong>${fmtMoney(res.future_value)}</strong></div>
      <div class="kpi-card"><small>${t("fin.totalInvested")}</small><strong>${fmtMoney(res.total_invested)}</strong></div>
      <div class="kpi-card"><small>${t("fin.totalInterest")}</small><strong>${fmtMoney(res.total_interest)}</strong></div>
      <div class="kpi-card"><small>${t("fin.effRate")}</small><strong>${res.effective_annual_rate_pct}%</strong></div>
    `;
    $("#ci-tbody").innerHTML = res.schedule
      .map(
        (r) => `<tr>
        <td>${r.year}</td>
        <td>${fmtMoney(r.total_invested)}</td>
        <td>${fmtMoney(r.interest_earned)}</td>
        <td><strong>${fmtMoney(r.balance)}</strong></td>
      </tr>`
      )
      .join("");
  } catch (err) {
    showToast(String(err));
  }
}

async function runLoanCalculation() {
  const amount = parseFloat($("#loan-amount").value) || 1000;
  const rate = parseFloat($("#loan-rate").value) || 0;
  const months = parseInt($("#loan-months").value, 10) || 12;
  const system = $("#loan-system").value;

  try {
    const res = await api.calcLoan(amount, rate, months, system);
    $("#loan-summary").innerHTML = `
      <div class="kpi-card"><small>${t("fin.firstPmt")}</small><strong>${fmtMoney(res.first_payment)}</strong></div>
      <div class="kpi-card"><small>${t("fin.lastPmt")}</small><strong>${fmtMoney(res.last_payment)}</strong></div>
      <div class="kpi-card"><small>${t("fin.totalPaid")}</small><strong>${fmtMoney(res.total_paid)}</strong></div>
      <div class="kpi-card"><small>${t("fin.totalInterest")}</small><strong>${fmtMoney(res.total_interest)}</strong></div>
    `;
    $("#loan-tbody").innerHTML = res.schedule
      .map(
        (r) => `<tr>
        <td>${r.installment}</td>
        <td><strong>${fmtMoney(r.payment)}</strong></td>
        <td>${fmtMoney(r.principal_part)}</td>
        <td>${fmtMoney(r.interest_part)}</td>
        <td>${fmtMoney(r.remaining_balance)}</td>
      </tr>`
      )
      .join("");
  } catch (err) {
    showToast(String(err));
  }
}

async function runDateCalculations() {
  const s1 = $("#date-diff-start").value;
  const s2 = $("#date-diff-end").value;
  if (s1 && s2) {
    try {
      const diff = await api.calcDateDiff(s1, s2);
      const spanText =
        state.lang === "en"
          ? `${diff.years}y, ${diff.months}m, ${diff.days}d`
          : `${diff.years} ano(s), ${diff.months} mês(es) e ${diff.days} dia(s)`;
      $("#date-diff-results").innerHTML = `
        <div class="kpi-card"><small>${t("fin.exactSpan")}</small><strong>${spanText}</strong></div>
        <div class="kpi-card"><small>${t("fin.totalDays")}</small><strong>${diff.total_days}</strong></div>
        <div class="kpi-card"><small>${t("fin.businessDays")}</small><strong>${diff.business_days}</strong></div>
        <div class="kpi-card"><small>${t("fin.weeksSpan")}</small><strong>${diff.total_weeks}w + ${diff.remaining_days_after_weeks}d</strong></div>
      `;
    } catch (_) {}
  }

  const os = $("#date-off-start").value;
  if (os) {
    const ay = parseInt($("#date-off-years").value, 10) || 0;
    const am = parseInt($("#date-off-months").value, 10) || 0;
    const ad = parseInt($("#date-off-days").value, 10) || 0;
    try {
      const off = await api.calcDateOffset(os, ay, am, ad);
      const weekdays = t("fin.weekdays");
      const wName = weekdays[off.weekday_index] || "";
      $("#date-off-results").innerHTML = `
        <div class="kpi-card"><small>${t("fin.resultDate")}</small><strong>${off.result_date}</strong></div>
        <div class="kpi-card"><small>ISO Week ${off.iso_week}</small><strong>${wName}</strong></div>
      `;
    } catch (_) {}
  }
}

/* =========================================================================
   8. PERSISTENT HISTORY & NAMED MEMORY DRAWER
   ========================================================================= */
function addHistoryEntry(mode, expression, result, fraction) {
  const entry = {
    id: `${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
    mode,
    expression,
    result,
    fraction: fraction || null,
    timestamp: new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }),
    pinned: false,
  };
  state.history.unshift(entry);
  renderHistory();
  schedulePersist();
}

function renderHistory() {
  const query = ($("#history-search").value || "").toLowerCase();
  const filtered = state.history.filter(
    (h) => h.expression.toLowerCase().includes(query) || h.result.toLowerCase().includes(query)
  );
  // Show pinned items first
  filtered.sort((a, b) => Number(b.pinned) - Number(a.pinned));

  const list = $("#history-list");
  if (filtered.length === 0) {
    list.innerHTML = `<div class="rpn-empty">${escapeHtml(t("drawer.emptyHistory"))}</div>`;
    return;
  }

  list.innerHTML = filtered
    .map(
      (h) => `<div class="hist-item">
      <div class="hist-top">
        <span class="hist-expr" data-load-expr="${escapeHtml(h.expression)}">${escapeHtml(h.expression)}</span>
        <div class="mini-actions">
          <button class="mini-act-btn ${h.pinned ? "pinned" : ""}" data-hist-pin="${h.id}" title="Fixar">★</button>
          <button class="mini-act-btn" data-hist-del="${h.id}" title="Excluir">✕</button>
        </div>
      </div>
      <div class="hist-res" data-copy="${escapeHtml(h.result)}">= ${escapeHtml(h.result)}</div>
    </div>`
    )
    .join("");
}

function renderMemories() {
  const list = $("#memory-list");
  list.innerHTML = state.memories
    .map(
      (m, idx) => `<div class="mem-item">
      <div class="mem-top">
        <input class="mem-label-input" data-mem-rename="${m.id}" value="${escapeHtml(m.label)}" />
        <div class="mini-actions">
          <button class="mini-act-btn" data-mem-slot-op="m+" data-mem-id="${m.id}">M+</button>
          <button class="mini-act-btn" data-mem-slot-op="m-" data-mem-id="${m.id}">M−</button>
          <button class="mini-act-btn" data-mem-slot-op="ms" data-mem-id="${m.id}">MS</button>
          ${
            idx > 0
              ? `<button class="mini-act-btn" data-mem-slot-op="del" data-mem-id="${m.id}">✕</button>`
              : ""
          }
        </div>
      </div>
      <div class="mem-val" data-mem-recall="${escapeHtml(m.value)}" title="Clique para inserir valor">${escapeHtml(
        m.value
      )}</div>
    </div>`
    )
    .join("");
}

async function handleMemoryOperation(op, slotId = null) {
  const slot = slotId ? state.memories.find((m) => m.id === slotId) : state.memories[0];
  if (!slot) return;

  if (op === "del") {
    state.memories = state.memories.filter((m) => m.id !== slotId);
    renderMemories();
    schedulePersist();
    return;
  }
  if (op === "mc") {
    slot.value = "0";
    renderMemories();
    schedulePersist();
    return;
  }
  if (op === "mr") {
    insertAtCursor($("#sci-input"), slot.value);
    return;
  }

  const currentResult = $("#sci-result").classList.contains("error")
    ? "0"
    : $("#sci-result").textContent.trim() || "0";

  if (op === "ms") {
    slot.value = currentResult;
  } else if (op === "m+" || op === "m-") {
    const sign = op === "m+" ? "+" : "-";
    try {
      const resp = await api.evalPreview(`(${slot.value}) ${sign} (${currentResult})`, state.angleMode);
      slot.value = resp.formatted;
    } catch (_) {}
  }
  renderMemories();
  schedulePersist();
}

function escapeHtml(s) {
  return String(s)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

/* =========================================================================
   9. INITIALIZATION & EVENT WIRING
   ========================================================================= */
async function init() {
  // Default dates
  const today = new Date().toISOString().slice(0, 10);
  const nextMonth = new Date(Date.now() + 30 * 86400 * 1000).toISOString().slice(0, 10);
  $("#date-diff-start").value = today;
  $("#date-diff-end").value = nextMonth;
  $("#date-off-start").value = today;

  // Setup 2D Plotter
  state.plotter = new GraphPlotter($("#graph-canvas"), $("#graph-coords"), () => {
    runGraphPlot();
  });
  window.addEventListener("resize", () => {
    if (state.mode === "graph") state.plotter.resize();
  });

  // Load persisted data and unit categories from Rust
  try {
    const [persisted, categories] = await Promise.all([
      api.loadPersistedData(),
      api.getUnitCategories(),
    ]);
    state.unitCategories = categories;
    state.history = persisted.history || [];
    state.memories = persisted.memories?.length
      ? persisted.memories
      : [{ id: "m1", label: "M1", value: "0" }];
    state.scratchpadText = persisted.scratchpad_text || SAMPLE_SCRATCHPAD;
    $("#sp-editor").value = state.scratchpadText;

    applyTheme(persisted.theme || "dark");
    setAngleMode(persisted.angle_mode || "deg");
    applyLanguage(persisted.lang || "pt");
  } catch (_) {
    $("#sp-editor").value = state.scratchpadText;
    applyTheme("dark");
  }

  renderUnitCategories();
  populateUnitSelects(true);
  renderGraphInputs();
  renderHistory();
  renderMemories();
  refreshProgrammerView();

  // Header events
  $("#btn-toggle-nav").addEventListener("click", () => {
    $("#nav-rail").classList.toggle("collapsed");
    if (state.mode === "graph") setTimeout(() => state.plotter.resize(), 50);
  });

  $("#btn-drawer").addEventListener("click", () => {
    const collapsed = $("#right-drawer").classList.toggle("collapsed");
    $("#btn-drawer").classList.toggle("active", !collapsed);
    if (state.mode === "graph") setTimeout(() => state.plotter.resize(), 50);
  });

  $("#btn-theme").addEventListener("click", () => {
    const next = THEMES[(THEMES.indexOf(state.theme) + 1) % THEMES.length];
    applyTheme(next);
    schedulePersist();
  });

  $("#btn-lang").addEventListener("click", () => {
    applyLanguage(state.lang === "pt" ? "en" : "pt");
    schedulePersist();
  });

  $("#btn-pin").addEventListener("click", async () => {
    state.alwaysOnTop = !state.alwaysOnTop;
    try {
      await api.toggleAlwaysOnTop(state.alwaysOnTop);
      $("#btn-pin").classList.toggle("active", state.alwaysOnTop);
    } catch (_) {}
  });

  $$("#angle-group .seg-btn").forEach((btn) => {
    btn.addEventListener("click", () => setAngleMode(btn.dataset.angle));
  });

  // Left Nav Rail
  $$(".nav-item").forEach((btn) => {
    btn.addEventListener("click", () => switchMode(btn.dataset.mode));
  });

  // Scientific Keypad & Input
  const sciInput = $("#sci-input");
  sciInput.addEventListener("input", updateScientificPreview);
  sciInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      evaluateScientificCommit();
    } else if (e.key === "Escape") {
      sciInput.value = "";
      updateScientificPreview();
    }
  });

  $("#btn-toggle-scipad").addEventListener("click", () => {
    $("#sci-keypad-layout").classList.toggle("sci-hidden");
  });

  $("#panel-scientific").addEventListener("click", (e) => {
    const insertBtn = e.target.closest("[data-insert]");
    if (insertBtn) {
      insertAtCursor(sciInput, insertBtn.dataset.insert);
      return;
    }
    const actBtn = e.target.closest("[data-action]");
    if (actBtn) {
      const action = actBtn.dataset.action;
      if (action === "clear") {
        sciInput.value = "";
        updateScientificPreview();
        sciInput.focus();
      } else if (action === "backspace") {
        const start = sciInput.selectionStart ?? sciInput.value.length;
        const end = sciInput.selectionEnd ?? sciInput.value.length;
        if (start !== end) {
          sciInput.value = sciInput.value.slice(0, start) + sciInput.value.slice(end);
          sciInput.setSelectionRange(start, start);
        } else if (start > 0) {
          sciInput.value = sciInput.value.slice(0, start - 1) + sciInput.value.slice(start);
          sciInput.setSelectionRange(start - 1, start - 1);
        }
        updateScientificPreview();
        sciInput.focus();
      } else if (action === "negate") {
        const v = sciInput.value.trim();
        sciInput.value = v.startsWith("-(") && v.endsWith(")") ? v.slice(2, -1) : v ? `-(${v})` : "-";
        updateScientificPreview();
        sciInput.focus();
      } else if (action === "evaluate") {
        evaluateScientificCommit();
      }
      return;
    }
    const memBtn = e.target.closest("[data-mem-op]");
    if (memBtn) {
      handleMemoryOperation(memBtn.dataset.memOp);
    }
  });

  $("#sci-result").addEventListener("click", () => {
    if (!$("#sci-result").classList.contains("error")) {
      copyText($("#sci-result").textContent);
    }
  });

  ["#sci-fraction-badge", "#sci-hex-badge", "#sci-scientific-badge"].forEach((sel) => {
    $(sel).addEventListener("click", (e) => copyText(e.currentTarget.dataset.copy));
  });

  // Scratchpad events
  const spEditor = $("#sp-editor");
  spEditor.addEventListener("input", runScratchpad);
  spEditor.addEventListener("scroll", () => {
    $("#sp-gutter").scrollTop = spEditor.scrollTop;
    $("#sp-results").scrollTop = spEditor.scrollTop;
  });
  $("#btn-sp-sample").addEventListener("click", () => {
    spEditor.value = SAMPLE_SCRATCHPAD;
    runScratchpad();
  });
  $("#btn-sp-clear").addEventListener("click", () => {
    spEditor.value = "";
    runScratchpad();
  });
  $("#sp-results").addEventListener("click", (e) => {
    const target = e.target.closest("[data-copy]");
    if (target) copyText(target.dataset.copy);
  });

  // RPN events
  $("#btn-rpn-enter").addEventListener("click", rpnEnterOrDup);
  $("#rpn-input").addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      rpnEnterOrDup();
    }
  });
  $("#panel-rpn").addEventListener("click", (e) => {
    const dBtn = e.target.closest("[data-rpn-digit]");
    if (dBtn) {
      $("#rpn-input").value += dBtn.dataset.rpnDigit;
      $("#rpn-input").focus();
      return;
    }
    const opBtn = e.target.closest("[data-rpn-op]");
    if (opBtn) {
      handleRpnOp(opBtn.dataset.rpnOp);
      return;
    }
    const copyEl = e.target.closest("[data-copy]");
    if (copyEl) copyText(copyEl.dataset.copy);
  });

  // Graphing events
  $("#graph-func-list").addEventListener("input", (e) => {
    const inp = e.target.closest("[data-fn-idx]");
    if (inp) {
      state.graphFunctions[Number(inp.dataset.fnIdx)] = inp.value;
    }
  });
  $("#graph-func-list").addEventListener("keydown", (e) => {
    if (e.key === "Enter") runGraphPlot();
  });
  $("#graph-func-list").addEventListener("click", (e) => {
    const del = e.target.closest("[data-del-idx]");
    if (del) {
      state.graphFunctions.splice(Number(del.dataset.delIdx), 1);
      renderGraphInputs();
      runGraphPlot();
    }
  });
  $("#btn-graph-add").addEventListener("click", () => {
    if (state.graphFunctions.length < 5) {
      state.graphFunctions.push("x^2 / 4");
      renderGraphInputs();
      runGraphPlot();
    }
  });
  $("#chk-graph-deriv").addEventListener("change", runGraphPlot);
  $("#chk-graph-integral").addEventListener("change", (e) => {
    $("#graph-integral-inputs").classList.toggle("hidden", !e.target.checked);
    runGraphPlot();
  });
  $("#graph-int-a").addEventListener("change", runGraphPlot);
  $("#graph-int-b").addEventListener("change", runGraphPlot);
  $("#btn-graph-plot").addEventListener("click", () => {
    state.plotter.autoY = true;
    runGraphPlot();
  });
  $("#btn-graph-reset").addEventListener("click", () => state.plotter.resetViewport());
  $$(".preset-chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      state.graphFunctions = chip.dataset.preset.split(";");
      state.plotter.autoY = true;
      renderGraphInputs();
      runGraphPlot();
    });
  });

  // Programmer events
  $$("#prog-word-group .seg-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.progWordSize = btn.dataset.word;
      $$("#prog-word-group .seg-btn").forEach((b) => b.classList.toggle("active", b === btn));
      state.progInputBuffer = "";
      refreshProgrammerView();
    });
  });

  $("#btn-prog-signed").addEventListener("click", () => {
    state.progSigned = !state.progSigned;
    $("#btn-prog-signed").classList.toggle("active", state.progSigned);
    $("#btn-prog-signed").textContent = state.progSigned ? t("prog.signed") : t("prog.unsigned");
    refreshProgrammerView();
  });

  $$(".radix-row").forEach((row) => {
    row.addEventListener("click", (e) => {
      if (e.target.closest(".copy-mini")) return;
      state.progRadix = Number(row.dataset.radix);
      state.progInputBuffer = "";
      $$(".radix-row").forEach((r) => r.classList.toggle("active", r === row));
      updateProgrammerHexKeys();
    });
  });

  $$(".copy-mini").forEach((btn) => {
    btn.addEventListener("click", () => {
      const targetEl = document.getElementById(btn.dataset.copyTarget);
      if (targetEl) copyText(targetEl.textContent.replace(/\s+/g, ""));
    });
  });

  $("#prog-bit-grid").addEventListener("click", async (e) => {
    const bitBtn = e.target.closest("[data-bit]");
    if (!bitBtn || bitBtn.disabled) return;
    state.progInputBuffer = "";
    const view = await api.progToggleBit(
      state.progRawU64,
      Number(bitBtn.dataset.bit),
      state.progWordSize,
      state.progSigned
    );
    renderProgrammerView(view);
  });

  $("#panel-programmer").addEventListener("click", async (e) => {
    const digitBtn = e.target.closest("[data-prog-digit]");
    if (digitBtn && !digitBtn.disabled) {
      appendProgrammerDigit(digitBtn.dataset.progDigit);
      return;
    }

    const unaryBtn = e.target.closest("[data-prog-unary]");
    if (unaryBtn) {
      state.progInputBuffer = "";
      try {
        const view = await api.progOp(
          unaryBtn.dataset.progUnary,
          state.progRawU64,
          null,
          state.progWordSize,
          state.progSigned
        );
        renderProgrammerView(view);
      } catch (err) {
        showToast(String(err));
      }
      return;
    }

    const binBtn = e.target.closest("[data-prog-bin]");
    if (binBtn) {
      if (state.progPendingOp && state.progPendingLhs !== null && state.progInputBuffer !== "") {
        try {
          const inter = await api.progOp(
            state.progPendingOp,
            state.progPendingLhs,
            state.progRawU64,
            state.progWordSize,
            state.progSigned
          );
          renderProgrammerView(inter);
        } catch (err) {
          showToast(String(err));
        }
      }
      state.progPendingOp = binBtn.dataset.progBin;
      state.progPendingLhs = state.progRawU64;
      state.progInputBuffer = "";
      const badge = $("#prog-pending-badge");
      badge.textContent = `${state.progPendingOp.toUpperCase()} (${state.progPendingLhs})`;
      badge.classList.remove("hidden");
      return;
    }

    const actBtn = e.target.closest("[data-prog-action]");
    if (actBtn) {
      const act = actBtn.dataset.progAction;
      if (act === "clear") {
        state.progRawU64 = "0";
        state.progInputBuffer = "";
        state.progPendingOp = null;
        state.progPendingLhs = null;
        $("#prog-pending-badge").classList.add("hidden");
        refreshProgrammerView();
      } else if (act === "backspace") {
        state.progInputBuffer = state.progInputBuffer.slice(0, -1);
        const view = await api.progParse(
          state.progInputBuffer || "0",
          state.progRadix,
          state.progWordSize,
          state.progSigned
        );
        renderProgrammerView(view);
      } else if (act === "equals" && state.progPendingOp && state.progPendingLhs !== null) {
        try {
          const view = await api.progOp(
            state.progPendingOp,
            state.progPendingLhs,
            state.progRawU64,
            state.progWordSize,
            state.progSigned
          );
          renderProgrammerView(view);
          addHistoryEntry(
            "programmer",
            `${state.progPendingLhs} ${state.progPendingOp.toUpperCase()}`,
            `0x${view.hex_raw} (${view.active_dec})`,
            null
          );
        } catch (err) {
          showToast(String(err));
        }
        state.progPendingOp = null;
        state.progPendingLhs = null;
        state.progInputBuffer = "";
        $("#prog-pending-badge").classList.add("hidden");
      }
    }
  });

  // Converter events
  $("#conv-categories").addEventListener("click", (e) => {
    const pill = e.target.closest("[data-cat]");
    if (!pill) return;
    state.activeCategory = pill.dataset.cat;
    renderUnitCategories();
    populateUnitSelects(true);
    runUnitConversion();
  });
  $("#conv-input").addEventListener("input", runUnitConversion);
  $("#conv-from").addEventListener("change", runUnitConversion);
  $("#conv-to").addEventListener("change", runUnitConversion);
  $("#btn-conv-swap").addEventListener("click", () => {
    const f = $("#conv-from").value;
    $("#conv-from").value = $("#conv-to").value;
    $("#conv-to").value = f;
    runUnitConversion();
  });
  $("#conv-output").addEventListener("click", () => copyText($("#conv-output").textContent));
  $("#conv-all-grid").addEventListener("click", (e) => {
    const card = e.target.closest("[data-copy]");
    if (card) copyText(card.dataset.copy);
  });

  // Finance & Date events
  $$(".subtab-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const target = btn.dataset.fintab;
      $$(".subtab-btn").forEach((b) => b.classList.toggle("active", b === btn));
      $$(".fin-subpanel").forEach((p) => p.classList.toggle("active", p.id === `fintab-${target}`));
    });
  });
  $("#btn-ci-calc").addEventListener("click", runCompoundInterest);
  $("#btn-loan-calc").addEventListener("click", runLoanCalculation);
  [
    "#date-diff-start",
    "#date-diff-end",
    "#date-off-start",
    "#date-off-years",
    "#date-off-months",
    "#date-off-days",
  ].forEach((sel) => $(sel).addEventListener("change", runDateCalculations));

  // Right Drawer events
  $$(".drawer-tab").forEach((tab) => {
    tab.addEventListener("click", () => {
      const target = tab.dataset.drawertab;
      $$(".drawer-tab").forEach((tEl) => tEl.classList.toggle("active", tEl === tab));
      $$(".drawer-body").forEach((b) => b.classList.toggle("active", b.id === `drawer-${target}`));
    });
  });

  $("#history-search").addEventListener("input", renderHistory);
  $("#btn-clear-history").addEventListener("click", () => {
    state.history = state.history.filter((h) => h.pinned);
    renderHistory();
    schedulePersist();
  });

  $("#history-list").addEventListener("click", (e) => {
    const pinBtn = e.target.closest("[data-hist-pin]");
    if (pinBtn) {
      const item = state.history.find((h) => h.id === pinBtn.dataset.histPin);
      if (item) item.pinned = !item.pinned;
      renderHistory();
      schedulePersist();
      return;
    }
    const delBtn = e.target.closest("[data-hist-del]");
    if (delBtn) {
      state.history = state.history.filter((h) => h.id !== delBtn.dataset.histDel);
      renderHistory();
      schedulePersist();
      return;
    }
    const exprEl = e.target.closest("[data-load-expr]");
    if (exprEl) {
      switchMode("scientific");
      $("#sci-input").value = exprEl.dataset.loadExpr;
      updateScientificPreview();
      return;
    }
    const copyEl = e.target.closest("[data-copy]");
    if (copyEl) copyText(copyEl.dataset.copy);
  });

  $("#btn-add-memory").addEventListener("click", () => {
    const idx = state.memories.length + 1;
    state.memories.push({
      id: `m-${Date.now()}`,
      label: `M${idx}`,
      value: $("#sci-result").classList.contains("error") ? "0" : $("#sci-result").textContent || "0",
    });
    renderMemories();
    schedulePersist();
  });

  $("#memory-list").addEventListener("change", (e) => {
    const ren = e.target.closest("[data-mem-rename]");
    if (ren) {
      const slot = state.memories.find((m) => m.id === ren.dataset.memRename);
      if (slot) slot.label = ren.value.trim() || "M";
      schedulePersist();
    }
  });

  $("#memory-list").addEventListener("click", (e) => {
    const opBtn = e.target.closest("[data-mem-slot-op]");
    if (opBtn) {
      handleMemoryOperation(opBtn.dataset.memSlotOp, opBtn.dataset.memId);
      return;
    }
    const rec = e.target.closest("[data-mem-recall]");
    if (rec) {
      if (state.mode === "scientific") {
        insertAtCursor($("#sci-input"), rec.dataset.memRecall);
      } else {
        copyText(rec.dataset.memRecall);
      }
    }
  });

  // Global Keyboard Shortcuts (Ctrl+1..7 modes, Ctrl+H drawer, Ctrl+T pin, programmer keys)
  window.addEventListener("keydown", (e) => {
    if (e.ctrlKey || e.metaKey) {
      const modeMap = {
        "1": "scientific",
        "2": "scratchpad",
        "3": "rpn",
        "4": "graph",
        "5": "programmer",
        "6": "converter",
        "7": "finance",
      };
      if (modeMap[e.key]) {
        e.preventDefault();
        switchMode(modeMap[e.key]);
        return;
      }
      if (e.key.toLowerCase() === "h") {
        e.preventDefault();
        $("#btn-drawer").click();
        return;
      }
      if (e.key.toLowerCase() === "t") {
        e.preventDefault();
        $("#btn-pin").click();
        return;
      }
    }

    // Direct keyboard typing in Programmer mode
    if (
      state.mode === "programmer" &&
      !e.ctrlKey &&
      !e.metaKey &&
      document.activeElement?.tagName !== "INPUT"
    ) {
      const upper = e.key.toUpperCase();
      if (/^[0-9A-F]$/.test(upper)) {
        const val = parseInt(upper, 16);
        if (val < state.progRadix) {
          e.preventDefault();
          appendProgrammerDigit(upper);
        }
      } else if (e.key === "Backspace") {
        e.preventDefault();
        $("#panel-programmer [data-prog-action='backspace']").click();
      } else if (e.key === "Escape") {
        e.preventDefault();
        $("#panel-programmer [data-prog-action='clear']").click();
      } else if (e.key === "Enter" || e.key === "=") {
        e.preventDefault();
        $("#panel-programmer [data-prog-action='equals']").click();
      }
    }
  });

  sciInput.focus();
}

window.addEventListener("DOMContentLoaded", init);
