//! Independent acceptance gates (G01-G06), portfolio demonstration,
//! synthetic rights-cleared media generator, and semantic negative controls.

pub mod audit_deep;
pub mod fixtures;
pub mod gates;
pub mod stress;
pub mod verifier;

pub use fixtures::{bootstrap_demo_project, DemoWorkspace};
pub use gates::{run_acceptance_campaign, run_demo_workflow, AcceptanceReport, GateResult};
pub use verifier::{run_negative_controls, verify_bundle, NegativeControlsReport, VerificationReport};
