//! Spike R1/R2: hyprland global shortcuts + IPC latency.
mod protocol;

use protocol::global_shortcuts::{
    hyprland_global_shortcut_v1::{self, HyprlandGlobalShortcutV1},
    hyprland_global_shortcuts_manager_v1::HyprlandGlobalShortcutsManagerV1,
};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Instant;
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry,
};

struct State {
    start: Instant,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<HyprlandGlobalShortcutsManagerV1, ()> for State {
    fn event(_: &mut Self, _: &HyprlandGlobalShortcutsManagerV1, _: <HyprlandGlobalShortcutsManagerV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<HyprlandGlobalShortcutV1, &'static str> for State {
    fn event(s: &mut Self, _: &HyprlandGlobalShortcutV1, ev: hyprland_global_shortcut_v1::Event, id: &&'static str, _: &Connection, _: &QueueHandle<Self>) {
        println!("[{:>6} ms] {id}: {ev:?}", s.start.elapsed().as_millis());
        if *id == "price-check" && matches!(ev, hyprland_global_shortcut_v1::Event::Pressed { .. }) {
            copy_item();
        }
    }
}

const GAME: &str = "class:steam_app_238960";

fn clipboard() -> String {
    std::process::Command::new("wl-paste").args(["-n", "-t", "text"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

fn copy_item() {
    let before = clipboard();
    let t = Instant::now();
    let r = ipc(&format!("dispatch hl.dsp.send_shortcut({{ mods = \"CTRL\", key = \"C\", window = \"{GAME}\" }})"));
    println!("  send_shortcut -> {r} ({:.1} ms)", t.elapsed().as_secs_f64() * 1000.0);
    while t.elapsed().as_millis() < 500 {
        let now = clipboard();
        if now != before && !now.is_empty() {
            println!("  clipboard changed after {:.0} ms:\n----\n{now}\n----", t.elapsed().as_secs_f64() * 1000.0);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    println!("  clipboard did NOT change within 500 ms");
}

fn ipc(cmd: &str) -> String {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap();
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").unwrap();
    let mut s = UnixStream::connect(format!("{dir}/hypr/{sig}/.socket.sock")).unwrap();
    s.write_all(cmd.as_bytes()).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

fn main() {
    // R2: cursorpos latency over the raw IPC socket.
    let n = 500;
    let t = Instant::now();
    for _ in 0..n {
        let _ = ipc("j/cursorpos");
    }
    println!("cursorpos: {:.3} ms/call over {n} calls; sample {}", t.elapsed().as_secs_f64() * 1000.0 / f64::from(n), ipc("j/cursorpos").replace('\n', ""));

    // R1: register global shortcuts.
    let conn = Connection::connect_to_env().unwrap();
    let (globals, mut queue) = registry_queue_init::<State>(&conn).unwrap();
    let qh = queue.handle();
    let mgr: HyprlandGlobalShortcutsManagerV1 = globals.bind(&qh, 1..=1, ()).expect("hyprland_global_shortcuts_manager_v1 missing");
    for id in ["price-check", "hold-released"] {
        mgr.register_shortcut(id.into(), "rust-poe-trade-spike".into(), format!("spike {id}"), String::new(), &qh, id);
    }
    let mut state = State { start: Instant::now() };
    queue.roundtrip(&mut state).unwrap();
    println!("bind: {}", ipc("eval hl.bind(\"CTRL + D\", hl.dsp.global(\"rust-poe-trade-spike:price-check\"))"));
    std::thread::spawn(|| {
        let mut l = String::new();
        let _ = std::io::stdin().read_line(&mut l);
        println!("unbind: {}", ipc("eval hl.unbind(\"CTRL + D\")"));
        std::process::exit(0);
    });
    println!("registered. In PoE, hover an item and press Ctrl + D. Press Enter here to quit.");
    loop {
        queue.blocking_dispatch(&mut state).unwrap();
    }
}
