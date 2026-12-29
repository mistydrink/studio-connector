use crate::briefing;
use crate::path::InstancePath;
use crate::people::Place;
use crate::room::{Claim, Room};
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

const HARMLESS: &[&str] = &[
    "capture_plugin_gui",
    "character_navigation",
    "get_best_practices",
    "get_console_output",
    "get_permissions",
    "get_roblox_skill",
    "get_studio_state",
    "http_get",
    "inspect_instance",
    "list_place",
    "list_plugin_actions",
    "list_plugin_guis",
    "list_roblox_skills",
    "list_roblox_studios",
    "screen_capture",
    "script_grep",
    "script_read",
    "script_search",
    "search_asset",
    "search_game_tree",
    "skill",
    "start_stop_play",
    "subagent",
    "submit_feedback",
    "user_keyboard_input",
    "user_mouse_input",
    "video_capture",
    "wait_job_finished",
];

const PLACES_INTO_WORKSPACE: &[&str] = &[
    "generate_mesh",
    "generate_procedural_model",
    "generate_scene",
    "insert_asset",
];

static WRITES_SCRIPTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"\bUpdateSourceAsync\b|\bClearAllChildren\b|\bSource\b["'\]\s]*(?:\.\.)?=(?:[^=]|$)"#,
    )
    .unwrap()
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub target: String,
    pub reason: String,
}

pub fn is_harmless(tool: &str) -> bool {
    HARMLESS.contains(&tool)
}

/// Calls that act on the game, so they have to be in the room's place. That includes code in a
/// playtest, which can write to the game's saved data.
pub fn needs_place(tool: &str) -> bool {
    !is_harmless(tool) && !matches!(tool, "open_place" | "close_place")
}

pub fn changes_place(tool: &str, arguments: &Value) -> bool {
    let in_playtest = matches!(text(arguments, "datamodel_type"), "Client" | "Server");
    !is_harmless(tool) && !(tool == "execute_luau" && in_playtest)
}

pub fn check(tool: &str, arguments: &Value, agent: &str, claims: &[Claim]) -> Option<Refusal> {
    if !changes_place(tool, arguments) {
        return None;
    }
    let mut others = claims.iter().filter(|claim| claim.owner != agent);
    match tool {
        "multi_edit" => others
            .find(|claim| path_hits(text(arguments, "file_path"), claim))
            .map(held),
        "execute_luau" => check_code(text(arguments, "code"), others.collect()),
        _ => {
            let mut values = Vec::new();
            strings(arguments, &mut values);
            if PLACES_INTO_WORKSPACE.contains(&tool) && arguments.get("parentPath").is_none() {
                values.push("Workspace");
            }
            others
                .find(|claim| values.iter().any(|value| path_hits(value, claim)))
                .map(held)
        }
    }
}

pub fn before(tool: &str, briefed: bool, room: &Room) -> Option<(&'static str, Refusal)> {
    if !room.has_plan() && room.place.is_none() {
        return None;
    }
    if !briefed && room.has_plan() {
        return Some((
            "held",
            stop(
                "Held by Studio Connector. Nothing was changed. Call get_briefing first. It says what this game is, what your task is and how the pieces connect.",
            ),
        ));
    }
    matches!(tool, "open_place" | "close_place").then(|| {
        (
            "refused",
            stop("Refused by Studio Connector. Your team works in the place that is open now. Ask the person you work for to open or close places."),
        )
    })
}

pub fn check_area(
    tool: &str,
    arguments: &Value,
    agent: &str,
    room: &Room,
) -> Option<(&'static str, Refusal)> {
    if !room.has_plan() {
        return None;
    }
    let own: Vec<_> = room
        .claims
        .iter()
        .filter(|claim| claim.owner == agent)
        .collect();
    let task = room.task_of(agent);
    if own.is_empty() {
        return Some((
            "held",
            stop(
                "Held by Studio Connector. Nothing was changed. You haven't taken a task. Call start_task with one from get_briefing, then send the edit again.",
            ),
        ));
    }
    let target = match tool {
        "multi_edit" => Some(text(arguments, "file_path")),
        _ if PLACES_INTO_WORKSPACE.contains(&tool) => Some(
            arguments
                .get("parentPath")
                .and_then(Value::as_str)
                .unwrap_or("Workspace"),
        ),
        _ => None,
    };
    if let Some(target) = target
        && !own.iter().any(|claim| path_hits(target, claim))
    {
        let areas: Vec<_> = own.iter().map(|claim| &*claim.path).collect();
        return Some((
            "refused",
            Refusal {
                target: target.to_string(),
                reason: format!(
                    "Refused by Studio Connector. Nothing was changed. {target} is outside your area, which is {}. \
                     Build inside it. If your task can't be done without this piece, call claim for it.",
                    areas.join(", ")
                ),
            },
        ));
    }
    match task {
        Some(task) => {
            let unmet = task.waiting_for.is_some()
                || !room.unmet(&task.card.publishes).is_empty()
                || !room
                    .unmet(task.card.waits_for.as_deref().unwrap_or_default())
                    .is_empty();
            unmet.then(|| {
                (
                    "held",
                    stop(&format!(
                        "Held by Studio Connector. Nothing was changed. {}",
                        briefing::next_step(room, task)
                    )),
                )
            })
        }
        None => own.iter().all(|claim| claim.leased).then(|| {
            (
                "held",
                stop("Held by Studio Connector. Nothing was changed. You already handed this task in. If it needs a fix, call start_task with it again, then finish_task when it's fixed."),
            )
        }),
    }
}

pub fn unreachable(error: &anyhow::Error) -> Refusal {
    stop(&format!(
        "Held by Studio Connector. Nothing was changed. The team's room can't be reached, so edits \
         are paused ({error:#}). It reconnects by itself and your task stays yours for two minutes. \
         You can keep reading. Send this edit again in a moment. If it's still held after three \
         tries, stop and tell the person you work for."
    ))
}

pub fn wrong_place(wanted: &Place, open: &Place) -> Refusal {
    stop(&format!(
        "Refused by Studio Connector. Nothing was changed. Your team's room is for the place \
         \"{}\" ({}), and this Studio has \"{}\" ({}) open. Don't work around this. Use \
         list_roblox_studios to find the Studio that has the right place, or tell the person you \
         work for to open it.",
        wanted.name, wanted.id, open.name, open.id
    ))
}

pub fn unknown_place(said: &str) -> Refusal {
    let said: String = said.chars().take(300).collect();
    stop(&format!(
        "Held by Studio Connector. Nothing was changed. Before each edit the app asks Studio which \
         place is open, and Studio didn't give a usable answer. It said: \"{said}\". Check \
         studio_id and datamodel_type, then send the call again. If it's still held, stop and tell \
         the person you work for what Studio said."
    ))
}

fn stop(reason: &str) -> Refusal {
    Refusal {
        target: String::new(),
        reason: reason.to_string(),
    }
}

pub fn unread() -> Refusal {
    Refusal {
        target: String::new(),
        reason:
            "Held by Studio Connector. Nothing was changed. There are team updates you haven't \
                 read, and they can affect this edit. Call team_updates, adjust the edit if it \
                 needs it, then send it again."
                .into(),
    }
}

pub fn unreadable(error: &anyhow::Error) -> Refusal {
    Refusal {
        target: String::new(),
        reason: format!(
            "Refused by Studio Connector. Nothing was changed. The list of claims can't be read, \
             so edits are paused ({error:#}). Stop editing and tell the person you work for."
        ),
    }
}

fn check_code(code: &str, others: Vec<&Claim>) -> Option<Refusal> {
    if let Some(claim) = others.iter().find(|claim| mentions(code, claim)) {
        return Some(held(claim));
    }
    let first = others.first()?;
    WRITES_SCRIPTS.is_match(code).then(|| Refusal {
        target: "execute_luau".into(),
        reason: format!(
            "Refused by Studio Connector. Nothing was changed. Other agents hold parts of this \
             game ({} holds {}), so execute_luau can't write script source or clear containers. \
             Edit your own scripts with multi_edit.",
            first.owner, first.path
        ),
    })
}

fn held(claim: &Claim) -> Refusal {
    let task = claim
        .task
        .as_deref()
        .map(|task| format!(" for the task \"{task}\""))
        .unwrap_or_default();
    Refusal {
        target: claim.path.clone(),
        reason: format!(
            "Refused by Studio Connector. Nothing was changed. {path} is claimed by {owner}{task}. \
             Leave it alone: don't retry, and don't change, copy, replace or delete it another way. \
             You can still read it. Pick a different part of your work that doesn't need this \
             change, and tell the person you work for what you skipped.",
            path = claim.path,
            owner = claim.owner,
        ),
    }
}

fn path_hits(value: &str, claim: &Claim) -> bool {
    let target = InstancePath::parse(value);
    let area = InstancePath::parse(&claim.path);
    area.contains(&target) || target.is_tail_of(&area)
}

fn mentions(code: &str, claim: &Claim) -> bool {
    let name = claim.path.trim_end_matches(['"', '\'', ']', ' ']);
    let name = name.rsplit(['.', '/', '"', '\'']).next().unwrap_or(name);
    Regex::new(&format!(
        r"(?i)(?:^|[^\w]){}(?:[^\w]|$)",
        regex::escape(name)
    ))
    .map_or(true, |pattern| pattern.is_match(code))
}

fn text<'a>(arguments: &'a Value, key: &str) -> &'a str {
    arguments.get(key).and_then(Value::as_str).unwrap_or("")
}

fn strings<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => found.push(text),
        Value::Array(items) => items.iter().for_each(|item| strings(item, found)),
        Value::Object(fields) => fields.values().for_each(|item| strings(item, found)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn claims() -> Vec<Claim> {
        vec![Claim {
            path: "ServerScriptService.ShopServer".into(),
            owner: "a".into(),
            task: Some("shop server".into()),
            leased: false,
        }]
    }

    fn refused(tool: &str, arguments: Value) -> bool {
        check(tool, &arguments, "b", &claims()).is_some()
    }

    #[test]
    fn edits_stop_at_a_claim() {
        assert!(refused(
            "multi_edit",
            json!({"file_path": "game.ServerScriptService.ShopServer"})
        ));
        assert!(refused(
            "multi_edit",
            json!({"file_path": "ServerScriptService.ShopServer.Child"})
        ));
        assert!(refused("multi_edit", json!({"file_path": "ShopServer"})));
        assert!(!refused(
            "multi_edit",
            json!({
                "file_path": "game.StarterGui.ShopWindow",
                "edits": [{"old_string": "", "new_string": "-- talks to ShopServer"}],
            })
        ));
    }

    #[test]
    fn the_holder_can_edit_and_everyone_can_read() {
        let target = json!({"file_path": "ServerScriptService.ShopServer"});
        assert!(check("multi_edit", &target, "a", &claims()).is_none());
        assert!(!refused(
            "script_read",
            json!({"target_file": "ServerScriptService.ShopServer"})
        ));
    }

    #[test]
    fn luau_cannot_go_around_a_claim() {
        for code in [
            "game.ServerScriptService.ShopServer:Destroy()",
            "local s = x[\"ShopServer\"]",
            "for _, s in list do s.Source = '' end",
            "s[\"Source\"] = ''",
            "s.Source ..= 'x'",
            "ScriptEditorService:UpdateSourceAsync(s, f)",
            "game.ServerScriptService:ClearAllChildren()",
        ] {
            assert!(
                refused(
                    "execute_luau",
                    json!({"code": code, "datamodel_type": "Edit"})
                ),
                "{code}"
            );
        }
        for code in [
            "print(workspace.Part.Name)",
            "return s.Source == ''",
            "Instance.new('Part')",
        ] {
            assert!(
                !refused(
                    "execute_luau",
                    json!({"code": code, "datamodel_type": "Edit"})
                ),
                "{code}"
            );
        }
        assert!(!refused(
            "execute_luau",
            json!({"code": "print(ShopServer)", "datamodel_type": "Server"})
        ));
    }

    #[test]
    fn unknown_tools_and_inserts_respect_claims() {
        assert!(refused(
            "brand_new_tool",
            json!({"where": {"path": "ServerScriptService.ShopServer"}})
        ));
        assert!(refused(
            "insert_asset",
            json!({"parentPath": "ServerScriptService.ShopServer"})
        ));
        let workspace = [Claim {
            path: "Workspace".into(),
            owner: "a".into(),
            task: None,
            leased: false,
        }];
        assert!(check("insert_asset", &json!({"assetId": "1"}), "b", &workspace).is_some());
    }
}
