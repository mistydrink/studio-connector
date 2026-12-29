use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use std::fs;
use std::io::{BufRead, Write};
use std::path::PathBuf;

struct Studio {
    file: PathBuf,
    place: u64,
    scripts: Map<String, Value>,
}

fn main() -> Result<()> {
    let file = PathBuf::from(
        std::env::args()
            .nth(1)
            .context("usage: fake-studio <scripts.json> [place id]")?,
    );
    let place = std::env::args().nth(2).map_or(Ok(0), |id| id.parse())?;
    let mut studio = Studio {
        file,
        place,
        scripts: Map::new(),
    };
    let mut out = std::io::stdout();
    let mut handshake = false;
    for line in std::io::stdin().lock().lines() {
        let message: Value = serde_json::from_str(&line?)?;
        let Some(id) = message.get("id") else {
            continue;
        };
        let method = message["method"].as_str();
        handshake |= method == Some("initialize");
        let version = &message["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"];
        let reply = match method {
            _ if !handshake && version.is_null() => json!({"error": {"code": -32602,
                "message": "request _meta is missing or has malformed required fields"}}),
            Some("server/discover") => json!({"result": {
                "supportedVersions": ["2026-07-28"],
                "capabilities": {"tools": {}},
                "instructions": "Fake Studio",
                "resultType": "complete",
            }}),
            Some("initialize") => json!({"result": {
                "protocolVersion": message["params"]["protocolVersion"],
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "Roblox_Studio", "version": "0"},
                "instructions": "Fake Studio",
            }}),
            Some("ping") => json!({"result": {}}),
            Some("tools/list") => json!({"result": {"tools": tools()}}),
            Some("tools/call") => {
                let params = &message["params"];
                match params["name"].as_str() {
                    Some("crash") => return Ok(()),
                    name => match studio.call(name.unwrap_or(""), &params["arguments"]) {
                        Ok(text) => {
                            json!({"result": {"content": [{"type": "text", "text": text}], "structuredContent": {"text": text}, "isError": false}})
                        }
                        Err(error) => {
                            json!({"result": {"content": [{"type": "text", "text": error.to_string()}], "isError": true}})
                        }
                    },
                }
            }
            _ => json!({"error": {"code": -32601, "message": "Method not found"}}),
        };
        let mut full = json!({"jsonrpc": "2.0", "id": id});
        full.as_object_mut()
            .unwrap()
            .extend(reply.as_object().unwrap().clone());
        writeln!(out, "{full}")?;
        out.flush()?;
    }
    Ok(())
}

impl Studio {
    fn call(&mut self, tool: &str, arguments: &Value) -> Result<String> {
        let lock = fs::File::create(self.file.with_extension("lock"))?;
        lock.lock()?;
        self.scripts = serde_json::from_str(&fs::read_to_string(&self.file)?)?;
        let text = |key: &str| arguments[key].as_str().unwrap_or("").to_string();
        let path = |key: &str| text(key).trim_start_matches("game.").to_string();
        match tool {
            "list_roblox_studios" => Ok(
                json!({"studios": [{"id": "fake", "name": "Shop game", "mode": "Edit"}]})
                    .to_string(),
            ),
            "get_studio_state" => Ok(json!({"mode": "Edit", "available": ["Edit"]}).to_string()),
            "search_game_tree" | "script_search" => {
                let rows: Vec<_> = self
                    .scripts
                    .keys()
                    .map(|key| json!({"fullPath": key, "className": "Script"}))
                    .collect();
                Ok(json!(rows).to_string())
            }
            "script_read" => Ok(self
                .source(&path("target_file"))?
                .lines()
                .enumerate()
                .map(|(row, line)| format!("{}→{line}", row + 1))
                .collect::<Vec<_>>()
                .join("\n")),
            "script_grep" => {
                let query = text("query");
                let rows: Vec<_> = self
                    .scripts
                    .iter()
                    .filter(|(_, source)| {
                        source
                            .as_str()
                            .is_some_and(|source| source.contains(&query))
                    })
                    .map(|(key, _)| key.clone())
                    .collect();
                Ok(rows.join("\n"))
            }
            "multi_edit" => {
                let target = path("file_path");
                let mut source = match self.source(&target) {
                    Ok(source) => source,
                    Err(_) if arguments["className"].is_string() => String::new(),
                    Err(error) => return Err(error),
                };
                for edit in arguments["edits"].as_array().context("edits are missing")? {
                    let old = edit["old_string"].as_str().unwrap_or("");
                    let new = edit["new_string"].as_str().unwrap_or("");
                    if old.is_empty() && source.is_empty() {
                        source = new.to_string();
                    } else if !old.is_empty() && source.contains(old) {
                        source = source.replacen(old, new, 1);
                    } else {
                        bail!("old_string was not found in {target}");
                    }
                }
                self.scripts.insert(target.clone(), source.into());
                fs::write(&self.file, serde_json::to_vec_pretty(&self.scripts)?)?;
                Ok(format!("Edited {target}"))
            }
            "execute_luau" if text("code").contains("studio-connector scan") => {
                let rows: Vec<_> = self
                    .scripts
                    .keys()
                    .map(|key| format!("Script|{key}"))
                    .collect();
                Ok(format!("MAP~~{}~~END", rows.join("~~")))
            }
            "execute_luau" if text("code").contains("studio-connector place") => {
                Ok(format!("PLACE~~{}~~Shop game~~END", self.place))
            }
            "execute_luau" => Ok("nil".into()),
            _ => bail!("Unknown tool {tool}"),
        }
    }

    fn source(&self, path: &str) -> Result<String> {
        self.scripts
            .get(path)
            .and_then(Value::as_str)
            .map(str::to_string)
            .with_context(|| format!("No script at {path}"))
    }
}

fn tools() -> Value {
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({
            "name": name, "description": description,
            "inputSchema": {"type": "object", "properties": properties, "required": required},
            "outputSchema": {"type": "object", "properties": {"text": {"type": "string"}}},
        })
    };
    let word = json!({"type": "string"});
    let model = json!({"type": "string", "enum": ["Edit", "Client", "Server"]});
    json!([
        tool(
            "list_roblox_studios",
            "Lists the open Roblox Studio instances. Call this first to get a studio_id.",
            json!({}),
            &[]
        ),
        tool(
            "get_studio_state",
            "Gets the play state of a Studio.",
            json!({"studio_id": word}),
            &["studio_id"]
        ),
        tool(
            "search_game_tree",
            "Lists the instances in the game.",
            json!({"studio_id": word, "datamodel_type": model, "path": word}),
            &["studio_id", "datamodel_type"]
        ),
        tool(
            "script_search",
            "Finds scripts by name.",
            json!({"studio_id": word, "datamodel_type": model, "keywords": word}),
            &["studio_id", "datamodel_type", "keywords"]
        ),
        tool(
            "script_grep",
            "Finds scripts that contain a string.",
            json!({"studio_id": word, "datamodel_type": model, "query": word}),
            &["studio_id", "datamodel_type", "query"]
        ),
        tool(
            "script_read",
            "Reads a script by its full dot path.",
            json!({"studio_id": word, "datamodel_type": model, "target_file": word}),
            &["studio_id", "datamodel_type", "target_file"]
        ),
        tool(
            "multi_edit",
            "Edits one script. Creates it when className is given and it does not exist; the first edit then has an empty old_string.",
            json!({
                "studio_id": word, "datamodel_type": model, "file_path": word, "className": word,
                "edits": {"type": "array", "items": {"type": "object", "properties": {"old_string": word, "new_string": word}, "required": ["old_string", "new_string"]}},
            }),
            &["studio_id", "datamodel_type", "file_path", "edits"]
        ),
        tool(
            "execute_luau",
            "Runs Luau code in Studio.",
            json!({"studio_id": word, "datamodel_type": model, "code": word}),
            &["studio_id", "datamodel_type", "code"]
        ),
    ])
}
