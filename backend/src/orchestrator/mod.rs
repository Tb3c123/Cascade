//! Multi-CLI Orchestrator coordination and customizable routing policies.

pub mod context_bridge;
pub mod failover;
pub mod handoff_prompt;
pub mod handshake;
pub mod remote_gate;
pub mod rollover;
pub mod rollover_guard;
pub mod router;
pub mod settings;
pub mod turn_end;
pub mod turn_start;
