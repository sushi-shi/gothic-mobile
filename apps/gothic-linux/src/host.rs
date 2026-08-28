//! [`GameHost`] — the game-driving core, with NO windowing.
//!
//! It owns the transliterated [`Game`], the `gothic-me` device [`Canvas`] (the MIDP
//! serial paint/input queue, R9), and an ARGB framebuffer [`Image`]. [`GameHost::tick`]
//! advances one frame — deliver host keys into the serial queue, service the owed
//! paint *before* routing those keys (R9), then run the input controller — and
//! [`GameHost::frame`] hands back the painted framebuffer. Because it carries no
//! window, the R3 smoke drives it directly with no display.
//!
//! ## What actually runs (the port's current reach)
//! The strict transliteration is not yet runtime-live end to end: `c.run`'s
//! `main_loop_tick` tail and the state-6 `world_step` wrappers are `unimplemented!()`
//! boundaries (the deep `c` simulation is a later increment). So the host does NOT
//! call `main_loop_tick`; it drives the *ported* pieces the crate's own integration
//! tests drive — `paint_menu` / `render_frame` (the real paint entries),
//! `key_pressed`/`key_released`, and `process_input_actions` (`c.Y`). This is exactly
//! the harness pattern of `tests/menu_input.rs` and `tests/first_ingame_frame.rs`.
//!
//! - [`Scene::Menu`] is the live, interactive surface: the real main menu, navigable
//!   with the arrows (the highlight bar moves). Activating an item, or the pause key,
//!   reaches an unported subsystem and will panic on that boundary — a known limit of
//!   the current port, not of the host.
//! - [`Scene::Ingame`] is a constructed-map PREVIEW: a real gameplay map built from
//!   the packs and painted through the true state-6 entry (`c.f`/`render_frame`). The
//!   real "New Game" path (`engine_build`) is itself a boundary, so this scene stands
//!   in for it — the tile world renders, but the movement sim is not yet wired.

use gothic_me::graphics::Graphics;
use gothic_me::{Canvas, CanvasEvent, Display, Font, Image};

use gothic_game_xlat::canvas::load_master_data;
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::input::{key_pressed, key_released, process_input_actions};
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::shell_menu::set_menu_state;
use gothic_game_xlat::shell_paint::{load_palette, paint_menu};
use gothic_game_xlat::sprite::{init_sprite_atlas, load_sprite_frame, load_sprite_frame_default};
use gothic_game_xlat::world::{
    alloc_camera_tile_buffer, alloc_entity_spatial_grid, build_entity_table, read_map_section,
    read_pack_header,
};
use gothic_game_xlat::world_paint::render_frame;
use gothic_game_xlat::Game;

use crate::jar::{Jar, JarError};

/// The MIDP `Canvas`/game dimensions (the Russian-N70-class 240×320 the paint code
/// and the crate's tests use).
pub const W: i32 = 240;
pub const H: i32 = 320;

/// The baseline main menu runs in `game_state` 5 (the loading state with the menu
/// overlaid) — the same state `tests/menu_input.rs` drives so `keyPressed` records
/// button presses and the menu arm of `process_input_actions` runs.
const MENU_STATE: i32 = 5;
/// The in-world state (`c.f` paints the tile world).
const INGAME_STATE: i32 = 6;

/// Sprite-atlas slot count the loading screen walks (mirrors the crate tests).
const SPRITE_SLOTS: usize = 273;

/// Which surface the host constructs and presents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// The live, navigable main menu (default).
    Menu,
    /// A constructed-map preview of the in-world frame.
    Ingame,
}

/// One host input event, as the raw Nokia code the game's `keyPressed(int)` sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    /// `keyPressed(code)`.
    Press(i32),
    /// `keyReleased(code)`.
    Release(i32),
}

/// Fatal host construction errors (loud; never a panic on missing content, R1/R2).
#[derive(Debug)]
pub enum HostError {
    /// A JAR member could not be materialized.
    Jar(JarError),
    /// `load_master_data` (`c.b`) failed over the real `/a` pack.
    MasterData,
    /// The MAIN localization table failed to load (menu labels).
    LanguageTable(i32),
    /// The map preview's directory has no such map id.
    MissingMap(i32),
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HostError::Jar(e) => write!(f, "{e}"),
            HostError::MasterData => write!(f, "load_master_data failed over the real /a pack"),
            HostError::LanguageTable(rc) => {
                write!(f, "load_language_table(MAIN) returned {rc} (expected 0)")
            }
            HostError::MissingMap(id) => write!(f, "map {id} is not present in the /d directory"),
        }
    }
}

impl std::error::Error for HostError {}

impl From<JarError> for HostError {
    fn from(e: JarError) -> Self {
        HostError::Jar(e)
    }
}

/// The windowless game driver.
pub struct GameHost {
    game: Game,
    device: Canvas,
    fb: Image,
    scene: Scene,
}

impl GameHost {
    /// Construct the game from a real `_originals` JAR and boot it to `scene`,
    /// painting the initial frame so [`GameHost::frame`] is valid before the first
    /// [`GameHost::tick`].
    pub fn new(jar_path: &std::path::Path, scene: Scene) -> Result<GameHost, HostError> {
        let mut jar = Jar::open(jar_path)?;
        let mut game = boot_shared(&mut jar)?;

        match scene {
            Scene::Menu => boot_menu(&mut game, &mut jar)?,
            Scene::Ingame => boot_ingame(&mut game, &mut jar)?,
        }

        // Show the canvas: becoming current owes the first paint (R9), which the
        // construction-time pump services into the framebuffer.
        let mut device = Canvas::new(W, H);
        let mut display = Display::get_display();
        display.set_current(&mut device);

        let mut host = GameHost {
            game,
            device,
            fb: Image::create_mutable(W, H),
            scene,
        };
        host.pump(); // service the initial owed paint -> frame 0
        Ok(host)
    }

    /// Advance one frame. Deliver `inputs` into the serial queue, then drain it —
    /// the owed paint is serviced BEFORE the queued keys are routed (R9) — then run
    /// the input controller (`c.Y`). The paint reflects the state entering the frame;
    /// an input's effect appears on a following frame, exactly the MIDP model.
    pub fn tick(&mut self, inputs: &[InputEvent]) {
        for ev in inputs {
            // A code outside the game's vocabulary is rejected by the queue (R10),
            // reported as Err — the host simply does not enqueue it.
            let _ = match ev {
                InputEvent::Press(code) => self.device.key_pressed(*code),
                InputEvent::Release(code) => self.device.key_released(*code),
            };
        }
        self.device.request_repaint(); // owe this frame's paint
        self.pump(); // R9: paint owed first, then route the keys
        process_input_actions(&mut self.game); // c.Y — reconcile the input edges
    }

    /// The most recently painted framebuffer (ARGB `0xAARRGGBB`).
    pub fn frame(&self) -> &Image {
        &self.fb
    }

    /// Which surface this host is presenting.
    pub fn scene(&self) -> Scene {
        self.scene
    }

    /// Drain the device queue against `(game, fb)`: an owed paint repaints the frame,
    /// a key routes into the transliterated handler. This is the host event pump.
    fn pump(&mut self) {
        while let Some(ev) = self.device.poll_event() {
            match ev {
                CanvasEvent::Paint => self.paint(),
                CanvasEvent::KeyPressed(k) => key_pressed(&mut self.game, k.to_raw()),
                CanvasEvent::KeyReleased(k) => key_released(&mut self.game, k.to_raw()),
            }
        }
    }

    /// Fully redraw the framebuffer through the real paint entry for the current
    /// state (nothing is retained between paints — the MIDP contract).
    fn paint(&mut self) {
        let GameHost { game, fb, .. } = self;
        let mut gfx = Graphics::new(fb);
        if game.canvas.game_state == INGAME_STATE {
            render_frame(game, &mut gfx); // c.f — the in-world frame
        } else {
            paint_menu(game, &mut gfx); // HG.m26a — the menu frame
        }
    }
}

/// The boot every scene shares: class inits, the `/a`,`/i`,`/c` packs, master data,
/// the sprite atlas, the palette, and the device metrics the paint code reads.
fn boot_shared(jar: &mut Jar) -> Result<Game, HostError> {
    let mut game = Game::default();
    class_init_all(&mut game);

    for member in ["a", "i", "c"] {
        let bytes = jar.member_i8(member)?;
        game.shell.resources.insert(format!("/{member}"), bytes);
    }

    // c.b — a `true` return is failure (every exception swallowed, tables partial).
    if load_master_data(&mut game) {
        return Err(HostError::MasterData);
    }
    init_sprite_atlas(&mut game); // /i sprite atlas
    game.canvas.color_palette = load_palette(&mut game); // /c palette

    game.canvas.screen_width = W;
    game.canvas.screen_height = H;
    // Device-runtime metrics the boot's font/canvas init would supply (placeholders
    // per DEVICE_RUNTIME.md; the menu paint reads (font_metrics[2] >> 16) & 255).
    game.canvas.fonts = vec![Some(Font::get_default_font()); 3];
    game.canvas.font_metrics = vec![0, 0, 12 << 16];

    Ok(game)
}

/// Finish booting the interactive main menu: the MAIN string table, the menu model,
/// the preloaded sprite frames, and the menu game-state.
fn boot_menu(game: &mut Game, jar: &mut Jar) -> Result<(), HostError> {
    game.shell
        .resources
        .insert("/EN.MAIN.lng".to_string(), jar.member_i8("EN.MAIN.lng")?);

    game.shell.language_mode = 1;
    game.shell.current_language_code = "EN".to_string();
    let rc = gothic_game_xlat::shell_localization::load_language_table(game, 0);
    if rc != 0 {
        return Err(HostError::LanguageTable(rc));
    }

    set_menu_state(game, 0); // HG.m27g(0) — build the main-menu model

    // Preload the sprite frames the loading screen shows before the menu (a frame
    // that fails to load is simply not drawn).
    for i in 0..SPRITE_SLOTS {
        if (game.canvas.sprite_meta[i * 11 + 9] & 4) != 0 {
            load_sprite_frame(game, i as i32, 0);
        }
    }

    game.canvas.game_state = MENU_STATE; // 5: keyPressed records presses; menu arm runs
    Ok(())
}

/// Finish booting the in-world map preview (map 71): build the tile grid + entity
/// table from the real `/d` pack, preload the tile/player sprites, allocate the
/// camera buffer, and enter the world state — mirrors `tests/first_ingame_frame.rs`.
fn boot_ingame(game: &mut Game, jar: &mut Jar) -> Result<(), HostError> {
    const MAP: i32 = 71;

    // The collapsed player spawn (D29) leaves a representative zero record whose
    // w[11] carries the map id `load_map` sets (selecting the c.d tile-world path).
    game.canvas.player_state = vec![0i32; 55];
    game.canvas.player_state[11] = MAP;

    let d_pack = jar.member_i8("d")?;
    let mut dis = ByteSource::new(d_pack);
    // The pack header + directory decode surface Results; a truncated pack is a loud
    // error, never a panic (R parser-safety).
    read_pack_header(game, &mut dis).map_err(|_| HostError::MissingMap(MAP))?;
    let grid = read_map_section(game, MAP, &mut dis)
        .map_err(|_| HostError::MissingMap(MAP))?
        .ok_or(HostError::MissingMap(MAP))?;
    game.world.tile_map = grid;
    alloc_entity_spatial_grid(game); // a.f()
    build_entity_table(game); // a.o()

    // Load the tile-layer sprite pages the collapsed terrain builder would have.
    let tile0 = (game.world.level_origin & 0xFFFF) as i16 as i32;
    let tile1 = ((game.world.level_origin & (-65536)) >> 16) as i16 as i32;
    load_sprite_frame_default(game, tile0);
    load_sprite_frame_default(game, tile1);
    load_sprite_frame_default(game, 134); // the player sprite

    alloc_camera_tile_buffer(game); // c.K()

    // State 6, world-render branch: force the unmodeled in-world HUD overlay off so
    // `!HG.l` selects the world render (matches the crate's in-game frame test).
    game.canvas.game_state = INGAME_STATE;
    game.shell.hud_overlay_active = false;
    game.canvas.quick_menu_open = false;
    game.shell.menu_flags = 0;
    Ok(())
}
