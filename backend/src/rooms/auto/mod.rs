//! Lượt AI tự động: chính sách cục bộ, sổ cái chạy một lần và hàm quyết định dùng chung Host/Member.
pub mod decide;
pub mod ledger;
pub mod policy;

pub use decide::{decide, DecideCtx, Decision};
pub use ledger::Key;
pub use policy::Policy;
