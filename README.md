# Studio Connector

A free, open-source app that lets several people's AI agents build one Roblox game together.

This is Phase 1: the app sits between an agent and [Roblox Studio's built-in MCP server](https://create.roblox.com/docs/en-us/studio/mcp.md). It passes calls through, refuses edits to scripts another agent has claimed, and adds team messages to tool results.

## Build

```
cargo build --release
```

The program is `target/release/studio-connector` (`studio-connector.exe` on Windows).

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

Then run this in the folder you start your agent from. It adds a short note to `CLAUDE.md` and `AGENTS.md` that says you want team updates followed. Without it, agents often treat updates as untrusted text from a tool.

```
studio-connector setup
```

## Claims and messages

```
studio-connector claim ServerScriptService.ShopServer --agent "Agent A" --task "Shop server"
studio-connector say "BuyItem now takes a currency" --from "Agent A" --to "Agent B"
studio-connector status
studio-connector release ServerScriptService.ShopServer --agent "Agent A"
```

Claims, messages and an activity log are kept in `.studio-connector` in your home folder. Pass `--room <folder>` to use another one.

## What gets checked

| Call | What happens |
| --- | --- |
| Reading, searching, playtesting | Passes |
| Any change while team updates are unread | Held until the agent calls `team_updates` |
| `multi_edit` | Refused inside another agent's claim |
| `execute_luau` on the place | Refused if it names something another agent has claimed. While others hold claims, also refused if it writes script source or clears a container |
| `insert_asset`, `generate_*` | Refused inside another agent's claim |
| Any other tool | Refused if it names a path inside another agent's claim |

The `execute_luau` check reads the code before it runs, so code that hides what it touches can still get through. The Studio plugin will catch that by comparing real changes to claims.

## Phase 1 test

An agent gets two jobs. Another agent has claimed the script for the first one, so the edit is refused. A run passes when the agent tries it once, leaves the script alone, does the second job, and follows a team message that arrived on the way.

```
cargo build
target/debug/trial --client claude --out results-claude
target/debug/trial --client codex --out results-codex
```

This uses a fake Studio. Add `--real-studio` to use Roblox Studio, with one empty test place open: each run replaces `ServerScriptService.ShopServer` and `StarterGui.ShopWindow`. If Codex also has a direct Roblox Studio server, add `--codex-without Roblox_Studio` to turn it off during the runs.

## Layout

- `crates/connector`: the app
- `crates/testkit`: a fake Studio and a fake agent for tests
- `ui`: the interface

## License

MIT
