//! Modelo elétrico persistido no desenho.
//!
//! O projeto vive em um XRecord do dicionário nomeado (`FEITOSA_ELEC` /
//! `PROJECT`) e cada ponto guarda sua identidade em XDATA na própria entidade
//! CAD. O desenho é a fonte de verdade: handles e UUIDs ligam os dois lados.
//!
//! Regras deliberadas:
//! - nenhuma tensão é presumida enquanto o projetista não configurar o projeto;
//! - quadros e fases são dados explícitos; o balanceamento automático é uma
//!   sugestão derivada, nunca um valor gravado sem revisão;
//! - toda alteração incrementa `revision` e marca o cálculo como desatualizado;
//! - valores calculados guardam a revisão que os produziu;
//! - o schema é versionado e aceita migração dos probes v1/v2.

use serde::{Deserialize, Serialize};

use electric_calculation::{
    calculate, CalculationError, CalculationInput, CalculationReport, ConductorMaterial,
    InstallationMethod, Insulation, SystemType,
};

pub const SCHEMA_VERSION: u16 = 8;
pub const APP_ID: &str = "FEITOSA_ELEC";
pub const PROJECT_RECORD: &str = "PROJECT";
pub const MAX_NAME: usize = 80;
pub const MAX_DESCRIPTION: usize = 160;
/// Queda de tensão máxima adotada como critério de projeto (%). A NBR 5410
/// fixa limites por instalação; aqui é um parâmetro explícito e revisável.
pub const VOLTAGE_DROP_LIMIT_PCT: f64 = 4.0;
/// Desequilíbrio entre fases acima do qual o quadro é sinalizado (%).
pub const PHASE_IMBALANCE_LIMIT_PCT: f64 = 10.0;

/// Modelo completo do projeto elétrico vinculado ao desenho.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElectricalProject {
    pub schema_version: u16,
    #[serde(default)]
    pub project_name: String,
    /// `None` até o projetista configurar; nunca assumimos 127/220 V.
    #[serde(default)]
    pub default_voltage_v: Option<f64>,
    #[serde(default)]
    pub system: SystemType,
    #[serde(default = "default_frequency")]
    pub frequency_hz: f64,
    #[serde(default)]
    pub utility: String,
    #[serde(default)]
    pub standard: String,
    #[serde(default = "default_ambient_temperature")]
    pub ambient_temperature_c: f64,
    /// Quadros do projeto (QD1, QM1...). Vazio em projetos migrados.
    #[serde(default)]
    pub boards: Vec<Board>,
    /// Incrementada a cada alteração de dados de entrada.
    #[serde(default)]
    pub revision: u64,
    /// Revisão em que o último cálculo completo foi executado.
    #[serde(default)]
    pub calculated_revision: Option<u64>,
    #[serde(default)]
    pub last_calculated_at: String,
    #[serde(default)]
    pub circuits: Vec<Circuit>,
    #[serde(default)]
    pub points: Vec<ElectricalPoint>,
    /// Trechos de eletroduto declarados. Quando presentes, substituem a soma
    /// dos percursos dos circuitos como quantitativo de eletroduto.
    #[serde(default)]
    pub conduits: Vec<ConduitRun>,
    /// Camadas (aceitam `*` e `?`) que representam eletrodutos no desenho.
    /// O comando de marcação varre essas camadas sem pedir origem/destino.
    #[serde(default = "default_conduit_layers")]
    pub conduit_layers: Vec<String>,
    /// Símbolos do projeto: papel (`luminaria`, `tomada`, `interruptor`,
    /// `tue`, `quadro`, `disjuntor`, `dr`, `dps`) → nome do bloco no desenho.
    /// Sem entrada, o diagrama usa a biblioteca vetorial interna do plugin.
    #[serde(default)]
    pub symbols: std::collections::BTreeMap<String, String>,
    /// Limite de queda de tensão adotado (%) — sobrepõe o padrão global.
    #[serde(default)]
    pub voltage_drop_limit_pct: Option<f64>,
    /// Limites de queda PARCIAIS por função, espelhando a configuração do
    /// Builder ("Queda de tensão admissível" por Iluminação/Força/Alimentação).
    /// Ausente = cai para o limite geral do projeto.
    #[serde(default)]
    pub drop_limit_iluminacao_pct: Option<f64>,
    #[serde(default)]
    pub drop_limit_forca_pct: Option<f64>,
    #[serde(default)]
    pub drop_limit_alimentacao_pct: Option<f64>,
    /// Comprimento máximo por circuito até o ponto mais distante (m).
    /// O Builder adota 90 m como padrão configurável ("comprimento máximo").
    #[serde(default)]
    pub max_point_length_m: Option<f64>,
    #[serde(default)]
    pub calcs: Vec<CircuitCalc>,
}

fn default_conduit_layers() -> Vec<String> {
    vec![
        "EL-Condutos*".to_string(),
        "ELETRODUTO*".to_string(),
        "ELETRODUTOS*".to_string(),
    ]
}

fn default_conduit_material() -> String {
    "PVC".to_string()
}

fn default_frequency() -> f64 {
    60.0
}

fn default_ambient_temperature() -> f64 {
    30.0
}

impl Default for ElectricalProject {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            project_name: String::new(),
            default_voltage_v: None,
            system: SystemType::Monofasico,
            frequency_hz: default_frequency(),
            utility: "Enel Ceará".to_string(),
            standard: "NBR 5410".to_string(),
            ambient_temperature_c: default_ambient_temperature(),
            boards: Vec::new(),
            revision: 0,
            calculated_revision: None,
            last_calculated_at: String::new(),
            circuits: Vec::new(),
            points: Vec::new(),
            conduits: Vec::new(),
            conduit_layers: default_conduit_layers(),
            symbols: std::collections::BTreeMap::new(),
            voltage_drop_limit_pct: None,
            drop_limit_iluminacao_pct: None,
            drop_limit_forca_pct: None,
            drop_limit_alimentacao_pct: None,
            max_point_length_m: None,
            calcs: Vec::new(),
        }
    }
}

impl ElectricalProject {
    pub fn touch(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    /// Limite de queda de tensão efetivo do projeto (%): configurado pelo
    /// projetista ou o padrão global do plugin.
    pub fn effective_drop_limit_pct(&self) -> f64 {
        self.voltage_drop_limit_pct
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(VOLTAGE_DROP_LIMIT_PCT)
    }

    fn configured_limit(value: Option<f64>, fallback: f64) -> f64 {
        value
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(fallback)
    }

    /// Limite de queda PARCIAL aplicável ao circuito, pela sua função
    /// (iluminação/força/alimentação), com fallback para o limite geral.
    /// Espelha "Queda de tensão admissível" por função do Builder.
    pub fn drop_limit_for(&self, circuit: &Circuit) -> f64 {
        let general = self.effective_drop_limit_pct();
        let is_feeder = circuit.feeds_board_id.is_some();
        match circuit.kind {
            CircuitKind::Iluminacao | CircuitKind::Comando => {
                Self::configured_limit(self.drop_limit_iluminacao_pct, general)
            }
            CircuitKind::Tug | CircuitKind::Tue => {
                Self::configured_limit(self.drop_limit_forca_pct, general)
            }
            CircuitKind::Outro if is_feeder => {
                Self::configured_limit(self.drop_limit_alimentacao_pct, general)
            }
            CircuitKind::Outro => general,
        }
    }

    /// Comprimento máximo adotado por circuito (m): configurado ou 90 m,
    /// como no verificador de traçado do Builder.
    pub fn effective_max_point_length_m(&self) -> f64 {
        self.max_point_length_m
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(90.0)
    }

    /// Circuitos que alimentam o quadro informado (`feeds_board_id`).
    pub fn feeder_circuits_of<'a>(&'a self, board_id: &str) -> Vec<&'a Circuit> {
        self.circuits
            .iter()
            .filter(|circuit| circuit.feeds_board_id.as_deref() == Some(board_id))
            .collect()
    }

    /// Quadro de demanda: demanda efetiva por quadro (já com fator aplicado
    /// no cálculo de cada circuito). Espelha o quadro de demanda do Builder.
    pub fn demand_totals(&self) -> Vec<(&Option<String>, f64)> {
        let mut rows: Vec<(&Option<String>, f64)> = Vec::new();
        for circuit in &self.circuits {
            let Some(calc) = self.calc_for(&circuit.id) else {
                continue;
            };
            if calc.status == CalcStatus::Error {
                continue;
            }
            if let Some(row) = rows
                .iter_mut()
                .find(|(board, _)| **board == circuit.board_id)
            {
                row.1 += calc.demand_w;
            } else {
                rows.push((&circuit.board_id, calc.demand_w));
            }
        }
        rows
    }

    pub fn total_demand_w(&self) -> f64 {
        self.circuits
            .iter()
            .filter_map(|circuit| self.calc_for(&circuit.id))
            .filter(|calc| calc.status != CalcStatus::Error)
            .map(|calc| calc.demand_w)
            .sum()
    }

    pub fn is_calculation_current(&self) -> bool {
        self.calculated_revision == Some(self.revision)
    }

    pub fn find_circuit(&self, id: &str) -> Option<&Circuit> {
        self.circuits.iter().find(|circuit| circuit.id == id)
    }

    pub fn find_circuit_mut(&mut self, id: &str) -> Option<&mut Circuit> {
        self.circuits.iter_mut().find(|circuit| circuit.id == id)
    }

    pub fn points_of(&self, circuit_id: &str) -> Vec<&ElectricalPoint> {
        self.points
            .iter()
            .filter(|point| point.circuit_id == circuit_id)
            .collect()
    }

    pub fn point_by_handle(&self, handle: u64) -> Option<&ElectricalPoint> {
        self.points
            .iter()
            .find(|point| point.entity_handle == handle || point.handles.contains(&handle))
    }

    pub fn effective_voltage(&self, circuit: &Circuit) -> Option<f64> {
        match circuit.voltage {
            CircuitVoltage::ProjectDefault => self.default_voltage_v,
            CircuitVoltage::Override(value) => Some(value),
        }
    }

    // ── Quadros ─────────────────────────────────────────────────────────────

    pub fn find_board(&self, id: &str) -> Option<&Board> {
        self.boards.iter().find(|board| board.id == id)
    }

    pub fn find_board_mut(&mut self, id: &str) -> Option<&mut Board> {
        self.boards.iter_mut().find(|board| board.id == id)
    }

    pub fn board_circuits(&self, board_id: &str) -> Vec<&Circuit> {
        self.circuits
            .iter()
            .filter(|circuit| circuit.board_id.as_deref() == Some(board_id))
            .collect()
    }

    pub fn circuit_board(&self, circuit: &Circuit) -> Option<&Board> {
        circuit
            .board_id
            .as_deref()
            .and_then(|board_id| self.find_board(board_id))
    }

    /// Próximo identificador livre na série QD1, QD2, ...
    pub fn next_board_id(&self) -> String {
        for index in 1..=9999u32 {
            let candidate = format!("QD{index}");
            if self.find_board(&candidate).is_none() {
                return candidate;
            }
        }
        "QD9999".to_string()
    }

    // ── Trechos de eletroduto ───────────────────────────────────────────────

    pub fn find_conduit(&self, id: &str) -> Option<&ConduitRun> {
        self.conduits.iter().find(|run| run.id == id)
    }

    pub fn find_conduit_mut(&mut self, id: &str) -> Option<&mut ConduitRun> {
        self.conduits.iter_mut().find(|run| run.id == id)
    }

    /// Próximo identificador livre na série T1, T2, ...
    pub fn next_conduit_id(&self) -> String {
        for index in 1..=9999u32 {
            let candidate = format!("T{index}");
            if self.find_conduit(&candidate).is_none() {
                return candidate;
            }
        }
        "T9999".to_string()
    }

    /// Tensão efetiva do quadro: override próprio ou tensão padrão do projeto.
    pub fn board_voltage(&self, board: &Board) -> Option<f64> {
        match board.voltage {
            CircuitVoltage::ProjectDefault => self.default_voltage_v,
            CircuitVoltage::Override(value) => Some(value),
        }
    }

    /// Fases efetivas do quadro (1..3). 0 significa "derivar do sistema".
    pub fn board_phases(&self, board: &Board) -> u8 {
        match board.phases {
            0 => match self.system {
                SystemType::Monofasico => 1,
                SystemType::Trifasico => 3,
            },
            value => value.clamp(1, 3),
        }
    }

    /// Potência instalada dos circuitos de um quadro.
    pub fn board_power_w(&self, board_id: &str) -> f64 {
        self.board_circuits(board_id)
            .iter()
            .map(|circuit| self.circuit_demand_w(&circuit.id))
            .sum()
    }

    pub fn circuit_demand_w(&self, circuit_id: &str) -> f64 {
        match self.calc_for(circuit_id) {
            Some(calc) => calc.demand_w,
            None => self
                .points_of(circuit_id)
                .iter()
                .map(|point| point.power_w)
                .sum(),
        }
    }

    pub fn circuit_current_a(&self, circuit_id: &str) -> f64 {
        self.calc_for(circuit_id)
            .map(|calc| calc.current_a)
            .unwrap_or(0.0)
    }

    /// Atribuição de fases do quadro: manual quando declarada, automática
    /// (gulosa, maior carga primeiro) para os circuitos em `Auto`.
    ///
    /// O resultado é sempre uma sugestão derivada — nada é gravado no modelo.
    pub fn phase_assignment(&self, board_id: &str) -> Vec<(String, Phase)> {
        let Some(board) = self.find_board(board_id) else {
            return Vec::new();
        };
        let phase_count = self.board_phases(board).clamp(1, 3) as usize;
        let phases = [Phase::R, Phase::S, Phase::T];
        let mut circuits: Vec<&Circuit> = self.board_circuits(board_id);
        circuits.sort_by(|a, b| {
            self.circuit_demand_w(&b.id)
                .partial_cmp(&self.circuit_demand_w(&a.id))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.id.cmp(&b.id))
        });
        let mut loads = [0.0f64; 3];
        let mut assignment: Vec<(String, Phase)> = Vec::new();
        for circuit in circuits {
            let wanted = match circuit.phase {
                Phase::Auto => None,
                fixed => Some(fixed),
            };
            let phase = match wanted {
                Some(fixed) => fixed,
                None => (0..phase_count)
                    .min_by(|a, b| {
                        loads[*a]
                            .partial_cmp(&loads[*b])
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then_with(|| a.cmp(b))
                    })
                    .map(|index| phases[index])
                    .unwrap_or(Phase::R),
            };
            if let Some(index) = phase.index() {
                if index < phase_count {
                    loads[index] += self.circuit_demand_w(&circuit.id);
                }
            }
            assignment.push((circuit.id.clone(), phase));
        }
        assignment
    }

    pub fn phase_of(&self, board_id: &str, circuit_id: &str) -> Option<Phase> {
        self.phase_assignment(board_id)
            .into_iter()
            .find(|(id, _)| id == circuit_id)
            .map(|(_, phase)| phase)
    }

    pub fn board_balance(&self, board_id: &str) -> BoardBalance {
        let Some(board) = self.find_board(board_id) else {
            return BoardBalance::default();
        };
        let phase_count = self.board_phases(board).clamp(1, 3) as usize;
        let mut loads = [0.0f64; 3];
        for (circuit_id, phase) in self.phase_assignment(board_id) {
            if let Some(index) = phase.index() {
                if index < phase_count {
                    loads[index] += self.circuit_demand_w(&circuit_id);
                }
            }
        }
        let active = &loads[..phase_count];
        let total: f64 = active.iter().sum();
        let mean = if active.is_empty() {
            0.0
        } else {
            total / active.len() as f64
        };
        let worst = active
            .iter()
            .copied()
            .map(|load| (load - mean).abs())
            .fold(0.0, f64::max);
        let imbalance_pct = if mean > 0.0 {
            worst * 100.0 / mean
        } else {
            0.0
        };
        BoardBalance {
            per_phase_w: loads,
            phase_count,
            total_w: total,
            imbalance_pct,
        }
    }

    /// Próximo identificador livre na série C1, C2, ...
    pub fn next_circuit_id(&self) -> String {
        for index in 1..=9999u32 {
            let candidate = format!("C{index}");
            if !self.circuits.iter().any(|circuit| circuit.id == candidate) {
                return candidate;
            }
        }
        "C9999".to_string()
    }

    pub fn installed_power_w(&self) -> f64 {
        self.points.iter().map(|point| point.power_w).sum()
    }

    pub fn total_points(&self) -> usize {
        self.points.len()
    }

    /// Calcula todos os circuitos com pontos e grava o resultado no modelo.
    /// Circuitos vazios ficam pendentes, nunca "aprovados" silenciosamente.
    pub fn recalculate(&mut self) -> usize {
        let revision = self.revision;
        let mut calcs = Vec::new();
        for circuit in &self.circuits {
            let points = self.points_of(&circuit.id);
            if points.is_empty() {
                calcs.push(CircuitCalc::pending(
                    &circuit.id,
                    revision,
                    "Sem pontos vinculados.",
                ));
                continue;
            }
            match self.calculate_circuit(circuit) {
                Ok((demand_w, current_a, report, mut warnings)) => {
                    let breaker_a = match circuit.breaker_a {
                        Some(value)
                            if value >= current_a && value <= report.capacidade_conducao_a =>
                        {
                            warnings.push(format!("Disjuntor manual adotado: {value:.0} A."));
                            value
                        }
                        Some(value) => {
                            warnings.push(format!(
                                "Disjuntor manual {value:.0} A não atende à coordenação; adotado o automático {:.0} A.",
                                report.disjuntor_recomendado_a
                            ));
                            report.disjuntor_recomendado_a
                        }
                        None => report.disjuntor_recomendado_a,
                    };
                    if let Some(minimum) = circuit.kind.minimum_section_mm2() {
                        if report.secao_adotada_mm2 < minimum {
                            warnings.push(format!(
                                "Seção {:.1} mm² abaixo do mínimo adotado para {} ({minimum:.1} mm²).",
                                report.secao_adotada_mm2,
                                circuit.kind.label()
                            ));
                        }
                    }
                    let drop_limit = self.drop_limit_for(circuit);
                    if report.queda_tensao_percentual > drop_limit {
                        warnings.push(format!(
                            "Queda de tensão {:.2}% acima do limite adotado de {drop_limit:.2}%.",
                            report.queda_tensao_percentual
                        ));
                    }
                    let status = if warnings.is_empty() {
                        CalcStatus::Ok
                    } else {
                        CalcStatus::Warning
                    };
                    calcs.push(CircuitCalc {
                        circuit_id: circuit.id.clone(),
                        revision,
                        demand_w,
                        current_a,
                        section_mm2: report.secao_adotada_mm2,
                        breaker_a,
                        ampacity_a: report.capacidade_conducao_a,
                        voltage_drop_pct: report.queda_tensao_percentual,
                        drop_cumulative_pct: None,
                        status,
                        message: warnings.join(" "),
                    });
                }
                Err(message) => {
                    calcs.push(CircuitCalc {
                        circuit_id: circuit.id.clone(),
                        revision,
                        demand_w: points.iter().map(|point| point.power_w).sum(),
                        current_a: 0.0,
                        section_mm2: 0.0,
                        breaker_a: 0.0,
                        ampacity_a: 0.0,
                        voltage_drop_pct: 0.0,
                        drop_cumulative_pct: None,
                        status: CalcStatus::Error,
                        message,
                    });
                }
            }
        }

        // Cascata de queda de tensão: acumula as quedas próprias dos
        // alimentadores acima de cada circuito (relação `feeds_board_id`),
        // como no quadro de quedas do Builder. Requer cálculo atual de todos
        // os elos; cadeia incompleta ou cíclica fica sem acumulado.
        let own_drops: std::collections::HashMap<String, f64> = calcs
            .iter()
            .filter(|calc| matches!(calc.status, CalcStatus::Ok | CalcStatus::Warning))
            .map(|calc| (calc.circuit_id.clone(), calc.voltage_drop_pct))
            .collect();
        for index in 0..calcs.len() {
            let circuit_id = calcs[index].circuit_id.clone();
            let Some(circuit) = self.find_circuit(&circuit_id) else {
                continue;
            };
            let Some(cumulative) =
                self.cumulative_drop_pct(&own_drops, circuit)
            else {
                continue;
            };
            // Limite por função do circuito (iluminação/força/alimentação).
            let limit_here = self.drop_limit_for(circuit);
            let calc = &mut calcs[index];
            calc.drop_cumulative_pct = Some(cumulative);
            if cumulative > limit_here && calc.voltage_drop_pct <= limit_here {
                calc.message.push_str(&format!(
                    "Queda acumulada {:.2}% (cascata de alimentadores) excede o limite de {limit_here:.2}%.",
                    cumulative
                ));
                if calc.status == CalcStatus::Ok {
                    calc.status = CalcStatus::Warning;
                }
            }
        }
        self.calcs = calcs;
        self.calculated_revision = Some(revision);
        self.last_calculated_at = utc_timestamp_now();
        self.calcs.len()
    }

    /// Queda de tensão acumulada do circuito: a própria + as quedas próprias
    /// dos alimentadores da cadeia de quadros, seguindo `feeds_board_id`.
    /// `None` quando a cadeia não dá para fechar com cálculos atuais.
    pub(crate) fn cumulative_drop_pct(
        &self,
        own_drops: &std::collections::HashMap<String, f64>,
        circuit: &Circuit,
    ) -> Option<f64> {
        let mut acc = *own_drops.get(&circuit.id)?;
        let mut visited: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut board = circuit.board_id.clone()?;
        visited.insert(board.clone());
        for _ in 0..16 {
            let feeders = self.feeder_circuits_of(&board);
            let mut best: Option<(f64, String, String)> = None; // (queda, id, board de origem)
            let mut uncalculated = false;
            for feeder in feeders {
                if feeder.id == circuit.id {
                    continue;
                }
                match own_drops.get(&feeder.id) {
                    Some(drop) => {
                        if best.as_ref().map(|(b, _, _)| *drop > *b).unwrap_or(true) {
                            best = Some((
                                *drop,
                                feeder.id.clone(),
                                feeder.board_id.clone()?,
                            ));
                        }
                    }
                    None => uncalculated = true,
                }
            }
            match best {
                Some((drop, _, origin_board)) => {
                    acc += drop;
                    if !visited.insert(origin_board.clone()) {
                        return None; // ciclo de alimentadores
                    }
                    board = origin_board;
                }
                None => {
                    return if uncalculated { None } else { Some(acc) };
                }
            }
        }
        None // cadeia excessivamente profunda: tratada como desconhecida
    }

    fn calculate_circuit(
        &self,
        circuit: &Circuit,
    ) -> Result<(f64, f64, CalculationReport, Vec<String>), String> {
        let points = self.points_of(&circuit.id);
        let installed_w: f64 = points.iter().map(|point| point.power_w).sum();
        let demand_factor = match circuit.demand_factor {
            Some(factor) if factor.is_finite() && factor > 0.0 && factor <= 1.0 => factor,
            Some(factor) => {
                return Err(format!("Fator de demanda inválido ({factor})."));
            }
            None => 1.0,
        };
        let demand_w = installed_w * demand_factor;
        let apparent_va: f64 = points
            .iter()
            .map(|point| point.power_w / point.power_factor)
            .sum::<f64>()
            * demand_factor;
        if !demand_w.is_finite() || demand_w <= 0.0 {
            return Err("Potência total inválida.".to_string());
        }
        if !apparent_va.is_finite() || apparent_va <= 0.0 {
            return Err("Fator de potência inválido nos pontos do circuito.".to_string());
        }
        let voltage = self
            .effective_voltage(circuit)
            .ok_or_else(|| "Tensão do circuito não configurada.".to_string())?;
        let fp_equivalent = (demand_w / apparent_va).clamp(0.05, 1.0);
        // Sistema do circuito, não do projeto: um circuito monofásico em
        // quadro trifásico continua sendo calculado como monofásico.
        let wiring = circuit.effective_wiring();
        let circuit_system = if wiring.phases >= 2 {
            SystemType::Trifasico
        } else {
            SystemType::Monofasico
        };
        let n_condutores_carregados = match circuit_system {
            SystemType::Monofasico => 2,
            SystemType::Trifasico => wiring.phases.clamp(2, 3),
        };
        let input = CalculationInput {
            potencia_w: demand_w,
            fp: fp_equivalent,
            tensao_v: voltage,
            comprimento_m: circuit.length_m,
            condutor_material: ConductorMaterial::Cobre,
            instalacao_tipo: electric_calculation::InstallationType::EletrodutoEmbutido,
            n_condutores_carregados,
            temperatura_ambiente_c: self.ambient_temperature_c,
            n_circuitos: circuit.grouped_circuits.max(1),
            metodo_instalacao: circuit.method,
            isolacao: circuit.insulation,
            sistema: circuit_system,
            secao_minima_mm2: circuit.kind.minimum_section_mm2(),
            queda_maxima_percentual: self.effective_drop_limit_pct(),
        };
        let report = calculate(input).map_err(describe_calculation_error)?;
        let current_a = report.corrente_projeto_a;
        let mut warnings = Vec::new();
        if demand_factor != 1.0 {
            warnings.push(format!(
                "Fator de demanda {demand_factor}: potência instalada {installed_w:.0} W, demanda efetiva {demand_w:.0} W."
            ));
        }

        if let Some(breaker) = circuit.breaker_a {
            if breaker < current_a {
                warnings.push(format!(
                    "Disjuntor informado {breaker:.0} A é menor que a corrente de projeto {current_a:.1} A."
                ));
            } else if breaker > report.capacidade_conducao_a {
                warnings.push(format!(
                    "Disjuntor informado {breaker:.0} A excede a capacidade corrigida do condutor ({:.0} A).",
                    report.capacidade_conducao_a
                ));
            }
        }
        if circuit.voltage == CircuitVoltage::ProjectDefault && self.default_voltage_v.is_none() {
            warnings.push("Circuito usa a tensão padrão, que não está configurada.".to_string());
        }
        Ok((demand_w, current_a, report, warnings))
    }

    pub fn calc_for(&self, circuit_id: &str) -> Option<&CircuitCalc> {
        self.calcs.iter().find(|calc| calc.circuit_id == circuit_id)
    }

    /// Status consolidado do projeto para o cabeçalho do painel.
    pub fn headline(&self) -> String {
        let voltage = self
            .default_voltage_v
            .map(|value| format!("{value:.0} V"))
            .unwrap_or_else(|| "tensão não configurada".to_string());
        let system = match self.system {
            SystemType::Monofasico => "monofásico",
            SystemType::Trifasico => "trifásico",
        };
        let calc = if self.is_calculation_current() {
            "cálculo atualizado"
        } else if self.calculated_revision.is_some() {
            "cálculo desatualizado"
        } else {
            "cálculo pendente"
        };
        format!(
            "{voltage} · {system} · {} quadro(s) · {} circuito(s) · {} ponto(s) · {calc}",
            self.boards.len(),
            self.circuits.len(),
            self.points.len()
        )
    }
}

/// Resultado do balanceamento de um quadro.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BoardBalance {
    pub per_phase_w: [f64; 3],
    pub phase_count: usize,
    pub total_w: f64,
    pub imbalance_pct: f64,
}

/// Tipo de proteção contra surtos instalada no quadro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DpsKind {
    #[default]
    None,
    Type2,
    Type3,
}

impl DpsKind {
    pub fn label(self) -> &'static str {
        match self {
            DpsKind::None => "sem DPS",
            DpsKind::Type2 => "DPS Tipo 2",
            DpsKind::Type3 => "DPS Tipo 3",
        }
    }
}

/// DPS declarado no quadro. `in_ka` é a corrente nominal de descarga e
/// `up_kv` a tensão residual; ambos são dados de projeto, não cálculo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DpsSpec {
    #[serde(default)]
    pub kind: DpsKind,
    /// Corrente nominal de descarga In (kA).
    #[serde(default)]
    pub in_ka: f64,
    /// Nível de proteção Up (kV).
    #[serde(default)]
    pub up_kv: f64,
    /// Polos protegidos: 1, 2, 3 ou 4. 0 = derivar das fases do quadro.
    #[serde(default)]
    pub poles: u8,
}

impl Default for DpsSpec {
    fn default() -> Self {
        Self {
            kind: DpsKind::None,
            in_ka: 0.0,
            up_kv: 0.0,
            poles: 0,
        }
    }
}

impl DpsSpec {
    pub fn is_declared(&self) -> bool {
        self.kind != DpsKind::None
    }
}

/// Tipo de comutação do circuito de iluminação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SwitchMode {
    #[default]
    Simples,
    ThreeWay,
    FourWay,
}

impl SwitchMode {
    pub fn label(self) -> &'static str {
        match self {
            SwitchMode::Simples => "simples",
            SwitchMode::ThreeWay => "three-way",
            SwitchMode::FourWay => "four-way",
        }
    }

    pub fn from_label(text: &str) -> Self {
        match text.trim().to_ascii_lowercase().as_str() {
            "three-way" | "three_way" | "3way" | "3w" => SwitchMode::ThreeWay,
            "four-way" | "four_way" | "4way" | "4w" => SwitchMode::FourWay,
            _ => SwitchMode::Simples,
        }
    }
}

/// Comutação declarada do circuito: modo e número de pontos de comando.
///
/// É a topologia mínima verificável sem modelar cada trecho: o número de
/// interruptores e de viajantes precisa ser compatível com o modo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SwitchSpec {
    #[serde(default)]
    pub mode: SwitchMode,
    /// Quantidade de interruptores no circuito (inclui os paralelos).
    #[serde(default)]
    pub points: u8,
}

impl Default for SwitchSpec {
    fn default() -> Self {
        Self {
            mode: SwitchMode::Simples,
            points: 0,
        }
    }
}

impl SwitchSpec {
    /// Viajantes necessários: 2 no three-way; 2 + 2 por intermediário no
    /// four-way (o primeiro e o último continuam three-way).
    pub fn required_travellers(self) -> u8 {
        match self.mode {
            SwitchMode::Simples => 0,
            SwitchMode::ThreeWay => 2,
            SwitchMode::FourWay => 2 + 2 * self.points.saturating_sub(2),
        }
    }

    pub fn required_points(self) -> u8 {
        match self.mode {
            SwitchMode::Simples => 0,
            SwitchMode::ThreeWay => 2,
            SwitchMode::FourWay => self.points.max(3),
        }
    }
}

/// Um trecho de eletroduto entre dois pontos do projeto.
///
/// `from`/`to` são referências livres (QD1, C1, "CAIXA-3", UUID de ponto).
/// O trecho é compartilhado por todos os circuitos listados; o quantitativo
/// conta seu comprimento uma única vez.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConduitRun {
    pub id: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
    pub length_m: f64,
    #[serde(default)]
    pub circuits: Vec<String>,
    /// Handles das entidades do desenho que representam o trecho (linhas,
    /// polilinhas). O comprimento pode vir da geometria; o vínculo permite
    /// etiquetar a indicação de condutores sobre o traço real.
    #[serde(default)]
    pub handles: Vec<u64>,
    /// Nível de instalação do trecho (Baixa, Média, Alta, Teto, Piso...),
    /// normalmente derivado da camada do desenho.
    #[serde(default)]
    pub level: String,
    /// Material do eletroduto (PVC, Aço, Corrugado...). Entra na especificação
    /// desenhada na indicação de condutores.
    #[serde(default = "default_conduit_material")]
    pub material: String,
    /// Diâmetro nominal declarado (mm); quando ausente, o quantitativo
    /// sugere um diâmetro pela taxa de ocupação adotada.
    #[serde(default)]
    pub diameter_mm: Option<f64>,
    /// Curvas/caixas de passagem do trecho. Entra na verificação de traçado
    /// (número de curvas excessivo dificulta a passagem dos condutores) e no
    /// quantitativo de caixas.
    #[serde(default)]
    pub bends: u8,
    #[serde(default)]
    pub notes: String,
}

impl ConduitRun {
    pub fn new(id: &str, from: &str, to: &str, length_m: f64) -> Self {
        Self {
            id: id.to_string(),
            from: from.to_string(),
            to: to.to_string(),
            length_m,
            circuits: Vec::new(),
            handles: Vec::new(),
            level: String::new(),
            material: default_conduit_material(),
            diameter_mm: None,
            bends: 0,
            notes: String::new(),
        }
    }
}

/// Quadro de distribuição ou de medidor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub id: String,
    pub name: String,
    /// Quadro que alimenta este (hierarquia de quadros).
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub voltage: CircuitVoltage,
    /// Fases disponíveis: 1, 2 ou 3. 0 = derivar do sistema do projeto.
    #[serde(default)]
    pub phases: u8,
    #[serde(default)]
    pub main_breaker_a: Option<f64>,
    /// Proteção contra surtos declarada no quadro.
    #[serde(default)]
    pub dps: DpsSpec,
    #[serde(default)]
    pub notes: String,
}

impl Board {
    pub fn new(id: &str, name: &str) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            parent_id: None,
            voltage: CircuitVoltage::ProjectDefault,
            phases: 0,
            main_breaker_a: None,
            dps: DpsSpec::default(),
            notes: String::new(),
        }
    }

    pub fn phases_label(&self) -> String {
        match self.phases {
            1 => "1F".to_string(),
            2 => "2F".to_string(),
            3 => "3F".to_string(),
            _ => "auto".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Circuit {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: CircuitKind,
    /// Quadro de origem; `None` em projetos migrados ou incompletos.
    #[serde(default)]
    pub board_id: Option<String>,
    /// Fase atribuída manualmente; `Auto` deixa o balanceamento sugerir.
    #[serde(default)]
    pub phase: Phase,
    #[serde(default)]
    pub voltage: CircuitVoltage,
    pub length_m: f64,
    #[serde(default)]
    pub method: InstallationMethod,
    #[serde(default)]
    pub insulation: Insulation,
    #[serde(default = "default_grouped")]
    pub grouped_circuits: u8,
    #[serde(default)]
    pub breaker_a: Option<f64>,
    /// Dispositivo diferencial residual declarado no circuito.
    #[serde(default)]
    pub has_dr: bool,
    /// Diferencial declarado com sensibilidade, polos e corrente. Quando
    /// ausente e `has_dr` está marcado, vale o padrão (30 mA, polos
    /// automáticos, corrente igual à do disjuntor).
    #[serde(default)]
    pub dr: Option<DrSpec>,
    /// Fator de demanda do circuito (1,0 quando ausente). Espelha o cálculo
    /// de demanda do Builder: a demanda efetiva alimenta os balanceamentos
    /// e a soma por quadro, e o valor declarado fica registrado no cálculo.
    #[serde(default)]
    pub demand_factor: Option<f64>,
    /// Quadro alimentado por este circuito (relação alimentador → quadro
    /// subordinado). Habilita a queda de tensão acumulada em cascata.
    #[serde(default)]
    pub feeds_board_id: Option<String>,
    /// Topologia de comutação do circuito (simples, three-way, four-way).
    #[serde(default)]
    pub switch: SwitchSpec,
    #[serde(default)]
    pub notes: String,
    /// Composição de condutores declarada; quando ausente, é derivada do tipo.
    #[serde(default)]
    pub wiring: Option<Wiring>,
}

/// Diferencial residual declarado no circuito.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DrSpec {
    /// Sensibilidade (mA): 30, 100, 300 ou 500.
    #[serde(default = "default_dr_sensitivity")]
    pub sensitivity_ma: u16,
    /// Polos: 2 ou 4. 0 = derivar das fases + neutro.
    #[serde(default)]
    pub poles: u8,
    /// Corrente nominal do DR (A); quando ausente, acompanha o disjuntor.
    #[serde(default)]
    pub rated_a: Option<f64>,
}

fn default_dr_sensitivity() -> u16 {
    30
}

impl Default for DrSpec {
    fn default() -> Self {
        Self {
            sensitivity_ma: default_dr_sensitivity(),
            poles: 0,
            rated_a: None,
        }
    }
}

impl Circuit {
    /// DR efetivo: `None` quando o circuito não declara diferencial.
    pub fn effective_dr(&self) -> Option<DrSpec> {
        if !self.has_dr {
            return None;
        }
        Some(self.dr.unwrap_or_default())
    }

    /// Polos esperados do DR a partir das fases e do neutro.
    pub fn expected_dr_poles(&self) -> u8 {
        let wiring = self.effective_wiring();
        if wiring.phases >= 3 {
            4
        } else if wiring.neutral {
            2
        } else {
            wiring.phases
        }
    }

    pub fn effective_wiring(&self) -> Wiring {
        self.wiring
            .clone()
            .unwrap_or_else(|| Wiring::assumed(self.kind, 1))
    }
}

fn default_grouped() -> u8 {
    1
}

/// Composição de condutores de um circuito, por função.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wiring {
    /// Fases percorridas (1..3).
    pub phases: u8,
    pub neutral: bool,
    pub pe: bool,
    /// Retornos (fase comutada) até as cargas comandadas.
    #[serde(default)]
    pub returns: u8,
    /// Viajantes de interruptores paralelos/intermediários.
    #[serde(default)]
    pub travellers: u8,
    /// Reserva para orçamento (%), aplicada ao comprimento de condutor.
    #[serde(default = "default_reserve")]
    pub reserve_pct: f64,
}

fn default_reserve() -> f64 {
    10.0
}

impl Default for Wiring {
    fn default() -> Self {
        Self {
            phases: 1,
            neutral: true,
            pe: true,
            returns: 0,
            travellers: 0,
            reserve_pct: default_reserve(),
        }
    }
}

impl Wiring {
    /// Composição típica de lançamento por tipo de circuito, apenas sugestão
    /// inicial: o projetista revisa no painel antes de emitir.
    pub fn assumed(kind: CircuitKind, phases: u8) -> Self {
        let phases = phases.clamp(1, 3);
        let (neutral, returns) = match kind {
            CircuitKind::Iluminacao => (true, 1),
            CircuitKind::Comando => (true, 1),
            CircuitKind::Tug => (true, 0),
            CircuitKind::Tue => (true, 0),
            CircuitKind::Outro => (true, 0),
        };
        Self {
            phases,
            neutral,
            pe: true,
            returns,
            travellers: 0,
            reserve_pct: default_reserve(),
        }
    }

    pub fn conductor_count(&self) -> u32 {
        let flag = |value: bool| if value { 1 } else { 0 };
        u32::from(self.phases)
            + flag(self.neutral)
            + flag(self.pe)
            + u32::from(self.returns)
            + u32::from(self.travellers)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CircuitKind {
    #[default]
    Iluminacao,
    Tug,
    Tue,
    Comando,
    Outro,
}

impl CircuitKind {
    pub const ALL: [CircuitKind; 5] = [
        CircuitKind::Iluminacao,
        CircuitKind::Tug,
        CircuitKind::Tue,
        CircuitKind::Comando,
        CircuitKind::Outro,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CircuitKind::Iluminacao => "Iluminação",
            CircuitKind::Tug => "TUG",
            CircuitKind::Tue => "TUE",
            CircuitKind::Comando => "Comando",
            CircuitKind::Outro => "Outro",
        }
    }

    pub fn index(self) -> usize {
        CircuitKind::ALL
            .iter()
            .position(|kind| *kind == self)
            .unwrap_or(0)
    }

    pub fn from_index(index: usize) -> Self {
        CircuitKind::ALL.get(index).copied().unwrap_or_default()
    }

    /// Seção mínima de condutor adotada por tipo (NBR 5410 6.2.6.1 como
    /// referência; parâmetro revisável, não declaração de conformidade).
    pub fn minimum_section_mm2(self) -> Option<f64> {
        match self {
            CircuitKind::Iluminacao | CircuitKind::Comando => Some(1.5),
            CircuitKind::Tug | CircuitKind::Tue => Some(2.5),
            CircuitKind::Outro => None,
        }
    }

    /// Tipos em que a exigência de DR costuma aparecer (TUE, áreas molhadas).
    /// É uma dica para a verificação, nunca uma conclusão automática.
    pub fn requires_dr_hint(self) -> bool {
        matches!(self, CircuitKind::Tue)
    }
}

/// Fase de um circuito. `Auto` significa "sugerir no balanceamento".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Auto,
    R,
    S,
    T,
}

impl Phase {
    pub const ALL: [Phase; 4] = [Phase::Auto, Phase::R, Phase::S, Phase::T];

    pub fn label(self) -> &'static str {
        match self {
            Phase::Auto => "Auto",
            Phase::R => "R",
            Phase::S => "S",
            Phase::T => "T",
        }
    }

    pub fn index(self) -> Option<usize> {
        match self {
            Phase::Auto => None,
            Phase::R => Some(0),
            Phase::S => Some(1),
            Phase::T => Some(2),
        }
    }

    pub fn from_choice_index(index: usize) -> Self {
        match index {
            1 => Phase::R,
            2 => Phase::S,
            3 => Phase::T,
            _ => Phase::Auto,
        }
    }

    pub fn choice_index(self) -> usize {
        match self {
            Phase::Auto => 0,
            Phase::R => 1,
            Phase::S => 2,
            Phase::T => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "source", content = "voltage_v", rename_all = "snake_case")]
pub enum CircuitVoltage {
    #[default]
    ProjectDefault,
    Override(f64),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElectricalPoint {
    /// UUID estável, também gravado em XDATA na entidade CAD.
    pub uuid: String,
    /// Handle da entidade no desenho; usado para localizar/realçar.
    pub entity_handle: u64,
    /// Todos os handles do símbolo. Um símbolo pode ser um bloco único ou um
    /// conjunto de geometrias (linha + círculo + hatch), comum em desenhos
    /// explodidos; o quantitativo continua contando um ponto.
    #[serde(default)]
    pub handles: Vec<u64>,
    #[serde(default)]
    pub entity_type: String,
    #[serde(default)]
    pub kind: PointKind,
    pub circuit_id: String,
    pub power_w: f64,
    #[serde(default = "default_power_factor")]
    pub power_factor: f64,
    #[serde(default)]
    pub description: String,
    /// Local sujeito a umidade/água: sinaliza verificação de DR.
    #[serde(default)]
    pub wet_area: bool,
}

fn default_power_factor() -> f64 {
    1.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PointKind {
    #[default]
    Tomada2Pt,
    Tomada2P,
    Luminaria,
    Interruptor,
    Tue,
    Equipamento,
}

impl PointKind {
    pub const ALL: [PointKind; 6] = [
        PointKind::Tomada2Pt,
        PointKind::Tomada2P,
        PointKind::Luminaria,
        PointKind::Interruptor,
        PointKind::Tue,
        PointKind::Equipamento,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PointKind::Tomada2Pt => "Tomada 2P+T",
            PointKind::Tomada2P => "Tomada 2P",
            PointKind::Luminaria => "Luminária",
            PointKind::Interruptor => "Interruptor",
            PointKind::Tue => "TUE",
            PointKind::Equipamento => "Equipamento",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            PointKind::Tomada2Pt => "tomada_2pt",
            PointKind::Tomada2P => "tomada_2p",
            PointKind::Luminaria => "luminaria",
            PointKind::Interruptor => "interruptor",
            PointKind::Tue => "tue",
            PointKind::Equipamento => "equipamento",
        }
    }

    pub fn index(self) -> usize {
        PointKind::ALL
            .iter()
            .position(|kind| *kind == self)
            .unwrap_or(0)
    }

    pub fn from_index(index: usize) -> Self {
        PointKind::ALL.get(index).copied().unwrap_or_default()
    }

    pub fn from_code(code: &str) -> Option<Self> {
        PointKind::ALL
            .iter()
            .copied()
            .find(|kind| kind.code() == code)
    }

    /// Tipos de ponto que representam carga (interruptor não consome).
    pub fn is_load(self) -> bool {
        !matches!(self, PointKind::Interruptor)
    }

    /// Potência típica de lançamento, apenas como valor inicial editável.
    pub fn default_power_w(self) -> f64 {
        match self {
            PointKind::Tomada2Pt => 100.0,
            PointKind::Tomada2P => 100.0,
            PointKind::Luminaria => 60.0,
            PointKind::Interruptor => 0.0,
            PointKind::Tue => 1500.0,
            PointKind::Equipamento => 500.0,
        }
    }

    pub fn default_power_factor(self) -> f64 {
        match self {
            PointKind::Luminaria => 0.92,
            PointKind::Tue | PointKind::Equipamento => 0.90,
            _ => 1.0,
        }
    }

    /// Classificação a partir do nome da camada do desenho (importação).
    /// Só reconhece padrões explícitos; o que não casa fica de fora.
    pub fn from_layer_name(layer: &str) -> Option<Self> {
        let layer = normalize_label(layer);
        if layer.contains("lumin") || layer.contains("lamp") || layer.contains("light") {
            return Some(PointKind::Luminaria);
        }
        if layer.contains("interr") || layer.contains("switch") {
            return Some(PointKind::Interruptor);
        }
        if layer.contains("tomad") || layer.contains("tug") || layer.contains("outlet") {
            return Some(PointKind::Tomada2Pt);
        }
        if layer.contains("tue") || layer.contains("equip") {
            return Some(PointKind::Tue);
        }
        None
    }
}

/// Minúsculas e sem acentos, para comparar nomes de camada.
pub fn normalize_label(text: &str) -> String {
    text.to_lowercase()
        .replace(['á', 'à', 'â', 'ã'], "a")
        .replace(['é', 'ê'], "e")
        .replace('í', "i")
        .replace(['ó', 'ô', 'õ'], "o")
        .replace('ú', "u")
        .replace('ç', "c")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CircuitCalc {
    pub circuit_id: String,
    pub revision: u64,
    pub demand_w: f64,
    pub current_a: f64,
    pub section_mm2: f64,
    pub breaker_a: f64,
    pub ampacity_a: f64,
    pub voltage_drop_pct: f64,
    /// Queda acumulada pela cascata de alimentadores acima deste circuito
    /// (inclui a própria). `None` quando não há cadeia de alimentadores ou
    /// algum elo dela está sem cálculo.
    #[serde(default)]
    pub drop_cumulative_pct: Option<f64>,
    pub status: CalcStatus,
    #[serde(default)]
    pub message: String,
}

impl CircuitCalc {
    fn pending(circuit_id: &str, revision: u64, message: &str) -> Self {
        Self {
            circuit_id: circuit_id.to_string(),
            revision,
            demand_w: 0.0,
            current_a: 0.0,
            section_mm2: 0.0,
            breaker_a: 0.0,
            ampacity_a: 0.0,
            voltage_drop_pct: 0.0,
            drop_cumulative_pct: None,
            status: CalcStatus::Pending,
            message: message.to_string(),
        }
    }

    pub fn status_label(&self) -> &'static str {
        match self.status {
            CalcStatus::Ok => "OK",
            CalcStatus::Warning => "AVISO",
            CalcStatus::Error => "ERRO",
            CalcStatus::Pending => "PENDENTE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalcStatus {
    Ok,
    Warning,
    Error,
    Pending,
}

fn describe_calculation_error(error: CalculationError) -> String {
    match error {
        CalculationError::Positive(field) => format!("Valor inválido para {field}."),
        CalculationError::InvalidPowerFactor => "Fator de potência fora de 0–1.".to_string(),
        CalculationError::InvalidLoadedConductors => {
            "Número de condutores carregados inválido.".to_string()
        }
        CalculationError::UnsupportedCorrectionFactor => {
            "Sem fator de correção para a temperatura/isolação informadas.".to_string()
        }
        CalculationError::UnsupportedInstallation => {
            "Método de instalação não suportado para o material informado.".to_string()
        }
        CalculationError::NoProtection => {
            "Nenhuma seção/disjuntor atende aos critérios atuais (Tabela 36 e queda ≤ 4%)."
                .to_string()
        }
    }
}

// ---------------------------------------------------------------------------
// Validação de entrada
// ---------------------------------------------------------------------------

pub fn validate_project_inputs(
    name: &str,
    voltage: Option<f64>,
    ambient: f64,
    frequency: f64,
) -> Result<(), String> {
    if name.chars().count() > MAX_NAME {
        return Err(format!(
            "Nome do projeto deve ter até {MAX_NAME} caracteres."
        ));
    }
    if let Some(voltage) = voltage {
        if !voltage.is_finite() || !(50.0..=1000.0).contains(&voltage) {
            return Err("Tensão padrão deve estar entre 50 V e 1000 V.".to_string());
        }
    }
    if !ambient.is_finite() || !(10.0..=60.0).contains(&ambient) {
        return Err("Temperatura ambiente deve estar entre 10 °C e 60 °C.".to_string());
    }
    if !matches!(frequency.round() as i64, 50 | 60) {
        return Err("Frequência deve ser 50 Hz ou 60 Hz.".to_string());
    }
    Ok(())
}

pub fn validate_circuit_inputs(
    name: &str,
    length_m: f64,
    grouped_circuits: u8,
    breaker_a: Option<f64>,
) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Informe um nome para o circuito.".to_string());
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!(
            "Nome do circuito deve ter até {MAX_NAME} caracteres."
        ));
    }
    if !length_m.is_finite() || !(0.1..=500.0).contains(&length_m) {
        return Err("Comprimento do circuito deve estar entre 0,1 m e 500 m.".to_string());
    }
    if !(1..=20).contains(&grouped_circuits) {
        return Err("Circuitos agrupados deve estar entre 1 e 20.".to_string());
    }
    if let Some(breaker) = breaker_a {
        if !breaker.is_finite() || !(6.0..=200.0).contains(&breaker) {
            return Err(
                "Disjuntor manual deve estar entre 6 A e 200 A (ou vazio = automático)."
                    .to_string(),
            );
        }
    }
    Ok(())
}

pub fn validate_wiring(wiring: &Wiring) -> Result<(), String> {
    if !(1..=3).contains(&wiring.phases) {
        return Err("Fases do circuito devem estar entre 1 e 3.".to_string());
    }
    if wiring.returns > 12 {
        return Err("Retornos do circuito devem estar entre 0 e 12.".to_string());
    }
    if wiring.travellers > 12 {
        return Err("Viajantes do circuito devem estar entre 0 e 12.".to_string());
    }
    if !wiring.reserve_pct.is_finite() || !(0.0..=50.0).contains(&wiring.reserve_pct) {
        return Err("Reserva de condutor deve estar entre 0% e 50%.".to_string());
    }
    if wiring.conductor_count() > 20 {
        return Err("Composição de condutores acima de 20 condutores por circuito.".to_string());
    }
    Ok(())
}

pub fn validate_board_inputs(name: &str, phases: u8, breaker_a: Option<f64>) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Informe um nome para o quadro.".to_string());
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!(
            "Nome do quadro deve ter até {MAX_NAME} caracteres."
        ));
    }
    if phases > 3 {
        return Err("Fases do quadro devem ser 0 (auto), 1, 2 ou 3.".to_string());
    }
    if let Some(breaker) = breaker_a {
        if !breaker.is_finite() || !(6.0..=630.0).contains(&breaker) {
            return Err("Disjuntor geral deve estar entre 6 A e 630 A.".to_string());
        }
    }
    Ok(())
}

pub fn validate_point_inputs(
    power_w: f64,
    power_factor: f64,
    description: &str,
) -> Result<(), String> {
    // Interruptores não consomem: 0 W é válido e não entra na demanda.
    if !power_w.is_finite() || !(0.0..=100_000.0).contains(&power_w) {
        return Err("Potência do ponto deve estar entre 0 e 100.000 W.".to_string());
    }
    if !power_factor.is_finite() || !(0.05..=1.0).contains(&power_factor) {
        return Err("Fator de potência deve estar entre 0,05 e 1,00.".to_string());
    }
    if description.chars().count() > MAX_DESCRIPTION {
        return Err(format!(
            "Descrição deve ter até {MAX_DESCRIPTION} caracteres."
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Serialização no XRecord (chunks de 127 bytes)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectRecordError {
    InvalidJson,
    MissingPayload,
    UnsupportedSchemaVersion,
}

impl std::fmt::Display for ProjectRecordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProjectRecordError::InvalidJson => write!(f, "registro do projeto inválido"),
            ProjectRecordError::MissingPayload => write!(f, "registro do projeto ausente"),
            ProjectRecordError::UnsupportedSchemaVersion => {
                write!(f, "versão de schema do projeto não suportada")
            }
        }
    }
}

impl std::error::Error for ProjectRecordError {}

/// Encode the project as UTF-8 JSON split into XRecord-compatible 127-byte chunks.
pub fn encode_project_record(
    project: &ElectricalProject,
) -> Result<Vec<Vec<u8>>, ProjectRecordError> {
    let json = serde_json::to_vec(project).map_err(|_| ProjectRecordError::InvalidJson)?;
    Ok(json.chunks(127).map(<[u8]>::to_vec).collect())
}

/// Decode concatenated binary XRecord chunks, migrating older schemas.
pub fn decode_project_record(chunks: &[Vec<u8>]) -> Result<ElectricalProject, ProjectRecordError> {
    if chunks.is_empty() {
        return Err(ProjectRecordError::MissingPayload);
    }
    let bytes: Vec<u8> = chunks.iter().flatten().copied().collect();
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| ProjectRecordError::InvalidJson)?;
    let schema = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    match schema {
        1 => migrate_v1(value),
        2..=8 => {
            let mut project: ElectricalProject =
                serde_json::from_value(value).map_err(|_| ProjectRecordError::InvalidJson)?;
            if let Some(voltage) = project.default_voltage_v {
                if !voltage.is_finite() || voltage <= 0.0 {
                    return Err(ProjectRecordError::InvalidJson);
                }
            }
            // v5 acrescenta geometria/nível nos trechos; v4 já é o modelo com
            // DPS/DR/comutação. Campos ausentes entram pelos defaults do serde.
            project.schema_version = SCHEMA_VERSION;
            Ok(project)
        }
        _ => Err(ProjectRecordError::UnsupportedSchemaVersion),
    }
}

/// Migra o probe v1 (pontos/circuitos mínimos) preservando identidades.
fn migrate_v1(value: serde_json::Value) -> Result<ElectricalProject, ProjectRecordError> {
    #[derive(Deserialize)]
    struct V1Project {
        #[serde(default)]
        default_voltage_v: Option<f64>,
        #[serde(default)]
        circuits: Vec<V1Circuit>,
        #[serde(default)]
        points: Vec<V1Point>,
    }
    #[derive(Deserialize)]
    struct V1Circuit {
        id: String,
        name: String,
        #[serde(default)]
        voltage: Option<serde_json::Value>,
    }
    #[derive(Deserialize)]
    struct V1Point {
        #[serde(default)]
        entity_uuid: String,
        #[serde(default)]
        kind: String,
        #[serde(default)]
        circuit_id: String,
        #[serde(default)]
        load: Option<V1Load>,
    }
    #[derive(Deserialize)]
    struct V1Load {
        #[serde(default)]
        power_w: f64,
        #[serde(default = "default_power_factor")]
        power_factor: f64,
    }

    let old: V1Project =
        serde_json::from_value(value).map_err(|_| ProjectRecordError::InvalidJson)?;
    let mut project = ElectricalProject {
        default_voltage_v: old.default_voltage_v,
        ..ElectricalProject::default()
    };
    for circuit in old.circuits {
        let voltage = match circuit.voltage {
            Some(serde_json::Value::Object(map)) => {
                let source = map.get("source").and_then(|value| value.as_str());
                let value = map.get("voltage_v").and_then(|value| value.as_f64());
                match (source, value) {
                    (Some("override"), Some(value)) => CircuitVoltage::Override(value),
                    _ => CircuitVoltage::ProjectDefault,
                }
            }
            _ => CircuitVoltage::ProjectDefault,
        };
        project.circuits.push(Circuit {
            id: circuit.id,
            name: circuit.name,
            kind: CircuitKind::Outro,
            board_id: None,
            phase: Phase::Auto,
            voltage,
            length_m: 10.0,
            method: InstallationMethod::B1,
            insulation: Insulation::Pvc,
            grouped_circuits: 1,
            breaker_a: None,
            has_dr: false,
            dr: None,
            demand_factor: None,
            feeds_board_id: None,
            switch: SwitchSpec::default(),
            notes: "Migrado do schema v1; revise comprimento e método.".to_string(),
            wiring: None,
        });
    }
    for point in old.points {
        let load = point.load.unwrap_or(V1Load {
            power_w: 100.0,
            power_factor: 1.0,
        });
        let kind = PointKind::from_code(&point.kind)
            .or(match point.kind.as_str() {
                "tomada" => Some(PointKind::Tomada2Pt),
                "luminaria" => Some(PointKind::Luminaria),
                "interruptor" => Some(PointKind::Interruptor),
                "equipamento" => Some(PointKind::Equipamento),
                _ => None,
            })
            .unwrap_or(PointKind::Tomada2Pt);
        project.points.push(ElectricalPoint {
            uuid: point.entity_uuid,
            entity_handle: 0,
            handles: Vec::new(),
            entity_type: String::new(),
            kind,
            circuit_id: point.circuit_id,
            power_w: if load.power_w > 0.0 {
                load.power_w
            } else {
                100.0
            },
            power_factor: if (0.05..=1.0).contains(&load.power_factor) {
                load.power_factor
            } else {
                1.0
            },
            description: "Migrado do schema v1".to_string(),
            wet_area: false,
        });
    }
    project.schema_version = SCHEMA_VERSION;
    project.touch();
    Ok(project)
}

pub fn short_uuid(uuid: &str) -> String {
    uuid.chars().take(8).collect()
}

// ---------------------------------------------------------------------------
// Utilidades
// ---------------------------------------------------------------------------

/// Data/hora UTC em ISO-8601 sem dependência de calendário externo.
pub fn utc_timestamp_now() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let days = seconds.div_euclid(86_400);
    let seconds_of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = seconds_of_day / 3_600;
    let minute = (seconds_of_day % 3_600) / 60;
    let second = seconds_of_day % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Algoritmo days-from-civil de Howard Hinnant, invertido.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_project() -> ElectricalProject {
        let mut project = ElectricalProject {
            default_voltage_v: Some(220.0),
            ambient_temperature_c: 30.0,
            ..ElectricalProject::default()
        };
        project
            .boards
            .push(Board::new("QD1", "Quadro de distribuição 1"));
        project.circuits.push(Circuit {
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
        });
        project.points.push(ElectricalPoint {
            uuid: "550e8400-e29b-41d4-a716-446655440000".to_string(),
            entity_handle: 42,
            handles: Vec::new(),
            entity_type: "Circle".to_string(),
            kind: PointKind::Luminaria,
            circuit_id: "C1".to_string(),
            power_w: 1152.0,
            power_factor: 0.92,
            description: "Sala".to_string(),
            wet_area: false,
        });
        project.touch();
        project
    }

    #[test]
    fn calculates_and_marks_current() {
        let mut project = sample_project();
        project.recalculate();
        let calc = project.calc_for("C1").unwrap();
        assert_eq!(calc.status, CalcStatus::Ok);
        assert!((calc.current_a - 5.6917).abs() < 0.001);
        assert_eq!(calc.section_mm2, 1.5);
        assert!(project.is_calculation_current());
    }

    #[test]
    fn single_phase_circuit_inside_three_phase_project_uses_phase_formula() {
        let mut project = sample_project();
        project.system = SystemType::Trifasico;
        project.recalculate();
        // 1152 W, fp 0,92 em 220 V monofásico: 5,69 A (e não 3,29 A).
        let calc = project.calc_for("C1").unwrap();
        assert!((calc.current_a - 5.6917).abs() < 0.001);
    }

    #[test]
    fn edits_invalidate_calculation() {
        let mut project = sample_project();
        project.recalculate();
        assert!(project.is_calculation_current());
        project.touch();
        assert!(!project.is_calculation_current());
    }

    #[test]
    fn empty_circuit_is_pending_not_ok() {
        let mut project = sample_project();
        project.circuits.push(Circuit {
            id: "C2".to_string(),
            name: "Reserva".to_string(),
            ..project.circuits[0].clone()
        });
        project.recalculate();
        assert_eq!(project.calc_for("C2").unwrap().status, CalcStatus::Pending);
    }

    #[test]
    fn minimum_section_is_adopted_for_tug() {
        let mut project = sample_project();
        project.circuits[0].kind = CircuitKind::Tug;
        project.recalculate();
        let calc = project.calc_for("C1").unwrap();
        // TUG adota 2,5 mm² como seção mínima de projeto.
        assert_eq!(calc.section_mm2, 2.5);
        assert_eq!(calc.status, CalcStatus::Ok);
    }

    #[test]
    fn next_id_skips_used_ids() {
        let project = sample_project();
        assert_eq!(project.next_circuit_id(), "C2");
        assert_eq!(project.next_board_id(), "QD2");
    }

    #[test]
    fn project_record_roundtrips() {
        let project = sample_project();
        let chunks = encode_project_record(&project).unwrap();
        let decoded = decode_project_record(&chunks).unwrap();
        assert_eq!(decoded, project);
    }

    #[test]
    fn migrates_v1_record() {
        let v1 = br#"{"schema_version":1,"default_voltage_v":220.0,
            "circuits":[{"id":"C1","name":"Tomadas","voltage":{"source":"project_default"}}],
            "points":[{"id":"P1","entity_uuid":"550e8400-e29b-41d4-a716-446655440000",
            "kind":"tomada","circuit_id":"C1","load":{"power_w":100.0,"power_factor":1.0,
            "voltage":null}}]}"#;
        let chunks = vec![v1.to_vec()];
        let project = decode_project_record(&chunks).unwrap();
        assert_eq!(project.schema_version, SCHEMA_VERSION);
        assert_eq!(project.points[0].kind, PointKind::Tomada2Pt);
        assert_eq!(project.circuits[0].id, "C1");
        assert!(project.boards.is_empty());
    }

    #[test]
    fn migrates_v2_record_keeping_calculated_revision() {
        let v2 = r#"{"schema_version":2,"default_voltage_v":220.0,"revision":4,
            "calculated_revision":4,
            "circuits":[{"id":"C1","name":"Iluminação","length_m":30.0}],
            "points":[{"uuid":"550e8400-e29b-41d4-a716-446655440000","entity_handle":42,
            "circuit_id":"C1","power_w":100.0}]}"#;
        let project = decode_project_record(&[v2.as_bytes().to_vec()]).unwrap();
        assert_eq!(project.schema_version, SCHEMA_VERSION);
        assert_eq!(project.revision, 4);
        assert!(project.is_calculation_current());
        assert!(project.circuits[0].board_id.is_none());
        assert!(project.circuits[0].wiring.is_none());
    }

    #[test]
    fn invalid_voltage_is_rejected() {
        assert!(validate_project_inputs("", Some(0.0), 30.0, 60.0).is_err());
        assert!(validate_project_inputs("", Some(f64::NAN), 30.0, 60.0).is_err());
        assert!(validate_project_inputs("", Some(220.0), 30.0, 60.0).is_ok());
    }

    #[test]
    fn timestamp_has_iso_shape() {
        let timestamp = utc_timestamp_now();
        assert_eq!(timestamp.len(), 20);
        assert!(timestamp.ends_with('Z'));
    }

    #[test]
    fn wiring_assumed_by_kind() {
        let ilum = Wiring::assumed(CircuitKind::Iluminacao, 1);
        assert_eq!(ilum.returns, 1);
        assert_eq!(ilum.conductor_count(), 4);
        let tug = Wiring::assumed(CircuitKind::Tug, 3);
        assert!(tug.neutral);
        assert_eq!(tug.phases, 3);
        assert_eq!(tug.returns, 0);
        assert!(validate_wiring(&ilum).is_ok());
        assert!(validate_wiring(&Wiring {
            phases: 0,
            ..Wiring::default()
        })
        .is_err());
    }

    #[test]
    fn phases_balance_by_demand() {
        let mut project = sample_project();
        project.system = SystemType::Trifasico;
        project.boards[0].phases = 3;
        for (id, power) in [("C1", 1000.0), ("C2", 2000.0), ("C3", 3000.0)] {
            let mut circuit = project.circuits[0].clone();
            circuit.id = id.to_string();
            circuit.name = format!("Circuito {id}");
            circuit.phase = Phase::Auto;
            project.circuits.push(circuit);
            project.points.push(ElectricalPoint {
                uuid: format!("uuid-{id}"),
                entity_handle: 100 + project.points.len() as u64,
                handles: Vec::new(),
                entity_type: "Circle".to_string(),
                kind: PointKind::Tomada2Pt,
                circuit_id: id.to_string(),
                power_w: power,
                power_factor: 1.0,
                description: String::new(),
                wet_area: false,
            });
        }
        project.recalculate();
        let assignment = project.phase_assignment("QD1");
        assert_eq!(assignment.len(), 4);
        let balance = project.board_balance("QD1");
        assert_eq!(balance.phase_count, 3);
        assert!(balance.total_w > 0.0);
        // O circuito de maior carga fica na fase R e o balanceamento distribui.
        assert_eq!(
            assignment
                .iter()
                .find(|(id, _)| id == "C3")
                .map(|(_, phase)| *phase),
            Some(Phase::R)
        );
        assert!(balance.imbalance_pct < 100.0);
    }

    #[test]
    fn manual_phase_wins() {
        let mut project = sample_project();
        project.system = SystemType::Trifasico;
        project.boards[0].phases = 3;
        project.circuits[0].phase = Phase::T;
        project.recalculate();
        assert_eq!(project.phase_of("QD1", "C1"), Some(Phase::T));
    }

    #[test]
    fn layer_names_classify_points() {
        assert_eq!(
            PointKind::from_layer_name("E-LUMINARIAS"),
            Some(PointKind::Luminaria)
        );
        assert_eq!(
            PointKind::from_layer_name("E_TOMADAS_BAIXAS"),
            Some(PointKind::Tomada2Pt)
        );
        assert_eq!(
            PointKind::from_layer_name("INTERRUPTORES"),
            Some(PointKind::Interruptor)
        );
        assert_eq!(PointKind::from_layer_name("ALVENARIA"), None);
    }

    fn feeder_scenario() -> ElectricalProject {
        // QG1 ← alimentador AL → QD1; C1 está no QD1.
        let mut project = sample_project();
        project.boards.push(Board::new("QG1", "Quadro geral"));
        project.boards[0].parent_id = Some("QG1".to_string()); // QD1 pai = QG1
        project.circuits.push(Circuit {
            id: "AL".to_string(),
            name: "Alimentador QD1".to_string(),
            kind: CircuitKind::Outro,
            board_id: Some("QG1".to_string()),
            phase: Phase::Auto,
            voltage: CircuitVoltage::ProjectDefault,
            length_m: 15.0,
            method: InstallationMethod::B1,
            insulation: Insulation::Pvc,
            grouped_circuits: 1,
            breaker_a: None,
            has_dr: false,
            dr: None,
            demand_factor: None,
            feeds_board_id: Some("QD1".to_string()),
            switch: SwitchSpec::default(),
            notes: String::new(),
            wiring: None,
        });
        project.circuits[0].length_m = 12.0; // queda própria pequena em C1
        // O alimentador precisa de carga para ser calculado.
        project.points.push(ElectricalPoint {
            uuid: "00000000-0000-4000-8000-000000000001".to_string(),
            entity_handle: 7,
            handles: Vec::new(),
            entity_type: "Circle".to_string(),
            kind: PointKind::Equipamento,
            circuit_id: "AL".to_string(),
            power_w: 500.0,
            power_factor: 0.92,
            description: "Carga do alimentador (prova)".to_string(),
            wet_area: false,
        });
        project
    }

    #[test]
    fn demand_factor_reduces_effective_demand() {
        let mut project = sample_project();
        project.circuits[0].demand_factor = Some(0.5);
        project.recalculate();
        let calc = project.calc_for("C1").unwrap();
        // 1152 W instalados com fator 0,5 → demanda 576 W e corrente 2,85 A.
        assert!((calc.demand_w - 576.0).abs() < 0.01);
        assert!((calc.current_a - 2.8459).abs() < 0.001);
        assert!(calc.message.contains("Fator de demanda"));
        assert!((project.total_demand_w() - 576.0).abs() < 0.01);
    }

    #[test]
    fn invalid_demand_factor_breaks_calculation() {
        let mut project = sample_project();
        project.circuits[0].demand_factor = Some(1.5);
        project.recalculate();
        let calc = project.calc_for("C1").unwrap();
        assert_eq!(calc.status, CalcStatus::Error);
        assert!(calc.message.contains("Fator de demanda inválido"));
    }

    #[test]
    fn cumulative_drop_spans_feeder_chain() {
        let mut project = feeder_scenario();
        // Alimentador longo: alta queda própria em AL.
        project.circuits[1].length_m = 160.0;
        project.recalculate();
        let al = project.calc_for("AL").unwrap();
        let c1 = project.calc_for("C1").unwrap();
        assert!(al.voltage_drop_pct > 0.5);
        assert_eq!(c1.drop_cumulative_pct, Some(c1.voltage_drop_pct + al.voltage_drop_pct));
        assert!(c1.drop_cumulative_pct.unwrap() > c1.voltage_drop_pct);
    }

    #[test]
    fn cumulative_drop_exceeding_limit_flags_warning() {
        let mut project = feeder_scenario();
        project.circuits[1].length_m = 320.0; // queda do alimentador bem alta
        project.recalculate();
        let c1 = project.calc_for("C1").unwrap();
        assert!(c1.drop_cumulative_pct.unwrap() > VOLTAGE_DROP_LIMIT_PCT);
        assert_eq!(c1.status, CalcStatus::Warning);
        assert!(c1.message.contains("Queda acumulada"));

        // Limite configurado maior suprime o aviso.
        project.voltage_drop_limit_pct = Some(15.0);
        project.recalculate();
        let relaxed = project.calc_for("C1").unwrap();
        assert_ne!(relaxed.status, CalcStatus::Warning);
    }

    #[test]
    fn demand_totals_per_board_use_effective_demand() {
        let mut project = feeder_scenario();
        project.circuits[0].demand_factor = Some(0.8);
        project.recalculate();
        let rows = project.demand_totals();
        assert_eq!(rows.len(), 2); // QG1 (alimentador) e QD1 (C1)
        let total: f64 = rows.iter().map(|(_, demand)| *demand).sum();
        assert!((total - project.total_demand_w()).abs() < 0.01);
    }

    #[test]
    fn drop_limit_follows_circuit_function() {
        let mut project = feeder_scenario();
        project.drop_limit_iluminacao_pct = Some(3.0);
        project.drop_limit_forca_pct = Some(5.0);
        project.drop_limit_alimentacao_pct = Some(2.0);
        // Alimentador longo: queda acumulada própria acima de 2%.
        project.circuits[1].length_m = 200.0;
        project.recalculate();

        // C1 (iluminação): limite 3,0%.
        assert!((project.drop_limit_for(&project.circuits[0]) - 3.0).abs() < 1e-9);
        // AL (alimentador, kind Outro com feeds_board_id): limite 2,0%.
        assert!((project.drop_limit_for(&project.circuits[1]) - 2.0).abs() < 1e-9);

        // Sem limites por função, tudo cai no limite geral.
        let plain = sample_project();
        assert!(
            (plain.drop_limit_for(&plain.circuits[0]) - VOLTAGE_DROP_LIMIT_PCT).abs() < 1e-9
        );

        let al = project.calc_for("AL").unwrap();
        let cumulative = al.drop_cumulative_pct.expect("alimentador deve ter acumulado");
        assert!(cumulative > 2.0, "cenário deve ultrapassar 2%: {cumulative}");
        assert!(al.message.contains("2.00") || al.message.contains("2,00"),
            "mensagem não citou o limite de alimentação: {}", al.message);
    }

    #[test]
    fn max_point_length_defaults_and_verifies() {
        let project = sample_project();
        assert!((project.effective_max_point_length_m() - 90.0).abs() < 1e-9);

        let mut project = sample_project();
        project.circuits[0].length_m = 120.0;
        project.recalculate();
        let findings = crate::checks::run(&project);
        assert!(findings
            .iter()
            .any(|finding| finding.code == "TRC-001" && finding.line().contains("120")));
    }
}
