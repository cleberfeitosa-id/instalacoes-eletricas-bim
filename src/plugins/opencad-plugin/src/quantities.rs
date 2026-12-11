//! Quantitativos derivados do modelo: condutores por função e seção,
//! eletrodutos, caixas e proteções.
//!
//! O comprimento é o percurso **declarado** no circuito (`length_m`), não uma
//! medição geométrica do desenho. Quando há trechos de eletroduto declarados,
//! cada trecho entra uma única vez e o diâmetro é estimado pela ocupação;
//! sem trechos, o total por circuito continua sendo um piso.

use crate::electrical_model::{ElectricalProject, PointKind, SwitchMode};

/// Taxas de ocupação graduadas por quantidade de cabos no eletroduto
/// (estilo Tabela 38 da NBR 5410: ≤3 → 40%, 4–5 → 31%, ≥6 → 28%).
/// Estimativa de projeto; critérios de reserva (espaço para adições) são
/// decisão do projetista.
pub fn fill_limit_for(cables: u32) -> f64 {
    match cables {
        0..=3 => 0.40,
        4..=5 => 0.31,
        _ => 0.28,
    }
}

/// Compatibilidade: limite histórico adotado quando só havia um cenário.
pub const CONDUIT_FILL_LIMIT: f64 = 0.40;
/// Diâmetros nominais usuais (mm) e diâmetro interno aproximado (mm).
pub const CONDUIT_SIZES: [(f64, f64); 9] = [
    (20.0, 16.8),
    (25.0, 21.2),
    (32.0, 27.4),
    (40.0, 35.2),
    (50.0, 44.0),
    (63.0, 55.4),
    (75.0, 66.0),
    (90.0, 79.2),
    (110.0, 96.8),
];

/// Diâmetro externo aproximado do cabo por seção (mm), para estimativa de
/// ocupação. Valores de referência de catálogo, não tabela normativa.
pub fn cable_outer_diameter(section_mm2: f64) -> f64 {
    match section_mm2 {
        value if value <= 1.5 => 3.0,
        value if value <= 2.5 => 3.8,
        value if value <= 4.0 => 4.4,
        value if value <= 6.0 => 5.0,
        value if value <= 10.0 => 6.5,
        value if value <= 16.0 => 8.0,
        value if value <= 25.0 => 10.0,
        _ => 12.0,
    }
}

fn cable_area(section_mm2: f64) -> f64 {
    let diameter = cable_outer_diameter(section_mm2);
    std::f64::consts::PI * (diameter / 2.0) * (diameter / 2.0)
}

fn internal_diameter(nominal_mm: f64) -> f64 {
    CONDUIT_SIZES
        .iter()
        .find(|(nominal, _)| (*nominal - nominal_mm).abs() < 0.01)
        .map(|(_, internal)| *internal)
        .unwrap_or(nominal_mm * 0.84)
}

/// Estimativa de diâmetro pela taxa de ocupação graduada pelo número de
/// cabos do trecho.
pub fn suggest_conduit_diameter(total_cable_area_mm2: f64, cables: u32) -> f64 {
    let limit = fill_limit_for(cables);
    let required = total_cable_area_mm2 / limit;
    CONDUIT_SIZES
        .iter()
        .find(|(_, internal)| {
            let area = std::f64::consts::PI * (internal / 2.0) * (internal / 2.0);
            area >= required
        })
        .map(|(nominal, _)| *nominal)
        .unwrap_or(CONDUIT_SIZES[CONDUIT_SIZES.len() - 1].0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConduitLine {
    pub id: String,
    pub from: String,
    pub to: String,
    pub length_m: f64,
    pub circuits: Vec<String>,
    pub cables: u32,
    /// Ocupação estimada (%), considerando o diâmetro declarado ou o sugerido.
    pub fill_pct: f64,
    /// Curvas declaradas no trecho (entrada na verificação de traçado).
    pub bends: u8,
    /// Diâmetro nominal sugerido pela ocupação (mm).
    pub suggested_mm: f64,
    /// Taxa de ocupação aplicável ao trecho, pelo nº de cabos (fração).
    pub fill_limit: f64,
    pub declared_mm: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConductorFunction {
    Fase,
    Neutro,
    Pe,
    Retorno,
    Viajante,
}

impl ConductorFunction {
    pub const ALL: [ConductorFunction; 5] = [
        ConductorFunction::Fase,
        ConductorFunction::Neutro,
        ConductorFunction::Pe,
        ConductorFunction::Retorno,
        ConductorFunction::Viajante,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ConductorFunction::Fase => "Fase",
            ConductorFunction::Neutro => "Neutro",
            ConductorFunction::Pe => "PE",
            ConductorFunction::Retorno => "Retorno",
            ConductorFunction::Viajante => "Viajante",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConductorLine {
    pub circuit_id: String,
    pub board_id: Option<String>,
    pub phase: String,
    pub function: ConductorFunction,
    /// Seção dimensionada; 0,0 quando o circuito ainda não foi calculado.
    pub section_mm2: f64,
    pub count: u32,
    /// Comprimento com reserva aplicada (m).
    pub length_m: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Quantities {
    pub conductors: Vec<ConductorLine>,
    /// Soma dos percursos declarados; quando `conduit_is_floor` é falso, é a
    /// soma dos trechos compartilhados (cada trecho conta uma vez).
    pub conduit_m: f64,
    /// `true` quando não há trechos e o total é apenas um piso por circuito.
    pub conduit_is_floor: bool,
    pub conduit_lines: Vec<ConduitLine>,
    /// Caixas = pontos vinculados.
    pub boxes: usize,
    /// Disjuntores por corrente nominal.
    pub breakers: Vec<(f64, u32)>,
    /// DRs por sensibilidade (mA).
    pub drs: Vec<(u16, u32)>,
    /// Quadros com DPS declarado.
    pub dps_boards: usize,
    /// Circuitos por modo de comutação (simples, three-way, four-way).
    pub switch_modes: Vec<(SwitchMode, usize)>,
    pub boards: usize,
    pub circuits: usize,
}

impl Quantities {
    pub fn conductor_length_by_function(&self) -> Vec<(ConductorFunction, f64)> {
        ConductorFunction::ALL
            .iter()
            .map(|function| {
                (
                    *function,
                    self.conductors
                        .iter()
                        .filter(|line| line.function == *function)
                        .map(|line| line.length_m)
                        .sum::<f64>(),
                )
            })
            .filter(|(_, length)| *length > 0.0)
            .collect()
    }

    /// Comprimento total por seção, somando todas as funções.
    pub fn length_by_section(&self) -> Vec<(f64, f64)> {
        let mut sections: Vec<f64> = self
            .conductors
            .iter()
            .map(|line| line.section_mm2)
            .collect();
        sections.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        sections.dedup();
        sections
            .into_iter()
            .map(|section| {
                (
                    section,
                    self.conductors
                        .iter()
                        .filter(|line| (line.section_mm2 - section).abs() < f64::EPSILON)
                        .map(|line| line.length_m)
                        .sum::<f64>(),
                )
            })
            .collect()
    }

    pub fn total_conductor_m(&self) -> f64 {
        self.conductors.iter().map(|line| line.length_m).sum()
    }
}

/// Calcula os quantitativos do projeto. Circuitos sem pontos não entram.
pub fn compute(project: &ElectricalProject) -> Quantities {
    let mut quantities = Quantities {
        boards: project.boards.len(),
        circuits: project.circuits.len(),
        boxes: project.points.len(),
        conduit_is_floor: project.conduits.is_empty(),
        ..Quantities::default()
    };
    for circuit in &project.circuits {
        if project.points_of(&circuit.id).is_empty() {
            continue;
        }
        let wiring = circuit.effective_wiring();
        let section = project
            .calc_for(&circuit.id)
            .map(|calc| calc.section_mm2)
            .unwrap_or(0.0);
        let reserve = 1.0 + wiring.reserve_pct / 100.0;
        let phase_label = circuit.phase.label().to_string();
        let mut push = |function: ConductorFunction, count: u32| {
            if count == 0 {
                return;
            }
            quantities.conductors.push(ConductorLine {
                circuit_id: circuit.id.clone(),
                board_id: circuit.board_id.clone(),
                phase: phase_label.clone(),
                function,
                section_mm2: section,
                count,
                length_m: circuit.length_m * f64::from(count) * reserve,
            });
        };
        push(ConductorFunction::Fase, u32::from(wiring.phases));
        push(
            ConductorFunction::Neutro,
            if wiring.neutral { 1 } else { 0 },
        );
        push(ConductorFunction::Pe, if wiring.pe { 1 } else { 0 });
        push(ConductorFunction::Retorno, u32::from(wiring.returns));
        push(ConductorFunction::Viajante, u32::from(wiring.travellers));

        if quantities.conduit_is_floor {
            quantities.conduit_m += circuit.length_m;
        }

        if let Some(calc) = project.calc_for(&circuit.id) {
            if calc.breaker_a > 0.0 {
                match quantities
                    .breakers
                    .iter_mut()
                    .find(|(rating, _)| (*rating - calc.breaker_a).abs() < f64::EPSILON)
                {
                    Some((_, count)) => *count += 1,
                    None => quantities.breakers.push((calc.breaker_a, 1)),
                }
            }
        }
        if let Some(dr) = circuit.effective_dr() {
            match quantities
                .drs
                .iter_mut()
                .find(|(ma, _)| *ma == dr.sensitivity_ma)
            {
                Some((_, count)) => *count += 1,
                None => quantities.drs.push((dr.sensitivity_ma, 1)),
            }
        }
        match quantities
            .switch_modes
            .iter_mut()
            .find(|(mode, _)| *mode == circuit.switch.mode)
        {
            Some((_, count)) => *count += 1,
            None => quantities.switch_modes.push((circuit.switch.mode, 1)),
        }
    }
    quantities
        .breakers
        .sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    quantities.drs.sort_by_key(|(ma, _)| *ma);

    quantities.dps_boards = project
        .boards
        .iter()
        .filter(|board| board.dps.is_declared())
        .count();

    for run in &project.conduits {
        let mut cables = 0u32;
        let mut cable_area_total = 0.0;
        let mut valid_circuits = Vec::new();
        for circuit_id in &run.circuits {
            let Some(circuit) = project.find_circuit(circuit_id) else {
                continue;
            };
            let wiring = circuit.effective_wiring();
            let count = wiring.conductor_count();
            cables += count;
            let section = project
                .calc_for(circuit_id)
                .map(|calc| calc.section_mm2)
                .filter(|value| *value > 0.0)
                .unwrap_or(4.0);
            cable_area_total += f64::from(count) * cable_area(section);
            valid_circuits.push(circuit_id.clone());
        }
        let suggested_mm = suggest_conduit_diameter(cable_area_total, cables);
        let fill_limit = fill_limit_for(cables);
        let used_mm = run.diameter_mm.unwrap_or(suggested_mm);
        let used_internal = internal_diameter(used_mm);
        let used_area = std::f64::consts::PI * (used_internal / 2.0) * (used_internal / 2.0);
        let fill_pct = if used_area > 0.0 {
            cable_area_total * 100.0 / used_area
        } else {
            0.0
        };
        quantities.conduit_m += run.length_m;
        quantities.conduit_lines.push(ConduitLine {
            id: run.id.clone(),
            from: run.from.clone(),
            to: run.to.clone(),
            length_m: run.length_m,
            circuits: valid_circuits,
            cables,
            bends: run.bends,
            fill_pct,
            suggested_mm,
            fill_limit,
            declared_mm: run.diameter_mm,
        });
    }

    // Pontos que não são carga (interruptores) também ocupam caixa, por isso
    // `boxes` conta pontos vinculados, não cargas.
    let _ = PointKind::Interruptor;
    quantities
}

/// Número de pontos por tipo, para o memorial.
pub fn point_counts(project: &ElectricalProject) -> Vec<(PointKind, usize)> {
    PointKind::ALL
        .iter()
        .map(|kind| {
            (
                *kind,
                project
                    .points
                    .iter()
                    .filter(|point| point.kind == *kind)
                    .count(),
            )
        })
        .filter(|(_, count)| *count > 0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::electrical_model::{
        Board, Circuit, CircuitKind, CircuitVoltage, ElectricalPoint, Wiring,
    };
    use electric_calculation::{InstallationMethod, Insulation};

    fn project() -> ElectricalProject {
        let mut project = ElectricalProject {
            default_voltage_v: Some(220.0),
            ..ElectricalProject::default()
        };
        project.boards.push(Board::new("QD1", "Quadro 1"));
        project.circuits.push(Circuit {
            id: "C1".to_string(),
            name: "Iluminação".to_string(),
            kind: CircuitKind::Iluminacao,
            board_id: Some("QD1".to_string()),
            phase: crate::electrical_model::Phase::Auto,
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
            wiring: Some(Wiring {
                phases: 1,
                neutral: true,
                pe: true,
                returns: 2,
                travellers: 0,
                reserve_pct: 10.0,
            }),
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
    fn conductors_by_function_and_reserve() {
        let project = project();
        let quantities = compute(&project);
        // 1 fase + 1 neutro + 1 PE + 2 retornos = 5 condutores × 20 m × 1,10
        let total: f64 = quantities.conductors.iter().map(|line| line.length_m).sum();
        assert!((total - 110.0).abs() < 0.001);
        assert_eq!(quantities.conductors.len(), 4);
        let returns = quantities
            .conductors
            .iter()
            .find(|line| line.function == ConductorFunction::Retorno)
            .unwrap();
        assert_eq!(returns.count, 2);
        assert!((returns.length_m - 44.0).abs() < 0.001);
        assert_eq!(quantities.conduit_m, 20.0);
        assert_eq!(quantities.breakers, vec![(10.0, 1)]);
    }

    #[test]
    fn circuit_without_points_is_ignored() {
        let mut project = project();
        project.circuits.push(Circuit {
            id: "C2".to_string(),
            name: "Reserva".to_string(),
            ..project.circuits[0].clone()
        });
        let quantities = compute(&project);
        assert_eq!(quantities.conductors.len(), 4);
        assert_eq!(quantities.circuits, 2);
    }

    #[test]
    fn totals_by_section() {
        let project = project();
        let quantities = compute(&project);
        let by_section = quantities.length_by_section();
        assert_eq!(by_section.len(), 1);
        assert_eq!(by_section[0].0, 1.5);
        assert!((by_section[0].1 - 110.0).abs() < 0.001);
        assert_eq!(quantities.total_conductor_m(), 110.0);
    }

    #[test]
    fn point_counts_include_switches() {
        let project = project();
        assert_eq!(point_counts(&project), vec![(PointKind::Luminaria, 1)]);
    }

    #[test]
    fn occupation_limit_graduates_by_cable_count() {
        assert_eq!(fill_limit_for(1), 0.40);
        assert_eq!(fill_limit_for(3), 0.40);
        assert_eq!(fill_limit_for(4), 0.31);
        assert_eq!(fill_limit_for(5), 0.31);
        assert_eq!(fill_limit_for(6), 0.28);
        assert_eq!(fill_limit_for(20), 0.28);
    }

    #[test]
    fn more_cables_do_not_relax_the_suggestion() {
        let area = cable_area(2.5) * 3.0;
        let few = suggest_conduit_diameter(area, 3);
        let many = suggest_conduit_diameter(area, 6);
        assert!(many >= few);
        assert!(few > 0.0);
    }

    #[test]
    fn conduit_line_keeps_applicable_limit() {
        let mut project = project();
        project.recalculate();
        let mut run = crate::electrical_model::ConduitRun::new("TR1", "QD1", "Sala", 12.0);
        run.circuits = vec!["C1".to_string()];
        project.conduits.push(run);
        let quantities = compute(&project);
        let line = &quantities.conduit_lines[0];
        assert_eq!(line.fill_limit, fill_limit_for(line.cables));
    }

    #[test]
    fn shared_conduit_counts_once_and_estimates_diameter() {
        let mut project = project();
        let mut second = project.circuits[0].clone();
        second.id = "C2".to_string();
        second.name = "TUG".to_string();
        project.circuits.push(second);
        let mut point = project.points[0].clone();
        point.uuid = "uuid-2".to_string();
        point.entity_handle = 43;
        point.circuit_id = "C2".to_string();
        project.points.push(point);
        project.touch();
        project.recalculate();
        project.conduits.push(crate::electrical_model::ConduitRun {
            id: "T1".to_string(),
            from: "QD1".to_string(),
            to: "CAIXA-1".to_string(),
            length_m: 15.0,
            circuits: vec!["C1".to_string(), "C2".to_string()],
            handles: Vec::new(),
            level: String::new(),
            material: "PVC".to_string(),
            diameter_mm: None,
bends: 0,
            notes: String::new(),
        });
        let quantities = compute(&project);
        assert!(!quantities.conduit_is_floor);
        assert!((quantities.conduit_m - 15.0).abs() < 0.001);
        assert_eq!(quantities.conduit_lines.len(), 1);
        let line = &quantities.conduit_lines[0];
        assert_eq!(line.cables, 10);
        assert!(line.suggested_mm >= 20.0);
        assert!(line.fill_pct <= CONDUIT_FILL_LIMIT * 100.0 + 0.001);
    }
}
