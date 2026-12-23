// Tauri v2 IPC Wrapper for OmniCalc
const getInvoke = () => {
  if (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) {
    return window.__TAURI__.core.invoke;
  }
  throw new Error("Tauri IPC bridge unavailable");
};

export const api = {
  evalExpr(expression, angleMode) {
    return getInvoke()("eval_expr", { expression, angleMode });
  },
  evalPreview(expression, angleMode) {
    return getInvoke()("eval_preview", { expression, angleMode });
  },
  evalScratchpad(text, angleMode) {
    return getInvoke()("eval_scratchpad", { text, angleMode });
  },
  rpnPush(input, angleMode) {
    return getInvoke()("rpn_push", { input, angleMode });
  },
  rpnOp(op, angleMode) {
    return getInvoke()("rpn_op", { op, angleMode });
  },
  rpnGetState() {
    return getInvoke()("rpn_get_state", {});
  },
  progParse(input, radix, wordSize, signed) {
    return getInvoke()("prog_parse", { input, radix, wordSize, signed });
  },
  progToggleBit(rawValue, bitIndex, wordSize, signed) {
    return getInvoke()("prog_toggle_bit", { rawValue, bitIndex, wordSize, signed });
  },
  progOp(op, lhsRaw, rhsRaw, wordSize, signed) {
    return getInvoke()("prog_op", { op, lhsRaw, rhsRaw, wordSize, signed });
  },
  progReformat(rawValue, wordSize, signed) {
    return getInvoke()("prog_reformat", { rawValue, wordSize, signed });
  },
  getUnitCategories() {
    return getInvoke()("get_unit_categories", {});
  },
  convertUnits(category, fromUnit, toUnit, value) {
    return getInvoke()("convert_units", { category, fromUnit, toUnit, value });
  },
  calcCompoundInterest(principal, monthlyContribution, annualRatePct, years, contributeAtBeginning) {
    return getInvoke()("calc_compound_interest", {
      principal,
      monthlyContribution,
      annualRatePct,
      years,
      contributeAtBeginning,
    });
  },
  calcLoan(loanAmount, monthlyRatePct, months, system) {
    return getInvoke()("calc_loan", {
      loanAmount,
      monthlyRatePct,
      months,
      system,
    });
  },
  calcDateDiff(startIso, endIso) {
    return getInvoke()("calc_date_diff", { startIso, endIso });
  },
  calcDateOffset(startIso, addYears, addMonths, addDays) {
    return getInvoke()("calc_date_offset", { startIso, addYears, addMonths, addDays });
  },
  plotGraph(request) {
    return getInvoke()("plot_graph", { request });
  },
  loadPersistedData() {
    return getInvoke()("load_persisted_data", {});
  },
  savePersistedData(data) {
    return getInvoke()("save_persisted_data", { data });
  },
  toggleAlwaysOnTop(enabled) {
    return getInvoke()("toggle_always_on_top", { enabled });
  },
};
