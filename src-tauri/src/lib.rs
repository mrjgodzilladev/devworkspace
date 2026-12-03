pub mod filesystem;
pub mod git;
mod git_ignore;
pub mod git_status;
pub mod inspection;
pub mod storage;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
