//! Padrão visual das camadas do desenho elétrico.
//!
//! A nomenclatura `EL-*` espelha a divisão de camadas do projeto de referência
//! (JN24): `EL-Condutos (Baixa/Média/Alta/Direta/Piso/Teto)`, `EL-Fios
//! (Fase 1/2/3, Neutro, Terra, Retorno)`, além de camadas de símbolos e de
//! documentos derivados do plugin. Cores (ACI) e tipos de traço são a
//! **convenção do plugin** — editável no gerenciador de camadas do host; a
//! função elétrica nunca depende da cor, só do nome da camada e dos dados.
//!
//! A legenda (`drafting::legend_entities`) usa estas mesmas definições: as
//! amostras são desenhadas NAS camadas, para reproduzir cor e traço reais.

use ocs_plugin_api::host::{HostApi, LayerConfig};

/// Estilo de uma camada do padrão do plugin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerStyle {
    pub name: &'static str,
    /// Índice de cor AutoCAD (ACI).
    pub color: u8,
    /// Nome do tipo de traço (`Continuous`, `DASHED`, `HIDDEN`, `DASHDOT`).
    pub linetype: &'static str,
    pub description: &'static str,
}

const LTS_CONT: &str = "Continuous";
const LTS_DASH: &str = "DASHED";
const LTS_HIDDEN: &str = "HIDDEN";
const LTS_CENTER: &str = "DASHDOT";
const LTS_DASHDOT: &str = LTS_CENTER;

/// Condutores por função. Traço contínuo para condutores permanentemente
/// energizados, tracejado para retorno e oculto para viajante — convenção
/// que distingue visualmente função sem depender de cor.
pub const CONDUCTOR_LAYERS: [LayerStyle; 7] = [
    LayerStyle {
        name: "EL-Fios (Fase 1)",
        color: 1,
        linetype: LTS_CONT,
        description: "Condutor de fase R",
    },
    LayerStyle {
        name: "EL-Fios (Fase 2)",
        color: 30,
        linetype: LTS_CONT,
        description: "Condutor de fase S",
    },
    LayerStyle {
        name: "EL-Fios (Fase 3)",
        color: 2,
        linetype: LTS_CONT,
        description: "Condutor de fase T",
    },
    LayerStyle {
        name: "EL-Fios (Neutro)",
        color: 4,
        linetype: LTS_CONT,
        description: "Condutor neutro",
    },
    LayerStyle {
        name: "EL-Fios (Terra)",
        color: 3,
        linetype: LTS_CONT,
        description: "Condutor de proteção (PE)",
    },
    LayerStyle {
        name: "EL-Fios (Retorno)",
        color: 6,
        linetype: LTS_DASH,
        description: "Retorno de interruptor (fase comutada)",
    },
    LayerStyle {
        name: "EL-Fios (Viajante)",
        color: 32,
        linetype: LTS_HIDDEN,
        description: "Viajante de paralelo/intermediário",
    },
];

/// Eletrodutos por nível de instalação (nome herdado da camada de origem).
pub const CONDUIT_LAYERS: [LayerStyle; 6] = [
    LayerStyle {
        name: "EL-Condutos (Baixa)",
        color: 3,
        linetype: LTS_CONT,
        description: "Eletroduto em nível baixo (bandeja/rodapé)",
    },
    LayerStyle {
        name: "EL-Condutos (Média)",
        color: 4,
        linetype: LTS_CONT,
        description: "Eletroduto em nível médio",
    },
    LayerStyle {
        name: "EL-Condutos (Alta)",
        color: 5,
        linetype: LTS_DASH,
        description: "Eletroduto em nível alto (forro)",
    },
    LayerStyle {
        name: "EL-Condutos (Teto)",
        color: 6,
        linetype: LTS_DASHDOT,
        description: "Eletroduto em teto/laje",
    },
    LayerStyle {
        name: "EL-Condutos (Piso)",
        color: 30,
        linetype: LTS_DASH,
        description: "Eletroduto embutido em piso",
    },
    LayerStyle {
        name: "EL-Condutos (Direta)",
        color: 1,
        linetype: LTS_CONT,
        description: "Eletroduto aparente/embutido direto",
    },
];

/// Camadas de símbolos do desenho elétrico.
pub const SYMBOL_LAYERS: [LayerStyle; 6] = [
    LayerStyle {
        name: "EL-Lâmpada",
        color: 2,
        linetype: LTS_CONT,
        description: "Símbolos de luminárias",
    },
    LayerStyle {
        name: "EL-Tomadas",
        color: 30,
        linetype: LTS_CONT,
        description: "Símbolos de tomadas/TUE",
    },
    LayerStyle {
        name: "EL-Interruptor",
        color: 6,
        linetype: LTS_CONT,
        description: "Símbolos de interruptores",
    },
    LayerStyle {
        name: "EL-Caixa",
        color: 8,
        linetype: LTS_CONT,
        description: "Caixas de passagem e derivação",
    },
    LayerStyle {
        name: "EL-Conexões",
        color: 8,
        linetype: LTS_CONT,
        description: "Derivações e conexões elétricas",
    },
    LayerStyle {
        name: "EL-Quadros",
        color: 7,
        linetype: LTS_CONT,
        description: "Quadros de distribuição e medição",
    },
];

/// Camadas de documentos derivados do plugin.
pub const PLUGIN_LAYERS: [LayerStyle; 4] = [
    LayerStyle {
        name: "ELEC-ETIQUETAS",
        color: 8,
        linetype: LTS_CONT,
        description: "Etiquetas de circuito nos pontos (derivado)",
    },
    LayerStyle {
        name: "ELEC-UNIFILAR",
        color: 7,
        linetype: LTS_CONT,
        description: "Diagramas unifilar/multifilar (derivado)",
    },
    LayerStyle {
        name: "ELEC-ELETRODUTOS",
        color: 5,
        linetype: LTS_CONT,
        description: "Indicação de condutores por trecho (derivado)",
    },
    LayerStyle {
        name: "ELEC-LEGENDA",
        color: 7,
        linetype: LTS_CONT,
        description: "Legenda de símbolos e traços (derivado)",
    },
];

/// Camada de amostra/exemplo dentro da legenda: `None`.
pub fn all_styles() -> Vec<LayerStyle> {
    CONDUCTOR_LAYERS
        .iter()
        .copied()
        .chain(CONDUIT_LAYERS.iter().copied())
        .chain(SYMBOL_LAYERS.iter().copied())
        .chain(PLUGIN_LAYERS.iter().copied())
        .collect()
}

/// Estilo de uma camada pelo nome exato.
pub fn style_of(name: &str) -> Option<LayerStyle> {
    all_styles().into_iter().find(|style| style.name == name)
}

/// Camada de eletroduto por nível (rótulo vindo de `conduit_level_from_layer`).
pub fn conduit_style_for_level(level: &str) -> Option<LayerStyle> {
    let normalized = level.trim().to_lowercase();
    let name = match normalized.as_str() {
        "baixa" => "EL-Condutos (Baixa)",
        "média" | "media" => "EL-Condutos (Média)",
        "alta" => "EL-Condutos (Alta)",
        "teto" => "EL-Condutos (Teto)",
        "piso" => "EL-Condutos (Piso)",
        "direta" => "EL-Condutos (Direta)",
        _ => return None,
    };
    style_of(name)
}

fn layer_config(style: &LayerStyle) -> LayerConfig {
    LayerConfig {
        name: style.name.to_string(),
        color: Some(document::types::Color::Index(style.color)),
        linetype: Some(style.linetype.to_string()),
        lineweight: None,
        off: None,
        frozen: None,
        locked: None,
        plottable: None,
        transparency: None,
        description: Some(style.description.to_string()),
    }
}

/// Garante que todas as camadas do padrão existam com cor e tipo de traço.
/// Retorna quantas camadas foram configuradas.
pub fn ensure_standard_layers(host: &mut dyn HostApi) -> usize {
    let styles = all_styles();
    let mut count = 0usize;
    for style in &styles {
        if host.add_layer(layer_config(style)).is_some() {
            count += 1;
        }
    }
    count
}

/// Lista compacta (nome, cor ACI, traço) para relatórios e logs.
pub fn layer_table() -> Vec<(String, u8, String)> {
    all_styles()
        .iter()
        .map(|style| (style.name.to_string(), style.color, style.linetype.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_cover_every_naming_pattern() {
        let all = all_styles();
        // 7 condutores + 6 níveis + 6 símbolos + 4 derivadas.
        assert_eq!(all.len(), 23);
        for style in &all {
            assert!(
                !style.name.is_empty(),
                "camada sem nome"
            );
        }
        assert!(style_of("EL-Fios (Fase 1)").is_some());
        assert!(style_of("camada inventada").is_none());
    }

    #[test]
    fn levels_map_to_layer_names() {
        assert_eq!(
            conduit_style_for_level("Baixa").map(|style| style.name),
            Some("EL-Condutos (Baixa)")
        );
        assert_eq!(
            conduit_style_for_level("Média").map(|style| style.name),
            Some("EL-Condutos (Média)")
        );
        assert_eq!(conduit_style_for_level("Subsolo"), None);
    }

    #[test]
    fn conductor_linetypes_distinguish_commutated_functions() {
        assert_eq!(style_of("EL-Fios (Fase 1)").unwrap().linetype, "Continuous");
        assert_eq!(style_of("EL-Fios (Retorno)").unwrap().linetype, "DASHED");
        assert_eq!(style_of("EL-Fios (Viajante)").unwrap().linetype, "HIDDEN");
        // Cores distintas por função — nunca duas iguais.
        let mut colors: Vec<u8> = CONDUCTOR_LAYERS.iter().map(|style| style.color).collect();
        colors.sort();
        colors.dedup();
        assert_eq!(colors.len(), CONDUCTOR_LAYERS.len());
    }
}
