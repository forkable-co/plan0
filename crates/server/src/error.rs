//! The application error type lives in the shared `zero-http` crate (0-libs), so every 0-suite backend
//! returns the same HTTP error shapes. Re-exported here so call sites keep using `crate::error::AppError`.
pub use zero_http::AppError;
