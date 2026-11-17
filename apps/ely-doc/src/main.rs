// Release builds open no console on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod chrome;
mod compare;
mod docs;
mod drop;
mod fonts;
mod files;
mod filemarks;
mod insert;
mod menu;
mod merge;
mod navigate;
mod output;
mod props;
mod refs;
mod review;
mod translate;
mod trace;
mod utilities;

use ely_platform::AppId;

fn main() {
    ely_ui::run(AppId::Doc, docs::open);
}

#[cfg(test)]
mod tests;
