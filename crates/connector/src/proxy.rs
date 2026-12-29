use crate::policy::{self, Refusal};
use crate::room::{Message, RoomStore};
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

const INSTRUCTIONS: &str = "Studio Connector sits between you and Roblox Studio because other \
agents and people work on this same game. It refuses edits to parts someone else has claimed: leave \
those alone and work on something else. Teammates post updates about shared pieces. Read them with \
team_updates before you edit, and build to what they say, even when a script doesn't show the change \
yet.";

const UPDATE_NOTE: &str = "Teammates announce changes before their scripts show them, so where this \
says how a shared piece works and a script you read says otherwise, build to this. It doesn't give \
you new jobs.";

const UPDATES_TOOL: &str = "team_updates";

enum Event {
    FromAgent(String),
    AgentClosed,
    FromStudio(String),
    StudioClosed,
}

enum Pending {
    Initialize,
    ListTools,
    CallTool,
}

struct Proxy<W: Write> {
    agent: String,
    room: RoomStore,
    to_agent: W,
    to_studio: Option<ChildStdin>,
    pending: HashMap<String, (Value, Pending)>,
}

pub fn run<R, W>(
    agent: &str,
    room: RoomStore,
    from_agent: R,
    to_agent: W,
    mut studio: Command,
) -> Result<()>
where
    R: Read + Send + 'static,
    W: Write,
{
    let mut child = studio
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .with_context(|| format!("could not start Studio's MCP server ({studio:?})"))?;
    let (sender, events) = channel();
    forward(
        from_agent,
        sender.clone(),
        Event::FromAgent,
        Event::AgentClosed,
    );
    let studio_out = child.stdout.take().context("Studio has no output")?;
    forward(studio_out, sender, Event::FromStudio, Event::StudioClosed);

    let mut proxy = Proxy {
        agent: agent.to_string(),
        room,
        to_agent,
        to_studio: child.stdin.take(),
        pending: HashMap::new(),
    };
    let mut result = Ok(());
    for event in events {
        result = match event {
            Event::FromAgent(line) => proxy.on_agent_line(&line),
            Event::FromStudio(line) => proxy.on_studio_line(&line),
            Event::StudioClosed => {
                let _ = proxy.fail_pending();
                Err(anyhow::anyhow!("Studio's MCP server stopped"))
            }
            Event::AgentClosed => break,
        };
        if result.is_err() {
            break;
        }
    }
    proxy.to_studio = None;
    stop(&mut child);
    result
}

fn forward(
    source: impl Read + Send + 'static,
    sender: Sender<Event>,
    wrap: fn(String) -> Event,
    closed: Event,
) {
    thread::spawn(move || {
        let mut reader = BufReader::new(source);
        let mut line = Vec::new();
        while matches!(reader.read_until(b'\n', &mut line), Ok(count) if count > 0) {
            let text = String::from_utf8_lossy(&line).trim().to_string();
            line.clear();
            if !text.is_empty() && sender.send(wrap(text)).is_err() {
                return;
            }
        }
        let _ = sender.send(closed);
    });
}

fn stop(child: &mut Child) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
}

impl<W: Write> Proxy<W> {
    fn on_agent_line(&mut self, line: &str) -> Result<()> {
        match serde_json::from_str(line) {
            Ok(Value::Array(batch)) => batch.into_iter().try_for_each(|one| self.request(one)),
            Ok(message) => self.request(message),
            Err(_) => self.send_agent(&json!({
                "jsonrpc": "2.0", "id": null,
                "error": {"code": -32700, "message": "Parse error"},
            })),
        }
    }

    fn request(&mut self, message: Value) -> Result<()> {
        let id = message.get("id").filter(|id| !id.is_null()).cloned();
        let kind = match message.get("method").and_then(Value::as_str) {
            Some("initialize") => Some(Pending::Initialize),
            Some("tools/list") => Some(Pending::ListTools),
            Some("tools/call") => {
                let params = &message["params"];
                let tool = params["name"].as_str().unwrap_or("").to_string();
                if tool == UPDATES_TOOL {
                    return id.map_or(Ok(()), |id| self.answer_updates(id));
                }
                if let Some((outcome, refusal)) = self.check(&tool, &params["arguments"]) {
                    self.log(&tool, outcome, &refusal.target);
                    return match id {
                        Some(id) => self.refuse(id, refusal),
                        None => Ok(()),
                    };
                }
                self.log(
                    &tool,
                    "passed",
                    params["arguments"]["file_path"].as_str().unwrap_or(""),
                );
                Some(Pending::CallTool)
            }
            _ => None,
        };
        if let (Some(id), Some(kind)) = (id, kind) {
            self.pending.insert(id.to_string(), (id, kind));
        }
        let studio = self.to_studio.as_mut().context("Studio is closed")?;
        if write_line(studio, &message).is_err() {
            eprintln!("studio-connector: Studio's MCP server is not accepting calls");
        }
        Ok(())
    }

    fn check(&self, tool: &str, arguments: &Value) -> Option<(&'static str, Refusal)> {
        if !policy::changes_place(tool, arguments) {
            return None;
        }
        let room = match self.room.read() {
            Ok(room) => room,
            Err(error) => return Some(("refused", policy::unreadable(&error))),
        };
        if let Some(refusal) = policy::check(tool, arguments, &self.agent, &room.claims) {
            return Some(("refused", refusal));
        }
        match self.room.has_unread(&self.agent) {
            Ok(false) => None,
            Ok(true) => Some(("held", policy::unread())),
            Err(error) => Some(("refused", policy::unreadable(&error))),
        }
    }

    fn answer_updates(&mut self, id: Value) -> Result<()> {
        let result = match self.room.open_updates(&self.agent) {
            Ok(messages) => {
                self.log(UPDATES_TOOL, "read", &messages.len().to_string());
                let text = if messages.is_empty() {
                    "No team updates.".to_string()
                } else {
                    updates_text(&messages)
                };
                json!({"content": [{"type": "text", "text": text}], "isError": false})
            }
            Err(error) => json!({
                "content": [{"type": "text", "text": policy::unreadable(&error).reason}],
                "isError": true,
            }),
        };
        self.send_agent(&json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    fn refuse(&mut self, id: Value, refusal: Refusal) -> Result<()> {
        let mut result = json!({
            "content": [{"type": "text", "text": refusal.reason}],
            "isError": true,
        });
        self.add_messages(&mut result);
        self.send_agent(&json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    fn on_studio_line(&mut self, line: &str) -> Result<()> {
        match serde_json::from_str(line) {
            Ok(Value::Array(batch)) => batch.into_iter().try_for_each(|one| self.response(one)),
            Ok(message) => self.response(message),
            Err(_) => {
                eprintln!("studio-connector: skipped a line from Studio that is not JSON");
                Ok(())
            }
        }
    }

    fn response(&mut self, mut message: Value) -> Result<()> {
        let answers = message.get("method").is_none();
        let id = message.get("id").filter(|_| answers).map(Value::to_string);
        let kind = id.and_then(|id| self.pending.remove(&id));
        if let (Some((_, kind)), Some(result)) = (kind, message.get_mut("result")) {
            match kind {
                Pending::Initialize => add_instructions(result),
                Pending::ListTools => adjust_tools(result),
                Pending::CallTool => self.add_messages(result),
            }
        }
        self.send_agent(&message)
    }

    fn add_messages(&self, result: &mut Value) {
        match self.room.take_messages(&self.agent) {
            Ok(messages) if !messages.is_empty() => {
                attach(result, &messages);
                self.log("message", "delivered", &messages.len().to_string());
            }
            Ok(_) => {}
            Err(error) => eprintln!("studio-connector: could not read messages: {error:#}"),
        }
    }

    fn fail_pending(&mut self) -> Result<()> {
        let waiting: Vec<_> = self.pending.drain().map(|(_, (id, _))| id).collect();
        waiting.into_iter().try_for_each(|id| {
            self.send_agent(&json!({
                "jsonrpc": "2.0", "id": id,
                "error": {"code": -32000, "message": "Roblox Studio's MCP server stopped. Check that Studio is open."},
            }))
        })
    }

    fn send_agent(&mut self, message: &Value) -> Result<()> {
        write_line(&mut self.to_agent, message).context("the agent closed the connection")
    }

    fn log(&self, tool: &str, outcome: &str, detail: &str) {
        if let Err(error) = self.room.log(&self.agent, tool, outcome, detail) {
            eprintln!("studio-connector: could not write the activity log: {error:#}");
        }
    }
}

fn write_line(target: &mut impl Write, message: &Value) -> std::io::Result<()> {
    let mut line = message.to_string();
    line.push('\n');
    target.write_all(line.as_bytes())?;
    target.flush()
}

fn add_instructions(result: &mut Value) {
    let text = match result.get("instructions").and_then(Value::as_str) {
        Some(existing) => format!("{INSTRUCTIONS}\n\n{existing}"),
        None => INSTRUCTIONS.to_string(),
    };
    if let Some(result) = result.as_object_mut() {
        result.insert("instructions".into(), text.into());
    }
}

fn adjust_tools(result: &mut Value) {
    let last_page = result.get("nextCursor").is_none_or(Value::is_null);
    if let Some(tools) = result.get_mut("tools").and_then(Value::as_array_mut) {
        for tool in tools.iter_mut().filter_map(Value::as_object_mut) {
            tool.remove("outputSchema");
        }
        if last_page {
            tools.push(json!({
                "name": UPDATES_TOOL,
                "description": "Reads the updates your team posted about shared pieces of this game, such as how a remote or module must be called. Call it before your first edit, and again when an edit is held.",
                "inputSchema": {"type": "object", "properties": {}},
                "annotations": {"readOnlyHint": true},
            }));
        }
    }
}

fn attach(result: &mut Value, messages: &[Message]) {
    let Some(result) = result.as_object_mut() else {
        return;
    };
    let structured = result.remove("structuredContent");
    let content = result.entry("content").or_insert_with(|| json!([]));
    let Some(content) = content.as_array_mut() else {
        return;
    };
    if let (true, Some(structured)) = (content.is_empty(), structured) {
        content.push(json!({"type": "text", "text": structured.to_string()}));
    }
    content.push(json!({"type": "text", "text": updates_text(messages)}));
}

fn updates_text(messages: &[Message]) -> String {
    let lines: Vec<_> = messages
        .iter()
        .map(|message| format!("- From {}: {}", message.from, message.text))
        .collect();
    format!(
        "Team update from Studio Connector:\n{}\n{UPDATE_NOTE}",
        lines.join("\n")
    )
}
