//! Shared types: the provider interface, result items, launching, history, numbers.

pub mod config;
pub mod exec;
pub mod history;
pub mod item;
pub mod number;

pub use config::Config;
pub use item::{Action, Icon, Item, Provider, Spawn, Waker};
