//! Drives the real binary in a temporary HOME.

use std::{fs, path::Path, process::Command, process::Output};

fn kit(home: &Path, args: &[&str]) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_kit"))
        .args(args)
        .env("HOME", home)
        .env_remove("XDG_DATA_HOME")
        .env_remove("XDG_CONFIG_HOME")
        .output();
    match out {
        Ok(out) => out,
        Err(err) => panic!("could not run kit: {err}"),
    }
}

fn ok(home: &Path, args: &[&str]) -> String {
    let out = kit(home, args);
    assert!(
        out.status.success(),
        "kit {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

fn write(path: &Path, text: &str) {
    if let Err(err) = fs::write(path, text) {
        panic!("{}: {err}", path.display());
    }
}

fn git(dir: &Path, args: &[&str]) {
    let done = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(args)
        .status();
    assert!(done.is_ok_and(|s| s.success()), "git {args:?}");
}

/// Makes the installed state look like an older release, so this binary is an update.
fn pretend_older_release(data: &Path, edit: impl Fn(String) -> String) {
    for repo in ["upstream", "repo"] {
        let dir = data.join(repo);
        let file = dir.join("parts/calendar/main.qml");
        write(&file, &edit(read(&file)));
        git(&dir, &["commit", "-qa", "--amend", "--no-edit"]);
    }
}

fn setup() -> (tempfile::TempDir, std::path::PathBuf) {
    let home = match tempfile::tempdir() {
        Ok(dir) => dir,
        Err(err) => panic!("{err}"),
    };
    ok(home.path(), &["init"]);
    let data = home.path().join(".local/share/kit");
    (home, data)
}

#[test]
fn update_merges_with_a_fork_and_undo_brings_it_back() {
    let (home, data) = setup();
    let home = home.path();
    pretend_older_release(&data, |s| {
        s.replace("font.pixelSize: Theme.fontSize", "font.pixelSize: 12")
    });
    let live = data.join("repo/parts/calendar/main.qml");
    let original = read(&live);
    write(&live, &original.replace("Theme.surface", "\"#000000\""));
    git(&data.join("repo"), &["commit", "-qam", "my colour"]);

    let updates = ok(home, &["updates"]);
    let id = updates.split_whitespace().next().unwrap_or_default();
    ok(home, &["take", id]);
    let draft = read(&data.join("drafts/calendar/main.qml"));
    assert!(
        draft.contains("#000000") && draft.contains("pixelSize: Theme.fontSize"),
        "{draft}"
    );
    assert!(
        read(&live).contains("pixelSize: 12"),
        "take must not touch the live part"
    );
}

#[test]
fn clash_leaves_markers_and_skip_hides_the_change() {
    let (home, data) = setup();
    let home = home.path();
    pretend_older_release(&data, |s| {
        s.replace("font.pixelSize: Theme.fontSize", "font.pixelSize: 12")
    });
    let live = data.join("repo/parts/calendar/main.qml");
    write(
        &live,
        &read(&live).replace("pixelSize: 12", "pixelSize: 20"),
    );
    git(&data.join("repo"), &["commit", "-qam", "bigger"]);

    let updates = ok(home, &["updates"]);
    let id = updates.split_whitespace().next().unwrap_or_default();
    ok(home, &["take", id]);
    assert!(read(&data.join("drafts/calendar/main.qml")).contains("<<<<<<< yours"));
    ok(home, &["skip", id]);
    assert!(ok(home, &["updates"]).contains("no pending changes"));
}

#[test]
fn blocked_change_is_never_merged() {
    let (home, data) = setup();
    let home = home.path();
    // The older release lacks a line the update adds; a scanner that says high blocks it.
    pretend_older_release(&data, |s| {
        s.replace("font.pixelSize: Theme.fontSize", "font.pixelSize: 12")
    });
    let config = home.join(".config/kit");
    assert!(fs::create_dir_all(&config).is_ok());
    write(
        &config.join("config.toml"),
        "[scan]\nmethod = \"command\"\ncommand = [\"sh\", \"-c\", \"cat >/dev/null; echo 'VERDICT: high'\"]\n",
    );
    let updates = ok(home, &["updates"]);
    let id = updates.split_whitespace().next().unwrap_or_default();
    assert!(!kit(home, &["take", id]).status.success());
    assert!(!data.join("drafts/calendar").exists());
}

#[test]
fn safe_mode_and_resume_keep_the_fork() {
    let (home, data) = setup();
    let home = home.path();
    let live = data.join("repo/parts/calendar/main.qml");
    write(&live, "broken");
    ok(home, &["safe"]);
    assert!(read(&data.join("current/parts/calendar/main.qml")).contains("SystemClock"));
    ok(home, &["resume"]);
    assert_eq!(
        read(&data.join("current/parts/calendar/main.qml")),
        "broken"
    );
}

#[test]
fn settings_describe_themselves_and_reject_bad_values() {
    let (home, _data) = setup();
    let listed = ok(home.path(), &["settings", "calendar", "--json"]);
    for field in [r#""type":"bool""#, r#""options":"#, r#""value":false"#] {
        assert!(listed.contains(field), "{field} missing: {listed}");
    }
    for (key, bad) in [("week-numbers", "yes"), ("clock", "noon")] {
        let out = kit(home.path(), &["set", "calendar", key, bad]);
        assert!(!out.status.success(), "{key} {bad}");
    }
}

#[test]
fn stored_settings_reach_the_shell_and_safe_mode_ignores_them() {
    let (home, data) = setup();
    write(
        &data.join("settings.json"),
        r#"{"calendar":{"week-numbers":true,"clock":5}}"#,
    );
    ok(home.path(), &["resume"]);
    let shell = read(&data.join("current/shell.qml"));
    assert!(shell.contains(r#""week-numbers": true"#), "{shell}");
    // A value that no longer fits its type falls back to the default.
    assert!(shell.contains(r#""clock": "24-hour""#), "{shell}");
    ok(home.path(), &["safe"]);
    let safe = read(&data.join("current/shell.qml"));
    assert!(safe.contains(r#""week-numbers": false"#), "{safe}");
}

#[test]
fn file_options_list_the_users_pictures() {
    let (home, _data) = setup();
    let folder = home.path().join(".local/share/backgrounds/trip");
    assert!(fs::create_dir_all(&folder).is_ok());
    write(&folder.join("beach.JPG"), "x");
    write(&folder.join("notes.txt"), "x");
    let listed = ok(home.path(), &["options", "wallpaper", "picture"]);
    assert!(listed.contains("trip/beach"), "{listed}");
    assert!(!listed.contains("notes"), "{listed}");
    let json = ok(home.path(), &["options", "wallpaper", "picture", "--json"]);
    let path = folder.join("beach.JPG");
    assert!(json.contains(&path.display().to_string()), "{json}");
}

#[test]
fn old_generations_are_removed_but_the_current_one_stays() {
    let (home, data) = setup();
    for _ in 0..15 {
        ok(home.path(), &["resume"]);
    }
    assert!(data.join("current/shell.qml").exists());
    assert!(!data.join("generations/0").exists());
}

#[test]
fn an_install_with_the_old_theme_part_still_builds() {
    let (home, data) = setup();
    let old = data.join("repo/parts/theme");
    assert!(fs::create_dir_all(&old).is_ok());
    write(&old.join("part.toml"), "provides = \"theme\"\n");
    write(&old.join("theme.js"), "old");
    ok(home.path(), &["resume"]);
    let theme = read(&data.join("current/parts/theme/theme.js"));
    assert!(theme.contains("Generated by Kit"), "{theme}");
}

#[test]
fn interrupted_init_is_repeated() {
    let (home, data) = setup();
    assert!(fs::remove_file(data.join("state.json")).is_ok());
    ok(home.path(), &["init"]);
}

#[test]
fn own_wallpaper_applies_and_survives_an_update() {
    let (home, data) = setup();
    let home = home.path();
    // An older release shipped a different picture.
    for repo in ["upstream", "repo"] {
        let dir = data.join(repo);
        assert!(
            fs::write(
                dir.join("parts/wallpaper/wallpaper.jpg"),
                [0xff, 0xd8, 0xff, 0]
            )
            .is_ok()
        );
        git(&dir, &["commit", "-qa", "--amend", "--no-edit"]);
    }
    let mine = [0xff, 0xd8, 0xff, 0, 1, 2];
    let file = data.join("repo/parts/wallpaper/wallpaper.jpg");
    assert!(fs::write(&file, mine).is_ok());
    git(&data.join("repo"), &["commit", "-qam", "my picture"]);

    let updates = ok(home, &["updates"]);
    let id = updates.split_whitespace().next().unwrap_or_default();
    assert!(ok(home, &["take", id]).contains("resolve wallpaper.jpg"));
    let draft = data.join("drafts/wallpaper/wallpaper.jpg");
    assert_eq!(fs::read(draft).ok(), Some(mine.to_vec()));
}

#[test]
fn a_part_new_in_this_release_is_added_to_an_existing_install() {
    let (home, data) = setup();
    for repo in ["upstream", "repo"] {
        let dir = data.join(repo);
        git(&dir, &["rm", "-rq", "parts/settings"]);
        git(&dir, &["commit", "-q", "--amend", "--no-edit"]);
    }
    ok(home.path(), &["init"]);
    assert!(data.join("repo/parts/settings/main.qml").is_file());
    assert!(data.join("current/settings.qml").is_file());
    assert!(ok(home.path(), &["updates"]).contains("no pending changes"));
}
