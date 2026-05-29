use std::sync::Arc;

use super::AIProvider;

pub mod apimart;

pub use apimart::APIMartProvider;

pub fn build_default_providers() -> Vec<Arc<dyn AIProvider>> {
    vec![Arc::new(APIMartProvider::new())]
}
