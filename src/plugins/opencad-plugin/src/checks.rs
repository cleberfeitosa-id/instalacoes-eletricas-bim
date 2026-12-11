//! Motor de verificação do projeto elétrico.
//!
//! Cada achado é estruturado (código, severidade, elemento afetado, mensagem,
//! ação sugerida e referência) para que o painel possa listá-lo e o projetista
//! navegar até a entidade no desenho. Regras que dependem de dados que o
//! modelo não possui aparecem como pendência — nunca como aprovação.

use serde::{Deserialize, Serialize};

use crate::electrical_model::{
    CalcStatus, ElectricalProject, PointKind, PHASE_IMBALANCE_LIMIT_PCT,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Error => "ERRO",
            Severity::Warning => "AVISO",
            Severity::Info => "INFO",
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Severity::Error => 0,
            Severity::Warning => 1,
            Severity::Info => 2,
        }
    }
}

/// Um achado da verificação.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    /// Código estável da regra (ex.: `DIM-001`), usado em relatórios e testes.
    pub code: &'static str,
    pub severity: Severity,
    /// Circuito afetado, quando a regra é de circuito.
    pub circuit_id: Option<String>,
    /// Entidade CAD afetada, quando a regra é de ponto.
    pub entity_handle: Option<u64>,
    pub message: String,
    /// O que fazer para resolver.
    pub action: String,
    /// Referência normativa ou critério adotado.
    pub reference: &'static str,
}

impl Finding {
    fn new(
        code: &'static str,
        severity: Severity,
        message: impl Into<String>,
        action: impl Into<String>,
        reference: &'static str,
    ) -> Self {
        Self {
            code,
            severity,
            circuit_id: None,
            entity_handle: None,
            message: message.into(),
            action: action.into(),
            reference,
        }
    }

    fn circuit(mut self, circuit_id: &str) -> Self {
        self.circuit_id = Some(circuit_id.to_string());
        self
    }

    fn point(mut self, handle: u64) -> Self {
        self.entity_handle = Some(handle);
        self
    }

    /// Texto de uma linha usado no painel e no relatório.
    pub fn line(&self) -> String {
        let target = match (&self.circuit_id, self.entity_handle) {
            (Some(circuit), Some(handle)) => format!("{circuit} · entidade {handle}"),
            (Some(circuit), None) => circuit.clone(),
            (None, Some(handle)) => format!("entidade {handle}"),
            (None, None) => "projeto".to_string(),
        };
        format!(
            "{} {} — {} ({})",
            self.severity.label(),
            self.code,
            self.message,
            target
        )
    }
}

/// Roda todas as regras sobre o modelo, em ordem estável de severidade.
pub fn run(project: &ElectricalProject) -> Vec<Finding> {
    let mut findings = Vec::new();
    project_rules(project, &mut findings);
    board_rules(project, &mut findings);
    circuit_rules(project, &mut findings);
    protection_rules(project, &mut findings);
    conduit_rules(project, &mut findings);
    point_rules(project, &mut findings);
    findings.sort_by(|a, b| {
        a.severity
            .rank()
            .cmp(&b.severity.rank())
            .then_with(|| a.code.cmp(b.code))
            .then_with(|| a.circuit_id.cmp(&b.circuit_id))
            .then_with(|| a.entity_handle.cmp(&b.entity_handle))
    });
    findings
}

pub fn count_by_severity(findings: &[Finding], severity: Severity) -> usize {
    findings
        .iter()
        .filter(|finding| finding.severity == severity)
        .count()
}

/// Resumo curto para o cabeçalho do painel.
pub fn summary(findings: &[Finding]) -> String {
    if findings.is_empty() {
        return "Sem pendências nas verificações implementadas.".to_string();
    }
    let errors = count_by_severity(findings, Severity::Error);
    let warnings = count_by_severity(findings, Severity::Warning);
    let infos = count_by_severity(findings, Severity::Info);
    format!("{errors} erro(s) · {warnings} aviso(s) · {infos} info(s)")
}

fn project_rules(project: &ElectricalProject, out: &mut Vec<Finding>) {
    if project.default_voltage_v.is_none() {
        out.push(Finding::new(
            "TEN-001",
            Severity::Error,
            "Tensão padrão do projeto não configurada.",
            "Informe a tensão padrão em Projeto e salve a configuração.",
            "NBR 5410 6.1.1 — tensão nominal da instalação",
        ));
    }
    if project.circuits.is_empty() {
        out.push(Finding::new(
            "ELE-000",
            Severity::Warning,
            "Nenhum circuito criado.",
            "Crie circuitos e vincule os pontos do desenho.",
            "critério do projeto",
        ));
    }
    if !project.calcs.is_empty() && !project.is_calculation_current() {
        out.push(Finding::new(
            "DIM-003",
            Severity::Warning,
            format!(
                "Cálculo desatualizado: entradas na revisão {}, cálculo na revisão {}.",
                project.revision,
                project.calculated_revision.unwrap_or(0)
            ),
            "Execute Calcular e revise os avisos antes de exportar.",
            "critério do projeto — revisão de entrada",
        ));
    }
    if project.calcs.is_empty() && !project.circuits.is_empty() {
        out.push(Finding::new(
            "REV-001",
            Severity::Info,
            "Cálculo ainda não executado.",
            "Execute Calcular para dimensionar seções e proteções.",
            "critério do projeto",
        ));
    }
}

fn board_rules(project: &ElectricalProject, out: &mut Vec<Finding>) {
    if project.boards.is_empty() {
        out.push(Finding::new(
            "QDR-001",
            Severity::Warning,
            "Projeto sem quadro cadastrado.",
            "Cadastre ao menos um quadro e vincule os circuitos a ele.",
            "NBR 5410 6.1 — quadro de distribuição",
        ));
    }
    for board in &project.boards {
        if let Some(parent_id) = board.parent_id.as_deref() {
            if parent_id == board.id {
                out.push(Finding::new(
                    "QDR-003",
                    Severity::Error,
                    format!("Quadro {} é pai de si mesmo.", board.id),
                    "Remova a alimentação do quadro ou escolha outro quadro pai.",
                    "critério do projeto — hierarquia",
                ));
                continue;
            }
            if project.find_board(parent_id).is_none() {
                out.push(Finding::new(
                    "QDR-003",
                    Severity::Error,
                    format!(
                        "Quadro {} aponta para o quadro pai inexistente {parent_id}.",
                        board.id
                    ),
                    "Corrija o quadro de alimentação ou cadastre o quadro pai.",
                    "critério do projeto — hierarquia",
                ));
                continue;
            }
            // Ciclo na hierarquia: percorre no máximo o número de quadros.
            let mut cursor = project.find_board(parent_id);
            let mut steps = 0usize;
            while let Some(current) = cursor {
                if current.id == board.id {
                    out.push(Finding::new(
                        "QDR-004",
                        Severity::Error,
                        format!("Hierarquia de quadros com ciclo envolvendo {}.", board.id),
                        "Reverta uma das alimentações para deixar a árvore acíclica.",
                        "critério do projeto — hierarquia",
                    ));
                    break;
                }
                steps += 1;
                if steps > project.boards.len() {
                    break;
                }
                cursor = current
                    .parent_id
                    .as_deref()
                    .and_then(|id| project.find_board(id));
            }
        }
        if project.board_circuits(&board.id).is_empty() {
            out.push(Finding::new(
                "QDR-005",
                Severity::Info,
                format!(
                    "Quadro {} ({}) sem circuitos vinculados.",
                    board.id, board.name
                ),
                "Vincule circuitos ao quadro ou remova o quadro.",
                "critério do projeto",
            ));
        }
        if board.main_breaker_a.is_none() && !project.board_circuits(&board.id).is_empty() {
            out.push(Finding::new(
                "QDR-006",
                Severity::Warning,
                format!("Quadro {} sem disjuntor geral declarado.", board.id),
                "Informe o disjuntor geral do quadro para verificar a proteção do alimentador.",
                "critério do projeto — proteção do alimentador",
            ));
        }
        // Alimentadores declarados apontando para este quadro.
        let feeders = project.feeder_circuits_of(&board.id);
        if feeders.len() > 1 {
            out.push(Finding::new(
                "QDR-010",
                Severity::Warning,
                format!(
                    "Quadro {} tem {} circuitos alimentadores declarados.",
                    board.id,
                    feeders.len()
                ),
                "Confirme se é redundância intencional; normalmente um quadro tem um único alimentador.",
                "critério do projeto — alimentadores",
            ));
        }
        let phases = project.board_phases(board);
        if phases >= 3 {
            let balance = project.board_balance(&board.id);
            if balance.total_w > 0.0 && balance.imbalance_pct > PHASE_IMBALANCE_LIMIT_PCT {
                out.push(Finding::new(
                    "FAS-001",
                    Severity::Warning,
                    format!(
                        "Desequilíbrio de fases no quadro {}: {:.1}% (limite adotado {:.0}%).",
                        board.id, balance.imbalance_pct, PHASE_IMBALANCE_LIMIT_PCT
                    ),
                    "Revise a atribuição de fases dos circuitos ou redistribua as cargas.",
                    "critério do projeto — balanceamento de fases",
                ));
            }
            for circuit in project.board_circuits(&board.id) {
                if circuit
                    .phase
                    .index()
                    .is_some_and(|index| index >= phases as usize)
                {
                    out.push(
                        Finding::new(
                            "FAS-002",
                            Severity::Error,
                            format!(
                                "Circuito {} está na fase {} de um quadro com {} fase(s).",
                                circuit.id,
                                circuit.phase.label(),
                                phases
                            ),
                            "Escolha uma fase disponível no quadro ou use Auto.",
                            "critério do projeto — fases do quadro",
                        )
                        .circuit(&circuit.id),
                    );
                }
            }
        }
        for circuit in project.board_circuits(&board.id) {
            if project.find_circuit(&circuit.id).is_none() {
                continue;
            }
            if circuit.effective_wiring().phases > phases {
                out.push(
                    Finding::new(
                        "FAS-003",
                        Severity::Error,
                        format!(
                            "Circuito {} usa {} fase(s) em quadro com {}.",
                            circuit.id,
                            circuit.effective_wiring().phases,
                            phases
                        ),
                        "Reduza as fases do circuito ou aumente as fases do quadro.",
                        "critério do projeto — consistência de fases",
                    )
                    .circuit(&circuit.id),
                );
            }
        }
    }
}

fn circuit_rules(project: &ElectricalProject, out: &mut Vec<Finding>) {
    for circuit in &project.circuits {
        // Relação de alimentador: o circuito alimenta um quadro subordinado.
        if let Some(target) = circuit.feeds_board_id.as_deref() {
            if project.find_board(target).is_none() {
                out.push(
                    Finding::new(
                        "QDR-008",
                        Severity::Error,
                        format!(
                            "Circuito {} alimenta o quadro inexistente {target}.",
                            circuit.id
                        ),
                        "Cadastre o quadro ou corrija a relação de alimentação.",
                        "critério do projeto — alimentadores",
                    )
                    .circuit(&circuit.id),
                );
            }
            if circuit.board_id.as_deref() == Some(target) {
                out.push(
                    Finding::new(
                        "QDR-009",
                        Severity::Error,
                        format!("Circuito {} alimenta o próprio quadro em que está.", circuit.id),
                        "Aponte o alimentador para um quadro subordinado diferente do de origem.",
                        "critério do projeto — alimentadores",
                    )
                    .circuit(&circuit.id),
                );
            }
        }
        if circuit.board_id.as_deref().is_none() {
            out.push(
                Finding::new(
                    "QDR-002",
                    Severity::Warning,
                    format!(
                        "Circuito {} ({}) sem quadro vinculado.",
                        circuit.id, circuit.name
                    ),
                    "Vincule o circuito a um quadro no formulário do circuito.",
                    "critério do projeto — origem do circuito",
                )
                .circuit(&circuit.id),
            );
        } else if project
            .find_board(circuit.board_id.as_deref().unwrap_or_default())
            .is_none()
        {
            out.push(
                Finding::new(
                    "QDR-007",
                    Severity::Error,
                    format!(
                        "Circuito {} aponta para quadro inexistente ({}).",
                        circuit.id,
                        circuit.board_id.as_deref().unwrap_or_default()
                    ),
                    "Selecione um quadro existente no formulário do circuito.",
                    "critério do projeto — origem do circuito",
                )
                .circuit(&circuit.id),
            );
        }

        if circuit.voltage == crate::electrical_model::CircuitVoltage::ProjectDefault
            && project.default_voltage_v.is_none()
        {
            out.push(
                Finding::new(
                    "TEN-002",
                    Severity::Error,
                    format!(
                        "Circuito {} usa a tensão padrão do projeto, que não está configurada.",
                        circuit.id
                    ),
                    "Configure a tensão padrão ou informe a tensão do circuito.",
                    "NBR 5410 6.1.1 — tensão nominal da instalação",
                )
                .circuit(&circuit.id),
            );
        }

        let points = project.points_of(&circuit.id);
        if points.is_empty() {
            out.push(
                Finding::new(
                    "ELE-002",
                    Severity::Warning,
                    format!(
                        "Circuito {} ({}) sem pontos vinculados.",
                        circuit.id, circuit.name
                    ),
                    "Vincule pontos ou remova o circuito.",
                    "critério do projeto — carga por circuito",
                )
                .circuit(&circuit.id),
            );
            continue;
        }

        match project.calc_for(&circuit.id) {
            Some(calc) if calc.status == CalcStatus::Error => out.push(
                Finding::new(
                    "DIM-002",
                    Severity::Error,
                    format!(
                        "Circuito {}: dimensionamento não encontrado ({}).",
                        circuit.id, calc.message
                    ),
                    "Revise comprimento, agrupamento, método e cargas do circuito.",
                    "NBR 5410 6.2.5 / 6.2.7 — capacidade e queda",
                )
                .circuit(&circuit.id),
            ),
            Some(calc) if calc.status == CalcStatus::Pending => out.push(
                Finding::new(
                    "DIM-004",
                    Severity::Info,
                    format!("Circuito {} pendente de cálculo.", circuit.id),
                    "Execute Calcular após concluir os pontos.",
                    "critério do projeto",
                )
                .circuit(&circuit.id),
            ),
            Some(calc) => {
                if let Some(minimum) = circuit.kind.minimum_section_mm2() {
                    if calc.section_mm2 > 0.0 && calc.section_mm2 < minimum {
                        out.push(
                            Finding::new(
                                "DIM-001",
                                Severity::Error,
                                format!(
                                    "Circuito {} tem seção {:.1} mm² abaixo do mínimo adotado para {} ({minimum:.1} mm²).",
                                    circuit.id,
                                    calc.section_mm2,
                                    circuit.kind.label()
                                ),
                                "Aumente a seção do circuito ou revise o tipo de circuito.",
                                "NBR 5410 6.2.6.1 — seção mínima",
                            )
                            .circuit(&circuit.id),
                        );
                    }
                }
                let drop_limit = project.effective_drop_limit_pct();
                if calc.voltage_drop_pct > drop_limit {
                    out.push(
                        Finding::new(
                            "DIM-005",
                            Severity::Warning,
                            format!(
                                "Circuito {}: queda de tensão {:.2}% acima do limite adotado de {:.0}%.",
                                circuit.id, calc.voltage_drop_pct, drop_limit
                            ),
                            "Reduza o comprimento, aumente a seção ou revise o percurso.",
                            "NBR 5410 6.2.7 — critério adotado",
                        )
                        .circuit(&circuit.id),
                    );
                }
                if let Some(cumulative) = calc.drop_cumulative_pct {
                    if cumulative > drop_limit {
                        out.push(
                            Finding::new(
                                "DIM-006",
                                Severity::Warning,
                                format!(
                                    "Circuito {}: queda acumulada na cascata de alimentadores {:.2}% excede o limite de {:.0}%.",
                                    circuit.id, cumulative, drop_limit
                                ),
                                "Amplie a seção do circuito ou dos alimentadores da cadeia de quadros.",
                                "NBR 5410 6.2.7 — queda na alimentação considerada",
                            )
                            .circuit(&circuit.id),
                        );
                    }
                }
                // Comprimento máximo por circuito (Builder: 90 m configurável
                // — "Ponto com comprimento máximo excedido").
                let max_len = project.effective_max_point_length_m();
                if circuit.length_m > max_len {
                    out.push(
                        Finding::new(
                            "TRC-001",
                            Severity::Warning,
                            format!(
                                "Circuito {} com comprimento máximo de {:.0} m excedido: \"{:.1}\" m.",
                                circuit.id, max_len, circuit.length_m
                            ),
                            "Encurte o percurso, subdivida em subquadros ou justifique o excesso.",
                            "critério do projeto — comprimento máximo (padrão do Builder: 90 m)",
                        )
                        .circuit(&circuit.id),
                    );
                }
                // Mistura de iluminação e força no mesmo circuito (regra de
                // traçado do Builder).
                let points = project.points_of(&circuit.id);
                let has_light = points
                    .iter()
                    .any(|point| point.kind == PointKind::Luminaria);
                let has_power = points.iter().any(|point| {
                    matches!(
                        point.kind,
                        PointKind::Tomada2Pt
                            | PointKind::Tomada2P
                            | PointKind::Tue
                            | PointKind::Equipamento
                    )
                });
                if has_light && has_power {
                    out.push(
                        Finding::new(
                            "TRC-002",
                            Severity::Warning,
                            format!(
                                "Circuito {}: pontos de iluminação e força no mesmo circuito.",
                                circuit.id
                            ),
                            "Separe em circuitos distintos por função (Boletim/NBR 5410 recomenda separação).",
                            "critério do projeto — separação de funções",
                        )
                        .circuit(&circuit.id),
                    );
                }
                if calc.breaker_a > 0.0 && calc.current_a > calc.breaker_a {
                    out.push(
                        Finding::new(
                            "PRO-001",
                            Severity::Error,
                            format!(
                                "Circuito {}: Ib {:.1} A maior que o disjuntor {:.0} A.",
                                circuit.id, calc.current_a, calc.breaker_a
                            ),
                            "Aumente o disjuntor ou a seção do circuito.",
                            "NBR 5410 6.2.5 — coordenação Ib ≤ In",
                        )
                        .circuit(&circuit.id),
                    );
                }
                if calc.breaker_a > 0.0 && calc.ampacity_a > 0.0 && calc.breaker_a > calc.ampacity_a
                {
                    out.push(
                        Finding::new(
                            "PRO-002",
                            Severity::Error,
                            format!(
                                "Circuito {}: disjuntor {:.0} A acima da capacidade corrigida {:.1} A.",
                                circuit.id, calc.breaker_a, calc.ampacity_a
                            ),
                            "Reduza o disjuntor ou aumente a seção do condutor.",
                            "NBR 5410 6.2.5 — coordenação In ≤ Iz",
                        )
                        .circuit(&circuit.id),
                    );
                }
                if !calc.message.is_empty() && calc.status == CalcStatus::Warning {
                    out.push(
                        Finding::new(
                            "DIM-006",
                            Severity::Info,
                            format!("Circuito {}: {}", circuit.id, calc.message),
                            "Revise a premissa indicada antes de emitir o relatório.",
                            "critério do projeto",
                        )
                        .circuit(&circuit.id),
                    );
                }
            }
            None => out.push(
                Finding::new(
                    "DIM-007",
                    Severity::Info,
                    format!("Circuito {} sem resultado de cálculo.", circuit.id),
                    "Execute Calcular.",
                    "critério do projeto",
                )
                .circuit(&circuit.id),
            ),
        }

        let wiring = circuit.effective_wiring();
        if !wiring.pe {
            out.push(
                Finding::new(
                    "SEG-003",
                    Severity::Error,
                    format!("Circuito {} sem condutor de proteção (PE).", circuit.id),
                    "Declare o condutor PE na composição do circuito.",
                    "NBR 5410 6.2.6.1 — condutor de proteção",
                )
                .circuit(&circuit.id),
            );
        }
        if matches!(circuit.kind, crate::electrical_model::CircuitKind::Comando)
            && wiring.travellers == 0
            && wiring.returns > 0
        {
            out.push(
                Finding::new(
                    "SEG-004",
                    Severity::Info,
                    format!(
                        "Circuito de comando {} sem viajantes declarados (comando simples).",
                        circuit.id
                    ),
                    "Se houver interruptor paralelo/intermediário, informe os viajantes.",
                    "critério do projeto — comandos",
                )
                .circuit(&circuit.id),
            );
        }
        let has_wet_point = points.iter().any(|point| point.wet_area);
        if has_wet_point && !circuit.has_dr {
            out.push(
                Finding::new(
                    "SEG-001",
                    Severity::Warning,
                    format!(
                        "Circuito {} alimenta ponto em área molhada sem DR declarado.",
                        circuit.id
                    ),
                    "Marque DR no circuito ou confirme a dispensa com a norma vigente.",
                    "NBR 5410 5.1.2.2 / 6.3.5 — verificar no caso",
                )
                .circuit(&circuit.id),
            );
        }
        if circuit.kind.requires_dr_hint() && !circuit.has_dr {
            out.push(
                Finding::new(
                    "SEG-005",
                    Severity::Info,
                    format!("Circuito {} (TUE) sem DR declarado.", circuit.id),
                    "Confirme a exigência de DR para este equipamento e local.",
                    "NBR 5410 5.1.2.2 / 6.3.5 — verificar no caso",
                )
                .circuit(&circuit.id),
            );
        }
        if circuit.has_dr && circuit.effective_wiring().neutral && wiring.phases > 1 {
            out.push(
                Finding::new(
                    "SEG-002",
                    Severity::Info,
                    format!(
                        "Circuito {}: DR em circuito trifásico com neutro — confirme o tipo (4 polos).",
                        circuit.id
                    ),
                    "Declare no memorial o número de polos do DR.",
                    "critério do projeto — proteção diferencial",
                )
                .circuit(&circuit.id),
            );
        }
    }
}

fn protection_rules(project: &ElectricalProject, out: &mut Vec<Finding>) {
    for circuit in &project.circuits {
        if let Some(dr) = circuit.effective_dr() {
            let breaker = project.calc_for(&circuit.id).map(|calc| calc.breaker_a);
            if let (Some(rated), Some(breaker)) = (dr.rated_a, breaker) {
                if rated + 0.001 < breaker {
                    out.push(
                        Finding::new(
                            "DR-001",
                            Severity::Error,
                            format!(
                                "Circuito {}: DR de {rated:.0} A é menor que o disjuntor de {breaker:.0} A.",
                                circuit.id
                            ),
                            "Adote DR com corrente nominal igual ou superior à do disjuntor.",
                            "NBR 5410 6.3.5 — proteção diferencial",
                        )
                        .circuit(&circuit.id),
                    );
                }
            }
            let expected = circuit.expected_dr_poles();
            if dr.poles != 0 && dr.poles < expected {
                out.push(
                    Finding::new(
                        "DR-002",
                        Severity::Error,
                        format!(
                            "Circuito {}: DR de {} polo(s) para uma configuração que pede {expected}.",
                            circuit.id, dr.poles
                        ),
                        "Declare DR com os polos necessários (fases + neutro).",
                        "critério do projeto — proteção diferencial",
                    )
                    .circuit(&circuit.id),
                );
            }
            if !matches!(dr.sensitivity_ma, 30 | 100 | 300 | 500) {
                out.push(
                    Finding::new(
                        "DR-003",
                        Severity::Warning,
                        format!(
                            "Circuito {}: sensibilidade de {} mA fora dos valores usuais (30/100/300/500).",
                            circuit.id, dr.sensitivity_ma
                        ),
                        "Confirme a sensibilidade adotada e registre a justificativa.",
                        "critério do projeto — proteção diferencial",
                    )
                    .circuit(&circuit.id),
                );
            }
        }
    }

    for board in &project.boards {
        if !board.dps.is_declared() {
            if !project.board_circuits(&board.id).is_empty() {
                out.push(Finding::new(
                    "DPS-001",
                    Severity::Info,
                    format!("Quadro {} sem DPS declarado.", board.id),
                    "Avalie a necessidade de proteção contra surtos e declare o dispositivo.",
                    "NBR 5410 6.3.5.2 / NBR 5419 — avaliação no caso",
                ));
            }
            continue;
        }
        let dps = board.dps;
        if dps.in_ka <= 0.0 || dps.up_kv <= 0.0 {
            out.push(Finding::new(
                "DPS-002",
                Severity::Warning,
                format!(
                    "Quadro {}: DPS {} sem In (kA) ou Up (kV) declarados.",
                    board.id,
                    dps.kind.label()
                ),
                "Informe a corrente nominal de descarga e o nível de proteção do DPS.",
                "critério do projeto — proteção contra surtos",
            ));
        }
        let expected = if project.board_phases(board) >= 3 {
            4
        } else {
            2
        };
        if dps.poles != 0 && dps.poles < expected {
            out.push(Finding::new(
                "DPS-003",
                Severity::Warning,
                format!(
                    "Quadro {}: DPS de {} polo(s) para um quadro que pede {expected}.",
                    board.id, dps.poles
                ),
                "Declare DPS com proteção em todos os condutores ativos e neutro.",
                "critério do projeto — proteção contra surtos",
            ));
        }
    }

    for circuit in &project.circuits {
        let spec = circuit.switch;
        if spec.mode == crate::electrical_model::SwitchMode::Simples {
            continue;
        }
        let required_points = spec.required_points();
        if spec.points < required_points {
            out.push(
                Finding::new(
                    "CMD-001",
                    Severity::Error,
                    format!(
                        "Circuito {} em {} declara {} ponto(s) de comando; o mínimo é {required_points}.",
                        circuit.id,
                        spec.mode.label(),
                        spec.points
                    ),
                    "Informe a quantidade de interruptores do comando ou revise o modo.",
                    "critério do projeto — topologia de comando",
                )
                .circuit(&circuit.id),
            );
        }
        let required_travellers = spec.required_travellers();
        let declared_travellers = circuit.effective_wiring().travellers;
        if declared_travellers != required_travellers {
            out.push(
                Finding::new(
                    "CMD-002",
                    Severity::Error,
                    format!(
                        "Circuito {} em {}: {} viajante(s) declarado(s), esperado(s) {required_travellers}.",
                        circuit.id,
                        spec.mode.label(),
                        declared_travellers
                    ),
                    "Ajuste os viajantes na composição de condutores.",
                    "critério do projeto — topologia de comando",
                )
                .circuit(&circuit.id),
            );
        }
        let switch_points = project
            .points_of(&circuit.id)
            .iter()
            .filter(|point| point.kind == PointKind::Interruptor)
            .count();
        if switch_points < usize::from(required_points) {
            out.push(
                Finding::new(
                    "CMD-003",
                    Severity::Warning,
                    format!(
                        "Circuito {} em {} tem {switch_points} interruptor(es) vinculado(s); esperado(s) {required_points}.",
                        circuit.id,
                        spec.mode.label()
                    ),
                    "Vincule os interruptores do comando ao circuito no desenho.",
                    "critério do projeto — topologia de comando",
                )
                .circuit(&circuit.id),
            );
        }
    }
}

fn conduit_rules(project: &ElectricalProject, out: &mut Vec<Finding>) {
    for (index, run) in project.conduits.iter().enumerate() {
        if run.length_m <= 0.0 || !run.length_m.is_finite() {
            out.push(Finding::new(
                "CON-001",
                Severity::Error,
                format!(
                    "Trecho {} tem comprimento inválido ({:.2} m).",
                    run.id, run.length_m
                ),
                "Informe o comprimento positivo do trecho.",
                "critério do projeto — topologia de eletrodutos",
            ));
        }
        // Origem/destino são opcionais: o trecho é identificado pela camada e
        // pela geometria. Só o preenchimento parcial (um dos dois) é sinalizado.
        if run.from.trim().is_empty() != run.to.trim().is_empty() {
            out.push(Finding::new(
                "CON-002",
                Severity::Info,
                format!("Trecho {} tem origem ou destino parcial.", run.id),
                "Complete os dois nomes ou deixe ambos vazios (marcação por camada).",
                "critério do projeto — topologia de eletrodutos",
            ));
        }
        if run.circuits.is_empty() {
            out.push(Finding::new(
                "CON-003",
                Severity::Info,
                format!("Trecho {} não compartilha nenhum circuito.", run.id),
                "Vincule os circuitos que passam pelo trecho ou remova-o.",
                "critério do projeto — topologia de eletrodutos",
            ));
        }
        for circuit_id in &run.circuits {
            if project.find_circuit(circuit_id).is_none() {
                out.push(Finding::new(
                    "CON-004",
                    Severity::Error,
                    format!(
                        "Trecho {} referencia o circuito inexistente {circuit_id}.",
                        run.id
                    ),
                    "Corrija a lista de circuitos do trecho.",
                    "critério do projeto — topologia de eletrodutos",
                ));
            }
        }
        if run.handles.is_empty() {
            out.push(Finding::new(
                "CON-008",
                Severity::Info,
                format!(
                    "Trecho {} sem geometria associada (nenhuma linha/polilinha).",
                    run.id
                ),
                "Selecione o traçado no desenho e associe ao trecho para etiquetar os condutores sobre ele.",
                "critério do projeto — topologia de eletrodutos",
            ));
        }
        if project.conduits[..index]
            .iter()
            .any(|other| other.id == run.id)
        {
            out.push(Finding::new(
                "CON-005",
                Severity::Error,
                format!("Identificador de trecho duplicado: {}.", run.id),
                "Renomeie um dos trechos para manter a identidade única.",
                "critério do projeto — topologia de eletrodutos",
            ));
        }
    }

    let quantities = crate::quantities::compute(project);
    for line in &quantities.conduit_lines {
        // Número de curvas excessivo no trecho (Builder verifica o número de
        // curvas entre caixas para garantir a passagem dos condutores).
        if line.bends > 3 {
            out.push(Finding::new(
                "CON-009",
                Severity::Warning,
                format!(
                    "Trecho {} com {} curva(s) entre extremidades (limite adotado: 3).",
                    line.id, line.bends
                ),
                "Acrescente caixa de passagem ou redivida o trecho para não travar a puxada dos cabos.",
                "boa prática de instalação — número de curvas entre caixas",
            ));
        }
        if line.fill_pct > line.fill_limit * 100.0 + 0.001 {
            out.push(Finding::new(
                "CON-006",
                Severity::Error,
                format!(
                    "Trecho {} com ocupação estimada de {:.1}% (limite adotado {:.0}% para {} cabo(s)).",
                    line.id,
                    line.fill_pct,
                    line.fill_limit * 100.0,
                    line.cables
                ),
                format!(
                    "Adote diâmetro nominal de {:.0} mm ou redistribua os circuitos.",
                    line.suggested_mm
                ),
                "critério do projeto — taxa de ocupação",
            ));
        }
        if let Some(declared) = line.declared_mm {
            if declared + 0.01 < line.suggested_mm {
                out.push(Finding::new(
                    "CON-007",
                    Severity::Warning,
                    format!(
                        "Trecho {} declara {declared:.0} mm; a ocupação pede {:.0} mm.",
                        line.id, line.suggested_mm
                    ),
                    "Aumente o diâmetro declarado ou reduza a quantidade de cabos.",
                    "critério do projeto — taxa de ocupação",
                ));
            }
        }
    }
}

fn point_rules(project: &ElectricalProject, out: &mut Vec<Finding>) {
    for point in &project.points {
        if project.find_circuit(&point.circuit_id).is_none() {
            out.push(
                Finding::new(
                    "ELE-001",
                    Severity::Error,
                    format!(
                        "Ponto {} aponta para o circuito inexistente {}.",
                        point.uuid.chars().take(8).collect::<String>(),
                        point.circuit_id
                    ),
                    "Carregue o ponto no painel e atribua um circuito existente.",
                    "critério do projeto — vínculo ponto→circuito",
                )
                .point(point.entity_handle),
            );
        }
        if point.entity_handle == 0 {
            out.push(
                Finding::new(
                    "ELE-003",
                    Severity::Warning,
                    format!(
                        "Ponto {} sem handle de entidade (migração v1).",
                        point.uuid.chars().take(8).collect::<String>()
                    ),
                    "Reatribua o ponto a uma entidade do desenho.",
                    "critério do projeto — vínculo com o desenho",
                )
                .point(point.entity_handle),
            );
        }
        if point.kind == PointKind::Interruptor && point.power_w > 0.0 {
            out.push(
                Finding::new(
                    "ELE-004",
                    Severity::Info,
                    format!(
                        "Interruptor {} com potência de {} W declarada.",
                        point.uuid.chars().take(8).collect::<String>(),
                        point.power_w
                    ),
                    "Interruptores não consomem: confirme se a carga pertence a outro ponto.",
                    "critério do projeto — carga por ponto",
                )
                .point(point.entity_handle),
            );
        }
        if point.kind.is_load() && point.power_w <= 0.0 {
            out.push(
                Finding::new(
                    "ELE-005",
                    Severity::Warning,
                    format!(
                        "Ponto {} ({}) sem potência declarada.",
                        point.uuid.chars().take(8).collect::<String>(),
                        point.kind.label()
                    ),
                    "Informe a potência do ponto ou remova o vínculo.",
                    "critério do projeto — carga por ponto",
                )
                .point(point.entity_handle),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::electrical_model::{
        Board, Circuit, CircuitKind, CircuitVoltage, ElectricalPoint, Phase, Wiring,
    };
    use electric_calculation::{InstallationMethod, Insulation, SystemType};

    fn base_project() -> ElectricalProject {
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
            wiring: Some(Wiring::assumed(CircuitKind::Iluminacao, 1)),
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
    fn clean_project_has_no_errors() {
        let project = base_project();
        let findings = run(&project);
        assert_eq!(count_by_severity(&findings, Severity::Error), 0);
        // Circuito de iluminação sem DR não gera aviso por si só.
        assert!(findings.iter().all(|finding| finding.code != "SEG-001"));
    }

    #[test]
    fn missing_voltage_is_error() {
        let mut project = base_project();
        project.default_voltage_v = None;
        let findings = run(&project);
        assert!(findings.iter().any(|finding| finding.code == "TEN-001"));
    }

    #[test]
    fn circuit_without_board_is_warned() {
        let mut project = base_project();
        project.circuits[0].board_id = None;
        let findings = run(&project);
        assert!(findings.iter().any(|finding| finding.code == "QDR-002"));
    }

    #[test]
    fn missing_pe_is_error() {
        let mut project = base_project();
        let mut wiring = project.circuits[0].effective_wiring();
        wiring.pe = false;
        project.circuits[0].wiring = Some(wiring);
        project.touch();
        project.recalculate();
        let findings = run(&project);
        assert!(findings.iter().any(|finding| finding.code == "SEG-003"));
    }

    #[test]
    fn wet_area_without_dr_is_warned() {
        let mut project = base_project();
        project.points[0].wet_area = true;
        project.touch();
        project.recalculate();
        let findings = run(&project);
        assert!(findings.iter().any(|finding| finding.code == "SEG-001"));
    }

    #[test]
    fn stale_calculation_is_warned() {
        let mut project = base_project();
        project.touch();
        let findings = run(&project);
        assert!(findings.iter().any(|finding| finding.code == "DIM-003"));
    }

    #[test]
    fn hierarchy_cycle_is_error() {
        let mut project = base_project();
        project.boards.push(Board::new("QD2", "Quadro 2"));
        project.boards[0].parent_id = Some("QD2".to_string());
        project.boards[1].parent_id = Some("QD1".to_string());
        let findings = run(&project);
        assert!(findings.iter().any(|finding| finding.code == "QDR-004"));
    }

    #[test]
    fn missing_parent_board_is_error() {
        let mut project = base_project();
        project.boards[0].parent_id = Some("QM9".to_string());
        let findings = run(&project);
        assert!(findings.iter().any(|finding| finding.code == "QDR-003"));
    }

    #[test]
    fn phase_imbalance_is_warned_for_three_phase_board() {
        let mut project = ElectricalProject {
            default_voltage_v: Some(380.0),
            system: SystemType::Trifasico,
            ..ElectricalProject::default()
        };
        project.boards.push(Board::new("QD1", "Quadro 1"));
        project.boards[0].phases = 3;
        for (index, power) in [("C1", 3000.0), ("C2", 100.0)] {
            project.circuits.push(Circuit {
                id: index.to_string(),
                name: index.to_string(),
                kind: CircuitKind::Tug,
                board_id: Some("QD1".to_string()),
                phase: Phase::Auto,
                voltage: CircuitVoltage::ProjectDefault,
                length_m: 10.0,
                method: InstallationMethod::B1,
                insulation: Insulation::Pvc,
                grouped_circuits: 1,
                breaker_a: None,
                has_dr: true,
dr: None,
                demand_factor: None,
            feeds_board_id: None,
                switch: crate::electrical_model::SwitchSpec::default(),
                notes: String::new(),
                wiring: Some(Wiring::assumed(CircuitKind::Tug, 1)),
            });
            project.points.push(ElectricalPoint {
                uuid: format!("uuid-{index}"),
                entity_handle: 100 + project.points.len() as u64,
                handles: Vec::new(),
                entity_type: "Circle".to_string(),
                kind: PointKind::Tomada2Pt,
                circuit_id: index.to_string(),
                power_w: power,
                power_factor: 1.0,
                description: String::new(),
                wet_area: false,
            });
        }
        project.touch();
        project.recalculate();
        let findings = run(&project);
        // Duas cargas muito diferentes em três fases deixam desequilíbrio real.
        assert!(findings.iter().any(|finding| finding.code == "FAS-001"));
    }

    #[test]
    fn findings_are_sorted_by_severity() {
        let mut project = base_project();
        project.default_voltage_v = None;
        project.circuits[0].board_id = None;
        project.touch();
        let findings = run(&project);
        let ranks: Vec<u8> = findings
            .iter()
            .map(|finding| finding.severity.rank())
            .collect();
        let mut sorted = ranks.clone();
        sorted.sort();
        assert_eq!(ranks, sorted);
        assert!(findings.iter().any(|finding| finding.code == "TEN-001"));
    }
}
