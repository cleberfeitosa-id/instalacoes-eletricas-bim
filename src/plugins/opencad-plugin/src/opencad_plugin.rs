//! Contrato mínimo do plugin enquanto o SDK `ocs_api` não está publicado.

/// Interface que será adaptada ao SDK oficial do OpenCAD Studio no futuro.
pub trait Plugin {
    /// Nome exibido pelo host.
    fn name(&self) -> &str;

    /// Versão do plugin.
    fn version(&self) -> &str;

    /// Comandos disponibilizados pelo plugin.
    fn commands(&self) -> &[&str];
}

/// Implementação básica do plugin de cálculo elétrico.
#[derive(Debug, Clone, Copy, Default)]
pub struct OpenCadPlugin;

impl Plugin for OpenCadPlugin {
    fn name(&self) -> &str {
        "OpenCAD Studio — Cálculo Elétrico"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn commands(&self) -> &[&str] {
        &["calculate"]
    }
}

#[cfg(test)]
mod tests {
    use super::{OpenCadPlugin, Plugin};

    #[test]
    fn exposes_plugin_metadata() {
        let plugin = OpenCadPlugin;
        assert_eq!(plugin.name(), "OpenCAD Studio — Cálculo Elétrico");
        assert_eq!(plugin.version(), env!("CARGO_PKG_VERSION"));
        assert_eq!(plugin.commands(), &["calculate"]);
    }
}
