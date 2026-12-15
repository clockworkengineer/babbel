//! Parser module for processing JSON data
//! Implements parsing of JSON text into internal data structures
//! Supports standard JSON types and syntax validation

/// Shared character constants for JSON syntax
pub mod constants;

/// Parser configuration for resource limits
pub mod config;

/// Default parser implementation
/// Handles JSON parsing and error reporting functionality
pub mod default;

/// Direct zero-copy-slice JSON -> `babbel_core::Value` fast parser
#[cfg(feature = "alloc")]
pub mod value_fast;

/// Parser statistics and profiling
#[cfg(feature = "alloc")]
pub mod stats;

/// JSON validation without allocation
pub mod validate;

/// Fast parsing optimizations (SIMD, fast paths)
#[cfg(feature = "alloc")]
pub mod fast;

/// Arena allocator for reduced allocation overhead
#[cfg(feature = "alloc")]
pub mod arena;

/// Small String Optimization (SSO)
#[cfg(feature = "alloc")]
pub mod sso;

/// JSON5 comment stripping
#[cfg(feature = "alloc")]
pub mod json5;

/// Zero-allocation streaming JSON pull parser for embedded systems
pub mod pull_parser;
