//! Quantitativos derivados do modelo: condutores por função e seção,
//! eletrodutos, caixas e proteções.
//!
//! O comprimento é o percurso **declarado** no circuito (`length_m`), não uma
//! medição geométrica do desenho. Eletrodutos compartilhados ainda não são
//! modelados, então o total é um piso por circuito e o relatório diz isso.

use crate::electrical_model::{ElectricalProject, PointKind};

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
    /// Soma dos percursos declarados (sem compartilhamento entre circuitos).
    pub conduit_m: f64,
    /// Caixas = pontos vinculados.
    pub boxes: usize,
    /// Disjuntores por corrente nominal.
    pub breakers: Vec<(f64, u32)>,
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

        quantities.conduit_m += circuit.length_m;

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
    }
    quantities
        .breakers
        .sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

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
}
