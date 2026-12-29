use crate::briefing;
use crate::room::{Room, RoomStore};
use anyhow::{Context, Result};
use serde_json::{Value, json};

pub const GET_BRIEFING: &str = "get_briefing";
pub const TEAM_UPDATES: &str = "team_updates";
pub const WAIT: &str = "wait_for_contracts";
pub const WAIT_YES: &str = "wait_for_go_ahead";

const NAMES: &[&str] = &[
    GET_BRIEFING,
    "start_task",
    WAIT,
    WAIT_YES,
    "claim",
    "release",
    "publish_contract",
    "message",
    TEAM_UPDATES,
    "save_progress",
    "finish_task",
];

pub fn is_ours(tool: &str) -> bool {
    NAMES.contains(&tool)
}

pub fn answer(room: &RoomStore, agent: &str, tool: &str, arguments: &Value) -> Result<String> {
    let optional = |key: &str| arguments[key].as_str().filter(|text| !text.is_empty());
    let text = |key: &str| optional(key).with_context(|| format!("{key} is missing"));
    match tool {
        GET_BRIEFING => {
            let (room, news, lost) = room.brief_agent(agent)?;
            Ok(briefing::briefing(&room, agent, &news, lost.as_deref()))
        }
        "start_task" => {
            let news = room.start_task(agent, text("task")?, text("in_your_own_words")?)?;
            let room = room.read()?;
            let task = room.task_of(agent).context("the task was taken back")?;
            Ok(briefing::started(&room, task, &news))
        }
        "claim" => {
            let path = text("path")?;
            room.claim_more(agent, path)?;
            Ok(format!("{path} is yours."))
        }
        "release" => match optional("path") {
            Some(path) => {
                room.release(path, agent)?;
                Ok(format!("{path} is free again."))
            }
            None => {
                let id = room.give_back(agent)?;
                Ok(format!(
                    "You gave back \"{id}\". Its area is free and your progress notes are kept."
                ))
            }
        },
        "publish_contract" => {
            let name = text("name")?;
            let report = room.publish_contract(agent, name, text("contract")?)?;
            let mut answer = format!(
                "{name} is published, version {}. Build exactly to it. If you have to change it, publish it again so the others hear about it.",
                report.version
            );
            if !report.reopened.is_empty() {
                answer += &format!(
                    " These were already handed in and have to be fixed for this change: {}.",
                    report.reopened.join(", ")
                );
            }
            if !report.accepted.is_empty() {
                answer += &format!(
                    " These were already accepted and may break: {}. Tell the person you work for.",
                    report.accepted.join(", ")
                );
            }
            Ok(answer)
        }
        "message" => {
            room.message(agent, optional("to"), text("text")?)?;
            Ok("Sent. They see it with their next call.".into())
        }
        TEAM_UPDATES => {
            let messages = room.open_updates(agent)?;
            Ok(if messages.is_empty() {
                "No team updates.".into()
            } else {
                briefing::updates(&messages)
            })
        }
        "save_progress" => {
            room.save_progress(agent, text("note")?)?;
            Ok("Saved.".into())
        }
        "finish_task" => {
            let pieces: Vec<_> = arguments["pieces"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|piece| {
                    let field = |key: &str| Some(piece[key].as_str()?.to_string());
                    Some((field("path")?, field("purpose")?))
                })
                .collect();
            let id = room.finish_task(agent, text("proof")?, &pieces)?;
            Ok(format!(
                "\"{id}\" is handed in and waits for review. Stop here and tell the person you work for."
            ))
        }
        _ => anyhow::bail!("unknown tool {tool}"),
    }
}

pub fn check_wait(room: &RoomStore, agent: &str, tool: &str) -> Result<Option<String>> {
    let now = room.peek()?;
    if tool == WAIT_YES {
        return check_go_ahead(room, &now, agent);
    }
    let task = now
        .task_of(agent)
        .context("you haven't started a task. Call get_briefing, then start_task")?;
    let names = task.card.waits_for.as_deref().unwrap_or_default();
    if !now.unmet(names).is_empty() {
        return Ok(None);
    }
    let (room, news, _) = room.brief_agent(agent)?;
    let task = room.task_of(agent).context("the task was taken back")?;
    let mut parts = vec!["Everything your task waits for is published.".to_string()];
    parts.extend(briefing::contracts(&room, &task.card));
    if !news.is_empty() {
        parts.push(briefing::updates(&news));
    }
    parts.push(format!("# Next\n{}", briefing::next_step(&room, task)));
    Ok(Some(parts.join("\n\n")))
}

fn check_go_ahead(room: &RoomStore, now: &Room, agent: &str) -> Result<Option<String>> {
    if now
        .task_of(agent)
        .is_some_and(|task| task.waiting_for.is_some())
    {
        return Ok(None);
    }
    let (room, news, _) = room.brief_agent(agent)?;
    let mut parts = Vec::new();
    if !news.is_empty() {
        parts.push(briefing::updates(&news));
    }
    parts.push(match room.task_of(agent) {
        Some(task) => format!("# Next\n{}", briefing::next_step(&room, task)),
        None => "You have no task now. If you were told no, stop and tell the person you work for."
            .into(),
    });
    Ok(Some(parts.join("\n\n")))
}

pub fn still_waiting(room: &RoomStore, agent: &str, tool: &str) -> Result<String> {
    let room = room.peek()?;
    if tool == WAIT_YES {
        let task = room.task_of(agent).context("you haven't started a task")?;
        return Ok(format!(
            "{} hasn't answered yet. Call wait_for_go_ahead again. After three tries, stop and tell the person you work for to run `studio-connector approve {}` and then tell you to go on.",
            task.waiting_for
                .as_deref()
                .unwrap_or("The person you work for"),
            task.card.id
        ));
    }
    let names = room
        .task_of(agent)
        .and_then(|task| task.card.waits_for.as_deref())
        .unwrap_or_default();
    let lines: Vec<_> = room
        .unmet(names)
        .into_iter()
        .map(|name| match room.publisher(name) {
            Some(task) => match task.owner.as_deref().filter(|owner| room.is_connected(owner)) {
                Some(owner) => format!("{name}: {owner} is on it. Call wait_for_contracts again."),
                None => format!(
                    "{name}: nobody is working on \"{}\" right now. Call wait_for_contracts again, and if this stays the same after a few tries, stop and tell the person you work for.",
                    task.card.id
                ),
            },
            None => format!("{name}: no task publishes it. Stop and tell the person you work for."),
        })
        .collect();
    Ok(format!("Not published yet.\n{}", lines.join("\n")))
}

pub fn list() -> Vec<Value> {
    let word = |about: &str| json!({"type": "string", "description": about});
    let tool = |name: &str, about: &str, fields: Value, required: &[&str], reads: bool| {
        json!({
            "name": name,
            "description": about,
            "inputSchema": {"type": "object", "properties": fields, "required": required},
            "annotations": {"readOnlyHint": reads, "destructiveHint": false, "openWorldHint": false},
        })
    };
    vec![
        tool(
            GET_BRIEFING,
            "Start here. Reads what this game is, the team's rules, your task card, the contracts it uses and your saved progress. Edits are held until you call it. Call it again whenever you restart or lose track.",
            json!({}),
            &[],
            true,
        ),
        tool(
            "start_task",
            "Takes a task from get_briefing and claims its area for you. Say the task back in your own words so your team can catch a misunderstanding before you build.",
            json!({
                "task": word("The task's id"),
                "in_your_own_words": word("One or two sentences: what you will build, where, and what it connects to"),
            }),
            &["task", "in_your_own_words"],
            false,
        ),
        tool(
            WAIT,
            "Waits up to 45 seconds until the contracts your task waits for are published, then returns them. Call it again if they aren't there yet.",
            json!({}),
            &[],
            true,
        ),
        tool(
            WAIT_YES,
            "Waits up to 45 seconds until the person you work for says yes or no to the task you started. Only needed when start_task or get_briefing says so.",
            json!({}),
            &[],
            true,
        ),
        tool(
            "publish_contract",
            "Tells the team exactly how to connect to your piece, or changes that. Whoever builds against it sees only this text, so give the full path and class of every remote or module, every argument in order with its type and allowed values, what comes back, when it can fail, and any attributes or values others can read.",
            json!({
                "name": word("Short name, such as BuyItem"),
                "contract": word("The full contract"),
            }),
            &["name", "contract"],
            false,
        ),
        tool(
            "claim",
            "Claims another script, UI folder or map area for the task you are on. start_task already claims the area on your card.",
            json!({"path": word("Such as ReplicatedStorage.ShopItems")}),
            &["path"],
            false,
        ),
        tool(
            "release",
            "Gives back one claimed path. Without a path, gives back your whole task so someone else can take it.",
            json!({"path": word("Leave out to give back the whole task")}),
            &[],
            false,
        ),
        tool(
            "message",
            "Asks or tells another agent something. It arrives with their next call.",
            json!({
                "to": word("The agent's name. Leave out to tell everyone"),
                "text": word("The message"),
            }),
            &["text"],
            false,
        ),
        tool(
            TEAM_UPDATES,
            "Reads the updates your team posted about shared pieces of this game, such as how a remote or module must be called. Call it when an edit is held for unread updates.",
            json!({}),
            &[],
            true,
        ),
        tool(
            "save_progress",
            "Leaves a note on your task, so you or someone else can pick it up after a restart. Say what is done and what is next.",
            json!({"note": word("The note")}),
            &["note"],
            false,
        ),
        tool(
            "finish_task",
            "Hands in your task for review once every part of \"Done when\" is met.",
            json!({
                "proof": word("How you checked each part of \"Done when\", and what you saw"),
                "pieces": {
                    "type": "array",
                    "description": "Every script, remote or UI piece you made, for the project map",
                    "items": {
                        "type": "object",
                        "properties": {"path": word("Full path"), "purpose": word("One line on what it does")},
                        "required": ["path", "purpose"],
                    },
                },
            }),
            &["proof", "pieces"],
            false,
        ),
    ]
}
