//! Integração inicial do cálculo elétrico com o OpenCAD Studio.
//!
//! O SDK `ocs_api` ainda não está disponível como crate externa. Por isso,
//! este crate fornece uma API Rust simples e um wrapper CLI baseado em JSON.

pub mod opencad_plugin;

// Mantém os tipos e cálculos do núcleo disponíveis aos consumidores do plugin.
pub use electric_calculation::*;
pub use opencad_plugin::{OpenCadPlugin, Plugin};
