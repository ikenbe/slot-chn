mod common;

use common::tmp_root;
use slot_store::{
    name_ok, read_collections, write_collection, Collection, Platform, Recent, COLLECTIONS_DIR,
    ORDER_FILE,
};
use std::path::Path;

fn game(platform: Platform, stem: &str) -> Recent {
    Recent {
        platform,
        stem: stem.into(),
    }
}

fn put(root: &Path, name: &str, body: &str) {
    let dir = root.join(COLLECTIONS_DIR);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(name), body).unwrap();
}

fn order(root: &Path) -> String {
    std::fs::read_to_string(root.join(COLLECTIONS_DIR).join(ORDER_FILE)).unwrap()
}

fn names(root: &Path) -> Vec<String> {
    read_collections(root).into_iter().map(|c| c.name).collect()
}

#[test]
fn a_card_without_a_collections_folder_has_none() {
    let d = tmp_root();
    assert_eq!(read_collections(d.path()), vec![]);
}

#[test]
fn collections_come_back_in_order_txt_order() {
    let d = tmp_root();
    put(d.path(), "Puzzlers.txt", "");
    put(d.path(), "Dragon Ball.txt", "");
    put(d.path(), ORDER_FILE, "Dragon Ball\nPuzzlers\n");
    assert_eq!(names(d.path()), ["Dragon Ball", "Puzzlers"]);
}

#[test]
fn a_file_missing_from_order_txt_joins_the_end_and_is_written_in() {
    let d = tmp_root();
    put(d.path(), "Puzzlers.txt", "");
    put(d.path(), "Zelda.txt", "");
    put(d.path(), "Arcade.txt", "");
    put(d.path(), ORDER_FILE, "Puzzlers\n");
    assert_eq!(names(d.path()), ["Puzzlers", "Arcade", "Zelda"]);
    assert_eq!(order(d.path()), "Puzzlers\nArcade\nZelda\n");
}

#[test]
fn an_order_line_without_a_file_is_dropped() {
    let d = tmp_root();
    put(d.path(), "Puzzlers.txt", "");
    put(d.path(), ORDER_FILE, "Gone\nPuzzlers\n");
    assert_eq!(names(d.path()), ["Puzzlers"]);
    assert_eq!(order(d.path()), "Puzzlers\n");
}

#[test]
fn order_matches_files_without_regard_to_case() {
    let d = tmp_root();
    put(d.path(), "puzzlers.txt", "");
    put(d.path(), ORDER_FILE, "Puzzlers\n");
    assert_eq!(names(d.path()), ["puzzlers"]);
}

#[test]
fn lines_keep_their_file_order_across_platforms() {
    let d = tmp_root();
    put(
        d.path(),
        "Mix.txt",
        "gb/Catrap (USA)\ngba/Apotris\ngbc/Tetris DX\n",
    );
    let c = read_collections(d.path());
    assert_eq!(
        c[0].games,
        [
            game(Platform::Gb, "Catrap (USA)"),
            game(Platform::Gba, "Apotris"),
            game(Platform::Gbc, "Tetris DX"),
        ]
    );
}

#[test]
fn hand_edited_files_load_cleanly() {
    let d = tmp_root();
    put(
        d.path(),
        "Mix.txt",
        "gba/Apotris\r\n\r\n gb/Catrap \ngba/Apotris\nnonsense\n",
    );
    let c = read_collections(d.path());
    assert_eq!(
        c[0].games,
        [game(Platform::Gba, "Apotris"), game(Platform::Gb, "Catrap")]
    );
}

#[test]
fn writing_a_collection_round_trips() {
    let d = tmp_root();
    let c = Collection {
        name: "Dragon Ball".into(),
        games: vec![
            game(Platform::Gba, "Advanced Adventure"),
            game(Platform::Gb, "Z"),
        ],
    };
    write_collection(d.path(), &c).unwrap();
    assert_eq!(read_collections(d.path()), vec![c]);
}

#[test]
fn adding_skips_games_already_there() {
    let mut c = Collection {
        name: "P".into(),
        games: vec![game(Platform::Gba, "A")],
    };
    assert_eq!(
        c.add(&[game(Platform::Gba, "A"), game(Platform::Gb, "B")]),
        1
    );
    assert_eq!(c.games, [game(Platform::Gba, "A"), game(Platform::Gb, "B")]);
}

#[test]
fn swap_moves_one_place_and_stops_at_the_ends() {
    let (a, b, c) = (
        game(Platform::Gba, "a"),
        game(Platform::Gba, "b"),
        game(Platform::Gba, "c"),
    );
    let mut col = Collection {
        name: "P".into(),
        games: vec![a.clone(), b.clone(), c.clone()],
    };
    assert_eq!(col.swap(0, 1), Some(1));
    assert_eq!(col.games, [b.clone(), a.clone(), c.clone()]);
    assert_eq!(col.swap(0, -1), None);
    assert_eq!(col.swap(2, 1), None);
    assert_eq!(col.games, [b, a, c]);
}

#[test]
fn removing_takes_the_game_out() {
    let mut c = Collection {
        name: "P".into(),
        games: vec![game(Platform::Gba, "A"), game(Platform::Gb, "B")],
    };
    assert!(c.remove(&game(Platform::Gba, "A")));
    assert!(!c.remove(&game(Platform::Gba, "A")));
    assert_eq!(c.games, [game(Platform::Gb, "B")]);
}

#[test]
fn names_that_cannot_be_files_are_refused() {
    let existing = vec![Collection {
        name: "Puzzlers".into(),
        games: vec![],
    }];
    for bad in [
        "",
        "order",
        "ORDER",
        "a/b",
        "a:b",
        "a\\b",
        "a*",
        "a?",
        "a\"",
        "a<",
        "a>",
        "a|",
        "name.",
        "name ",
        "puzzlers",
        ".hack",
        "x".repeat(252).as_str(),
    ] {
        assert!(!name_ok(bad, &existing), "{bad:?} was allowed");
    }
    assert!(name_ok("Dragon Ball", &existing));
    assert!(name_ok(&"x".repeat(251), &existing));
}

#[test]
fn a_byte_order_mark_does_not_eat_the_first_game() {
    let d = tmp_root();
    put(d.path(), "Mix.txt", "\u{feff}gba/Apotris\ngb/Catrap\n");
    let c = read_collections(d.path());
    assert_eq!(
        c[0].games,
        [game(Platform::Gba, "Apotris"), game(Platform::Gb, "Catrap")]
    );
}

#[test]
fn a_latin_1_file_still_loads_every_line() {
    let d = tmp_root();
    let dir = d.path().join(COLLECTIONS_DIR);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Mix.txt"), b"gba/Apotris\ngba/Pok\xe9mon\n").unwrap();
    let c = read_collections(d.path());
    assert_eq!(
        c[0].games,
        [
            game(Platform::Gba, "Apotris"),
            game(Platform::Gba, "Pokémon")
        ]
    );
}

fn write_rom(root: &Path, rel: &str) {
    let path = root.join("Games").join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, vec![0u8; 0x150]).unwrap();
}

#[test]
fn same_named_subfolders_across_platforms_merge_without_writing_txt_files() {
    let d = tmp_root();
    write_rom(d.path(), "GBA/Pokemon/Emerald.gba");
    write_rom(d.path(), "GBC/pokemon/Crystal.gbc");

    let cols = read_collections(d.path());
    assert_eq!(cols.len(), 1);
    assert_eq!(cols[0].name, "Pokemon");
    assert_eq!(
        cols[0].games,
        vec![
            game(Platform::Gba, "Emerald"),
            game(Platform::Gbc, "Crystal"),
        ]
    );
    assert!(!d.path().join(COLLECTIONS_DIR).exists());
}

#[test]
fn nested_subfolders_group_under_the_top_level_subfolder() {
    let d = tmp_root();
    write_rom(d.path(), "GBA/RPG/Final Fantasy/FF6.gba");
    write_rom(d.path(), "GBA/RPG/Golden Sun.gba");

    let cols = read_collections(d.path());
    assert_eq!(cols.len(), 1);
    assert_eq!(cols[0].name, "RPG");
    assert_eq!(
        cols[0].games,
        vec![
            game(Platform::Gba, "FF6"),
            game(Platform::Gba, "Golden Sun"),
        ]
    );
}

#[test]
fn chinese_subfolder_names_become_collections() {
    let d = tmp_root();
    write_rom(d.path(), "GBA/宝可梦/叶绿版.gba");

    let cols = read_collections(d.path());
    assert_eq!(cols.len(), 1);
    assert_eq!(cols[0].name, "宝可梦");
    assert_eq!(cols[0].games, vec![game(Platform::Gba, "叶绿版")]);
}

#[test]
fn txt_and_folder_collections_merge_and_respect_order_txt() {
    let d = tmp_root();
    write_rom(d.path(), "GBA/Pokemon/Emerald.gba");
    write_rom(d.path(), "GBA/Arcade/Tetris.gba");
    put(d.path(), "Pokemon.txt", "gb/Yellow\ngba/Emerald\n");
    put(d.path(), "Favorites2.txt", "gba/Metroid\n");
    put(d.path(), ORDER_FILE, "Favorites2\nPokemon\n");

    let cols = read_collections(d.path());
    let col_names: Vec<&str> = cols.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(col_names, vec!["Favorites2", "Pokemon", "Arcade"]);
    assert_eq!(
        cols[1].games,
        vec![game(Platform::Gb, "Yellow"), game(Platform::Gba, "Emerald"),]
    );
    assert_eq!(order(d.path()), "Favorites2\nPokemon\nArcade\n");
}
