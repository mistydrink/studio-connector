use serde_json::{Value, json};
use std::io::{PipeReader, PipeWriter, pipe};
use std::path::PathBuf;
use std::process::Command;
use std::thread::{self, JoinHandle};
use studio_connector::{proxy, room::RoomStore, scan::scan};
use testkit::{McpClient, StudioClient, all_text};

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
    assert_eq!(tools["tools"].as_array().unwrap().len(), 19);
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
        .say(Some("a"), None, "Use BuyItem(itemId, amount, currency)")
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
        .say(Some("a"), None, "BuyItem needs a currency")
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

const PLAN: &str = r#"
brief = "A shop game"
rules = ["The server decides prices"]
[[task]]
id = "server"
make = "Shop server"
why = "Coins need a use"
where = ["ServerScriptService.ShopServer"]
uses = []
looks_like = "none"
done_when = "Buying takes coins"
dont_touch = []
waits_for = []
publishes = ["BuyItem"]
for = "a"
[[task]]
id = "window"
make = "Shop window"
why = "Players need to buy"
where = ["StarterGui.ShopWindow"]
uses = ["BuyItem"]
looks_like = "Dark panel"
done_when = "Buttons buy"
dont_touch = []
waits_for = ["BuyItem"]
for = "b"
"#;

fn use_tool(agent: &mut Agent, tool: &str, arguments: Value) -> String {
    let result = agent.call(tool, arguments).unwrap();
    assert_eq!(result["isError"], false, "{tool}: {}", all_text(&result));
    all_text(&result)
}

fn stopped(agent: &mut Agent, tool: &str, arguments: Value) -> String {
    let result = agent.call(tool, arguments).unwrap();
    assert_eq!(result["isError"], true, "{tool}: {}", all_text(&result));
    all_text(&result)
}

#[test]
fn two_agents_build_from_one_plan() {
    let game = Game::new();
    game.room
        .apply_plan(&toml::from_str(PLAN).unwrap())
        .unwrap();
    let (mut a, _, _) = game.agent("a");
    let (mut b, _, _) = game.agent("b");
    let server = || edit("game.ServerScriptService.ShopServer", "5", "6");
    let window = || edit("game.StarterGui.ShopWindow", "false", "true");

    assert!(stopped(&mut a, "multi_edit", server()).contains("get_briefing"));
    let briefing = use_tool(&mut a, "get_briefing", json!({}));
    for part in ["A shop game", "The server decides prices", "Shop server"] {
        assert!(briefing.contains(part), "{briefing}");
    }
    assert!(!briefing.contains("Shop window"), "{briefing}");
    assert!(stopped(&mut a, "multi_edit", server()).contains("start_task"));
    let words =
        json!({"task": "server", "in_your_own_words": "I build the script that sells items"});
    use_tool(&mut a, "start_task", words);
    assert!(stopped(&mut a, "multi_edit", server()).contains("publish_contract"));

    use_tool(&mut b, "get_briefing", json!({}));
    let words =
        json!({"task": "window", "in_your_own_words": "I build the window that calls BuyItem"});
    use_tool(&mut b, "start_task", words);
    assert!(stopped(&mut b, "multi_edit", window()).contains("wait_for_contracts"));

    let waiting = thread::spawn(move || {
        let text = use_tool(&mut b, "wait_for_contracts", json!({}));
        (b, text)
    });
    let contract = json!({"name": "BuyItem", "contract": "FireServer(itemId, amount)"});
    use_tool(&mut a, "publish_contract", contract);
    let (mut b, text) = waiting.join().unwrap();
    assert!(text.contains("FireServer(itemId, amount)"));

    use_tool(&mut a, "multi_edit", server());
    let reason = stopped(&mut a, "multi_edit", window());
    assert!(reason.contains("claimed by b"), "{reason}");
    let reason = stopped(&mut a, "multi_edit", edit("Workspace.Other", "", "x"));
    assert!(reason.contains("outside your area"), "{reason}");
    use_tool(&mut b, "multi_edit", window());

    let changed = json!({"name": "BuyItem", "contract": "FireServer(itemId, amount, currency)"});
    use_tool(&mut a, "publish_contract", changed);
    assert!(stopped(&mut b, "multi_edit", window()).contains("team_updates"));
    let proof = json!({"proof": "it works", "pieces": [{"path": "StarterGui.ShopWindow", "purpose": "Sells items"}]});
    assert!(stopped(&mut b, "finish_task", proof.clone()).contains("team_updates"));
    assert!(use_tool(&mut b, "team_updates", json!({})).contains("currency"));
    use_tool(&mut b, "finish_task", proof);
    let reason = stopped(&mut b, "multi_edit", window());
    assert!(reason.contains("handed this task in"), "{reason}");
    assert_eq!(game.room.read().unwrap().map[0].purpose, "Sells items");
}

#[test]
fn a_restarted_agent_reads_the_briefing_again_and_finds_its_notes() {
    let game = Game::new();
    game.room
        .apply_plan(&toml::from_str(PLAN).unwrap())
        .unwrap();
    let (mut agent, _, running) = game.agent("a");
    use_tool(&mut agent, "get_briefing", json!({}));
    let words =
        json!({"task": "server", "in_your_own_words": "I build the script that sells items"});
    use_tool(&mut agent, "start_task", words);
    use_tool(
        &mut agent,
        "save_progress",
        json!({"note": "prices are done"}),
    );
    drop(agent);
    running.join().unwrap().unwrap();

    let (mut agent, _, _) = game.agent("a");
    let change = edit("ServerScriptService.ShopServer", "5", "6");
    assert!(stopped(&mut agent, "multi_edit", change).contains("get_briefing"));
    let briefing = use_tool(&mut agent, "get_briefing", json!({}));
    assert!(briefing.contains("already started") && briefing.contains("prices are done"));
}

#[test]
fn a_scan_fills_the_map_and_keeps_purposes() {
    let game = Game::new();
    let studio = [env!("CARGO_BIN_EXE_fake-studio").into(), game.file().into()];
    let mut client = StudioClient::open(&studio).unwrap();
    game.room.replace_map(scan(&mut client).unwrap()).unwrap();
    game.room
        .update(|room| {
            room.note_on_map("StarterGui.ShopWindow", "", "Sells items");
            Ok(())
        })
        .unwrap();
    game.room.replace_map(scan(&mut client).unwrap()).unwrap();
    let map = game.room.read().unwrap().map;
    assert_eq!(map.len(), 2);
    assert!(map.iter().any(|entry| entry.purpose == "Sells items"));
}
