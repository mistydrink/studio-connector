use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};

pub struct FakeAgent<R: Read, W: Write> {
    from: BufReader<R>,
    to: W,
    next: u64,
}

impl<R: Read, W: Write> FakeAgent<R, W> {
    pub fn connect(from: R, to: W) -> Result<(Self, Value)> {
        let mut agent = Self {
            from: BufReader::new(from),
            to,
            next: 1,
        };
        let hello = agent.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "fake-agent", "version": "0"}}),
        )?;
        agent.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        Ok((agent, hello))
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

    pub fn request(&mut self, method: &str, params: Value) -> Result<Value> {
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
