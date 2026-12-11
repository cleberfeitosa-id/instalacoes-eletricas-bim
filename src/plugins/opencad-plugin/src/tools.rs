//! Ferramentas do plugin para clientes de IA, MCP e CI (API v25 do host).
//!
//! Cada ferramenta é uma operação tipada sobre o projeto elétrico: recebe um
//! objeto JSON, trabalha sobre o XRecord do desenho e devolve JSON. O host
//! valida os argumentos contra o `input_schema` declarado e envolve a chamada
//! inteira em um único passo de undo.
//!
//! Nada aqui depende do painel dockável: as mesmas operações que o usuário
//! faz na GUI podem ser compostas sem interface gráfica (documento novo →
//! quadro → circuitos → pontos → cálculo → verificação → diagrama → relatório).

use std::collections::HashMap;

use document::EntityType;
use ocs_plugin_api::host::{Handle, HostApi, PluginTool};
use serde_json::{json, Map, Value};

use crate::checks::{self, Finding, Severity};
use crate::drafting;
use crate::electrical_model::{
    validate_board_inputs, validate_circuit_inputs, validate_point_inputs, validate_project_inputs,
    validate_wiring, Board, Circuit, CircuitKind, CircuitVoltage, ConduitRun, DpsKind, DpsSpec,
    DrSpec, ElectricalPoint, ElectricalProject, Phase, PointKind, SwitchMode, SwitchSpec, Wiring,
    APP_ID, SCHEMA_VERSION,
};
use crate::{
    ensure_layer, load_project, point_record, read_entity_uuid, save_project, write_reports,
};
use electric_calculation::{InstallationMethod, Insulation, SystemType};

// ---------------------------------------------------------------------------
// Definições
// ---------------------------------------------------------------------------

/// Uma ferramenta declarada ao host, com o schema JSON dos argumentos.
fn tool(name: &str, description: &str, schema: Value) -> PluginTool {
    PluginTool {
        name: name.to_string(),
        description: description.to_string(),
        input_schema: serde_json::to_string(&schema).unwrap_or_else(|_| "{}".to_string()),
    }
}

fn object_schema(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

/// Todas as ferramentas do plugin.
pub fn definitions() -> Vec<PluginTool> {
    let handle_list = json!({
        "type": "array",
        "items": {"type": ["integer", "string"]},
        "description": "Handles das entidades: número (decimal) ou texto hexadecimal, como o host exibe.",
    });
    vec![
        tool(
            "project_get",
            "Lê o projeto elétrico do desenho ativo: configuração, quadros, circuitos, pontos, trechos, cálculo e resumo. Use como primeiro passo para saber o estado.",
            object_schema(json!({}), &[]),
        ),
        tool(
            "project_set",
            "Configura o projeto (nome, tensão padrão, sistema, frequência, temperatura, concessionária, norma). Campos omitidos são preservados. Invalida o cálculo quando algo muda.",
            object_schema(
                json!({
                    "name": {"type": "string"},
                    "voltage_v": {"type": "number", "exclusiveMinimum": 0},
                    "system": {"type": "string", "enum": ["monofasico", "trifasico"]},
                    "frequency_hz": {"type": "number", "enum": [50, 60]},
                    "ambient_temperature_c": {"type": "number"},
                    "utility": {"type": "string"},
                    "standard": {"type": "string"},
                    "conduit_layers": {"type": "array", "items": {"type": "string"}},
                }),
                &[],
            ),
        ),
        tool(
            "board_upsert",
            "Cria ou atualiza um quadro de distribuição (QD1...) com hierarquia, fases, disjuntor geral e DPS declarado. Sem `id`, cria com o próximo código livre.",
            object_schema(
                json!({
                    "id": {"type": "string"},
                    "name": {"type": "string"},
                    "parent_id": {"type": ["string", "null"]},
                    "phases": {"type": "integer", "minimum": 0, "maximum": 3},
                    "voltage_v": {"type": ["number", "null"], "exclusiveMinimum": 0},
                    "main_breaker_a": {"type": ["number", "null"], "exclusiveMinimum": 0},
                    "dps": {
                        "type": "object",
                        "properties": {
                            "kind": {"type": "string", "enum": ["none", "type2", "type3"]},
                            "in_ka": {"type": "number", "minimum": 0},
                            "up_kv": {"type": "number", "minimum": 0},
                            "poles": {"type": "integer", "minimum": 0, "maximum": 4},
                        },
                        "additionalProperties": false,
                    },
                    "notes": {"type": "string"},
                }),
                &[],
            ),
        ),
        tool(
            "circuit_upsert",
            "Cria ou atualiza um circuito: tipo, quadro, fase, tensão, comprimento, método de instalação, isolação, agrupamento, disjuntor, DR (sensibilidade/polos/corrente), comutação (simples/three-way/four-way) e composição de condutores. Invalida o cálculo.",
            object_schema(
                json!({
                    "id": {"type": "string"},
                    "name": {"type": "string"},
                    "kind": {"type": "string", "enum": ["iluminacao", "tug", "tue", "comando", "outro"]},
                    "board_id": {"type": ["string", "null"]},
                    "phase": {"type": "string", "enum": ["auto", "r", "s", "t"]},
                    "voltage_v": {"type": ["number", "null"], "exclusiveMinimum": 0},
                    "length_m": {"type": "number", "exclusiveMinimum": 0},
                    "method": {"type": "string", "enum": ["A1", "A2", "B1", "B2", "C", "D"]},
                    "insulation": {"type": "string", "enum": ["pvc", "epr", "xlpe"]},
                    "grouped_circuits": {"type": "integer", "minimum": 1, "maximum": 6},
                    "breaker_a": {"type": ["number", "null"], "exclusiveMinimum": 0},
                    "demand_factor": {"type": ["number", "null"], "minimum": 0, "maximum": 1},
                    "feeds_board_id": {"type": ["string", "null"]},
                    "has_dr": {"type": "boolean"},
                    "dr": {
                        "type": "object",
                        "properties": {
                            "sensitivity_ma": {"type": "integer", "enum": [30, 100, 300, 500]},
                            "poles": {"type": "integer", "minimum": 0, "maximum": 4},
                            "rated_a": {"type": ["number", "null"], "exclusiveMinimum": 0},
                        },
                        "additionalProperties": false,
                    },
                    "switch": {
                        "type": "object",
                        "properties": {
                            "mode": {"type": "string", "enum": ["simples", "three_way", "four_way"]},
                            "points": {"type": "integer", "minimum": 0, "maximum": 12},
                        },
                        "additionalProperties": false,
                    },
                    "wiring": {
                        "type": "object",
                        "properties": {
                            "phases": {"type": "integer", "minimum": 1, "maximum": 3},
                            "neutral": {"type": "boolean"},
                            "pe": {"type": "boolean"},
                            "returns": {"type": "integer", "minimum": 0, "maximum": 12},
                            "travellers": {"type": "integer", "minimum": 0, "maximum": 12},
                            "reserve_pct": {"type": "number", "minimum": 0, "maximum": 100},
                        },
                        "additionalProperties": false,
                    },
                    "notes": {"type": "string"},
                }),
                &["length_m"],
            ),
        ),
        tool(
            "circuit_delete",
            "Exclui um circuito. Vínculos órfãos (entidade apagada, por exemplo depois de virar bloco) são limpos automaticamente; com pontos vivos, exige `force` para remover os vínculos antes.",
            object_schema(
                json!({
                    "id": {"type": "string"},
                    "force": {"type": "boolean", "description": "Remove os vínculos vivos do circuito antes de excluí-lo."},
                }),
                &["id"],
            ),
        ),
        tool(
            "point_assign",
            "Vincula entidades do desenho a um circuito como pontos elétricos (luminária, tomada, interruptor...), gravando XDATA e o modelo. Aceita handles explícitos ou a seleção atual.",
            object_schema(
                json!({
                    "circuit_id": {"type": "string"},
                    "kind": {"type": "string", "enum": ["luminaria", "tomada", "tomada_2pt", "tomada_2p", "interruptor", "tue", "equipamento"]},
                    "power_w": {"type": "number", "exclusiveMinimum": 0},
                    "power_factor": {"type": "number", "exclusiveMinimum": 0, "maximum": 1},
                    "description": {"type": "string"},
                    "wet_area": {"type": "boolean"},
                    "handles": handle_list,
                    "selection": {"type": "boolean"},
                    "require_block": {"type": "boolean", "description": "Recusa entidades que não sejam referências de bloco."},
                    "group": {"type": "boolean", "description": "Une todas as entidades da chamada num único ponto (símbolo explodido em linha+círculo+hatch)."},
                }),
                &["circuit_id"],
            ),
        ),
        tool(
            "point_clear",
            "Remove o vínculo elétrico (XDATA e modelo) das entidades indicadas ou da seleção atual.",
            object_schema(
                json!({
                    "handles": {
                        "type": "array",
                        "items": {"type": ["integer", "string"]},
                    },
                    "selection": {"type": "boolean"},
                }),
                &[],
            ),
        ),
        tool(
            "conduit_upsert",
            "Cria ou atualiza um trecho de eletroduto compartilhado entre circuitos. Aceita `handles` de linhas/polilinhas do desenho: o comprimento é medido da geometria quando `length_m` não é informado, e o trecho fica pronto para receber a indicação de condutores. Sem diâmetro declarado, sugere pela ocupação.",
            object_schema(
                json!({
                    "id": {"type": "string"},
                    "from": {"type": "string"},
                    "to": {"type": "string"},
                    "length_m": {"type": "number", "exclusiveMinimum": 0},
                    "circuits": {"type": "array", "items": {"type": "string"}},
                    "handles": {
                        "type": "array",
                        "items": {"type": ["integer", "string"]},
                        "description": "Linhas/polilinhas que representam o traçado do trecho.",
                    },
                    "level": {"type": "string", "description": "Nível de instalação: Baixa, Média, Alta, Teto, Piso..."},
                    "material": {"type": "string", "description": "Material do eletroduto: PVC, Aço, Corrugado..."},
                    "diameter_mm": {"type": ["number", "null"], "exclusiveMinimum": 0},
                    "bends": {"type": "integer", "minimum": 0, "maximum": 40, "description": "Curvas/caixas de passagem no trecho (verificação e quantitativo)."},
                    "notes": {"type": "string"},
                }),
                &[],
            ),
        ),
        tool(
            "conduit_mark",
            "Marca como eletroduto as linhas/polilinhas informadas (ou todas das camadas configuradas do projeto). Não pede origem/destino: o nível vem da camada, o comprimento da geometria e o circuito do `circuit_id` (opcional). Cria um trecho por entidade, reaproveitando os já marcados.",
            object_schema(
                json!({
                    "handles": {
                        "type": "array",
                        "items": {"type": ["integer", "string"]},
                        "description": "Traçados a marcar. Omitido: varre as camadas de eletroduto do projeto.",
                    },
                    "circuit_id": {"type": "string", "description": "Circuito que passa nos trechos (opcional)."},
                    "material": {"type": "string"},
                    "reset": {"type": "boolean", "description": "Reinicia a marcação: remove os trechos com geometria antes."},
                }),
                &[],
            ),
        ),
        tool(
            "conduit_tag",
            "Desenha/atualiza a indicação de condutores de cada trecho (circuito, fases, neutro, PE, retornos, viajantes e seção) sobre o meio do traçado associado, na camada ELEC-ELETRODUTOS.",
            object_schema(
                json!({
                    "conduit_id": {"type": "string", "description": "Omitido: etiqueta todos os trechos com geometria."},
                }),
                &[],
            ),
        ),
        tool(
            "symbols_set",
            "Define o bloco do desenho que representa um papel no projeto (luminaria, tomada, interruptor, tue, quadro, disjuntor, dr, dps). Sem `block`, volta à biblioteca vetorial interna. O nome do bloco precisa existir no desenho (use `plugins`/`blocks` para conferir).",
            object_schema(
                json!({
                    "role": {"type": "string", "enum": ["luminaria", "tomada", "interruptor", "tue", "quadro", "disjuntor", "dr", "dps"]},
                    "block": {"type": ["string", "null"]},
                }),
                &["role"],
            ),
        ),
        tool(
            "calculate",
            "Executa o dimensionamento de todos os circuitos (NBR 5410, tabelas 35/36/37) e grava o resultado no projeto. Retorna por circuito: demanda, corrente, seção, disjuntor, queda e situação.",
            object_schema(json!({}), &[]),
        ),
        tool(
            "verify",
            "Roda as regras de verificação (DIM, DR, DPS, CMD, CON, FASE...) e confere os vínculos XDATA ↔ desenho. Não altera o projeto.",
            object_schema(json!({}), &[]),
        ),
        tool(
            "report_export",
            "Exporta resumo CSV, pontos CSV, quantitativos CSV e memorial Markdown a partir de um caminho-base. Exige cálculo atualizado.",
            object_schema(
                json!({"path": {"type": "string", "description": "Caminho-base (sem extensão) ou pasta existente."}}),
                &["path"],
            ),
        ),
        tool(
            "tag_points",
            "Desenha/atualiza as etiquetas de circuito nos pontos vinculados, na camada ELEC-ETIQUETAS, substituindo as anteriores.",
            object_schema(json!({}), &[]),
        ),
        tool(
            "diagram_draw",
            "Desenha o unifilar ou multifilar de um quadro na origem informada (camada ELEC-UNIFILAR), sem interação. Substitui o diagrama anterior.",
            object_schema(
                json!({
                    "board_id": {"type": "string"},
                    "mode": {"type": "string", "enum": ["unifilar", "multifilar"]},
                    "origin": {
                        "type": "array",
                        "items": {"type": "number"},
                        "minItems": 2,
                        "maxItems": 3,
                    },
                }),
                &["board_id"],
            ),
        ),
        tool(
            "legend_draw",
            "Desenha a legenda do projeto (componentes, condutores por função com cor/traço, eletrodutos por nível e modelos de indicação) na origem, na camada ELEC-LEGENDA. Cria as camadas do padrão antes. Substitui a legenda anterior.",
            object_schema(
                json!({
                    "origin": {
                        "type": "array",
                        "items": {"type": "number"},
                        "minItems": 2,
                        "maxItems": 3,
                    },
                }),
                &[],
            ),
        ),
        tool(
            "layers_ensure",
            "Garante as camadas do padrão visual (EL-Fios, EL-Condutos por nível, símbolos e documentos derivados) com cor ACI e tipo de traço definidos. Idempotente; retorna a lista com cores/traços.",
            object_schema(json!({}), &[]),
        ),
        tool(
            "import_layers",
            "Classifica entidades existentes pela camada (nomes como LUMINARIA, TOMADA, INTERRUPTOR) e as vincula a um circuito, criando os pontos no modelo.",
            object_schema(
                json!({
                    "circuit_id": {"type": "string"},
                    "kind": {"type": "string", "enum": ["luminaria", "tomada", "tomada_2pt", "tomada_2p", "interruptor", "tue", "equipamento"]},
                    "power_w": {"type": "number", "exclusiveMinimum": 0},
                    "power_factor": {"type": "number", "exclusiveMinimum": 0, "maximum": 1},
                    "handles": {
                        "type": "array",
                        "items": {"type": ["integer", "string"]},
                    },
                    "dry_run": {"type": "boolean"},
                }),
                &["circuit_id"],
            ),
        ),
        tool(
            "export_json",
            "Devolve o projeto completo em JSON (e opcionalmente grava num arquivo), próprio para versionar, revisar ou reimportar.",
            object_schema(json!({"path": {"type": "string"}}), &[]),
        ),
        tool(
            "import_json",
            "Substitui o projeto do desenho por um JSON exportado (objeto `json` ou `path`). Valida quadros, circuitos e pontos antes de gravar.",
            object_schema(
                json!({
                    "json": {"type": "object"},
                    "path": {"type": "string"},
                }),
                &[],
            ),
        ),
    ]
}

// ---------------------------------------------------------------------------
// Despacho
// ---------------------------------------------------------------------------

/// Executa uma ferramenta e devolve o resultado em JSON (texto).
pub fn call(host: &mut dyn HostApi, name: &str, arguments: &str) -> Result<String, String> {
    let args = parse_args(arguments)?;
    let result = match name {
        "project_get" => project_get(host),
        "project_set" => project_set(host, &args),
        "board_upsert" => board_upsert(host, &args),
        "circuit_upsert" => circuit_upsert(host, &args),
        "circuit_delete" => circuit_delete(host, &args),
        "point_assign" => point_assign(host, &args),
        "point_clear" => point_clear(host, &args),
        "conduit_upsert" => conduit_upsert(host, &args),
        "conduit_mark" => conduit_mark(host, &args),
        "conduit_tag" => conduit_tag(host, &args),
        "symbols_set" => symbols_set(host, &args),
        "calculate" => calculate(host),
        "verify" => verify(host),
        "report_export" => report_export(host, &args),
        "tag_points" => tag_points(host),
        "diagram_draw" => diagram_draw(host, &args),
        "legend_draw" => legend_draw(host, &args),
        "layers_ensure" => layers_ensure(host),
        "import_layers" => import_layers(host, &args),
        "export_json" => export_json(host, &args),
        "import_json" => import_json(host, &args),
        other => Err(format!("ferramenta desconhecida '{other}'")),
    }?;
    Ok(result.to_string())
}

// ---------------------------------------------------------------------------
// Argumentos
// ---------------------------------------------------------------------------

fn parse_args(arguments: &str) -> Result<Map<String, Value>, String> {
    let text = arguments.trim();
    if text.is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err("os argumentos devem ser um objeto JSON".to_string()),
        Err(error) => Err(format!("argumentos JSON inválidos: {error}")),
    }
}

fn text_arg(args: &Map<String, Value>, key: &str) -> Result<Option<String>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.trim().to_string())),
        Some(other) => Err(format!("'{key}' deve ser texto (recebido {other})")),
    }
}

fn required_text(args: &Map<String, Value>, key: &str) -> Result<String, String> {
    match text_arg(args, key)? {
        Some(text) if !text.is_empty() => Ok(text),
        _ => Err(format!("informe '{key}'")),
    }
}

fn number_arg(args: &Map<String, Value>, key: &str) -> Result<Option<f64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => number
            .as_f64()
            .map(Some)
            .ok_or_else(|| format!("'{key}' não é um número finito")),
        Some(other) => Err(format!("'{key}' deve ser número (recebido {other})")),
    }
}

fn integer_arg(args: &Map<String, Value>, key: &str) -> Result<Option<i64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => number
            .as_i64()
            .map(Some)
            .ok_or_else(|| format!("'{key}' deve ser inteiro")),
        Some(other) => Err(format!("'{key}' deve ser inteiro (recebido {other})")),
    }
}

fn bool_arg(args: &Map<String, Value>, key: &str) -> Result<Option<bool>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(other) => Err(format!("'{key}' deve ser booleano (recebido {other})")),
    }
}

fn object_arg<'a>(
    args: &'a Map<String, Value>,
    key: &str,
) -> Result<Option<&'a Map<String, Value>>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(map)) => Ok(Some(map)),
        Some(other) => Err(format!("'{key}' deve ser um objeto (recebido {other})")),
    }
}

/// Aceita número (decimal) ou texto hexadecimal, como o host exibe os handles.
fn parse_handle(value: &Value) -> Result<Handle, String> {
    match value {
        Value::Number(number) => number
            .as_u64()
            .map(Handle::new)
            .ok_or_else(|| "handle numérico inválido".to_string()),
        Value::String(text) => {
            let trimmed = text
                .trim()
                .trim_start_matches("0x")
                .trim_start_matches("0X");
            u64::from_str_radix(trimmed, 16)
                .map(Handle::new)
                .map_err(|_| format!("handle hexadecimal inválido: '{text}'"))
        }
        other => Err(format!("handle inválido: {other}")),
    }
}

fn handles_arg(args: &Map<String, Value>, key: &str) -> Result<Option<Vec<Handle>>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) => {
            let mut handles = Vec::with_capacity(items.len());
            for item in items {
                let handle = parse_handle(item)?;
                if !handle.is_null() && !handles.contains(&handle) {
                    handles.push(handle);
                }
            }
            Ok(Some(handles))
        }
        Some(other) => Err(format!(
            "'{key}' deve ser uma lista de handles (recebido {other})"
        )),
    }
}

fn handle_list(
    host: &dyn HostApi,
    args: &Map<String, Value>,
    selection_default: bool,
) -> Result<Vec<Handle>, String> {
    if let Some(handles) = handles_arg(args, "handles")? {
        if !handles.is_empty() {
            return Ok(handles);
        }
    }
    let selection = bool_arg(args, "selection")?.unwrap_or(selection_default);
    if selection {
        let mut handles = Vec::new();
        for handle in host.selection() {
            if !handle.is_null() && !handles.contains(&handle) {
                handles.push(handle);
            }
        }
        return Ok(handles);
    }
    Ok(Vec::new())
}

// ---------------------------------------------------------------------------
// Conversões de domínio
// ---------------------------------------------------------------------------

fn circuit_kind(text: &str) -> Result<CircuitKind, String> {
    match text.trim().to_ascii_lowercase().as_str() {
        "iluminacao" | "iluminação" | "lighting" => Ok(CircuitKind::Iluminacao),
        "tug" | "tomada" => Ok(CircuitKind::Tug),
        "tue" | "forca" | "força" => Ok(CircuitKind::Tue),
        "comando" | "control" => Ok(CircuitKind::Comando),
        "outro" | "other" => Ok(CircuitKind::Outro),
        other => Err(format!(
            "tipo de circuito desconhecido '{other}' (use iluminacao, tug, tue, comando ou outro)"
        )),
    }
}

fn point_kind(text: &str) -> Result<PointKind, String> {
    let normalized = text.trim().to_ascii_lowercase();
    let code = match normalized.as_str() {
        "tomada" | "tug" => "tomada_2pt",
        other => other,
    };
    PointKind::from_code(code).ok_or_else(|| {
        format!(
            "tipo de ponto desconhecido '{text}' (use luminaria, tomada_2pt, tomada_2p, interruptor, tue ou equipamento)"
        )
    })
}

fn phase_value(text: &str) -> Result<Phase, String> {
    match text.trim().to_ascii_lowercase().as_str() {
        "auto" | "" => Ok(Phase::Auto),
        "r" | "a" | "l1" => Ok(Phase::R),
        "s" | "b" | "l2" => Ok(Phase::S),
        "t" | "c" | "l3" => Ok(Phase::T),
        other => Err(format!("fase desconhecida '{other}' (use auto, r, s ou t)")),
    }
}

fn installation_method(text: &str) -> Result<InstallationMethod, String> {
    match text.trim().to_ascii_uppercase().as_str() {
        "A1" => Ok(InstallationMethod::A1),
        "A2" => Ok(InstallationMethod::A2),
        "B1" => Ok(InstallationMethod::B1),
        "B2" => Ok(InstallationMethod::B2),
        "C" => Ok(InstallationMethod::C),
        "D" => Ok(InstallationMethod::D),
        other => Err(format!(
            "método de instalação desconhecido '{other}' (use A1, A2, B1, B2, C ou D)"
        )),
    }
}

fn insulation_value(text: &str) -> Result<Insulation, String> {
    match text.trim().to_ascii_lowercase().as_str() {
        "pvc" => Ok(Insulation::Pvc),
        "epr" => Ok(Insulation::Epr),
        "xlpe" => Ok(Insulation::Xlpe),
        other => Err(format!(
            "isolação desconhecida '{other}' (use pvc, epr ou xlpe)"
        )),
    }
}

fn dps_kind(text: &str) -> Result<DpsKind, String> {
    match text.trim().to_ascii_lowercase().as_str() {
        "none" | "sem" | "" => Ok(DpsKind::None),
        "type2" | "tipo2" | "tipo_2" => Ok(DpsKind::Type2),
        "type3" | "tipo3" | "tipo_3" => Ok(DpsKind::Type3),
        other => Err(format!(
            "tipo de DPS desconhecido '{other}' (use none, type2 ou type3)"
        )),
    }
}

fn switch_mode(text: &str) -> Result<SwitchMode, String> {
    match text.trim().to_ascii_lowercase().as_str() {
        "simples" | "simple" => Ok(SwitchMode::Simples),
        "three_way" | "three-way" | "3way" => Ok(SwitchMode::ThreeWay),
        "four_way" | "four-way" | "4way" => Ok(SwitchMode::FourWay),
        other => Err(format!(
            "comutação desconhecida '{other}' (use simples, three_way ou four_way)"
        )),
    }
}

fn round2(value: f64) -> f64 {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded == 0.0 {
        0.0
    } else {
        rounded
    }
}

// ---------------------------------------------------------------------------
// Leitura e configuração do projeto
// ---------------------------------------------------------------------------

fn summary(project: &ElectricalProject) -> Value {
    json!({
        "project_name": project.project_name,
        "voltage_v": project.default_voltage_v,
        "system": project.system,
        "frequency_hz": project.frequency_hz,
        "ambient_temperature_c": project.ambient_temperature_c,
        "utility": project.utility,
        "standard": project.standard,
        "revision": project.revision,
        "calculated_revision": project.calculated_revision,
        "calculation_current": project.is_calculation_current(),
        "boards": project.boards.len(),
        "circuits": project.circuits.len(),
        "points": project.points.len(),
        "conduits": project.conduits.len(),
        "installed_power_w": round2(project.installed_power_w()),
        "demand_w": round2(project.total_demand_w()),
    })
}

fn project_get(host: &mut dyn HostApi) -> Result<Value, String> {
    let project = load_project(host)?;
    Ok(json!({
        "summary": summary(&project),
        "project": serde_json::to_value(&project)
            .map_err(|error| format!("falha ao serializar o projeto: {error}"))?,
    }))
}

fn project_set(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let mut project = load_project(host)?;
    apply_project_args(&mut project, args)?;
    save_project(host, &project, "Configurar projeto elétrico")?;
    Ok(json!({"summary": summary(&project)}))
}

fn apply_project_args(
    project: &mut ElectricalProject,
    args: &Map<String, Value>,
) -> Result<(), String> {
    if let Some(name) = text_arg(args, "name")? {
        project.project_name = name;
    }
    if let Some(voltage) = number_arg(args, "voltage_v")? {
        project.default_voltage_v = Some(voltage);
    }
    if let Some(system) = text_arg(args, "system")? {
        project.system = match system.to_ascii_lowercase().as_str() {
            "monofasico" | "monofásico" | "mono" => SystemType::Monofasico,
            "trifasico" | "trifásico" | "tri" => SystemType::Trifasico,
            other => {
                return Err(format!(
                    "sistema desconhecido '{other}' (use monofasico ou trifasico)"
                ))
            }
        };
    }
    if let Some(frequency) = number_arg(args, "frequency_hz")? {
        project.frequency_hz = frequency;
    }
    if let Some(temperature) = number_arg(args, "ambient_temperature_c")? {
        project.ambient_temperature_c = temperature;
    }
    if let Some(utility) = text_arg(args, "utility")? {
        project.utility = utility;
    }
    if let Some(standard) = text_arg(args, "standard")? {
        project.standard = standard;
    }
    // Limites de queda por função (Builder: queda admissível por
    // Iluminação/Força/Alimentação). Null limpa (cai para o limite geral).
    for (key, slot) in [
        ("voltage_drop_limit_pct", &mut project.voltage_drop_limit_pct),
        (
            "drop_limit_iluminacao_pct",
            &mut project.drop_limit_iluminacao_pct,
        ),
        ("drop_limit_forca_pct", &mut project.drop_limit_forca_pct),
        (
            "drop_limit_alimentacao_pct",
            &mut project.drop_limit_alimentacao_pct,
        ),
    ] {
        match args.get(key) {
            None => {}
            Some(Value::Null) => *slot = None,
            Some(_) => {
                let value = number_arg(args, key)?.unwrap_or(0.0);
                if !value.is_finite() || value <= 0.0 || value > 20.0 {
                    return Err(format!("{key} deve estar entre 0 e 20 (%)."));
                }
                *slot = Some(value);
            }
        }
    }
    match args.get("max_point_length_m") {
        None => {}
        Some(Value::Null) => project.max_point_length_m = None,
        Some(_) => {
            let value = number_arg(args, "max_point_length_m")?.unwrap_or(90.0);
            if !value.is_finite() || value < 5.0 || value > 1000.0 {
                return Err("max_point_length_m deve estar entre 5 e 1000 (m).".to_string());
            }
            project.max_point_length_m = Some(value);
        }
    }
    if let Some(layers) = args.get("conduit_layers") {
        let Value::Array(items) = layers else {
            return Err("'conduit_layers' deve ser uma lista de padrões de camada".to_string());
        };
        let mut patterns = Vec::new();
        for item in items {
            let Value::String(text) = item else {
                return Err("cada item de 'conduit_layers' deve ser texto".to_string());
            };
            let text = text.trim();
            if !text.is_empty() && !patterns.contains(&text.to_string()) {
                patterns.push(text.to_string());
            }
        }
        if patterns.is_empty() {
            return Err("'conduit_layers' não pode ficar vazio".to_string());
        }
        project.conduit_layers = patterns;
    }
    validate_project_inputs(
        &project.project_name,
        project.default_voltage_v,
        project.ambient_temperature_c,
        project.frequency_hz,
    )?;
    project.touch();
    Ok(())
}

// ---------------------------------------------------------------------------
// Quadros
// ---------------------------------------------------------------------------

fn board_upsert(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let mut project = load_project(host)?;
    let (id, created) = apply_board_args(&mut project, args)?;
    save_project(host, &project, "Salvar quadro elétrico")?;
    Ok(json!({
        "board_id": id,
        "created": created,
        "summary": summary(&project),
    }))
}

fn apply_board_args(
    project: &mut ElectricalProject,
    args: &Map<String, Value>,
) -> Result<(String, bool), String> {
    let requested_id = text_arg(args, "id")?.filter(|id| !id.is_empty());
    let existing_id = requested_id
        .clone()
        .filter(|id| project.find_board(id).is_some());
    let id = match &requested_id {
        Some(id) => id.clone(),
        None => project.next_board_id(),
    };
    let created = existing_id.is_none();
    let mut board = match &existing_id {
        Some(id) => project
            .find_board(id)
            .cloned()
            .ok_or_else(|| format!("quadro {id} não encontrado"))?,
        None => Board::new(&id, &format!("Quadro de distribuição {id}")),
    };

    if let Some(name) = text_arg(args, "name")? {
        if !name.is_empty() {
            board.name = name;
        }
    }
    match args.get("parent_id") {
        None => {}
        Some(Value::Null) => board.parent_id = None,
        Some(_) => {
            let parent = text_arg(args, "parent_id")?.unwrap_or_default();
            board.parent_id = if parent.is_empty() {
                None
            } else {
                Some(parent)
            };
        }
    }
    if let Some(parent) = board.parent_id.as_deref() {
        if parent == id {
            return Err("um quadro não pode ser alimentado por si mesmo".to_string());
        }
        if project.find_board(parent).is_none() {
            return Err(format!(
                "o quadro de alimentação {parent} não existe; cadastre-o primeiro"
            ));
        }
        if is_descendant(project, parent, &id) {
            return Err(format!(
                "o quadro {parent} já é alimentado por {id}; a hierarquia ficaria circular"
            ));
        }
    }
    if let Some(phases) = integer_arg(args, "phases")? {
        if !(0..=3).contains(&phases) {
            return Err("fases do quadro devem ser 0 (auto), 1, 2 ou 3".to_string());
        }
        board.phases = phases as u8;
    }
    board.voltage = match number_arg(args, "voltage_v")? {
        Some(voltage) => CircuitVoltage::Override(voltage),
        None => {
            if args.contains_key("voltage_v") {
                CircuitVoltage::ProjectDefault
            } else {
                board.voltage
            }
        }
    };
    match args.get("main_breaker_a") {
        None => {}
        Some(Value::Null) => board.main_breaker_a = None,
        Some(_) => board.main_breaker_a = number_arg(args, "main_breaker_a")?,
    }
    if let Some(dps) = object_arg(args, "dps")? {
        board.dps = DpsSpec {
            kind: match dps.get("kind") {
                Some(Value::String(text)) => dps_kind(text)?,
                Some(other) => return Err(format!("'dps.kind' deve ser texto (recebido {other})")),
                None => DpsKind::None,
            },
            in_ka: match dps.get("in_ka") {
                Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0),
                _ => 0.0,
            },
            up_kv: match dps.get("up_kv") {
                Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0),
                _ => 0.0,
            },
            poles: match dps.get("poles") {
                Some(Value::Number(number)) => number.as_u64().unwrap_or(0) as u8,
                _ => 0,
            },
        };
        if board.dps.kind != DpsKind::None {
            if board.dps.in_ka < 0.0 || board.dps.up_kv < 0.0 {
                return Err("In e Up do DPS não podem ser negativos".to_string());
            }
            if !(0..=4).contains(&board.dps.poles) {
                return Err("polos do DPS devem ser 0 (auto), 1, 2, 3 ou 4".to_string());
            }
        }
    }
    if let Some(notes) = text_arg(args, "notes")? {
        board.notes = notes;
    }
    board.name = board.name.trim().to_string();
    validate_board_inputs(&board.name, board.phases, board.main_breaker_a)?;

    if created {
        project.boards.push(board);
    } else if let Some(slot) = project.find_board_mut(&id) {
        *slot = board;
    }
    project.touch();
    Ok((id, created))
}

fn is_descendant(project: &ElectricalProject, candidate: &str, ancestor: &str) -> bool {
    let mut cursor = candidate.to_string();
    let mut guard = 0usize;
    while guard < project.boards.len() + 1 {
        guard += 1;
        if cursor == ancestor {
            return true;
        }
        match project
            .find_board(&cursor)
            .and_then(|board| board.parent_id.clone())
        {
            Some(parent) => cursor = parent,
            None => return false,
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Circuitos
// ---------------------------------------------------------------------------

fn circuit_upsert(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let mut project = load_project(host)?;
    let (id, created) = apply_circuit_args(&mut project, args)?;
    save_project(host, &project, "Salvar circuito elétrico")?;
    Ok(json!({
        "circuit_id": id,
        "created": created,
        "calc": project.calc_for(&id).map(|calc| json!({
            "status": calc.status_label(),
            "message": calc.message,
        })),
        "summary": summary(&project),
    }))
}

fn apply_circuit_args(
    project: &mut ElectricalProject,
    args: &Map<String, Value>,
) -> Result<(String, bool), String> {
    let requested_id = text_arg(args, "id")?.filter(|id| !id.is_empty());
    let existing_id = requested_id
        .clone()
        .filter(|id| project.find_circuit(id).is_some());
    let id = match &requested_id {
        Some(id) => id.clone(),
        None => project.next_circuit_id(),
    };
    let created = existing_id.is_none();
    let mut circuit = match &existing_id {
        Some(id) => project
            .find_circuit(id)
            .cloned()
            .ok_or_else(|| format!("circuito {id} não encontrado"))?,
        None => Circuit {
            id: id.clone(),
            name: format!("Circuito {id}"),
            kind: CircuitKind::Iluminacao,
            board_id: project.boards.first().map(|board| board.id.clone()),
            phase: Phase::Auto,
            voltage: CircuitVoltage::ProjectDefault,
            length_m: 0.0,
            method: InstallationMethod::B1,
            insulation: Insulation::Pvc,
            grouped_circuits: 1,
            breaker_a: None,
            has_dr: false,
dr: None,
            demand_factor: None,
            feeds_board_id: None,
            switch: SwitchSpec::default(),
            notes: String::new(),
            wiring: None,
        },
    };

    if let Some(name) = text_arg(args, "name")? {
        if !name.is_empty() {
            circuit.name = name;
        }
    }
    if let Some(kind) = text_arg(args, "kind")? {
        circuit.kind = circuit_kind(&kind)?;
    }
    if args.contains_key("board_id") {
        circuit.board_id = match text_arg(args, "board_id")? {
            Some(board_id) if board_id.is_empty() => None,
            Some(board_id) => {
                if project.find_board(&board_id).is_none() {
                    return Err(format!(
                        "o quadro {board_id} não existe; cadastre-o primeiro"
                    ));
                }
                Some(board_id)
            }
            None => None,
        };
    }
    if let Some(phase) = text_arg(args, "phase")? {
        circuit.phase = phase_value(&phase)?;
    }
    circuit.voltage = match number_arg(args, "voltage_v")? {
        Some(voltage) => CircuitVoltage::Override(voltage),
        None => {
            if args.contains_key("voltage_v") {
                CircuitVoltage::ProjectDefault
            } else {
                circuit.voltage
            }
        }
    };
    if let Some(length) = number_arg(args, "length_m")? {
        circuit.length_m = length;
    }
    if let Some(method) = text_arg(args, "method")? {
        circuit.method = installation_method(&method)?;
    }
    if let Some(insulation) = text_arg(args, "insulation")? {
        circuit.insulation = insulation_value(&insulation)?;
    }
    if let Some(grouped) = integer_arg(args, "grouped_circuits")? {
        circuit.grouped_circuits = grouped.clamp(1, 6) as u8;
    }
    match args.get("breaker_a") {
        None => {}
        Some(Value::Null) => circuit.breaker_a = None,
        Some(_) => circuit.breaker_a = number_arg(args, "breaker_a")?,
    }
    match args.get("demand_factor") {
        None => {}
        Some(Value::Null) => circuit.demand_factor = None,
        Some(_) => {
            let factor = number_arg(args, "demand_factor")?
                .ok_or("demand_factor inválido")?;
            if !factor.is_finite() || factor <= 0.0 || factor > 1.0 {
                return Err("demand_factor deve estar entre 0 e 1 (1 = sem fator).".to_string());
            }
            circuit.demand_factor = Some(factor);
        }
    }
    match args.get("feeds_board_id") {
        None => {}
        Some(Value::Null) => circuit.feeds_board_id = None,
        Some(_) => {
            let target = text_arg(args, "feeds_board_id")?.unwrap_or_default();
            let target = target.trim().to_string();
            if target.is_empty() {
                circuit.feeds_board_id = None;
            } else {
                if project.find_board(&target).is_none() {
                    return Err(format!(
                        "o quadro {target} não existe; cadastre-o antes de alimentá-lo"
                    ));
                }
                if Some(target.as_str()) == circuit.board_id.as_deref() {
                    return Err(
                        "o circuito não pode alimentar o próprio quadro em que está".to_string()
                    );
                }
                circuit.feeds_board_id = Some(target);
            }
        }
    }
    if let Some(has_dr) = bool_arg(args, "has_dr")? {
        circuit.has_dr = has_dr;
        if !has_dr {
            circuit.dr = None;
        }
    }
    if let Some(dr) = object_arg(args, "dr")? {
        let sensitivity = match dr.get("sensitivity_ma") {
            Some(Value::Number(number)) => number.as_u64().unwrap_or(30) as u16,
            _ => 30,
        };
        if ![30u16, 100, 300, 500].contains(&sensitivity) {
            return Err("sensibilidade do DR deve ser 30, 100, 300 ou 500 mA".to_string());
        }
        let poles = match dr.get("poles") {
            Some(Value::Number(number)) => number.as_u64().unwrap_or(0) as u8,
            _ => 0,
        };
        if !(0..=4).contains(&poles) {
            return Err("polos do DR devem ser 0 (auto), 1, 2, 3 ou 4".to_string());
        }
        let rated_a = match dr.get("rated_a") {
            Some(Value::Number(number)) => number.as_f64(),
            Some(Value::Null) | None => None,
            Some(other) => return Err(format!("'dr.rated_a' deve ser número (recebido {other})")),
        };
        circuit.dr = Some(DrSpec {
            sensitivity_ma: sensitivity,
            poles,
            rated_a,
        });
        circuit.has_dr = true;
    }
    if let Some(switch) = object_arg(args, "switch")? {
        let mode = match switch.get("mode") {
            Some(Value::String(text)) => switch_mode(text)?,
            Some(other) => return Err(format!("'switch.mode' deve ser texto (recebido {other})")),
            None => SwitchMode::Simples,
        };
        let points = match switch.get("points") {
            Some(Value::Number(number)) => number.as_u64().unwrap_or(0).min(12) as u8,
            _ => 0,
        };
        let spec = SwitchSpec { mode, points };
        if mode != SwitchMode::Simples && points < spec.required_points() {
            return Err(format!(
                "{} exige ao menos {} interruptores (informados {points})",
                mode.label(),
                spec.required_points()
            ));
        }
        circuit.switch = spec;
    }
    // Comutação declarada sem composição explícita: os viajantes entram na
    // composição assumida, senão a própria regra CMD-002 acusaria o circuito
    // recém-criado por um campo que o autor não precisou informar.
    if circuit.wiring.is_none() && circuit.switch.mode != SwitchMode::Simples {
        let mut assumed = Wiring::assumed(circuit.kind, 1);
        assumed.travellers = circuit.switch.required_travellers();
        circuit.wiring = Some(assumed);
    }
    if let Some(wiring) = object_arg(args, "wiring")? {
        let mut spec = circuit
            .wiring
            .clone()
            .unwrap_or_else(|| Wiring::assumed(circuit.kind, 1));
        if let Some(phases) = wiring.get("phases").and_then(Value::as_u64) {
            spec.phases = phases.clamp(1, 3) as u8;
        }
        if let Some(neutral) = wiring.get("neutral").and_then(Value::as_bool) {
            spec.neutral = neutral;
        }
        if let Some(pe) = wiring.get("pe").and_then(Value::as_bool) {
            spec.pe = pe;
        }
        if let Some(returns) = wiring.get("returns").and_then(Value::as_u64) {
            spec.returns = returns.min(12) as u8;
        }
        if let Some(travellers) = wiring.get("travellers").and_then(Value::as_u64) {
            spec.travellers = travellers.min(12) as u8;
        }
        if let Some(reserve) = wiring.get("reserve_pct").and_then(Value::as_f64) {
            if !(0.0..=100.0).contains(&reserve) {
                return Err("reserva de condutor deve ficar entre 0 e 100%".to_string());
            }
            spec.reserve_pct = reserve;
        }
        validate_wiring(&spec)?;
        circuit.wiring = Some(spec);
    }
    if let Some(notes) = text_arg(args, "notes")? {
        circuit.notes = notes;
    }
    circuit.name = circuit.name.trim().to_string();
    validate_circuit_inputs(
        &circuit.name,
        circuit.length_m,
        circuit.grouped_circuits,
        circuit.breaker_a,
    )?;

    if created {
        project.circuits.push(circuit);
    } else if let Some(slot) = project.find_circuit_mut(&id) {
        *slot = circuit;
    }
    project.touch();
    Ok((id, created))
}

fn circuit_delete(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let mut project = load_project(host)?;
    let id = required_text(args, "id")?;
    if project.find_circuit(&id).is_none() {
        return Err(format!("circuito {id} não encontrado"));
    }
    let force = bool_arg(args, "force")?.unwrap_or(false);

    // Pontos cuja entidade já não existe (por exemplo, depois de agrupar os
    // traços num bloco) são vínculos órfãos: não bloqueiam a exclusão e são
    // limpos junto com o circuito.
    let linked: Vec<&ElectricalPoint> = project
        .points
        .iter()
        .filter(|point| point.circuit_id == id)
        .collect();
    let mut handles: Vec<Handle> = Vec::new();
    for point in &linked {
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
    let alive: Vec<u64> = if handles.is_empty() {
        Vec::new()
    } else {
        host.entities_batch(&handles)?
            .iter()
            .zip(handles.iter())
            .filter_map(|(entity, handle)| entity.as_ref().map(|_| handle.value()))
            .collect()
    };
    if !alive.is_empty() && !force {
        let list = alive
            .iter()
            .map(|handle| format!("{handle:X}"))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "o circuito {id} tem {} ponto(s) com entidade viva ({list}); reatribua/limpe os vínculos ou chame novamente com \"force\":true",
            alive.len()
        ));
    }

    host.push_undo("Excluir circuito elétrico");
    let mut cleared = 0usize;
    for point in &linked {
        let list = if point.handles.is_empty() {
            vec![point.entity_handle]
        } else {
            point.handles.clone()
        };
        for value in list {
            if value != 0 && force && alive.contains(&value) {
                host.remove_record(Handle::new(value), APP_ID);
                cleared += 1;
            }
        }
    }
    let total_linked = linked.len();
    let live_points = linked
        .iter()
        .filter(|point| {
            let list = if point.handles.is_empty() {
                vec![point.entity_handle]
            } else {
                point.handles.clone()
            };
            list.iter()
                .any(|value| *value != 0 && alive.contains(value))
        })
        .count();
    project.points.retain(|point| point.circuit_id != id);
    project.circuits.retain(|circuit| circuit.id != id);
    project.calcs.retain(|calc| calc.circuit_id != id);
    project.touch();
    save_project(host, &project, "Excluir circuito elétrico")?;
    Ok(json!({
        "circuit_id": id,
        "points_removed": total_linked,
        "live_points_cleared": live_points,
        "orphan_points_removed": total_linked - live_points,
        "live_links_cleared": cleared,
        "summary": summary(&project),
    }))
}

// ---------------------------------------------------------------------------
// Trechos de eletroduto
// ---------------------------------------------------------------------------

/// Completa `length_m` a partir da geometria quando o autor informou handles.
fn resolve_conduit_length(
    host: &mut dyn HostApi,
    args: &mut Map<String, Value>,
) -> Result<(), String> {
    let declared = number_arg(args, "length_m")?;
    if declared.is_some_and(|value| value > 0.0) {
        return Ok(());
    }
    let handles = handles_arg(args, "handles")?.unwrap_or_default();
    if handles.is_empty() {
        return Err("informe 'length_m' ou 'handles' do traçado do trecho".to_string());
    }
    let found = host.entities_batch(&handles)?;
    let mut total = 0.0;
    let mut measured = 0usize;
    let mut unknown = Vec::new();
    for (handle, entity) in handles.iter().zip(found.iter()) {
        match entity.as_ref().and_then(drafting::entity_length) {
            Some(length) => {
                total += length;
                measured += 1;
            }
            None => unknown.push(format!("{:X}", handle.value())),
        }
    }
    if measured == 0 {
        return Err(format!(
            "nenhuma das {} entidade(s) tem comprimento medível (use linhas/polilinhas ou informe 'length_m'); sem medida: {}",
            handles.len(),
            unknown.join(", ")
        ));
    }
    args.insert("length_m".to_string(), json!(total));
    Ok(())
}

fn conduit_upsert(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let mut project = load_project(host)?;
    let mut args = args.clone();
    resolve_conduit_length(host, &mut args)?;
    let (id, created) = apply_conduit_args(&mut project, &args)?;
    save_project(host, &project, "Salvar trecho de eletroduto")?;
    Ok(json!({
        "conduit_id": id,
        "created": created,
        "summary": summary(&project),
    }))
}

fn apply_conduit_args(
    project: &mut ElectricalProject,
    args: &Map<String, Value>,
) -> Result<(String, bool), String> {
    let requested_id = text_arg(args, "id")?.filter(|id| !id.is_empty());
    let existing_id = requested_id
        .clone()
        .filter(|id| project.find_conduit(id).is_some());
    let id = match &requested_id {
        Some(id) => id.clone(),
        None => project.next_conduit_id(),
    };
    let created = existing_id.is_none();
    let mut run = match &existing_id {
        Some(id) => project
            .find_conduit(id)
            .cloned()
            .ok_or_else(|| format!("trecho {id} não encontrado"))?,
        None => ConduitRun::new(&id, "", "", 0.0),
    };
    if let Some(from) = text_arg(args, "from")? {
        run.from = from;
    }
    if let Some(to) = text_arg(args, "to")? {
        run.to = to;
    }
    if let Some(length) = number_arg(args, "length_m")? {
        run.length_m = length;
    }
    if let Some(circuits) = args.get("circuits") {
        let Value::Array(items) = circuits else {
            return Err("'circuits' deve ser uma lista de ids de circuito".to_string());
        };
        let mut ids = Vec::new();
        for item in items {
            let Value::String(circuit_id) = item else {
                return Err("cada item de 'circuits' deve ser texto".to_string());
            };
            let circuit_id = circuit_id.trim().to_string();
            if project.find_circuit(&circuit_id).is_none() {
                return Err(format!("o circuito {circuit_id} não existe"));
            }
            if !ids.contains(&circuit_id) {
                ids.push(circuit_id);
            }
        }
        run.circuits = ids;
    }
    match args.get("diameter_mm") {
        None => {}
        Some(Value::Null) => run.diameter_mm = None,
        Some(_) => {
            let diameter = number_arg(args, "diameter_mm")?;
            if let Some(value) = diameter {
                if value <= 0.0 {
                    return Err("diâmetro do eletroduto deve ser positivo".to_string());
                }
            }
            run.diameter_mm = diameter;
        }
    }
    if let Some(bends) = integer_arg(args, "bends")? {
        run.bends = bends.clamp(0, 40) as u8;
    }
    if let Some(handles) = handles_arg(args, "handles")? {
        run.handles = handles.into_iter().map(|handle| handle.value()).collect();
    }
    if let Some(level) = text_arg(args, "level")? {
        run.level = level;
    }
    if let Some(material) = text_arg(args, "material")? {
        run.material = if material.is_empty() {
            "PVC".to_string()
        } else {
            material
        };
    }
    if let Some(notes) = text_arg(args, "notes")? {
        run.notes = notes;
    }
    // Origem/destino são opcionais: em projetos grandes o trecho é
    // identificado pela camada e pela geometria, não por nomes de caixa.
    if !run.length_m.is_finite() || run.length_m <= 0.0 {
        return Err("o comprimento do trecho deve ser positivo".to_string());
    }
    if created {
        project.conduits.push(run);
    } else if let Some(slot) = project.find_conduit_mut(&id) {
        *slot = run;
    }
    project.touch();
    Ok((id, created))
}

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

fn symbols_set(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let mut project = load_project(host)?;
    let role = required_text(args, "role")?.to_ascii_lowercase();
    if !SYMBOL_ROLES.contains(&role.as_str()) {
        return Err(format!(
            "papel de símbolo desconhecido '{role}' (use {})",
            SYMBOL_ROLES.join(", ")
        ));
    }
    match text_arg(args, "block")? {
        Some(name) if !name.is_empty() => {
            project.symbols.insert(role.clone(), name);
        }
        _ => {
            project.symbols.remove(&role);
        }
    }
    project.touch();
    save_project(host, &project, "Definir símbolo do projeto")?;
    Ok(json!({
        "role": role,
        "block": project.symbols.get(&role),
        "symbols": project.symbols,
        "summary": summary(&project),
    }))
}

/// Marca eletrodutos pela camada/geometria, sem exigir origem e destino.
fn conduit_mark(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let mut project = load_project(host)?;
    let reset = bool_arg(args, "reset")?.unwrap_or(false);
    let circuit = text_arg(args, "circuit_id")?.filter(|id| !id.is_empty());
    if let Some(id) = &circuit {
        if project.find_circuit(id).is_none() {
            return Err(format!("o circuito {id} não existe"));
        }
    }
    let material = text_arg(args, "material")?
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "PVC".to_string());
    let mut handles = handles_arg(args, "handles")?.unwrap_or_default();
    let mut scanned = 0usize;
    if handles.is_empty() {
        for pattern in project.conduit_layers.clone() {
            let query = json!({"layer": pattern, "limit": 10000}).to_string();
            if let Ok(page) = host.query_entities(&query) {
                for entity in page.entities {
                    let handle = entity.common().handle;
                    if !handle.is_null() && !handles.contains(&handle) {
                        handles.push(handle);
                    }
                    scanned += 1;
                }
            }
        }
    }
    if handles.is_empty() {
        return Err(
            "selecione as linhas/polilinhas do eletroduto ou configure 'conduit_layers' no projeto"
                .to_string(),
        );
    }
    if reset {
        project.conduits.retain(|run| run.handles.is_empty());
    }
    let found = host.entities_batch(&handles)?;
    let mut created = 0usize;
    let mut updated = 0usize;
    let mut skipped = Vec::new();
    for (handle, entity) in handles.iter().zip(found.iter()) {
        let Some(entity) = entity else {
            skipped.push(format!("{:X}", handle.value()));
            continue;
        };
        let Some(length) = drafting::entity_length(entity) else {
            skipped.push(format!("{:X}", handle.value()));
            continue;
        };
        let layer = entity.common().layer.clone();
        let level = drafting::conduit_level_from_layer(&layer);
        if let Some(run) = project
            .conduits
            .iter_mut()
            .find(|run| run.handles == vec![handle.value()])
        {
            run.length_m = length;
            run.level = level;
            run.material = material.clone();
            if let Some(id) = &circuit {
                if !run.circuits.contains(id) {
                    run.circuits.push(id.clone());
                }
            }
            updated += 1;
            continue;
        }
        let id = project.next_conduit_id();
        let mut run = ConduitRun::new(&id, "", "", length);
        run.handles = vec![handle.value()];
        run.level = level;
        run.material = material.clone();
        run.notes = format!("Marcado da camada {layer}");
        if let Some(id) = &circuit {
            run.circuits.push(id.clone());
        }
        project.conduits.push(run);
        created += 1;
    }
    if created + updated == 0 {
        return Err(
            "nenhuma entidade selecionada é um traçado medível (linha, polilinha ou spline)"
                .to_string(),
        );
    }
    project.touch();
    save_project(host, &project, "Marcar eletrodutos")?;
    let total: f64 = project.conduits.iter().map(|run| run.length_m).sum();
    Ok(json!({
        "created": created,
        "updated": updated,
        "skipped": skipped,
        "scanned": scanned,
        "runs": project.conduits.len(),
        "total_length_m": round2(total),
        "circuit": circuit,
        "layers": project.conduit_layers,
        "summary": summary(&project),
    }))
}

fn conduit_tag(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let project = load_project(host)?;
    if project.conduits.is_empty() {
        return Err("nenhum trecho de eletroduto cadastrado".to_string());
    }
    let only = text_arg(args, "conduit_id")?.filter(|id| !id.is_empty());
    if let Some(id) = &only {
        if project.find_conduit(id).is_none() {
            return Err(format!("trecho {id} não encontrado"));
        }
    }
    let mut handles: Vec<Handle> = Vec::new();
    for run in &project.conduits {
        if only.as_deref().is_some_and(|id| id != run.id) {
            continue;
        }
        for handle in &run.handles {
            let handle = Handle::new(*handle);
            if !handle.is_null() && !handles.contains(&handle) {
                handles.push(handle);
            }
        }
    }
    if handles.is_empty() {
        return Err(
            "os trechos não têm geometria associada; informe 'handles' em conduit_upsert"
                .to_string(),
        );
    }
    let found = host.entities_batch(&handles)?;
    let mut located: HashMap<u64, ([f64; 3], [f64; 3])> = HashMap::new();
    for (handle, entity) in handles.iter().zip(found.iter()) {
        if let Some(point) = entity.as_ref().and_then(drafting::midpoint_of) {
            let direction = entity
                .as_ref()
                .and_then(drafting::direction_of)
                .unwrap_or([1.0, 0.0, 0.0]);
            located.insert(handle.value(), (point, direction));
        }
    }
    let mut entities = Vec::new();
    let mut tagged = 0usize;
    let mut skipped = Vec::new();
    for run in &project.conduits {
        if only.as_deref().is_some_and(|id| id != run.id) {
            continue;
        }
        let anchor = run
            .handles
            .iter()
            .find_map(|handle| located.get(handle).copied());
        match anchor {
            Some((point, direction)) => {
                entities.extend(drafting::conduit_tag_entities(
                    &project, run, point, direction,
                ));
                tagged += 1;
            }
            None => skipped.push(run.id.clone()),
        }
    }
    if entities.is_empty() {
        return Err("nenhum trecho tem geometria localizada no desenho".to_string());
    }
    ensure_layer(host, drafting::CONDUIT_LAYER);
    let removed = crate::clear_layer_entities(host, drafting::CONDUIT_LAYER);
    host.push_undo("Indicação de condutores nos eletrodutos");
    let created = host.add_entities(entities);
    if created.is_empty() {
        return Err(
            "o host não aceitou as indicações; verifique se a camada está desbloqueada".to_string(),
        );
    }
    host.set_dirty();
    Ok(json!({
        "layer": drafting::CONDUIT_LAYER,
        "tagged": tagged,
        "skipped": skipped,
        "created": created.len(),
        "replaced": removed,
    }))
}

// ---------------------------------------------------------------------------
// Pontos
// ---------------------------------------------------------------------------

fn point_assign(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let mut project = load_project(host)?;
    let circuit_id = required_text(args, "circuit_id")?;
    if project.find_circuit(&circuit_id).is_none() {
        return Err(format!("o circuito {circuit_id} não existe"));
    }
    let kind = match text_arg(args, "kind")? {
        Some(text) => point_kind(&text)?,
        None => PointKind::Luminaria,
    };
    let power = match number_arg(args, "power_w")? {
        Some(value) => value,
        None => kind.default_power_w(),
    };
    let power_factor = match number_arg(args, "power_factor")? {
        Some(value) => value,
        None => kind.default_power_factor(),
    };
    let description = text_arg(args, "description")?.unwrap_or_default();
    let wet_area = bool_arg(args, "wet_area")?.unwrap_or(false);
    validate_point_inputs(power, power_factor, &description)?;

    let handles = handle_list(host, args, true)?;
    if handles.is_empty() {
        return Err(
            "informe 'handles' ou selecione entidades no desenho antes de atribuir o ponto"
                .to_string(),
        );
    }

    // Tipo real de cada entidade: referência de bloco (nome do bloco) ou
    // geometria. Fica gravado no ponto para relatório e para a política de
    // símbolos do projeto.
    let found = host.entities_batch(&handles)?;
    let require_block = bool_arg(args, "require_block")?.unwrap_or(false);
    let mut types: HashMap<u64, String> = HashMap::new();
    let mut non_blocks: Vec<String> = Vec::new();
    for (handle, entity) in handles.iter().zip(found.iter()) {
        match entity {
            Some(EntityType::Insert(insert)) => {
                types.insert(handle.value(), insert.block_name.clone());
            }
            Some(other) => {
                types.insert(handle.value(), entity_type_name(other).to_string());
                non_blocks.push(format!("{:X}", handle.value()));
            }
            None => {
                types.insert(handle.value(), "ausente".to_string());
                non_blocks.push(format!("{:X}", handle.value()));
            }
        }
    }
    if require_block && !non_blocks.is_empty() {
        return Err(format!(
            "apenas referências de bloco são aceitas com 'require_block'; fora do padrão: {}",
            non_blocks.join(", ")
        ));
    }

    if bool_arg(args, "group")?.unwrap_or(false) {
        let primary = handles[0];
        let uuid = read_entity_uuid(host, primary).unwrap_or_else(uuid_like);
        let all_handles: Vec<u64> = handles.iter().map(Handle::value).collect();
        let point = ElectricalPoint {
            uuid: uuid.clone(),
            entity_handle: primary.value(),
            handles: all_handles.clone(),
            entity_type: types.get(&primary.value()).cloned().unwrap_or_default(),
            kind,
            circuit_id: circuit_id.clone(),
            power_w: power,
            power_factor,
            description: description.clone(),
            wet_area,
        };
        host.push_undo("Vincular símbolo elétrico");
        let mut assigned = Vec::new();
        let mut failed = Vec::new();
        for handle in &handles {
            if host.write_record(*handle, point_record(&point)) {
                assigned.push(format!("{:X}", handle.value()));
            } else {
                failed.push(format!("{:X}", handle.value()));
            }
        }
        if assigned.is_empty() {
            return Err("nenhuma entidade recebeu o vínculo elétrico".to_string());
        }
        project.points.retain(|item| {
            item.uuid != uuid
                && item.entity_handle != primary.value()
                && !item
                    .handles
                    .iter()
                    .any(|handle| all_handles.contains(handle))
        });
        project.points.push(point);
        project.touch();
        crate::store_project_no_undo(host, &project)?;
        return Ok(json!({
            "circuit_id": circuit_id,
            "kind": kind.code(),
            "grouped": true,
            "assigned": assigned,
            "failed": failed,
            "non_blocks": non_blocks,
            "points": project.points_of(&circuit_id).len(),
            "summary": summary(&project),
        }));
    }

    host.push_undo("Vincular pontos elétricos");
    let mut assigned = Vec::new();
    let mut failed = Vec::new();
    for handle in handles {
        let uuid = read_entity_uuid(host, handle).unwrap_or_else(uuid_like);
        let point = ElectricalPoint {
            uuid: uuid.clone(),
            entity_handle: handle.value(),
            handles: Vec::new(),
            entity_type: types.get(&handle.value()).cloned().unwrap_or_default(),
            kind,
            circuit_id: circuit_id.clone(),
            power_w: power,
            power_factor,
            description: description.clone(),
            wet_area,
        };
        if !host.write_record(handle, point_record(&point)) {
            failed.push(format!("{:X}", handle.value()));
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
        assigned.push(format!("{:X}", handle.value()));
    }
    if assigned.is_empty() {
        return Err("nenhuma entidade recebeu o vínculo elétrico".to_string());
    }
    project.touch();
    crate::store_project_no_undo(host, &project)?;
    Ok(json!({
        "circuit_id": circuit_id,
        "kind": kind.code(),
        "assigned": assigned,
        "failed": failed,
        "non_blocks": non_blocks,
        "points": project.points_of(&circuit_id).len(),
        "summary": summary(&project),
    }))
}

pub(crate) fn entity_type_name(entity: &EntityType) -> &'static str {
    match entity {
        EntityType::Point(_) => "Point",
        EntityType::Line(_) => "Line",
        EntityType::Circle(_) => "Circle",
        EntityType::Arc(_) => "Arc",
        EntityType::Ellipse(_) => "Ellipse",
        EntityType::Polyline(_) | EntityType::Polyline2D(_) | EntityType::Polyline3D(_) => {
            "Polyline"
        }
        EntityType::LwPolyline(_) => "Polyline",
        EntityType::Text(_) => "Text",
        EntityType::MText(_) => "MText",
        EntityType::Spline(_) => "Spline",
        EntityType::Hatch(_) => "Hatch",
        EntityType::Insert(_) => "Insert",
        _ => "Entity",
    }
}

fn uuid_like() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn point_clear(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let mut project = load_project(host)?;
    let handles = handle_list(host, args, true)?;
    if handles.is_empty() {
        return Err(
            "informe 'handles' ou selecione as entidades cujo vínculo será removido".to_string(),
        );
    }
    host.push_undo("Remover vínculo elétrico");
    let mut removed = 0usize;
    let mut cleared = Vec::new();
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
            cleared.push(format!("{:X}", handle.value()));
        }
    }
    if removed == 0 {
        return Ok(json!({"removed": 0, "handles": []}));
    }
    project.touch();
    crate::store_project_no_undo(host, &project)?;
    Ok(json!({"removed": removed, "handles": cleared, "summary": summary(&project)}))
}

// ---------------------------------------------------------------------------
// Cálculo e verificação
// ---------------------------------------------------------------------------

fn calculate(host: &mut dyn HostApi) -> Result<Value, String> {
    let mut project = load_project(host)?;
    if project.circuits.is_empty() {
        return Err("crie ao menos um circuito antes de calcular".to_string());
    }
    let count = project.recalculate();
    save_project(host, &project, "Calcular circuitos elétricos")?;
    let rows: Vec<Value> = project
        .calcs
        .iter()
        .map(|calc| {
            json!({
                "circuit_id": calc.circuit_id,
                "demand_w": round2(calc.demand_w),
                "current_a": round2(calc.current_a),
                "section_mm2": calc.section_mm2,
                "breaker_a": calc.breaker_a,
                "ampacity_a": round2(calc.ampacity_a),
                "voltage_drop_pct": round2(calc.voltage_drop_pct),
                "status": calc.status_label(),
                "message": calc.message,
            })
        })
        .collect();
    Ok(json!({
        "circuits_calculated": count,
        "results": rows,
        "summary": summary(&project),
    }))
}

fn verify(host: &mut dyn HostApi) -> Result<Value, String> {
    let project = load_project(host)?;
    let mut findings = checks::run(&project);

    // Vínculo XDATA ↔ modelo: só o host sabe se a entidade ainda existe.
    for point in &project.points {
        let list = if point.handles.is_empty() {
            vec![point.entity_handle]
        } else {
            point.handles.clone()
        };
        let present = list
            .iter()
            .filter(|value| **value != 0)
            .any(|value| read_entity_uuid(host, Handle::new(*value)).is_some());
        if present {
            continue;
        }
        findings.push(Finding {
            code: "PT-001",
            severity: Severity::Warning,
            circuit_id: Some(point.circuit_id.clone()),
            entity_handle: Some(point.entity_handle),
            message: "ponto do modelo sem XDATA na entidade (entidade apagada ou vínculo perdido)"
                .to_string(),
            action: "Reatribua o ponto à entidade existente ou remova o ponto do modelo."
                .to_string(),
            reference: "Consistência modelo ↔ desenho",
        });
    }

    let errors = checks::count_by_severity(&findings, Severity::Error);
    let warnings = checks::count_by_severity(&findings, Severity::Warning);
    let infos = checks::count_by_severity(&findings, Severity::Info);
    let list: Vec<Value> = findings
        .iter()
        .map(|finding| {
            json!({
                "code": finding.code,
                "severity": severity_key(finding.severity),
                "circuit_id": finding.circuit_id,
                "entity_handle": finding.entity_handle.map(|handle| format!("{handle:X}")),
                "message": finding.message,
                "action": finding.action,
                "reference": finding.reference,
            })
        })
        .collect();
    Ok(json!({
        "errors": errors,
        "warnings": warnings,
        "infos": infos,
        "summary": checks::summary(&findings),
        "findings": list,
    }))
}

fn severity_key(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

// ---------------------------------------------------------------------------
// Relatórios
// ---------------------------------------------------------------------------

fn report_export(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let project = load_project(host)?;
    if project.circuits.is_empty() {
        return Err("não há circuitos para exportar".to_string());
    }
    if !project.is_calculation_current() {
        return Err(
            "execute 'calculate' antes de exportar; o cálculo está desatualizado".to_string(),
        );
    }
    let requested = text_arg(args, "path")?.unwrap_or_default();
    let paths = write_reports(host, &project, &requested)?;
    let files: Vec<String> = paths
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    host.push_info(&format!(
        "Elétrica: {} arquivo(s) exportado(s).",
        files.len()
    ));
    Ok(json!({"files": files}))
}

// ---------------------------------------------------------------------------
// Desenho derivado
// ---------------------------------------------------------------------------

fn tag_points(host: &mut dyn HostApi) -> Result<Value, String> {
    let project = load_project(host)?;
    if project.points.is_empty() {
        return Err("nenhum ponto vinculado para etiquetar".to_string());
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
        return Err("os pontos não têm handle de entidade (migração v1)".to_string());
    }
    let found = host.entities_batch(&handles)?;
    let mut located: HashMap<u64, [f64; 3]> = HashMap::new();
    for (handle, entity) in handles.iter().zip(found.iter()) {
        if let Some(anchor) = entity.as_ref().and_then(drafting::anchor_of) {
            located.insert(handle.value(), anchor);
        }
    }
    // Uma etiqueta por ponto: um símbolo agrupado tem várias entidades.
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
        return Err("nenhuma das entidades vinculadas foi localizada no desenho".to_string());
    }
    let entities = drafting::tag_entities(&project, &anchors);
    if entities.is_empty() {
        return Err("nada a etiquetar: os pontos não têm circuito correspondente".to_string());
    }
    ensure_layer(host, drafting::TAG_LAYER);
    let removed = crate::clear_layer_entities(host, drafting::TAG_LAYER);
    host.push_undo("Etiquetas de circuito");
    let created = host.add_entities(entities);
    if created.is_empty() {
        return Err(
            "o host não aceitou as etiquetas; verifique se a camada está desbloqueada".to_string(),
        );
    }
    host.set_dirty();
    Ok(json!({
        "layer": drafting::TAG_LAYER,
        "created": created.len(),
        "replaced": removed,
    }))
}

fn diagram_draw(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let project = load_project(host)?;
    if project.boards.is_empty() {
        return Err("cadastre um quadro antes de gerar o diagrama".to_string());
    }
    let board_id = match text_arg(args, "board_id")? {
        Some(id) if !id.is_empty() => id,
        _ => project
            .boards
            .first()
            .map(|board| board.id.clone())
            .unwrap_or_default(),
    };
    let board = project
        .find_board(&board_id)
        .cloned()
        .ok_or_else(|| format!("quadro {board_id} não encontrado"))?;
    let multifilar = match text_arg(args, "mode")?.as_deref() {
        Some("multifilar") => true,
        Some("unifilar") | None | Some("") => false,
        Some(other) => return Err(format!("modo de diagrama desconhecido '{other}'")),
    };
    let origin = match args.get("origin") {
        None | Some(Value::Null) => [0.0, 0.0, 0.0],
        Some(Value::Array(items)) if (2..=3).contains(&items.len()) => {
            let mut point = [0.0f64; 3];
            for (index, item) in items.iter().enumerate() {
                let value = item
                    .as_f64()
                    .ok_or_else(|| "as coordenadas da origem devem ser números".to_string())?;
                point[index] = value;
            }
            point
        }
        Some(other) => {
            return Err(format!(
                "'origin' deve ser [x, y] ou [x, y, z] (recebido {other})"
            ))
        }
    };
    let entities = if multifilar {
        drafting::multifilar_entities(&project, &board, origin)
    } else {
        drafting::unifilar_entities(&project, &board, origin)
    };
    if entities.is_empty() {
        return Err("o diagrama saiu vazio; verifique o quadro e seus circuitos".to_string());
    }
    ensure_layer(host, drafting::UNIFILAR_LAYER);
    let removed = crate::clear_layer_entities(host, drafting::UNIFILAR_LAYER);
    host.push_undo(if multifilar {
        "Diagrama multifilar"
    } else {
        "Diagrama unifilar"
    });
    let created = host.add_entities(entities);
    if created.is_empty() {
        return Err(
            "o host não aceitou o diagrama; verifique se a camada está desbloqueada".to_string(),
        );
    }
    host.set_dirty();
    Ok(json!({
        "layer": drafting::UNIFILAR_LAYER,
        "board_id": board_id,
        "mode": if multifilar { "multifilar" } else { "unifilar" },
        "origin": origin,
        "created": created.len(),
        "replaced": removed,
    }))
}

/// Garante as camadas do padrão visual (cores/tipos de traço por função e
/// nível). Idempotente: pode ser chamado a qualquer momento.
fn layers_ensure(host: &mut dyn HostApi) -> Result<Value, String> {
    let configured = crate::style::ensure_standard_layers(host);
    host.set_dirty();
    Ok(json!({
        "configured": configured,
        "layers": crate::style::layer_table()
            .into_iter()
            .map(|(name, color, linetype)| json!({
                "name": name,
                "color_aci": color,
                "linetype": linetype,
            }))
            .collect::<Vec<_>>(),
    }))
}

/// Desenha a legenda de símbolos, condutores e eletrodutos no ponto indicado.
/// Substitui a legenda anterior (camada ELEC-LEGENDA).
fn legend_draw(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let project = load_project(host)?;
    let origin = match args.get("origin") {
        None | Some(Value::Null) => [0.0, 0.0, 0.0],
        Some(Value::Array(items)) if (2..=3).contains(&items.len()) => {
            let mut point = [0.0f64; 3];
            for (index, item) in items.iter().enumerate() {
                let value = item
                    .as_f64()
                    .ok_or_else(|| "as coordenadas da origem devem ser números".to_string())?;
                point[index] = value;
            }
            point
        }
        Some(other) => {
            return Err(format!(
                "'origin' deve ser [x, y] ou [x, y, z] (recebido {other})"
            ))
        }
    };
    let entities = drafting::legend_entities(&project, origin);
    if entities.is_empty() {
        return Err("a legenda saiu vazia".to_string());
    }
    // A legenda referencia as camadas do padrão; garanta que existam antes.
    crate::style::ensure_standard_layers(host);
    ensure_layer(host, drafting::LEGEND_LAYER);
    let removed = crate::clear_layer_entities(host, drafting::LEGEND_LAYER);
    host.push_undo("Legenda elétrica");
    let created = host.add_entities(entities);
    if created.is_empty() {
        return Err(
            "o host não aceitou a legenda; verifique se a camada está desbloqueada".to_string(),
        );
    }
    host.set_dirty();
    Ok(json!({
        "layer": drafting::LEGEND_LAYER,
        "origin": origin,
        "created": created.len(),
        "replaced": removed,
    }))
}

// ---------------------------------------------------------------------------
// Importação
// ---------------------------------------------------------------------------

fn import_layers(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let mut project = load_project(host)?;
    let circuit_id = required_text(args, "circuit_id")?;
    if project.find_circuit(&circuit_id).is_none() {
        return Err(format!("o circuito {circuit_id} não existe"));
    }
    let forced_kind = match text_arg(args, "kind")? {
        Some(text) => Some(point_kind(&text)?),
        None => None,
    };
    let dry_run = bool_arg(args, "dry_run")?.unwrap_or(false);

    let handles = match handles_arg(args, "handles")? {
        Some(list) if !list.is_empty() => list,
        _ => {
            let page = host
                .query_entities("{\"limit\":10000}")
                .map_err(|error| format!("o host não permitiu consultar entidades: {error}"))?;
            page.entities
                .iter()
                .map(|entity| entity.common().handle)
                .filter(|handle| !handle.is_null())
                .collect()
        }
    };
    if handles.is_empty() {
        return Err("nenhuma entidade para importar".to_string());
    }

    let found = host.entities_batch(&handles)?;
    let mut by_kind: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut skipped = 0usize;
    let mut assigned_handles = Vec::new();
    let mut pending: Vec<ElectricalPoint> = Vec::new();
    for (handle, entity) in handles.iter().zip(found.iter()) {
        let Some(entity) = entity else {
            skipped += 1;
            continue;
        };
        let layer = entity.common().layer.clone();
        let kind = match forced_kind.or_else(|| PointKind::from_layer_name(&layer)) {
            Some(kind) => kind,
            None => {
                skipped += 1;
                continue;
            }
        };
        let power = number_arg(args, "power_w")?.unwrap_or_else(|| kind.default_power_w());
        let power_factor =
            number_arg(args, "power_factor")?.unwrap_or_else(|| kind.default_power_factor());
        validate_point_inputs(power, power_factor, "")?;
        let uuid = read_entity_uuid(host, *handle).unwrap_or_else(uuid_like);
        pending.push(ElectricalPoint {
            uuid,
            entity_handle: handle.value(),
            handles: Vec::new(),
            entity_type: String::new(),
            kind,
            circuit_id: circuit_id.clone(),
            power_w: power,
            power_factor,
            description: layer.clone(),
            wet_area: layer.to_ascii_uppercase().contains("UMIDA")
                || layer.to_ascii_uppercase().contains("ÚMIDA"),
        });
        *by_kind.entry(kind.code().to_string()).or_default() += 1;
        assigned_handles.push(format!("{:X}", handle.value()));
    }

    if pending.is_empty() {
        return Ok(json!({
            "assigned": 0,
            "skipped": skipped,
            "by_kind": by_kind,
            "dry_run": dry_run,
        }));
    }
    if !dry_run {
        host.push_undo("Importar pontos por camada");
        for point in pending {
            host.write_record(Handle::new(point.entity_handle), point_record(&point));
            if let Some(existing) = project
                .points
                .iter_mut()
                .find(|item| item.entity_handle == point.entity_handle || item.uuid == point.uuid)
            {
                *existing = point;
            } else {
                project.points.push(point);
            }
        }
        project.touch();
        crate::store_project_no_undo(host, &project)?;
    }
    Ok(json!({
        "assigned": assigned_handles.len(),
        "skipped": skipped,
        "by_kind": by_kind,
        "handles": assigned_handles,
        "dry_run": dry_run,
        "summary": summary(&project),
    }))
}

fn export_json(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let project = load_project(host)?;
    let value = serde_json::to_value(&project)
        .map_err(|error| format!("falha ao serializar o projeto: {error}"))?;
    let mut result = json!({"project": value});
    if let Some(path) = text_arg(args, "path")? {
        if !path.is_empty() {
            let pretty = serde_json::to_string_pretty(&value)
                .map_err(|error| format!("falha ao serializar o projeto: {error}"))?;
            std::fs::write(&path, pretty)
                .map_err(|error| format!("falha ao gravar {path}: {error}"))?;
            result["path"] = Value::String(path);
        }
    }
    Ok(result)
}

fn import_json(host: &mut dyn HostApi, args: &Map<String, Value>) -> Result<Value, String> {
    let value = match (args.get("json"), text_arg(args, "path")?) {
        (Some(value @ Value::Object(_)), _) => value.clone(),
        (_, Some(path)) if !path.is_empty() => {
            let text = std::fs::read_to_string(&path)
                .map_err(|error| format!("falha ao ler {path}: {error}"))?;
            serde_json::from_str::<Value>(&text)
                .map_err(|error| format!("JSON inválido em {path}: {error}"))?
        }
        _ => return Err("informe 'json' (objeto) ou 'path' de um arquivo exportado".to_string()),
    };
    let mut project: ElectricalProject =
        serde_json::from_value(value).map_err(|error| format!("projeto inválido: {error}"))?;
    if project.schema_version > SCHEMA_VERSION {
        return Err(format!(
            "o arquivo usa schema v{} e este plugin entende até v{SCHEMA_VERSION}",
            project.schema_version
        ));
    }
    project.schema_version = SCHEMA_VERSION;
    validate_imported(&project)?;
    project.touch();
    save_project(host, &project, "Importar projeto elétrico (JSON)")?;
    Ok(json!({"imported": true, "summary": summary(&project)}))
}

fn validate_imported(project: &ElectricalProject) -> Result<(), String> {
    validate_project_inputs(
        &project.project_name,
        project.default_voltage_v,
        project.ambient_temperature_c,
        project.frequency_hz,
    )
    .map_err(|error| format!("projeto inválido: {error}"))?;
    let mut boards = std::collections::BTreeSet::new();
    for board in &project.boards {
        if board.id.trim().is_empty() {
            return Err("há quadro sem id no JSON".to_string());
        }
        if !boards.insert(board.id.as_str()) {
            return Err(format!("quadro duplicado: {}", board.id));
        }
        validate_board_inputs(&board.name, board.phases, board.main_breaker_a)
            .map_err(|error| format!("quadro {}: {error}", board.id))?;
    }
    let mut circuits = std::collections::BTreeSet::new();
    for circuit in &project.circuits {
        if circuit.id.trim().is_empty() {
            return Err("há circuito sem id no JSON".to_string());
        }
        if !circuits.insert(circuit.id.as_str()) {
            return Err(format!("circuito duplicado: {}", circuit.id));
        }
        validate_circuit_inputs(
            &circuit.name,
            circuit.length_m,
            circuit.grouped_circuits,
            circuit.breaker_a,
        )
        .map_err(|error| format!("circuito {}: {error}", circuit.id))?;
        if let Some(board_id) = circuit.board_id.as_deref() {
            if !boards.contains(board_id) {
                return Err(format!(
                    "o circuito {} aponta para o quadro inexistente {board_id}",
                    circuit.id
                ));
            }
        }
        if let Some(wiring) = &circuit.wiring {
            validate_wiring(wiring).map_err(|error| format!("circuito {}: {error}", circuit.id))?;
        }
    }
    for point in &project.points {
        if !circuits.contains(point.circuit_id.as_str()) {
            return Err(format!(
                "o ponto {} aponta para o circuito inexistente {}",
                point.uuid, point.circuit_id
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ocs_plugin_api::host::{
        DocumentReader, EntityPage, ExtendedDataRecord, LayerConfig, XRecordEntry, XRecordValue,
    };
    use std::any::Any;
    use std::collections::HashMap;

    // ---------------------------------------------------------------------
    // Host de teste: memória suficiente para o ciclo completo das ferramentas.
    // ---------------------------------------------------------------------

    struct FakeHost {
        document: document::Document,
        next_handle: u64,
        entities: HashMap<u64, document::EntityType>,
        records: HashMap<(u64, String), ExtendedDataRecord>,
        xrecords: HashMap<String, Vec<Vec<u8>>>,
        selection: Vec<Handle>,
        messages: Vec<String>,
        interactive_started: bool,
    }

    impl FakeHost {
        fn new(entities: Vec<document::EntityType>) -> Self {
            let mut map = HashMap::new();
            let mut next = 1u64;
            for mut entity in entities {
                let handle = entity.common().handle.value();
                if handle >= next {
                    next = handle + 1;
                }
                entity.common_mut().handle = Handle::new(handle);
                map.insert(handle, entity);
            }
            Self {
                document: document::Document::default(),
                next_handle: next.max(0x100),
                entities: map,
                records: HashMap::new(),
                xrecords: HashMap::new(),
                selection: Vec::new(),
                messages: Vec::new(),
                interactive_started: false,
            }
        }

        fn stored_project(&self) -> ElectricalProject {
            crate::load_project(self).expect("projeto legível")
        }
    }

    struct FakeReader<'a> {
        entities: &'a HashMap<u64, document::EntityType>,
    }

    impl DocumentReader for FakeReader<'_> {
        fn entity_count(&self) -> usize {
            self.entities.len()
        }
        fn for_each_entity(&self, _f: &mut dyn FnMut(ocs_plugin_api::host::ReaderEntity<'_>)) {}
        fn layer_name(&self, handle: Handle) -> Option<&str> {
            self.entities
                .get(&handle.value())
                .map(|entity| entity.common().layer.as_str())
        }
        fn app_id_name(&self, _handle: Handle) -> Option<&str> {
            None
        }
    }

    impl HostApi for FakeHost {
        fn tab_index(&self) -> usize {
            0
        }
        fn document(&self) -> &document::Document {
            &self.document
        }
        fn document_mut(&mut self) -> &mut document::Document {
            &mut self.document
        }
        fn add_entity(&mut self, mut entity: document::EntityType) -> Handle {
            let handle = Handle::new(self.next_handle);
            self.next_handle += 1;
            entity.common_mut().handle = handle;
            self.entities.insert(handle.value(), entity);
            handle
        }
        fn add_entities(&mut self, entities: Vec<document::EntityType>) -> Vec<Handle> {
            entities
                .into_iter()
                .map(|entity| self.add_entity(entity))
                .collect()
        }
        fn remove_entity(&mut self, handle: Handle) -> bool {
            self.entities.remove(&handle.value()).is_some()
        }
        fn entities_batch(
            &self,
            handles: &[Handle],
        ) -> Result<Vec<Option<document::EntityType>>, String> {
            Ok(handles
                .iter()
                .map(|handle| self.entities.get(&handle.value()).cloned())
                .collect())
        }
        fn query_entities(&mut self, query: &str) -> Result<EntityPage, String> {
            let parsed: Value = serde_json::from_str(query).unwrap_or(Value::Null);
            let layer = parsed
                .get("layer")
                .and_then(Value::as_str)
                .map(str::to_string);
            let entities: Vec<document::EntityType> = self
                .entities
                .values()
                .filter(|entity| match &layer {
                    Some(pattern) => entity.common().layer.eq_ignore_ascii_case(pattern),
                    None => true,
                })
                .cloned()
                .collect();
            Ok(EntityPage {
                count: entities.len() as u64,
                entities,
                next_offset: None,
            })
        }
        fn bump_geometry(&mut self) {}
        fn read_record(&self, handle: Handle, app_name: &str) -> Option<&ExtendedDataRecord> {
            self.records.get(&(handle.value(), app_name.to_string()))
        }
        fn write_record(&mut self, handle: Handle, record: ExtendedDataRecord) -> bool {
            if !self.entities.contains_key(&handle.value()) {
                return false;
            }
            let app = record.application_name.clone();
            self.records.insert((handle.value(), app), record);
            true
        }
        fn remove_record(&mut self, handle: Handle, app_name: &str) -> bool {
            self.records
                .remove(&(handle.value(), app_name.to_string()))
                .is_some()
        }
        fn push_undo(&mut self, label: &str) {
            self.messages.push(format!("undo: {label}"));
        }
        fn set_dirty(&mut self) {}
        fn push_info(&mut self, msg: &str) {
            self.messages.push(msg.to_string());
        }
        fn push_output(&mut self, msg: &str) {
            self.messages.push(msg.to_string());
        }
        fn push_error(&mut self, msg: &str) {
            self.messages.push(msg.to_string());
        }
        fn start_interactive(&mut self, _command: Box<dyn crate::InteractiveCommand>) {
            self.interactive_started = true;
        }
        fn plugin_state_any(&self, _plugin_id: &str) -> Option<&(dyn Any + Send + Sync)> {
            None
        }
        fn plugin_state_any_mut(
            &mut self,
            _plugin_id: &str,
        ) -> Option<&mut (dyn Any + Send + Sync)> {
            None
        }
        fn ensure_plugin_state_any(
            &mut self,
            _plugin_id: &'static str,
            _init: &mut dyn FnMut() -> Box<dyn Any + Send + Sync>,
        ) -> Option<&mut (dyn Any + Send + Sync)> {
            None
        }
        fn document_reader(&self) -> Box<dyn DocumentReader + '_> {
            Box::new(FakeReader {
                entities: &self.entities,
            })
        }
        fn selection(&self) -> Vec<Handle> {
            self.selection.clone()
        }
        fn set_selection(&mut self, handles: &[Handle]) -> Result<(), String> {
            self.selection = handles.to_vec();
            Ok(())
        }
        fn add_layer(&mut self, _config: LayerConfig) -> Option<Handle> {
            Some(Handle::new(1))
        }
        fn create_xrecord(
            &mut self,
            _dictionary_path: &[&str],
            name: &str,
            entries: Vec<XRecordEntry>,
        ) -> Result<Handle, String> {
            self.xrecords.insert(name.to_string(), chunks(entries));
            Ok(Handle::new(1))
        }
        fn read_xrecord(
            &self,
            _dictionary_path: &[&str],
            name: &str,
        ) -> Result<Vec<XRecordEntry>, String> {
            match self.xrecords.get(name) {
                Some(chunks) => Ok(chunks
                    .iter()
                    .map(|bytes| XRecordEntry::new(310, XRecordValue::Chunk(bytes.clone())))
                    .collect()),
                None => Err(format!("record {name} not found")),
            }
        }
        fn update_xrecord(
            &mut self,
            _dictionary_path: &[&str],
            name: &str,
            entries: Vec<XRecordEntry>,
        ) -> Result<Handle, String> {
            self.xrecords.insert(name.to_string(), chunks(entries));
            Ok(Handle::new(1))
        }
    }

    fn chunks(entries: Vec<XRecordEntry>) -> Vec<Vec<u8>> {
        entries
            .into_iter()
            .filter_map(|entry| match entry.value {
                XRecordValue::Chunk(bytes) => Some(bytes),
                _ => None,
            })
            .collect()
    }

    fn circle(handle: u64, x: f64, y: f64, layer: &str) -> document::EntityType {
        let mut circle = document::Circle::new();
        circle.center = document::Vector3::new(x, y, 0.0);
        circle.radius = 0.5;
        circle.common.handle = Handle::new(handle);
        circle.common.layer = layer.to_string();
        document::EntityType::Circle(circle)
    }

    fn call_json(host: &mut FakeHost, name: &str, args: Value) -> Result<Value, String> {
        let text = call(host, name, &args.to_string())?;
        serde_json::from_str(&text).map_err(|error| format!("resposta não é JSON: {error}"))
    }

    // ---------------------------------------------------------------------
    // Definições e argumentos
    // ---------------------------------------------------------------------

    #[test]
    fn tool_definitions_are_unique_and_have_object_schemas() {
        let tools = definitions();
        let mut names = std::collections::BTreeSet::new();
        for tool in &tools {
            assert!(
                names.insert(tool.name.clone()),
                "nome duplicado {}",
                tool.name
            );
            assert!(!tool.description.trim().is_empty());
            let schema: Value =
                serde_json::from_str(&tool.input_schema).expect("schema precisa ser JSON");
            assert_eq!(schema["type"], "object", "{} não é objeto", tool.name);
            assert!(
                tool.name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
                "{} não segue [a-z0-9_]",
                tool.name
            );
        }
        for expected in [
            "project_get",
            "board_upsert",
            "circuit_upsert",
            "point_assign",
            "calculate",
            "verify",
            "report_export",
            "tag_points",
            "diagram_draw",
            "conduit_upsert",
            "import_layers",
            "import_json",
            "export_json",
        ] {
            assert!(names.contains(expected), "falta a ferramenta {expected}");
        }
    }

    #[test]
    fn handles_accept_decimal_and_hexadecimal() {
        assert_eq!(parse_handle(&json!(42)).unwrap().value(), 42);
        assert_eq!(parse_handle(&json!("0x2A")).unwrap().value(), 42);
        assert_eq!(parse_handle(&json!("2A")).unwrap().value(), 42);
        assert!(parse_handle(&json!("zz")).is_err());
        assert!(parse_handle(&json!(-1)).is_err());
    }

    #[test]
    fn required_arguments_are_reported_by_name() {
        let args = parse_args("{}").unwrap();
        assert!(required_text(&args, "id").unwrap_err().contains("id"));
        assert_eq!(text_arg(&args, "id").unwrap(), None);
        assert!(parse_args("[1]").is_err());
        assert!(parse_args("não é json").is_err());
    }

    // ---------------------------------------------------------------------
    // Modelo
    // ---------------------------------------------------------------------

    fn args(text: &str) -> Map<String, Value> {
        parse_args(text).unwrap()
    }

    #[test]
    fn board_upsert_creates_updates_and_rejects_cycles() {
        let mut project = ElectricalProject::default();
        let (main, created) = apply_board_args(
            &mut project,
            &args(
                r#"{"id":"QD1","name":"Quadro geral","phases":3,"main_breaker_a":63,
                       "dps":{"kind":"type2","in_ka":40,"up_kv":1.5,"poles":4}}"#,
            ),
        )
        .unwrap();
        assert_eq!(main, "QD1");
        assert!(created);
        assert_eq!(project.boards[0].phases, 3);
        assert_eq!(project.boards[0].dps.kind, DpsKind::Type2);
        assert_eq!(project.boards[0].main_breaker_a, Some(63.0));

        let (child, _) = apply_board_args(
            &mut project,
            &args(r#"{"id":"QD2","name":"Quadro de apartamentos","parent_id":"QD1"}"#),
        )
        .unwrap();
        assert_eq!(child, "QD2");
        assert_eq!(project.boards[1].parent_id.as_deref(), Some("QD1"));

        // Auto-id quando o id é omitido.
        let (auto, created) =
            apply_board_args(&mut project, &args(r#"{"name":"Quadro 3"}"#)).unwrap();
        assert!(created);
        assert_eq!(auto, "QD3");

        let error =
            apply_board_args(&mut project, &args(r#"{"id":"QD1","parent_id":"QD2"}"#)).unwrap_err();
        assert!(error.contains("circular"), "erro inesperado: {error}");

        let error =
            apply_board_args(&mut project, &args(r#"{"id":"QD1","phases":5}"#)).unwrap_err();
        assert!(error.contains("fases"));

        // Atualização não pode mudar fases para inválido, mas também não pode
        // criar um quadro novo silenciosamente.
        let (id, created) =
            apply_board_args(&mut project, &args(r#"{"id":"QD2","main_breaker_a":40}"#)).unwrap();
        assert!(!created);
        assert_eq!(id, "QD2");
        assert_eq!(project.boards[1].main_breaker_a, Some(40.0));
    }

    #[test]
    fn circuit_upsert_builds_dr_switch_and_wiring() {
        let mut project = ElectricalProject {
            default_voltage_v: Some(220.0),
            ..ElectricalProject::default()
        };
        project.boards.push(Board::new("QD1", "Geral"));

        let (id, created) = apply_circuit_args(
            &mut project,
            &args(
                r#"{"id":"C1","name":"Iluminação social","kind":"iluminacao","board_id":"QD1",
                    "length_m":18.5,"method":"B1","insulation":"pvc","grouped_circuits":1,
                    "has_dr":true,"dr":{"sensitivity_ma":30,"poles":2},
                    "switch":{"mode":"three_way","points":2}}"#,
            ),
        )
        .unwrap();
        assert_eq!(id, "C1");
        assert!(created);
        let circuit = project.find_circuit("C1").unwrap();
        assert_eq!(circuit.kind, CircuitKind::Iluminacao);
        assert_eq!(circuit.switch.mode, SwitchMode::ThreeWay);
        assert!(circuit.has_dr);
        assert_eq!(circuit.effective_dr().unwrap().sensitivity_ma, 30);
        let wiring = circuit.effective_wiring();
        assert_eq!(wiring.phases, 1);
        assert_eq!(wiring.returns, 1);
        // Comutação declarada sem wiring explícito assume os viajantes do modo.
        assert_eq!(wiring.travellers, 2);

        // Edição preserva campos omitidos e invalida o cálculo.
        let revision = project.revision;
        apply_circuit_args(&mut project, &args(r#"{"id":"C1","length_m":25}"#)).unwrap();
        assert_eq!(project.find_circuit("C1").unwrap().length_m, 25.0);
        assert!(project.revision > revision);
        assert_eq!(
            project.find_circuit("C1").unwrap().switch.mode,
            SwitchMode::ThreeWay
        );

        let error = apply_circuit_args(
            &mut project,
            &args(r#"{"id":"C1","switch":{"mode":"four_way","points":2}}"#),
        )
        .unwrap_err();
        assert!(
            error.contains("four-way") || error.contains("interruptores"),
            "{error}"
        );

        let error =
            apply_circuit_args(&mut project, &args(r#"{"id":"C1","board_id":"QD9"}"#)).unwrap_err();
        assert!(error.contains("QD9"), "{error}");
    }

    #[test]
    fn circuit_upsert_accepts_demand_factor_and_feeder_link() {
        let mut project = ElectricalProject {
            default_voltage_v: Some(220.0),
            ..ElectricalProject::default()
        };
        project.boards.push(Board::new("QG1", "Geral"));
        project.boards.push(Board::new("QD1", "Distribuição"));

        apply_circuit_args(
            &mut project,
            &args(r#"{"id":"AL","length_m":10,"feeds_board_id":"QD1"}"#),
        )
        .unwrap();
        apply_circuit_args(
            &mut project,
            &args(r#"{"id":"C1","length_m":10,"demand_factor":0.8}"#),
        )
        .unwrap();

        assert_eq!(project.circuits[0].feeds_board_id.as_deref(), Some("QD1"));
        assert_eq!(project.circuits[1].demand_factor, Some(0.8));

        let error = apply_circuit_args(
            &mut project,
            &args(r#"{"id":"C2","length_m":5,"feeds_board_id":"QDX"}"#),
        )
        .unwrap_err();
        assert!(error.contains("QDX"), "{error}");

        let error = apply_circuit_args(
            &mut project,
            &args(r#"{"id":"C3","length_m":5,"demand_factor":1.5}"#),
        )
        .unwrap_err();
        assert!(error.contains("demand_factor"), "{error}");
    }

    #[test]
    fn conduit_is_counted_once_when_shared() {
        let mut project = ElectricalProject {
            default_voltage_v: Some(220.0),
            ..ElectricalProject::default()
        };
        project.boards.push(Board::new("QD1", "Geral"));
        let mut circuit = Circuit {
            id: "C1".to_string(),
            name: "Iluminação".to_string(),
            kind: CircuitKind::Iluminacao,
            board_id: Some("QD1".to_string()),
            phase: Phase::Auto,
            voltage: CircuitVoltage::ProjectDefault,
            length_m: 30.0,
            method: InstallationMethod::B1,
            insulation: Insulation::Pvc,
            grouped_circuits: 1,
            breaker_a: None,
            has_dr: false,
dr: None,
            demand_factor: None,
            feeds_board_id: None,
            switch: SwitchSpec::default(),
            notes: String::new(),
            wiring: None,
        };
        project.circuits.push(circuit.clone());
        circuit.id = "C2".to_string();
        project.circuits.push(circuit);

        let (id, created) = apply_conduit_args(
            &mut project,
            &args(r#"{"from":"QD1","to":"CAIXA-1","length_m":12.5,"circuits":["C1","C2"]}"#),
        )
        .unwrap();
        assert!(created);
        assert_eq!(id, "T1");
        assert_eq!(project.conduits[0].circuits.len(), 2);

        let error = apply_conduit_args(&mut project, &args(r#"{"id":"T1","circuits":["C9"]}"#))
            .unwrap_err();
        assert!(error.contains("C9"), "{error}");

        let quantities = crate::quantities::compute(&project);
        // Dois circuitos, um trecho: o eletroduto entra uma única vez.
        assert!(!quantities.conduit_is_floor);
        assert_eq!(quantities.conduit_lines.len(), 1);
        assert!((quantities.conduit_m - 12.5).abs() < 0.01);
    }

    #[test]
    fn circuit_delete_refuses_when_points_are_linked() {
        let mut host = FakeHost::new(vec![circle(10, 0.0, 0.0, "LUMINARIA")]);
        call_json(
            &mut host,
            "project_set",
            json!({"name":"Casa","voltage_v":220.0}),
        )
        .unwrap();
        call_json(
            &mut host,
            "board_upsert",
            json!({"id":"QD1","name":"Geral"}),
        )
        .unwrap();
        call_json(
            &mut host,
            "circuit_upsert",
            json!({"id":"C1","name":"Iluminação","length_m":10}),
        )
        .unwrap();
        call_json(
            &mut host,
            "point_assign",
            json!({"circuit_id":"C1","kind":"luminaria","power_w":60,"handles":[10]}),
        )
        .unwrap();

        let error = call_json(&mut host, "circuit_delete", json!({"id":"C1"})).unwrap_err();
        assert!(error.contains("ponto"), "{error}");
    }

    // ---------------------------------------------------------------------
    // Ciclo completo sem GUI
    // ---------------------------------------------------------------------

    #[test]
    fn headless_flow_from_empty_document_to_reports_and_reload() {
        let mut host = FakeHost::new(vec![
            circle(0x10, 0.0, 0.0, "LUMINARIA"),
            circle(0x11, 5.0, 0.0, "LUMINARIA"),
            circle(0x12, 10.0, 0.0, "TOMADA"),
        ]);

        call_json(
            &mut host,
            "project_set",
            json!({"name":"Residência modelo","voltage_v":220.0,"system":"monofasico"}),
        )
        .unwrap();
        let board = call_json(
            &mut host,
            "board_upsert",
            json!({"id":"QD1","name":"Quadro de distribuição","phases":1,"main_breaker_a":40}),
        )
        .unwrap();
        assert_eq!(board["board_id"], "QD1");

        call_json(
            &mut host,
            "circuit_upsert",
            json!({"id":"C1","name":"Iluminação social","kind":"iluminacao",
                   "board_id":"QD1","length_m":20,"method":"B1"}),
        )
        .unwrap();
        call_json(
            &mut host,
            "circuit_upsert",
            json!({"id":"C2","name":"TUG cozinha","kind":"tug","board_id":"QD1",
                   "length_m":15,"has_dr":true}),
        )
        .unwrap();

        let assigned = call_json(
            &mut host,
            "point_assign",
            json!({"circuit_id":"C1","kind":"luminaria","power_w":60,
                   "handles":["10","0x11"]}),
        )
        .unwrap();
        assert_eq!(assigned["assigned"].as_array().unwrap().len(), 2);

        let assigned = call_json(
            &mut host,
            "point_assign",
            json!({"circuit_id":"C2","kind":"tomada","power_w":1200,
                   "power_factor":1.0,"handles":[18],"wet_area":true}),
        )
        .unwrap();
        assert_eq!(assigned["kind"], "tomada_2pt");

        let calc = call_json(&mut host, "calculate", json!({})).unwrap();
        assert_eq!(calc["circuits_calculated"], 2);
        let rows = calc["results"].as_array().unwrap();
        assert!(rows.iter().any(|row| row["circuit_id"] == "C1"));
        assert!(rows.iter().any(|row| row["status"] != "PENDENTE"));

        let verify = call_json(&mut host, "verify", json!({})).unwrap();
        assert!(verify["findings"].is_array());
        // O XDATA existe nas três entidades: nenhum achado PT-001.
        assert!(!verify["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| finding["code"] == "PT-001"));

        let tagged = call_json(&mut host, "tag_points", json!({})).unwrap();
        assert_eq!(tagged["layer"], drafting::TAG_LAYER);
        assert_eq!(tagged["created"], 3);
        // Repetir substitui as etiquetas anteriores na camada.
        let tagged = call_json(&mut host, "tag_points", json!({})).unwrap();
        assert_eq!(tagged["replaced"], 3);

        let diagram = call_json(
            &mut host,
            "diagram_draw",
            json!({"board_id":"QD1","mode":"unifilar","origin":[100,50,0]}),
        )
        .unwrap();
        assert!(diagram["created"].as_u64().unwrap() > 0);
        assert!(
            !host.interactive_started,
            "a ferramenta não deve abrir comando interativo"
        );

        let multifilar = call_json(
            &mut host,
            "diagram_draw",
            json!({"board_id":"QD1","mode":"multifilar"}),
        )
        .unwrap();
        assert!(multifilar["created"].as_u64().unwrap() > 0);

        // Relatórios em pasta própria do teste.
        let dir = std::env::temp_dir().join(format!("elec-tools-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let base = dir.join("memorial");
        let reports = call_json(
            &mut host,
            "report_export",
            json!({"path": base.display().to_string()}),
        )
        .unwrap();
        let files: Vec<String> = reports["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|file| file.as_str().unwrap().to_string())
            .collect();
        assert_eq!(files.len(), 4);
        for file in &files {
            let meta = std::fs::metadata(file).expect("arquivo exportado");
            assert!(meta.len() > 0, "{file} vazio");
        }
        let summary_csv = std::fs::read_to_string(dir.join("memorial.csv")).unwrap();
        assert!(summary_csv.contains("C1"));
        let _ = std::fs::remove_dir_all(&dir);

        // Reabrir: o XRecord guarda o mesmo modelo e o cálculo continua atual.
        let reloaded = host.stored_project();
        assert_eq!(reloaded.project_name, "Residência modelo");
        assert_eq!(reloaded.circuits.len(), 2);
        assert_eq!(reloaded.points.len(), 3);
        assert!(reloaded.is_calculation_current());

        // Exportar/reimportar JSON preserva o modelo.
        let exported = call_json(&mut host, "export_json", json!({})).unwrap();
        let json_project = exported["project"].clone();
        let imported = call_json(&mut host, "import_json", json!({"json": json_project})).unwrap();
        assert_eq!(imported["imported"], true);
        assert_eq!(imported["summary"]["circuits"], 2);

        // JSON com circuito órfão é recusado antes de gravar.
        let mut broken = exported["project"].clone();
        broken["circuits"][0]["board_id"] = json!("QD9");
        let error = call_json(&mut host, "import_json", json!({"json": broken})).unwrap_err();
        assert!(error.contains("QD9"), "{error}");
    }

    #[test]
    fn import_layers_classifies_and_can_dry_run() {
        let mut host = FakeHost::new(vec![
            circle(0x20, 0.0, 0.0, "LUMINARIA_SOCIAL"),
            circle(0x21, 4.0, 0.0, "TOMADA_BANHEIRO_UMIDA"),
            circle(0x22, 8.0, 0.0, "MOBILIARIO"),
        ]);
        call_json(
            &mut host,
            "project_set",
            json!({"name":"Casa","voltage_v":220}),
        )
        .unwrap();
        call_json(
            &mut host,
            "board_upsert",
            json!({"id":"QD1","name":"Geral"}),
        )
        .unwrap();
        call_json(
            &mut host,
            "circuit_upsert",
            json!({"id":"C1","name":"Iluminação","length_m":12}),
        )
        .unwrap();

        let dry = call_json(
            &mut host,
            "import_layers",
            json!({"circuit_id":"C1","dry_run":true}),
        )
        .unwrap();
        assert_eq!(dry["assigned"], 2);
        assert_eq!(dry["skipped"], 1);
        assert_eq!(host.stored_project().points.len(), 0);

        let done = call_json(
            &mut host,
            "import_layers",
            json!({"circuit_id":"C1","power_w":40}),
        )
        .unwrap();
        assert_eq!(done["assigned"], 2);
        let project = host.stored_project();
        assert_eq!(project.points.len(), 2);
        let bathroom = project
            .points
            .iter()
            .find(|point| point.kind == PointKind::Tomada2Pt)
            .expect("tomada importada");
        assert!(bathroom.wet_area);
        assert_eq!(bathroom.power_w, 40.0);
    }

    #[test]
    fn switch_points_use_zero_power_and_close_the_command_rule() {
        let mut host = FakeHost::new(vec![
            circle(0x30, 0.0, 0.0, "INTERRUPTOR"),
            circle(0x31, 2.0, 0.0, "INTERRUPTOR"),
            circle(0x32, 4.0, 0.0, "LUMINARIA"),
        ]);
        call_json(
            &mut host,
            "project_set",
            json!({"name":"Casa","voltage_v":220}),
        )
        .unwrap();
        call_json(
            &mut host,
            "board_upsert",
            json!({"id":"QD1","name":"Geral"}),
        )
        .unwrap();
        call_json(
            &mut host,
            "circuit_upsert",
            json!({"id":"C1","name":"Iluminação da sala","length_m":12,
                   "switch":{"mode":"three_way","points":2}}),
        )
        .unwrap();

        // Interruptor não consome: potência padrão 0 W precisa ser aceita.
        let switched = call_json(
            &mut host,
            "point_assign",
            json!({"circuit_id":"C1","kind":"interruptor","handles":[0x30,0x31]}),
        )
        .unwrap();
        assert_eq!(switched["assigned"].as_array().unwrap().len(), 2);
        call_json(
            &mut host,
            "point_assign",
            json!({"circuit_id":"C1","kind":"luminaria","power_w":60,"handles":[0x32]}),
        )
        .unwrap();
        call_json(&mut host, "calculate", json!({})).unwrap();

        let verify = call_json(&mut host, "verify", json!({})).unwrap();
        let codes: Vec<&str> = verify["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|finding| finding["code"].as_str())
            .collect();
        assert!(
            !codes.contains(&"CMD-003"),
            "CMD-003 não deveria aparecer: {codes:?}"
        );
        assert!(
            !codes.contains(&"CMD-002"),
            "CMD-002 não deveria aparecer: {codes:?}"
        );

        let project = host.stored_project();
        let switches: Vec<&ElectricalPoint> = project
            .points
            .iter()
            .filter(|point| point.kind == PointKind::Interruptor)
            .collect();
        assert_eq!(switches.len(), 2);
        assert!(switches.iter().all(|point| point.power_w == 0.0));
    }

    fn line_entity(
        handle: u64,
        from: (f64, f64),
        to: (f64, f64),
        layer: &str,
    ) -> document::EntityType {
        let mut line = document::Line::new();
        line.start = document::Vector3::new(from.0, from.1, 0.0);
        line.end = document::Vector3::new(to.0, to.1, 0.0);
        line.common.handle = Handle::new(handle);
        line.common.layer = layer.to_string();
        document::EntityType::Line(line)
    }

    fn block_entity(handle: u64, block: &str, x: f64, y: f64, layer: &str) -> document::EntityType {
        let mut insert =
            document::acadrust::entities::Insert::new(block, document::Vector3::new(x, y, 0.0));
        insert.common.handle = Handle::new(handle);
        insert.common.layer = layer.to_string();
        document::EntityType::Insert(insert)
    }

    fn comfort_project(host: &mut FakeHost) {
        call_json(host, "project_set", json!({"name":"Casa","voltage_v":220})).unwrap();
        call_json(host, "board_upsert", json!({"id":"QD1","name":"Geral"})).unwrap();
        call_json(
            host,
            "circuit_upsert",
            json!({"id":"C1","name":"Iluminação","length_m":10}),
        )
        .unwrap();
    }

    #[test]
    fn conduit_measures_geometry_and_tags_conductors() {
        let mut host = FakeHost::new(vec![
            line_entity(0x40, (0.0, 0.0), (3.0, 0.0), "EL-Condutos (Baixa)"),
            line_entity(0x41, (3.0, 0.0), (3.0, 2.0), "EL-Condutos (Baixa)"),
        ]);
        comfort_project(&mut host);

        let run = call_json(
            &mut host,
            "conduit_upsert",
            json!({"from":"QD1","to":"CAIXA-1","handles":[0x40,0x41],
                   "circuits":["C1"],"level":"Baixa"}),
        )
        .unwrap();
        assert_eq!(run["conduit_id"], "T1");
        let project = host.stored_project();
        let stored = project.find_conduit("T1").unwrap();
        assert_eq!(stored.handles, vec![0x40, 0x41]);
        assert_eq!(stored.level, "Baixa");
        assert!((stored.length_m - 5.0).abs() < 0.001, "{}", stored.length_m);

        // Sem cálculo o rótulo informa a seção pendente; com cálculo, a seção.
        let tag = call_json(&mut host, "conduit_tag", json!({})).unwrap();
        assert_eq!(tag["layer"], drafting::CONDUIT_LAYER);
        assert!(tag["created"].as_u64().unwrap() >= 2);
        let texts: Vec<String> = host
            .entities
            .values()
            .filter(|entity| entity.common().layer == drafting::CONDUIT_LAYER)
            .filter_map(|entity| match entity {
                document::EntityType::Text(text) => Some(text.value.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts
                .iter()
                .any(|text| text.contains("T1") && text.contains("5,0 m")),
            "{texts:?}"
        );
        assert!(
            texts.iter().any(|text| text.contains("C1 · 1F+N+PE+1R")),
            "{texts:?}"
        );
        // Indicação simbólica: um traço por condutor (4) + especificação.
        let ticks = host
            .entities
            .values()
            .filter(|entity| entity.common().layer == drafting::CONDUIT_LAYER)
            .filter(|entity| matches!(entity, document::EntityType::Line(_)))
            .count();
        assert_eq!(ticks, 4, "traços de condutor no trecho");
        assert!(texts.iter().any(|text| text.contains("PVC Ø")), "{texts:?}");
    }

    #[test]
    fn conduit_mark_creates_runs_from_layers_without_endpoints() {
        let mut host = FakeHost::new(vec![
            line_entity(0xA0, (0.0, 0.0), (3.0, 0.0), "EL-Condutos (Baixa)"),
            line_entity(0xA1, (3.0, 0.0), (5.0, 0.0), "EL-Condutos (Baixa)"),
            line_entity(0xA2, (0.0, 5.0), (4.0, 5.0), "EL-Condutos (Teto)"),
        ]);
        comfort_project(&mut host);
        // Sem varredura ampla no host de teste: configura a camada exata.
        call_json(
            &mut host,
            "project_set",
            json!({"conduit_layers":["EL-Condutos (Baixa)"]}),
        )
        .unwrap();

        let marked = call_json(&mut host, "conduit_mark", json!({})).unwrap();
        assert_eq!(marked["created"], 2);
        assert_eq!(marked["runs"], 2);
        assert_eq!(marked["scanned"], 2);
        let project = host.stored_project();
        assert!(project
            .conduits
            .iter()
            .all(|run| run.from.is_empty() && run.to.is_empty()));
        assert!(project
            .conduits
            .iter()
            .all(|run| run.level == "Baixa" && run.handles.len() == 1));
        let total: f64 = project.conduits.iter().map(|run| run.length_m).sum();
        assert!((total - 5.0).abs() < 0.001);

        // Repetir nos mesmos handles atualiza, não duplica; com circuito, atribui.
        let again = call_json(
            &mut host,
            "conduit_mark",
            json!({"handles":[0xA0],"circuit_id":"C1"}),
        )
        .unwrap();
        assert_eq!(again["created"], 0);
        assert_eq!(again["updated"], 1);
        assert_eq!(again["runs"], 2);
        let project = host.stored_project();
        let assigned = project
            .conduits
            .iter()
            .find(|run| run.handles == vec![0xA0])
            .unwrap();
        assert_eq!(assigned.circuits, vec!["C1".to_string()]);

        // A indicação funciona para trecho sem circuito (só o cabeçalho) e para
        // trecho com circuito (traços + etiqueta).
        let tag = call_json(&mut host, "conduit_tag", json!({})).unwrap();
        assert_eq!(tag["tagged"], 2);
        assert!(!tag["skipped"].as_array().unwrap().contains(&json!("T1")));
    }

    #[test]
    fn conduit_tag_without_geometry_is_a_clear_error() {
        let mut host = FakeHost::new(Vec::new());
        comfort_project(&mut host);
        call_json(
            &mut host,
            "conduit_upsert",
            json!({"from":"QD1","to":"CX","length_m":5,"circuits":["C1"]}),
        )
        .unwrap();
        let error = call_json(&mut host, "conduit_tag", json!({})).unwrap_err();
        assert!(error.contains("geometria"), "{error}");
    }

    #[test]
    fn deleting_circuit_after_block_conversion_cleans_orphans() {
        let mut host = FakeHost::new(vec![
            circle(0x50, 0.0, 0.0, "EL-Tomadas"),
            circle(0x51, 2.0, 0.0, "EL-Tomadas"),
        ]);
        comfort_project(&mut host);
        call_json(
            &mut host,
            "point_assign",
            json!({"circuit_id":"C1","kind":"tomada_2pt","handles":[0x50,0x51]}),
        )
        .unwrap();
        // Agrupar num bloco apaga as entidades originais.
        host.entities.remove(&0x50);
        host.entities.remove(&0x51);

        let deleted = call_json(&mut host, "circuit_delete", json!({"id":"C1"})).unwrap();
        assert_eq!(deleted["points_removed"], 2);
        assert_eq!(deleted["orphan_points_removed"], 2);
        assert_eq!(deleted["live_points_cleared"], 0);
        let project = host.stored_project();
        assert!(project.circuits.is_empty());
        assert!(project.points.is_empty());
    }

    #[test]
    fn deleting_circuit_with_live_points_requires_force() {
        let mut host = FakeHost::new(vec![circle(0x60, 0.0, 0.0, "EL-Tomadas")]);
        comfort_project(&mut host);
        call_json(
            &mut host,
            "point_assign",
            json!({"circuit_id":"C1","kind":"tomada_2pt","handles":["0x60"]}),
        )
        .unwrap();

        let error = call_json(&mut host, "circuit_delete", json!({"id":"C1"})).unwrap_err();
        assert!(error.contains("force"), "{error}");

        let forced =
            call_json(&mut host, "circuit_delete", json!({"id":"C1","force":true})).unwrap();
        assert_eq!(forced["live_links_cleared"], 1);
        assert!(host.records.is_empty(), "XDATA do ponto deve sair junto");
        assert!(host.stored_project().points.is_empty());
    }

    #[test]
    fn point_assign_records_block_name_and_can_require_blocks() {
        let mut host = FakeHost::new(vec![
            block_entity(0x70, "TOMADA_2P_T", 0.0, 0.0, "EL-Tomadas"),
            line_entity(0x71, (1.0, 0.0), (2.0, 0.0), "EL-Tomadas"),
        ]);
        comfort_project(&mut host);

        let assigned = call_json(
            &mut host,
            "point_assign",
            json!({"circuit_id":"C1","kind":"tomada_2pt","handles":[0x70]}),
        )
        .unwrap();
        assert_eq!(assigned["assigned"][0], "70");
        let project = host.stored_project();
        assert_eq!(project.points[0].entity_type, "TOMADA_2P_T");

        let error = call_json(
            &mut host,
            "point_assign",
            json!({"circuit_id":"C1","kind":"tomada_2pt","handles":[0x71],
                   "require_block":true}),
        )
        .unwrap_err();
        assert!(error.contains("71"), "{error}");
        assert_eq!(host.stored_project().points.len(), 1);
    }

    #[test]
    fn grouped_symbol_is_one_point_with_all_handles() {
        let mut host = FakeHost::new(vec![
            line_entity(0x90, (0.0, 0.0), (1.0, 0.0), "EL-Interruptor"),
            circle(0x91, 1.0, 0.0, "EL-Interruptor"),
            line_entity(0x92, (1.5, 0.0), (2.0, 0.0), "EL-Interruptor"),
        ]);
        comfort_project(&mut host);

        let assigned = call_json(
            &mut host,
            "point_assign",
            json!({"circuit_id":"C1","kind":"interruptor","handles":[0x90,0x91,0x92],
                   "group":true}),
        )
        .unwrap();
        assert_eq!(assigned["grouped"], true);
        assert_eq!(assigned["points"], 1);
        let project = host.stored_project();
        assert_eq!(project.points.len(), 1);
        assert_eq!(project.points[0].handles, vec![0x90, 0x91, 0x92]);
        assert_eq!(host.records.len(), 3, "XDATA em cada entidade do símbolo");

        // A etiqueta ancora no primeiro handle e repete o vínculo.
        let tagged = call_json(&mut host, "tag_points", json!({})).unwrap();
        assert_eq!(tagged["created"], 1);

        // Com as três entidades vivas, a exclusão exige força.
        let error = call_json(&mut host, "circuit_delete", json!({"id":"C1"})).unwrap_err();
        assert!(error.contains("force"), "{error}");
        let forced =
            call_json(&mut host, "circuit_delete", json!({"id":"C1","force":true})).unwrap();
        assert_eq!(forced["live_links_cleared"], 3);
        assert_eq!(forced["live_points_cleared"], 1);
        assert!(host.records.is_empty());
        assert!(host.stored_project().points.is_empty());
    }

    #[test]
    fn symbols_set_switches_between_block_and_builtin_library() {
        let mut host = FakeHost::new(Vec::new());
        comfort_project(&mut host);

        let set = call_json(
            &mut host,
            "symbols_set",
            json!({"role":"luminaria","block":"LUM_LED"}),
        )
        .unwrap();
        assert_eq!(set["block"], "LUM_LED");
        assert_eq!(host.stored_project().symbols["luminaria"], "LUM_LED");

        // O unifilar passa a referenciar o bloco declarado.
        call_json(
            &mut host,
            "diagram_draw",
            json!({"board_id":"QD1","mode":"unifilar","origin":[0,0,0]}),
        )
        .unwrap();
        assert!(host.entities.values().any(|entity| matches!(
            entity,
            document::EntityType::Insert(insert) if insert.block_name == "LUM_LED"
        )));

        // Sem bloco, volta à biblioteca vetorial interna (círculo em cruz).
        call_json(&mut host, "symbols_set", json!({"role":"luminaria"})).unwrap();
        assert!(host.stored_project().symbols.is_empty());
        call_json(
            &mut host,
            "diagram_draw",
            json!({"board_id":"QD1","mode":"unifilar","origin":[0,0,0]}),
        )
        .unwrap();
        assert!(host
            .entities
            .values()
            .filter(|entity| entity.common().layer == drafting::UNIFILAR_LAYER)
            .any(|entity| matches!(entity, document::EntityType::Circle(_))));

        let error = call_json(&mut host, "symbols_set", json!({"role":"tomada_x"})).unwrap_err();
        assert!(error.contains("papel"), "{error}");
    }

    #[test]
    fn unknown_tool_is_an_error() {
        let mut host = FakeHost::new(Vec::new());
        let error = call(&mut host, "nope", "{}").unwrap_err();
        assert!(error.contains("desconhecida"));
    }
}
