//! Plugin nativo de projeto elétrico para o OpenCAD Studio.
//!
//! O plugin é um `cdylib` carregado fora do processo do host. Toda a interação
//! com o desenho passa pela API pública `ocs_plugin_api`:
//!
//! - painel dockável único (`ELEC_PANEL`) como superfície principal de trabalho;
//! - XRecord `FEITOSA_ELEC/PROJECT` para o projeto (persistido no DWG);
//! - XDATA `FEITOSA_ELEC` em cada entidade vinculada a um ponto;
//! - comandos `ELEC_*` no ribbon e na linha de comando.
//!
//! O cálculo usa o núcleo puro `electric-calculation` e é explicitamente
//! experimental: a saída não substitui revisão por profissional habilitado.

// O macro `export_plugin!` gera os símbolos C do cdylib a partir de um
// ponteiro cru cru; a checagem é do macro upstream, não do código do plugin.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use document::EntityType;
use ocs_plugin_api::dialog::{
    ButtonStyle, DialogControl, DialogValue, PanelDef, PanelStyle, TextStyle,
};
use ocs_plugin_api::export_plugin;
use ocs_plugin_api::host::{
    BuiltinPlugin, CommandStep, ExtendedDataRecord, Handle, HostApi, HostNotification,
    InteractiveCommand, LayerConfig, XDataValue, XRecordEntry, XRecordValue,
};
use ocs_plugin_api::manifest::{ApiVersion, PluginManifest};
use ocs_plugin_api::ribbon::{CadModule, IconKind, ModuleEvent, RibbonGroup, RibbonItem, ToolDef};
use uuid::Uuid;

pub mod checks;
pub mod drafting;
pub mod electrical_model;
pub mod quantities;
pub mod report;
pub mod tools;

use checks::{Finding, Severity};
use electric_calculation::{InstallationMethod, Insulation, SystemType};
use electrical_model::{
    decode_project_record, encode_project_record, short_uuid, validate_board_inputs,
    validate_circuit_inputs, validate_point_inputs, validate_project_inputs, validate_wiring,
    Board, Circuit, CircuitKind, CircuitVoltage, DpsSpec, ElectricalPoint, ElectricalProject,
    Phase, PointKind, SwitchSpec, Wiring, APP_ID,
};

const PANEL_ID: &str = "projeto_eletrico";
const CMD_PANEL: &str = "ELEC_PANEL";
const CMD_REFRESH: &str = "ELEC_REFRESH";
const CMD_SAVE_CONFIG: &str = "ELEC_SAVE_CONFIG";
const CMD_ADD_CIRCUIT: &str = "ELEC_ADD_CIRCUIT";
const CMD_SAVE_CIRCUIT: &str = "ELEC_SAVE_CIRCUIT";
const CMD_LOAD_CIRCUIT: &str = "ELEC_LOAD_CIRCUIT";
const CMD_DELETE_CIRCUIT: &str = "ELEC_DELETE_CIRCUIT";
const CMD_ASSIGN_POINT: &str = "ELEC_ASSIGN_POINT";
const CMD_LOAD_POINT: &str = "ELEC_LOAD_POINT";
const CMD_CLEAR_POINT: &str = "ELEC_CLEAR_POINT";
const CMD_CALC: &str = "ELEC_CALC";
const CMD_VERIFY: &str = "ELEC_VERIFY";
const CMD_HIGHLIGHT: &str = "ELEC_HIGHLIGHT";
const CMD_EXPORT: &str = "ELEC_EXPORT";
const CMD_ADD_BOARD: &str = "ELEC_ADD_BOARD";
const CMD_SAVE_BOARD: &str = "ELEC_SAVE_BOARD";
const CMD_LOAD_BOARD: &str = "ELEC_LOAD_BOARD";
const CMD_DELETE_BOARD: &str = "ELEC_DELETE_BOARD";
const CMD_TAG_POINTS: &str = "ELEC_TAG_POINTS";
const CMD_UNIFILAR: &str = "ELEC_UNIFILAR";
const CMD_MULTIFILAR: &str = "ELEC_MULTIFILAR";
const CMD_GO_FINDING: &str = "ELEC_GO_FINDING";
const CMD_ADD_CONDUIT: &str = "ELEC_ADD_CONDUIT";
const CMD_TAG_CONDUITS: &str = "ELEC_TAG_CONDUITS";
const CMD_SAVE_CONDUIT: &str = "ELEC_SAVE_CONDUIT";
const CMD_DELETE_CONDUIT: &str = "ELEC_DELETE_CONDUIT";
const CMD_SET_SYMBOL: &str = "ELEC_SET_SYMBOL";

const STATUS_ID: &str = "status";
const SELECTION_ID: &str = "selection_status";
const PROJECT_SECTION: &str = "project_section";
const CIRCUITS_SECTION: &str = "circuits_section";
const CIRCUIT_FORM_SECTION: &str = "circuit_form_section";
const POINTS_SECTION: &str = "points_section";
const CALC_SECTION: &str = "calc_section";
const BOARDS_SECTION: &str = "boards_section";
const FINDINGS_SECTION: &str = "findings_section";
const CONDUITS_SECTION: &str = "conduits_section";
const SYMBOLS_SECTION: &str = "symbols_section";

/// Último estado conhecido dos campos do painel.
///
/// O host out-of-process desta versão NÃO oferece leitura autenticada dos
/// rascunhos do painel (`panel_snapshot_for_plugin`), mas publica cada
/// `PanelAction` em `on_notification`. O plugin espelha os valores aqui e os
/// comandos trabalham sobre este estado — o mesmo que o usuário vê.
#[derive(Debug, Clone)]
struct PanelDraft {
    project_name: String,
    project_voltage: f64,
    project_system: usize,
    project_frequency: usize,
    project_temp: f64,
    project_utility: String,
    project_standard: String,
    board_select: String,
    b_name: String,
    b_parent: String,
    b_phases: usize,
    b_voltage: f64,
    b_breaker: f64,
    b_bound_id: String,
    circuit_select: String,
    c_name: String,
    c_kind: usize,
    c_length: f64,
    c_method: usize,
    c_insulation: usize,
    c_group: f64,
    c_breaker: f64,
    c_notes: String,
    c_board: String,
    c_phase: usize,
    c_voltage: f64,
    c_has_dr: bool,
    c_phases: f64,
    c_neutral: bool,
    c_pe: bool,
    c_returns: f64,
    c_travellers: f64,
    c_reserve: f64,
    c_bound_id: String,
    point_kind: usize,
    point_power: f64,
    point_fp: f64,
    point_desc: String,
    point_circuit: String,
    point_wet: bool,
    finding_select: String,
    export_file: String,
    cond_select: String,
    cond_from: String,
    cond_to: String,
    cond_level: String,
    cond_length: f64,
    cond_material: String,
    cond_circuits: String,
    symbol_role: usize,
}

impl Default for PanelDraft {
    fn default() -> Self {
        Self {
            project_name: String::new(),
            project_voltage: 0.0,
            project_system: 0,
            project_frequency: 0,
            project_temp: 30.0,
            project_utility: "Enel Ceará".to_string(),
            project_standard: "NBR 5410".to_string(),
            board_select: String::new(),
            b_name: String::new(),
            b_parent: String::new(),
            b_phases: 0,
            b_voltage: 0.0,
            b_breaker: 0.0,
            b_bound_id: String::new(),
            circuit_select: String::new(),
            c_name: String::new(),
            c_kind: 0,
            c_length: 15.0,
            c_method: 2,
            c_insulation: 0,
            c_group: 1.0,
            c_breaker: 0.0,
            c_notes: String::new(),
            c_board: String::new(),
            c_phase: 0,
            c_voltage: 0.0,
            c_has_dr: false,
            c_phases: 1.0,
            c_neutral: true,
            c_pe: true,
            c_returns: 0.0,
            c_travellers: 0.0,
            c_reserve: 10.0,
            c_bound_id: String::new(),
            point_kind: 0,
            point_power: 100.0,
            point_fp: 1.0,
            point_desc: String::new(),
            point_circuit: String::new(),
            point_wet: false,
            finding_select: String::new(),
            export_file: String::new(),
            cond_select: String::new(),
            cond_from: String::new(),
            cond_to: String::new(),
            cond_level: String::new(),
            cond_length: 0.0,
            cond_material: "PVC".to_string(),
            cond_circuits: String::new(),
            symbol_role: 0,
        }
    }
}

static DRAFT: LazyLock<Mutex<PanelDraft>> = LazyLock::new(|| Mutex::new(PanelDraft::default()));

fn draft() -> std::sync::MutexGuard<'static, PanelDraft> {
    DRAFT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn value_text(value: &DialogValue) -> Option<String> {
    match value {
        DialogValue::Text(text) | DialogValue::FilePath(text) => Some(text.clone()),
        DialogValue::Number(number) => Some(number.to_string()),
        DialogValue::Choice { text, .. } => Some(text.clone()),
        _ => None,
    }
}

fn value_number(value: &DialogValue) -> Option<f64> {
    match value {
        DialogValue::Number(number) if number.is_finite() => Some(*number),
        DialogValue::Text(text) => text.trim().replace(',', ".").parse::<f64>().ok(),
        _ => None,
    }
}

fn value_choice(value: &DialogValue) -> Option<(usize, String)> {
    match value {
        DialogValue::Choice { index, text } => Some((*index, text.clone())),
        DialogValue::ChoiceOptions {
            options,
            selected_index,
        } => Some((
            *selected_index,
            options.get(*selected_index).cloned().unwrap_or_default(),
        )),
        _ => None,
    }
}

impl PanelDraft {
    fn apply(&mut self, control_id: &str, value: &DialogValue) {
        match control_id {
            PROJECT_NAME_ID => {
                if let Some(text) = value_text(value) {
                    self.project_name = text;
                }
            }
            PROJECT_VOLTAGE_ID => {
                if let Some(number) = value_number(value) {
                    self.project_voltage = number;
                }
            }
            PROJECT_SYSTEM_ID => {
                if let Some((index, _)) = value_choice(value) {
                    self.project_system = index.min(1);
                }
            }
            PROJECT_FREQUENCY_ID => {
                if let Some((index, _)) = value_choice(value) {
                    self.project_frequency = index.min(1);
                }
            }
            PROJECT_TEMP_ID => {
                if let Some(number) = value_number(value) {
                    self.project_temp = number;
                }
            }
            PROJECT_UTILITY_ID => {
                if let Some(text) = value_text(value) {
                    self.project_utility = text;
                }
            }
            PROJECT_STANDARD_ID => {
                if let Some(text) = value_text(value) {
                    self.project_standard = text;
                }
            }
            CIRCUIT_SELECT_ID => {
                if let Some((_, text)) = value_choice(value) {
                    self.circuit_select = text;
                }
            }
            C_NAME_ID => {
                if let Some(text) = value_text(value) {
                    self.c_name = text;
                }
            }
            C_KIND_ID => {
                if let Some((index, _)) = value_choice(value) {
                    self.c_kind = index;
                }
            }
            C_LENGTH_ID => {
                if let Some(number) = value_number(value) {
                    self.c_length = number;
                }
            }
            C_METHOD_ID => {
                if let Some((index, _)) = value_choice(value) {
                    self.c_method = index.min(METHOD_OPTIONS.len() - 1);
                }
            }
            C_INSULATION_ID => {
                if let Some((index, _)) = value_choice(value) {
                    self.c_insulation = index.min(INSULATION_OPTIONS.len() - 1);
                }
            }
            C_GROUP_ID => {
                if let Some(number) = value_number(value) {
                    self.c_group = number;
                }
            }
            C_BREAKER_ID => {
                if let Some(number) = value_number(value) {
                    self.c_breaker = number;
                }
            }
            C_NOTES_ID => {
                if let Some(text) = value_text(value) {
                    self.c_notes = text;
                }
            }
            POINT_KIND_ID => {
                if let Some((index, _)) = value_choice(value) {
                    self.point_kind = index;
                }
            }
            POINT_POWER_ID => {
                if let Some(number) = value_number(value) {
                    self.point_power = number;
                }
            }
            POINT_FP_ID => {
                if let Some(number) = value_number(value) {
                    self.point_fp = number;
                }
            }
            POINT_DESC_ID => {
                if let Some(text) = value_text(value) {
                    self.point_desc = text;
                }
            }
            POINT_CIRCUIT_ID => {
                if let Some((_, text)) = value_choice(value) {
                    self.point_circuit = text;
                }
            }
            EXPORT_FILE_ID => {
                if let Some(text) = value_text(value) {
                    self.export_file = text;
                }
            }
            BOARD_SELECT_ID => {
                if let Some((_, text)) = value_choice(value) {
                    self.board_select = text;
                }
            }
            B_NAME_ID => {
                if let Some(text) = value_text(value) {
                    self.b_name = text;
                }
            }
            B_PARENT_ID => {
                if let Some(text) = value_text(value) {
                    self.b_parent = text;
                }
            }
            B_PHASES_ID => {
                if let Some((index, _)) = value_choice(value) {
                    self.b_phases = index.min(3);
                }
            }
            B_VOLTAGE_ID => {
                if let Some(number) = value_number(value) {
                    self.b_voltage = number;
                }
            }
            B_BREAKER_ID => {
                if let Some(number) = value_number(value) {
                    self.b_breaker = number;
                }
            }
            C_BOARD_ID => {
                if let Some((_, text)) = value_choice(value) {
                    self.c_board = text;
                }
            }
            C_PHASE_ID => {
                if let Some((index, _)) = value_choice(value) {
                    self.c_phase = index.min(3);
                }
            }
            C_VOLTAGE_ID => {
                if let Some(number) = value_number(value) {
                    self.c_voltage = number;
                }
            }
            C_HAS_DR_ID => {
                if let DialogValue::Bool(flag) = value {
                    self.c_has_dr = *flag;
                }
            }
            C_PHASES_ID => {
                if let Some(number) = value_number(value) {
                    self.c_phases = number;
                }
            }
            C_NEUTRAL_ID => {
                if let DialogValue::Bool(flag) = value {
                    self.c_neutral = *flag;
                }
            }
            C_PE_ID => {
                if let DialogValue::Bool(flag) = value {
                    self.c_pe = *flag;
                }
            }
            C_RETURNS_ID => {
                if let Some(number) = value_number(value) {
                    self.c_returns = number;
                }
            }
            C_TRAVELLERS_ID => {
                if let Some(number) = value_number(value) {
                    self.c_travellers = number;
                }
            }
            C_RESERVE_ID => {
                if let Some(number) = value_number(value) {
                    self.c_reserve = number;
                }
            }
            POINT_WET_ID => {
                if let DialogValue::Bool(flag) = value {
                    self.point_wet = *flag;
                }
            }
            FINDING_SELECT_ID => {
                if let Some((_, text)) = value_choice(value) {
                    self.finding_select = text;
                }
            }
            COND_SELECT_ID => {
                if let Some((_, text)) = value_choice(value) {
                    self.cond_select = text;
                }
            }
            COND_FROM_ID => {
                if let Some(text) = value_text(value) {
                    self.cond_from = text;
                }
            }
            COND_TO_ID => {
                if let Some(text) = value_text(value) {
                    self.cond_to = text;
                }
            }
            COND_LEVEL_ID => {
                if let Some(text) = value_text(value) {
                    self.cond_level = text;
                }
            }
            COND_LENGTH_ID => {
                if let Some(number) = value_number(value) {
                    self.cond_length = number;
                }
            }
            COND_MATERIAL_ID => {
                if let Some(text) = value_text(value) {
                    self.cond_material = text;
                }
            }
            COND_CIRCUITS_ID => {
                if let Some(text) = value_text(value) {
                    self.cond_circuits = text;
                }
            }
            SYMBOL_ROLE_ID => {
                if let Some((index, _)) = value_choice(value) {
                    self.symbol_role = index.min(SYMBOL_ROLES.len() - 1);
                }
            }
            _ => {}
        }
    }
}

const PROJECT_NAME_ID: &str = "project_name";
const PROJECT_VOLTAGE_ID: &str = "project_voltage";
const PROJECT_SYSTEM_ID: &str = "project_system";
const PROJECT_FREQUENCY_ID: &str = "project_frequency";
const PROJECT_TEMP_ID: &str = "project_temp";
const PROJECT_UTILITY_ID: &str = "project_utility";
const PROJECT_STANDARD_ID: &str = "project_standard";
const CIRCUIT_SELECT_ID: &str = "circuit_select";
const CIRCUITS_TABLE_ID: &str = "circuits_table";
const C_NAME_ID: &str = "c_name";
const C_KIND_ID: &str = "c_kind";
const C_LENGTH_ID: &str = "c_length";
const C_METHOD_ID: &str = "c_method";
const C_INSULATION_ID: &str = "c_insulation";
const C_GROUP_ID: &str = "c_group";
const C_BREAKER_ID: &str = "c_breaker";
const C_NOTES_ID: &str = "c_notes";
const POINT_KIND_ID: &str = "point_kind";
const POINT_POWER_ID: &str = "point_power";
const POINT_FP_ID: &str = "point_fp";
const POINT_DESC_ID: &str = "point_desc";
const POINT_CIRCUIT_ID: &str = "point_circuit";
const CALC_TABLE_ID: &str = "calc_table";
const CALC_NOTE_ID: &str = "calc_note";
const CHECK_NOTE_ID: &str = "check_note";
const EXPORT_FILE_ID: &str = "export_file";
const BOARD_SELECT_ID: &str = "board_select";
const BOARDS_TABLE_ID: &str = "boards_table";
const B_NAME_ID: &str = "b_name";
const B_PARENT_ID: &str = "b_parent";
const B_PHASES_ID: &str = "b_phases";
const B_VOLTAGE_ID: &str = "b_voltage";
const B_BREAKER_ID: &str = "b_breaker";
const C_BOARD_ID: &str = "c_board";
const C_PHASE_ID: &str = "c_phase";
const C_VOLTAGE_ID: &str = "c_voltage";
const C_HAS_DR_ID: &str = "c_has_dr";
const C_PHASES_ID: &str = "c_phases";
const C_NEUTRAL_ID: &str = "c_neutral";
const C_PE_ID: &str = "c_pe";
const C_RETURNS_ID: &str = "c_returns";
const C_TRAVELLERS_ID: &str = "c_travellers";
const C_RESERVE_ID: &str = "c_reserve";
const POINT_WET_ID: &str = "point_wet";
const FINDINGS_TABLE_ID: &str = "findings_table";
const FINDING_SELECT_ID: &str = "finding_select";
const FINDINGS_NOTE_ID: &str = "findings_note";
const COND_SELECT_ID: &str = "cond_select";
const COND_FROM_ID: &str = "cond_from";
const COND_TO_ID: &str = "cond_to";
const COND_LEVEL_ID: &str = "cond_level";
const COND_LENGTH_ID: &str = "cond_length";
const COND_MATERIAL_ID: &str = "cond_material";
const COND_CIRCUITS_ID: &str = "cond_circuits";
const SYMBOL_ROLE_ID: &str = "symbol_role";
const SYMBOL_NOTE_ID: &str = "symbol_note";

const METHOD_OPTIONS: [&str; 6] = ["A1", "A2", "B1", "B2", "C", "D"];
const INSULATION_OPTIONS: [&str; 3] = ["PVC", "EPR", "XLPE"];
const SYSTEM_OPTIONS: [&str; 2] = ["Monofásico", "Trifásico"];
/// Papéis de símbolo (mesma ordem do seletor do painel e das ferramentas).
const SYMBOL_ROLES: [&str; 8] = [
    "luminaria",
    "tomada",
    "interruptor",
    "tue",
    "quadro",
    "disjuntor",
    "dr",
    "dps",
];
const SYMBOL_ROLE_LABELS: [&str; 8] = [
    "Luminária",
    "Tomada",
    "Interruptor",
    "TUE / equipamento",
    "Quadro",
    "Disjuntor",
    "DR",
    "DPS",
];

static ICON_PANEL: &[u8] = include_bytes!("../assets/panel.svg");
static ICON_CALC: &[u8] = include_bytes!("../assets/calc.svg");
static ICON_REPORT: &[u8] = include_bytes!("../assets/report.svg");
static ICON_VERIFY: &[u8] = include_bytes!("../assets/verify.svg");

static MANIFEST: PluginManifest = PluginManifest {
    id: "com.feitosa.eletrico",
    name: "Elétrica — Projeto e Cálculo",
    version: env!("CARGO_PKG_VERSION"),
    description: "Projeto elétrico vinculado ao desenho: circuitos, pontos, cálculo e relatório.",
    api_version: ApiVersion::CURRENT,
    ribbon_order: 120,
    xdata_apps: &[APP_ID],
    command_prefixes: &["ELEC_"],
};

// ---------------------------------------------------------------------------
// Entrada do plugin
// ---------------------------------------------------------------------------

struct ElectricalPlugin;

impl BuiltinPlugin for ElectricalPlugin {
    fn manifest(&self) -> &'static PluginManifest {
        &MANIFEST
    }

    fn on_load(&mut self, host: &mut dyn HostApi) {
        if !host.register_panel_for_plugin(MANIFEST.id, panel_def()) {
            host.push_error("Elétrica: falha ao registrar o painel do projeto.");
        }
    }

    fn on_notification(&mut self, _command_id: Option<u64>, notification: HostNotification) {
        if let HostNotification::PanelAction {
            panel_id,
            control_id,
            value: Some(value),
            ..
        } = notification
        {
            if panel_id == PANEL_ID || panel_id.ends_with(&format!(":{PANEL_ID}")) {
                draft().apply(&control_id, &value);
            }
        }
    }

    fn ribbon(&self) -> Box<dyn CadModule> {
        Box::new(ElectricalModule)
    }

    fn tools(&self) -> Vec<ocs_plugin_api::host::PluginTool> {
        tools::definitions()
    }

    fn call_tool(
        &mut self,
        host: &mut dyn HostApi,
        name: &str,
        arguments: &str,
    ) -> Result<String, String> {
        tools::call(host, name, arguments)
    }

    fn dispatch(&self, host: &mut dyn HostApi, cmd: &str) -> bool {
        if !cmd.starts_with("ELEC_") {
            return false;
        }
        let result = match cmd {
            CMD_PANEL => command_open_panel(host),
            CMD_REFRESH => command_refresh(host),
            CMD_SAVE_CONFIG => command_save_config(host),
            CMD_ADD_CIRCUIT => command_add_circuit(host),
            CMD_SAVE_CIRCUIT => command_save_circuit(host),
            CMD_LOAD_CIRCUIT => command_load_circuit(host),
            CMD_DELETE_CIRCUIT => command_delete_circuit(host),
            CMD_ASSIGN_POINT => command_assign_point(host),
            CMD_LOAD_POINT => command_load_point(host),
            CMD_CLEAR_POINT => command_clear_point(host),
            CMD_CALC => command_calculate(host),
            CMD_VERIFY => command_verify(host),
            CMD_HIGHLIGHT => command_highlight(host),
            CMD_EXPORT => command_export(host),
            CMD_ADD_BOARD => command_add_board(host),
            CMD_SAVE_BOARD => command_save_board(host),
            CMD_LOAD_BOARD => command_load_board(host),
            CMD_DELETE_BOARD => command_delete_board(host),
            CMD_TAG_POINTS => command_tag_points(host),
            CMD_ADD_CONDUIT => command_add_conduit(host),
            CMD_TAG_CONDUITS => command_tag_conduits(host),
            CMD_SAVE_CONDUIT => command_save_conduit(host),
            CMD_DELETE_CONDUIT => command_delete_conduit(host),
            CMD_SET_SYMBOL => command_set_symbol(host),
            CMD_UNIFILAR => command_unifilar(host),
            CMD_MULTIFILAR => command_multifilar(host),
            CMD_GO_FINDING => command_go_to_finding(host),
            _ => return false,
        };
        if let Err(error) = result {
            host.push_error(&format!("Elétrica: {error}"));
        }
        true
    }
}

/// Aba de ribbon com os quatro fluxos de alto valor.
struct ElectricalModule;

impl CadModule for ElectricalModule {
    fn id(&self) -> &'static str {
        MANIFEST.id
    }

    fn title(&self) -> &'static str {
        "Elétrica"
    }

    fn ribbon_groups(&self) -> &[RibbonGroup] {
        static GROUPS: std::sync::OnceLock<Vec<RibbonGroup>> = std::sync::OnceLock::new();
        GROUPS.get_or_init(|| {
            vec![
                RibbonGroup {
                    title: "Projeto elétrico",
                    tools: vec![
                        large_tool(CMD_PANEL, "Painel", ICON_PANEL),
                        large_tool(CMD_CALC, "Calcular", ICON_CALC),
                        large_tool(CMD_VERIFY, "Verificar", ICON_VERIFY),
                        large_tool(CMD_EXPORT, "Relatório", ICON_REPORT),
                    ],
                },
                RibbonGroup {
                    title: "Eletrodutos",
                    tools: vec![
                        large_tool(CMD_ADD_CONDUIT, "Trecho", ICON_VERIFY),
                        large_tool(CMD_TAG_CONDUITS, "Condutores", ICON_REPORT),
                    ],
                },
            ]
        })
    }
}

fn large_tool(command: &'static str, label: &'static str, icon: &'static [u8]) -> RibbonItem {
    RibbonItem::LargeTool(ToolDef {
        id: command,
        label,
        icon: IconKind::Svg(icon),
        event: ModuleEvent::Command(command.to_string()),
    })
}

// ---------------------------------------------------------------------------
// Painel
// ---------------------------------------------------------------------------

fn panel_def() -> PanelDef {
    PanelDef::new(PANEL_ID, "Projeto elétrico")
        .with_width(470.0)
        .with_command(CMD_PANEL)
        .with_style(PanelStyle::Form)
        .with_control(DialogControl::StyledText {
            text: "Projeto elétrico".into(),
            style: TextStyle::Heading,
            align_h: None,
        })
        .with_control(label(
            STATUS_ID,
            "Tensão não configurada · 0 circuitos · 0 pontos · cálculo pendente",
        ))
        .with_control(label(
            SELECTION_ID,
            "Selecione entidades no desenho para vincular pontos.",
        ))
        .with_control(fields(
            PROJECT_SECTION,
            "Projeto",
            vec![
                text(PROJECT_NAME_ID, "Nome", ""),
                number(PROJECT_VOLTAGE_ID, "Tensão padrão (V)", 0.0, 0.0, Some(1000.0), 10.0),
                DialogControl::InfoText {
                    text: "Use 0 para indicar que a tensão ainda não foi configurada.".into(),
                    align_h: None,
                },
                choice(
                    PROJECT_SYSTEM_ID,
                    "Sistema",
                    SYSTEM_OPTIONS.iter().map(|value| value.to_string()).collect(),
                    0,
                ),
                choice(
                    PROJECT_FREQUENCY_ID,
                    "Frequência (Hz)",
                    vec!["60".into(), "50".into()],
                    0,
                ),
                number(PROJECT_TEMP_ID, "Temperatura ambiente (°C)", 30.0, 10.0, Some(60.0), 1.0),
                text(PROJECT_UTILITY_ID, "Concessionária", "Enel Ceará"),
                text(PROJECT_STANDARD_ID, "Norma de referência", "NBR 5410"),
                primary_button("btn_save_config", "Salvar configuração", CMD_SAVE_CONFIG),
            ],
            false,
        ))
        .with_control(fields(
            BOARDS_SECTION,
            "Quadros",
            vec![
                choice(BOARD_SELECT_ID, "Selecionado", vec!["(sem quadro)".into()], 0),
                DialogControl::Table {
                    id: BOARDS_TABLE_ID.into(),
                    label: None,
                    headers: vec![
                        "Quadro".into(),
                        "Nome".into(),
                        "Alim.".into(),
                        "Fases".into(),
                        "Geral".into(),
                        "Circ.".into(),
                        "P (W)".into(),
                        "Deseq.%".into(),
                    ],
                    rows: Vec::new(),
                    allow_add: false,
                    allow_delete: false,
                },
                text(B_NAME_ID, "Nome", ""),
                text(B_PARENT_ID, "Alimentado por (ID; vazio = geral)", ""),
                choice(
                    B_PHASES_ID,
                    "Fases do quadro",
                    vec!["Auto (sistema)".into(), "1".into(), "2".into(), "3".into()],
                    0,
                ),
                number(B_VOLTAGE_ID, "Tensão do quadro (V, 0 = padrão)", 0.0, 0.0, Some(1000.0), 10.0),
                number(B_BREAKER_ID, "Disjuntor geral (A, 0 = não declarado)", 0.0, 0.0, Some(630.0), 1.0),
                DialogControl::row(vec![
                    primary_button("btn_add_board", "Adicionar", CMD_ADD_BOARD),
                    button("btn_load_board", "Carregar", CMD_LOAD_BOARD),
                    button("btn_save_board", "Salvar", CMD_SAVE_BOARD),
                    button("btn_delete_board", "Excluir", CMD_DELETE_BOARD),
                ]),
            ],
            false,
        ))
        .with_control(fields(
            CIRCUITS_SECTION,
            "Circuitos",
            vec![
                choice(CIRCUIT_SELECT_ID, "Selecionado", vec!["(crie um circuito)".into()], 0),
                DialogControl::Table {
                    id: CIRCUITS_TABLE_ID.into(),
                    label: None,
                    headers: vec![
                        "Circuito".into(),
                        "Nome".into(),
                        "Tipo".into(),
                        "Pts".into(),
                        "P (W)".into(),
                        "L (m)".into(),
                    ],
                    rows: Vec::new(),
                    allow_add: false,
                    allow_delete: false,
                },
                DialogControl::row(vec![
                    primary_button("btn_add_circuit", "Adicionar", CMD_ADD_CIRCUIT),
                    button("btn_load_circuit", "Recarregar", CMD_LOAD_CIRCUIT),
                    button("btn_delete_circuit", "Excluir", CMD_DELETE_CIRCUIT),
                ]),
                DialogControl::InfoText {
                    text: "O circuito selecionado na lista é o alvo: Salvar grava nele, sem etapa de carregar. Recarregar traz os valores do modelo para o formulário.".into(),
                    align_h: None,
                },
            ],
            false,
        ))
        .with_control(fields(
            CIRCUIT_FORM_SECTION,
            "Circuito (novo / selecionado)",
            vec![
                text(C_NAME_ID, "Nome", ""),
                choice(C_KIND_ID, "Tipo", CircuitKind::ALL.iter().map(|k| k.label().into()).collect(), 0),
                number(C_LENGTH_ID, "Comprimento (m)", 15.0, 0.1, Some(500.0), 1.0),
                choice(C_METHOD_ID, "Método de instalação", METHOD_OPTIONS.iter().map(|m| m.to_string()).collect(), 2),
                choice(C_INSULATION_ID, "Isolação", INSULATION_OPTIONS.iter().map(|m| m.to_string()).collect(), 0),
                number(C_GROUP_ID, "Circuitos agrupados", 1.0, 1.0, Some(20.0), 1.0),
                number(C_BREAKER_ID, "Disjuntor manual (A, 0 = auto)", 0.0, 0.0, Some(200.0), 1.0),
                choice(C_BOARD_ID, "Quadro", vec!["(sem quadro)".into()], 0),
                choice(
                    C_PHASE_ID,
                    "Fase",
                    Phase::ALL.iter().map(|phase| phase.label().to_string()).collect(),
                    0,
                ),
                number(C_VOLTAGE_ID, "Tensão do circuito (V, 0 = padrão)", 0.0, 0.0, Some(1000.0), 10.0),
                DialogControl::Checkbox {
                    id: C_HAS_DR_ID.into(),
                    label: "DR declarado no circuito".into(),
                    default: false,
                },
                number(C_PHASES_ID, "Fases do circuito", 1.0, 1.0, Some(3.0), 1.0),
                DialogControl::Checkbox {
                    id: C_NEUTRAL_ID.into(),
                    label: "Condutor neutro".into(),
                    default: true,
                },
                DialogControl::Checkbox {
                    id: C_PE_ID.into(),
                    label: "Condutor de proteção (PE)".into(),
                    default: true,
                },
                number(C_RETURNS_ID, "Retornos", 0.0, 0.0, Some(12.0), 1.0),
                number(C_TRAVELLERS_ID, "Viajantes", 0.0, 0.0, Some(12.0), 1.0),
                number(C_RESERVE_ID, "Reserva de condutor (%)", 10.0, 0.0, Some(50.0), 1.0),
                text(C_NOTES_ID, "Observações", ""),
                primary_button("btn_apply_circuit", "Salvar circuito", CMD_SAVE_CIRCUIT),
            ],
            true,
        ))
        .with_control(fields(
            POINTS_SECTION,
            "Pontos e cargas",
            vec![
                choice(POINT_KIND_ID, "Tipo de ponto", PointKind::ALL.iter().map(|k| k.label().into()).collect(), 0),
                number(POINT_POWER_ID, "Potência (W)", 100.0, 0.0, Some(100_000.0), 10.0),
                number(POINT_FP_ID, "Fator de potência", 1.0, 0.05, Some(1.0), 0.01),
                text(POINT_DESC_ID, "Descrição / ambiente", ""),
                choice(POINT_CIRCUIT_ID, "Circuito", vec!["(crie um circuito)".into()], 0),
                DialogControl::Checkbox {
                    id: POINT_WET_ID.into(),
                    label: "Área molhada/úmida (verificar DR)".into(),
                    default: false,
                },
                DialogControl::row(vec![
                    primary_button("btn_assign_point", "Atribuir aos selecionados", CMD_ASSIGN_POINT),
                    button("btn_load_point", "Carregar seleção", CMD_LOAD_POINT),
                    button("btn_clear_point", "Remover vínculo", CMD_CLEAR_POINT),
                ]),
                DialogControl::InfoText {
                    text: "Selecione no desenho as tomadas, luminárias ou equipamentos e clique em Atribuir. O vínculo é gravado na entidade (XDATA) e no projeto.".into(),
                    align_h: None,
                },
            ],
            false,
        ))
        .with_control(fields(
            CONDUITS_SECTION,
            "Eletrodutos",
            vec![
                choice(COND_SELECT_ID, "Trecho", vec!["(nenhum trecho)".into()], 0),
                text(COND_FROM_ID, "Origem (quadro/caixa)", ""),
                text(COND_TO_ID, "Destino (caixa/quadro)", ""),
                text(COND_LEVEL_ID, "Nível (Baixa, Teto, Piso...)", ""),
                number(COND_LENGTH_ID, "Comprimento (m; 0 = medir do traçado)", 0.0, 0.0, Some(10_000.0), 0.1),
                text(COND_MATERIAL_ID, "Material do eletroduto", "PVC"),
                text(COND_CIRCUITS_ID, "Circuitos no trecho (C1, C2)", ""),
                DialogControl::row(vec![
                    primary_button("btn_save_conduit", "Salvar trecho", CMD_SAVE_CONDUIT),
                    button("btn_delete_conduit", "Excluir", CMD_DELETE_CONDUIT),
                ]),
                DialogControl::row(vec![button(
                    "btn_tag_conduits",
                    "Indicação de condutores",
                    CMD_TAG_CONDUITS,
                )]),
                DialogControl::InfoText {
                    text: "Crie o trecho a partir das linhas/polilinhas selecionadas (Trecho, no ribbon). A indicação desenha os traços de condutores e a especificação do eletroduto sobre o traçado.".into(),
                    align_h: None,
                },
            ],
            true,
        ))
        .with_control(fields(
            SYMBOLS_SECTION,
            "Símbolos do projeto",
            vec![
                choice(
                    SYMBOL_ROLE_ID,
                    "Papel",
                    SYMBOL_ROLE_LABELS.iter().map(|label| label.to_string()).collect(),
                    0,
                ),
                DialogControl::row(vec![button(
                    "btn_set_symbol",
                    "Definir do bloco selecionado",
                    CMD_SET_SYMBOL,
                )]),
                label(
                    SYMBOL_NOTE_ID,
                    "Sem bloco definido, o diagrama usa a biblioteca vetorial interna.",
                ),
            ],
            true,
        ))
        .with_control(fields(
            CALC_SECTION,
            "Cálculo e entrega",
            vec![
                DialogControl::Table {
                    id: CALC_TABLE_ID.into(),
                    label: None,
                    headers: vec![
                        "Circuito".into(),
                        "Pts".into(),
                        "P (W)".into(),
                        "Ib (A)".into(),
                        "Disj.".into(),
                        "Seção".into(),
                        "ΔU%".into(),
                        "Status".into(),
                    ],
                    rows: Vec::new(),
                    allow_add: false,
                    allow_delete: false,
                },
                label(CALC_NOTE_ID, "Execute Calcular após configurar o projeto."),
                label(CHECK_NOTE_ID, ""),
                DialogControl::row(vec![
                    primary_button("btn_calc", "Calcular", CMD_CALC),
                    button("btn_verify", "Verificar", CMD_VERIFY),
                ]),
                DialogControl::row(vec![
                    button("btn_highlight", "Destacar circuito", CMD_HIGHLIGHT),
                    button("btn_export", "Exportar", CMD_EXPORT),
                ]),
                DialogControl::row(vec![
                    button("btn_tag", "Etiquetar pontos", CMD_TAG_POINTS),
                    button("btn_unifilar", "Unifilar do quadro", CMD_UNIFILAR),
                ]),
                DialogControl::FilePicker {
                    id: EXPORT_FILE_ID.into(),
                    label: "Arquivo do relatório (.csv)".into(),
                    default_path: String::new(),
                    filter_name: "CSV".into(),
                    extensions: vec!["csv".into()],
                    save: true,
                },
            ],
            false,
        ))
        .with_control(fields(
            FINDINGS_SECTION,
            "Verificações",
            vec![
                DialogControl::Table {
                    id: FINDINGS_TABLE_ID.into(),
                    label: None,
                    headers: vec!["Sev.".into(), "Código".into(), "Alvo".into(), "Achado".into()],
                    rows: Vec::new(),
                    allow_add: false,
                    allow_delete: false,
                },
                label(FINDINGS_NOTE_ID, "Execute Verificar para rodar as regras implementadas."),
                choice(FINDING_SELECT_ID, "Achado", vec!["(nenhum)".into()], 0),
                DialogControl::row(vec![
                    primary_button("btn_verify_findings", "Verificar", CMD_VERIFY),
                    button("btn_go_finding", "Ir para o achado", CMD_GO_FINDING),
                ]),
            ],
            false,
        ))
        .with_control(DialogControl::InfoText {
            text: "Cálculo experimental baseado nas Tabelas 35/36/37 da NBR 5410. Confira premissas e submeta a um profissional habilitado antes de emitir.".into(),
            align_h: None,
        })
}

fn label(id: &str, text: &str) -> DialogControl {
    DialogControl::Label {
        id: id.into(),
        text: text.into(),
        align_h: None,
    }
}

fn text(id: &str, label: &str, default: &str) -> DialogControl {
    DialogControl::Text {
        id: id.into(),
        label: label.into(),
        default: default.into(),
    }
}

fn number(
    id: &str,
    label: &str,
    default: f64,
    min: f64,
    max: Option<f64>,
    step: f64,
) -> DialogControl {
    DialogControl::Number {
        id: id.into(),
        label: label.into(),
        default,
        min: Some(min),
        max,
        step: Some(step),
    }
}

fn choice(id: &str, label: &str, options: Vec<String>, default_index: usize) -> DialogControl {
    DialogControl::Choice {
        id: id.into(),
        label: label.into(),
        options,
        default_index,
    }
}

fn button(id: &str, label: &str, action: &str) -> DialogControl {
    DialogControl::Button {
        id: id.into(),
        label: label.into(),
        action: Some(action.into()),
        align_h: None,
        width: None,
    }
}

fn primary_button(id: &str, label: &str, action: &str) -> DialogControl {
    DialogControl::StyledButton {
        id: id.into(),
        label: label.into(),
        style: ButtonStyle::Primary,
        action: Some(action.into()),
        align_h: None,
        width: None,
    }
}

fn fields(id: &str, title: &str, controls: Vec<DialogControl>, collapsed: bool) -> DialogControl {
    DialogControl::Fields {
        id: id.into(),
        title: Some(title.into()),
        controls,
        collapsed,
    }
}

// ---------------------------------------------------------------------------
// Comandos
// ---------------------------------------------------------------------------

fn command_open_panel(host: &mut dyn HostApi) -> Result<(), String> {
    host.toggle_panel_for_plugin(MANIFEST.id, PANEL_ID, Some(true));
    {
        let mut draft = draft();
        draft.circuit_select.clear();
        draft.point_circuit.clear();
    }
    match load_project(host) {
        Ok(project) => {
            sync_all_forms(host, &project);
            refresh_data(host, &project, None);
            host.push_info("Elétrica: painel do projeto aberto.");
        }
        Err(error) => {
            host.push_info(&format!(
                "Elétrica: abra um desenho para carregar o projeto ({error})."
            ));
        }
    }
    Ok(())
}

fn command_refresh(host: &mut dyn HostApi) -> Result<(), String> {
    let project = load_project(host)?;
    refresh_data(host, &project, None);
    host.push_info("Elétrica: painel atualizado.");
    Ok(())
}

fn command_save_config(host: &mut dyn HostApi) -> Result<(), String> {
    let (name, voltage, system, frequency, temperature, utility, standard) = {
        let draft = draft();
        (
            draft.project_name.trim().to_string(),
            if draft.project_voltage > 0.0 {
                Some(draft.project_voltage)
            } else {
                None
            },
            if draft.project_system == 1 {
                SystemType::Trifasico
            } else {
                SystemType::Monofasico
            },
            if draft.project_frequency == 1 {
                50.0
            } else {
                60.0
            },
            draft.project_temp,
            draft.project_utility.trim().to_string(),
            draft.project_standard.trim().to_string(),
        )
    };
    validate_project_inputs(&name, voltage, temperature, frequency)?;

    let mut project = load_project(host)?;
    project.project_name = name;
    project.default_voltage_v = voltage;
    project.system = system;
    project.frequency_hz = frequency;
    project.ambient_temperature_c = temperature;
    project.utility = utility;
    project.standard = standard;
    project.touch();
    save_project(host, &project, "Configurar projeto elétrico")?;
    sync_project_fields(host, &project);
    refresh_data(host, &project, None);
    host.push_info(&format!(
        "Elétrica: configuração salva ({}).",
        project.headline()
    ));
    Ok(())
}
fn command_add_circuit(host: &mut dyn HostApi) -> Result<(), String> {
    let mut project = load_project(host)?;
    let id = project.next_circuit_id();
    let form = read_circuit_form();
    let name = if form.name.trim().is_empty() {
        format!("Circuito {id}")
    } else {
        form.name.trim().to_string()
    };
    validate_circuit_inputs(&name, form.length_m, form.grouped_circuits, form.breaker_a)?;
    validate_wiring(&form.wiring)?;
    project.circuits.push(Circuit {
        id: id.clone(),
        name,
        kind: form.kind,
        board_id: form.board_id,
        phase: form.phase,
        voltage: form.voltage,
        length_m: form.length_m,
        method: form.method,
        insulation: form.insulation,
        grouped_circuits: form.grouped_circuits,
        breaker_a: form.breaker_a,
        has_dr: form.has_dr,
        dr: None,
        switch: SwitchSpec::default(),
        notes: form.notes,
        wiring: Some(form.wiring),
    });
    project.touch();
    save_project(host, &project, "Criar circuito elétrico")?;
    clear_circuit_form(host);
    refresh_data(host, &project, Some(&id));
    host.push_info(&format!(
        "Elétrica: circuito {id} criado. Atribua pontos com a seleção do desenho."
    ));
    Ok(())
}
fn command_save_circuit(host: &mut dyn HostApi) -> Result<(), String> {
    let mut project = load_project(host)?;
    // O alvo é o circuito selecionado na lista; não há etapa de carregar.
    let circuit_id = selected_circuit_id(&project)?;
    let form = read_circuit_form();
    validate_circuit_inputs(
        form.name.trim(),
        form.length_m,
        form.grouped_circuits,
        form.breaker_a,
    )?;
    validate_wiring(&form.wiring)?;
    let circuit = project
        .find_circuit_mut(&circuit_id)
        .ok_or_else(|| format!("circuito {circuit_id} não encontrado"))?;
    circuit.name = form.name.trim().to_string();
    circuit.kind = form.kind;
    circuit.length_m = form.length_m;
    circuit.method = form.method;
    circuit.insulation = form.insulation;
    circuit.grouped_circuits = form.grouped_circuits;
    circuit.breaker_a = form.breaker_a;
    circuit.board_id = form.board_id;
    circuit.phase = form.phase;
    circuit.voltage = form.voltage;
    circuit.has_dr = form.has_dr;
    circuit.wiring = Some(form.wiring);
    circuit.notes = form.notes;
    project.touch();
    save_project(host, &project, "Editar circuito elétrico")?;
    refresh_data(host, &project, Some(&circuit_id));
    host.push_info(&format!("Elétrica: circuito {circuit_id} atualizado."));
    Ok(())
}
fn command_load_circuit(host: &mut dyn HostApi) -> Result<(), String> {
    let project = load_project(host)?;
    let circuit_id = selected_circuit_id(&project)?;
    let circuit = project
        .find_circuit(&circuit_id)
        .ok_or_else(|| format!("circuito {circuit_id} não encontrado"))?;
    set_circuit_form(host, circuit);
    host.push_info(&format!(
        "Elétrica: {circuit_id} carregado no formulário para edição."
    ));
    Ok(())
}
fn command_delete_circuit(host: &mut dyn HostApi) -> Result<(), String> {
    let mut project = load_project(host)?;
    let circuit_id = selected_circuit_id(&project)?;
    let points = project.points_of(&circuit_id).len();
    if points > 0 {
        return Err(format!(
            "o circuito {circuit_id} tem {points} ponto(s) vinculado(s). Reatribua ou remova os vínculos antes de excluí-lo."
        ));
    }
    project.circuits.retain(|circuit| circuit.id != circuit_id);
    project.calcs.retain(|calc| calc.circuit_id != circuit_id);
    project.touch();
    save_project(host, &project, "Excluir circuito elétrico")?;
    refresh_data(host, &project, None);
    host.push_info(&format!("Elétrica: circuito {circuit_id} excluído."));
    Ok(())
}
fn command_assign_point(host: &mut dyn HostApi) -> Result<(), String> {
    let mut project = load_project(host)?;
    let (circuit_id, kind, power, fp, description, wet_area) = {
        let draft = draft();
        (
            circuit_id_from_text(&draft.point_circuit),
            PointKind::from_index(draft.point_kind),
            draft.point_power,
            draft.point_fp,
            draft.point_desc.clone(),
            draft.point_wet,
        )
    };
    if project.find_circuit(&circuit_id).is_none() {
        return Err("crie um circuito e selecione-o em Pontos antes de atribuir.".to_string());
    }
    validate_point_inputs(power, fp, &description)?;

    let handles = unique_selection(host);
    if handles.is_empty() {
        return Err(
            "selecione uma ou mais entidades no desenho antes de atribuir o ponto.".to_string(),
        );
    }

    // Tipo real (nome do bloco, quando a entidade é referência de bloco).
    let found = host.entities_batch(&handles)?;
    let mut types: HashMap<u64, String> = HashMap::new();
    for (handle, entity) in handles.iter().zip(found.iter()) {
        let label = match entity {
            Some(EntityType::Insert(insert)) => insert.block_name.clone(),
            Some(other) => crate::tools::entity_type_name(other).to_string(),
            None => "ausente".to_string(),
        };
        types.insert(handle.value(), label);
    }

    host.push_undo("Vincular pontos elétricos");
    let mut assigned = 0usize;
    let mut failed = 0usize;
    for handle in handles {
        let uuid = read_entity_uuid(host, handle).unwrap_or_else(|| Uuid::new_v4().to_string());
        let point = ElectricalPoint {
            uuid: uuid.clone(),
            entity_handle: handle.value(),
            handles: Vec::new(),
            entity_type: types.get(&handle.value()).cloned().unwrap_or_default(),
            kind,
            circuit_id: circuit_id.clone(),
            power_w: power,
            power_factor: fp,
            description: description.clone(),
            wet_area,
        };
        if !host.write_record(handle, point_record(&point)) {
            failed += 1;
            continue;
        }
        if let Some(existing) = project
            .points
            .iter_mut()
            .find(|item| item.uuid == uuid || item.entity_handle == handle.value())
        {
            *existing = point;
        } else {
            project.points.push(point);
        }
        assigned += 1;
    }
    if assigned == 0 {
        return Err("nenhuma entidade recebeu o vínculo elétrico.".to_string());
    }
    project.touch();
    store_project_no_undo(host, &project)?;
    refresh_data(host, &project, None);
    let suffix = if failed > 0 {
        format!(" {failed} entidade(s) recusada(s).")
    } else {
        String::new()
    };
    host.push_info(&format!(
        "Elétrica: {assigned} ponto(s) vinculados ao {circuit_id}.{suffix}"
    ));
    Ok(())
}
fn command_load_point(host: &mut dyn HostApi) -> Result<(), String> {
    let handles = unique_selection(host);
    if handles.len() != 1 {
        return Err(
            "selecione exatamente uma entidade vinculada para carregar os dados.".to_string(),
        );
    }
    let handle = handles[0];
    let project = load_project(host)?;
    let point = project
        .points
        .iter()
        .find(|point| point.entity_handle == handle.value())
        .cloned();
    let Some(point) = point else {
        host.push_info("Elétrica: a entidade selecionada ainda não possui vínculo elétrico.");
        return Ok(());
    };
    set_point_form(host, &project, &point);
    host.push_info(&format!(
        "Elétrica: ponto {} ({}) carregado no formulário.",
        short_uuid(&point.uuid),
        point.kind.label()
    ));
    Ok(())
}

fn command_clear_point(host: &mut dyn HostApi) -> Result<(), String> {
    let mut project = load_project(host)?;
    let handles = unique_selection(host);
    if handles.is_empty() {
        return Err("selecione as entidades cujo vínculo será removido.".to_string());
    }
    host.push_undo("Remover vínculo elétrico");
    let mut removed = 0usize;
    for handle in handles {
        let uuid = read_entity_uuid(host, handle);
        host.remove_record(handle, APP_ID);
        let before = project.points.len();
        project.points.retain(|point| {
            point.entity_handle != handle.value()
                && !point.handles.contains(&handle.value())
                && uuid.as_ref().is_none_or(|value| &point.uuid != value)
        });
        if project.points.len() != before {
            removed += 1;
        }
    }
    if removed == 0 {
        host.push_info("Elétrica: a seleção não possuía vínculo elétrico.");
        return Ok(());
    }
    project.touch();
    store_project_no_undo(host, &project)?;
    refresh_data(host, &project, None);
    host.push_info(&format!("Elétrica: {removed} vínculo(s) removido(s)."));
    Ok(())
}

fn command_calculate(host: &mut dyn HostApi) -> Result<(), String> {
    let mut project = load_project(host)?;
    if project.circuits.is_empty() {
        return Err("crie ao menos um circuito antes de calcular.".to_string());
    }
    let count = project.recalculate();
    save_project(host, &project, "Calcular circuitos elétricos")?;
    refresh_data(host, &project, None);
    let ok = project
        .calcs
        .iter()
        .filter(|calc| calc.status == electrical_model::CalcStatus::Ok)
        .count();
    let warnings = project
        .calcs
        .iter()
        .filter(|calc| calc.status == electrical_model::CalcStatus::Warning)
        .count();
    let errors = project
        .calcs
        .iter()
        .filter(|calc| calc.status == electrical_model::CalcStatus::Error)
        .count();
    let pending = project
        .calcs
        .iter()
        .filter(|calc| calc.status == electrical_model::CalcStatus::Pending)
        .count();
    host.push_info(&format!(
        "Elétrica: cálculo concluído ({count} circuitos): {ok} OK · {warnings} aviso(s) · {errors} erro(s) · {pending} pendente(s)."
    ));
    Ok(())
}

fn command_verify(host: &mut dyn HostApi) -> Result<(), String> {
    let project = load_project(host)?;
    let mut findings = checks::run(&project);

    // Vínculo XDATA ↔ modelo: só o host sabe se a entidade ainda existe.
    for point in &project.points {
        if point.entity_handle == 0 && point.handles.is_empty() {
            continue;
        }
        // Um símbolo agrupado tem XDATA em cada entidade: vale a primeira que
        // ainda existir e casar com o UUID do ponto.
        let list = if point.handles.is_empty() {
            vec![point.entity_handle]
        } else {
            point.handles.clone()
        };
        let mut outcome = None;
        for value in &list {
            if *value == 0 {
                continue;
            }
            match read_entity_uuid(host, Handle::new(*value)) {
                Some(uuid) if uuid == point.uuid => {
                    outcome = Some(None);
                    break;
                }
                Some(uuid) => outcome = Some(Some(uuid)),
                None => {}
            }
        }
        match outcome {
            Some(None) => {}
            Some(Some(uuid)) => findings.push(Finding {
                code: "XDT-001",
                severity: Severity::Warning,
                circuit_id: Some(point.circuit_id.clone()),
                entity_handle: Some(point.entity_handle),
                message: format!(
                    "Entidade {} tem UUID {} diferente do projeto ({}).",
                    point.entity_handle,
                    short_uuid(&uuid),
                    short_uuid(&point.uuid)
                ),
                action: "Reatribua o ponto à entidade correta.".to_string(),
                reference: "critério do projeto — vínculo XDATA",
            }),
            None => findings.push(Finding {
                code: "XDT-002",
                severity: Severity::Warning,
                circuit_id: Some(point.circuit_id.clone()),
                entity_handle: Some(point.entity_handle),
                message: format!(
                    "Entidade {} não encontrada ou sem XDATA {APP_ID}.",
                    point.entity_handle
                ),
                action: "Reatribua o ponto ou remova o vínculo órfão.".to_string(),
                reference: "critério do projeto — vínculo XDATA",
            }),
        }
        if findings.len() > 400 {
            break;
        }
    }

    findings.sort_by(|a, b| {
        a.severity
            .rank()
            .cmp(&b.severity.rank())
            .then_with(|| a.code.cmp(b.code))
    });
    let errors = checks::count_by_severity(&findings, Severity::Error);
    let warnings = checks::count_by_severity(&findings, Severity::Warning);
    let infos = checks::count_by_severity(&findings, Severity::Info);
    {
        let mut stored = LAST_FINDINGS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *stored = findings.clone();
    }

    let note = if findings.is_empty() {
        "Verificação concluída: nenhuma pendência nas regras implementadas.".to_string()
    } else {
        format!("{errors} erro(s) · {warnings} aviso(s) · {infos} info(s). Selecione um achado e use Ir para o achado.")
    };
    let (options, _) = finding_options(&findings);
    let mut values: HashMap<String, DialogValue> = HashMap::new();
    values.insert(
        FINDINGS_SECTION.into(),
        field_values(vec![
            (
                FINDINGS_TABLE_ID,
                DialogValue::Table(finding_table_rows(&findings)),
            ),
            (FINDINGS_NOTE_ID, DialogValue::Text(note.clone())),
            (
                FINDING_SELECT_ID,
                DialogValue::ChoiceOptions {
                    options,
                    selected_index: 0,
                },
            ),
        ]),
    );
    values.insert(
        CALC_SECTION.into(),
        field_values(vec![(CHECK_NOTE_ID, DialogValue::Text(note))]),
    );
    update_panel_values(host, values);

    if findings.is_empty() {
        host.push_info("Elétrica: verificação concluída sem pendências.");
    } else {
        host.push_output(&format!("Elétrica — {} achado(s):", findings.len()));
        for finding in findings.iter().take(20) {
            host.push_output(&format!("• {}", finding.line()));
        }
        if findings.len() > 20 {
            host.push_output(&format!("… e {} outro(s).", findings.len() - 20));
        }
        host.push_info(&format!(
            "Elétrica: {errors} erro(s), {warnings} aviso(s), {infos} info(s)."
        ));
    }
    Ok(())
}

fn command_highlight(host: &mut dyn HostApi) -> Result<(), String> {
    let project = load_project(host)?;
    let circuit_id = selected_circuit_id(&project)?;
    let handles: Vec<Handle> = project
        .points_of(&circuit_id)
        .iter()
        .filter(|point| point.entity_handle != 0)
        .map(|point| Handle::new(point.entity_handle))
        .collect();
    if handles.is_empty() {
        return Err(format!(
            "o circuito {circuit_id} não possui pontos com entidade válida."
        ));
    }
    host.set_selection(&handles)?;
    host.push_info(&format!(
        "Elétrica: {} entidade(s) do circuito {circuit_id} selecionadas.",
        handles.len()
    ));
    Ok(())
}
fn command_export(host: &mut dyn HostApi) -> Result<(), String> {
    let project = load_project(host)?;
    if !project.is_calculation_current() {
        refresh_data(host, &project, None);
        return Err(
            "execute Calcular antes de exportar; o cálculo está desatualizado.".to_string(),
        );
    }
    let requested = draft().export_file.trim().to_string();
    let paths = write_reports(host, &project, &requested)?;
    host.push_info(&format!(
        "Elétrica: {} arquivo(s) exportado(s) em {} (resumo, pontos, quantitativos e memorial).",
        paths.len(),
        paths[0].display()
    ));
    Ok(())
}
// ---------------------------------------------------------------------------
// Quadros, achados e desenho derivado
// ---------------------------------------------------------------------------

/// Último resultado de verificação, usado pela navegação "Ir para o achado".
static LAST_FINDINGS: LazyLock<Mutex<Vec<Finding>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn board_id_from_text(text: &str) -> String {
    text.split_whitespace()
        .next()
        .unwrap_or("")
        .trim_end_matches('—')
        .to_string()
}

fn board_choice_options(
    project: &ElectricalProject,
    preferred: Option<&str>,
) -> (Vec<String>, usize) {
    if project.boards.is_empty() {
        return (vec!["(cadastre um quadro)".to_string()], 0);
    }
    let options: Vec<String> = project
        .boards
        .iter()
        .map(|board| {
            format!(
                "{} — {} ({} circ.)",
                board.id,
                board.name,
                project.board_circuits(&board.id).len()
            )
        })
        .collect();
    let selected = preferred
        .map(board_id_from_text)
        .and_then(|wanted| project.boards.iter().position(|board| board.id == wanted))
        .unwrap_or(0);
    (options, selected)
}

fn circuit_board_options(
    project: &ElectricalProject,
    preferred: Option<&str>,
) -> (Vec<String>, usize) {
    let mut options = vec!["(sem quadro)".to_string()];
    options.extend(
        project
            .boards
            .iter()
            .map(|board| format!("{} — {}", board.id, board.name)),
    );
    let selected = preferred
        .map(board_id_from_text)
        .and_then(|wanted| {
            project
                .boards
                .iter()
                .position(|board| board.id == wanted)
                .map(|index| index + 1)
        })
        .unwrap_or(0);
    (options, selected)
}

fn board_table_rows(project: &ElectricalProject) -> Vec<Vec<String>> {
    project
        .boards
        .iter()
        .map(|board| {
            let balance = project.board_balance(&board.id);
            vec![
                board.id.clone(),
                board.name.clone(),
                board.parent_id.clone().unwrap_or_else(|| "—".into()),
                board.phases_label(),
                board
                    .main_breaker_a
                    .map(|value| format!("{value:.0} A"))
                    .unwrap_or_else(|| "—".into()),
                project.board_circuits(&board.id).len().to_string(),
                format!("{:.0}", project.board_power_w(&board.id)),
                if balance.phase_count > 1 {
                    format!("{:.1}", balance.imbalance_pct)
                } else {
                    "—".into()
                },
            ]
        })
        .collect()
}

fn selected_board_id(project: &ElectricalProject) -> Result<String, String> {
    if project.boards.is_empty() {
        return Err("cadastre um quadro antes de continuar.".to_string());
    }
    let text = draft().board_select.clone();
    let candidate = board_id_from_text(&text);
    if project.find_board(&candidate).is_some() {
        return Ok(candidate);
    }
    Ok(project.boards[0].id.clone())
}

fn read_board_form() -> (String, Option<String>, u8, f64, Option<f64>) {
    let draft = draft();
    let parent = {
        let text = draft.b_parent.trim();
        let candidate = board_id_from_text(text);
        if text.is_empty() || text.starts_with('(') || candidate.is_empty() {
            None
        } else {
            Some(candidate)
        }
    };
    (
        draft.b_name.trim().to_string(),
        parent,
        draft.b_phases.min(3) as u8,
        draft.b_voltage,
        if draft.b_breaker > 0.0 {
            Some(draft.b_breaker)
        } else {
            None
        },
    )
}

fn board_form_values(board: &Board) -> Vec<(&'static str, DialogValue)> {
    let voltage = match board.voltage {
        CircuitVoltage::ProjectDefault => 0.0,
        CircuitVoltage::Override(value) => value,
    };
    vec![
        (B_NAME_ID, DialogValue::Text(board.name.clone())),
        (
            B_PARENT_ID,
            DialogValue::Text(board.parent_id.clone().unwrap_or_default()),
        ),
        (
            B_PHASES_ID,
            DialogValue::Choice {
                index: usize::from(board.phases),
                text: board.phases_label(),
            },
        ),
        (B_VOLTAGE_ID, DialogValue::Number(voltage)),
        (
            B_BREAKER_ID,
            DialogValue::Number(board.main_breaker_a.unwrap_or(0.0)),
        ),
    ]
}

fn bind_board_form(board: &Board) {
    let mut draft = draft();
    draft.board_select = board.id.clone();
    draft.b_bound_id = board.id.clone();
    draft.b_name = board.name.clone();
    draft.b_parent = board.parent_id.clone().unwrap_or_default();
    draft.b_phases = usize::from(board.phases);
    draft.b_voltage = match board.voltage {
        CircuitVoltage::ProjectDefault => 0.0,
        CircuitVoltage::Override(value) => value,
    };
    draft.b_breaker = board.main_breaker_a.unwrap_or(0.0);
}

fn show_board_form(host: &mut dyn HostApi, project: &ElectricalProject, board_id: &str) {
    let Some(board) = project.find_board(board_id) else {
        return;
    };
    bind_board_form(board);
    let (circuit_boards, circuit_board_selected) =
        circuit_board_options(project, draft().c_board.as_str().into());
    let mut values: HashMap<String, DialogValue> = HashMap::new();
    values.insert(
        BOARDS_SECTION.into(),
        field_values(board_form_values(board)),
    );
    values.insert(
        CIRCUIT_FORM_SECTION.into(),
        field_values(vec![(
            C_BOARD_ID,
            DialogValue::ChoiceOptions {
                options: circuit_boards,
                selected_index: circuit_board_selected,
            },
        )]),
    );
    update_panel_values(host, values);
}

fn command_load_board(host: &mut dyn HostApi) -> Result<(), String> {
    let project = load_project(host)?;
    let board_id = selected_board_id(&project)?;
    if project.find_board(&board_id).is_none() {
        return Err(format!("quadro {board_id} não encontrado"));
    }
    show_board_form(host, &project, &board_id);
    host.push_info(&format!(
        "Elétrica: quadro {board_id} carregado no formulário para edição."
    ));
    Ok(())
}

fn finding_target(finding: &Finding) -> String {
    match (&finding.circuit_id, finding.entity_handle) {
        (Some(circuit), Some(handle)) => format!("{circuit} / {handle}"),
        (Some(circuit), None) => circuit.clone(),
        (None, Some(handle)) => handle.to_string(),
        (None, None) => "projeto".to_string(),
    }
}

fn finding_table_rows(findings: &[Finding]) -> Vec<Vec<String>> {
    findings
        .iter()
        .map(|finding| {
            vec![
                finding.severity.label().to_string(),
                finding.code.to_string(),
                finding_target(finding),
                finding.message.clone(),
            ]
        })
        .collect()
}

fn finding_options(findings: &[Finding]) -> (Vec<String>, usize) {
    if findings.is_empty() {
        return (vec!["(nenhum achado)".to_string()], 0);
    }
    let options = findings
        .iter()
        .enumerate()
        .map(|(index, finding)| {
            let message: String = finding.message.chars().take(60).collect();
            format!(
                "{index} · {} {} · {}",
                finding.severity.label(),
                finding.code,
                message
            )
        })
        .collect();
    (options, 0)
}

fn finding_index_from_text(text: &str) -> Option<usize> {
    text.split_whitespace().next()?.parse::<usize>().ok()
}

pub(crate) fn ensure_layer(host: &mut dyn HostApi, name: &str) {
    let _ = host.add_layer(LayerConfig {
        name: name.to_string(),
        color: None,
        linetype: None,
        lineweight: None,
        off: None,
        frozen: None,
        locked: None,
        plottable: None,
        transparency: None,
        description: Some("Camada gerada pelo plugin elétrico".to_string()),
    });
}

/// Remove as entidades de uma camada gerada pelo plugin.
/// Retorna 0 quando o host não suporta consulta — nesse caso nada é apagado.
pub(crate) fn clear_layer_entities(host: &mut dyn HostApi, layer: &str) -> usize {
    let layer_json = serde_json::to_string(layer).unwrap_or_else(|_| "\"\"".to_string());
    let query = format!("{{\"layer\":{layer_json},\"limit\":10000}}");
    let Ok(page) = host.query_entities(&query) else {
        return 0;
    };
    page.entities
        .iter()
        .filter(|entity| host.remove_entity(entity.common().handle))
        .count()
}

fn command_add_board(host: &mut dyn HostApi) -> Result<(), String> {
    let mut project = load_project(host)?;
    let id = project.next_board_id();
    let (name, parent, phases, voltage, breaker) = read_board_form();
    let name = if name.is_empty() {
        format!("Quadro de distribuição {id}")
    } else {
        name
    };
    validate_board_inputs(&name, phases, breaker)?;
    if let Some(parent_id) = parent.as_deref() {
        if project.find_board(parent_id).is_none() {
            return Err(format!(
                "o quadro de alimentação {parent_id} não existe; cadastre-o primeiro."
            ));
        }
    }
    project.boards.push(Board {
        id: id.clone(),
        name,
        parent_id: parent,
        voltage: if voltage > 0.0 {
            CircuitVoltage::Override(voltage)
        } else {
            CircuitVoltage::ProjectDefault
        },
        phases,
        main_breaker_a: breaker,
        dps: DpsSpec::default(),
        notes: String::new(),
    });
    project.touch();
    save_project(host, &project, "Criar quadro elétrico")?;
    refresh_data(host, &project, None);
    show_board_form(host, &project, &id);
    host.push_info(&format!(
        "Elétrica: quadro {id} criado. Vincule circuitos a ele no formulário do circuito."
    ));
    Ok(())
}

fn command_save_board(host: &mut dyn HostApi) -> Result<(), String> {
    let mut project = load_project(host)?;
    let board_id = selected_board_id(&project)?;
    let bound = draft().b_bound_id.clone();
    if bound != board_id {
        return Err(format!(
            "carregue o quadro {board_id} no formulário antes de salvar (o formulário mostra outro quadro)."
        ));
    }
    let (name, parent, phases, voltage, breaker) = read_board_form();
    validate_board_inputs(&name, phases, breaker)?;
    if let Some(parent_id) = parent.as_deref() {
        if parent_id == board_id {
            return Err("um quadro não pode ser alimentado por si mesmo.".to_string());
        }
        if project.find_board(parent_id).is_none() {
            return Err(format!("o quadro de alimentação {parent_id} não existe."));
        }
    }
    let board = project
        .find_board_mut(&board_id)
        .ok_or_else(|| format!("quadro {board_id} não encontrado"))?;
    board.name = name;
    board.parent_id = parent;
    board.phases = phases;
    board.voltage = if voltage > 0.0 {
        CircuitVoltage::Override(voltage)
    } else {
        CircuitVoltage::ProjectDefault
    };
    board.main_breaker_a = breaker;
    project.touch();
    save_project(host, &project, "Editar quadro elétrico")?;
    refresh_data(host, &project, None);
    show_board_form(host, &project, &board_id);
    host.push_info(&format!("Elétrica: quadro {board_id} atualizado."));
    Ok(())
}

fn command_delete_board(host: &mut dyn HostApi) -> Result<(), String> {
    let mut project = load_project(host)?;
    let board_id = selected_board_id(&project)?;
    let linked = project.board_circuits(&board_id).len();
    if linked > 0 {
        return Err(format!(
            "o quadro {board_id} tem {linked} circuito(s) vinculado(s); reatribua-os antes de excluir."
        ));
    }
    let children = project
        .boards
        .iter()
        .filter(|board| board.parent_id.as_deref() == Some(board_id.as_str()))
        .count();
    if children > 0 {
        return Err(format!(
            "o quadro {board_id} alimenta {children} outro(s) quadro(s); reatribua a alimentação antes de excluir."
        ));
    }
    project.boards.retain(|board| board.id != board_id);
    project.touch();
    save_project(host, &project, "Excluir quadro elétrico")?;
    {
        let mut draft = draft();
        draft.board_select.clear();
        draft.b_bound_id.clear();
        draft.b_name.clear();
        draft.b_parent.clear();
        draft.b_phases = 0;
        draft.b_voltage = 0.0;
        draft.b_breaker = 0.0;
    }
    refresh_data(host, &project, None);
    host.push_info(&format!("Elétrica: quadro {board_id} excluído."));
    Ok(())
}

fn command_tag_points(host: &mut dyn HostApi) -> Result<(), String> {
    let project = load_project(host)?;
    if project.points.is_empty() {
        return Err("nenhum ponto vinculado para etiquetar.".to_string());
    }
    let mut handles: Vec<Handle> = Vec::new();
    for point in &project.points {
        let list = if point.handles.is_empty() {
            vec![point.entity_handle]
        } else {
            point.handles.clone()
        };
        for value in list {
            let handle = Handle::new(value);
            if !handle.is_null() && !handles.contains(&handle) {
                handles.push(handle);
            }
        }
    }
    if handles.is_empty() {
        return Err("os pontos não têm handle de entidade (migração v1).".to_string());
    }
    let found = host.entities_batch(&handles)?;
    let mut located: HashMap<u64, [f64; 3]> = HashMap::new();
    for (handle, entity) in handles.iter().zip(found.iter()) {
        if let Some(anchor) = entity.as_ref().and_then(drafting::anchor_of) {
            located.insert(handle.value(), anchor);
        }
    }
    let anchors: Vec<(u64, [f64; 3])> = project
        .points
        .iter()
        .filter_map(|point| {
            let list = if point.handles.is_empty() {
                vec![point.entity_handle]
            } else {
                point.handles.clone()
            };
            list.iter()
                .find_map(|handle| located.get(handle).map(|anchor| (*handle, *anchor)))
        })
        .collect();
    if anchors.is_empty() {
        return Err("nenhuma das entidades vinculadas foi localizada no desenho.".to_string());
    }
    let entities = drafting::tag_entities(&project, &anchors);
    if entities.is_empty() {
        return Err("nada a etiquetar: os pontos não têm circuito correspondente.".to_string());
    }
    ensure_layer(host, drafting::TAG_LAYER);
    let removed = clear_layer_entities(host, drafting::TAG_LAYER);
    host.push_undo("Etiquetas de circuito");
    let created = host.add_entities(entities);
    if created.is_empty() {
        return Err(
            "o host não aceitou as etiquetas; verifique se a camada está desbloqueada.".to_string(),
        );
    }
    host.set_dirty();
    let note = if removed > 0 {
        format!(" ({removed} etiqueta(s) anterior(es) substituída(s))")
    } else {
        String::new()
    };
    host.push_info(&format!(
        "Elétrica: {} etiqueta(s) de circuito desenhada(s) na camada {}{note}.",
        created.len(),
        drafting::TAG_LAYER
    ));
    Ok(())
}

struct UnifilarCommand {
    project: ElectricalProject,
    board: Board,
    multifilar: bool,
}

impl InteractiveCommand for UnifilarCommand {
    fn prompt(&self) -> String {
        format!(
            "Ponto de inserção do {} do {}:",
            if self.multifilar {
                "multifilar"
            } else {
                "unifilar"
            },
            self.board.id
        )
    }

    fn on_point(&mut self, pt: [f64; 3]) -> CommandStep {
        let entities = if self.multifilar {
            drafting::multifilar_entities(&self.project, &self.board, pt)
        } else {
            drafting::unifilar_entities(&self.project, &self.board, pt)
        };
        if entities.is_empty() {
            CommandStep::Cancel
        } else {
            CommandStep::CommitManyAndEnd(entities)
        }
    }
}

fn command_unifilar(host: &mut dyn HostApi) -> Result<(), String> {
    command_diagram(host, false)
}

fn command_multifilar(host: &mut dyn HostApi) -> Result<(), String> {
    command_diagram(host, true)
}

fn command_diagram(host: &mut dyn HostApi, multifilar: bool) -> Result<(), String> {
    let project = load_project(host)?;
    if project.boards.is_empty() {
        return Err("cadastre um quadro antes de gerar o diagrama.".to_string());
    }
    let board_id = selected_board_id(&project)?;
    let board = project
        .find_board(&board_id)
        .cloned()
        .ok_or_else(|| format!("quadro {board_id} não encontrado"))?;
    ensure_layer(host, drafting::UNIFILAR_LAYER);
    host.start_interactive(Box::new(UnifilarCommand {
        project,
        board,
        multifilar,
    }));
    host.push_info(if multifilar {
        "Elétrica: clique no ponto de inserção do multifilar (camada ELEC-UNIFILAR)."
    } else {
        "Elétrica: clique no ponto de inserção do unifilar (a camada ELEC-UNIFILAR foi criada)."
    });
    Ok(())
}

/// Cria um trecho a partir das linhas/polilinhas selecionadas.
///
/// O comprimento sai da geometria e o nível, da camada (por exemplo
/// `EL-Condutos (Baixa)` → `Baixa`). Origem, destino e circuitos ficam
/// marcados para ajuste; a indicação de condutores é o passo seguinte.
fn command_add_conduit(host: &mut dyn HostApi) -> Result<(), String> {
    let handles = unique_selection(host);
    if handles.is_empty() {
        return Err(
            "selecione as linhas/polilinhas que representam o traçado do trecho".to_string(),
        );
    }
    let found = host.entities_batch(&handles)?;
    let mut level = String::new();
    let mut measurable = 0usize;
    let mut total = 0.0f64;
    for entity in found.iter().flatten() {
        if let Some(length) = drafting::entity_length(entity) {
            measurable += 1;
            total += length;
        }
        if level.is_empty() {
            level = conduit_level_from_layer(entity.common().layer.as_str());
        }
    }
    if measurable == 0 {
        return Err(
            "nenhuma entidade selecionada tem comprimento medível (use linhas ou polilinhas)"
                .to_string(),
        );
    }
    let circuit = {
        let draft = draft();
        if draft.circuit_select.is_empty() {
            None
        } else {
            Some(circuit_id_from_text(&draft.circuit_select))
        }
    };
    let mut args = serde_json::json!({
        "from": "INICIO",
        "to": "FIM",
        "level": level,
        "handles": handles.iter().map(|handle| handle.value()).collect::<Vec<_>>(),
        "notes": "Criado da seleção; ajuste origem/destino e circuitos.",
    });
    if let Some(circuit) = circuit {
        args["circuits"] = serde_json::json!([circuit]);
    }
    let response = tools::call(host, "conduit_upsert", &args.to_string())?;
    let value: serde_json::Value = serde_json::from_str(&response).unwrap_or_default();
    host.push_info(&format!(
        "Elétrica: trecho {} criado a partir de {} entidade(s), {:.2} m. Ajuste origem/destino e rode Condutores.",
        value["conduit_id"].as_str().unwrap_or("?"),
        measurable,
        total
    ));
    Ok(())
}

fn conduit_level_from_layer(layer: &str) -> String {
    let upper = layer.to_ascii_uppercase();
    let table = [
        ("BAIXA", "Baixa"),
        ("MEDIA", "Média"),
        ("MÉDIA", "Média"),
        ("ALTA", "Alta"),
        ("TETO", "Teto"),
        ("PISO", "Piso"),
        ("PAREDE", "Parede"),
        ("DIRETA", "Direta"),
    ];
    table
        .iter()
        .find(|(needle, _)| upper.contains(needle))
        .map(|(_, label)| (*label).to_string())
        .unwrap_or_default()
}

/// Desenha a indicação de condutores nos trechos que têm geometria.
fn command_tag_conduits(host: &mut dyn HostApi) -> Result<(), String> {
    let response = tools::call(host, "conduit_tag", "{}")?;
    let value: serde_json::Value = serde_json::from_str(&response).unwrap_or_default();
    host.push_info(&format!(
        "Elétrica: indicação de condutores em {} trecho(s) na camada {}.",
        value["tagged"].as_u64().unwrap_or(0),
        value["layer"].as_str().unwrap_or(drafting::CONDUIT_LAYER)
    ));
    Ok(())
}

/// Grava o trecho carregado no painel (origem/destino/nível/material/circuitos).
fn command_save_conduit(host: &mut dyn HostApi) -> Result<(), String> {
    let project = load_project(host)?;
    let (selected, from, to, level, length, material, circuits) = {
        let draft = draft();
        (
            draft.cond_select.clone(),
            draft.cond_from.trim().to_string(),
            draft.cond_to.trim().to_string(),
            draft.cond_level.trim().to_string(),
            draft.cond_length,
            draft.cond_material.trim().to_string(),
            draft.cond_circuits.clone(),
        )
    };
    let id = selected.split_whitespace().next().unwrap_or("").to_string();
    let existing = if id.is_empty() {
        None
    } else {
        project.find_conduit(&id)
    };
    let length = if length > 0.0 {
        length
    } else {
        existing.map(|run| run.length_m).unwrap_or(0.0)
    };
    let circuit_ids: Vec<String> = circuits
        .split(',')
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect();
    let mut args = serde_json::json!({
        "from": if from.is_empty() { "INICIO" } else { &from },
        "to": if to.is_empty() { "FIM" } else { &to },
        "level": level,
        "material": if material.is_empty() { "PVC".to_string() } else { material },
        "circuits": circuit_ids,
    });
    if !id.is_empty() {
        args["id"] = serde_json::json!(id);
    }
    if length > 0.0 {
        args["length_m"] = serde_json::json!(length);
    }
    let response = tools::call(host, "conduit_upsert", &args.to_string())?;
    let value: serde_json::Value = serde_json::from_str(&response).unwrap_or_default();
    host.push_info(&format!(
        "Elétrica: trecho {} gravado ({} circuito(s)). Rode Condutores para a indicação.",
        value["conduit_id"].as_str().unwrap_or("?"),
        circuit_ids.len()
    ));
    Ok(())
}

fn command_delete_conduit(host: &mut dyn HostApi) -> Result<(), String> {
    let mut project = load_project(host)?;
    let selected = draft().cond_select.clone();
    let id = selected.split_whitespace().next().unwrap_or("").to_string();
    if id.is_empty() {
        return Err("selecione um trecho antes de excluir.".to_string());
    }
    let before = project.conduits.len();
    project.conduits.retain(|run| run.id != id);
    if project.conduits.len() == before {
        return Err(format!("trecho {id} não encontrado."));
    }
    project.touch();
    save_project(host, &project, "Excluir trecho de eletroduto")?;
    host.push_info(&format!("Elétrica: trecho {id} excluído."));
    Ok(())
}

/// Usa o bloco selecionado no desenho como símbolo do papel escolhido.
fn command_set_symbol(host: &mut dyn HostApi) -> Result<(), String> {
    let role = SYMBOL_ROLES[(draft().symbol_role).min(SYMBOL_ROLES.len() - 1)];
    let handles = unique_selection(host);
    if handles.len() != 1 {
        return Err(
            "selecione exatamente um bloco no desenho para defini-lo como símbolo.".to_string(),
        );
    }
    let found = host.entities_batch(&handles)?;
    let block = found
        .first()
        .and_then(|entity| entity.as_ref())
        .and_then(|entity| match entity {
            EntityType::Insert(insert) => Some(insert.block_name.clone()),
            _ => None,
        })
        .ok_or_else(|| "a entidade selecionada não é uma referência de bloco.".to_string())?;
    let args = serde_json::json!({ "role": role, "block": block });
    tools::call(host, "symbols_set", &args.to_string())?;
    host.push_info(&format!(
        "Elétrica: símbolo de {role} definido como o bloco '{block}'."
    ));
    Ok(())
}

fn command_go_to_finding(host: &mut dyn HostApi) -> Result<(), String> {
    let project = load_project(host)?;
    let stored = {
        let findings = LAST_FINDINGS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        findings.clone()
    };
    let findings = if stored.is_empty() {
        checks::run(&project)
    } else {
        stored
    };
    let chosen = draft().finding_select.clone();
    let index = finding_index_from_text(&chosen)
        .ok_or_else(|| "selecione um achado na lista após executar Verificar.".to_string())?;
    let finding = findings
        .get(index)
        .ok_or_else(|| "o achado selecionado não existe mais; verifique novamente.".to_string())?;
    let handles: Vec<Handle> = match finding.entity_handle {
        Some(handle) if handle != 0 => vec![Handle::new(handle)],
        _ => match finding.circuit_id.as_deref() {
            Some(circuit_id) => project
                .points_of(circuit_id)
                .iter()
                .filter(|point| point.entity_handle != 0)
                .map(|point| Handle::new(point.entity_handle))
                .collect(),
            None => Vec::new(),
        },
    };
    if handles.is_empty() {
        return Err(format!(
            "{} não tem entidade vinculada no desenho; veja a mensagem na linha de comando.",
            finding.code
        ));
    }
    host.set_selection(&handles)?;
    host.push_info(&format!(
        "Elétrica: {} selecionado ({} entidade(s)).",
        finding.code,
        handles.len()
    ));
    Ok(())
}

pub(crate) fn load_project(host: &dyn HostApi) -> Result<ElectricalProject, String> {
    match host.read_xrecord(&[APP_ID], electrical_model::PROJECT_RECORD) {
        Ok(entries) => {
            let chunks: Vec<Vec<u8>> = entries
                .into_iter()
                .filter_map(|entry| match entry.value {
                    XRecordValue::Chunk(bytes) => Some(bytes),
                    _ => None,
                })
                .collect();
            decode_project_record(&chunks).map_err(|error| {
                format!("registro do projeto inválido ({error}); o arquivo não foi sobrescrito")
            })
        }
        Err(error) if is_missing_record_error(&error) => Ok(ElectricalProject::default()),
        Err(error) => Err(format!("falha ao ler o projeto elétrico: {error}")),
    }
}

fn is_missing_record_error(error: &str) -> bool {
    let error = error.to_ascii_lowercase();
    error.contains("not found")
        || error.contains("missing")
        || error.contains("does not exist")
        || error.contains("no such")
        || error.contains("unknown record")
        || error.contains("não encontrad")
        || error.contains("nao encontrad")
}

pub(crate) fn save_project(
    host: &mut dyn HostApi,
    project: &ElectricalProject,
    undo_label: &str,
) -> Result<(), String> {
    host.push_undo(undo_label);
    store_project_no_undo(host, project)
}

pub(crate) fn store_project_no_undo(
    host: &mut dyn HostApi,
    project: &ElectricalProject,
) -> Result<(), String> {
    let chunks = encode_project_record(project)
        .map_err(|error| format!("falha ao serializar o projeto: {error}"))?;
    let entries: Vec<XRecordEntry> = chunks
        .into_iter()
        .map(|bytes| XRecordEntry::new(310, XRecordValue::Chunk(bytes)))
        .collect();
    match host.read_xrecord(&[APP_ID], electrical_model::PROJECT_RECORD) {
        Ok(_) => host
            .update_xrecord(&[APP_ID], electrical_model::PROJECT_RECORD, entries)
            .map(|_| ())
            .map_err(|error| format!("falha ao atualizar o projeto: {error}")),
        Err(_) => host
            .create_xrecord(&[APP_ID], electrical_model::PROJECT_RECORD, entries)
            .map(|_| ())
            .map_err(|error| format!("falha ao criar o projeto: {error}")),
    }
}

pub(crate) fn refresh_data(
    host: &mut dyn HostApi,
    project: &ElectricalProject,
    preferred_circuit: Option<&str>,
) {
    let preferred = preferred_circuit.map(str::to_string).or_else(|| {
        let draft = draft();
        if draft.circuit_select.is_empty() {
            None
        } else {
            Some(draft.circuit_select.clone())
        }
    });
    let (options, selected) = circuit_choice_options(project, preferred.as_deref());
    let (conduit_options, conduit_selected, conduit_fields) = {
        let preferred_conduit = {
            let draft = draft();
            if draft.cond_select.is_empty() {
                None
            } else {
                Some(draft.cond_select.clone())
            }
        };
        conduit_choice_options(project, preferred_conduit.as_deref())
    };
    let (point_options, point_selected) = {
        let preferred_point = {
            let draft = draft();
            if draft.point_circuit.is_empty() {
                None
            } else {
                Some(draft.point_circuit.clone())
            }
        };
        circuit_choice_options(project, preferred_point.as_deref())
    };
    let (board_options, board_selected) = {
        let preferred_board = {
            let draft = draft();
            if draft.board_select.is_empty() {
                None
            } else {
                Some(draft.board_select.clone())
            }
        };
        board_choice_options(project, preferred_board.as_deref())
    };
    let (circuit_boards, circuit_board_selected) = {
        let preferred_board = {
            let draft = draft();
            if draft.c_board.is_empty() {
                None
            } else {
                Some(draft.c_board.clone())
            }
        };
        circuit_board_options(project, preferred_board.as_deref())
    };
    let export_current = draft().export_file.clone();
    let export_path = if export_current.trim().is_empty() {
        default_export_path(host)
    } else {
        export_current
    };
    let findings = checks::run(project);
    let (finding_list, _) = finding_options(&findings);
    {
        let mut draft = draft();
        draft.circuit_select = options.get(selected).cloned().unwrap_or_default();
        draft.point_circuit = point_options
            .get(point_selected)
            .cloned()
            .unwrap_or_default();
        draft.board_select = board_options
            .get(board_selected)
            .cloned()
            .unwrap_or_default();
        draft.c_board = circuit_boards
            .get(circuit_board_selected)
            .cloned()
            .unwrap_or_default();
        draft.export_file = export_path.clone();
        let previous = draft.cond_select.clone();
        draft.cond_select = conduit_options
            .get(conduit_selected)
            .cloned()
            .unwrap_or_default();
        if previous != draft.cond_select || draft.cond_from.is_empty() {
            draft.cond_from = conduit_fields.0.clone();
            draft.cond_to = conduit_fields.1.clone();
            draft.cond_level = conduit_fields.2.clone();
            draft.cond_length = conduit_fields.3;
            draft.cond_material = conduit_fields.4.clone();
            draft.cond_circuits = conduit_fields.5.clone();
        }
    }

    let mut values: HashMap<String, DialogValue> = HashMap::new();
    values.insert(STATUS_ID.into(), DialogValue::Text(status_text(project)));
    values.insert(
        SELECTION_ID.into(),
        DialogValue::Text(selection_text(host, project)),
    );
    values.insert(
        BOARDS_SECTION.into(),
        field_values(vec![
            (
                BOARD_SELECT_ID,
                DialogValue::ChoiceOptions {
                    options: board_options,
                    selected_index: board_selected,
                },
            ),
            (
                BOARDS_TABLE_ID,
                DialogValue::Table(board_table_rows(project)),
            ),
        ]),
    );
    values.insert(
        CIRCUITS_SECTION.into(),
        field_values(vec![
            (
                CIRCUIT_SELECT_ID,
                DialogValue::ChoiceOptions {
                    options: options.clone(),
                    selected_index: selected,
                },
            ),
            (
                CIRCUITS_TABLE_ID,
                DialogValue::Table(circuit_table_rows(project)),
            ),
        ]),
    );
    values.insert(
        CONDUITS_SECTION.into(),
        field_values(vec![
            (
                COND_SELECT_ID,
                DialogValue::ChoiceOptions {
                    options: conduit_options.clone(),
                    selected_index: conduit_selected,
                },
            ),
            (COND_FROM_ID, DialogValue::Text(conduit_fields.0.clone())),
            (COND_TO_ID, DialogValue::Text(conduit_fields.1.clone())),
            (COND_LEVEL_ID, DialogValue::Text(conduit_fields.2.clone())),
            (COND_LENGTH_ID, DialogValue::Number(conduit_fields.3)),
            (
                COND_MATERIAL_ID,
                DialogValue::Text(conduit_fields.4.clone()),
            ),
            (
                COND_CIRCUITS_ID,
                DialogValue::Text(conduit_fields.5.clone()),
            ),
        ]),
    );
    values.insert(
        SYMBOLS_SECTION.into(),
        field_values(vec![(
            SYMBOL_NOTE_ID,
            DialogValue::Text(symbol_note(project, symbol_role())),
        )]),
    );
    values.insert(
        POINTS_SECTION.into(),
        field_values(vec![(
            POINT_CIRCUIT_ID,
            DialogValue::ChoiceOptions {
                options: point_options.clone(),
                selected_index: point_selected,
            },
        )]),
    );
    values.insert(
        CALC_SECTION.into(),
        field_values(vec![
            (
                CALC_TABLE_ID,
                DialogValue::Table(calculation_table_rows(project)),
            ),
            (CALC_NOTE_ID, DialogValue::Text(calculation_note(project))),
            (EXPORT_FILE_ID, DialogValue::FilePath(export_path)),
        ]),
    );
    values.insert(
        FINDINGS_SECTION.into(),
        field_values(vec![
            (
                FINDINGS_TABLE_ID,
                DialogValue::Table(finding_table_rows(&findings)),
            ),
            (
                FINDINGS_NOTE_ID,
                DialogValue::Text(checks::summary(&findings)),
            ),
            (
                FINDING_SELECT_ID,
                DialogValue::ChoiceOptions {
                    options: finding_list,
                    selected_index: 0,
                },
            ),
        ]),
    );
    update_panel_values(host, values);
}

fn sync_all_forms(host: &mut dyn HostApi, project: &ElectricalProject) {
    let preferred = {
        let draft = draft();
        if draft.circuit_select.is_empty() {
            None
        } else {
            Some(draft.circuit_select.clone())
        }
    };
    let (options, selected) = circuit_choice_options(project, preferred.as_deref());
    let (conduit_options, conduit_selected, conduit_fields) = {
        let preferred_conduit = {
            let draft = draft();
            if draft.cond_select.is_empty() {
                None
            } else {
                Some(draft.cond_select.clone())
            }
        };
        conduit_choice_options(project, preferred_conduit.as_deref())
    };
    let (point_options, point_selected) = {
        let preferred_point = {
            let draft = draft();
            if draft.point_circuit.is_empty() {
                None
            } else {
                Some(draft.point_circuit.clone())
            }
        };
        circuit_choice_options(project, preferred_point.as_deref())
    };
    let (board_options, board_selected) = {
        let preferred_board = {
            let draft = draft();
            if draft.board_select.is_empty() {
                None
            } else {
                Some(draft.board_select.clone())
            }
        };
        board_choice_options(project, preferred_board.as_deref())
    };
    let (circuit_boards, circuit_board_selected) = {
        let preferred_board = {
            let draft = draft();
            if draft.c_board.is_empty() {
                None
            } else {
                Some(draft.c_board.clone())
            }
        };
        circuit_board_options(project, preferred_board.as_deref())
    };
    let suggested_name = if project.project_name.trim().is_empty() {
        suggested_project_name(host).unwrap_or_default()
    } else {
        project.project_name.clone()
    };
    let export_path = default_export_path(host);
    let findings = checks::run(project);
    let (finding_list, _) = finding_options(&findings);
    {
        let mut draft = draft();
        draft.project_name = suggested_name.clone();
        draft.project_voltage = project.default_voltage_v.unwrap_or(0.0);
        draft.project_system = if project.system == SystemType::Trifasico {
            1
        } else {
            0
        };
        draft.project_frequency = if project.frequency_hz.round() as i64 == 50 {
            1
        } else {
            0
        };
        draft.project_temp = project.ambient_temperature_c;
        draft.project_utility = project.utility.clone();
        draft.project_standard = project.standard.clone();
        draft.circuit_select = options.get(selected).cloned().unwrap_or_default();
        draft.point_circuit = point_options
            .get(point_selected)
            .cloned()
            .unwrap_or_default();
        draft.board_select = board_options
            .get(board_selected)
            .cloned()
            .unwrap_or_default();
        draft.c_board = circuit_boards
            .get(circuit_board_selected)
            .cloned()
            .unwrap_or_default();
        draft.export_file = export_path.clone();
        let previous = draft.cond_select.clone();
        draft.cond_select = conduit_options
            .get(conduit_selected)
            .cloned()
            .unwrap_or_default();
        if previous != draft.cond_select || draft.cond_from.is_empty() {
            draft.cond_from = conduit_fields.0.clone();
            draft.cond_to = conduit_fields.1.clone();
            draft.cond_level = conduit_fields.2.clone();
            draft.cond_length = conduit_fields.3;
            draft.cond_material = conduit_fields.4.clone();
            draft.cond_circuits = conduit_fields.5.clone();
        }
    }

    let mut values: HashMap<String, DialogValue> = HashMap::new();
    values.insert(
        PROJECT_SECTION.into(),
        field_values(vec![
            (PROJECT_NAME_ID, DialogValue::Text(suggested_name)),
            (
                PROJECT_VOLTAGE_ID,
                DialogValue::Number(project.default_voltage_v.unwrap_or(0.0)),
            ),
            (
                PROJECT_SYSTEM_ID,
                DialogValue::Choice {
                    index: if project.system == SystemType::Trifasico {
                        1
                    } else {
                        0
                    },
                    text: if project.system == SystemType::Trifasico {
                        SYSTEM_OPTIONS[1]
                    } else {
                        SYSTEM_OPTIONS[0]
                    }
                    .to_string(),
                },
            ),
            (
                PROJECT_FREQUENCY_ID,
                DialogValue::Choice {
                    index: if project.frequency_hz.round() as i64 == 50 {
                        1
                    } else {
                        0
                    },
                    text: if project.frequency_hz.round() as i64 == 50 {
                        "50".to_string()
                    } else {
                        "60".to_string()
                    },
                },
            ),
            (
                PROJECT_TEMP_ID,
                DialogValue::Number(project.ambient_temperature_c),
            ),
            (
                PROJECT_UTILITY_ID,
                DialogValue::Text(project.utility.clone()),
            ),
            (
                PROJECT_STANDARD_ID,
                DialogValue::Text(project.standard.clone()),
            ),
        ]),
    );
    values.insert(
        BOARDS_SECTION.into(),
        field_values(vec![
            (
                BOARD_SELECT_ID,
                DialogValue::ChoiceOptions {
                    options: board_options.clone(),
                    selected_index: board_selected,
                },
            ),
            (
                BOARDS_TABLE_ID,
                DialogValue::Table(board_table_rows(project)),
            ),
        ]),
    );
    values.insert(
        CIRCUITS_SECTION.into(),
        field_values(vec![(
            CIRCUIT_SELECT_ID,
            DialogValue::ChoiceOptions {
                options: options.clone(),
                selected_index: selected,
            },
        )]),
    );
    values.insert(
        CONDUITS_SECTION.into(),
        field_values(vec![
            (
                COND_SELECT_ID,
                DialogValue::ChoiceOptions {
                    options: conduit_options.clone(),
                    selected_index: conduit_selected,
                },
            ),
            (COND_FROM_ID, DialogValue::Text(conduit_fields.0.clone())),
            (COND_TO_ID, DialogValue::Text(conduit_fields.1.clone())),
            (COND_LEVEL_ID, DialogValue::Text(conduit_fields.2.clone())),
            (COND_LENGTH_ID, DialogValue::Number(conduit_fields.3)),
            (
                COND_MATERIAL_ID,
                DialogValue::Text(conduit_fields.4.clone()),
            ),
            (
                COND_CIRCUITS_ID,
                DialogValue::Text(conduit_fields.5.clone()),
            ),
        ]),
    );
    values.insert(
        SYMBOLS_SECTION.into(),
        field_values(vec![(
            SYMBOL_NOTE_ID,
            DialogValue::Text(symbol_note(project, symbol_role())),
        )]),
    );
    values.insert(
        POINTS_SECTION.into(),
        field_values(vec![(
            POINT_CIRCUIT_ID,
            DialogValue::ChoiceOptions {
                options: point_options.clone(),
                selected_index: point_selected,
            },
        )]),
    );
    values.insert(
        CALC_SECTION.into(),
        field_values(vec![(EXPORT_FILE_ID, DialogValue::FilePath(export_path))]),
    );
    values.insert(
        FINDINGS_SECTION.into(),
        field_values(vec![
            (
                FINDINGS_TABLE_ID,
                DialogValue::Table(finding_table_rows(&findings)),
            ),
            (
                FINDINGS_NOTE_ID,
                DialogValue::Text(checks::summary(&findings)),
            ),
            (
                FINDING_SELECT_ID,
                DialogValue::ChoiceOptions {
                    options: finding_list,
                    selected_index: 0,
                },
            ),
        ]),
    );
    if let Some(board) = project.boards.get(board_selected) {
        bind_board_form(board);
        values.insert(
            BOARDS_SECTION.into(),
            merge_fields(values.get(BOARDS_SECTION), board_form_values(board)),
        );
    }
    if let Some(circuit) = project.circuits.first() {
        values.insert(CIRCUIT_FORM_SECTION.into(), circuit_field_values(circuit));
        apply_circuit_to_draft(circuit);
        let circuit_boards = circuit_board_options(project, draft().c_board.as_str().into());
        let mut section = values.get(CIRCUIT_FORM_SECTION).cloned();
        section = Some(merge_fields(
            section.as_ref(),
            vec![(
                C_BOARD_ID,
                DialogValue::ChoiceOptions {
                    options: circuit_boards.0,
                    selected_index: circuit_boards.1,
                },
            )],
        ));
        values.insert(
            CIRCUIT_FORM_SECTION.into(),
            section.unwrap_or(DialogValue::Fields(HashMap::new())),
        );
    }
    update_panel_values(host, values);
}

fn merge_fields(existing: Option<&DialogValue>, extra: Vec<(&str, DialogValue)>) -> DialogValue {
    let mut map = match existing {
        Some(DialogValue::Fields(map)) => map.clone(),
        _ => HashMap::new(),
    };
    for (key, value) in extra {
        map.insert(key.to_string(), value);
    }
    DialogValue::Fields(map)
}

fn sync_project_fields(host: &mut dyn HostApi, project: &ElectricalProject) {
    let suggested_name = if project.project_name.trim().is_empty() {
        suggested_project_name(host).unwrap_or_default()
    } else {
        project.project_name.clone()
    };
    {
        let mut draft = draft();
        draft.project_name = suggested_name.clone();
        draft.project_voltage = project.default_voltage_v.unwrap_or(0.0);
        draft.project_system = if project.system == SystemType::Trifasico {
            1
        } else {
            0
        };
        draft.project_frequency = if project.frequency_hz.round() as i64 == 50 {
            1
        } else {
            0
        };
        draft.project_temp = project.ambient_temperature_c;
        draft.project_utility = project.utility.clone();
        draft.project_standard = project.standard.clone();
    }
    let value = project_field_values(host, project);
    let mut values: HashMap<String, DialogValue> = HashMap::new();
    values.insert(PROJECT_SECTION.into(), value);
    update_panel_values(host, values);
}

fn project_field_values(host: &dyn HostApi, project: &ElectricalProject) -> DialogValue {
    let name = if project.project_name.trim().is_empty() {
        suggested_project_name(host).unwrap_or_default()
    } else {
        project.project_name.clone()
    };
    field_values(vec![
        (PROJECT_NAME_ID, DialogValue::Text(name)),
        (
            PROJECT_VOLTAGE_ID,
            DialogValue::Number(project.default_voltage_v.unwrap_or(0.0)),
        ),
        (
            PROJECT_SYSTEM_ID,
            DialogValue::Choice {
                index: if project.system == SystemType::Trifasico {
                    1
                } else {
                    0
                },
                text: if project.system == SystemType::Trifasico {
                    SYSTEM_OPTIONS[1]
                } else {
                    SYSTEM_OPTIONS[0]
                }
                .to_string(),
            },
        ),
        (
            PROJECT_FREQUENCY_ID,
            DialogValue::Choice {
                index: if project.frequency_hz.round() as i64 == 50 {
                    1
                } else {
                    0
                },
                text: if project.frequency_hz.round() as i64 == 50 {
                    "50".to_string()
                } else {
                    "60".to_string()
                },
            },
        ),
        (
            PROJECT_TEMP_ID,
            DialogValue::Number(project.ambient_temperature_c),
        ),
        (
            PROJECT_UTILITY_ID,
            DialogValue::Text(project.utility.clone()),
        ),
        (
            PROJECT_STANDARD_ID,
            DialogValue::Text(project.standard.clone()),
        ),
    ])
}

fn circuit_field_values(circuit: &Circuit) -> DialogValue {
    let wiring = circuit.effective_wiring();
    field_values(vec![
        (C_NAME_ID, DialogValue::Text(circuit.name.clone())),
        (
            C_KIND_ID,
            DialogValue::Choice {
                index: circuit.kind.index(),
                text: circuit.kind.label().to_string(),
            },
        ),
        (C_LENGTH_ID, DialogValue::Number(circuit.length_m)),
        (
            C_METHOD_ID,
            DialogValue::Choice {
                index: method_index(circuit.method),
                text: METHOD_OPTIONS[method_index(circuit.method)].to_string(),
            },
        ),
        (
            C_INSULATION_ID,
            DialogValue::Choice {
                index: insulation_index(circuit.insulation),
                text: INSULATION_OPTIONS[insulation_index(circuit.insulation)].to_string(),
            },
        ),
        (
            C_GROUP_ID,
            DialogValue::Number(circuit.grouped_circuits as f64),
        ),
        (
            C_BREAKER_ID,
            DialogValue::Number(circuit.breaker_a.unwrap_or(0.0)),
        ),
        (
            C_PHASE_ID,
            DialogValue::Choice {
                index: circuit.phase.choice_index(),
                text: circuit.phase.label().to_string(),
            },
        ),
        (
            C_VOLTAGE_ID,
            DialogValue::Number(match circuit.voltage {
                CircuitVoltage::Override(value) => value,
                CircuitVoltage::ProjectDefault => 0.0,
            }),
        ),
        (C_HAS_DR_ID, DialogValue::Bool(circuit.has_dr)),
        (C_PHASES_ID, DialogValue::Number(f64::from(wiring.phases))),
        (C_NEUTRAL_ID, DialogValue::Bool(wiring.neutral)),
        (C_PE_ID, DialogValue::Bool(wiring.pe)),
        (C_RETURNS_ID, DialogValue::Number(f64::from(wiring.returns))),
        (
            C_TRAVELLERS_ID,
            DialogValue::Number(f64::from(wiring.travellers)),
        ),
        (C_RESERVE_ID, DialogValue::Number(wiring.reserve_pct)),
        (C_NOTES_ID, DialogValue::Text(circuit.notes.clone())),
    ])
}

fn apply_circuit_to_draft(circuit: &Circuit) {
    let wiring = circuit.effective_wiring();
    let mut draft = draft();
    draft.c_name = circuit.name.clone();
    draft.c_kind = circuit.kind.index();
    draft.c_length = circuit.length_m;
    draft.c_method = method_index(circuit.method);
    draft.c_insulation = insulation_index(circuit.insulation);
    draft.c_group = circuit.grouped_circuits as f64;
    draft.c_breaker = circuit.breaker_a.unwrap_or(0.0);
    draft.c_notes = circuit.notes.clone();
    draft.c_bound_id = circuit.id.clone();
    draft.c_board = circuit
        .board_id
        .clone()
        .unwrap_or_else(|| "(sem quadro)".to_string());
    draft.c_phase = circuit.phase.choice_index();
    draft.c_voltage = match circuit.voltage {
        CircuitVoltage::Override(value) => value,
        CircuitVoltage::ProjectDefault => 0.0,
    };
    draft.c_has_dr = circuit.has_dr;
    draft.c_phases = f64::from(wiring.phases);
    draft.c_neutral = wiring.neutral;
    draft.c_pe = wiring.pe;
    draft.c_returns = f64::from(wiring.returns);
    draft.c_travellers = f64::from(wiring.travellers);
    draft.c_reserve = wiring.reserve_pct;
}

fn set_circuit_form(host: &mut dyn HostApi, circuit: &Circuit) {
    apply_circuit_to_draft(circuit);
    let mut values: HashMap<String, DialogValue> = HashMap::new();
    values.insert(CIRCUIT_FORM_SECTION.into(), circuit_field_values(circuit));
    update_panel_values(host, values);
}

fn clear_circuit_form(host: &mut dyn HostApi) {
    {
        let mut draft = draft();
        draft.c_name = String::new();
        draft.c_length = 15.0;
        draft.c_group = 1.0;
        draft.c_breaker = 0.0;
        draft.c_notes = String::new();
        draft.c_phase = 0;
        draft.c_voltage = 0.0;
        draft.c_has_dr = false;
        draft.c_phases = 1.0;
        draft.c_neutral = true;
        draft.c_pe = true;
        draft.c_returns = 0.0;
        draft.c_travellers = 0.0;
        draft.c_reserve = 10.0;
        draft.c_bound_id.clear();
    }
    let mut values: HashMap<String, DialogValue> = HashMap::new();
    values.insert(
        CIRCUIT_FORM_SECTION.into(),
        field_values(vec![
            (C_NAME_ID, DialogValue::Text(String::new())),
            (C_LENGTH_ID, DialogValue::Number(15.0)),
            (C_GROUP_ID, DialogValue::Number(1.0)),
            (C_BREAKER_ID, DialogValue::Number(0.0)),
            (
                C_PHASE_ID,
                DialogValue::Choice {
                    index: 0,
                    text: "Auto".into(),
                },
            ),
            (C_VOLTAGE_ID, DialogValue::Number(0.0)),
            (C_HAS_DR_ID, DialogValue::Bool(false)),
            (C_PHASES_ID, DialogValue::Number(1.0)),
            (C_NEUTRAL_ID, DialogValue::Bool(true)),
            (C_PE_ID, DialogValue::Bool(true)),
            (C_RETURNS_ID, DialogValue::Number(0.0)),
            (C_TRAVELLERS_ID, DialogValue::Number(0.0)),
            (C_RESERVE_ID, DialogValue::Number(10.0)),
            (C_NOTES_ID, DialogValue::Text(String::new())),
        ]),
    );
    update_panel_values(host, values);
}

fn set_point_form(host: &mut dyn HostApi, project: &ElectricalProject, point: &ElectricalPoint) {
    let circuit_index = project
        .circuits
        .iter()
        .position(|circuit| circuit.id == point.circuit_id)
        .unwrap_or(0);
    {
        let mut draft = draft();
        draft.point_kind = point.kind.index();
        draft.point_power = point.power_w;
        draft.point_fp = point.power_factor;
        draft.point_desc = point.description.clone();
        draft.point_circuit = point.circuit_id.clone();
        draft.point_wet = point.wet_area;
    }
    let mut values: HashMap<String, DialogValue> = HashMap::new();
    values.insert(
        POINTS_SECTION.into(),
        field_values(vec![
            (
                POINT_KIND_ID,
                DialogValue::Choice {
                    index: point.kind.index(),
                    text: point.kind.label().to_string(),
                },
            ),
            (POINT_POWER_ID, DialogValue::Number(point.power_w)),
            (POINT_FP_ID, DialogValue::Number(point.power_factor)),
            (POINT_DESC_ID, DialogValue::Text(point.description.clone())),
            (POINT_WET_ID, DialogValue::Bool(point.wet_area)),
            (
                POINT_CIRCUIT_ID,
                DialogValue::Choice {
                    index: circuit_index,
                    text: point.circuit_id.clone(),
                },
            ),
        ]),
    );
    update_panel_values(host, values);
}

fn update_panel_values(host: &mut dyn HostApi, values: HashMap<String, DialogValue>) {
    let _ = host.update_panel_for_plugin(MANIFEST.id, PANEL_ID, values);
}

fn field_values(items: Vec<(&str, DialogValue)>) -> DialogValue {
    DialogValue::Fields(
        items
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn status_text(project: &ElectricalProject) -> String {
    let mut text = format!(
        "{} — {}",
        project.headline(),
        if project.project_name.trim().is_empty() {
            "projeto sem nome"
        } else {
            project.project_name.trim()
        }
    );
    let findings = checks::run(project);
    let errors = checks::count_by_severity(&findings, Severity::Error);
    let warnings = checks::count_by_severity(&findings, Severity::Warning);
    if !findings.is_empty() {
        text.push_str(&format!(" · {errors} erro(s) · {warnings} aviso(s)"));
    }
    text
}

fn selection_text(host: &dyn HostApi, project: &ElectricalProject) -> String {
    let handles = host.selection();
    if handles.is_empty() {
        return "Seleção vazia. Selecione entidades no desenho para vincular ou inspecionar."
            .into();
    }
    let linked = handles
        .iter()
        .filter(|handle| project.point_by_handle(handle.value()).is_some())
        .count();
    if handles.len() == 1 {
        if let Some(point) = project.point_by_handle(handles[0].value()) {
            let circuit = project
                .find_circuit(&point.circuit_id)
                .map(|circuit| circuit.id.as_str())
                .unwrap_or("?");
            return format!(
                "Seleção: 1 entidade · {} · {} · {:.0} W · {} (ponto {})",
                point.kind.label(),
                circuit,
                point.power_w,
                point.description,
                short_uuid(&point.uuid)
            );
        }
    }
    format!(
        "Seleção: {} entidade(s) · {linked} vinculada(s) · {} livre(s).",
        handles.len(),
        handles.len().saturating_sub(linked)
    )
}

/// Campos editáveis de um trecho: origem, destino, nível, comprimento,
/// material e circuitos.
type ConduitFields = (String, String, String, f64, String, String);

/// Opções do seletor de trechos + campos do trecho escolhido.
fn conduit_choice_options(
    project: &ElectricalProject,
    preferred: Option<&str>,
) -> (Vec<String>, usize, ConduitFields) {
    let mut options = vec!["(nenhum trecho)".to_string()];
    for run in &project.conduits {
        options.push(format!(
            "{} · {}→{} · {:.1} m",
            run.id,
            if run.from.is_empty() { "?" } else { &run.from },
            if run.to.is_empty() { "?" } else { &run.to },
            run.length_m
        ));
    }
    let preferred_id = preferred
        .map(|text| text.split_whitespace().next().unwrap_or("").to_string())
        .unwrap_or_default();
    let selected = project
        .conduits
        .iter()
        .position(|run| run.id == preferred_id)
        .map(|index| index + 1)
        .unwrap_or(0);
    let fields = project
        .conduits
        .get(selected.saturating_sub(1))
        .filter(|_| selected > 0)
        .map(|run| {
            (
                run.from.clone(),
                run.to.clone(),
                run.level.clone(),
                run.length_m,
                if run.material.is_empty() {
                    "PVC".to_string()
                } else {
                    run.material.clone()
                },
                run.circuits.join(", "),
            )
        })
        .unwrap_or_else(|| {
            (
                String::new(),
                String::new(),
                String::new(),
                0.0,
                "PVC".to_string(),
                String::new(),
            )
        });
    (options, selected, fields)
}

fn symbol_role() -> &'static str {
    SYMBOL_ROLES[(draft().symbol_role).min(SYMBOL_ROLES.len() - 1)]
}

fn symbol_note(project: &ElectricalProject, role: &str) -> String {
    let label = SYMBOL_ROLE_LABELS[SYMBOL_ROLES
        .iter()
        .position(|item| *item == role)
        .unwrap_or(0)];
    match project.symbols.get(role) {
        Some(block) => format!("Símbolo de {label}: bloco '{block}'."),
        None => format!("Símbolo de {label}: biblioteca vetorial interna (selecione um bloco e defina para usar o do escritório)."),
    }
}

fn circuit_choice_options(
    project: &ElectricalProject,
    preferred: Option<&str>,
) -> (Vec<String>, usize) {
    if project.circuits.is_empty() {
        return (vec!["(crie um circuito)".to_string()], 0);
    }
    let options: Vec<String> = project
        .circuits
        .iter()
        .map(|circuit| {
            format!(
                "{} — {} ({} pts)",
                circuit.id,
                circuit.name,
                project.points_of(&circuit.id).len()
            )
        })
        .collect();
    let selected = preferred
        .and_then(|wanted| {
            let wanted = circuit_id_from_text(wanted);
            project
                .circuits
                .iter()
                .position(|circuit| circuit.id == wanted)
        })
        .unwrap_or(0);
    (options, selected)
}

fn circuit_table_rows(project: &ElectricalProject) -> Vec<Vec<String>> {
    project
        .circuits
        .iter()
        .map(|circuit| {
            let points = project.points_of(&circuit.id);
            let power: f64 = points.iter().map(|point| point.power_w).sum();
            vec![
                circuit.id.clone(),
                circuit.name.clone(),
                circuit.kind.label().to_string(),
                points.len().to_string(),
                format!("{power:.0}"),
                format!("{:.1}", circuit.length_m),
            ]
        })
        .collect()
}

fn calculation_table_rows(project: &ElectricalProject) -> Vec<Vec<String>> {
    project
        .circuits
        .iter()
        .map(|circuit| {
            let points = project.points_of(&circuit.id).len();
            match project.calc_for(&circuit.id) {
                Some(calc) => vec![
                    circuit.id.clone(),
                    points.to_string(),
                    format!("{:.0}", calc.demand_w),
                    format!("{:.1}", calc.current_a),
                    if calc.breaker_a > 0.0 {
                        format!("{:.0} A", calc.breaker_a)
                    } else {
                        "—".into()
                    },
                    if calc.section_mm2 > 0.0 {
                        format!("{:.1} mm²", calc.section_mm2)
                    } else {
                        "—".into()
                    },
                    format!("{:.1}", calc.voltage_drop_pct),
                    calc.status_label().to_string(),
                ],
                None => vec![
                    circuit.id.clone(),
                    points.to_string(),
                    format!(
                        "{:.0}",
                        project
                            .points_of(&circuit.id)
                            .iter()
                            .map(|point| point.power_w)
                            .sum::<f64>()
                    ),
                    "—".into(),
                    "—".into(),
                    "—".into(),
                    "—".into(),
                    "PENDENTE".into(),
                ],
            }
        })
        .collect()
}

fn calculation_note(project: &ElectricalProject) -> String {
    if project.calcs.is_empty() {
        return "Nenhum cálculo executado. Configure o projeto, crie circuitos e clique em Calcular.".into();
    }
    let mut note = if project.is_calculation_current() {
        format!(
            "Cálculo atualizado na revisão {} ({}).",
            project.revision, project.last_calculated_at
        )
    } else {
        format!(
            "Cálculo DESATUALIZADO: entradas na revisão {}, cálculo da revisão {}.",
            project.revision,
            project.calculated_revision.unwrap_or(0)
        )
    };
    let issues: Vec<String> = project
        .calcs
        .iter()
        .filter(|calc| !calc.message.is_empty())
        .map(|calc| format!("{}: {}", calc.circuit_id, calc.message))
        .collect();
    if !issues.is_empty() {
        note.push(' ');
        note.push_str(&issues.into_iter().take(3).collect::<Vec<_>>().join(" "));
    }
    note
}

// ---------------------------------------------------------------------------
// Leitura do painel
// ---------------------------------------------------------------------------

fn circuit_id_from_text(text: &str) -> String {
    text.split_whitespace()
        .next()
        .unwrap_or("")
        .trim_end_matches('—')
        .to_string()
}

fn selected_circuit_id(project: &ElectricalProject) -> Result<String, String> {
    if project.circuits.is_empty() {
        return Err("crie um circuito primeiro.".to_string());
    }
    let text = draft().circuit_select.clone();
    let candidate = circuit_id_from_text(&text);
    if project.find_circuit(&candidate).is_some() {
        return Ok(candidate);
    }
    Ok(project.circuits[0].id.clone())
}

struct CircuitForm {
    name: String,
    kind: CircuitKind,
    length_m: f64,
    method: InstallationMethod,
    insulation: Insulation,
    grouped_circuits: u8,
    breaker_a: Option<f64>,
    notes: String,
    board_id: Option<String>,
    phase: Phase,
    voltage: CircuitVoltage,
    has_dr: bool,
    wiring: Wiring,
}

fn read_circuit_form() -> CircuitForm {
    let draft = draft();
    let grouped = draft.c_group.round().clamp(1.0, 20.0) as u8;
    let board_id = {
        let candidate = circuit_id_from_text(&draft.c_board);
        if draft.c_board.starts_with('(') || candidate.is_empty() {
            None
        } else {
            Some(candidate)
        }
    };
    CircuitForm {
        name: draft.c_name.clone(),
        kind: CircuitKind::from_index(draft.c_kind),
        length_m: draft.c_length,
        method: method_from_index(draft.c_method),
        insulation: insulation_from_index(draft.c_insulation),
        grouped_circuits: grouped,
        breaker_a: if draft.c_breaker > 0.0 {
            Some(draft.c_breaker)
        } else {
            None
        },
        notes: draft.c_notes.clone(),
        board_id,
        phase: Phase::from_choice_index(draft.c_phase),
        voltage: if draft.c_voltage > 0.0 {
            CircuitVoltage::Override(draft.c_voltage)
        } else {
            CircuitVoltage::ProjectDefault
        },
        has_dr: draft.c_has_dr,
        wiring: Wiring {
            phases: draft.c_phases.round().clamp(1.0, 3.0) as u8,
            neutral: draft.c_neutral,
            pe: draft.c_pe,
            returns: draft.c_returns.round().clamp(0.0, 12.0) as u8,
            travellers: draft.c_travellers.round().clamp(0.0, 12.0) as u8,
            reserve_pct: draft.c_reserve.clamp(0.0, 50.0),
        },
    }
}

fn method_index(method: InstallationMethod) -> usize {
    match method {
        InstallationMethod::A1 => 0,
        InstallationMethod::A2 => 1,
        InstallationMethod::B1 => 2,
        InstallationMethod::B2 => 3,
        InstallationMethod::C => 4,
        InstallationMethod::D => 5,
    }
}

fn method_from_index(index: usize) -> InstallationMethod {
    match index {
        0 => InstallationMethod::A1,
        1 => InstallationMethod::A2,
        2 => InstallationMethod::B1,
        3 => InstallationMethod::B2,
        4 => InstallationMethod::C,
        _ => InstallationMethod::D,
    }
}

fn insulation_index(insulation: Insulation) -> usize {
    match insulation {
        Insulation::Pvc => 0,
        Insulation::Epr => 1,
        Insulation::Xlpe => 2,
    }
}

fn insulation_from_index(index: usize) -> Insulation {
    match index {
        1 => Insulation::Epr,
        2 => Insulation::Xlpe,
        _ => Insulation::Pvc,
    }
}

pub(crate) fn unique_selection(host: &dyn HostApi) -> Vec<Handle> {
    let mut handles = Vec::new();
    for handle in host.selection() {
        if !handle.is_null() && !handles.contains(&handle) {
            handles.push(handle);
        }
    }
    handles
}

// ---------------------------------------------------------------------------
// XDATA das entidades
// ---------------------------------------------------------------------------

pub(crate) fn point_record(point: &ElectricalPoint) -> ExtendedDataRecord {
    let fields = [
        "2".to_string(),
        point.uuid.clone(),
        point.circuit_id.clone(),
        point.kind.code().to_string(),
        format!("{:.2}", point.power_w),
        format!("{:.3}", point.power_factor),
        point.description.clone(),
    ];
    let mut record = ExtendedDataRecord::new(APP_ID);
    for field in fields {
        record.add_value(XDataValue::String(field));
    }
    record
}

pub(crate) fn read_entity_uuid(host: &dyn HostApi, handle: Handle) -> Option<String> {
    let record = host.read_record(handle, APP_ID)?;
    let values: Vec<&str> = record
        .values
        .iter()
        .filter_map(|value| match value {
            XDataValue::String(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let candidate = values.get(1).copied()?;
    Uuid::parse_str(candidate).ok().map(|uuid| uuid.to_string())
}

// ---------------------------------------------------------------------------
// Relatórios
// ---------------------------------------------------------------------------

fn default_export_path(host: &dyn HostApi) -> String {
    let base = host
        .document_path(host.tab_id())
        .and_then(|path| {
            path.parent()
                .map(|parent| parent.join(format!("{}-eletrico.csv", file_stem(&path))))
        })
        .unwrap_or_else(|| PathBuf::from("eletrico.csv"));
    base.display().to_string()
}

fn suggested_project_name(host: &dyn HostApi) -> Option<String> {
    host.document_path(host.tab_id())
        .map(|path| file_stem(&path))
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("desenho")
        .to_string()
}

pub(crate) fn write_reports(
    host: &dyn HostApi,
    project: &ElectricalProject,
    requested: &str,
) -> Result<Vec<PathBuf>, String> {
    let mut base = if requested.trim().is_empty() {
        PathBuf::from(default_export_path(host))
    } else {
        PathBuf::from(requested.trim())
    };
    if base.extension().and_then(|ext| ext.to_str()) != Some("csv") {
        base.set_extension("csv");
    }
    let parent = base
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    if !parent.is_dir() {
        return Err(format!("a pasta {} não existe.", parent.display()));
    }
    let stem = file_stem(&base);
    let summary_path = parent.join(format!("{stem}.csv"));
    let points_path = parent.join(format!("{stem}-pontos.csv"));
    let quantities_path = parent.join(format!("{stem}-quantitativos.csv"));
    let report_path = parent.join(format!("{stem}.md"));

    std::fs::write(&summary_path, report::summary_csv(project))
        .map_err(|error| format!("falha ao gravar {}: {error}", summary_path.display()))?;
    std::fs::write(&points_path, report::points_csv(project))
        .map_err(|error| format!("falha ao gravar {}: {error}", points_path.display()))?;
    std::fs::write(&quantities_path, report::quantities_csv(project))
        .map_err(|error| format!("falha ao gravar {}: {error}", quantities_path.display()))?;
    std::fs::write(&report_path, report::markdown_report(project))
        .map_err(|error| format!("falha ao gravar {}: {error}", report_path.display()))?;
    Ok(vec![
        summary_path,
        points_path,
        quantities_path,
        report_path,
    ])
}

export_plugin!(ElectricalPlugin);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_has_unique_control_ids() {
        let mut ids = std::collections::HashSet::new();
        fn walk(controls: &[DialogControl], ids: &mut std::collections::HashSet<String>) {
            for control in controls {
                if let Some(id) = control.id() {
                    assert!(ids.insert(id.to_string()), "id duplicado: {id}");
                }
                match control {
                    DialogControl::Fields { controls, .. }
                    | DialogControl::Row { controls, .. }
                    | DialogControl::Column { controls, .. } => walk(controls, ids),
                    _ => {}
                }
            }
        }
        walk(&panel_def().controls, &mut ids);
    }

    #[test]
    fn panel_registers_current_api() {
        assert_eq!(
            MANIFEST.api_version.major,
            ocs_plugin_api::manifest::API_VERSION
        );
        assert_eq!(panel_def().command.as_deref(), Some(CMD_PANEL));
    }

    #[test]
    fn panel_draft_tracks_text_number_and_choice() {
        let mut draft = PanelDraft::default();
        draft.apply(
            PROJECT_NAME_ID,
            &DialogValue::Text("Obra teste".to_string()),
        );
        draft.apply(PROJECT_VOLTAGE_ID, &DialogValue::Number(220.0));
        draft.apply(
            CIRCUIT_SELECT_ID,
            &DialogValue::ChoiceOptions {
                options: vec!["C1 — Iluminação".to_string()],
                selected_index: 0,
            },
        );
        draft.apply(
            POINT_CIRCUIT_ID,
            &DialogValue::Choice {
                index: 0,
                text: "C2 — TUG".to_string(),
            },
        );
        assert_eq!(draft.project_name, "Obra teste");
        assert_eq!(draft.project_voltage, 220.0);
        assert_eq!(draft.circuit_select, "C1 — Iluminação");
        assert_eq!(draft.point_circuit, "C2 — TUG");
    }

    #[test]
    fn circuit_id_parsing_uses_first_token() {
        assert_eq!(circuit_id_from_text("C12 — Tomadas (3 pts)"), "C12");
        assert_eq!(circuit_id_from_text("(crie um circuito)"), "(crie");
    }

    #[test]
    fn board_id_parsing_uses_first_token() {
        assert_eq!(board_id_from_text("QD1 — Quadro 1 (2 circ.)"), "QD1");
        assert_eq!(board_id_from_text("(sem quadro)"), "(sem");
    }
}
