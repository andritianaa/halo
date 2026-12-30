//! Where a run with `HALO_NOTES_HOME` keeps its 应用级设置 (a process of its own: it sets the
//! variable): beside an old flat library, in the `.halo` of a library with folders; the store's
//! names give the same folders as `app_settings`'s.
use fdl_core::app_settings;
use fdl_core::store::Store;

#[test]
fn settings_beside_the_library_under_halo_notes_home() {
    let base = std::env::temp_dir().join(format!("halo-settings-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let flat = base.join("flat");
    std::fs::create_dir_all(flat.join("docs")).unwrap();
    std::fs::write(flat.join("index.json"), "{}").unwrap();
    std::fs::write(flat.join("preferences.json"), r#"{"theme":"craft"}"#).unwrap();
    // SAFETY: this test is alone in its process.
    unsafe { std::env::set_var("HALO_NOTES_HOME", &flat) };
    assert_eq!(app_settings::legacy_dir(), flat);
    assert_eq!(app_settings::settings_dir(), flat);
    assert_eq!(Store::settings_dir(), app_settings::settings_dir());
    assert_eq!(Store::legacy_dir(), flat);
    assert_eq!(std::fs::read_to_string(app_settings::settings_dir().join("preferences.json")).unwrap(), r#"{"theme":"craft"}"#);
    assert_eq!(app_settings::themes_dir_of(&flat), flat.join("themes"));

    let foldered = base.join("folders");
    std::fs::create_dir_all(foldered.join(".halo")).unwrap();
    std::fs::write(foldered.join(".halo").join("format.json"), "{}").unwrap();
    unsafe { std::env::set_var("HALO_NOTES_HOME", &foldered) };
    assert_eq!(app_settings::settings_dir(), foldered.join(".halo"));
    assert_eq!(Store::settings_dir(), foldered.join(".halo"));
    assert_eq!(Store::themes_dir_of(&foldered), foldered.join(".halo").join("themes"));
    let _ = std::fs::remove_dir_all(&base);
}
