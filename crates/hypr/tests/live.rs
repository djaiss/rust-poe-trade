//! Checks against a running Hyprland session: `cargo test -p hypr -- --ignored`.

use hypr::Hyprland;

#[test]
#[ignore = "needs a running Hyprland session"]
fn talks_to_running_hyprland() {
    let hypr = Hyprland::from_env().expect("Hyprland environment");
    assert_ne!(hypr.monitors().expect("monitors").len(), 0);
    assert_ne!(hypr.clients().expect("clients").len(), 0);
    hypr.cursor_pos().expect("cursor position");
    hypr.dispatch("hl.dsp.no_op()").expect("dispatch");
    hypr.eval("hl.bind(\"CTRL + ALT + SHIFT + F12\", hl.dsp.no_op())")
        .expect("bind");
    hypr.eval("hl.unbind(\"CTRL + ALT + SHIFT + F12\")")
        .expect("unbind");
}

#[test]
#[ignore = "needs a running Hyprland session"]
fn finds_instance_without_signature() {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").expect("XDG_RUNTIME_DIR");
    let hypr = hypr::Hyprland::find_instance(&std::path::Path::new(&runtime).join("hypr"))
        .expect("instance found");
    assert_ne!(hypr.monitors().expect("monitors").len(), 0);
}
