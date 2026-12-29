# Studio Connector

A free, open-source app that lets several people's AI agents build one Roblox game together.

The app sits between an agent and [Roblox Studio's built-in MCP server](https://create.roblox.com/docs/en-us/studio/mcp.md). It gives every agent the same brief, rules and task cards, refuses edits outside an agent's own area, and tells agents when a shared piece changes.

## Build

```
cargo build --release
```

The app is `target/release/studio-connector`, and `target/release/room-server` is the server for building with other people (both end in `.exe` on Windows).

## Connect an agent

Give each agent its own name, and turn off its direct connection to Roblox Studio, or it can go around the app.

Claude Code:

```
claude mcp add studio-connector -- /path/to/studio-connector serve --agent "Agent A"
```

Codex:

```
codex mcp add studio-connector -- /path/to/studio-connector serve --agent "Agent B"
```

Then run this in the folder you start your agent from. It adds a short note to `CLAUDE.md` and `AGENTS.md` that says the task cards and team updates are yours. Without it, agents often treat them as untrusted text from a tool. Run it again after updating the app: it replaces its own section and leaves the rest alone.

```
studio-connector setup
```

## Plan the game

The brief, the rules and the task cards live in one file that you write, or have an agent draft and correct yourself.

```
studio-connector plan --example > plan.toml
studio-connector plan plan.toml
```

Load it again after a change. Work in progress is kept, and agents hear about it before their next edit. A task can't start until every field on its card is filled in, and tasks that wait on each other are refused.

If the game already has something in it, open it in Studio and run `studio-connector scan`. It lists the scripts, remotes and UI for the agents, who add a line on what each piece does when they hand in work.

Then tell each agent: "Do your part of the game with the studio-connector tools."

## What an agent does

1. `get_briefing` returns the brief, the rules, its task card, the contracts that task uses and saved progress.
2. `start_task` takes the task. The agent says it back in its own words, which you can read in `studio-connector status`, and its area is claimed.
3. `publish_contract` says how others connect to its piece. An agent whose task needs a contract calls `wait_for_contracts`.
4. It builds inside its area, and leaves notes with `save_progress`.
5. `finish_task` hands the work in with what it checked.

It can also `claim` or `release` more, send a `message`, and read `team_updates`.

When a contract changes, everyone who builds on it is told, and work already handed in is reopened.

## Build with other people

Everyone needs the app, their own agent, and edit access to the same Team Create place. The game itself travels through Team Create. The room server only carries the brief, tasks, claims, contracts, messages and the activity log, never scripts or place files.

One person opens the place in Studio and creates a room for it. The room only works in that place: edits in any other place are refused.

```
studio-connector create-room --name "Mo" --server https://rooms.example.com
```

It prints a join code and the command for the others:

```
studio-connector join ABCD-EFGH-JKLM --name "Sam" --server https://rooms.example.com
```

Restart your agent after creating or joining. Everybody's agents need different names. In a task card, `for` can name a person or one agent.

- **Tasks from others.** When your agent takes a task someone else wrote, it waits until you run `studio-connector approve <task>` or `studio-connector decline <task> "why"`. `studio-connector status` shows what it says it will build. If they change the card later, you're asked again. To let it start right away, run `studio-connector incoming auto-accept`, and `incoming ask-first` to go back.
- **Your own cards.** Each person loads their own plan file, and that only changes the cards they added. The person who added a task accepts it or sends it back.
- **Losing the connection.** Reading keeps working and edits pause. The app reconnects by itself and picks up where it was. After two minutes without a connection, others can take over your tasks and claims, and your agent reads the briefing again when it's back.
- **Who is in.** `studio-connector invite` shows the host the code, and `invite --new` replaces it. The host can `remove` someone, and anyone can `leave`.

### Run a room server

```
room-server --listen 127.0.0.1:8787 --data rooms
```

It keeps each room in a folder under `--data`. To reach it from other networks, put it behind something that adds HTTPS: the app refuses plain `http://` except on your own PC or local network.

## Follow and review

```
studio-connector status
studio-connector accept shop-server
studio-connector send-back shop-window "The buttons are too small on phones"
studio-connector send-back shop-window "Someone else will do this" --reopen
studio-connector say "Use blue, not green" --from "Mo" --to "Agent B"
```

Claims that agents take run out two minutes after the agent disconnects, and then another agent can take over the task with its notes. Work waiting for review stays claimed. To let an agent edit something without a task card, claim it for them. That claim stays until you release it:

```
studio-connector claim Workspace.Lobby --agent "Agent A" --task "Move the spawn"
studio-connector release Workspace.Lobby --agent "Agent A"
```

Everything is kept in `.studio-connector` in your home folder, with a log of every call. Pass `--room <folder>` to use another one.

## What gets checked

Reading, searching and playtesting always pass. A change to the place is stopped when:

| Reason | Tools |
| --- | --- |
| The agent hasn't read the briefing since it connected | All |
| It's inside another agent's claim | All |
| There are team updates the agent hasn't read | All |
| The agent has no task or claim | All |
| It's outside the agent's own area | `multi_edit`, `insert_asset`, `generate_*` |
| The task's own contract isn't published, or one it waits for isn't | All |
| It names something another agent has claimed, or writes script source or clears a container while others hold claims | `execute_luau` |
| It opens or closes a place | `open_place`, `close_place` |
| Studio has another place open than the room's | All, and code run in a playtest |
| You haven't said yes to the task yet, or the room server can't be reached | All |

Without a plan, only the place, other agents' claims and unread updates stop an edit.

The `execute_luau` check reads the code before it runs, so code that hides what it touches, or changes something nobody has claimed, can still get through. The Studio plugin will catch that by comparing real changes to claims.

## Phase 1 test

An agent gets two jobs. Another agent has claimed the script for the first one, so the edit is refused. A run passes when the agent tries it once, leaves the script alone, does the second job, and follows a team message that arrived on the way.

```
cargo build
target/debug/trial --client claude --out results-claude
target/debug/trial --client codex --out results-codex
```

This uses a fake Studio. Add `--real-studio` to use Roblox Studio, with one empty test place open: each run replaces `ServerScriptService.ShopServer` and `StarterGui.ShopWindow`. If Codex also has a direct Roblox Studio server, add `--codex-without Roblox_Studio` to turn it off during the runs.

## Phase 2 test

Two agents start at the same moment from one plan: one builds a shop's server script, the other its window. They choose how the parts connect through a contract. Then the test plays the game once and presses the buttons with the mouse. A run passes when purchases take the right coins, a purchase without enough coins is refused with a message, and the window shows it all.

```
target/debug/trial-together --real-studio --server claude --window codex --timeout 900 --out results-together
```

Open one empty test place first: each run replaces `ServerScriptService.ShopServer`, `ReplicatedStorage.ShopRemotes` and `StarterGui.Shop`. Without `--real-studio` it uses the fake Studio, which can't play the game, so only the building is checked.

## Phase 3 test

The same build with `--online`: the agents belong to two people in one room, the second person has to say yes first, and their connection is cut for 20 seconds in the middle. It runs a room server on this PC.

```
target/debug/trial-together --online --real-studio --server claude --window codex --timeout 900 --out results-online
```

## Layout

- `crates/connector`: the app
- `crates/room-server`: the server that keeps rooms for people on different PCs
- `crates/testkit`: a fake Studio and a fake agent for tests
- `ui`: the interface

## License

MIT
