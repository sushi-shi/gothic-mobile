//! `load_model` (`c.c:(I)V`/`m97c`) oracle — the transliterated `.mdl` reader vs
//! the INDEPENDENT `gothic_formats::mdl` parser, over every real `.mdl` in the
//! baseline EN jar. Two implementations of the same read sequence agreeing on
//! real bytes: the section counts, the per-part stream bytes, the frame-meta
//! shorts (with the loader's forced slot-1 `-1`), the blob/matrix/trailing tables,
//! and that every self-owned sprite decodes to a usable image + 7-byte region
//! records. Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::load_master_data;
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::model::load_model;
use gothic_game_xlat::sprite::init_sprite_atlas;
use gothic_game_xlat::Game;

use gothic_formats::mdl::Mdl;

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        if !dir.pop() {
            panic!(
                "could not locate `_originals/` above {} — the model oracle requires the \
                 materialized originals (run `just bootstrap`)",
                env!("CARGO_MANIFEST_DIR")
            );
        }
    }
}

fn en_jar() -> PathBuf {
    let jar = originals_dir().join("Gothic-3-The-Beginning_J2ME_EN_v10.jar");
    assert!(jar.is_file(), "missing baseline EN jar {}", jar.display());
    jar
}

fn read_member(jar: &Path, member: &str) -> Vec<u8> {
    let out = Command::new("unzip")
        .arg("-p")
        .arg(jar)
        .arg(member)
        .output()
        .unwrap_or_else(|e| panic!("unzip -p {} {member}: {e}", jar.display()));
    assert!(
        out.status.success(),
        "unzip -p {} {member} failed",
        jar.display()
    );
    out.stdout
}

fn to_i8(bytes: &[u8]) -> Vec<i8> {
    bytes.iter().map(|&b| b as i8).collect()
}

/// The eight model slots (`f185d`) map to the eight `.mdl` files 100..=107.
const FILE_IDS: [i32; 8] = [100, 101, 102, 103, 104, 105, 106, 107];

#[test]
fn load_model_agrees_with_the_independent_mdl_parser() {
    let jar = en_jar();
    let mut total_decoded = 0usize;

    for (slot, file_id) in FILE_IDS.iter().enumerate() {
        let raw = read_member(&jar, &format!("{file_id}.mdl"));
        let oracle = Mdl::parse(&raw)
            .unwrap_or_else(|e| panic!("gothic_formats::mdl failed to parse {file_id}.mdl: {e:?}"));

        // Boot the sprite atlas (`/a` + `/i`) so the model's atlas-referenced part
        // images resolve, then present this model's resource at "/NNN.mdl".
        let mut g = Game::default();
        class_init_all(&mut g);
        g.shell
            .resources
            .insert("/a".to_string(), to_i8(&read_member(&jar, "a")));
        g.shell
            .resources
            .insert("/i".to_string(), to_i8(&read_member(&jar, "i")));
        assert!(
            !load_master_data(&mut g),
            "load_master_data failed on real /a"
        );
        init_sprite_atlas(&mut g);
        g.shell
            .resources
            .insert(format!("/{file_id}.mdl"), to_i8(&raw));

        load_model(&mut g, slot as i32);
        let model = g.canvas.models[slot]
            .as_ref()
            .unwrap_or_else(|| panic!("load_model left slot {slot} ({file_id}.mdl) unloaded"));

        // Section dimensions match the oracle's counts.
        assert_eq!(
            model.streams.len(),
            oracle.part_count() as usize,
            "{file_id}.mdl: stream frame count vs oracle part_count"
        );
        assert_eq!(
            model.attach.len(),
            oracle.part_count() as usize,
            "{file_id}.mdl: attach frame count vs oracle part_count"
        );
        assert_eq!(
            model.meta.len(),
            oracle.frame_count() * 6,
            "{file_id}.mdl: frame-meta shorts vs oracle frame_count*6"
        );
        assert_eq!(
            model.images.len(),
            oracle.frame_count(),
            "{file_id}.mdl: image (sprite) count vs oracle frame_count"
        );
        assert_eq!(
            model.regions.len(),
            oracle.frame_count(),
            "{file_id}.mdl: region count vs oracle frame_count"
        );
        assert_eq!(
            model.blobs.len(),
            oracle.blob_table().len(),
            "{file_id}.mdl: blob count vs oracle blob_table"
        );
        assert_eq!(
            model.matrices.len(),
            oracle.int_matrices().len(),
            "{file_id}.mdl: matrix count vs oracle int_matrices"
        );
        assert_eq!(
            model.tail.len(),
            oracle.trailing().len(),
            "{file_id}.mdl: trailing bytes vs oracle"
        );

        // Every part-stream group's bytes match the oracle's raw slices.
        for (f, frame) in model.streams.iter().enumerate() {
            assert_eq!(frame.len(), 17, "{file_id}.mdl: frame {f} is not 17 parts");
            for (p, part) in frame.iter().enumerate() {
                let expect = oracle.part_streams()[f].groups()[p];
                let got: Vec<u8> = part.iter().map(|&b| b as u8).collect();
                assert_eq!(
                    got.as_slice(),
                    expect,
                    "{file_id}.mdl: stream[{f}][{p}] bytes"
                );
            }
        }

        // Frame-meta shorts match, except slot 1 which the loader forces to -1.
        for (i, tuple) in oracle.frame_meta().iter().enumerate() {
            for (k, &expected) in tuple.iter().enumerate() {
                let got = model.meta[i * 6 + k];
                if k == 1 {
                    assert_eq!(got, -1, "{file_id}.mdl: meta[{i}][1] must be forced -1");
                } else {
                    assert_eq!(got, expected, "{file_id}.mdl: meta[{i}][{k}]");
                }
            }
        }

        // The region records are whole 7-byte tuples (the render stride).
        for (i, region) in model.regions.iter().enumerate() {
            assert_eq!(
                region.len() % 7,
                0,
                "{file_id}.mdl: region[{i}] is not a whole number of 7-byte records"
            );
        }
        total_decoded += model
            .images
            .iter()
            .filter(|v| v.first().map(|o| o.is_some()).unwrap_or(false))
            .count();
    }

    // Across the corpus, real /i-atlas part images resolve — at least the player
    // model (100.mdl) decodes usable sprite pages so render_model can blit them.
    assert!(
        total_decoded > 0,
        "no model part image resolved to a decoded /i atlas page — nothing can paint"
    );
}

#[test]
fn load_model_rejects_a_corrupt_magic() {
    // Can-fail control: a corrupted magic byte makes load_model leave the slot
    // None (Java's catch nulls f188b[i2]).
    let jar = en_jar();
    let mut raw = read_member(&jar, "100.mdl");
    raw[5] ^= 0xFF; // corrupt a magic byte (offset 5 == 0x11)

    let mut g = Game::default();
    class_init_all(&mut g);
    g.shell
        .resources
        .insert("/100.mdl".to_string(), to_i8(&raw));
    load_model(&mut g, 0);
    assert!(
        g.canvas.models[0].is_none(),
        "load_model must reject a corrupt-magic .mdl (leave the slot None)"
    );
}
