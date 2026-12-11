//! Núcleo puro de cálculo. A integração com o OpenCAD deve apenas serializar
//! `CalculationInput` e `CalculationReport`; nenhuma API do Studio é usada aqui.

use serde::{Deserialize, Serialize};
use thiserror::Error;

const SQRT_3: f64 = 1.7320508075688772;
const RHO_COPPER_50C: f64 = 0.019;
const MAX_VOLTAGE_DROP_PERCENT: f64 = 4.0;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CalculationInput {
    pub potencia_w: f64,
    pub fp: f64,
    pub tensao_v: f64,
    pub comprimento_m: f64,
    pub condutor_material: ConductorMaterial,
    pub instalacao_tipo: InstallationType,
    pub n_condutores_carregados: u8,
    #[serde(alias = "temperatura_c")]
    pub temperatura_ambiente_c: f64,
    /// Quantidade de circuitos agrupados (Tabela 37). Compatível com o JSON
    /// anterior, no qual a ausência deste campo significa um circuito.
    #[serde(default = "default_n_circuitos")]
    #[serde(alias = "agrupamento")]
    pub n_circuitos: u8,
    /// Método de instalação da Tabela 36.
    #[serde(default)]
    #[serde(alias = "metodo")]
    pub metodo_instalacao: InstallationMethod,
    /// Isolação do condutor, usada para o fator de temperatura da Tabela 35.
    #[serde(default)]
    pub isolacao: Insulation,
    /// Opcional para preservar compatibilidade com a entrada mínima do MVP.
    /// O padrão é monofásico.
    #[serde(default)]
    pub sistema: SystemType,
    /// Seção mínima de projeto (mm²). Quando informada, o dimensionamento
    /// começa nela — critério de norma/prática, não resultado do cálculo.
    #[serde(default)]
    pub secao_minima_mm2: Option<f64>,
    /// Limite de queda de tensão adotado (%). Padrão 4%.
    #[serde(default = "default_voltage_drop_limit")]
    pub queda_maxima_percentual: f64,
}

fn default_voltage_drop_limit() -> f64 {
    MAX_VOLTAGE_DROP_PERCENT
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ConductorMaterial {
    Cobre,
    Aluminio,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InstallationType {
    EletrodutoEmbutido,
    AoAr,
    Bandeja,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum InstallationMethod {
    A1,
    A2,
    #[default]
    #[serde(alias = "b1")]
    B1,
    B2,
    C,
    D,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Insulation {
    #[default]
    Pvc,
    Epr,
    Xlpe,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SystemType {
    #[default]
    Monofasico,
    Trifasico,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CalculationReport {
    pub entrada: CalculationInput,
    pub corrente_projeto_a: f64,
    pub secao_adotada_mm2: f64,
    pub capacidade_conducao_a: f64,
    pub capacidade_tabela_a: f64,
    pub fator_temperatura: f64,
    pub fator_agrupamento: f64,
    pub queda_tensao_v: f64,
    pub queda_tensao_percentual: f64,
    pub disjuntor_recomendado_a: f64,
    pub coordenacao: Coordination,
}

/// Nomes usados pela especificação da API. Os aliases mantêm os nomes do MVP.
pub type CalculationParams = CalculationInput;
pub type CalculationResult = CalculationReport;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Coordination {
    pub ib_menor_ou_igual_in: bool,
    pub in_menor_ou_igual_iz: bool,
    pub atende: bool,
}

#[derive(Debug, Error, PartialEq)]
pub enum CalculationError {
    #[error("{0} deve ser maior que zero")]
    Positive(&'static str),
    #[error("fp deve estar entre 0 e 1")]
    InvalidPowerFactor,
    #[error("n_condutores_carregados deve ser 2 ou 3")]
    InvalidLoadedConductors,
    #[error("fator de correção não disponível para a temperatura/isolação informadas")]
    UnsupportedCorrectionFactor,
    #[error("método de instalação não disponível para o material informado")]
    UnsupportedInstallation,
    #[error("não foi possível selecionar seção/disjuntor com os valores padronizados")]
    NoProtection,
}

/// Corrente de projeto: P/(V*fp) em monofásico e P/(sqrt(3)*V*fp) em trifásico.
pub fn design_current(input: &CalculationInput) -> Result<f64, CalculationError> {
    validate(input)?;
    Ok(match input.sistema {
        SystemType::Monofasico => input.potencia_w / (input.tensao_v * input.fp),
        SystemType::Trifasico => input.potencia_w / (SQRT_3 * input.tensao_v * input.fp),
    })
}

/// Capacidades nominais informadas para a Tabela 36 (30 °C, PVC, cobre).
pub fn ampacity(section_mm2: f64, input: &CalculationInput) -> Result<f64, CalculationError> {
    validate(input)?;
    if input.condutor_material != ConductorMaterial::Cobre {
        return Err(CalculationError::UnsupportedInstallation);
    }
    let values = ampacity_table(input.metodo_instalacao);
    values
        .iter()
        .find(|(s, _)| (*s - section_mm2).abs() < f64::EPSILON)
        .map(|(_, iz)| *iz)
        .ok_or(CalculationError::NoProtection)
}

fn ampacity_table(method: InstallationMethod) -> &'static [(f64, f64)] {
    match method {
        InstallationMethod::A1 => &[
            (1.5, 14.0),
            (2.5, 19.5),
            (4.0, 26.0),
            (6.0, 34.0),
            (10.0, 46.0),
            (16.0, 61.0),
            (25.0, 80.0),
        ],
        InstallationMethod::A2 => &[
            (1.5, 13.5),
            (2.5, 18.5),
            (4.0, 25.0),
            (6.0, 32.0),
            (10.0, 43.0),
            (16.0, 57.0),
            (25.0, 75.0),
        ],
        InstallationMethod::B1 => &[
            (1.5, 17.5),
            (2.5, 24.0),
            (4.0, 32.0),
            (6.0, 41.0),
            (10.0, 57.0),
            (16.0, 76.0),
            (25.0, 101.0),
        ],
        InstallationMethod::B2 => &[
            (1.5, 16.5),
            (2.5, 22.0),
            (4.0, 30.0),
            (6.0, 38.0),
            (10.0, 52.0),
            (16.0, 69.0),
            (25.0, 90.0),
        ],
        InstallationMethod::C => &[
            (1.5, 21.0),
            (2.5, 29.0),
            (4.0, 38.0),
            (6.0, 49.0),
            (10.0, 68.0),
            (16.0, 91.0),
            (25.0, 121.0),
        ],
        InstallationMethod::D => &[
            (1.5, 22.0),
            (2.5, 29.0),
            (4.0, 38.0),
            (6.0, 47.0),
            (10.0, 63.0),
            (16.0, 81.0),
            (25.0, 104.0),
        ],
    }
}

pub fn temperature_factor(
    temperature_c: f64,
    insulation: Insulation,
) -> Result<f64, CalculationError> {
    let values: &[(f64, f64)] = match insulation {
        Insulation::Pvc => &[
            (25.0, 1.06),
            (30.0, 1.00),
            (35.0, 0.94),
            (40.0, 0.87),
            (45.0, 0.79),
            (50.0, 0.71),
            (55.0, 0.61),
            (60.0, 0.50),
        ],
        Insulation::Epr | Insulation::Xlpe => &[
            (25.0, 1.10),
            (30.0, 1.05),
            (35.0, 1.00),
            (40.0, 0.95),
            (45.0, 0.89),
            (50.0, 0.84),
            (55.0, 0.77),
            (60.0, 0.71),
            (65.0, 0.65),
            (70.0, 0.58),
            (75.0, 0.50),
            (80.0, 0.41),
        ],
    };
    values
        .iter()
        .find(|(t, _)| (*t - temperature_c).abs() < f64::EPSILON)
        .map(|(_, f)| *f)
        .ok_or(CalculationError::UnsupportedCorrectionFactor)
}

pub fn grouping_factor(n_circuits: u8) -> Result<f64, CalculationError> {
    [
        (1, 1.00),
        (2, 0.80),
        (3, 0.70),
        (4, 0.65),
        (5, 0.60),
        (6, 0.57),
        (7, 0.54),
        (8, 0.52),
        (9, 0.50),
        (10, 0.48),
        (12, 0.45),
        (14, 0.43),
        (16, 0.41),
        (18, 0.39),
        (20, 0.38),
    ]
    .iter()
    .find(|(n, _)| *n == n_circuits)
    .map(|(_, f)| *f)
    .ok_or(CalculationError::UnsupportedCorrectionFactor)
}

pub fn voltage_drop(input: &CalculationInput, ib: f64, section_mm2: f64) -> (f64, f64) {
    let multiplier = match input.sistema {
        SystemType::Monofasico => 2.0,
        SystemType::Trifasico => SQRT_3,
    };
    let volts = multiplier * input.comprimento_m * ib * RHO_COPPER_50C / section_mm2;
    (volts, volts * 100.0 / input.tensao_v)
}

pub fn select_breaker(ib: f64, iz: f64) -> Result<f64, CalculationError> {
    // 10–63 A: IEC 60898-1; 70–100 A: IEC 60947-2 (disjuntores industriais).
    [
        10.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0, 70.0, 80.0, 90.0, 100.0,
    ]
        .iter()
        .copied()
        .find(|in_a| ib <= *in_a && *in_a <= iz)
        .ok_or(CalculationError::NoProtection)
}

pub fn calculate(input: CalculationInput) -> Result<CalculationReport, CalculationError> {
    let ib = design_current(&input)?;
    let f_temp = temperature_factor(input.temperatura_ambiente_c, input.isolacao)?;
    let f_group = grouping_factor(input.n_circuitos)?;
    let sections = [1.5, 2.5, 4.0, 6.0, 10.0, 16.0, 25.0];
    let minimum = input.secao_minima_mm2.unwrap_or(0.0);
    let drop_limit = if input.queda_maxima_percentual.is_finite() {
        input.queda_maxima_percentual
    } else {
        MAX_VOLTAGE_DROP_PERCENT
    };
    let mut selected = None;
    for section in sections.into_iter().filter(|section| *section >= minimum) {
        let iz_table = ampacity(section, &input)?;
        let iz = iz_table * f_temp * f_group;
        let (_, drop_percent) = voltage_drop(&input, ib, section);
        if iz >= ib && drop_percent <= drop_limit && select_breaker(ib, iz).is_ok() {
            selected = Some((section, iz));
            break;
        }
    }
    let (section, iz) = selected.ok_or(CalculationError::NoProtection)?;
    let iz_table = ampacity(section, &input)?;
    let breaker = select_breaker(ib, iz)?;
    let (drop_v, drop_percent) = voltage_drop(&input, ib, section);
    let coordination = Coordination {
        ib_menor_ou_igual_in: ib <= breaker,
        in_menor_ou_igual_iz: breaker <= iz,
        atende: ib <= breaker && breaker <= iz,
    };
    Ok(CalculationReport {
        entrada: input,
        corrente_projeto_a: ib,
        secao_adotada_mm2: section,
        capacidade_conducao_a: iz,
        capacidade_tabela_a: iz_table,
        fator_temperatura: f_temp,
        fator_agrupamento: f_group,
        queda_tensao_v: drop_v,
        queda_tensao_percentual: drop_percent,
        disjuntor_recomendado_a: breaker,
        coordenacao: coordination,
    })
}

fn validate(input: &CalculationInput) -> Result<(), CalculationError> {
    for (value, name) in [
        (input.potencia_w, "potencia_w"),
        (input.tensao_v, "tensao_v"),
        (input.comprimento_m, "comprimento_m"),
        (input.temperatura_ambiente_c, "temperatura_ambiente_c"),
    ] {
        if value <= 0.0 {
            return Err(CalculationError::Positive(name));
        }
    }
    if !(0.0 < input.fp && input.fp <= 1.0) {
        return Err(CalculationError::InvalidPowerFactor);
    }
    if !matches!(input.n_condutores_carregados, 2 | 3) {
        return Err(CalculationError::InvalidLoadedConductors);
    }
    if input.n_circuitos == 0 {
        return Err(CalculationError::Positive("n_circuitos"));
    }
    if let Some(minimum) = input.secao_minima_mm2 {
        if !minimum.is_finite() || minimum <= 0.0 {
            return Err(CalculationError::Positive("secao_minima_mm2"));
        }
    }
    if !input.queda_maxima_percentual.is_finite() || input.queda_maxima_percentual <= 0.0 {
        return Err(CalculationError::Positive("queda_maxima_percentual"));
    }
    Ok(())
}

fn default_n_circuitos() -> u8 {
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reference() -> CalculationInput {
        CalculationInput {
            potencia_w: 1152.0,
            fp: 0.92,
            tensao_v: 220.0,
            comprimento_m: 30.0,
            condutor_material: ConductorMaterial::Cobre,
            instalacao_tipo: InstallationType::EletrodutoEmbutido,
            n_condutores_carregados: 2,
            temperatura_ambiente_c: 30.0,
            n_circuitos: 1,
            metodo_instalacao: InstallationMethod::B1,
            isolacao: Insulation::Pvc,
            sistema: SystemType::Monofasico,
            secao_minima_mm2: None,
            queda_maxima_percentual: MAX_VOLTAGE_DROP_PERCENT,
        }
    }
    #[test]
    fn circuit_current() {
        assert!((design_current(&reference()).unwrap() - 5.6917).abs() < 0.001);
    }
    #[test]
    fn reference_ampacity() {
        assert_eq!(ampacity(1.5, &reference()).unwrap(), 17.5);
    }
    #[test]
    fn reference_voltage_drop() {
        let i = reference();
        let (v, p) = voltage_drop(&i, design_current(&i).unwrap(), 1.5);
        assert!((v - 4.328).abs() < 0.01);
        assert!((p - 1.967).abs() < 0.01);
    }
    #[test]
    fn reference_breaker_and_coordination() {
        let r = calculate(reference()).unwrap();
        assert_eq!(r.secao_adotada_mm2, 1.5);
        assert_eq!(r.disjuntor_recomendado_a, 10.0);
        assert!(r.coordenacao.atende);
    }
    #[test]
    fn three_phase_formula() {
        let mut i = reference();
        i.sistema = SystemType::Trifasico;
        assert!((design_current(&i).unwrap() - 3.2861).abs() < 0.001);
    }
    #[test]
    fn temperature_factors() {
        assert_eq!(temperature_factor(25.0, Insulation::Pvc).unwrap(), 1.06);
        assert_eq!(temperature_factor(60.0, Insulation::Pvc).unwrap(), 0.50);
        assert_eq!(temperature_factor(25.0, Insulation::Epr).unwrap(), 1.10);
        assert_eq!(temperature_factor(80.0, Insulation::Xlpe).unwrap(), 0.41);
    }
    #[test]
    fn grouping_factors() {
        assert_eq!(grouping_factor(1).unwrap(), 1.00);
        assert_eq!(grouping_factor(3).unwrap(), 0.70);
        assert_eq!(grouping_factor(20).unwrap(), 0.38);
    }
    #[test]
    fn additional_installation_tables() {
        let mut i = reference();
        for (method, expected) in [
            (InstallationMethod::A1, 14.0),
            (InstallationMethod::A2, 13.5),
            (InstallationMethod::B2, 16.5),
            (InstallationMethod::C, 21.0),
            (InstallationMethod::D, 22.0),
        ] {
            i.metodo_instalacao = method;
            assert_eq!(ampacity(1.5, &i).unwrap(), expected);
        }
    }
    #[test]
    fn minimum_section_is_respected() {
        let mut input = reference();
        input.secao_minima_mm2 = Some(2.5);
        let report = calculate(input).unwrap();
        assert_eq!(report.secao_adotada_mm2, 2.5);
        assert_eq!(report.disjuntor_recomendado_a, 10.0);
    }

    #[test]
    fn breaker_series_extends_beyond_63a() {
        // IEC 60947-2: 70/80/90/100 A para alimentadores maiores.
        assert_eq!(select_breaker(65.0, 100.0).unwrap(), 70.0);
        assert_eq!(select_breaker(75.0, 100.0).unwrap(), 80.0);
        assert_eq!(select_breaker(95.0, 100.0).unwrap(), 100.0);
        assert!(select_breaker(101.0, 120.0).is_err());
    }

    #[test]
    fn custom_voltage_drop_limit_is_applied() {
        let mut input = reference();
        input.comprimento_m = 150.0;
        let strict = calculate(input.clone()).unwrap();
        // 1,5 mm² em 150 m fica acima de 4% e o cálculo sobe a seção.
        assert!(strict.secao_adotada_mm2 > 1.5);
        let mut loose = input;
        loose.queda_maxima_percentual = 10.0;
        let loose_report = calculate(loose).unwrap();
        assert_eq!(loose_report.secao_adotada_mm2, 1.5);
    }

    #[test]
    fn circuito2_with_temperature_and_grouping() {
        let mut i = reference();
        i.temperatura_ambiente_c = 35.0;
        i.n_circuitos = 3;
        let report = calculate(i).unwrap();
        assert_eq!(report.secao_adotada_mm2, 1.5);
        assert_eq!(report.fator_temperatura, 0.94);
        assert_eq!(report.fator_agrupamento, 0.70);
        assert!((report.capacidade_conducao_a - 11.515).abs() < 0.001);
        assert_eq!(report.disjuntor_recomendado_a, 10.0);
    }
}
