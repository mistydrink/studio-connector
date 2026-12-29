use crate::path::InstancePath;
use crate::room::Claim;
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
        }];
        assert!(check("insert_asset", &json!({"assetId": "1"}), "b", &workspace).is_some());
    }
}
