//! Lượt AI tự động: chính sách cục bộ, sổ cái chạy một lần và hàm quyết định dùng chung Host/Member.
mod close;
pub mod decide;
mod exec;
pub mod ledger;
pub mod policy;
pub mod run;
pub(crate) mod source;
pub(crate) mod store;

pub use decide::{decide, DecideCtx, Decision};
pub use ledger::Key;
pub use policy::Policy;
pub(crate) use exec::git_state;
