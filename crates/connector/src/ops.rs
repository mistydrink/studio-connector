use crate::memory::{MapEntry, Plan};
use crate::room::{Claim, Room, now};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Every way to change a room. An app runs these on its own room, or sends them to the room server.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Read,
    Renew {
        agent: String,
    },
    TakeMessages {
        agent: String,
    },
    OpenUpdates {
        agent: String,
    },
    BriefAgent {
        agent: String,
    },
    StartTask {
        agent: String,
        task: String,
        in_own_words: String,
    },
    ClaimMore {
        agent: String,
        path: String,
    },
    GiveBack {
        agent: String,
    },
    PublishContract {
        agent: String,
        name: String,
        text: String,
    },
    Message {
        agent: String,
        to: Option<String>,
        text: String,
    },
    SaveProgress {
        agent: String,
        note: String,
    },
    FinishTask {
        agent: String,
        proof: String,
        pieces: Vec<(String, String)>,
    },
    NoteOnMap {
        agent: String,
        path: String,
        class: String,
    },
    Claim {
        agent: String,
        path: String,
        task: Option<String>,
    },
    Release {
        agent: String,
        path: String,
    },
    Say {
        from: Option<String>,
        to: Option<String>,
        text: String,
    },
    ApplyPlan {
        plan: Plan,
    },
    ReplaceMap {
        found: Vec<MapEntry>,
    },
    Accept {
        task: String,
    },
    SendBack {
        task: String,
        reason: String,
        reopen: bool,
    },
    AnswerTask {
        task: String,
        yes: bool,
        reason: String,
    },
    AutoAccept {
        on: bool,
    },
}

impl Op {
    pub fn only_reads(&self) -> bool {
        matches!(self, Op::Read)
    }

    fn agent(&self) -> Option<&str> {
        match self {
            Op::Renew { agent }
            | Op::TakeMessages { agent }
            | Op::OpenUpdates { agent }
            | Op::BriefAgent { agent }
            | Op::StartTask { agent, .. }
            | Op::ClaimMore { agent, .. }
            | Op::GiveBack { agent }
            | Op::PublishContract { agent, .. }
            | Op::Message { agent, .. }
            | Op::SaveProgress { agent, .. }
            | Op::FinishTask { agent, .. }
            | Op::NoteOnMap { agent, .. }
            | Op::Claim { agent, .. } => Some(agent),
            _ => None,
        }
    }
}

impl Room {
    /// `person` is who asks, as the room server knows them. A room on one PC has no people.
    pub fn apply(&mut self, op: Op, person: Option<&str>) -> Result<Value> {
        if let (Some(agent), Some(person)) = (op.agent(), person) {
            self.admit(agent, person)?;
        }
        let answer = match op {
            Op::Read => serde_json::to_value(&*self),
            Op::Renew { agent } => serde_json::to_value(self.agents.insert(agent, now())),
            Op::TakeMessages { agent } => serde_json::to_value(self.take_messages(&agent)),
            Op::OpenUpdates { agent } => serde_json::to_value(self.open_updates(&agent)),
            Op::BriefAgent { agent } => serde_json::to_value(self.brief_agent(&agent)?),
            Op::StartTask {
                agent,
                task,
                in_own_words,
            } => serde_json::to_value(self.start_task(&agent, &task, &in_own_words)?),
            Op::ClaimMore { agent, path } => serde_json::to_value(self.claim_more(&agent, &path)?),
            Op::GiveBack { agent } => serde_json::to_value(self.give_back(&agent)?),
            Op::PublishContract { agent, name, text } => {
                serde_json::to_value(self.publish_contract(&agent, &name, &text)?)
            }
            Op::Message { agent, to, text } => {
                serde_json::to_value(self.message(&agent, to.as_deref(), &text)?)
            }
            Op::SaveProgress { agent, note } => {
                serde_json::to_value(self.save_progress(&agent, &note)?)
            }
            Op::FinishTask {
                agent,
                proof,
                pieces,
            } => serde_json::to_value(self.finish_task(&agent, &proof, &pieces)?),
            Op::NoteOnMap { path, class, .. } => {
                self.note_on_map(&path, &class, "");
                Ok(Value::Null)
            }
            Op::Claim { agent, path, task } => serde_json::to_value(self.add_claim(Claim {
                path: path.trim().to_string(),
                owner: agent,
                task,
                leased: false,
            })?),
            Op::Release { agent, path } => {
                serde_json::to_value(self.release(&path, &agent, person)?)
            }
            Op::Say { from, to, text } => {
                let from = person.map(str::to_string).or(from);
                let from = from.context("pass --from with your name")?;
                self.post(&from, to, &text);
                Ok(Value::Null)
            }
            Op::ApplyPlan { plan } => serde_json::to_value(self.apply_plan(&plan, person)?),
            Op::ReplaceMap { found } => serde_json::to_value(self.replace_map(found)?),
            Op::Accept { task } => serde_json::to_value(self.accept(&task, person)?),
            Op::SendBack {
                task,
                reason,
                reopen,
            } => serde_json::to_value(self.send_back(&task, &reason, reopen, person)?),
            Op::AnswerTask { task, yes, reason } => {
                serde_json::to_value(self.answer_task(&task, yes, &reason, person)?)
            }
            Op::AutoAccept { on } => {
                let own = self
                    .people
                    .iter_mut()
                    .find(|one| Some(&*one.name) == person);
                let Some(own) = own else {
                    bail!("this works in a room with other people. Create or join one first");
                };
                own.auto_accept = on;
                Ok(Value::Null)
            }
        };
        Ok(answer?)
    }
}
