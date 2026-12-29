use crate::memory::TaskState;
use crate::room::{Claim, Room};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

const TAKEN_BY_THE_APP: &[&str] = &["the plan", "the reviewer", "the room"];
const LONGEST_NAME: usize = 40;
const MOST_AGENTS: usize = 20;
const MOST_PEOPLE: usize = 50;

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Person {
    pub name: String,
    pub host: bool,
    pub auto_accept: bool,
    pub agents: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Place {
    pub id: u64,
    pub name: String,
}

fn same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

fn check_name(name: &str) -> Result<()> {
    if name.is_empty() || name != name.trim() || name.chars().count() > LONGEST_NAME {
        bail!("a name needs 1 to {LONGEST_NAME} characters, without spaces around it");
    }
    if name.chars().any(char::is_control) || TAKEN_BY_THE_APP.iter().any(|used| same(used, name)) {
        bail!("the name \"{name}\" can't be used, pick another");
    }
    Ok(())
}

impl Room {
    pub fn person(&self, name: &str) -> Option<&Person> {
        self.people.iter().find(|person| person.name == name)
    }

    pub fn person_of(&self, agent: &str) -> Option<&Person> {
        self.people
            .iter()
            .find(|person| person.agents.iter().any(|own| same(own, agent)))
    }

    pub fn join(&mut self, name: &str) -> Result<()> {
        check_name(name)?;
        if self.people.len() >= MOST_PEOPLE {
            bail!("the room is full");
        }
        if self.people.iter().any(|person| same(&person.name, name)) {
            bail!("someone in the room is already called {name}, pick another name");
        }
        if self.person_of(name).is_some() {
            bail!("an agent in the room is already called {name}, pick another name");
        }
        self.people.push(Person {
            name: name.to_string(),
            host: self.people.is_empty(),
            ..Default::default()
        });
        Ok(())
    }

    pub fn leave(&mut self, name: &str) -> Result<()> {
        let at = self
            .people
            .iter()
            .position(|person| same(&person.name, name))
            .with_context(|| format!("nobody in the room is called {name}"))?;
        let gone = self.people.remove(at);
        if gone.host
            && let Some(next) = self.people.first_mut()
        {
            next.host = true;
        }
        let host = self.people.iter().find(|person| person.host);
        let host = host.map(|person| person.name.clone());
        for task in &mut self.tasks {
            if task.added_by.as_ref() == Some(&gone.name) {
                task.added_by.clone_from(&host);
            }
            let theirs = task
                .owner
                .as_ref()
                .is_some_and(|owner| gone.agents.iter().any(|agent| same(agent, owner)));
            if theirs && task.state == TaskState::Started {
                task.state = TaskState::Open;
                task.owner = None;
                task.waiting_for = None;
            }
        }
        let tasks = &self.tasks;
        self.claims.retain(|claim| {
            !gone.agents.iter().any(|agent| same(agent, &claim.owner))
                || tasks.iter().any(|task| {
                    task.state == TaskState::Review && claim.task.as_deref() == Some(&task.card.id)
                })
        });
        Ok(())
    }

    pub(crate) fn admit(&mut self, agent: &str, person: &str) -> Result<()> {
        if let Some(owner) = self.person_of(agent) {
            if owner.name == person {
                return Ok(());
            }
            bail!(
                "{} already has an agent called {agent}. Start yours with another --agent name",
                owner.name
            );
        }
        check_name(agent)?;
        let other = |one: &&Person| one.name != person && same(&one.name, agent);
        if self.people.iter().any(|one| other(&one)) {
            bail!("{agent} is a person in this room. Start your agent with another --agent name");
        }
        let person = self.people.iter_mut().find(|one| one.name == person);
        let person = person.context("you are not in this room any more")?;
        if person.agents.len() >= MOST_AGENTS {
            bail!("one person can have at most {MOST_AGENTS} agents in a room");
        }
        person.agents.push(agent.to_string());
        Ok(())
    }

    pub(crate) fn must_ask(&self, agent: &str, added_by: Option<&str>) -> Option<String> {
        self.person_of(agent)
            .filter(|person| !person.auto_accept && added_by != Some(&person.name))
            .map(|person| person.name.clone())
    }

    pub(crate) fn may_release(&self, claim: &Claim, person: Option<&str>) -> bool {
        let Some(person) = person else { return true };
        self.person(person).is_some_and(|person| person.host)
            || self
                .person_of(&claim.owner)
                .is_some_and(|owner| owner.name == person)
    }

    pub(crate) fn answer_task(
        &mut self,
        id: &str,
        yes: bool,
        reason: &str,
        person: Option<&str>,
    ) -> Result<()> {
        let at = self.position(id)?;
        let task = &self.tasks[at];
        let id = task.card.id.clone();
        let Some(asked) = task.waiting_for.clone() else {
            bail!("{id} isn't waiting for a yes");
        };
        if person.is_some_and(|person| person != asked) {
            bail!("{id} is waiting for {asked}, not for you");
        }
        let owner = task.owner.clone();
        let task = &mut self.tasks[at];
        task.waiting_for = None;
        let news = if yes {
            format!("{asked} said yes to \"{id}\". You can build it.")
        } else {
            task.state = TaskState::Open;
            task.owner = None;
            self.drop_claims(&id);
            format!("{asked} said no to \"{id}\", so don't build it: {reason}")
        };
        self.post("the room", owner, &news);
        Ok(())
    }
}
