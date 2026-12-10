//! Request socket (`.socket.sock`) of Hyprland.

use crate::{Error, Result};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

/// Connection details of the running Hyprland instance.
#[derive(Debug, Clone)]
pub struct Hyprland {
    dir: PathBuf,
}

/// A window, as returned by `j/clients`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Client {
    pub address: String,
    pub class: String,
    pub at: [i32; 2],
    pub size: [i32; 2],
    pub monitor: i32,
    pub pid: i32,
    #[serde(default)]
    pub xwayland: bool,
    #[serde(default)]
    pub fullscreen: i32,
}

/// A monitor, as returned by `j/monitors`. Sizes are in physical pixels.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Monitor {
    pub id: i32,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale: f64,
}

/// Cursor position in global layout coordinates (`j/cursorpos`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct CursorPos {
    pub x: f64,
    pub y: f64,
}

impl Hyprland {
    /// Locates the instance from `XDG_RUNTIME_DIR` and `HYPRLAND_INSTANCE_SIGNATURE`.
    pub fn from_env() -> Result<Self> {
        let sig = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").ok_or(Error::NotHyprland)?;
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").ok_or(Error::NoRuntimeDir)?;
        Ok(Self {
            dir: PathBuf::from(runtime).join("hypr").join(sig),
        })
    }

    pub(crate) fn event_socket(&self) -> PathBuf {
        self.dir.join(".socket2.sock")
    }

    /// Sends a raw request and returns the reply.
    pub fn request(&self, command: &str) -> Result<String> {
        let mut stream = UnixStream::connect(self.dir.join(".socket.sock"))?;
        stream.write_all(command.as_bytes())?;
        let mut reply = String::new();
        stream.read_to_string(&mut reply)?;
        Ok(reply)
    }

    /// Sends a request whose expected reply is `ok`.
    fn request_ok(&self, command: &str) -> Result<()> {
        let reply = self.request(command)?;
        if reply.trim() == "ok" {
            Ok(())
        } else {
            Err(Error::Reply {
                command: command.to_owned(),
                reply,
            })
        }
    }

    /// Sends a `j/…` request and decodes its JSON reply.
    pub fn json<T: DeserializeOwned>(&self, command: &str) -> Result<T> {
        let command = format!("j/{command}");
        let reply = self.request(&command)?;
        serde_json::from_str(&reply).map_err(|source| Error::Json { command, source })
    }

    pub fn clients(&self) -> Result<Vec<Client>> {
        self.json("clients")
    }

    pub fn monitors(&self) -> Result<Vec<Monitor>> {
        self.json("monitors")
    }

    pub fn cursor_pos(&self) -> Result<CursorPos> {
        self.json("cursorpos")
    }

    /// Evaluates a Lua snippet in Hyprland's configuration (`hyprctl eval`).
    pub fn eval(&self, lua: &str) -> Result<()> {
        self.request_ok(&format!("eval {lua}"))
    }

    /// Runs a dispatcher (`hyprctl dispatch`), e.g. `hl.dsp.focus({ window = "…" })`.
    pub fn dispatch(&self, dispatcher: &str) -> Result<()> {
        self.request_ok(&format!("dispatch {dispatcher}"))
    }
}

/// Quotes `s` as a Lua string literal.
#[must_use]
pub fn lua_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lua_string_escapes() {
        assert_eq!(lua_string(r#"class:a"b\c"#), r#""class:a\"b\\c""#);
    }

    #[test]
    fn decodes_client() {
        let json = r#"[{"address":"0x5632335f7fe0","mapped":true,"class":"steam_app_238960",
            "at":[2572,38],"size":[2536,1390],"monitor":1,"pid":11898,"xwayland":true,"fullscreen":2}]"#;
        let clients: Vec<Client> = serde_json::from_str(json).unwrap();
        assert_eq!(clients[0].class, "steam_app_238960");
        assert_eq!(clients[0].size, [2536, 1390]);
    }
}
