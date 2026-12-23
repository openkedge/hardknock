// SPDX-License-Identifier: Apache-2.0
//! Local vendor-neutral lifecycle boundary. Adapters may only use this API.
pub mod cache;
pub mod config;
pub(crate) mod diagnostics;
pub mod engine;
mod experiments;
pub(crate) mod native;
pub mod privacy;
pub mod protocol;
pub(crate) mod recording;
pub mod transport;
pub use engine::Bridge;
