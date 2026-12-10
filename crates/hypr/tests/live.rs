//! Checks against a running Hyprland session: `cargo test -p hypr -- --ignored`.

use hypr::Hyprland;

#[test]
#[ignore = "needs a running Hyprland session"]
fn talks_to_running_hyprland() {
    let hypr = Hyprland::from_env().expect("Hyprland environment");
    assert!(!hypr.monitors().expect("monitors").is_empty());
    assert!(!hypr.clients().expect("clients").is_empty());
    hypr.cursor_pos().expect("cursor position");
    hypr.dispatch("hl.dsp.no_op()").expect("dispatch");
    hypr.eval("hl.bind(\"CTRL + ALT + SHIFT + F12\", hl.dsp.no_op())")
        .expect("bind");
    hypr.eval("hl.unbind(\"CTRL + ALT + SHIFT + F12\")")
        .expect("unbind");
}
