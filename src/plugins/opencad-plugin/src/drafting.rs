//! Geometria derivada do modelo: etiquetas de circuito nos pontos e
//! diagrama unifilar esquemático do quadro.
//!
//! Nada aqui decide o projeto: as entidades são desenhadas a partir do modelo
//! já calculado, em camadas próprias, e podem ser apagadas/regeneradas sem
//! tocar nas entidades originais do desenho.

use document::{Circle, EntityType, Handle, Line, Text, Vector3};

use crate::electrical_model::{Board, ElectricalProject, Phase};

pub const TAG_LAYER: &str = "ELEC-ETIQUETAS";
pub const UNIFILAR_LAYER: &str = "ELEC-UNIFILAR";

const TAG_HEIGHT: f64 = 2.5;
const TAG_OFFSET: f64 = 1.5;
const UNIFILAR_TEXT: f64 = 2.5;
const UNIFILAR_SPACING: f64 = 8.0;
const UNIFILAR_BRANCH: f64 = 48.0;

/// Ponto de referência de uma entidade, para ancorar etiquetas.
/// Devolve `None` para tipos sem posição simples (blocos complexos, malhas).
pub fn anchor_of(entity: &EntityType) -> Option<[f64; 3]> {
    match entity {
        EntityType::Point(point) => Some([point.location.x, point.location.y, point.location.z]),
        EntityType::Circle(circle) => Some([circle.center.x, circle.center.y, circle.center.z]),
        EntityType::Arc(arc) => Some([arc.center.x, arc.center.y, arc.center.z]),
        EntityType::Text(text) => Some([
            text.insertion_point.x,
            text.insertion_point.y,
            text.insertion_point.z,
        ]),
        EntityType::MText(text) => Some([
            text.insertion_point.x,
            text.insertion_point.y,
            text.insertion_point.z,
        ]),
        EntityType::Line(line) => Some([line.start.x, line.start.y, line.start.z]),
        EntityType::Insert(insert) => Some([
            insert.insert_point.x,
            insert.insert_point.y,
            insert.insert_point.z,
        ]),
        EntityType::Ellipse(ellipse) => {
            Some([ellipse.center.x, ellipse.center.y, ellipse.center.z])
        }
        EntityType::LwPolyline(polyline) => polyline
            .vertices
            .first()
            .map(|vertex| [vertex.location.x, vertex.location.y, polyline.elevation]),
        _ => None,
    }
}

fn text_entity(at: [f64; 3], value: String, height: f64, layer: &str) -> EntityType {
    let mut text = Text::new();
    text.value = value;
    text.insertion_point = Vector3::new(at[0], at[1], at[2]);
    text.height = height;
    text.common.layer = layer.to_string();
    EntityType::Text(text)
}

fn line_entity(from: [f64; 3], to: [f64; 3], layer: &str) -> EntityType {
    let mut line = Line::new();
    line.start = Vector3::new(from[0], from[1], from[2]);
    line.end = Vector3::new(to[0], to[1], to[2]);
    line.common.layer = layer.to_string();
    EntityType::Line(line)
}

fn rectangle(corner: [f64; 3], width: f64, height: f64, layer: &str) -> Vec<EntityType> {
    let [x, y, z] = corner;
    let p1 = [x, y, z];
    let p2 = [x + width, y, z];
    let p3 = [x + width, y + height, z];
    let p4 = [x, y + height, z];
    vec![
        line_entity(p1, p2, layer),
        line_entity(p2, p3, layer),
        line_entity(p3, p4, layer),
        line_entity(p4, p1, layer),
    ]
}

/// Texto da etiqueta de um ponto: circuito e potência.
pub fn point_tag_text(project: &ElectricalProject, handle: u64) -> Option<String> {
    let point = project.point_by_handle(handle)?;
    let circuit = project.find_circuit(&point.circuit_id)?;
    Some(format!("{} · {:.0} W", circuit.id, point.power_w))
}

/// Etiquetas para as entidades já localizadas no desenho.
///
/// `anchors` vem do host (`entities_batch`), porque só ele conhece a geometria
/// atual de cada handle.
pub fn tag_entities(project: &ElectricalProject, anchors: &[(u64, [f64; 3])]) -> Vec<EntityType> {
    let mut entities = Vec::new();
    for (handle, anchor) in anchors {
        let Some(value) = point_tag_text(project, *handle) else {
            continue;
        };
        let at = [anchor[0] + TAG_OFFSET, anchor[1] + TAG_OFFSET, anchor[2]];
        entities.push(text_entity(at, value, TAG_HEIGHT, TAG_LAYER));
    }
    entities
}

/// Diagrama unifilar esquemático do quadro, a partir do ponto de inserção.
///
/// Layout: barramento vertical, disjuntor geral no topo e uma derivação por
/// circuito com disjuntor, seção, corrente e queda. É um desenho derivado —
/// a fonte continua sendo o modelo, não o diagrama.
pub fn unifilar_entities(
    project: &ElectricalProject,
    board: &Board,
    origin: [f64; 3],
) -> Vec<EntityType> {
    let [x, y, z] = origin;
    let circuits = project.board_circuits(&board.id);
    let rows = circuits.len().max(1);
    let bottom = y - UNIFILAR_SPACING * (rows as f64 + 1.0);
    let mut entities = Vec::new();

    let voltage = project
        .board_voltage(board)
        .map(|value| format!("{value:.0} V"))
        .unwrap_or_else(|| "tensão não configurada".into());
    let phases = project.board_phases(board);
    let phases_label = match phases {
        1 => "1F+N".to_string(),
        2 => "2F+N".to_string(),
        _ => "3F+N".to_string(),
    };
    entities.push(text_entity(
        [x, y + UNIFILAR_SPACING * 0.6, z],
        format!(
            "{} — {} — {} — {phases_label}",
            board.id, board.name, voltage
        ),
        UNIFILAR_TEXT * 1.3,
        UNIFILAR_LAYER,
    ));

    // Barramento.
    entities.push(line_entity([x, y, z], [x, bottom, z], UNIFILAR_LAYER));

    // Disjuntor geral.
    entities.extend(rectangle([x - 2.0, y - 2.0, z], 4.0, 3.0, UNIFILAR_LAYER));
    entities.push(text_entity(
        [x - 2.0, y - 5.5, z],
        match board.main_breaker_a {
            Some(value) => format!("Geral {value:.0} A"),
            None => "Geral —".to_string(),
        },
        UNIFILAR_TEXT,
        UNIFILAR_LAYER,
    ));
    if board.dps.is_declared() {
        entities.push(text_entity(
            [x + 4.0, y - 5.5, z],
            format!(
                "{} · {} kA · Up {} kV",
                board.dps.kind.label(),
                board.dps.in_ka,
                board.dps.up_kv
            ),
            UNIFILAR_TEXT,
            UNIFILAR_LAYER,
        ));
        entities.extend(symbol_entities(
            project,
            "dps",
            [x - 3.0, y - 8.5, z],
            UNIFILAR_LAYER,
        ));
    }

    for (index, circuit) in circuits.iter().enumerate() {
        let row_y = y - UNIFILAR_SPACING * (index as f64 + 1.0) - 2.0;
        let calc = project.calc_for(&circuit.id);
        let phase = circuit
            .phase
            .index()
            .map(|index| match index {
                0 => Phase::R,
                1 => Phase::S,
                _ => Phase::T,
            })
            .unwrap_or(Phase::Auto);
        let label = format!(
            "{} · {} · {} A · {} mm² · ΔU {}%{}",
            circuit.id,
            circuit.name,
            calc.map(|calc| format!("{:.1}", calc.current_a))
                .unwrap_or_else(|| "—".into()),
            calc.map(|calc| format!("{:.1}", calc.section_mm2))
                .unwrap_or_else(|| "—".into()),
            calc.map(|calc| format!("{:.2}", calc.voltage_drop_pct))
                .unwrap_or_else(|| "—".into()),
            if circuit.switch.mode == crate::electrical_model::SwitchMode::Simples {
                String::new()
            } else {
                format!(" · {}", circuit.switch.mode.label())
            },
        );
        entities.push(line_entity(
            [x, row_y, z],
            [x + UNIFILAR_BRANCH, row_y, z],
            UNIFILAR_LAYER,
        ));
        // Símbolo do disjuntor do circuito.
        entities.extend(rectangle(
            [x + 6.0, row_y - 1.0, z],
            3.5,
            2.0,
            UNIFILAR_LAYER,
        ));
        entities.push(text_entity(
            [x + 12.0, row_y - 0.8, z],
            format!("{} {}", phase.label(), label),
            UNIFILAR_TEXT,
            UNIFILAR_LAYER,
        ));
        // Componente comandado pelo circuito no fim da derivação.
        if let Some(role) = circuit_role(circuit.kind) {
            entities.extend(symbol_entities(
                project,
                role,
                [x + UNIFILAR_BRANCH - 3.0, row_y, z],
                UNIFILAR_LAYER,
            ));
        }
        if circuit.has_dr {
            entities.extend(symbol_entities(
                project,
                "dr",
                [x + 10.0, row_y - 3.8, z],
                UNIFILAR_LAYER,
            ));
        }
    }

    if circuits.is_empty() {
        entities.push(text_entity(
            [x + 6.0, y - UNIFILAR_SPACING - 2.0, z],
            "Quadro sem circuitos".to_string(),
            UNIFILAR_TEXT,
            UNIFILAR_LAYER,
        ));
    }

    entities
}

/// Diagrama multifilar esquemático: um traço por condutor do circuito.
///
/// O desenho é derivado da composição declarada (fases, neutro, PE, retornos
/// e viajantes) e do resultado do cálculo; não substitui o esquema detalhado
/// de cada trecho.
pub fn multifilar_entities(
    project: &ElectricalProject,
    board: &Board,
    origin: [f64; 3],
) -> Vec<EntityType> {
    let [x, y, z] = origin;
    let circuits = project.board_circuits(&board.id);
    let mut entities = Vec::new();
    let voltage = project
        .board_voltage(board)
        .map(|value| format!("{value:.0} V"))
        .unwrap_or_else(|| "tensão não configurada".into());
    entities.push(text_entity(
        [x, y + 6.0, z],
        format!("{} — {} — {} — MULTIFILAR", board.id, board.name, voltage),
        UNIFILAR_TEXT * 1.3,
        UNIFILAR_LAYER,
    ));
    if board.dps.is_declared() {
        entities.push(text_entity(
            [x, y + 2.0, z],
            format!(
                "{} · In {} kA · Up {} kV",
                board.dps.kind.label(),
                board.dps.in_ka,
                board.dps.up_kv
            ),
            UNIFILAR_TEXT,
            UNIFILAR_LAYER,
        ));
    }

    let mut row_y = y - 4.0;
    for circuit in circuits {
        let wiring = circuit.effective_wiring();
        let calc = project.calc_for(&circuit.id);
        let section = calc
            .map(|calc| format!("{:.1}", calc.section_mm2))
            .unwrap_or_else(|| "—".into());
        entities.push(text_entity(
            [x, row_y, z],
            format!("{} · {} · {} mm²", circuit.id, circuit.name, section),
            UNIFILAR_TEXT,
            UNIFILAR_LAYER,
        ));
        row_y -= 4.0;
        let mut conductors: Vec<(String, f64)> = Vec::new();
        for index in 0..wiring.phases {
            conductors.push((format!("F{}", index + 1), 3.0));
        }
        if wiring.neutral {
            conductors.push(("N".to_string(), 3.0));
        }
        if wiring.pe {
            conductors.push(("PE".to_string(), 2.0));
        }
        for index in 0..wiring.returns {
            conductors.push((format!("R{}", index + 1), 2.0));
        }
        for index in 0..wiring.travellers {
            conductors.push((format!("V{}", index + 1), 2.0));
        }
        for (label, _) in &conductors {
            entities.push(line_entity(
                [x, row_y, z],
                [x + UNIFILAR_BRANCH, row_y, z],
                UNIFILAR_LAYER,
            ));
            entities.push(text_entity(
                [x + UNIFILAR_BRANCH + 2.0, row_y - 0.8, z],
                label.clone(),
                UNIFILAR_TEXT * 0.8,
                UNIFILAR_LAYER,
            ));
            row_y -= 1.6;
        }
        entities.push(text_entity(
            [x, row_y - 1.0, z],
            format!(
                "{} condutor(es) · {} retorno(s) · {} viajante(s)",
                conductors.len(),
                wiring.returns,
                wiring.travellers
            ),
            UNIFILAR_TEXT * 0.9,
            UNIFILAR_LAYER,
        ));
        if let Some(role) = circuit_role(circuit.kind) {
            entities.extend(symbol_entities(
                project,
                role,
                [x + UNIFILAR_BRANCH - 3.0, row_y + 1.5, z],
                UNIFILAR_LAYER,
            ));
        }
        row_y -= UNIFILAR_SPACING;
    }
    if project.board_circuits(&board.id).is_empty() {
        entities.push(text_entity(
            [x, y - 6.0, z],
            "Quadro sem circuitos".to_string(),
            UNIFILAR_TEXT,
            UNIFILAR_LAYER,
        ));
    }
    entities
}

fn circle_entity(center: [f64; 3], radius: f64, layer: &str) -> EntityType {
    let mut circle = Circle::new();
    circle.center = Vector3::new(center[0], center[1], center[2]);
    circle.radius = radius;
    circle.common.layer = layer.to_string();
    EntityType::Circle(circle)
}

fn segment(from: [f64; 3], to: [f64; 3], layer: &str) -> EntityType {
    line_entity(from, to, layer)
}

/// Biblioteca vetorial interna: símbolo de um componente do projeto.
///
/// Usada quando o projeto não declara um bloco para o papel; a geometria é
/// simples e esquemática, sempre na camada pedida.
pub fn component_symbol_entities(role: &str, at: [f64; 3], layer: &str) -> Vec<EntityType> {
    let [x, y, z] = at;
    match role {
        "luminaria" => vec![
            circle_entity(at, 1.5, layer),
            segment([x - 1.5, y - 1.5, z], [x + 1.5, y + 1.5, z], layer),
            segment([x - 1.5, y + 1.5, z], [x + 1.5, y - 1.5, z], layer),
        ],
        "tomada" => vec![
            circle_entity(at, 1.5, layer),
            segment([x - 0.8, y + 0.5, z], [x + 0.8, y + 0.5, z], layer),
            segment([x - 0.8, y - 0.5, z], [x + 0.8, y - 0.5, z], layer),
        ],
        "interruptor" => vec![
            circle_entity(at, 0.8, layer),
            segment([x + 0.8, y, z], [x + 2.6, y + 2.0, z], layer),
            circle_entity([x + 2.6, y + 2.0, z], 0.35, layer),
        ],
        "tue" => {
            let mut entities = rectangle([x - 1.5, y - 1.5, z], 3.0, 3.0, layer);
            entities.push(text_entity(
                [x - 0.9, y - 0.8, z],
                "M".to_string(),
                2.0,
                layer,
            ));
            entities
        }
        "quadro" => {
            let mut entities = rectangle([x - 3.0, y - 2.0, z], 6.0, 4.0, layer);
            entities.push(segment([x, y - 2.0, z], [x, y + 2.0, z], layer));
            entities
        }
        "disjuntor" => {
            let mut entities = rectangle([x - 1.25, y - 0.75, z], 2.5, 1.5, layer);
            entities.push(segment([x - 1.0, y - 0.5, z], [x + 0.6, y + 0.5, z], layer));
            entities
        }
        "dr" => {
            let mut entities = rectangle([x - 1.25, y - 0.75, z], 2.5, 1.5, layer);
            entities.push(text_entity(
                [x - 0.9, y - 0.6, z],
                "DR".to_string(),
                1.2,
                layer,
            ));
            entities.push(circle_entity([x + 1.9, y, z], 0.4, layer));
            entities
        }
        "dps" => {
            let mut entities = rectangle([x - 1.25, y - 0.75, z], 2.5, 1.5, layer);
            entities.push(segment([x - 0.8, y + 0.5, z], [x, y - 0.5, z], layer));
            entities.push(segment([x, y - 0.5, z], [x + 0.8, y + 0.5, z], layer));
            entities.push(segment([x + 0.4, y + 0.5, z], [x + 0.4, y + 0.9, z], layer));
            entities
        }
        _ => Vec::new(),
    }
}

fn circuit_role(kind: crate::electrical_model::CircuitKind) -> Option<&'static str> {
    use crate::electrical_model::CircuitKind;
    match kind {
        CircuitKind::Iluminacao => Some("luminaria"),
        CircuitKind::Tug => Some("tomada"),
        CircuitKind::Tue => Some("tue"),
        CircuitKind::Comando => Some("interruptor"),
        CircuitKind::Outro => None,
    }
}

/// Símbolo do papel: bloco declarado no projeto ou biblioteca interna.
pub fn symbol_entities(
    project: &ElectricalProject,
    role: &str,
    at: [f64; 3],
    layer: &str,
) -> Vec<EntityType> {
    if let Some(name) = project.symbols.get(role) {
        let mut insert = document::acadrust::entities::Insert::new(
            name.clone(),
            Vector3::new(at[0], at[1], at[2]),
        );
        insert.common.layer = layer.to_string();
        return vec![EntityType::Insert(insert)];
    }
    component_symbol_entities(role, at, layer)
}

/// Direção do traçado no primeiro trecho (para os traços de condutores).
pub fn direction_of(entity: &EntityType) -> Option<[f64; 3]> {
    match entity {
        EntityType::Line(line) => Some([
            line.end.x - line.start.x,
            line.end.y - line.start.y,
            line.end.z - line.start.z,
        ]),
        EntityType::LwPolyline(polyline) => {
            let first = polyline.vertices.first()?;
            let second = polyline.vertices.get(1)?;
            Some([
                second.location.x - first.location.x,
                second.location.y - first.location.y,
                0.0,
            ])
        }
        EntityType::Polyline(polyline) => {
            let first = polyline.vertices.first()?;
            let second = polyline.vertices.get(1)?;
            Some([
                second.location.x - first.location.x,
                second.location.y - first.location.y,
                second.location.z - first.location.z,
            ])
        }
        EntityType::Spline(spline) => {
            let source = if spline.fit_points.is_empty() {
                &spline.control_points
            } else {
                &spline.fit_points
            };
            let first = source.first()?;
            let second = source.get(1)?;
            Some([second.x - first.x, second.y - first.y, second.z - first.z])
        }
        _ => None,
    }
}

/// Handles das entidades que o plugin desenhou, para permitir limpeza.
pub fn handles_of(entities: &[EntityType]) -> Vec<Handle> {
    entities
        .iter()
        .map(|entity| entity.common().handle)
        .filter(|handle| !handle.is_null())
        .collect()
}

/// Camada das indicações de condutores nos trechos de eletroduto.
pub const CONDUIT_LAYER: &str = "ELEC-ELETRODUTOS";

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let dz = b[2] - a[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn lw_segment_length(from: (f64, f64), to: (f64, f64), bulge: f64) -> f64 {
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let chord = (dx * dx + dy * dy).sqrt();
    if chord <= f64::EPSILON {
        return 0.0;
    }
    if bulge.abs() < 1e-9 {
        return chord;
    }
    let theta = 4.0 * bulge.atan().abs();
    if theta < 1e-9 {
        return chord;
    }
    let radius = chord / (2.0 * (theta / 2.0).sin());
    radius * theta
}

/// Comprimento geométrico de uma entidade de traçado.
///
/// Cobre linha, polilinha leve (com arcos por bulge) e polilinha 3D. Tipos sem
/// comprimento simples (spline, arco, bloco) devolvem `None`: nesse caso o
/// trecho usa o comprimento declarado.
pub fn entity_length(entity: &EntityType) -> Option<f64> {
    match entity {
        EntityType::Line(line) => Some(distance(
            [line.start.x, line.start.y, line.start.z],
            [line.end.x, line.end.y, line.end.z],
        )),
        EntityType::LwPolyline(polyline) => {
            let points: Vec<(f64, f64)> = polyline
                .vertices
                .iter()
                .map(|vertex| (vertex.location.x, vertex.location.y))
                .collect();
            let mut total = 0.0;
            if points.len() >= 2 {
                for index in 0..points.len() - 1 {
                    total += lw_segment_length(
                        points[index],
                        points[index + 1],
                        polyline.vertices[index].bulge,
                    );
                }
                if polyline.is_closed {
                    let last = points.len() - 1;
                    total +=
                        lw_segment_length(points[last], points[0], polyline.vertices[last].bulge);
                }
            }
            Some(total.max(0.0))
        }
        EntityType::Polyline(polyline) => {
            let points: Vec<[f64; 3]> = polyline
                .vertices
                .iter()
                .map(|vertex| [vertex.location.x, vertex.location.y, vertex.location.z])
                .collect();
            let mut total = 0.0;
            for pair in points.windows(2) {
                total += distance(pair[0], pair[1]);
            }
            Some(total)
        }
        EntityType::Spline(spline) => {
            // Fit points interpolam a curva; sem eles, o polígono de controle
            // superestima o comprimento — ainda é uma medida declarada melhor
            // que zero.
            let source = if spline.fit_points.is_empty() {
                &spline.control_points
            } else {
                &spline.fit_points
            };
            if source.len() < 2 {
                return None;
            }
            let points: Vec<[f64; 3]> = source
                .iter()
                .map(|point| [point.x, point.y, point.z])
                .collect();
            let mut total = 0.0;
            for pair in points.windows(2) {
                total += distance(pair[0], pair[1]);
            }
            if (spline.flags.closed || spline.flags.periodic) && points.len() > 2 {
                total += distance(points[points.len() - 1], points[0]);
            }
            Some(total)
        }
        _ => None,
    }
}

/// Ponto de ancoragem no meio do traçado, para etiquetas de condutores.
pub fn midpoint_of(entity: &EntityType) -> Option<[f64; 3]> {
    match entity {
        EntityType::Line(line) => Some([
            (line.start.x + line.end.x) / 2.0,
            (line.start.y + line.end.y) / 2.0,
            (line.start.z + line.end.z) / 2.0,
        ]),
        EntityType::LwPolyline(polyline) => {
            let middle = polyline.vertices.get(polyline.vertices.len() / 2)?;
            Some([middle.location.x, middle.location.y, polyline.elevation])
        }
        EntityType::Polyline(polyline) => {
            let middle = polyline.vertices.get(polyline.vertices.len() / 2)?;
            Some([middle.location.x, middle.location.y, middle.location.z])
        }
        EntityType::Spline(spline) => {
            let source = if spline.fit_points.is_empty() {
                &spline.control_points
            } else {
                &spline.fit_points
            };
            let middle = source.get(source.len() / 2)?;
            Some([middle.x, middle.y, middle.z])
        }
        other => anchor_of(other),
    }
}

/// Camada de etiquetas de condutores por função (como no desenho de
/// referência: EL-Fios (Fase 1), (Neutro), (Terra), (Retorno)).
pub fn conductor_layer(function: &str) -> Option<&'static str> {
    match function {
        "F" => Some("EL-Fios (Fase 1)"),
        "N" => Some("EL-Fios (Neutro)"),
        "PE" => Some("EL-Fios (Terra)"),
        "R" => Some("EL-Fios (Retorno)"),
        _ => None,
    }
}

fn conductor_functions(wiring: &crate::electrical_model::Wiring) -> String {
    let mut parts = vec![format!("{}F", wiring.phases)];
    if wiring.neutral {
        parts.push("N".to_string());
    }
    if wiring.pe {
        parts.push("PE".to_string());
    }
    if wiring.returns > 0 {
        parts.push(format!("{}R", wiring.returns));
    }
    if wiring.travellers > 0 {
        parts.push(format!("{}V", wiring.travellers));
    }
    parts.join("+")
}

/// Indicação de condutores de um circuito para o trecho.
pub fn conductor_label(project: &ElectricalProject, circuit_id: &str) -> Option<String> {
    let circuit = project.find_circuit(circuit_id)?;
    let functions = conductor_functions(&circuit.effective_wiring());
    let section = project
        .calc_for(circuit_id)
        .map(|calc| calc.section_mm2)
        .unwrap_or(0.0);
    let section_text = if section > 0.0 {
        format!("{:.1} mm²", section).replace('.', ",")
    } else {
        "seção a calcular".to_string()
    };
    Some(format!("{} · {} · {}", circuit.id, functions, section_text))
}

/// Textos de indicação de condutores de um trecho, empilhados a partir de `at`.
pub fn conduit_tag_entities(
    project: &ElectricalProject,
    run: &crate::electrical_model::ConduitRun,
    at: [f64; 3],
    direction: [f64; 3],
) -> Vec<EntityType> {
    let mut entities = Vec::new();
    let route = if run.from.is_empty() && run.to.is_empty() {
        String::new()
    } else {
        format!(" {}→{}", run.from, run.to)
    };
    let level = if run.level.is_empty() {
        String::new()
    } else {
        format!(" · {}", run.level)
    };
    // Especificação do eletroduto: material + diâmetro (declarado ou sugerido
    // pela ocupação) + equivalência comercial em polegadas.
    let diameter = conduit_diameter(project, run);
    let spec = format!(
        "{} Ø{:.0} mm ({}), {:.1} m{}{}",
        if run.material.is_empty() {
            "PVC".to_string()
        } else {
            run.material.clone()
        },
        diameter,
        trade_size_label(diameter),
        run.length_m,
        route,
        level
    )
    .replace('.', ",");
    entities.push(text_entity(
        at,
        format!("{} · {}", run.id, spec),
        2.2,
        CONDUIT_LAYER,
    ));

    // Direção normalizada no plano e perpendicular para os traços de condutor.
    let norm = (direction[0] * direction[0] + direction[1] * direction[1]).sqrt();
    let (ux, uy) = if norm > 1e-9 {
        (direction[0] / norm, direction[1] / norm)
    } else {
        (1.0, 0.0)
    };
    // Um grupo de traços por circuito: cada traço é um condutor do trecho.
    // As etiquetas acompanham a posição de cada grupo ao longo do trecho, sem
    // se sobrepor (antes: todas caíam no mesmo ponto).
    let mut along = 0.0f64;
    let mut label_row = 0u32;
    for circuit_id in &run.circuits {
        let Some(circuit) = project.find_circuit(circuit_id) else {
            continue;
        };
        let wires = circuit.effective_wiring().conductor_count().max(1);
        let group_origin = along;
        for index in 0..wires {
            let offset = group_origin + index as f64 * 2.0;
            let cx = at[0] + ux * offset;
            let cy = at[1] + uy * offset;
            let half = 2.2;
            entities.push(line_entity(
                [cx - uy * half, cy + ux * half, at[2]],
                [cx + uy * half, cy - ux * half, at[2]],
                CONDUIT_LAYER,
            ));
        }
        along += wires as f64 * 2.0 + 3.0;
        if let Some(label) = conductor_label(project, circuit_id) {
            // Empilha as etiquetas de circuitos diferentes abaixo do traço,
            // uma linha por circuito, alinhada ao início do grupo.
            let dy = -3.2 - 3.4 * f64::from(label_row);
            entities.push(text_entity(
                [at[0] + ux * group_origin, at[1] + uy * group_origin + dy, at[2]],
                label,
                2.0,
                CONDUIT_LAYER,
            ));
            label_row += 1;
        }
    }
    entities
}

/// Menor diâmetro comercial que atende à ocupação do trecho, em mm.
fn conduit_diameter(project: &ElectricalProject, run: &crate::electrical_model::ConduitRun) -> f64 {
    if let Some(declared) = run.diameter_mm {
        return declared;
    }
    let quantities = crate::quantities::compute(project);
    quantities
        .conduit_lines
        .iter()
        .find(|line| line.id == run.id)
        .map(|line| line.suggested_mm)
        .unwrap_or(20.0)
}

/// Nível de instalação a partir do nome da camada (EL-Condutos (Baixa) → Baixa).
pub fn conduit_level_from_layer(layer: &str) -> String {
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

/// Equivalência comercial aproximada do diâmetro (mm → polegadas).
pub fn trade_size_label(diameter_mm: f64) -> &'static str {
    if diameter_mm <= 20.0 {
        "1/2\""
    } else if diameter_mm <= 25.0 {
        "3/4\""
    } else if diameter_mm <= 32.0 {
        "1\""
    } else if diameter_mm <= 40.0 {
        "1.1/4\""
    } else if diameter_mm <= 50.0 {
        "1.1/2\""
    } else {
        "2\""
    }
}

// ---------------------------------------------------------------------------
// Legenda de símbolos, condutores e eletrodutos
// ---------------------------------------------------------------------------

pub const LEGEND_LAYER: &str = "ELEC-LEGENDA";

const LG_TITLE: f64 = 5.0;
const LG_SECTION: f64 = 3.2;
const LG_ROW: f64 = 2.5;
const LG_SAMPLE: f64 = 14.0;
const LG_MARGIN_X: f64 = 6.0;

fn legend_sample_line(from: [f64; 3], to: [f64; 3], layer: &str) -> EntityType {
    line_entity(from, to, layer)
}

fn legend_text(at: [f64; 3], value: String, height: f64) -> EntityType {
    text_entity(at, value, height, LEGEND_LAYER)
}

struct LegendRow {
    /// Altura relativo ao topo da tabela (negativo para baixo).
    dy: f64,
    /// Entidades da amostra (podem ficar em outras camadas para herdar cor/traço).
    sample: Vec<EntityType>,
    label: String,
    sublabel: String,
    /// `true` quando a linha é título de seção.
    section: bool,
}

/// Constrói a legenda completa: componentes, condutores por função e
/// eletrodutos por nível. Amostras de linha ficam NAS camadas do padrão
/// (`style.rs`) para herdar cor e tipo de traço reais.
///
/// Largura fixa, altura cresce com o conteúdo; a origem é o canto superior
/// esquerdo da moldura.
pub fn legend_entities(project: &ElectricalProject, origin: [f64; 3]) -> Vec<EntityType> {
    let [x, y, z] = origin;
    let width = 150.0;
    let mut rows: Vec<LegendRow> = Vec::new();
    let mut cursor = 0.0f64;

    let push_section = |rows: &mut Vec<LegendRow>, cursor: &mut f64, title: &str| {
        *cursor -= 6.0;
        rows.push(LegendRow {
            dy: *cursor,
            sample: Vec::new(),
            label: title.to_string(),
            sublabel: String::new(),
            section: true,
        });
        *cursor -= 4.0;
    };

    // Componentes -----------------------------------------------
    push_section(&mut rows, &mut cursor, "COMPONENTES");
    let components: [(&str, &str, &str); 8] = [
        ("luminária", "luminária", "Luminária (ponto de luz)"),
        ("tomada", "EL-Tomadas", "Tomada de uso geral (2P+T)"),
        ("interruptor", "EL-Interruptor", "Interruptor (S / paralelo / intermediário)"),
        ("tue", "EL-Tomadas", "Tomada de uso específico (equipamento)"),
        ("quadro", "EL-Quadros", "Quadro de distribuição/medição"),
        ("disjuntor", "EL-Quadros", "Disjuntor termomagnético"),
        ("dr", "EL-Quadros", "Dispositivo diferencial residual (DR)"),
        ("dps", "EL-Quadros", "Dispositivo de proteção contra surtos (DPS)"),
    ];
    for (role, layer, label) in components {
        let center = [x + LG_MARGIN_X + 4.0, y + cursor - 1.5, z];
        rows.push(LegendRow {
            dy: cursor,
            sample: component_symbol_entities(role, center, layer),
            label: label.to_string(),
            sublabel: format!("camada {layer}"),
            section: false,
        });
        cursor -= 5.2;
    }

    // Condutores ------------------------------------------------
    push_section(&mut rows, &mut cursor, "CONDUTORES (função → cor e traço)");
    for style in crate::style::CONDUCTOR_LAYERS.iter() {
        let sy = y + cursor - 0.5;
        rows.push(LegendRow {
            dy: cursor,
            sample: vec![legend_sample_line(
                [x + LG_MARGIN_X, sy, z],
                [x + LG_MARGIN_X + LG_SAMPLE, sy, z],
                style.name,
            )],
            label: style.description.to_string(),
            sublabel: format!(
                "{} · cor {} · {}",
                style.name, style.color, style.linetype
            ),
            section: false,
        });
        cursor -= 5.2;
    }
    rows.push(LegendRow {
        dy: cursor,
        sample: Vec::new(),
        label: "Traço do condutor no eletroduto: um risco por condutor, agrupado por circuito.".into(),
        sublabel: String::new(),
        section: false,
    });
    cursor -= 4.5;

    // Eletrodutos -----------------------------------------------
    push_section(&mut rows, &mut cursor, "ELETRODUTOS (nível → traço)");
    for style in crate::style::CONDUIT_LAYERS.iter() {
        let sy = y + cursor - 0.5;
        rows.push(LegendRow {
            dy: cursor,
            sample: vec![legend_sample_line(
                [x + LG_MARGIN_X, sy, z],
                [x + LG_MARGIN_X + LG_SAMPLE, sy, z],
                style.name,
            )],
            label: style.description.to_string(),
            sublabel: format!(
                "{} · cor {} · {}",
                style.name, style.color, style.linetype
            ),
            section: false,
        });
        cursor -= 5.2;
    }

    // Indicação de trecho ---------------------------------------
    push_section(&mut rows, &mut cursor, "INDICAÇÃO DE TRECHO (modelo de texto)");
    rows.push(LegendRow {
        dy: cursor,
        sample: Vec::new(),
        label: "TR1 · PVC Ø25 mm (3/4\"), 12,4 m QD1→Sala · Baixa".into(),
        sublabel: "id · material Ømm (polegada), comprimento origem→destino · nível".into(),
        section: false,
    });
    cursor -= 5.0;
    rows.push(LegendRow {
        dy: cursor,
        sample: Vec::new(),
        label: "C1 · 3F+N+PE · 2,5 mm²".into(),
        sublabel: "circuito · funções · seção calculada".into(),
        section: false,
    });
    cursor -= 4.5;

    // Moldura e textos ------------------------------------------
    let height = -cursor + 8.0;
    let mut entities = Vec::new();
    let bottom = y - height;
    entities.extend(rectangle([x, bottom, z], width, height, LEGEND_LAYER));
    // Linha do título.
    entities.push(line_entity(
        [x, y - 10.0, z],
        [x + width, y - 10.0, z],
        LEGEND_LAYER,
    ));
    entities.push(legend_text(
        [x + LG_MARGIN_X, y - 7.5, z],
        "LEGENDA — INSTALAÇÕES ELÉTRICAS".to_string(),
        LG_TITLE,
    ));

    // Sufixo de projeto.
    let project_note = if project.project_name.trim().is_empty() {
        String::new()
    } else {
        format!(" — {}", project.project_name)
    };
    if !project_note.is_empty() {
        entities.push(legend_text(
            [x + width - 55.0, y - 8.0, z],
            project_note,
            LG_ROW,
        ));
    }

    for row in &rows {
        entities.extend(row.sample.clone());
        if !row.label.is_empty() {
            let height = if row.section { LG_SECTION } else { LG_ROW };
            let lx = if row.sample.is_empty() {
                x + LG_MARGIN_X
            } else {
                x + LG_MARGIN_X + LG_SAMPLE + 3.0
            };
            entities.push(text_entity(
                [lx, y + row.dy, z],
                row.label.clone(),
                height,
                LEGEND_LAYER,
            ));
            if !row.sublabel.is_empty() {
                entities.push(legend_text(
                    [lx, y + row.dy - 3.0, z],
                    row.sublabel.clone(),
                    LG_ROW * 0.8,
                ));
            }
        }
    }
    entities
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::electrical_model::{
        Board, Circuit, CircuitKind, CircuitVoltage, ElectricalPoint, Phase, PointKind,
    };
    use electric_calculation::{InstallationMethod, Insulation};

    fn project() -> ElectricalProject {
        let mut project = ElectricalProject {
            default_voltage_v: Some(220.0),
            ..ElectricalProject::default()
        };
        project.boards.push(Board::new("QD1", "Quadro 1"));
        project.boards[0].main_breaker_a = Some(63.0);
        project.circuits.push(Circuit {
            id: "C1".to_string(),
            name: "Iluminação".to_string(),
            kind: CircuitKind::Iluminacao,
            board_id: Some("QD1".to_string()),
            phase: Phase::Auto,
            voltage: CircuitVoltage::ProjectDefault,
            length_m: 20.0,
            method: InstallationMethod::B1,
            insulation: Insulation::Pvc,
            grouped_circuits: 1,
            breaker_a: None,
            has_dr: false,
dr: None,
            demand_factor: None,
            feeds_board_id: None,
            switch: crate::electrical_model::SwitchSpec::default(),
            notes: String::new(),
            wiring: None,
        });
        project.points.push(ElectricalPoint {
            uuid: "uuid-1".to_string(),
            entity_handle: 42,
            handles: Vec::new(),
            entity_type: "Circle".to_string(),
            kind: PointKind::Luminaria,
            circuit_id: "C1".to_string(),
            power_w: 300.0,
            power_factor: 0.92,
            description: String::new(),
            wet_area: false,
        });
        project.touch();
        project.recalculate();
        project
    }

    #[test]
    fn tag_entities_carry_layer_and_value() {
        let project = project();
        let entities = tag_entities(&project, &[(42, [0.0, 0.0, 0.0])]);
        assert_eq!(entities.len(), 1);
        match &entities[0] {
            EntityType::Text(text) => {
                assert_eq!(text.common.layer, TAG_LAYER);
                assert_eq!(text.value, "C1 · 300 W");
                assert_eq!(text.height, TAG_HEIGHT);
                assert_eq!(text.insertion_point.x, TAG_OFFSET);
            }
            other => panic!("esperava texto, veio {other:?}"),
        }
    }

    #[test]
    fn unknown_handle_is_skipped() {
        let project = project();
        assert!(tag_entities(&project, &[(999, [0.0, 0.0, 0.0])]).is_empty());
    }

    #[test]
    fn unifilar_has_title_and_one_branch_per_circuit() {
        let project = project();
        let board = project.find_board("QD1").unwrap();
        let entities = unifilar_entities(&project, board, [0.0, 0.0, 0.0]);
        let texts: Vec<&str> = entities
            .iter()
            .filter_map(|entity| match entity {
                EntityType::Text(text) => Some(text.value.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|value| value.contains("QD1")));
        assert!(texts.iter().any(|value| value.contains("Geral 63 A")));
        assert!(texts.iter().any(|value| value.contains("C1 · Iluminação")));
        assert!(entities.iter().all(|entity| match entity {
            EntityType::Text(text) => text.common.layer == UNIFILAR_LAYER,
            EntityType::Line(line) => line.common.layer == UNIFILAR_LAYER,
            _ => true,
        }));
    }

    #[test]
    fn multifilar_draws_one_line_per_conductor() {
        let project = project();
        let board = project.find_board("QD1").unwrap();
        let entities = multifilar_entities(&project, board, [0.0, 0.0, 0.0]);
        // 1 fase + neutro + PE + 1 retorno (iluminação assumida) = 4 linhas,
        // mais os 2 traços em cruz do símbolo interno de luminária.
        let lines = entities
            .iter()
            .filter(|entity| matches!(entity, EntityType::Line(_)))
            .count();
        assert_eq!(lines, 6);
        assert!(entities
            .iter()
            .any(|entity| matches!(entity, EntityType::Circle(_))));
        let texts: Vec<&str> = entities
            .iter()
            .filter_map(|entity| match entity {
                EntityType::Text(text) => Some(text.value.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|value| value.contains("MULTIFILAR")));
        assert!(texts.iter().any(|value| value.contains("4 condutor(es)")));
    }

    #[test]
    fn anchor_reads_circle_center() {
        let mut circle = document::Circle::new();
        circle.center = Vector3::new(10.0, 20.0, 0.0);
        circle.radius = 1.0;
        let anchor = anchor_of(&EntityType::Circle(circle)).unwrap();
        assert_eq!(anchor, [10.0, 20.0, 0.0]);
    }

    #[test]
    fn legend_has_sections_samples_and_frame() {
        let project = project();
        let entities = legend_entities(&project, [0.0, 0.0, 0.0]);
        let texts: Vec<&str> = entities
            .iter()
            .filter_map(|entity| match entity {
                EntityType::Text(text) => Some(text.value.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|value| value.contains("LEGENDA")));
        assert!(texts.iter().any(|value| value.starts_with("COMPONENTES")));
        assert!(texts.iter().any(|value| value.starts_with("CONDUTORES")));
        assert!(texts.iter().any(|value| value.starts_with("ELETRODUTOS")));
        assert!(texts.iter().any(|value| value.contains("TR1 · PVC")));

        // Amostras de condutores/eletrodutos ficam NAS camadas do padrão
        // (herdam cor e tipo de traço), não na camada da legenda.
        let sample_layers: Vec<&str> = entities
            .iter()
            .filter_map(|entity| match entity {
                EntityType::Line(line) if line.common.layer != LEGEND_LAYER => {
                    Some(line.common.layer.as_str())
                }
                _ => None,
            })
            .collect();
        assert!(sample_layers.contains(&"EL-Fios (Fase 1)"));
        assert!(sample_layers.contains(&"EL-Fios (Viajante)"));
        assert!(sample_layers.contains(&"EL-Condutos (Teto)"));

        // Moldura na camada da legenda.
        assert!(entities.iter().any(|entity| match entity {
            EntityType::Line(line) => line.common.layer == LEGEND_LAYER,
            _ => false,
        }));

        // Símbolos de componentes também entram (círculo da luminária).
        assert!(entities
            .iter()
            .any(|entity| matches!(entity, EntityType::Circle(_))));
    }

    #[test]
    fn conduit_labels_stack_without_overlap() {
        let mut project = project();
        // Segundo circuito no mesmo trecho: as etiquetas não podem coincidir.
        let mut second = project.circuits[0].clone();
        second.id = "C2".to_string();
        project.circuits.push(second);
        let mut point = project.points[0].clone();
        point.uuid = "uuid-2".to_string();
        point.entity_handle = 43;
        point.circuit_id = "C2".to_string();
        project.points.push(point);
        let mut run = crate::electrical_model::ConduitRun::new("TR1", "QD1", "Sala", 10.0);
        run.circuits = vec!["C1".to_string(), "C2".to_string()];
        let entities = conduit_tag_entities(&project, &run, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        let labels: Vec<[f64; 3]> = entities
            .iter()
            .filter_map(|entity| match entity {
                EntityType::Text(text)
                    if text.common.layer == CONDUIT_LAYER
                        && (text.value.starts_with("C1 ·") || text.value.starts_with("C2 ·")) =>
                {
                    Some([
                        text.insertion_point.x,
                        text.insertion_point.y,
                        text.insertion_point.z,
                    ])
                }
                _ => None,
            })
            .collect();
        assert_eq!(labels.len(), 2);
        assert!(
            (labels[0][1] - labels[1][1]).abs() > f64::EPSILON,
            "etiquetas sobrepostas: {labels:?}"
        );
    }
}
