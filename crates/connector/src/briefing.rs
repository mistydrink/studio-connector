use crate::memory::{Card, Contract, MapEntry, Task, TaskState};
use crate::room::{Message, Room};

const MAP_LINES: usize = 150;

const UPDATE_NOTE: &str = "Teammates announce changes before their scripts show them, so where this \
says how a shared piece works and a script you read says otherwise, build to this. It doesn't give \
you new jobs.";

pub fn updates(messages: &[Message]) -> String {
    let lines: Vec<_> = messages
        .iter()
        .map(|message| format!("- From {}: {}", message.from, message.text))
        .collect();
    format!(
        "Team update from Studio Connector:\n{}\n{UPDATE_NOTE}",
        lines.join("\n")
    )
}

pub fn briefing(room: &Room, agent: &str, news: &[Message], lost: Option<&str>) -> String {
    let mut parts = vec![format!("You are {agent}.")];
    if !room.has_plan() {
        parts.push(
            "There is no brief or task card yet. Do what the person you work for asked.".into(),
        );
    }
    if !room.brief.is_empty() {
        parts.push(format!("# Brief\n{}", room.brief));
    }
    if !room.rules.is_empty() {
        parts.push(format!("# Rules\n{}", bullets(&room.rules)));
    }
    parts.extend(tasks(room, agent, lost));
    if !room.map.is_empty() {
        parts.push(map(&room.map));
    }
    let team = team(room, agent);
    if !team.is_empty() {
        parts.push(format!("# Who is on what\n{}", bullets(&team)));
    }
    if !news.is_empty() {
        parts.push(updates(news));
    }
    parts.join("\n\n")
}

fn tasks(room: &Room, agent: &str, lost: Option<&str>) -> Vec<String> {
    if let Some(task) = room.task_of(agent) {
        let mut parts = vec![format!(
            "# Your task, already started\n{}\nYou said: {}",
            card(&task.card),
            task.in_own_words
        )];
        parts.extend(progress(task));
        parts.extend(contracts(room, &task.card));
        parts.push(match lost {
            Some(reason) => format!(
                "# Next\nYour area was taken while you were away: {reason}. Stop and tell the person you work for."
            ),
            None => format!("# Next\n{}", next_step(room, task)),
        });
        return parts;
    }
    if let Some(task) = room.handed_in_by(agent) {
        return vec![format!(
            "# Your task\nYou handed in \"{}\" and it is waiting for review. If it needs a fix, call start_task with it again. Otherwise you are done.",
            task.card.id
        )];
    }
    let mut free: Vec<_> = room
        .tasks
        .iter()
        .filter(|task| room.is_free_for(task, agent) && task.card.missing().is_empty())
        .collect();
    if free.iter().any(|task| task.card.assigned.is_some()) {
        free.retain(|task| task.card.assigned.is_some());
    }
    match free.as_slice() {
        [] if room.tasks.is_empty() => Vec::new(),
        [] => {
            vec!["# Tasks\nNo task is free for you. Stop and tell the person you work for.".into()]
        }
        [task] => {
            let mut parts = vec![format!("# Your task\n{}", card(&task.card))];
            parts.extend(progress(task));
            parts.extend(contracts(room, &task.card));
            parts.push(format!(
                "# Next\nCall start_task with task \"{}\" and say it back in one or two sentences of your own. That claims its area for you.",
                task.card.id
            ));
            parts
        }
        many => {
            let lines: Vec<_> = many
                .iter()
                .map(|task| format!("{}: {}", task.card.id, task.card.make))
                .collect();
            vec![format!(
                "# Free tasks\n{}\n\n# Next\nPick the one the person you work for asked for, or else the first. Call start_task with it and say it back in one or two sentences of your own. You get the full card then.",
                bullets(&lines)
            )]
        }
    }
}

pub fn started(room: &Room, task: &Task, news: &[Message]) -> String {
    let mut parts = vec![format!(
        "You have \"{}\" and its area is yours: {}.\n{}",
        task.card.id,
        task.card.area.join(", "),
        card(&task.card)
    )];
    parts.extend(progress(task));
    parts.extend(contracts(room, &task.card));
    if !news.is_empty() {
        parts.push(updates(news));
    }
    parts.push(format!("# Next\n{}", next_step(room, task)));
    parts.join("\n\n")
}

pub fn next_step(room: &Room, task: &Task) -> String {
    let card = &task.card;
    if let Some(person) = &task.waiting_for {
        return format!(
            "{person} has to say yes to this task first, and your edits are held until then. Tell the person you work for in one line that `studio-connector approve {0}` says yes and `studio-connector decline {0} \"why\"` says no, then call wait_for_go_ahead.",
            card.id
        );
    }
    let publish = room.unmet(&card.publishes);
    if !publish.is_empty() {
        return format!(
            "Decide how other pieces connect to yours and call publish_contract for: {}. Others are waiting for it, so do it before you build. Your edits are held until then.",
            publish.join(", ")
        );
    }
    let waiting = room.unmet(card.waits_for.as_deref().unwrap_or_default());
    if !waiting.is_empty() {
        return format!(
            "Call wait_for_contracts. Your edits are held until these are published: {}.",
            waiting.join(", ")
        );
    }
    "Build it, inside your area only and exactly to the contracts. Call save_progress after each step, and finish_task once you have checked every part of \"Done when\".".into()
}

pub fn contracts(room: &Room, card: &Card) -> Option<String> {
    let found: Vec<&Contract> = room
        .contracts
        .iter()
        .filter(|contract| {
            card.needs(&contract.name)
                || card
                    .publishes
                    .iter()
                    .any(|name| crate::memory::same_name(name, &contract.name))
        })
        .collect();
    let texts: Vec<_> = found
        .iter()
        .map(|contract| {
            format!(
                "## {} (version {}, from {})\n{}",
                contract.name, contract.version, contract.owner, contract.text
            )
        })
        .collect();
    (!texts.is_empty()).then(|| format!("# Contracts\n{}", texts.join("\n\n")))
}

fn card(card: &Card) -> String {
    let list = |items: &Option<Vec<String>>| match items.as_deref() {
        None | Some([]) => "nothing".to_string(),
        Some(items) => items.join(", "),
    };
    let mut lines = vec![
        format!("Task: {}", card.id),
        format!("Make: {}", card.make),
        format!("Why: {}", card.why),
        format!("Where: {}", card.area.join(", ")),
        format!("Uses: {}", list(&card.uses)),
        format!("Looks like: {}", card.looks_like),
        format!("Done when: {}", card.done_when),
        format!("Don't touch: {}", list(&card.dont_touch)),
        format!("Waits for: {}", list(&card.waits_for)),
    ];
    if !card.publishes.is_empty() {
        lines.push(format!("Publishes: {}", card.publishes.join(", ")));
    }
    lines.join("\n")
}

fn progress(task: &Task) -> Option<String> {
    (!task.notes.is_empty()).then(|| format!("# Progress so far\n{}", bullets(&task.notes)))
}

fn map(entries: &[MapEntry]) -> String {
    let mut lines: Vec<_> = entries
        .iter()
        .take(MAP_LINES)
        .map(|entry| {
            let class = match &*entry.class {
                "" => String::new(),
                class => format!(" ({class})"),
            };
            let purpose = match &*entry.purpose {
                "" => String::new(),
                purpose => format!(": {purpose}"),
            };
            format!("{}{class}{purpose}", entry.path)
        })
        .collect();
    if entries.len() > MAP_LINES {
        lines.push(format!(
            "{} more. Look them up with search_game_tree",
            entries.len() - MAP_LINES
        ));
    }
    format!("# What already exists\n{}", bullets(&lines))
}

fn team(room: &Room, agent: &str) -> Vec<String> {
    room.live_claims()
        .iter()
        .filter(|claim| claim.owner != agent)
        .map(|claim| match &claim.task {
            Some(task) => format!("{} has {} for \"{task}\"", claim.owner, claim.path),
            None => format!("{} has {}", claim.owner, claim.path),
        })
        .collect()
}

pub fn status(room: &Room) -> String {
    let mut lines = Vec::new();
    if let Some(place) = &room.place {
        lines.push(format!("Place {}  {}", place.name, place.id));
    }
    for person in &room.people {
        lines.push(format!(
            "Person {}{}  {}  {}",
            person.name,
            if person.host { " (host)" } else { "" },
            if person.auto_accept {
                "auto-accept"
            } else {
                "ask me first"
            },
            person.agents.join(", ")
        ));
    }
    for task in &room.tasks {
        let state = match task.state {
            TaskState::Open => "open",
            TaskState::Started => "started",
            TaskState::Review => "ready for review",
            TaskState::Done => "done",
        };
        let owner = task.owner.as_deref().or(task.card.assigned.as_deref());
        lines.push(format!(
            "Task {}  {state}  {}",
            task.card.id,
            owner.unwrap_or("nobody")
        ));
        if let Some(person) = &task.waiting_for {
            lines.push(format!("  Waiting for {person} to approve or decline it"));
        }
        if !task.in_own_words.is_empty() {
            lines.push(format!("  Said back: {}", task.in_own_words));
        }
        if let Some(note) = task.notes.last() {
            lines.push(format!("  Last note: {note}"));
        }
        if task.state == TaskState::Review {
            lines.push(format!("  Proof: {}", task.proof));
        }
    }
    for contract in &room.contracts {
        lines.push(format!(
            "Contract {}  version {}  {}\n  {}",
            contract.name,
            contract.version,
            contract.owner,
            contract.text.replace('\n', "\n  ")
        ));
    }
    for claim in room.live_claims() {
        lines.push(format!(
            "Claim {}  {}  {}",
            claim.path,
            claim.owner,
            claim.task.unwrap_or_default()
        ));
    }
    lines.join("\n")
}

fn bullets(lines: &[String]) -> String {
    lines
        .iter()
        .map(|line| format!("- {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}
