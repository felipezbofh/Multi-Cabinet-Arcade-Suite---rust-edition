#![allow(dead_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Fatal,
    Error,
    Warning,
    Info,
}

pub const FMT_FATAL: &str = "";
pub const FMT_ERROR: &str = "";
pub const FMT_WARNING: &str = "";
pub const FMT_INFO: &str = "";
pub const FMT_BOLD: &str = "";
pub const FMT_CLEAR: &str = "";

#[inline]
pub fn log(_lvl: LogLevel, _msg: &str) {}
