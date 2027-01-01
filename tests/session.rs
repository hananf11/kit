//! What a real session is started with. It must never be the demo's.

use std::process::Command;

fn printed() -> String {
    let out = Command::new("bash")
        .arg("scripts/session")
        .arg("--print")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("HOME", "/tmp/kit-session-test-home")
        .env_remove("XDG_DATA_HOME")
        .env_remove("KIT_LOCK_AUTH")
        .output()
        .unwrap_or_else(|err| panic!("could not run scripts/session: {err}"));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn a_real_session_never_uses_the_demo_password() {
    let text = printed();
    assert!(!text.contains("demo-auth"), "{text}");
    assert!(!text.contains("KIT_LOCK_AUTH="), "{text}");
    assert!(!text.contains("KIT_LOCK_AUTH_WRAPPER"), "{text}");
}

#[test]
fn a_real_session_checks_the_password_with_pam() {
    let text = printed();
    assert!(text.contains("KIT_LOCK_SERVICE=swaylock"), "{text}");
    assert!(text.contains("lock-client.sh"), "{text}");
}

#[test]
fn a_real_session_uses_the_users_own_folders_not_the_trial_ones() {
    let text = printed();
    assert!(
        text.contains("/tmp/kit-session-test-home/.local/share"),
        "{text}"
    );
    assert!(!text.contains("target/try"), "{text}");
}

#[test]
fn a_session_will_not_start_where_no_password_could_unlock_the_screen() {
    let out = Command::new("bash")
        .arg("scripts/session")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("HOME", "/tmp/kit-session-test-home")
        .env("KIT_PAM_DIR", "/nonexistent")
        .env("KIT_SESSION_SKIP_BUILD", "1")
        .output()
        .unwrap_or_else(|err| panic!("could not run scripts/session: {err}"));
    assert!(!out.status.success());
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("no PAM service"), "{said}");
    assert!(said.contains("dnf install swaylock"), "{said}");
}
