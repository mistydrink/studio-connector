use serde_json::{Value, json};
use std::io::{PipeReader, PipeWriter, pipe};
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use studio_connector::link::{Pass, enter};
use studio_connector::people::Place;
use studio_connector::protocol::Hello;
use studio_connector::{proxy, room::RoomStore};
use testkit::network::{Cable, Server};
use testkit::{McpClient, all_text};

const PLACE: u64 = 4242;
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
for = "Mo"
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
for = "Sam"
"#;

type Agent = McpClient<PipeReader, PipeWriter>;

/// Mo and Sam, each with their own folder and connection, and one shared game.
struct Team {
    dir: tempfile::TempDir,
    server: Option<Server>,
    code: String,
    mo: RoomStore,
    sam: RoomStore,
    sams_cable: Cable,
}

impl Team {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("scripts.json"),
            json!({"ServerScriptService.ShopServer": "local price = 5", "StarterGui.ShopWindow": "local open = false"}).to_string(),
        )
        .unwrap();
        let server = Server::start(dir.path().join("rooms"), "127.0.0.1:0").unwrap();
        let sams_cable = Cable::to(server.address).unwrap();
        let place = Place {
            id: PLACE,
            name: "Shop game".into(),
        };
        let name = "Mo".to_string();
        let address = format!("http://{}", server.address);
        let (pass, code) = enter(&address, Hello::Create { name, place }).unwrap();
        let code = code.unwrap();
        pass.save(&dir.path().join("mo")).unwrap();
        let mo = RoomStore::open(dir.path().join("mo")).unwrap();
        let mut team = Self {
            sam: mo.clone(),
            dir,
            server: Some(server),
            code,
            mo,
            sams_cable,
        };
        team.sam = team.join("Sam", &team.code).unwrap();
        team
    }

    fn join(&self, name: &str, code: &str) -> anyhow::Result<RoomStore> {
        let address = format!("http://{}", self.sams_cable.address);
        let hello = Hello::Join {
            code: code.into(),
            name: name.into(),
        };
        let folder = self.dir.path().join(name.to_lowercase());
        enter(&address, hello)?.0.save(&folder)?;
        RoomStore::open(folder)
    }

    fn file(&self) -> PathBuf {
        self.dir.path().join("scripts.json")
    }

    fn script(&self, path: &str) -> String {
        let scripts: Value = serde_json::from_slice(&std::fs::read(self.file()).unwrap()).unwrap();
        scripts[path].as_str().unwrap().to_string()
    }

    fn agent_in(&self, room: &RoomStore, name: &str, place: u64) -> Agent {
        let (from, to) = self.pipes(room, name, place);
        McpClient::connect("fake-agent", from, to).unwrap().0
    }

    fn pipes(&self, room: &RoomStore, name: &str, place: u64) -> (PipeReader, PipeWriter) {
        let (connector_in, agent_out) = pipe().unwrap();
        let (agent_in, connector_out) = pipe().unwrap();
        let mut studio = Command::new(env!("CARGO_BIN_EXE_fake-studio"));
        studio.arg(self.file()).arg(place.to_string());
        let (name, room) = (name.to_string(), RoomStore::open(room.dir()).unwrap());
        thread::spawn(move || proxy::run(&name, room, connector_in, connector_out, studio));
        (agent_in, agent_out)
    }

    fn agent(&self, room: &RoomStore, name: &str) -> Agent {
        self.agent_in(room, name, PLACE)
    }

    fn plan(&self) {
        self.mo.apply_plan(&toml::from_str(PLAN).unwrap()).unwrap();
    }
}

fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !ready() {
        assert!(Instant::now() < deadline, "waited too long: {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn edit(path: &str, old: &str, new: &str) -> Value {
    json!({"studio_id": "fake", "datamodel_type": "Edit", "file_path": path,
        "edits": [{"old_string": old, "new_string": new}]})
}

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

fn start(agent: &mut Agent, task: &str) -> String {
    use_tool(agent, "get_briefing", json!({}));
    let words = json!({"task": task, "in_your_own_words": "I build the piece on my card"});
    use_tool(agent, "start_task", words)
}

fn contract(text: &str) -> Value {
    json!({"name": "BuyItem", "contract": text})
}

#[test]
fn two_people_finish_the_shop_with_a_disconnect_in_the_middle() {
    let team = Team::new();
    team.plan();
    let mut mos = team.agent(&team.mo, "Claude");
    let mut sams = team.agent(&team.sam, "Codex");
    let server = || edit("game.ServerScriptService.ShopServer", "5", "6");
    let window = || edit("game.StarterGui.ShopWindow", "false", "true");

    let started = start(&mut mos, "server");
    assert!(!started.contains("say yes"), "{started}");
    let started = start(&mut sams, "window");
    assert!(started.contains("Sam has to say yes"), "{started}");
    assert!(stopped(&mut sams, "multi_edit", window()).contains("wait_for_go_ahead"));
    let waiting = thread::spawn(move || {
        let text = use_tool(&mut sams, "wait_for_go_ahead", json!({}));
        (sams, text)
    });
    assert!(team.mo.answer_task("window", true, "").is_err());
    team.sam.answer_task("window", true, "").unwrap();
    let (mut sams, text) = waiting.join().unwrap();
    assert!(text.contains("wait_for_contracts"), "{text}");

    use_tool(&mut mos, "publish_contract", contract("FireServer(itemId)"));
    use_tool(&mut mos, "multi_edit", server());
    assert!(stopped(&mut mos, "multi_edit", window()).contains("claimed by Codex"));
    use_tool(&mut sams, "wait_for_contracts", json!({}));

    team.sams_cable.cut();
    let changed = contract("FireServer(itemId, currency)");
    use_tool(&mut mos, "publish_contract", changed);
    use_tool(
        &mut sams,
        "script_read",
        json!({"target_file": "StarterGui.ShopWindow"}),
    );
    let held = stopped(&mut sams, "multi_edit", window());
    assert!(held.contains("can't be reached"), "{held}");
    assert_eq!(team.script("StarterGui.ShopWindow"), "local open = false");
    let room = team.mo.read().unwrap();
    assert!(
        room.live_claims()
            .iter()
            .any(|claim| claim.owner == "Codex")
    );

    team.sams_cable.repair();
    let held = stopped(&mut sams, "multi_edit", window());
    assert!(held.contains("team_updates"), "{held}");
    assert!(use_tool(&mut sams, "team_updates", json!({})).contains("currency"));
    use_tool(&mut sams, "multi_edit", window());
    assert_eq!(team.script("StarterGui.ShopWindow"), "local open = true");

    let proof = json!({"proof": "it works", "pieces": []});
    use_tool(&mut mos, "finish_task", proof.clone());
    use_tool(&mut sams, "finish_task", proof);
    assert!(team.sam.accept("window").is_err());
    team.mo.accept("window").unwrap();
    team.mo.accept("server").unwrap();
    assert!(team.sam.read().unwrap().claims.is_empty());
}

#[test]
fn a_restarted_server_still_knows_everyone() {
    let mut team = Team::new();
    team.plan();
    let mut mos = team.agent(&team.mo, "Claude");
    start(&mut mos, "server");
    let address = team.server.as_ref().unwrap().address.to_string();
    team.server = None;
    until("Mo is offline", || !team.mo.link().unwrap().is_online());
    team.server = Some(Server::start(team.dir.path().join("rooms"), &address).unwrap());
    until("Mo is back", || team.mo.link().unwrap().is_online());
    use_tool(&mut mos, "publish_contract", contract("FireServer(itemId)"));
    let room = team.sam.read().unwrap();
    assert_eq!(room.task_of("Claude").unwrap().card.id, "server");
    assert_eq!(room.contracts[0].version, 1);
}

#[test]
fn an_agent_that_was_gone_too_long_loses_its_claim() {
    let team = Team::new();
    team.plan();
    team.sam.auto_accept(true).unwrap();
    let mut first = team.agent(&team.sam, "Codex");
    start(&mut first, "window");
    drop(first);
    let folder = std::fs::read_dir(team.dir.path().join("rooms"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    RoomStore::new(folder.path())
        .update(|room| {
            room.agents.insert("Codex".into(), 1);
            Ok(())
        })
        .unwrap();
    assert!(team.mo.read().unwrap().live_claims().is_empty());
    let mut second = team.agent(&team.sam, "Claude 2");
    let started = start(&mut second, "window");
    assert!(!started.contains("say yes"), "{started}");
    assert_eq!(team.mo.read().unwrap().live_claims()[0].owner, "Claude 2");
}

#[test]
fn edits_stop_in_another_place() {
    let team = Team::new();
    let mut lost = team.agent_in(&team.sam, "Codex", 7);
    let change = edit("StarterGui.ShopWindow", "false", "true");
    let refused = stopped(&mut lost, "multi_edit", change.clone());
    assert!(
        refused.contains("Shop game") && refused.contains("4242"),
        "{refused}"
    );
    let code = json!({"studio_id": "fake", "datamodel_type": "Server", "code": "print(1)"});
    stopped(&mut lost, "execute_luau", code);
    assert!(stopped(&mut lost, "open_place", json!({})).contains("open or close"));
    use_tool(
        &mut lost,
        "script_read",
        json!({"target_file": "StarterGui.ShopWindow"}),
    );
    assert_eq!(team.script("StarterGui.ShopWindow"), "local open = false");
    let mut right = team.agent(&team.mo, "Claude");
    use_tool(&mut right, "multi_edit", change);
}

#[test]
fn agents_on_the_newer_protocol_can_edit() {
    let team = Team::new();
    let (from, to) = team.pipes(&team.mo, "Claude", PLACE);
    let (mut agent, hello) = McpClient::discover("fake-agent", from, to).unwrap();
    let instructions = hello["instructions"].as_str().unwrap();
    assert!(instructions.contains("Studio Connector") && instructions.contains("Fake Studio"));
    let change = edit("StarterGui.ShopWindow", "false", "true");
    use_tool(&mut agent, "multi_edit", change.clone());
    assert_eq!(team.script("StarterGui.ShopWindow"), "local open = true");
    let briefing = agent.call("get_briefing", json!({})).unwrap();
    assert_eq!(briefing["resultType"], "complete");

    agent
        .send(
            &json!({"jsonrpc": "2.0", "id": "bare", "method": "tools/call",
            "params": {"name": "multi_edit", "arguments": change}}),
        )
        .unwrap();
    let held = agent.receive().unwrap();
    assert!(
        all_text(&held["result"]).contains("_meta is missing"),
        "{held}"
    );
}

#[test]
fn a_person_can_say_no_and_a_changed_card_asks_again() {
    let team = Team::new();
    team.plan();
    let mut sams = team.agent(&team.sam, "Codex");
    start(&mut sams, "window");
    team.sam.answer_task("window", false, "Too big").unwrap();
    assert!(use_tool(&mut sams, "wait_for_go_ahead", json!({})).contains("Too big"));
    assert!(team.sam.read().unwrap().claims.is_empty());

    start(&mut sams, "window");
    team.sam.answer_task("window", true, "").unwrap();
    let changed = PLAN.replace("Dark panel", "Pink panel");
    team.mo
        .apply_plan(&toml::from_str(&changed).unwrap())
        .unwrap();
    use_tool(&mut sams, "get_briefing", json!({}));
    let held = stopped(&mut sams, "claim", json!({"path": "Workspace.Shop"}));
    assert!(held.contains("Sam hasn't said yes"), "{held}");
}

#[test]
fn nobody_acts_for_someone_else() {
    let team = Team::new();
    team.plan();
    let mut mos = team.agent(&team.mo, "Claude");
    start(&mut mos, "server");
    let mut copy = team.agent(&team.sam, "claude");
    let refused = stopped(&mut copy, "get_briefing", json!({}));
    assert!(refused.contains("Mo already has an agent"), "{refused}");
    assert!(
        team.sam
            .release("ServerScriptService.ShopServer", "Claude")
            .is_err()
    );
    assert!(team.sam.claim("Workspace", "Claude", None).is_err());
    assert!(team.sam.send_back("server", "no", true).is_err());
    team.sam.say(Some("Mo"), None, "hello").unwrap();
    assert_eq!(team.mo.read().unwrap().messages.last().unwrap().from, "Sam");

    let other = PLAN.replace("id = \"window\"", "id = \"door\"");
    assert!(
        team.sam
            .apply_plan(&toml::from_str(&other).unwrap())
            .is_err()
    );
    let own = other[other.rfind("[[task]]").unwrap()..].to_string();
    team.sam.apply_plan(&toml::from_str(&own).unwrap()).unwrap();
    let room = team.mo.read().unwrap();
    assert_eq!((room.tasks.len(), &*room.brief), (3, "A shop game"));
}

#[test]
fn only_the_code_lets_people_in_and_the_host_can_take_them_out() {
    let team = Team::new();
    assert!(team.join("Eve", "AAAA-BBBB-CCCC").is_err());
    assert!(team.join("mo", &team.code).is_err());
    let link = team.sam.link().unwrap();
    assert!(link.invite(false).is_err());
    assert!(link.remove(Some("Mo".into())).is_err());

    let host = team.mo.link().unwrap();
    let fresh = host.invite(true).unwrap();
    assert!(team.join("Kim", &team.code).is_err());
    let kim = team.join("Kim", &fresh.to_lowercase()).unwrap();
    host.remove(Some("Sam".into())).unwrap();
    until("Sam is out", || {
        team.sam
            .read()
            .is_err_and(|error| error.to_string().contains("not in"))
    });
    assert!(RoomStore::open(team.sam.dir()).unwrap().read().is_err());
    let names: Vec<_> = kim
        .read()
        .unwrap()
        .people
        .into_iter()
        .map(|one| one.name)
        .collect();
    assert_eq!(names, ["Mo", "Kim"]);

    host.remove(None).unwrap();
    until("Kim is the host", || kim.read().unwrap().people[0].host);
}

#[test]
fn the_key_stays_private() {
    let team = Team::new();
    let pass = Pass::load(team.sam.dir()).unwrap().unwrap();
    for entry in std::fs::read_dir(team.dir.path().join("rooms")).unwrap() {
        for file in std::fs::read_dir(entry.unwrap().path()).unwrap() {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            assert!(!text.contains(&pass.token));
        }
    }
    let seen = serde_json::to_string(&team.mo.read().unwrap()).unwrap();
    assert!(!seen.contains(&team.code) && !seen.contains(&pass.token));
}
