//! Geometria derivada do modelo: etiquetas de circuito nos pontos e
//! diagrama unifilar esquemático do quadro.
//!
//! Nada aqui decide o projeto: as entidades são desenhadas a partir do modelo
//! já calculado, em camadas próprias, e podem ser apagadas/regeneradas sem
//! tocar nas entidades originais do desenho.

use document::{EntityType, Handle, Line, Text, Vector3};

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

/// Handles das entidades que o plugin desenhou, para permitir limpeza.
pub fn handles_of(entities: &[EntityType]) -> Vec<Handle> {
    entities
        .iter()
        .map(|entity| entity.common().handle)
        .filter(|handle| !handle.is_null())
        .collect()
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
            switch: crate::electrical_model::SwitchSpec::default(),
            notes: String::new(),
            wiring: None,
        });
        project.points.push(ElectricalPoint {
            uuid: "uuid-1".to_string(),
            entity_handle: 42,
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
        // 1 fase + neutro + PE + 1 retorno (iluminação assumida) = 4 linhas.
        let lines = entities
            .iter()
            .filter(|entity| matches!(entity, EntityType::Line(_)))
            .count();
        assert_eq!(lines, 4);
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
}
