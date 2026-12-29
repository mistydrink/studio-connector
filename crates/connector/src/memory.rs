use crate::path::InstancePath;
use crate::room::{Claim, Message, Room, after};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const KEPT_NOTES: usize = 20;
const KEPT_UPDATES: usize = 20;

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Card {
    pub id: String,
    pub make: String,
    pub why: String,
    #[serde(rename = "where")]
    pub area: Vec<String>,
    pub uses: Option<Vec<String>>,
    pub looks_like: String,
    pub done_when: String,
    pub dont_touch: Option<Vec<String>>,
    pub waits_for: Option<Vec<String>>,
    pub publishes: Vec<String>,
    #[serde(rename = "for", skip_serializing_if = "Option::is_none")]
    pub assigned: Option<String>,
}

impl Card {
    pub fn missing(&self) -> Vec<&'static str> {
        [
            ("make", self.make.trim().is_empty()),
            ("why", self.why.trim().is_empty()),
            ("where", self.area.is_empty()),
            ("uses", self.uses.is_none()),
            ("looks_like", self.looks_like.trim().is_empty()),
            ("done_when", self.done_when.trim().is_empty()),
            ("dont_touch", self.dont_touch.is_none()),
            ("waits_for", self.waits_for.is_none()),
        ]
        .into_iter()
        .filter_map(|(field, missing)| missing.then_some(field))
        .collect()
    }

    pub fn needs(&self, contract: &str) -> bool {
        let lists = [&self.uses, &self.waits_for];
        lists
            .into_iter()
            .flatten()
            .flatten()
            .any(|entry| same_name(entry, contract))
    }

    fn publishes(&self, contract: &str) -> bool {
        self.publishes.iter().any(|name| same_name(name, contract))
    }
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TaskState {
    #[default]
    Open,
    Started,
    Review,
    Done,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Task {
    pub card: Card,
    pub state: TaskState,
    pub owner: Option<String>,
    pub in_own_words: String,
    pub notes: Vec<String>,
    pub proof: String,
    pub added_by: Option<String>,
    pub waiting_for: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Contract {
    pub name: String,
    pub owner: String,
    pub text: String,
    pub version: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapEntry {
    pub path: String,
    pub class: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub purpose: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Plan {
    pub brief: Option<String>,
    pub rules: Option<Vec<String>>,
    pub task: Vec<Card>,
}

pub fn contract_name(text: &str) -> &str {
    let text = text.trim();
    let end = text.find(|c: char| !(c.is_alphanumeric() || "_.-".contains(c)));
    &text[..end.unwrap_or(text.len())]
}

pub fn same_name(one: &str, other: &str) -> bool {
    let (one, other) = (contract_name(one), contract_name(other));
    !one.is_empty() && one.eq_ignore_ascii_case(other)
}

impl Room {
    pub fn has_plan(&self) -> bool {
        !self.brief.is_empty() || !self.rules.is_empty() || !self.tasks.is_empty()
    }

    pub fn task_of(&self, agent: &str) -> Option<&Task> {
        self.task_in(agent, TaskState::Started)
    }

    pub fn handed_in_by(&self, agent: &str) -> Option<&Task> {
        self.task_in(agent, TaskState::Review)
    }

    fn task_in(&self, agent: &str, state: TaskState) -> Option<&Task> {
        self.tasks
            .iter()
            .find(|task| task.state == state && task.owner.as_deref() == Some(agent))
    }

    pub fn is_free_for(&self, task: &Task, agent: &str) -> bool {
        let assigned = task.card.assigned.as_deref();
        let person = self.person_of(agent).map(|person| &*person.name);
        assigned.is_none_or(|name| name == agent || Some(name) == person)
            && match task.state {
                TaskState::Open => true,
                TaskState::Started => {
                    let owner = task.owner.as_deref().unwrap_or("");
                    owner == agent || !self.is_connected(owner)
                }
                TaskState::Review => task.owner.as_deref() == Some(agent),
                TaskState::Done => false,
            }
    }

    pub fn contract(&self, name: &str) -> Option<&Contract> {
        self.contracts
            .iter()
            .find(|contract| same_name(&contract.name, name))
    }

    pub fn publisher(&self, name: &str) -> Option<&Task> {
        self.tasks.iter().find(|task| task.card.publishes(name))
    }

    pub fn unmet<'a>(&self, names: &'a [String]) -> Vec<&'a str> {
        names
            .iter()
            .filter(|name| self.contract(name).is_none())
            .map(String::as_str)
            .collect()
    }

    pub fn open_messages(&mut self, agent: &str) -> Vec<Message> {
        let mut messages = after(self, &self.read, agent);
        if let Some(last) = self.messages.last() {
            self.seen.insert(agent.to_string(), last.id);
            self.read.insert(agent.to_string(), last.id);
        }
        messages.split_off(messages.len().saturating_sub(KEPT_UPDATES))
    }

    pub(crate) fn position(&self, id: &str) -> Result<usize> {
        self.tasks
            .iter()
            .position(|task| task.card.id.eq_ignore_ascii_case(id.trim()))
            .with_context(|| {
                let ids: Vec<_> = self.tasks.iter().map(|task| &*task.card.id).collect();
                format!(
                    "there is no task \"{id}\". The tasks are: {}",
                    ids.join(", ")
                )
            })
    }

    fn own_task(&mut self, agent: &str) -> Result<&mut Task> {
        self.tasks
            .iter_mut()
            .find(|task| task.state == TaskState::Started && task.owner.as_deref() == Some(agent))
            .context("you haven't started a task. Call get_briefing, then start_task")
    }

    fn claim_area(&mut self, id: &str, area: &[String], agent: &str) -> Result<()> {
        area.iter().try_for_each(|path| {
            self.add_claim(Claim {
                path: path.clone(),
                owner: agent.to_string(),
                task: Some(id.to_string()),
                leased: true,
            })
        })
    }

    pub(crate) fn drop_claims(&mut self, id: &str) {
        self.claims
            .retain(|claim| !(claim.leased && claim.task.as_deref() == Some(id)));
    }

    pub fn note_on_map(&mut self, path: &str, class: &str, purpose: &str) {
        let wanted = InstancePath::parse(path);
        if wanted.is_empty() {
            return;
        }
        let known = self
            .map
            .iter_mut()
            .find(|entry| InstancePath::parse(&entry.path) == wanted);
        match known {
            Some(entry) => {
                if !purpose.is_empty() {
                    entry.purpose = purpose.to_string();
                }
                if !class.is_empty() {
                    entry.class = class.to_string();
                }
            }
            None => self.map.push(MapEntry {
                path: path.trim().trim_start_matches("game.").to_string(),
                class: class.to_string(),
                purpose: purpose.to_string(),
            }),
        }
    }
}

impl Room {
    pub(crate) fn apply_plan(&mut self, plan: &Plan, person: Option<&str>) -> Result<Vec<String>> {
        let room = self;
        let (own, others): (Vec<_>, Vec<_>) = std::mem::take(&mut room.tasks)
            .into_iter()
            .partition(|task| person.is_none() || task.added_by.as_deref() == person);
        for task in &others {
            if let Some(card) = plan
                .task
                .iter()
                .find(|card| card.id.eq_ignore_ascii_case(&task.card.id))
            {
                bail!(
                    "{} is a card {} added. Give yours another id",
                    card.id,
                    task.added_by.as_deref().unwrap_or("someone else")
                );
            }
        }
        let cards: Vec<_> = others
            .iter()
            .map(|task| &task.card)
            .chain(&plan.task)
            .collect();
        check_plan(&cards, room)?;
        room.tasks = own;
        let mut report = Vec::new();
        if let Some(brief) = plan.brief.as_deref().map(str::trim) {
            if !room.brief.is_empty() && room.brief != brief {
                let news = format!("The brief changed. It is now: {brief}");
                room.post("the plan", None, &news);
            }
            room.brief = brief.to_string();
        }
        if let Some(rules) = &plan.rules {
            if !room.rules.is_empty() && room.rules != *rules {
                let news = format!("The rules changed. They are now: {}", rules.join(" / "));
                room.post("the plan", None, &news);
            }
            room.rules.clone_from(rules);
        }

        let mut tasks = Vec::new();
        for card in &plan.task {
            let old = room.tasks.iter().position(|task| task.card.id == card.id);
            let mut task = old.map(|at| room.tasks.remove(at)).unwrap_or_default();
            let working = matches!(task.state, TaskState::Started | TaskState::Review);
            if working && task.card != *card {
                if task.card.area != card.area || !card.missing().is_empty() {
                    bail!(
                        "{} is being worked on, so its where can't change and it can't have empty fields. Take it back first with send-back --reopen",
                        card.id
                    );
                }
                room.post(
                    "the plan",
                    task.owner.clone(),
                    &format!(
                        "Your task card \"{}\" changed. Call get_briefing to read it.",
                        card.id
                    ),
                );
                let owner = task.owner.as_deref().unwrap_or_default();
                task.waiting_for = room.must_ask(owner, person);
            }
            task.card = card.clone();
            task.added_by = person.map(str::to_string);
            tasks.push(task);
            let missing = card.missing();
            if !missing.is_empty() {
                report.push(format!(
                    "{} can't start yet, fill in: {}",
                    card.id,
                    missing.join(", ")
                ));
            }
        }
        if let Some(busy) = room
            .tasks
            .iter()
            .find(|task| matches!(task.state, TaskState::Started | TaskState::Review))
        {
            bail!(
                "{} is being worked on, so it can't be left out of the plan",
                busy.card.id
            );
        }
        room.tasks = others;
        room.tasks.extend(tasks);
        Ok(report)
    }

    pub(crate) fn start_task(
        &mut self,
        agent: &str,
        id: &str,
        in_own_words: &str,
    ) -> Result<Vec<Message>> {
        if in_own_words.split_whitespace().count() < 5 {
            bail!(
                "say the task back in one or two sentences of your own, so your team can see you understood it"
            );
        }
        let room = self;
        let at = room.position(id)?;
        if let Some(current) = room
            .task_of(agent)
            .filter(|t| t.card.id != room.tasks[at].card.id)
        {
            bail!(
                "you are still on \"{}\". Finish it or give it back with release first",
                current.card.id
            );
        }
        let task = room.tasks[at].clone();
        if !room.is_free_for(&task, agent) {
            bail!(
                "\"{}\" is {}. Pick another task, or stop and tell the person you work for",
                task.card.id,
                match (task.state, &task.owner, &task.card.assigned) {
                    (TaskState::Done, ..) => "already done".to_string(),
                    (_, Some(owner), _) => format!("taken by {owner}"),
                    (_, _, Some(name)) => format!("meant for {name}"),
                    _ => "not free".to_string(),
                }
            );
        }
        let missing = task.card.missing();
        if !missing.is_empty() {
            bail!(
                "\"{}\" can't start because its card is not filled in: {}. Tell the person you work for",
                task.card.id,
                missing.join(", ")
            );
        }
        let waiting_for = if task.owner.as_deref() == Some(agent) {
            task.waiting_for
        } else {
            room.drop_claims(&task.card.id);
            room.must_ask(agent, task.added_by.as_deref())
        };
        room.claim_area(&task.card.id, &task.card.area, agent)?;
        let task = &mut room.tasks[at];
        task.state = TaskState::Started;
        task.owner = Some(agent.to_string());
        task.in_own_words = in_own_words.trim().to_string();
        task.waiting_for = waiting_for;
        Ok(room.open_messages(agent))
    }

    pub(crate) fn brief_agent(
        &mut self,
        agent: &str,
    ) -> Result<(Room, Vec<Message>, Option<String>)> {
        let room = self;
        let mut lost = None;
        if let Some(card) = room.task_of(agent).map(|task| task.card.clone()) {
            lost = room
                .clone()
                .claim_area(&card.id, &card.area, agent)
                .err()
                .map(|error| error.to_string());
            if lost.is_none() {
                room.claim_area(&card.id, &card.area, agent)?;
            }
        }
        let messages = room.open_messages(agent);
        Ok((room.clone(), messages, lost))
    }

    pub(crate) fn claim_more(&mut self, agent: &str, path: &str) -> Result<()> {
        let room = self;
        room.check_go_ahead(agent)?;
        let task = room.task_of(agent).map(|task| task.card.id.clone());
        if task.is_none() && room.has_plan() {
            room.own_task(agent)?;
        }
        room.add_claim(Claim {
            path: path.trim().to_string(),
            owner: agent.to_string(),
            task,
            leased: true,
        })
    }

    pub(crate) fn give_back(&mut self, agent: &str) -> Result<String> {
        let room = self;
        let task = room.own_task(agent)?;
        task.state = TaskState::Open;
        task.owner = None;
        task.waiting_for = None;
        let id = task.card.id.clone();
        room.drop_claims(&id);
        Ok(id)
    }

    fn check_go_ahead(&self, agent: &str) -> Result<()> {
        if let Some(task) = self.task_of(agent)
            && let Some(person) = &task.waiting_for
        {
            bail!(
                "{person} hasn't said yes to \"{}\" yet. Call wait_for_go_ahead",
                task.card.id
            );
        }
        Ok(())
    }

    pub(crate) fn publish_contract(
        &mut self,
        agent: &str,
        name: &str,
        text: &str,
    ) -> Result<PublishReport> {
        let name = contract_name(name).to_string();
        if name.is_empty() || text.trim().is_empty() {
            bail!("a contract needs a name, such as BuyItem, and a text that says how to use it");
        }
        if text.trim().eq_ignore_ascii_case(&name) {
            bail!(
                "that text only repeats the name. Say exactly how to connect: the full path and class, every argument in order, and what comes back"
            );
        }
        let room = self;
        room.check_go_ahead(agent)?;
        let mine = match room.publisher(&name) {
            Some(task) => task.owner.as_deref() == Some(agent),
            None => {
                room.own_task(agent)?;
                room.contract(&name).is_none_or(|old| old.owner == agent)
            }
        };
        if !mine {
            bail!("{name} belongs to someone else. Ask them for the change with message");
        }
        let text = text.trim().to_string();
        let old = room.contract(&name).cloned();
        if old.as_ref().is_some_and(|old| old.text == text) {
            return Ok(PublishReport {
                version: old.map_or(1, |old| old.version),
                ..Default::default()
            });
        }
        let version = old.map_or(1, |old| old.version + 1);
        room.contracts.retain(|old| !same_name(&old.name, &name));
        room.contracts.push(Contract {
            name: name.clone(),
            owner: agent.to_string(),
            text: text.clone(),
            version,
        });
        let news = if version == 1 {
            format!("The contract {name} is published: {text}")
        } else {
            format!("The contract {name} changed (version {version}). It is now: {text}")
        };
        let mut report = PublishReport {
            version,
            ..Default::default()
        };
        let mut told = Vec::new();
        for task in &mut room.tasks {
            let Some(owner) = task.owner.clone().filter(|owner| owner != agent) else {
                continue;
            };
            if !task.card.needs(&name) {
                continue;
            }
            match task.state {
                TaskState::Started => {}
                TaskState::Review => {
                    task.state = TaskState::Started;
                    task.notes.push(format!(
                        "Reopened: {name} changed to version {version} after this was handed in."
                    ));
                    report.reopened.push(task.card.id.clone());
                }
                TaskState::Done => {
                    report.accepted.push(task.card.id.clone());
                    continue;
                }
                TaskState::Open => continue,
            }
            told.push(owner);
        }
        for owner in told {
            room.post(agent, Some(owner), &news);
        }
        Ok(report)
    }

    pub(crate) fn message(&mut self, from: &str, to: Option<&str>, text: &str) -> Result<()> {
        if text.trim().is_empty() {
            bail!("the message is empty");
        }
        let room = self;
        let known: BTreeSet<String> = room
            .agents
            .keys()
            .cloned()
            .chain(room.claims.iter().map(|claim| claim.owner.clone()))
            .chain(room.tasks.iter().filter_map(|task| task.owner.clone()))
            .chain(
                room.tasks
                    .iter()
                    .filter_map(|task| task.card.assigned.clone()),
            )
            .collect();
        if let Some(name) = to.filter(|name| !known.contains(*name)) {
            let names: Vec<_> = known.iter().map(String::as_str).collect();
            bail!(
                "nobody here is called {name}. The names are: {}",
                names.join(", ")
            );
        }
        room.post(from, to.map(str::to_string), text.trim());
        Ok(())
    }

    pub(crate) fn save_progress(&mut self, agent: &str, note: &str) -> Result<()> {
        if note.trim().is_empty() {
            bail!("the note is empty");
        }
        let room = self;
        let notes = &mut room.own_task(agent)?.notes;
        notes.push(note.trim().to_string());
        notes.drain(..notes.len().saturating_sub(KEPT_NOTES));
        Ok(())
    }

    pub(crate) fn finish_task(
        &mut self,
        agent: &str,
        proof: &str,
        pieces: &[(String, String)],
    ) -> Result<String> {
        if proof.trim().is_empty() {
            bail!("say how you checked each part of \"Done when\", with the output you saw");
        }
        let room = self;
        if !after(room, &room.read, agent).is_empty() {
            bail!(
                "there are team updates you haven't read, and they can affect your work. Call team_updates, fix what needs it, then finish"
            );
        }
        room.check_go_ahead(agent)?;
        let card = room.own_task(agent)?.card.clone();
        let unpublished = room.unmet(&card.publishes);
        if !unpublished.is_empty() {
            bail!("publish these contracts first: {}", unpublished.join(", "));
        }
        let waiting = room.unmet(card.waits_for.as_deref().unwrap_or_default());
        if !waiting.is_empty() {
            bail!(
                "this task needs contracts that aren't published yet: {}. Call wait_for_contracts",
                waiting.join(", ")
            );
        }
        for (path, purpose) in pieces {
            room.note_on_map(path, "", purpose);
        }
        let task = room.own_task(agent)?;
        task.state = TaskState::Review;
        task.proof = proof.trim().to_string();
        Ok(card.id)
    }

    fn check_reviewer(&self, at: usize, person: Option<&str>) -> Result<()> {
        let task = &self.tasks[at];
        match (person, task.added_by.as_deref()) {
            (Some(person), Some(added_by)) if person != added_by => bail!(
                "{added_by} added {}, so {added_by} reviews it",
                task.card.id
            ),
            _ => Ok(()),
        }
    }

    pub(crate) fn accept(&mut self, id: &str, person: Option<&str>) -> Result<()> {
        let room = self;
        let at = room.position(id)?;
        room.check_reviewer(at, person)?;
        let task = &mut room.tasks[at];
        if task.state != TaskState::Review {
            bail!("{} has not been handed in", task.card.id);
        }
        task.state = TaskState::Done;
        let (id, owner) = (task.card.id.clone(), task.owner.clone());
        room.drop_claims(&id);
        room.post(
            "the reviewer",
            owner,
            &format!("\"{id}\" was accepted. Its area is free again."),
        );
        Ok(())
    }

    pub(crate) fn send_back(
        &mut self,
        id: &str,
        reason: &str,
        reopen: bool,
        person: Option<&str>,
    ) -> Result<()> {
        let room = self;
        let at = room.position(id)?;
        room.check_reviewer(at, person)?;
        let task = &mut room.tasks[at];
        if task.state == TaskState::Open {
            bail!("{} has not been started", task.card.id);
        }
        let (id, owner) = (task.card.id.clone(), task.owner.clone());
        task.notes.push(format!("Sent back: {reason}"));
        if reopen {
            task.state = TaskState::Open;
            task.owner = None;
            task.waiting_for = None;
            room.drop_claims(&id);
            room.post(
                "the reviewer",
                owner,
                &format!("\"{id}\" was taken back, so stop working on it: {reason}"),
            );
        } else {
            task.state = TaskState::Started;
            room.post(
                "the reviewer",
                owner,
                &format!("\"{id}\" was sent back: {reason}"),
            );
        }
        Ok(())
    }

    pub(crate) fn replace_map(&mut self, found: Vec<MapEntry>) -> Result<usize> {
        let room = self;
        let old = std::mem::take(&mut room.map);
        for entry in found {
            let path = InstancePath::parse(&entry.path);
            let purpose = old
                .iter()
                .find(|old| InstancePath::parse(&old.path) == path)
                .map(|old| old.purpose.clone())
                .unwrap_or_default();
            room.map.push(MapEntry { purpose, ..entry });
        }
        Ok(room.map.len())
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct PublishReport {
    pub version: u64,
    pub reopened: Vec<String>,
    pub accepted: Vec<String>,
}

fn check_plan(cards: &[&Card], room: &Room) -> Result<()> {
    let mut ids = BTreeSet::new();
    for card in cards {
        if card.id.trim().is_empty() {
            bail!("every task needs an id");
        }
        if !ids.insert(card.id.to_lowercase()) {
            bail!("two tasks are called {}", card.id);
        }
        for name in &card.publishes {
            let others = cards.iter().filter(|other| other.publishes(name));
            if others.count() > 1 {
                bail!("more than one task publishes {name}");
            }
        }
        for name in card.waits_for.iter().flatten() {
            if card.publishes(name) {
                bail!("{} waits for {name}, which it publishes itself", card.id);
            }
            let published = cards.iter().any(|other| other.publishes(name));
            if !published && room.contract(name).is_none() {
                bail!(
                    "{} waits for {name}, but no task lists it under publishes",
                    card.id
                );
            }
        }
    }
    let mut done: BTreeSet<&str> = BTreeSet::new();
    loop {
        let ready: Vec<_> = cards
            .iter()
            .filter(|card| !done.contains(&*card.id))
            .filter(|card| {
                card.waits_for.iter().flatten().all(|name| {
                    cards
                        .iter()
                        .find(|other| other.publishes(name))
                        .is_none_or(|other| done.contains(&*other.id))
                })
            })
            .map(|card| &*card.id)
            .collect();
        if ready.is_empty() {
            break;
        }
        done.extend(ready);
    }
    let stuck: Vec<_> = cards
        .iter()
        .map(|card| &*card.id)
        .filter(|id| !done.contains(id))
        .collect();
    if !stuck.is_empty() {
        bail!("these tasks wait on each other: {}", stuck.join(", "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room::RoomStore;

    const PLAN: &str = r#"
        brief = "A shop game"
        rules = ["Use tabs"]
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
        [[task]]
        id = "window"
        make = "Shop window"
        why = "Players need to buy"
        where = ["StarterGui.Shop"]
        uses = ["BuyItem(itemId) from the server"]
        looks_like = "Dark panel"
        done_when = "Buttons buy"
        dont_touch = ["ServerScriptService"]
        waits_for = ["BuyItem"]
    "#;
    const WORDS: &str = "I will build the piece on my card";

    fn planned() -> (tempfile::TempDir, RoomStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = RoomStore::new(dir.path());
        assert!(store.apply_plan(&plan(PLAN)).unwrap().is_empty());
        store.renew("a").unwrap();
        store.renew("b").unwrap();
        (dir, store)
    }

    fn plan(text: &str) -> Plan {
        toml::from_str(text).unwrap()
    }

    fn leave(store: &RoomStore, agent: &str) {
        store
            .update(|room| {
                room.agents.insert(agent.into(), 0);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn a_card_with_empty_fields_cannot_start() {
        let (_dir, store) = planned();
        let report = store
            .apply_plan(&plan(&PLAN.replace("why = \"Coins need a use\"", "")))
            .unwrap();
        assert!(report[0].contains("why"));
        let error = store.start_task("a", "server", WORDS).unwrap_err();
        assert!(error.to_string().contains("why"));
        assert!(store.read().unwrap().claims.is_empty());
    }

    #[test]
    fn a_task_goes_to_one_agent_and_needs_a_repeat_back() {
        let (_dir, store) = planned();
        assert!(store.start_task("a", "server", "ok").is_err());
        store.start_task("a", "server", WORDS).unwrap();
        assert!(store.start_task("b", "server", WORDS).is_err());
        assert!(store.start_task("a", "window", WORDS).is_err());
        assert_eq!(store.read().unwrap().claims[0].owner, "a");
    }

    #[test]
    fn claims_expire_and_the_next_agent_gets_the_notes() {
        let (_dir, store) = planned();
        store.start_task("a", "server", WORDS).unwrap();
        store.save_progress("a", "remote is made").unwrap();
        leave(&store, "a");
        assert!(store.read().unwrap().live_claims().is_empty());
        store.start_task("b", "server", WORDS).unwrap();
        let room = store.read().unwrap();
        assert_eq!(room.task_of("b").unwrap().notes, ["remote is made"]);
        assert_eq!(room.claims.len(), 1);
        store.renew("a").unwrap();
        assert!(store.save_progress("a", "still here").is_err());
        assert!(store.read().unwrap().task_of("a").is_none());
    }

    #[test]
    fn work_in_review_stays_claimed_until_accepted() {
        let (_dir, store) = planned();
        store.start_task("a", "server", WORDS).unwrap();
        assert!(store.finish_task("a", "it works", &[]).is_err());
        store
            .publish_contract("a", "BuyItem", "FireServer(itemId)")
            .unwrap();
        store.finish_task("a", "it works", &[]).unwrap();
        leave(&store, "a");
        assert_eq!(store.read().unwrap().live_claims().len(), 1);
        store.accept("server").unwrap();
        assert!(store.read().unwrap().claims.is_empty());
    }

    #[test]
    fn a_changed_contract_reopens_work_built_on_it() {
        let (_dir, store) = planned();
        store.start_task("a", "server", WORDS).unwrap();
        store.start_task("b", "window", WORDS).unwrap();
        assert!(store.publish_contract("b", "BuyItem", "mine").is_err());
        assert!(store.publish_contract("a", "BuyItem", "buyitem ").is_err());
        store.publish_contract("a", "BuyItem", "one").unwrap();
        assert!(store.finish_task("b", "works", &[]).is_err());
        store.open_updates("b").unwrap();
        store.finish_task("b", "works", &[]).unwrap();
        let report = store.publish_contract("a", "BuyItem", "two").unwrap();
        assert_eq!((report.version, report.reopened.len()), (2, 1));
        assert!(store.read().unwrap().task_of("b").is_some());
        assert!(store.has_unread("b").unwrap());
    }

    #[test]
    fn plans_that_cannot_finish_are_refused() {
        let (_dir, store) = planned();
        let circle =
            PLAN.replacen("waits_for = []", "waits_for = [\"Open\"]", 1) + "publishes = [\"Open\"]";
        let error = store.apply_plan(&plan(&circle)).unwrap_err().to_string();
        assert!(error.contains("wait on each other"), "{error}");
        let nobody = PLAN.replace("publishes = [\"BuyItem\"]", "");
        assert!(store.apply_plan(&plan(&nobody)).is_err());
    }

    #[test]
    fn a_new_plan_keeps_work_and_tells_agents() {
        let (_dir, store) = planned();
        store.start_task("a", "server", WORDS).unwrap();
        store
            .apply_plan(&plan(&PLAN.replace("A shop game", "A pet game")))
            .unwrap();
        assert!(store.read().unwrap().task_of("a").is_some());
        assert!(
            store.open_updates("a").unwrap()[0]
                .text
                .contains("pet game")
        );
        assert!(store.apply_plan(&plan("brief = \"x\"")).is_err());
    }
}
