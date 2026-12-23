// SPDX-License-Identifier: Apache-2.0

//! Local execution, immutable evidence, and controlled empirical learning.
#![cfg(unix)]

pub mod abstraction;
pub mod agent;
pub mod applicability;
pub mod application;
pub mod assurance;
pub mod bridge;
pub mod budget;
pub mod cancellation;
pub mod capability;
pub mod causal;
pub mod cli;
pub mod core;
pub mod curriculum;
pub mod development;
pub mod doctor;
pub mod dojo;
pub mod economics;
pub mod effects;
pub mod episode;
pub mod epistemic;
pub mod error;
pub mod evaluation;
pub mod experience;
pub mod experiment;
pub mod experimentation;
pub mod explanation;
pub mod federation;
pub mod hierarchy;
pub mod integrations;
pub mod knowledge_runtime;
pub mod learning_loop;
pub mod lesson;
pub mod mcp;
pub mod perturbation;
pub mod portable;
pub mod predictive;
pub mod process;
pub mod reconciliation;
pub mod reflection;
pub mod relationship;
pub mod resilience;
pub mod retrieval;
pub mod runtime;
pub mod setup;
pub mod storage;
pub mod storage_policy;
pub mod store;
pub mod tool;
pub mod tool_benchmark;
pub mod tool_runtime;
/// Compatibility alias for callers that prefer a plural module name.
pub mod tools {
    pub use crate::tool::*;
}
pub mod validation;
pub mod workflow;

pub use error::{Error, Result};

pub mod composition;
pub mod plan;

pub mod team;
