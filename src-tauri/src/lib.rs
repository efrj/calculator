use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use calc_core::evaluator::{
    evaluate_statement, AngleMode, EvalContext, EvalResponse,
};
use calc_core::finance_date::{
    calculate_compound_interest, calculate_date_diff, calculate_date_offset, calculate_loan,
    AmortizationSystem, CompoundInterestResult, DateDiffResult, DateOffsetResult, LoanResult,
};
use calc_core::graph::{evaluate_graph, GraphRequest, GraphResponse};
use calc_core::programmer::{
    apply_programmer_op, format_programmer_value, parse_programmer_int, toggle_programmer_bit,
    ProgrammerView, WordSize,
};
use calc_core::rpn::{RpnEngine, RpnStateView};
use calc_core::scratchpad::{evaluate_scratchpad, ScratchpadResult};
use calc_core::units::{convert_unit, list_unit_categories, ConversionResult, UnitCategoryDef};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State, WebviewWindow};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub mode: String,
    pub expression: String,
    pub result: String,
    pub fraction: Option<String>,
    pub timestamp: String,
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySlot {
    pub id: String,
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedData {
    pub theme: String,
    pub lang: String,
    pub angle_mode: AngleMode,
    pub scratchpad_text: String,
    pub history: Vec<HistoryEntry>,
    pub memories: Vec<MemorySlot>,
}

impl Default for PersistedData {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            lang: "pt".to_string(),
            angle_mode: AngleMode::Deg,
            scratchpad_text: String::from(
                "# Smart Scratchpad (Bloco de Cálculos ao Vivo)\nsalario = 8500\naluguel = 2200\ninvestimento = salario * 20%\nrestante = salario - aluguel - investimento\nsum",
            ),
            history: Vec::new(),
            memories: vec![MemorySlot {
                id: "m1".to_string(),
                label: "M1".to_string(),
                value: "0".to_string(),
            }],
        }
    }
}

pub struct AppState {
    pub eval_ctx: Mutex<EvalContext>,
    pub rpn: Mutex<RpnEngine>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            eval_ctx: Mutex::new(EvalContext::new(AngleMode::Deg)),
            rpn: Mutex::new(RpnEngine::new()),
        }
    }
}

fn state_file_path(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_data_dir().ok()?;
    let _ = fs::create_dir_all(&dir);
    Some(dir.join("omnicalc_state.json"))
}

#[tauri::command]
fn eval_expr(
    expression: String,
    angle_mode: AngleMode,
    state: State<'_, AppState>,
) -> Result<EvalResponse, String> {
    let mut ctx = state
        .eval_ctx
        .lock()
        .map_err(|_| "Falha ao acessar estado interno".to_string())?;
    ctx.angle_mode = angle_mode;
    evaluate_statement(&expression, &mut ctx).map_err(|e| e.to_string())
}

#[tauri::command]
fn eval_preview(
    expression: String,
    angle_mode: AngleMode,
    state: State<'_, AppState>,
) -> Result<EvalResponse, String> {
    let mut cloned_ctx = state
        .eval_ctx
        .lock()
        .map_err(|_| "Falha ao acessar estado interno".to_string())?
        .clone();
    cloned_ctx.angle_mode = angle_mode;
    evaluate_statement(&expression, &mut cloned_ctx).map_err(|e| e.to_string())
}

#[tauri::command]
fn eval_scratchpad(text: String, angle_mode: AngleMode) -> ScratchpadResult {
    evaluate_scratchpad(&text, angle_mode)
}

#[tauri::command]
fn rpn_push(
    input: String,
    angle_mode: AngleMode,
    state: State<'_, AppState>,
) -> Result<RpnStateView, String> {
    let mut rpn = state
        .rpn
        .lock()
        .map_err(|_| "Falha ao acessar pilha RPN".to_string())?;
    rpn.push_input(&input, angle_mode).map_err(|e| e.to_string())
}

#[tauri::command]
fn rpn_op(
    op: String,
    angle_mode: AngleMode,
    state: State<'_, AppState>,
) -> Result<RpnStateView, String> {
    let mut rpn = state
        .rpn
        .lock()
        .map_err(|_| "Falha ao acessar pilha RPN".to_string())?;
    rpn.apply_op(&op, angle_mode).map_err(|e| e.to_string())
}

#[tauri::command]
fn rpn_get_state(state: State<'_, AppState>) -> Result<RpnStateView, String> {
    let rpn = state
        .rpn
        .lock()
        .map_err(|_| "Falha ao acessar pilha RPN".to_string())?;
    Ok(rpn.view())
}

#[tauri::command]
fn prog_parse(
    input: String,
    radix: u32,
    word_size: WordSize,
    signed: bool,
) -> Result<ProgrammerView, String> {
    let val = parse_programmer_int(&input, radix, word_size).map_err(|e| e.to_string())?;
    Ok(format_programmer_value(val, word_size, signed))
}

#[tauri::command]
fn prog_toggle_bit(
    raw_value: String,
    bit_index: u32,
    word_size: WordSize,
    signed: bool,
) -> Result<ProgrammerView, String> {
    toggle_programmer_bit(&raw_value, bit_index, word_size, signed).map_err(|e| e.to_string())
}

#[tauri::command]
fn prog_op(
    op: String,
    lhs_raw: String,
    rhs_raw: Option<String>,
    word_size: WordSize,
    signed: bool,
) -> Result<ProgrammerView, String> {
    apply_programmer_op(&op, &lhs_raw, rhs_raw.as_deref(), word_size, signed)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn prog_reformat(
    raw_value: String,
    word_size: WordSize,
    signed: bool,
) -> Result<ProgrammerView, String> {
    let val = raw_value
        .trim()
        .parse::<u64>()
        .map_err(|_| "Inteiro u64 inválido".to_string())?;
    Ok(format_programmer_value(val, word_size, signed))
}

#[tauri::command]
fn get_unit_categories() -> Vec<UnitCategoryDef> {
    list_unit_categories()
}

#[tauri::command]
fn convert_units(
    category: String,
    from_unit: String,
    to_unit: String,
    value: f64,
) -> Result<ConversionResult, String> {
    convert_unit(&category, &from_unit, &to_unit, value).map_err(|e| e.to_string())
}

#[tauri::command]
fn calc_compound_interest(
    principal: f64,
    monthly_contribution: f64,
    annual_rate_pct: f64,
    years: u32,
    contribute_at_beginning: bool,
) -> Result<CompoundInterestResult, String> {
    calculate_compound_interest(
        principal,
        monthly_contribution,
        annual_rate_pct,
        years,
        contribute_at_beginning,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn calc_loan(
    loan_amount: f64,
    monthly_rate_pct: f64,
    months: u32,
    system: AmortizationSystem,
) -> Result<LoanResult, String> {
    calculate_loan(loan_amount, monthly_rate_pct, months, system).map_err(|e| e.to_string())
}

#[tauri::command]
fn calc_date_diff(start_iso: String, end_iso: String) -> Result<DateDiffResult, String> {
    calculate_date_diff(&start_iso, &end_iso).map_err(|e| e.to_string())
}

#[tauri::command]
fn calc_date_offset(
    start_iso: String,
    add_years: i32,
    add_months: i32,
    add_days: i64,
) -> Result<DateOffsetResult, String> {
    calculate_date_offset(&start_iso, add_years, add_months, add_days).map_err(|e| e.to_string())
}

#[tauri::command]
fn plot_graph(request: GraphRequest) -> Result<GraphResponse, String> {
    evaluate_graph(&request).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_persisted_data(app: AppHandle) -> PersistedData {
    if let Some(path) = state_file_path(&app) {
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(parsed) = serde_json::from_str::<PersistedData>(&raw) {
                return parsed;
            }
        }
    }
    PersistedData::default()
}

#[tauri::command]
fn save_persisted_data(data: PersistedData, app: AppHandle) -> Result<(), String> {
    if let Some(path) = state_file_path(&app) {
        let json = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn toggle_always_on_top(window: WebviewWindow, enabled: bool) -> Result<bool, String> {
    window
        .set_always_on_top(enabled)
        .map_err(|e| e.to_string())?;
    Ok(enabled)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            eval_expr,
            eval_preview,
            eval_scratchpad,
            rpn_push,
            rpn_op,
            rpn_get_state,
            prog_parse,
            prog_toggle_bit,
            prog_op,
            prog_reformat,
            get_unit_categories,
            convert_units,
            calc_compound_interest,
            calc_loan,
            calc_date_diff,
            calc_date_offset,
            plot_graph,
            load_persisted_data,
            save_persisted_data,
            toggle_always_on_top,
        ])
        .run(tauri::generate_context!())
        .expect("error while running OmniCalc application");
}
