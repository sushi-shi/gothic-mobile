//! `gothic-linux` — a native host that plays the strict Gothic 3: The Beginning
//! transliteration.
//!
//! Two run modes:
//!   * **windowed** (default): open a `winit` window and play — `cargo run -p
//!     gothic-linux`. Needs a display.
//!   * **headless** (`--exit-after-frames N`): construct the game, run N frames with
//!     no window, assert the framebuffer is a real non-blank frame, and exit 0/1.
//!     This is the R3 smoke — it needs no display.
//!
//! Flags:
//!   --jar <path>              the `_originals` build to load (default: the baseline
//!                             EN v10 JAR found by walking up to `_originals/`)
//!   --scene <menu|ingame>     which surface to present (default: menu)
//!   --exit-after-frames <N>   headless: run N frames, validate, exit (no window)
//!   --scale <n>               windowed: integer pixel scale (default 3)

use std::path::PathBuf;
use std::process::ExitCode;

use gothic_me::canvas::{KEY_DOWN, KEY_RIGHT};

use gothic_linux::frame::analyze;
use gothic_linux::host::{GameHost, InputEvent, Scene};
use gothic_linux::shell;

fn main() -> ExitCode {
    let args = match Cli::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(msg) => {
            eprintln!("gothic-linux: {msg}\n\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };

    let jar_path = match args.jar.clone().or_else(default_jar) {
        Some(p) => p,
        None => {
            eprintln!(
                "gothic-linux: no JAR given and no baseline found under `_originals/`.\n\
                 Pass one, e.g. --jar _originals/Gothic-3-The-Beginning_J2ME_EN_v10.jar"
            );
            return ExitCode::FAILURE;
        }
    };
    if !jar_path.is_file() {
        eprintln!("gothic-linux: JAR not found: {}", jar_path.display());
        return ExitCode::FAILURE;
    }

    match args.exit_after_frames {
        Some(n) => run_headless(&jar_path, args.scene, n),
        None => run_windowed(&jar_path, args.scene, args.scale),
    }
}

/// Headless smoke: build the host, run `frames` frames (exercising input on the
/// interactive menu), and validate the resulting frame. Exits 0 on a real frame,
/// 1 on a blank/degenerate one — a usable gate on the command line.
fn run_headless(jar: &std::path::Path, scene: Scene, frames: u64) -> ExitCode {
    let mut host = match GameHost::new(jar, scene) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("gothic-linux: failed to construct the game: {e}");
            return ExitCode::FAILURE;
        }
    };

    for f in 0..frames {
        // On the interactive menu, press+release DOWN once (nav action 60, boundary-
        // free) to drive input through the serial queue. In-world, PRESS RIGHT on the
        // first frame and hold it for the run so the player walks live.
        let inputs: Vec<InputEvent> = match (scene, f) {
            (Scene::Menu, 1) => vec![InputEvent::Press(KEY_DOWN), InputEvent::Release(KEY_DOWN)],
            (Scene::Ingame, 0) => vec![InputEvent::Press(KEY_RIGHT)],
            _ => Vec::new(),
        };
        host.tick(&inputs);
    }

    let stats = analyze(host.frame());
    println!(
        "gothic-linux headless: scene={:?}, {frames} frames -> {} distinct colours, \
         {} white, dominant {}/{} px",
        scene, stats.distinct, stats.white, stats.dominant, stats.total
    );
    if stats.is_real_frame() {
        println!("gothic-linux: OK — a real non-blank frame.");
        ExitCode::SUCCESS
    } else {
        eprintln!("gothic-linux: FAIL — the frame is blank or a single flat fill.");
        ExitCode::FAILURE
    }
}

/// Windowed play. Needs a display; a missing one surfaces as a loud event-loop error.
fn run_windowed(jar: &std::path::Path, scene: Scene, scale: u32) -> ExitCode {
    let host = match GameHost::new(jar, scene) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("gothic-linux: failed to construct the game: {e}");
            return ExitCode::FAILURE;
        }
    };
    let title = format!("Gothic 3: The Beginning — {scene:?}");
    match shell::run(host, scale, title) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("gothic-linux: windowed run failed (a display is required): {e}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "\
usage: gothic-linux [--jar <path>] [--scene menu|ingame]
                    [--exit-after-frames <N>] [--scale <n>]";

struct Cli {
    jar: Option<PathBuf>,
    scene: Scene,
    exit_after_frames: Option<u64>,
    scale: u32,
}

impl Cli {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Cli, String> {
        let mut cli = Cli {
            jar: None,
            scene: Scene::Menu,
            exit_after_frames: None,
            scale: 3,
        };
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--jar" => {
                    cli.jar = Some(PathBuf::from(
                        args.next().ok_or("--jar needs a path argument")?,
                    ));
                }
                "--scene" => {
                    cli.scene = match args.next().as_deref() {
                        Some("menu") => Scene::Menu,
                        Some("ingame") => Scene::Ingame,
                        other => {
                            return Err(format!(
                                "--scene expects `menu` or `ingame`, got {other:?}"
                            ))
                        }
                    };
                }
                "--exit-after-frames" => {
                    let n = args.next().ok_or("--exit-after-frames needs a count")?;
                    cli.exit_after_frames =
                        Some(n.parse().map_err(|_| format!("bad frame count: {n:?}"))?);
                }
                "--scale" => {
                    let n = args.next().ok_or("--scale needs a number")?;
                    cli.scale = n.parse().map_err(|_| format!("bad scale: {n:?}"))?;
                }
                "-h" | "--help" => return Err("help".to_string()),
                other => return Err(format!("unknown argument: {other}")),
            }
        }
        Ok(cli)
    }
}

/// The baseline EN v10 JAR, found by walking up from this crate to `_originals/`.
/// Used only when `--jar` is omitted (a convenience for `cargo run` in the repo).
fn default_jar() -> Option<PathBuf> {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let originals = dir.join("_originals");
        if originals.is_dir() {
            // Match the baseline by prefix (the materialized name may carry a dedup
            // suffix), preferring the exact `_v10.jar`.
            let mut best: Option<PathBuf> = None;
            if let Ok(entries) = std::fs::read_dir(&originals) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                    if name.starts_with("Gothic-3-The-Beginning_J2ME_EN_v10")
                        && name.ends_with(".jar")
                    {
                        if name == "Gothic-3-The-Beginning_J2ME_EN_v10.jar" {
                            return Some(p);
                        }
                        best.get_or_insert(p);
                    }
                }
            }
            return best;
        }
        if !dir.pop() {
            return None;
        }
    }
}
