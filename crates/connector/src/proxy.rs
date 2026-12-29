use crate::client::all_text;
use crate::link::Link;
use crate::policy::{self, Refusal};
use crate::room::{Message, RoomStore, after};
use crate::scan::{PLACE_CODE, open_place};
use crate::{briefing, studio, tools};
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

const INSTRUCTIONS: &str = "Studio Connector sits between you and Roblox Studio because other \
agents and people work on this same game. Call get_briefing first: it says what the game is, what \
your task is and how the pieces connect. Then take your task with start_task and build only inside \
its area. Edits outside it, or in parts someone else has claimed, are refused: leave those alone. \
Teammates post updates about shared pieces. Read them with team_updates when an edit is held, and \
build to what they say, even when a script doesn't show the change yet.";

const PROTOCOL_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const RENEW_EVERY: Duration = Duration::from_secs(30);
const LOOK_EVERY: Duration = Duration::from_millis(500);
const LONGEST_WAIT: Duration = Duration::from_secs(45);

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
    Create { path: String, class: String },
    Place(Value),
}

struct Waiting {
    id: Value,
    tool: String,
    deadline: Instant,
}

struct Proxy<W: Write> {
    agent: String,
    room: RoomStore,
    to_agent: W,
    to_studio: Option<ChildStdin>,
    pending: HashMap<String, (Value, Pending)>,
    waiting: Vec<Waiting>,
    probes: u64,
    typed_results: bool,
    briefed: bool,
    renewed: Option<Instant>,
}

pub fn run<R, W>(
    agent: &str,
    room: RoomStore,
    from_agent: R,
    to_agent: W,
    mut command: Command,
) -> Result<()>
where
    R: Read + Send + 'static,
    W: Write,
{
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .with_context(|| format!("could not start Studio's MCP server ({command:?})"))?;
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
        waiting: Vec::new(),
        probes: 0,
        typed_results: false,
        briefed: false,
        renewed: None,
    };
    let mut result = Ok(());
    loop {
        proxy.renew();
        let pause = if proxy.waiting.is_empty() {
            RENEW_EVERY
        } else {
            LOOK_EVERY
        };
        let event = match events.recv_timeout(pause) {
            Ok(event) => event,
            Err(RecvTimeoutError::Timeout) => {
                result = proxy.answer_waiting();
                if result.is_err() {
                    break;
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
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
    studio::stop(&mut child);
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
        self.typed_results |= message["params"]["_meta"].get(PROTOCOL_VERSION).is_some();
        let kind = match message.get("method").and_then(Value::as_str) {
            Some("initialize" | "server/discover") => Some(Pending::Initialize),
            Some("tools/list") => Some(Pending::ListTools),
            Some("tools/call") => {
                let params = &message["params"];
                let tool = params["name"].as_str().unwrap_or("").to_string();
                if tools::is_ours(&tool) {
                    return id.map_or(Ok(()), |id| {
                        self.answer_ours(id, &tool, &params["arguments"])
                    });
                }
                if self.room.place().is_some() && policy::needs_place(&tool) {
                    return self.ask_place(message);
                }
                return self.call_tool(message);
            }
            Some("notifications/cancelled") => {
                let cancelled = &message["params"]["requestId"];
                self.pending.retain(|_, (_, kind)| {
                    !matches!(kind, Pending::Place(parked) if parked["id"] == *cancelled)
                });
                None
            }
            _ => None,
        };
        self.pass_on(id, kind, &message)
    }

    /// Asks Studio which place is open, and keeps the call back until the answer is there.
    fn ask_place(&mut self, message: Value) -> Result<()> {
        self.probes += 1;
        let id = Value::from(format!("studio-connector-place-{}", self.probes));
        let given = &message["params"]["arguments"];
        let mut arguments = json!({
            "code": PLACE_CODE,
            "datamodel_type": given["datamodel_type"].as_str().unwrap_or("Edit"),
        });
        if let Some(studio) = given.get("studio_id") {
            arguments["studio_id"] = studio.clone();
        }
        let mut probe = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": "execute_luau", "arguments": arguments}});
        // Since MCP 2026-07-28 every request says which version it speaks.
        if let Some(mut meta) = message["params"].get("_meta").cloned() {
            if let Some(meta) = meta.as_object_mut() {
                meta.remove("progressToken");
            }
            probe["params"]["_meta"] = meta;
        }
        self.pass_on(Some(id), Some(Pending::Place(message)), &probe)
    }

    fn on_place(&mut self, message: Value, answer: &Value) -> Result<()> {
        let said = match answer["error"]["message"].as_str() {
            Some(error) => error.to_string(),
            None => all_text(&answer["result"]),
        };
        let open = open_place(&said);
        let Some(wanted) = self.room.place() else {
            return self.call_tool(message);
        };
        if open.as_ref().is_some_and(|open| open.id == wanted.id) {
            return self.call_tool(message);
        }
        let (refusal, outcome) = match open {
            Some(open) => (policy::wrong_place(wanted, &open), "another place"),
            None => (policy::unknown_place(&said), "place not known"),
        };
        let tool = message["params"]["name"].as_str().unwrap_or("").to_string();
        self.log(&tool, "refused", outcome);
        match message.get("id") {
            Some(id) => self.refuse(id.clone(), refusal),
            None => Ok(()),
        }
    }

    fn call_tool(&mut self, message: Value) -> Result<()> {
        let id = message.get("id").filter(|id| !id.is_null()).cloned();
        let params = &message["params"];
        let tool = params["name"].as_str().unwrap_or("").to_string();
        if let Some((outcome, refusal)) = self.check(&tool, &params["arguments"]) {
            self.log(&tool, outcome, &refusal.target);
            return match id {
                Some(id) => self.refuse(id, refusal),
                None => Ok(()),
            };
        }
        let word = |key: &str| params["arguments"][key].as_str().unwrap_or("").to_string();
        let (path, class) = (word("file_path"), word("className"));
        self.log(&tool, "passed", &path);
        let kind = if tool == "multi_edit" && !class.is_empty() {
            Pending::Create { path, class }
        } else {
            Pending::CallTool
        };
        self.pass_on(id, Some(kind), &message)
    }

    fn pass_on(&mut self, id: Option<Value>, kind: Option<Pending>, message: &Value) -> Result<()> {
        if let (Some(id), Some(kind)) = (id, kind) {
            self.pending.insert(id.to_string(), (id, kind));
        }
        let studio = self.to_studio.as_mut().context("Studio is closed")?;
        if write_line(studio, message).is_err() {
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
            Err(error) if self.room.link().is_some() => {
                return Some(("held", policy::unreachable(&error)));
            }
            Err(error) => return Some(("refused", policy::unreadable(&error))),
        };
        if let Some(stop) = policy::before(tool, self.briefed, &room) {
            return Some(stop);
        }
        if let Some(refusal) = policy::check(tool, arguments, &self.agent, &room.live_claims()) {
            return Some(("refused", refusal));
        }
        if !after(&room, &room.read, &self.agent).is_empty() {
            return Some(("held", policy::unread()));
        }
        policy::check_area(tool, arguments, &self.agent, &room)
    }

    fn renew(&mut self) {
        if self.room.link().is_some_and(Link::was_away) {
            self.briefed = false;
        }
        if self
            .renewed
            .is_some_and(|last| last.elapsed() < RENEW_EVERY)
        {
            return;
        }
        self.renewed = Some(Instant::now());
        if let Err(error) = self.room.renew(&self.agent) {
            eprintln!("studio-connector: could not renew claims: {error:#}");
        }
    }

    fn answer_ours(&mut self, id: Value, tool: &str, arguments: &Value) -> Result<()> {
        if matches!(tool, tools::WAIT | tools::WAIT_YES) {
            self.waiting.push(Waiting {
                id,
                tool: tool.to_string(),
                deadline: Instant::now() + LONGEST_WAIT,
            });
            return self.answer_waiting();
        }
        let answer = tools::answer(&self.room, &self.agent, tool, arguments);
        self.briefed |= tool == tools::GET_BRIEFING && answer.is_ok();
        self.finish_ours(id, tool, answer, &detail(tool, arguments))
    }

    fn answer_waiting(&mut self) -> Result<()> {
        for wait in std::mem::take(&mut self.waiting) {
            let offline = self.room.link().is_some_and(|link| !link.is_online());
            let checked = if offline {
                Ok(None)
            } else {
                tools::check_wait(&self.room, &self.agent, &wait.tool)
            };
            let answer = match checked {
                Ok(Some(text)) => Ok(text),
                Ok(None) if Instant::now() < wait.deadline => {
                    self.waiting.push(wait);
                    continue;
                }
                Ok(None) => tools::still_waiting(&self.room, &self.agent, &wait.tool),
                Err(error) => Err(error),
            };
            self.finish_ours(wait.id, &wait.tool, answer, "")?;
        }
        Ok(())
    }

    fn finish_ours(
        &mut self,
        id: Value,
        tool: &str,
        answer: Result<String>,
        detail: &str,
    ) -> Result<()> {
        let failed = answer.is_err();
        self.log(tool, if failed { "failed" } else { "done" }, detail);
        let text = answer.unwrap_or_else(|error| format!("Not done: {error:#}."));
        let result = json!({"content": [{"type": "text", "text": text}], "isError": failed});
        self.answer_agent(id, result)
    }

    fn refuse(&mut self, id: Value, refusal: Refusal) -> Result<()> {
        let mut result = json!({
            "content": [{"type": "text", "text": refusal.reason}],
            "isError": true,
        });
        self.add_messages(&mut result);
        self.answer_agent(id, result)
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
        if let Some((_, Pending::Place(parked))) = kind {
            return self.on_place(parked, &message);
        }
        if let (Some((_, kind)), Some(result)) = (kind, message.get_mut("result")) {
            match kind {
                Pending::Place(_) => {}
                Pending::Initialize => add_instructions(result),
                Pending::ListTools => adjust_tools(result),
                Pending::CallTool => self.add_messages(result),
                Pending::Create { path, class } => {
                    if result["isError"] != true {
                        self.note_on_map(&path, &class);
                    }
                    self.add_messages(result);
                }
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

    fn note_on_map(&self, path: &str, class: &str) {
        if let Err(error) = self.room.note_on_map(&self.agent, path, class) {
            eprintln!("studio-connector: could not update the map: {error:#}");
        }
    }

    fn fail_pending(&mut self) -> Result<()> {
        let waiting: Vec<_> = self
            .pending
            .drain()
            .filter_map(|(_, (id, kind))| match kind {
                Pending::Place(parked) => parked.get("id").cloned(),
                _ => Some(id),
            })
            .collect();
        waiting.into_iter().try_for_each(|id| {
            self.send_agent(&json!({
                "jsonrpc": "2.0", "id": id,
                "error": {"code": -32000, "message": "Roblox Studio's MCP server stopped. Check that Studio is open."},
            }))
        })
    }

    fn answer_agent(&mut self, id: Value, mut result: Value) -> Result<()> {
        if self.typed_results {
            result["resultType"] = "complete".into();
        }
        self.send_agent(&json!({"jsonrpc": "2.0", "id": id, "result": result}))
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
    if let Some(all) = result.get_mut("tools").and_then(Value::as_array_mut) {
        for tool in all.iter_mut().filter_map(Value::as_object_mut) {
            tool.remove("outputSchema");
        }
        if last_page {
            all.extend(tools::list());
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
    content.push(json!({"type": "text", "text": briefing::updates(messages)}));
}

fn detail(tool: &str, arguments: &Value) -> String {
    let word = |key: &str| arguments[key].as_str().unwrap_or("");
    match tool {
        "start_task" => format!("{}: {}", word("task"), word("in_your_own_words")),
        "publish_contract" => word("name").to_string(),
        "claim" | "release" => word("path").to_string(),
        "message" => word("text").to_string(),
        "save_progress" => word("note").to_string(),
        "finish_task" => word("proof").to_string(),
        _ => String::new(),
    }
}
