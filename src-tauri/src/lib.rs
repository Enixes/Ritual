#[cfg(any(test, windows))]
mod crypto;
#[cfg(any(test, windows))]
mod export;
#[cfg(any(test, windows))]
mod knowledge;
mod model;
#[cfg(windows)]
mod platform;
#[cfg(any(test, windows))]
mod store;
mod tasks;
mod vault;
#[cfg(windows)]
include!("windows.rs");
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::run;
#[cfg(not(any(windows, target_os = "macos")))]
compile_error!("This release of Ritual targets macOS.");
