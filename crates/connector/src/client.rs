use crate::studio;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub struct McpClient<R: Read, W: Write> {
    from: BufReader<R>,
    to: W,
    next: u64,
    meta: Option<Value>,
}

impl<R: Read, W: Write> McpClient<R, W> {
    pub fn connect(name: &str, from: R, to: W) -> Result<(Self, Value)> {
        let mut client = Self {
            from: BufReader::new(from),
            to,
            next: 1,
            meta: None,
        };
        let hello = client.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": name, "version": env!("CARGO_PKG_VERSION")}}),
        )?;
        client.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        Ok((client, hello))
    }

    /// Connects the way MCP 2026-07-28 does: no handshake, and `_meta` on every request.
    pub fn discover(name: &str, from: R, to: W) -> Result<(Self, Value)> {
        let mut client = Self {
            from: BufReader::new(from),
            to,
            next: 1,
            meta: Some(json!({
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientInfo": {"name": name, "version": env!("CARGO_PKG_VERSION")},
                "io.modelcontextprotocol/clientCapabilities": {},
            })),
        };
        let hello = client.request("server/discover", json!({}))?;
        Ok((client, hello))
    }

    pub fn send(&mut self, message: &Value) -> Result<()> {
        writeln!(self.to, "{message}")?;
        self.to.flush()?;
        Ok(())
    }

    pub fn receive(&mut self) -> Result<Value> {
        let mut line = String::new();
        if self.from.read_line(&mut line)? == 0 {
            bail!("connection closed");
        }
        Ok(serde_json::from_str(&line)?)
    }

    pub fn request(&mut self, method: &str, mut params: Value) -> Result<Value> {
        if let Some(meta) = &self.meta {
            params["_meta"] = meta.clone();
        }
        let id = self.next;
        self.next += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        loop {
            let reply = self.receive()?;
            if reply["id"] == id {
                if let Some(error) = reply.get("error") {
                    bail!("{error}");
                }
                return reply.get("result").cloned().context("no result");
            }
        }
    }

    pub fn call(&mut self, tool: &str, arguments: Value) -> Result<Value> {
        self.request("tools/call", json!({"name": tool, "arguments": arguments}))
    }
}

pub fn all_text(result: &Value) -> String {
    result["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|part| part["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

pub struct StudioClient {
    client: Option<McpClient<ChildStdout, ChildStdin>>,
    child: Child,
    studio_id: String,
}

impl StudioClient {
    pub fn open(custom: &[OsString]) -> Result<Self> {
        let mut child = studio::command(custom)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("could not start Studio's MCP server")?;
        let from = child.stdout.take().context("no output")?;
        let to = child.stdin.take().context("no input")?;
        let (mut client, _) = McpClient::connect("studio-connector", from, to)?;
        let deadline = Instant::now() + Duration::from_secs(20);
        let studio_id = loop {
            let text = all_text(&client.call("list_roblox_studios", json!({}))?);
            let list: Value = serde_json::from_str(&text).unwrap_or_default();
            match list["studios"].as_array().map(Vec::as_slice) {
                Some([one]) => break one["id"].as_str().context("no Studio id")?.to_string(),
                Some([_, _, ..]) => bail!("more than one Studio is open"),
                _ if Instant::now() > deadline => bail!("no Studio is open: {text}"),
                _ => thread::sleep(Duration::from_millis(500)),
            }
        };
        Ok(Self {
            client: Some(client),
            child,
            studio_id,
        })
    }

    pub fn call(&mut self, tool: &str, mut arguments: Value) -> Result<String> {
        arguments["studio_id"] = self.studio_id.clone().into();
        if arguments["datamodel_type"].is_null() {
            arguments["datamodel_type"] = "Edit".into();
        }
        let client = self.client.as_mut().context("closed")?;
        let result = client.call(tool, arguments)?;
        let text = all_text(&result);
        if result["isError"] == true {
            bail!("{tool}: {text}");
        }
        Ok(text)
    }
}

impl Drop for StudioClient {
    fn drop(&mut self) {
        self.client = None;
        studio::stop(&mut self.child);
    }
}
