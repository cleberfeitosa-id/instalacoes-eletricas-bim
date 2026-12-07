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
    pub temperatura_ambiente_c: f64,
    /// Opcional para preservar compatibilidade com a entrada mínima do MVP.
    /// O padrão é monofásico.
    #[serde(default)]
    pub sistema: SystemType,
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
    pub queda_tensao_v: f64,
    pub queda_tensao_percentual: f64,
    pub disjuntor_recomendado_a: f64,
    pub coordenacao: Coordination,
}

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
    #[error("a base normativa implementada exige cobre, eletroduto embutido e 30 °C")]
    UnsupportedReferenceCondition,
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
    if input.condutor_material != ConductorMaterial::Cobre
        || input.instalacao_tipo != InstallationType::EletrodutoEmbutido
        || (input.temperatura_ambiente_c - 30.0).abs() > f64::EPSILON
    {
        return Err(CalculationError::UnsupportedReferenceCondition);
    }
    let values = [
        (1.5, 17.5),
        (2.5, 24.0),
        (4.0, 32.0),
        (6.0, 41.0),
        (10.0, 57.0),
        (16.0, 76.0),
        (25.0, 101.0),
    ];
    values
        .iter()
        .find(|(s, _)| (*s - section_mm2).abs() < f64::EPSILON)
        .map(|(_, iz)| *iz)
        .ok_or(CalculationError::NoProtection)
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
    [10.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0]
        .iter()
        .copied()
        .find(|in_a| ib <= *in_a && *in_a <= iz)
        .ok_or(CalculationError::NoProtection)
}

pub fn calculate(input: CalculationInput) -> Result<CalculationReport, CalculationError> {
    let ib = design_current(&input)?;
    let sections = [1.5, 2.5, 4.0, 6.0, 10.0, 16.0, 25.0];
    let mut selected = None;
    for section in sections {
        let iz = ampacity(section, &input)?;
        let (_, drop_percent) = voltage_drop(&input, ib, section);
        if iz >= ib && drop_percent <= MAX_VOLTAGE_DROP_PERCENT {
            selected = Some((section, iz));
            break;
        }
    }
    let (section, iz) = selected.ok_or(CalculationError::NoProtection)?;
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
    Ok(())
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
            sistema: SystemType::Monofasico,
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
    fn rejects_unsupported_condition() {
        let mut i = reference();
        i.temperatura_ambiente_c = 35.0;
        assert_eq!(
            calculate(i),
            Err(CalculationError::UnsupportedReferenceCondition)
        );
    }
}
