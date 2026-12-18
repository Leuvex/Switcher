#![forbid(unsafe_code)]
mod lexicon;
pub use lexicon::{PREFIX, keys, norm};
pub mod index;

pub mod engine;
pub mod score;

pub mod package;

pub mod rules;

pub mod input;

pub mod settings;

pub mod tracker;

pub mod packet;

pub mod migration;
