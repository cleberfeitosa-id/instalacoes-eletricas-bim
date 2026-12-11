//! Relatórios textuais derivados do modelo (CSV e memorial Markdown).
//!
//! Nada aqui lê o desenho: os geradores consomem o mesmo modelo que o painel,
//! para que quadro de cargas, quantitativos e pendências reconciliem entre si.

use electric_calculation::SystemType;

use crate::checks::{self, Severity};
use crate::electrical_model::{ElectricalProject, Phase};
use crate::quantities::{self, ConductorFunction};

pub fn number_pt(value: f64, decimals: usize) -> String {
    format!("{value:.decimals$}").replace('.', ",")
}

pub fn csv_field(value: &str) -> String {
    if value.contains(';') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn system_label(system: SystemType) -> &'static str {
    match system {
        SystemType::Monofasico => "Monofásico",
        SystemType::Trifasico => "Trifásico",
    }
}

/// Resumo do projeto + quadros + circuitos, em CSV com separador `;`.
pub fn summary_csv(project: &ElectricalProject) -> String {
    let mut out = String::from("\u{feff}");
    out.push_str("Campo;Valor\n");
    out.push_str(&format!("Projeto;{}\n", csv_field(&project.project_name)));
    out.push_str(&format!(
        "Tensão padrão (V);{}\n",
        project
            .default_voltage_v
            .map(|value| number_pt(value, 0))
            .unwrap_or_else(|| "não configurada".into())
    ));
    out.push_str(&format!("Sistema;{}\n", system_label(project.system)));
    out.push_str(&format!(
        "Frequência (Hz);{}\n",
        number_pt(project.frequency_hz, 0)
    ));
    out.push_str(&format!(
        "Temperatura ambiente (°C);{}\n",
        number_pt(project.ambient_temperature_c, 0)
    ));
    out.push_str(&format!("Concessionária;{}\n", csv_field(&project.utility)));
    out.push_str(&format!(
        "Norma de referência;{}\n",
        csv_field(&project.standard)
    ));
    out.push_str(&format!("Revisão;{}\n", project.revision));
    out.push_str(&format!(
        "Calculado em;{}\n",
        csv_field(&project.last_calculated_at)
    ));
    out.push_str(&format!(
        "Cálculo atualizado;{}\n\n",
        if project.is_calculation_current() {
            "sim"
        } else {
            "não"
        }
    ));

    out.push_str("Quadro;Nome;Alimentação;Fases;Disjuntor geral (A);Circuitos;Potência (W);Desequilíbrio (%)\n");
    for board in &project.boards {
        let balance = project.board_balance(&board.id);
        out.push_str(&format!(
            "{};{};{};{};{};{};{};{}\n",
            csv_field(&board.id),
            csv_field(&board.name),
            csv_field(board.parent_id.as_deref().unwrap_or("—")),
            board.phases_label(),
            board
                .main_breaker_a
                .map(|value| number_pt(value, 0))
                .unwrap_or_else(|| "—".into()),
            project.board_circuits(&board.id).len(),
            number_pt(project.board_power_w(&board.id), 0),
            if balance.phase_count > 1 {
                number_pt(balance.imbalance_pct, 1)
            } else {
                "—".into()
            },
        ));
    }
    out.push('\n');

    out.push_str("Circuito;Nome;Tipo;Quadro;Fase;Pontos;Potência (W);Ib (A);Disjuntor (A);Seção (mm²);Queda (%);Status;Observação\n");
    for circuit in &project.circuits {
        let calc = project.calc_for(&circuit.id);
        let phase = circuit
            .board_id
            .as_deref()
            .and_then(|board_id| project.phase_of(board_id, &circuit.id))
            .unwrap_or(Phase::Auto);
        out.push_str(&format!(
            "{};{};{};{};{};{};{};{};{};{};{};{};{}\n",
            csv_field(&circuit.id),
            csv_field(&circuit.name),
            csv_field(circuit.kind.label()),
            csv_field(circuit.board_id.as_deref().unwrap_or("—")),
            phase.label(),
            project.points_of(&circuit.id).len(),
            calc.map(|calc| number_pt(calc.demand_w, 0))
                .unwrap_or_default(),
            calc.map(|calc| number_pt(calc.current_a, 2))
                .unwrap_or_default(),
            calc.map(|calc| number_pt(calc.breaker_a, 0))
                .unwrap_or_default(),
            calc.map(|calc| number_pt(calc.section_mm2, 1))
                .unwrap_or_default(),
            calc.map(|calc| number_pt(calc.voltage_drop_pct, 2))
                .unwrap_or_default(),
            calc.map(|calc| calc.status_label().to_string())
                .unwrap_or_else(|| "PENDENTE".into()),
            csv_field(
                calc.map(|calc| calc.message.as_str())
                    .unwrap_or("cálculo pendente")
            ),
        ));
    }
    out.push('\n');
    out.push_str("Nota;cálculo experimental sujeito a revisão por profissional habilitado\n");
    out
}

pub fn points_csv(project: &ElectricalProject) -> String {
    let mut out = String::from("\u{feff}");
    out.push_str("UUID;Entidade (handle);Circuito;Tipo;Potência (W);FP;Área molhada;Descrição\n");
    for point in &project.points {
        out.push_str(&format!(
            "{};{};{};{};{};{};{};{}\n",
            csv_field(&point.uuid),
            point.entity_handle,
            csv_field(&point.circuit_id),
            csv_field(point.kind.label()),
            number_pt(point.power_w, 0),
            number_pt(point.power_factor, 2),
            if point.wet_area { "sim" } else { "não" },
            csv_field(&point.description),
        ));
    }
    out
}

/// Condutores por circuito e função, com a reserva aplicada.
pub fn quantities_csv(project: &ElectricalProject) -> String {
    let quantities = quantities::compute(project);
    let mut out = String::from("\u{feff}");
    out.push_str("Circuito;Quadro;Fase;Função;Seção (mm²);Condutores;Comprimento (m)\n");
    for line in &quantities.conductors {
        out.push_str(&format!(
            "{};{};{};{};{};{};{}\n",
            csv_field(&line.circuit_id),
            csv_field(line.board_id.as_deref().unwrap_or("—")),
            line.phase,
            line.function.label(),
            if line.section_mm2 > 0.0 {
                number_pt(line.section_mm2, 1)
            } else {
                "—".into()
            },
            line.count,
            number_pt(line.length_m, 2),
        ));
    }
    out.push('\n');
    out.push_str("Função;Comprimento total (m)\n");
    for (function, length) in quantities.conductor_length_by_function() {
        out.push_str(&format!("{};{}\n", function.label(), number_pt(length, 2)));
    }
    out.push_str(&format!(
        "Eletroduto ({});{}\n",
        if quantities.conduit_is_floor {
            "piso por circuito"
        } else {
            "trechos declarados"
        },
        number_pt(quantities.conduit_m, 2)
    ));
    out.push_str(&format!("Caixas (pontos);{}\n", quantities.boxes));
    out.push_str(&format!("Quadros;{}\n", quantities.boards));
    out.push_str(&format!("Quadros com DPS;{}\n", quantities.dps_boards));
    for (rating, count) in &quantities.breakers {
        out.push_str(&format!(
            "Disjuntor {} A;{}\n",
            number_pt(*rating, 0),
            count
        ));
    }
    for (sensitivity, count) in &quantities.drs {
        out.push_str(&format!("DR {} mA;{}\n", sensitivity, count));
    }
    for (mode, count) in &quantities.switch_modes {
        out.push_str(&format!("Comando {};{}\n", mode.label(), count));
    }

    out.push_str("Trecho;Origem;Destino;Comprimento (m);Circuitos;Cabos;Diâmetro declarado (mm);Diâmetro sugerido (mm);Ocupação (%)\n");
    for line in &quantities.conduit_lines {
        out.push_str(&format!(
            "{};{};{};{};{};{};{};{};{}\n",
            csv_field(&line.id),
            csv_field(&line.from),
            csv_field(&line.to),
            number_pt(line.length_m, 2),
            csv_field(&line.circuits.join(", ")),
            line.cables,
            line.declared_mm
                .map(|value| number_pt(value, 0))
                .unwrap_or_else(|| "—".into()),
            number_pt(line.suggested_mm, 0),
            number_pt(line.fill_pct, 1),
        ));
    }
    out.push('\n');
    out.push_str("Nota;comprimento = percurso declarado do circuito × condutores × reserva; eletrodutos compartilhados não modelados\n");
    out
}

pub fn markdown_report(project: &ElectricalProject) -> String {
    let findings = checks::run(project);
    let quantities = quantities::compute(project);
    let mut out = String::new();
    out.push_str(&format!(
        "# Relatório elétrico — {}\n\n",
        if project.project_name.trim().is_empty() {
            "sem nome"
        } else {
            project.project_name.trim()
        }
    ));
    out.push_str(&format!(
        "- Tensão padrão: {}\n- Sistema: {}\n- Frequência: {} Hz\n- Temperatura ambiente: {} °C\n- Concessionária: {}\n- Norma de referência: {}\n- Revisão: {}\n- Calculado em: {}\n- Cálculo atualizado: {}\n\n",
        project
            .default_voltage_v
            .map(|value| format!("{value:.0} V"))
            .unwrap_or_else(|| "não configurada".into()),
        system_label(project.system),
        number_pt(project.frequency_hz, 0),
        number_pt(project.ambient_temperature_c, 0),
        project.utility,
        project.standard,
        project.revision,
        project.last_calculated_at,
        if project.is_calculation_current() { "sim" } else { "não" },
    ));

    if !project.boards.is_empty() {
        out.push_str("## Quadros\n\n");
        out.push_str("| Quadro | Nome | Alimentação | Fases | Disjuntor geral | Circuitos | P (W) | Desequilíbrio |\n|---|---|---|---|---|---|---|---|\n");
        for board in &project.boards {
            let balance = project.board_balance(&board.id);
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
                board.id,
                board.name,
                board.parent_id.as_deref().unwrap_or("—"),
                board.phases_label(),
                board
                    .main_breaker_a
                    .map(|value| format!("{} A", number_pt(value, 0)))
                    .unwrap_or_else(|| "—".into()),
                project.board_circuits(&board.id).len(),
                number_pt(project.board_power_w(&board.id), 0),
                if balance.phase_count > 1 {
                    format!("{:.1}%", balance.imbalance_pct).replace('.', ",")
                } else {
                    "—".into()
                },
            ));
        }
        out.push('\n');
        for board in &project.boards {
            let balance = project.board_balance(&board.id);
            if balance.phase_count > 1 {
                out.push_str(&format!(
                    "**{}** — cargas por fase: R {} W · S {} W · T {} W\n\n",
                    board.id,
                    number_pt(balance.per_phase_w[0], 0),
                    number_pt(balance.per_phase_w[1], 0),
                    number_pt(balance.per_phase_w[2], 0),
                ));
            }
        }
    }

    out.push_str("## Circuitos\n\n");
    out.push_str("| Circuito | Nome | Tipo | Quadro | Fase | Pontos | P (W) | Ib (A) | Disjuntor | Seção | ΔU (%) | Status |\n|---|---|---|---|---|---|---|---|---|---|---|---|\n");
    for circuit in &project.circuits {
        let calc = project.calc_for(&circuit.id);
        let phase = circuit
            .board_id
            .as_deref()
            .and_then(|board_id| project.phase_of(board_id, &circuit.id))
            .unwrap_or(Phase::Auto);
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            circuit.id,
            circuit.name.replace('|', "/"),
            circuit.kind.label(),
            circuit.board_id.as_deref().unwrap_or("—"),
            phase.label(),
            project.points_of(&circuit.id).len(),
            calc.map(|calc| number_pt(calc.demand_w, 0))
                .unwrap_or_default(),
            calc.map(|calc| number_pt(calc.current_a, 2))
                .unwrap_or_default(),
            calc.map(|calc| format!("{} A", number_pt(calc.breaker_a, 0)))
                .unwrap_or_default(),
            calc.map(|calc| format!("{} mm²", number_pt(calc.section_mm2, 1)))
                .unwrap_or_default(),
            calc.map(|calc| number_pt(calc.voltage_drop_pct, 2))
                .unwrap_or_default(),
            calc.map(|calc| calc.status_label().to_string())
                .unwrap_or_else(|| "PENDENTE".into()),
        ));
    }

    out.push_str("\n## Condutores e quantitativos\n\n");
    out.push_str(
        "| Circuito | Função | Seção | Condutores | Comprimento (m) |\n|---|---|---|---|---|\n",
    );
    for line in &quantities.conductors {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            line.circuit_id,
            line.function.label(),
            if line.section_mm2 > 0.0 {
                format!("{} mm²", number_pt(line.section_mm2, 1))
            } else {
                "—".into()
            },
            line.count,
            number_pt(line.length_m, 2),
        ));
    }
    out.push('\n');
    out.push_str("| Resumo | Valor |\n|---|---|\n");
    out.push_str(&format!(
        "| Condutor total | {} m |\n",
        number_pt(quantities.total_conductor_m(), 2)
    ));
    for (function, length) in quantities.conductor_length_by_function() {
        out.push_str(&format!(
            "| Condutor — {} | {} m |\n",
            function.label(),
            number_pt(length, 2)
        ));
    }
    for (section, length) in quantities.length_by_section() {
        out.push_str(&format!(
            "| Seção {} mm² | {} m |\n",
            number_pt(section, 1),
            number_pt(length, 2)
        ));
    }
    out.push_str(&format!(
        "| Eletroduto ({}) | {} m |\n",
        if quantities.conduit_is_floor {
            "piso por circuito"
        } else {
            "trechos declarados"
        },
        number_pt(quantities.conduit_m, 2)
    ));
    out.push_str(&format!("| Caixas (pontos) | {} |\n", quantities.boxes));
    out.push_str(&format!(
        "| Quadros com DPS | {} |\n",
        quantities.dps_boards
    ));
    for (rating, count) in &quantities.breakers {
        out.push_str(&format!(
            "| Disjuntor {} A | {} |\n",
            number_pt(*rating, 0),
            count
        ));
    }
    for (sensitivity, count) in &quantities.drs {
        out.push_str(&format!("| DR {} mA | {} |\n", sensitivity, count));
    }
    let _ = ConductorFunction::Fase;

    if !quantities.conduit_lines.is_empty() {
        out.push_str("\n## Trechos de eletroduto\n\n");
        out.push_str("| Trecho | Origem | Destino | Comprimento | Circuitos | Cabos | Declarado | Sugerido | Ocupação |\n|---|---|---|---|---|---|---|---|---|\n");
        for line in &quantities.conduit_lines {
            out.push_str(&format!(
                "| {} | {} | {} | {} m | {} | {} | {} | {} mm | {}% |\n",
                line.id,
                line.from,
                line.to,
                number_pt(line.length_m, 2),
                line.circuits.join(", "),
                line.cables,
                line.declared_mm
                    .map(|value| format!("{} mm", number_pt(value, 0)))
                    .unwrap_or_else(|| "—".into()),
                number_pt(line.suggested_mm, 0),
                number_pt(line.fill_pct, 1),
            ));
        }
        out.push_str(
            "\nDiâmetro sugerido por ocupação de 40%; estimativa de projeto, não medição.\n",
        );
    }

    out.push_str("\n## Pontos\n\n");
    out.push_str("| UUID | Handle | Circuito | Tipo | P (W) | FP | Molhado | Descrição |\n|---|---|---|---|---|---|---|---|\n");
    for point in &project.points {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
            point.uuid.chars().take(8).collect::<String>(),
            point.entity_handle,
            point.circuit_id,
            point.kind.label(),
            number_pt(point.power_w, 0),
            number_pt(point.power_factor, 2),
            if point.wet_area { "sim" } else { "não" },
            point.description.replace('|', "/"),
        ));
    }

    out.push_str("\n## Verificações\n\n");
    if findings.is_empty() {
        out.push_str("Nenhuma pendência nas regras implementadas.\n");
    } else {
        let errors = checks::count_by_severity(&findings, Severity::Error);
        let warnings = checks::count_by_severity(&findings, Severity::Warning);
        let infos = checks::count_by_severity(&findings, Severity::Info);
        out.push_str(&format!(
            "{errors} erro(s), {warnings} aviso(s), {infos} informativo(s).\n\n"
        ));
        for finding in &findings {
            out.push_str(&format!(
                "- **{} {}** — {} _({} · {})_\n",
                finding.severity.label(),
                finding.code,
                finding.message,
                finding.action,
                finding.reference
            ));
        }
    }

    out.push_str("\n---\n\nCálculo experimental (Tabelas 35/36/37 da NBR 5410). Resultados não constituem aprovação normativa; exigem revisão por profissional habilitado. Comprimentos são percursos declarados, não medições geométricas.\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::electrical_model::{
        Board, Circuit, CircuitKind, CircuitVoltage, ElectricalPoint, PointKind,
    };
    use electric_calculation::{InstallationMethod, Insulation};

    fn project() -> ElectricalProject {
        let mut project = ElectricalProject {
            project_name: "Obra teste".to_string(),
            default_voltage_v: Some(220.0),
            ..ElectricalProject::default()
        };
        project.boards.push(Board::new("QD1", "Quadro 1"));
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
            uuid: "550e8400-e29b-41d4-a716-446655440000".to_string(),
            entity_handle: 42,
            handles: Vec::new(),
            entity_type: "Circle".to_string(),
            kind: PointKind::Luminaria,
            circuit_id: "C1".to_string(),
            power_w: 300.0,
            power_factor: 0.92,
            description: "Sala".to_string(),
            wet_area: false,
        });
        project.touch();
        project.recalculate();
        project
    }

    #[test]
    fn summary_csv_lists_boards_and_circuits() {
        let csv = summary_csv(&project());
        assert!(csv.contains("Quadro;Nome;Alimentação"));
        assert!(csv.contains("QD1;Quadro 1"));
        assert!(csv.contains("C1;Iluminação"));
        assert!(csv.contains("Calculado em"));
    }

    #[test]
    fn quantities_csv_has_totals() {
        let csv = quantities_csv(&project());
        assert!(csv.contains("Função;Comprimento total (m)"));
        assert!(csv.contains("Eletroduto (piso por circuito);20,00"));
        assert!(csv.contains("Caixas (pontos);1"));
    }

    #[test]
    fn markdown_has_findings_section() {
        let md = markdown_report(&project());
        assert!(md.contains("## Verificações"));
        assert!(md.contains("## Condutores e quantitativos"));
        assert!(md.contains("QDR-006"));
    }

    #[test]
    fn full_workflow_reports_boards_phases_and_quantities() {
        use crate::electrical_model::{Board, Phase, Wiring};
        use electric_calculation::SystemType;
        let mut project = ElectricalProject {
            project_name: "Edifício JN24".to_string(),
            default_voltage_v: Some(380.0),
            system: SystemType::Trifasico,
            ..ElectricalProject::default()
        };
        let mut qd1 = Board::new("QD1", "Quadro geral");
        qd1.phases = 3;
        qd1.main_breaker_a = Some(63.0);
        project.boards.push(qd1);
        let mut qd2 = Board::new("QD2", "Quadro de iluminação");
        qd2.parent_id = Some("QD1".to_string());
        qd2.phases = 1;
        qd2.main_breaker_a = Some(32.0);
        project.boards.push(qd2);

        for (id, board, power, kind, board_phase) in [
            ("C1", "QD1", 3000.0, CircuitKind::Tug, Phase::Auto),
            ("C2", "QD1", 4000.0, CircuitKind::Tue, Phase::Auto),
            ("C3", "QD2", 800.0, CircuitKind::Iluminacao, Phase::Auto),
        ] {
            project.circuits.push(Circuit {
                id: id.to_string(),
                name: format!("Circuito {id}"),
                kind,
                board_id: Some(board.to_string()),
                phase: board_phase,
                voltage: CircuitVoltage::ProjectDefault,
                length_m: 25.0,
                method: InstallationMethod::B1,
                insulation: Insulation::Pvc,
                grouped_circuits: 2,
                breaker_a: None,
                has_dr: kind == CircuitKind::Tue,
dr: None,
                demand_factor: None,
            feeds_board_id: None,
                switch: crate::electrical_model::SwitchSpec::default(),
                notes: String::new(),
                wiring: Some(Wiring::assumed(kind, 1)),
            });
            project.points.push(ElectricalPoint {
                uuid: format!("uuid-{id}"),
                entity_handle: 100 + project.points.len() as u64,
                handles: Vec::new(),
                entity_type: "Circle".to_string(),
                kind: if kind == CircuitKind::Iluminacao {
                    PointKind::Luminaria
                } else {
                    PointKind::Tomada2Pt
                },
                circuit_id: id.to_string(),
                power_w: power,
                power_factor: 0.92,
                description: "Ambiente".to_string(),
                wet_area: false,
            });
        }
        project.touch();
        project.recalculate();

        let csv = summary_csv(&project);
        assert!(csv.contains("QD1;Quadro geral"));
        assert!(csv.contains("QD2;Quadro de iluminação;QD1;1F"));
        assert!(csv.contains("C2;Circuito C2;TUE;QD1;"));

        let md = markdown_report(&project);
        assert!(md.contains("cargas por fase"));
        assert!(md.contains("## Condutores e quantitativos"));
        assert!(md.contains("## Verificações"));

        let quantities = quantities::compute(&project);
        assert!(!quantities.conductors.is_empty());
        assert_eq!(quantities.boards, 2);
        assert_eq!(
            quantities
                .breakers
                .iter()
                .map(|(_, count)| count)
                .sum::<u32>(),
            3
        );
        assert!(quantities.total_conductor_m() > 0.0);
        assert_eq!(quantities.conduit_m, 75.0);

        let findings = checks::run(&project);
        assert!(findings.iter().all(|finding| finding.code != "QDR-001"));
        // C3 está num quadro de 1 fase com composição assumida de 1 fase: ok.
        assert!(!findings.iter().any(
            |finding| finding.code == "FAS-003" && finding.circuit_id.as_deref() == Some("C3")
        ));
    }

    #[test]
    fn csv_escapes_separator_and_quotes() {
        assert_eq!(csv_field("a;b"), "\"a;b\"");
        assert_eq!(csv_field("a\"b"), "\"a\"\"b\"");
        assert_eq!(csv_field("ok"), "ok");
    }

    #[test]
    fn pt_br_number_uses_comma() {
        assert_eq!(number_pt(5.6917, 2), "5,69");
    }
}
