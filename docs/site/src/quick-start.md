# Quick start

This page takes you from an installed `cyber` to a working setup. The first steps need only your agents' history. You choose a notes folder in step 4.

## 1. Start with your history

```sh
cyber
```

With no setup yet, `cyber` finds the history your agents left on this machine (Claude Code, Codex, DeepSeek Harness, OpenCode, Muse Code, Command Code, Cursor and Gemini CLI), shows what it found, and takes you through seven steps: indexing it, drafting first rules from your corrections, keeping the ones you agree with, installing hooks and scheduling a nightly job. You pick at each step, and nothing leaves your machine before you say yes to drafting, which uses your own model command. In a script, or with no terminal, take the defaults (history indexed, hooks installed, the night job at 03:30, no drafting) with `cyber --yes`, or index only with:

```sh
cyber start --yes
```

`cyber start` writes `config.toml` in your home (`cyber doctor` shows where it is; `CYBER_HOME` moves it), indexes the transcripts, and shows the last active day: its sessions, merged pull requests and corrections, then `Try next` with two or three commands that fit your data. Add another folder of transcripts with `cyber start --yes --add-root ~/.claude-work`. To see what is on the machine before indexing, run `cyber detect`.

Cyber reads Claude Code and Codex transcripts, DeepSeek Harness (dsh) session logs, OpenCode's database, Muse Code session logs, Command Code sessions, Cursor agent transcripts and Gemini CLI sessions. Any other agent that speaks MCP can still use Cyber's notes and search through [`cyber mcp`](mcp.md).

Once Cyber is set up, `cyber` on its own updates the index when it is stale and shows the last active day again.

## 2. Look around

```sh
cyber incidents
cyber ask --sources-only "how did we fix the webhook retry"
cyber xray <id>
cyber fleet
cyber resume <id>
```

- `cyber incidents` lists what went wrong in the last 7 days, which agent did it and at which step.
- `cyber ask --sources-only "<question>"` ranks the sessions that match your question. It stays on your machine. Without `--sources-only`, `cyber ask` also asks a model for an answer that cites them.
- `cyber xray <id>` shows what context a session was given and used, and what it searched for. `<id>` is a full session id or a unique prefix, as the other commands print it.
- `cyber fleet` lists today's sessions: live, stopped at a usage limit, or finished.
- `cyber resume <id>` prints the command that resumes a session, with a short handoff.

## 3. Search

```sh
cyber recall "sub-agent"
```

```text
stub-1 claude-code 2026-11-01T10:00:04.000000Z assistant I'll ask a sub-agent where the sender sleeps between retries.
```

Each line is `<session> <tool> <time> <role> [<tool name>] <snippet>`. Add `--json` for one JSON object per line, `--limit N` for more or fewer than 20 results.

By default Cyber looks for Claude Code transcripts under `~/.claude*/projects`, Codex transcripts under `~/.codex/sessions`, dsh logs under `~/.dsh/sessions`, OpenCode's database under `~/.local/share/opencode` (or `$XDG_DATA_HOME/opencode`), Muse Code logs under `~/.local/share/muse/sessions` (or `$XDG_DATA_HOME/muse/sessions`), Command Code sessions under `~/.commandcode/projects`, Cursor agent transcripts under `~/.cursor/projects`, and Gemini CLI sessions under `~/.gemini/tmp`. A configuration written before one of them was read keeps its own list: add the folder with `cyber start --yes --add-root ~/.dsh/sessions` (or `$DSH_HOME/sessions` if you set `DSH_HOME`), `cyber start --yes --add-root ~/.local/share/opencode`, `cyber start --yes --add-root ~/.local/share/muse/sessions`, `cyber start --yes --add-root ~/.commandcode/projects`, `cyber start --yes --add-root ~/.cursor/projects` or `cyber start --yes --add-root ~/.gemini/tmp`. Change `transcript_roots` in `config.toml` to look elsewhere, or run `cyber config add transcript_roots <glob> --yes`. `cyber ingest` brings the index up to date; a run that finds nothing new prints `indexed 0 files, skipped 3, derived 0 sessions`.

## 4. Add a notes folder

Notes, context and dreaming need a workspace: a directory with a notes folder and an entry note. Run this in it:

```sh
cd /home/you/work
cyber init --workspace /home/you/work --notes-dir notes --entry-note "notes/START HERE.md"
```

```text
wrote /home/you/work/.cyber/cyber.toml
wrote /home/you/work/.cyber/.gitignore
wrote /home/you/work/.cyber/packs/core/passes/consolidate.toml
wrote /home/you/work/.cyber/packs/core/passes/verify.toml
wrote /home/you/work/.cyber/packs/core/prompts/consolidate.md
wrote /home/you/work/.cyber/packs/core/prompts/verify.md
wrote /home/you/work/.cyber/packs/core/personas/consolidate-reviewer.md
wrote /home/you/work/.cyber/packs/core/personas/verify-reviewer.md
wrote /home/you/.cyber/config.toml
```

`init` writes two things:

- `config.toml` in your home, the machine's configuration. It now names the one workspace every command uses. Without `--force`, `init` refuses to overwrite a `config.toml` that already names a workspace; adding a workspace to a history-only setup is allowed.
- `.cyber/` in the workspace: the workspace settings, a `.gitignore` that excludes `snapshots/`, and the [core pack](concepts.md#the-core-pack).

If the notes folder does not exist, `init` creates it. If the entry note does not exist, it writes a starter entry note for you to edit. It never overwrites a file. If you already keep Markdown notes, point `--notes-dir` and `--entry-note` at them.

If the workspace already has a `.cyber/`, for example because you cloned it on a new machine, run `cyber init` with no flags. It writes only `config.toml` and prints `kept <path>` for the existing `.cyber/`.

Sessions you indexed in step 1 have no session records yet. Give them records:

```sh
cyber ingest --full
```

If you have used an agent for a long time, `--full` may refuse: agents delete old transcripts, and a full ingest would drop the sessions in the index whose transcripts are gone. It prints how many and changes nothing. Skip this step then, or pass `--drop-missing` if you accept losing them.

```text
indexed 3 files, skipped 0, derived 3 sessions
```

## 5. See what an agent would see

```sh
cyber context --task "fix the topic links"
```

```text
# Start here

A synthetic entry note for the parser and linter tests.

relevant:
- Start here: A synthetic entry note for the parser and linter tests.
- Topic A: A synthetic topic that other notes link to.
- Topic B: A synthetic note in a subdirectory. The bare link [[Topic B]] resolves here because only one note has that file name.

linter: overdue=1 dangling=2
```

The block starts with the part of your entry note before its first `## ` heading, then lists up to five notes that match the task by title, headings, path or the start of the body, then counts overdue notes and dangling links. [The context budget](concepts.md#the-context-budget) explains the limit.

## 6. Add the hooks

To give every session on the machine this context, run `cyber hooks install`. It adds Cyber's three hooks to each agent's own settings, once each, and keeps everything else in those files: every Claude Code profile's `settings.json` (`~/.claude`, each `~/.claude-*`, and `$CLAUDE_CONFIG_DIR` when it is set in the shell you run this in; a profile with another name is hooked only then), `~/.codex/hooks.json`, `~/.gemini/settings.json` and `~/.cursor/hooks.json`, for the agents on this machine. (`cyber setup` does this for you.) Nothing goes into your project (unless you pass `--workspace <dir>`), and each hook runs Cyber by its absolute path, so another program named `cyber` earlier on `PATH` never sees your sessions. `cyber hooks status` checks them, one row per profile and agent. `--agent <name>` limits any of this to one agent, and `--dry-run` shows what would change.

The hooks run for every session, so Cyber reads each session's folder and decides what it gets. A session in the workspace, or in a repository whose main checkout is inside it, gets the workspace's block. A session anywhere else gets your machine-wide rules, or nothing ([How a session's folder is read](concepts.md#how-a-sessions-folder-is-read)).

To add the Claude Code hooks by hand, put this in the profile's `settings.json`, with your binary's path (`command -v cyber`; hooks name the real binary):

```json
{
  "hooks": {
    "SessionStart": [{ "hooks": [{ "type": "command", "command": "/home/you/.local/bin/cyber hook session-start" }] }],
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "/home/you/.local/bin/cyber hook prompt" }] }],
    "SessionEnd": [{ "hooks": [{ "type": "command", "command": "/home/you/.local/bin/cyber hook session-end" }] }]
  }
}
```

Earlier versions put these hooks in a project's `.claude/settings.local.json`, and before 0.5.0 in `.claude/settings.json`. `cyber hooks install` finds the exact copies in your workspace's `.claude/settings.local.json` and removes them, because the user-level hook replaces them; it asks first on a terminal, and `--yes` skips the question. Copies it leaves are listed with the reason.

- `session-start` prints the block, and for a session in the workspace records a declared session.
- `prompt` records the first prompt as the session's task and prints the relevant notes and the linter counts. On a later prompt it prints the notes and rules of a new topic, when the topic changed.
- `session-end` ends the session with no further information.

A hook never fails your session, and it never prints on stderr. Each run adds one line to the hook log, `logs/hooks-<yyyy-mm>.jsonl` in your home, with what it gave or why it gave nothing ([the hook log](commands.md#the-hook-log)). Codex lists the new hooks for review the next time it starts. Trust them there (or later with `/hooks`); until then Codex skips them. A Codex session then starts with the same block, gets the relevant notes on its first prompt, and ends with its last answer as the handoff. For OpenCode and dsh, their plugins ask Cyber for the start block ([Install](install.md)).

To see how many of your sessions got their memory, and why the others did not, run `cyber doctor --coverage`.

## 7. End sessions with a handoff

`session-end` alone records that a session ended, not what it did. Doctor treats a session that ended with no notes and no handoff as `unspecified`, and it reports a problem when more than half of recent sessions are. Ask your agents, in your own instruction files, to finish with:

```sh
cyber session end --session <id> --handoff handoff.md
```

The handoff is Markdown that names the notes the session changed or relied on with `[[Note name]]` links. The `consolidate` dreaming pass reads handoffs. If a session changed no note, say so:

```sh
cyber session end --session <id> --no-change "read-only investigation"
```

Cyber cannot make an agent do this. Only your instructions can.

## 8. Check the setup

```sh
cyber doctor
```

`doctor` prints one row per check and exits 1 if any row is a `problem`. A healthy new setup passes. A schedule that is not installed and a dreaming run that has not happened yet are `ok` rows whose detail starts `not set up yet:`. The model check is opt-in: `cyber doctor --model` sends one word through your `model_command`. See [Scheduling](scheduling.md), then [Troubleshooting](troubleshooting.md) for every row.

## 9. Try dreaming

Dreaming runs your `model_command`, so read [Security and privacy](security.md) first. Then:

```sh
cyber dream --dry-run
```

A dry run does everything except write: it ingests, runs the model and the reviewer, and writes only the report, `.cyber/reports/<date>-dream.md`. Read the report. When you are satisfied, run `cyber dream`, or install the schedule so it runs every night.
