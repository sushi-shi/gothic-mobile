//! `gothic-linux` — the native host library: a windowless game driver
//! ([`host::GameHost`]) plus the `winit`/`softbuffer` window [`shell`]. The binary
//! (`main.rs`) is a thin CLI over this; the R3 smoke test drives [`host::GameHost`]
//! directly, with no display.

pub mod audio;
pub mod capture;
pub mod frame;
pub mod host;
pub mod jar;
pub mod keymap;
pub mod persist;
pub mod shell;
