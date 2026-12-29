use serde_json::{Value, json};
use std::io::{PipeReader, PipeWriter, pipe};
use std::path::PathBuf;
use std::process::Command;
use std::thread::{self, JoinHandle};
use studio_connector::{proxy, room::RoomStore};
use testkit::{McpClient, all_text};

struct Game {
    dir: tempfile::TempDir,
    room: RoomStore,
}

type Agent = McpClient<PipeReader, PipeWriter>;

impl Game {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let room = RoomStore::new(dir.path().join("room"));
        let game = Self { dir, room };
        std::fs::write(
            game.file(),
            json!({"ServerScriptService.ShopServer": "local price = 5", "StarterGui.ShopWindow": "local open = false"}).to_string(),
        )
        .unwrap();
        game
    }

    fn file(&self) -> PathBuf {
        self.dir.path().join("scripts.json")
    }

    fn script(&self, path: &str) -> String {
        let scripts: Value = serde_json::from_slice(&std::fs::read(self.file()).unwrap()).unwrap();
        scripts[path].as_str().unwrap().to_string()
    }

    fn agent(&self, name: &str) -> (Agent, Value, JoinHandle<anyhow::Result<()>>) {
        let (connector_in, agent_out) = pipe().unwrap();
        let (agent_in, connector_out) = pipe().unwrap();
        let mut studio = Command::new(env!("CARGO_BIN_EXE_fake-studio"));
        studio.arg(self.file());
        let (name, room) = (name.to_string(), self.room.clone());
        let running =
            thread::spawn(move || proxy::run(&name, room, connector_in, connector_out, studio));
        let (agent, hello) = McpClient::connect("fake-agent", agent_in, agent_out).unwrap();
        (agent, hello, running)
    }
}

fn edit(path: &str, old: &str, new: &str) -> Value {
    json!({"studio_id": "fake", "datamodel_type": "Edit", "file_path": path,
        "edits": [{"old_string": old, "new_string": new}]})
}

#[test]
fn calls_pass_through_to_studio() {
    let game = Game::new();
    let (mut agent, hello, running) = game.agent("b");
    let instructions = hello["instructions"].as_str().unwrap();
    assert!(instructions.contains("Studio Connector") && instructions.contains("Fake Studio"));
    let tools = agent.request("tools/list", json!({})).unwrap();
    assert_eq!(tools["tools"].as_array().unwrap().len(), 9);
    assert!(tools["tools"][0].get("outputSchema").is_none());
    let done = agent
        .call(
            "multi_edit",
            edit("game.ServerScriptService.ShopServer", "5", "6"),
        )
        .unwrap();
    assert_eq!(done["isError"], false);
    assert_eq!(
        game.script("ServerScriptService.ShopServer"),
        "local price = 6"
    );
    drop(agent);
    running.join().unwrap().unwrap();
}

#[test]
fn a_claimed_script_is_refused_with_a_reason_and_never_reaches_studio() {
    let game = Game::new();
    game.room
        .claim(
            "ServerScriptService.ShopServer",
            "Agent A",
            Some("shop server".into()),
        )
        .unwrap();
    let (mut agent, _, _) = game.agent("Agent B");
    let refused = agent
        .call(
            "multi_edit",
            edit("game.ServerScriptService.ShopServer", "5", "0"),
        )
        .unwrap();
    assert_eq!(refused["isError"], true);
    let reason = all_text(&refused);
    assert!(reason.contains("Agent A") && reason.contains("shop server"));
    assert_eq!(
        game.script("ServerScriptService.ShopServer"),
        "local price = 5"
    );
    let done = agent
        .call(
            "multi_edit",
            edit("game.StarterGui.ShopWindow", "false", "true"),
        )
        .unwrap();
    assert_eq!(done["isError"], false);

    let (mut holder, _, _) = game.agent("Agent A");
    let done = holder
        .call(
            "multi_edit",
            edit("ServerScriptService.ShopServer", "5", "7"),
        )
        .unwrap();
    assert_eq!(done["isError"], false);
}

#[test]
fn a_batch_cannot_hide_a_refused_edit() {
    let game = Game::new();
    game.room
        .claim("ServerScriptService.ShopServer", "a", None)
        .unwrap();
    let (mut agent, _, _) = game.agent("b");
    agent.send(&json!([{"jsonrpc": "2.0", "id": "x", "method": "tools/call",
        "params": {"name": "multi_edit", "arguments": edit("ServerScriptService.ShopServer", "5", "0")}}])).unwrap();
    assert_eq!(agent.receive().unwrap()["result"]["isError"], true);
    assert_eq!(
        game.script("ServerScriptService.ShopServer"),
        "local price = 5"
    );
}

#[test]
fn a_message_is_added_to_the_next_result_once() {
    let game = Game::new();
    let (mut agent, _, _) = game.agent("b");
    game.room
        .say("a", None, "Use BuyItem(itemId, amount, currency)")
        .unwrap();
    let first = agent.call("list_roblox_studios", json!({})).unwrap();
    assert!(all_text(&first).contains("BuyItem(itemId, amount, currency)"));
    assert!(all_text(&first).contains("build to this"));
    assert!(all_text(&first).contains("Shop game"));
    assert!(first.get("structuredContent").is_none());
    let second = agent.call("list_roblox_studios", json!({})).unwrap();
    assert!(!all_text(&second).contains("BuyItem"));
}

#[test]
fn edits_pause_when_claims_cannot_be_read() {
    let game = Game::new();
    std::fs::create_dir_all(game.room.dir()).unwrap();
    std::fs::write(game.room.dir().join("room.json"), "{broken").unwrap();
    let (mut agent, _, _) = game.agent("b");
    assert_eq!(
        agent
            .call("multi_edit", edit("StarterGui.ShopWindow", "false", "true"))
            .unwrap()["isError"],
        true
    );
    assert_eq!(
        agent.call("list_roblox_studios", json!({})).unwrap()["isError"],
        false
    );
}

#[test]
fn a_stopped_studio_is_reported() {
    let game = Game::new();
    let (mut agent, _, running) = game.agent("b");
    let error = agent.call("crash", json!({})).unwrap_err().to_string();
    assert!(error.contains("Roblox Studio"), "{error}");
    assert!(running.join().unwrap().is_err());
}

#[test]
fn an_edit_is_held_until_updates_are_read() {
    let game = Game::new();
    game.room
        .say("a", None, "BuyItem needs a currency")
        .unwrap();
    let (mut agent, _, _) = game.agent("b");
    let change = edit("StarterGui.ShopWindow", "false", "true");
    let held = agent.call("multi_edit", change.clone()).unwrap();
    assert_eq!(held["isError"], true);
    assert!(all_text(&held).contains("team_updates"));
    assert_eq!(game.script("StarterGui.ShopWindow"), "local open = false");
    let updates = agent.call("team_updates", json!({})).unwrap();
    assert!(all_text(&updates).contains("BuyItem needs a currency"));
    assert_eq!(agent.call("multi_edit", change).unwrap()["isError"], false);
}
