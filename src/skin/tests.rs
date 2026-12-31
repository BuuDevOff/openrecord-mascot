use std::io::Write;

use super::*;

const SQUARE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="48"><rect id="a" width="20" height="20" fill="#ff0000"/></svg>"##;

fn manifest(layers: &str) -> String {
    format!(
        r#"{{"format":"openrecord.mascot-skin","version":1,"name":"Test","size":[64,48],"groups":[{{"name":"g","moves":{{"hit":{{"y":4}}}}}}],"layers":[{layers}]}}"#
    )
}

fn zipped(files: &[(&str, &[u8])]) -> PathBuf {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in files {
        zip.start_file(*name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    // A name of its own for each test: they run at the same time.
    let name = format!("skin-{:?}.zip", std::thread::current().id());
    let path = std::env::temp_dir().join(format!("{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    path
}

fn open(files: &[(&str, &[u8])]) -> Result<Skin, Refused> {
    let path = zipped(files);
    let skin = Skin::open(&path);
    std::fs::remove_file(path).unwrap();
    skin
}

fn refusal(files: &[(&str, &[u8])]) -> String {
    open(files).expect_err("a refusal").to_string()
}

fn refusal_of(layers: &str) -> String {
    refusal(&[(MANIFEST, manifest(layers).as_bytes())])
}

#[test]
fn a_zip_is_read_with_its_files_at_the_top_or_in_a_folder() {
    let text = manifest(r#"{"picture":"a.svg#a","in":"g","show":{"busy":[0,1]}}"#);
    for folder in ["", "my skin/"] {
        let skin = open(&[
            (&format!("{folder}{MANIFEST}"), text.as_bytes()),
            (&format!("{folder}a.svg"), SQUARE.as_bytes()),
            (&format!("{folder}notes.txt"), b"left aside"),
        ])
        .unwrap();
        assert_eq!(skin.name, "Test");
        assert_eq!(skin.files.len(), 1, "only what the manifest names");
        assert_eq!(skin.layers[0].group, Some(0));
        assert_eq!(skin.layers[0].show, [(Signal::Busy, [0.0, 1.0])]);
    }
}

#[test]
fn the_skins_that_come_with_the_plugin_keep_the_rules() {
    for one in BuiltIn::ALL {
        let skin = one.skin();
        assert_eq!(skin.size, [800, 600]);
        assert!(skin.colors.iter().all(|shades| !shades.is_empty()));
    }
}

#[test]
fn what_is_wrong_is_said() {
    assert!(refusal(&[("a.txt", b"a")]).contains("no skin.json"));
    assert!(refusal(&[(MANIFEST, b"{")]).contains("skin.json:"));
    let missing = refusal_of(r#"{"picture":"a.png"}"#);
    assert_eq!(missing, "a.png is missing");
    assert!(refusal_of(r#"{"picture":"a.gif"}"#).contains("neither a PNG nor an SVG"));
    assert!(refusal_of(r#"{"picture":"a.png","show":{"dance":[0,1]}}"#).contains("dance"));
    assert!(refusal_of(r#"{"picture":"a.png","in":"arm"}"#).contains("arm"));
    assert!(refusal_of(r#"{"at":[0,0]}"#).contains("one picture or one limb"));
    assert!(refusal_of(r#"{"picture":"a.png","at":[1e9,0]}"#).contains("too large"));
    assert!(refusal_of("").contains("layers"));
    let not_zip = std::env::temp_dir().join(format!("{}-not-a.zip", std::process::id()));
    std::fs::write(&not_zip, b"hello").unwrap();
    let refused = Skin::open(&not_zip).expect_err("a refusal").to_string();
    std::fs::remove_file(not_zip).unwrap();
    assert_eq!(refused, "the file is not a zip");
}

#[test]
fn nothing_outside_of_the_skin_is_read() {
    for name in [
        "../a.png",
        "/a.png",
        "C:/a.png",
        "a//b.png",
        "..\\\\a.png",
        "a/../b.png",
    ] {
        let refused = refusal_of(&format!(r#"{{"picture":"{name}"}}"#));
        assert!(refused.contains("not a file name"), "{name}: {refused}");
    }
}

#[test]
fn a_file_that_unpacks_to_too_much_is_refused() {
    // 9 MiB of zeros: a few kilobytes in the zip.
    let zeros = vec![0; MAX_PNG_BYTES as usize + 1];
    let text = manifest(r#"{"picture":"a.png"}"#);
    let refused = refusal(&[(MANIFEST, text.as_bytes()), ("a.png", &zeros)]);
    assert_eq!(refused, "a.png is too large");
    let names: Vec<String> = (0..=MAX_ENTRIES).map(|n| format!("{n}.png")).collect();
    let many: Vec<(&str, &[u8])> = names.iter().map(|name| (name.as_str(), &b""[..])).collect();
    assert!(refusal(&many).contains("too many files"));
}

#[test]
fn a_refusal_is_one_short_line() {
    let refused = Refused::because(format!("a\nb{}", "c".repeat(500)));
    let text = refused.to_string();
    assert!(text.starts_with("a bc") && text.len() == 180);
}
