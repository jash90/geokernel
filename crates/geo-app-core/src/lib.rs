//! The logic of the geokernel window, free of any UI toolkit.
//!
//! The window state (`app`, `keyboard`, `layout`), the document
//! (`workbench`, `scriptlog`, `undo`, `history`), the tools (`tools`), the
//! view (`view`, `interact`, `hit`, `highlight`), how objects look (`style`,
//! `palette`) and the text shown for them (`describe`, `labels`, `labelpos`,
//! `ticks`, `errors`) live here, on the plain screen types of `geom`. The
//! `geo-app` crate turns them into egui calls.

pub mod animation_export;
pub mod app;
pub mod arc;
mod bound;
pub mod camera;
pub mod cas;
pub mod chart_parts;
pub mod commands;
pub mod context_menu;
pub mod defaults;
pub mod describe;
pub mod dock;
pub mod editor;
pub mod errors;
pub mod files;
pub mod fill;
pub mod geom;
pub mod gesture;
pub mod hatching;
pub mod highlight;
pub mod history;
pub mod hit;
pub mod inspector;
pub mod interact;
pub mod keyboard;
pub mod labelpos;
pub mod labels;
pub mod layout;
pub mod metrics;
pub mod options;
pub mod palette;
pub mod panels;
pub mod preferences;
pub mod properties;
pub mod protocol;
pub mod recent;
pub mod rectangle;
pub mod relation;
pub mod scriptlog;
pub mod selection;
pub mod shape;
pub mod shortcuts;
pub mod slope;
pub mod snap;
pub mod spreadsheet;
pub mod start_point;
pub mod style;
pub mod text;
pub mod ticks;
pub mod tool_dialog;
pub mod toolbar;
pub mod toolpress;
pub mod tools;
pub mod tooltip;
pub mod undo;
pub mod view;
pub mod view_state;
pub mod views;
pub mod widget;
pub mod window;
pub mod workbench;

#[cfg(test)]
mod perf_tests;
