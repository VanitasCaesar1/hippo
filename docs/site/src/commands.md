# Commands

`cyber` has 40 commands, in the groups `cyber --help` shows. Run `cyber <command> --help` for the same flags in short form.

Run `cyber` with no arguments first. On a machine that is not set up it runs the first run, seven steps: install, detect, index, draft, keep, deliver and schedule ([`cyber`](#cyber-with-no-arguments) says what each asks). Once Cyber is set up, `cyber` on its own runs an incremental ingest when the last one is older than `ingest_interval_minutes`, then shows the last active day: its sessions, merged pull requests, corrections, and two or three commands to try next.

Commands read `config.toml` in your home (`cyber doctor` shows where it is; `CYBER_HOME` moves it) and work on the one workspace named there, never on the current directory. Before setup they print `cyber is not set up yet` and exit 1, naming `cyber` as the way to start. The exceptions are `detect`, `start`, `eval` without `--with-model`, `packs check`, `packs test`, `schedule uninstall` and `schedule status`, which read no configuration (`init` writes it). A history-only setup has no workspace; commands that need notes say so.

Unless a command says otherwise, an error prints to stderr and the exit code is 1. Error text is escaped, because it can carry a file name, a git line or an index field: every control character, zero-width character and direction mark except line feed and tab prints as `\u{..}`, so it cannot move the cursor. Set `RUST_LOG` (for example `RUST_LOG=debug`) to change the log level; the default is `warn`, and logs go to stderr.

**Start here**

| Command | What it does |
|---|---|
| `cyber` | On its own: set up in seven steps (history, first rules, hooks, nightly job); once set up, show the last active day |
| [`start`](#cyber-start) | Find your agents' history and index it (history only) |
| [`setup`](#cyber-setup) | Set Cyber up: notes folder, every agent's hooks, the first index; prints the steps, runs them with `--yes` |
| [`detect`](#cyber-detect) | List the agent history on this machine, before anything is indexed |

**Every day**

| Command | What it does |
|---|---|
| [`ask`](#cyber-ask) | Has any agent already solved this? Ranked sources, and an answer that cites them |
| [`recall`](#cyber-recall) | Search every indexed turn |
| [`fleet`](#cyber-fleet) | Today's sessions and headroom per profile |
| [`incidents`](#cyber-incidents) | What went wrong, which agent did it, at which step |
| [`xray`](#cyber-xray) | What context a session was given and used |
| [`show`](#cyber-show) | Print a session, a day, a proposal or a note's receipts |
| [`view`](#cyber-view) | The night's Morning, Brain and Guard, as text or JSON |
| [`resume`](#cyber-resume) | Print the command that resumes a session, with a short handoff |
| [`brief`](#cyber-brief) | The start block for a new agent on a task |
| [`chip`](#cyber-chip) | List your chips, show one, turn chips on, or write or undo one |
| [`skills`](#cyber-skills) | List the skills your agents have installed, measure what they cost, and turn a Claude Code skill on or off |
| [`loadout`](#cyber-loadout) | List your loadouts and instincts, show what a loadout keeps and hides, and check a session's skills against it |
| [`claude`](#cyber-claude-and-cyber-codex) | Start Claude Code with a loadout's personal skills on and the rest hidden for this run |
| [`codex`](#cyber-claude-and-cyber-codex) | Start Codex the same way (from 1.2.2; before that it starts Codex unchanged and says so) |

**Notes and dreaming**

| Command | What it does |
|---|---|
| [`context`](#cyber-context) | Print the context block |
| [`dream`](#cyber-dream) | Run the dreaming passes once |
| [`lessons`](#cyber-lessons) | Corrections and repeated failures proposed as rules |
| [`stats`](#cyber-stats) | How often you repeat a rule you already gave; which chips sessions had; the Scorecard's counts |
| [`review`](#cyber-review) | Mark applied dreaming changes as read and right |
| [`revert`](#cyber-revert) | Undo an applied change |
| [`eval`](#cyber-eval) | Measure on an eval set |

**Packs**

| Command | What it does |
|---|---|
| [`add`](#cyber-add) | Add a pack from a path or git, after a review |
| [`packs`](#cyber-packs) | Check, test, list, diff, update and remove packs |

**Setup and checks**

| Command | What it does |
|---|---|
| [`init`](#cyber-init) | Write `config.toml` and the workspace's `.cyber/` |
| [`ingest`](#cyber-ingest) | Index the transcripts |
| [`config`](#cyber-config) | Show or change one setting |
| [`accept`](#cyber-accept) | Accept a loosened security setting on this machine (you, at a terminal) |
| [`runners`](#cyber-runners) | The CLIs, models and accounts Cyber's own model calls use |
| [`doctor`](#cyber-doctor) | Check the setup; `--coverage` shows which sessions got their memory |
| [`schedule`](#cyber-schedule) | Schedule ingest and dreaming |
| [`hooks`](#cyber-hooks) | Install, remove or check Cyber's hooks in every agent |
| [`guard`](#cyber-guard) | The guard in each agent's pre-tool hook: check, test, install, allow, status |
| [`mcp`](#cyber-mcp) | Serve Cyber's tools to any MCP client; configure a client |

**Run by Cyber itself.** Hooks and jobs call these. You rarely type them.

| Command | What it does |
|---|---|
| [`hook`](#cyber-hook) | Run by an agent's hook; writes the hook log |
| [`session`](#cyber-session) | Start or end a declared session |
| [`log`](#cyber-log) | Write the session log |
| [`onboard`](#cyber-onboard) | The first run one step at a time as JSON lines, the face the desktop app drives |

## cyber with no arguments

```text
cyber [--yes [--draft]]
```

On a machine that is not set up, or whose first run was left unfinished, `cyber` runs the first run. It saves the step it reached in `onboard-state.json`, so a run that stops for any reason, a closed terminal included, continues at that step the next time. On a set-up machine it prints the day, as above.

| Step | What it does | What leaves the machine |
|---|---|---|
| 1. Install | Prints the version and the path of this binary, and records the path in `bin-path`. | Nothing |
| 2. Detect | Lists each agent with its sessions, date span and folders, all ticked. You press Enter to read the ticked ones, type a number to tick or untick one, or `q` to leave. Reading starts while you answer, newest sessions first, into scratch folders under your home. | Nothing |
| 3. Index | Commits the ticked agents' history to the index, records the unticked agents' folders in `exclude_roots` so the nightly read leaves them out too, and prints the corrections it found: the total in 30 days and the three you repeated most. | Nothing |
| 4. Draft | Asks first: it names your own model command and the number of calls it would take. Each draft prints with the reviewer's verdict. | Redacted turns, to your own model provider, after a yes |
| 5. Keep | Shows each rule with its evidence: keep, edit, dismiss, or leave the rest for later. In the first run you choose each rule yourself. | Nothing |
| 6. Deliver | Lists the files each agent's hooks would write, ticks every agent, and installs the ones you confirm. It then prints the start block the next session will get. An agent left unticked is recorded as declined. | Nothing |
| 7. Schedule | Asks to run every night at 03:30, or at a time you type. It indexes every 10 minutes and runs the night pass at that time. Without a notes folder it installs the indexing only. | Nothing |

Without a terminal on standard input, `cyber` asks nothing: it prints what it found and the two ways to go on, and writes nothing. `--yes` takes every default: every agent's history, every agent's hooks, the night pass at 03:30. It still never drafts, because drafting sends your history to a model: `--yes --draft` drafts too, and leaves each rule it drafted waiting for you in `cyber lessons`. With no model command on `PATH` the run stops after step 3 and names the programs it looked for and `cyber runners add`. A run you left with `q` is recorded as skipped, and the next `cyber` offers to pick it up where it stopped; `--yes` does so without asking. [`cyber setup`](#cyber-setup) is unchanged.

## cyber onboard

```text
cyber onboard status | detect | read | draft | keep | deliver | schedule | preview | skip
```

The first run one step at a time, for a program to drive, the way the desktop app does. It runs the same code as `cyber` with no arguments. Every subcommand prints one JSON object per line on standard output, and the last line is `{"event":"end",…}`, or `{"event":"error","message":…}` with exit code 1. Standard output holds nothing else.

| Subcommand | Prints | Reads on standard input |
|---|---|---|
| `status` | One `status` line: `state` (`not_started`, `in_progress`, `skipped` or `done`), `step`, `resume_at`, `declined` and `set_up`. Writes nothing. | |
| `detect` | One `detect` line: `agents` (each with `tool`, `sessions`, `bytes`, `newest`, `oldest` and its `dirs`: `path`, `display`, `profile`, `files`, `bytes`, `newest`, `oldest`, `excluded`, `protected`), `sessions`, `bytes`, `looked_in`, `oldest`, `newest` and the `index` path. Writes nothing. | |
| `read` | The scratch read and the index read as they happen: `count` lines (`files_done`, `files_total`, `sessions`, `corrections`, `reached`), then `confirmed` and `thirty_days` (`corrections` and the `top` three repeated corrections), then `end` with `outcome` `committed` or `abandoned`. | `{"confirm": [folders]}` commits those agents' folders and leaves the rest out; `{"abandon": true}`, or a closed standard input, deletes every scratch part. |
| `draft --estimate` | One `estimate` line: the `groups` to draft from, the `calls`, the model `command`, `unmatched` and a `model` object (`found`, `looked_for`). | |
| `draft --calls <n>` | `drafted`, `verdict`, `no_rule` and `failed` lines as the calls finish, then `end` with `confirmed`, `rejected`, `no_rule`, `waiting`, `calls`, `failed` and `stopped`. Refused unless `n` equals the current estimate's calls; exits 1 when a call failed. | `{"stop": true}` stops after the call in flight. |
| `keep --list` | One `queue` line with the rules waiting. | |
| `keep <id> --keep`, `--edit <title> <rule>`, `--dismiss` | One `decided` line (`id`, `kept`, `edited`, `note`, `receipt`, `waiting`). When the last rule is decided the first run moves on to Deliver. | |
| `keep --leave` | Nothing but `end`: goes on to Deliver with the rules still waiting. | |
| `deliver --plan` | One `plan` line: each `agent` with its `sessions`, whether it is a `default`, the hook `files` it would write, replace or leave, and the files it `removes`. Writes nothing. | |
| `deliver --agent <name>` (repeatable) or `--none` | One `delivered` line: `chosen`, `declined`, `written`, `replaced`, `unchanged`, `removed`. An agent with no sessions Detect kept is refused, and nothing is written. Names are the agent names Cyber uses elsewhere, such as `claude-code`. | |
| `schedule --at <HH:MM>` or `--skip` | One `scheduled` line: `at` and the `jobs` installed. `--at` saves the time as `dream_at` and installs the jobs; either one finishes the first run. | |
| `preview` | One `preview` line: the `text` of the start block a new session would get and the ids of the `rules` in it. | |
| `skip` | One `skipped` line: the step the first run stops at. The next `cyber` offers to pick it up there. | |

`read` blocks at its last file until it hears a choice, so that a folder you leave out never reaches the index or the counts. An `ignored` line (`line`, `reason`) names a standard-input line it did not understand. Chosen agents and times are checked before anything is written.

## cyber start

```text
cyber start [--yes] [--add-root <path>]...
```

Finds your agents' history and indexes it, history only: no notes folder is needed and nothing is sent anywhere. It prints what it found, asks `Index it now? [Y/n]` on a terminal, writes a history-only `config.toml`, ingests with progress, then shows the last active day. It never adopts a workspace from the current directory. When Cyber is already set up it says so and shows the day.

| Flag | Meaning |
|---|---|
| `--yes` | Index the history without asking. |
| `--add-root <path>` | Another folder of transcripts to read, absolute or under `~/`. Repeatable. Once Cyber is set up, it adds the folder to `transcript_roots` with `--yes` (as `cyber config add transcript_roots <path> --yes` does) and indexes it; without `--yes` it says what it would add and writes nothing. |

With no terminal and no `--yes` it prints `run cyber start --yes to index it` and exits 0. When it finds no history it names the folders it looked in and exits 0.

## cyber setup

```text
cyber setup [--agent claude-code|codex] [--workspace <dir>] [--notes-dir <dir>] [--entry-note <note>] [--yes]
```

The whole first run, for every agent found on the machine or for the one you name, the command the Claude Code plugin's `/cyber:setup` and the Codex plugin's `$cyber` run. Without `--yes` it prints its steps and writes nothing; with `--yes` it runs them, as this binary, and stops at the first that fails:

1. `cyber init` with the project, the notes folder (`notes` by default) and the entry note (`<notes>/START HERE.md`), creating them if missing. Skipped when Cyber's workspace is already this project. When Cyber's workspace is another folder it exits 1 and names the `cyber init … --force` that would move it: Cyber has one workspace per machine.
2. `cyber hooks install --all --yes` (with `--agent <agent>` when you name one): Cyber's hooks in each agent's own user-level settings, for every session on the machine ([`cyber hooks`](#cyber-hooks)). Unless you name Codex, it also removes Cyber's exact copy from the project's `.claude/settings.local.json`, which an older Cyber wrote there.
3. `cyber ingest`: the history already on the machine.

The project is `--workspace`, else the Git repository around the current directory, else the current directory. It never schedules anything; it ends by naming `cyber schedule install`. Running it again is safe: init is skipped and the hooks are added once. Codex runs the hooks once you trust them in its review.

## cyber detect

```text
cyber detect [--json]
```

Lists the agent history on this machine without indexing anything and without a configuration: each folder with its files (for OpenCode, the sessions in its database), size and newest day. `--json` prints one JSON object. Cyber reads Claude Code and Codex transcripts, DeepSeek Harness (dsh) session logs, OpenCode's database, Muse Code and Command Code sessions, Cursor agent transcripts and Gemini CLI sessions.

## cyber ask

```text
cyber ask <question> [--sources-only] [--limit <n>] [--json]
```

Has any agent already solved this? It ranks the indexed sessions that match the question, then asks the model for an answer that cites them.

| Flag | Meaning |
|---|---|
| `--sources-only` | Skip the model: print the ranked sources only. Local. |
| `--limit <n>` | The most sources to list. Default 6. |
| `--json` | Print the result as one JSON object. |

Without `--sources-only` it runs your `model_command` ([Security and privacy](security.md#when-data-leaves-your-machine)).

It searches the indexed sessions and the workspace's notes. The model gets at most 3 excerpts of 1,500 characters from each session, one excerpt of up to 3,000 characters from each note, and 24 KiB of excerpts in all. An answer that cites no source, or cites one that was not returned, is dropped and the sources stand alone.

## cyber fleet

```text
cyber fleet [--json]
```

Today's sessions: live, stopped at a usage limit, or finished, and the headroom left on each Claude profile. With no session today it says so and names `cyber show day <date>`. `--json` prints one JSON object; its `recent` lists the last five finished sessions, each with one line on how it ended (`Merged #212.`, `Done. "Typecheck is clean." has no run behind it.`) and a `mark` (`ok`, `unverified`, `bad` or empty), as `cyber fleet` shows them.

## cyber incidents

```text
cyber incidents [--days <n>] [--all] [--kind <kind>] [--json]
```

What went wrong, which agent did it, at which step, and why when a rule says so. The kinds are in [Concepts](concepts.md#incidents).

A check an agent said passed with no run of it after its last edit is listed apart, after the incidents, under `Hints to check: a check claimed with no run after the last edit`. It is a hint, not an incident: the rule is not yet precise enough to count, so these rows are not counted anywhere. The check counts a run that came through a wrapper script, a remote sandbox, a background task, CI on the pushed head, or a session the agent delegated to; `cyber xray <session>` shows the evidence it found. `--json` lists them with the incidents, kind `unverified`.

| Flag | Meaning |
|---|---|
| `--days <n>` | Days to cover, 1 to 14. Default 7. |
| `--all` | Also list destructive commands that nothing harmful followed, and medium-confidence secrets sent to a model. |
| `--kind <kind>` | Only one kind: `corrected`, `unverified`, `blocked`, `failed`, `redone`, `collision`, `destructive`, `remote-script`, `fresh-clone-exec`, `credential-read`, `guard-bypass` or `secret-to-model`. |
| `--json` | Print one JSON array. |

## cyber xray

```text
cyber xray <session> [--json]
cyber xray --fleet [--days <n>] [--json]
cyber xray unrequire <note> [--yes]
```

Shows what context a session was given and used, what it searched for, and the evidence for its claims. `<session>` is a full id or a unique prefix, as `cyber fleet` prints it.

The line after the session's title says which [chip](#cyber-chip) it had and how it came, for example `chip: craft (named)`: `named` (the first line of a prompt named it), `default`, `asked` (the agent called `cyber_chip` or ran `cyber chip show`) or `restored`; a chip that was only held out by the Scorecard's holdout says `held-out`. A session with none says `chip: not recorded`. It is the first chip the session received, read from the hook log, the index (asks, so it lags a session by up to one ingest) and the session's chip state. `--json` has a `chip` object, `{"name", "via"}`, only when there is one.

A session that was started with a [loadout](loadouts.md) gets a line after the chip line too: `loadout: web (3f9a1c0b7d2e, flag)`, the loadout's name, the first 12 characters of its hash and how it was chosen (`flag`, `project` or `profile`). `--json` has it as `"loadout": {"name", "hash", "via"}`, left out when the session started without one. It comes from the hook log, so a session whose start hook never ran shows none.

A session the [Scorecard](https://github.com/VanitasCaesar1/cyber/blob/main/docs/designs/scorecard.md) drew into an arm gets one more line after the chip line: `scorecard: chip arm (craft)` or `scorecard: holdout (craft held out)`, the chip's name from the hook log or, once the log is swept, the session's chip state. `--json` has `"arm": "chip"` or `"holdout"`, and leaves it out when the session has none.

| Flag | Meaning |
|---|---|
| `--fleet` | The fleet's use of its context over the last days, with tips to tune it. |
| `--days <n>` | Days the fleet stats cover, 1 to 30. Default 7. |
| `--json` | Print one JSON object. |

"Opened" and "cited" are a proxy, since a transcript cannot show what the model attended to: a part is cited when the assistant quoted at least 32 characters in a row from it (a part shorter than that is matched whole).

The context block shown is the recorded one: the session record's copy, else Claude Code's `hook_success` copy of the hook output in the transcript, else `not recorded`. Cyber never compiles it again.

A claim is `verified` (with its evidence), `unverified` or `unclear`. A sentence that hedges, plans, negates, quotes or reports someone else's words is not a claim. An edit that changes only comment lines does not make earlier evidence stale.

`xray unrequire` removes a note from `required_notes` in `.cyber/cyber.toml`. It prints the change and writes it only with `--yes`.

## cyber resume

```text
cyber resume <id> [--on <profile>] [--json]
```

Prints the command that resumes a session, with a short handoff. `<id>` is a full id or a unique prefix of any indexed top-level session, not only today's.

| Flag | Meaning |
|---|---|
| `--on <profile>` | Resume on this Claude profile instead (`default`, `work`, ...). The command copies the transcript there first, never over a file. |
| `--json` | Print one JSON object. |

## cyber brief

```text
cyber brief --task <text> [--off <id>]... [--json]
```

The start block for a new agent on a task: required and relevant notes, past sessions and kept rules. `--off <id>` leaves out the part with that id (repeatable; `--json` lists the ids). `--json` prints the parts and the block as one JSON object, with `parts` (the parts that are on, by group: `required`, `picked`, `sessions`, `rules`; the rules still `waiting` in the Inbox; `bytes` per group and in total; the `budget`) and `reaches` (each agent whose hooks file has Cyber's session-start hook, and how it gets the block, with the Claude Code `profiles` it reaches, its coverage `rate` as `covered` and `eligible` sessions over the last 14 days, and `last_covered`, the time a hook run last covered one of its sessions; `rate` and `last_covered` are null until `cyber ingest` has run and the window has opened, and `rate` for an agent with no session to count; `rate` is the plain count even under the 20 sessions `cyber doctor --coverage` waits for before it gives a percentage).

## cyber chip

```text
cyber chip list [--json]
cyber chip show <name>
cyber chip on
cyber chip write <name> --from <file>
cyber chip undo <name>
```

Your [chips](concepts.md#chips): instructions for one kind of work, one Markdown file each in `chips/` in your home. `list` and `show` need Cyber to be set up no more than a folder, and write nothing; `write` and `undo` are for you, at a terminal ([below](#writing-and-undoing-a-chip)).

`chip list` prints one line per chip, sorted by name: the name, a tab, and its first `# ` heading (nothing after the name when it has none). A file that can't be loaded is listed with why instead: `over cap (<n> bytes)`, `unreadable (<why>)` or `bad name`. Only files ending in `.md` count; dotfiles and folders are passed over. With no chips folder it prints `cyber: chips are off; create <path> to turn them on.`; with the folder and no chip in it, `no chips yet; ` followed by the command that makes the first. `--json` prints an array of `{"name", "heading", "bytes", "problem"}`, where `problem` is `over-cap`, `unreadable`, `bad-name` or null; with no folder it prints `[]`.

`chip show <name>` prints the chip under a one-line header, `cyber chip: <name>` (what agents see keeps the name `cyber`), then a blank line, then the file as written. When the chip can't be loaded it prints one line saying why and how to fix it. It exits 0 either way: the line is the answer, so an agent's shell tool reads it instead of reporting a failure. The `cyber_chip` [MCP tool](mcp.md) returns the same text.

### Turning chips on

`chip on` creates the chips folder, `chips/` in your home, with mode 0700 and nothing in it. Until it exists chips are off. It is for you, at a terminal: it refuses when an agent's marker is set or when stdin or stdout is not a terminal, says that new sessions can start with a chip and that agents get a `cyber_chip` tool to ask for one by name, and asks `Turn chips on? [y/N]`. Only `y` creates the folder, and it prints the path. It refuses when the folder already exists, and `chip write` never creates it. The desktop app's TURN ON CHIPS does the same behind its confirmation sheet.

### Writing and undoing a chip

`chip write <name> --from <file>` makes the chip, or replaces it, with the text of `<file>`; `chip undo <name>` puts back what the last `chip write` replaced. Both are for you: they refuse when an agent's marker is set (`CLAUDECODE`, Codex's, OpenCode's and the others) or when stdin or stdout is not a terminal, before they read or show anything. That is why the text comes from a file and not from stdin: stdin is the terminal the question is asked on.

`write` reads the file once and the current chip once, prints a unified diff of the chip on disk against the new text with every control and direction character escaped (`\u{1b}`, never sent to your terminal raw), a summary line (`craft: 6 412 -> 7 020 bytes of 9 000, 14 lines changed.`, or `new chip craft: 7 020 bytes of 9 000.`), and asks `Write chip craft? [y/N]`. Only `y` goes on, and it writes the bytes it showed. It refuses, and writes nothing, when: the chips folder doesn't exist (it never creates one: that stays your decision), the name isn't a chip name, the file isn't a regular file (a symbolic link or a FIFO is refused, not followed) or is over 9 000 bytes, the text isn't UTF-8, is empty or holds a control or direction character (tabs, line feeds and CRLF are fine), the text is what the chip already holds, another `cyber chip` is writing the same chip (it tries for 5 seconds), or the chip changed since it was read. A chip another editor left over the cap, up to 64 KiB, can be replaced this way; that save can't be undone, and the question says so first.

`undo` shows a diff of the chip on disk against the saved copy and asks `Put back chip craft as it was before cyber chip write on 10 Dec 2026 at 14:02 UTC? [y/N]`, or, when that write created the chip, `Delete chip craft, which cyber chip write created on 10 Dec 2026 at 14:02 UTC? [y/N]`. One level per chip, kept in `chips-undo/` in your home for 90 days. It refuses when the chip was edited after the write (it never throws away a later edit), when the saved copy isn't one `chip write` made, or when it changed since you were asked. Both commands exit 1 on a refusal or a `n`. Each write and undo adds one line, with sizes and hashes and no text, to `logs/person-<yyyy-mm>.jsonl` in your home.

## cyber skills

```text
cyber skills [--json]
cyber skills set <name> on|off --agent claude-code [--profile <name>]
cyber skills undo --agent claude-code [--profile <name>]
cyber skills cost [--loadout <name>|none] [--json]
```

The skills your agents have installed, and Claude Code's per-skill switch. The list writes nothing; `set` and `undo` are for you, at a terminal ([below](#turning-a-skill-on-or-off)); [`cost`](#what-the-skills-cost) measures.

`cyber skills` prints the `claude` it checked (`Claude Code 2.1.340 at ~/.local/bin/claude`), then one block per Claude Code profile, named as [`cyber hooks status`](#cyber-hooks) names them (`default` is `~/.claude`), with each personal skill's name, description and state, and Codex's skills under `~/.agents/skills` after them. A profile's skills are its own `skills/` folder and the plugins its `settings.json` enables; a skill is a folder with a `SKILL.md`, and only its frontmatter's `name` and `description` are read. The state is the profile's `skillOverrides` value for the skill: absent or `"on"` is **On**, `"off"` is **Off**, `"name-only"` is **Name only** and `"user-invocable-only"` is **You only** (Cyber reads these two and never writes them); any other value is shown as **Unknown value**. It is the profile's value, not the session's: a repository's or an organisation's settings can set the same name, and Claude Code decides which applies. A plugin's skills are listed with the `claude plugin disable <plugin>` command that turns the plugin off; a Codex skill has no switch yet. `--json` prints one object: `claude_code` (`check`, `version`, `path`, `switch`, `read_only_why`), `profiles` (each with its `skills`) and `codex`.

### Turning a skill on or off

`set <name> off` writes `skillOverrides.<name>: "off"` in the profile's `settings.json`, and `set <name> on` removes the key; `undo` puts back what the last `set` in that profile replaced. These are the only things Cyber writes in that file for a skill, and it never writes `"name-only"` or `"user-invocable-only"`. Both commands are for you: they refuse when an agent's marker is set or when stdin or stdout is not a terminal, before they read or show anything.

`set` shows the one key and the file it lands in (after following a symbolic link, which is kept), never the rest of the file, which can hold tokens:

```text
Claude Code (default): /Users/me/.claude/settings.json
skillOverrides.design: (absent, so on) -> "off"
New Claude Code sessions in default use this. A running session may not; restart it to be sure.
Turn off skill design for Claude Code (default)? [y/N]
```

Only `y` writes. It refuses, and writes nothing, when: `claude --version` can't be run within 2 seconds, isn't a `X.Y.Z (Claude Code)` line or is below 2.1.129 (the first version where `skillOverrides` works; the skills are then read-only and `/skills` in Claude Code is the way); the name is not a personal skill of that profile, is a plugin's, or differs from its folder's name; the file isn't strict JSON (a comment, a trailing comma or a duplicate key is named, and the file is left alone) or isn't a regular file, or is a link to a folder that doesn't exist (Cyber never creates folders where a link points); the key already holds a value Cyber doesn't write; another Cyber write to the same profile holds the lock (it tries for 5 seconds); or the file changed since it was read, so a rule you added with `/permissions` while the question waited is never overwritten. A switch already in the state asked for prints `cyber: design is already off for Claude Code (default).`, writes nothing, keeps no record and exits 0. A missing `settings.json` is created, mode 0600. The write checks that the new file differs from the old only in that key and that `permissions` is identical, keeps the keys' order, and rewrites whitespace with two-space indentation, as `cyber hooks install` does; when that changes more than the one key, the question says `This also reformats the file.`

`undo` reads its record and the file once, shows the change, and asks `Put back skillOverrides.design ("off" -> absent) in ~/.claude/settings.json, as before cyber skills set on 10 Dec 2026 at 14:02 UTC? [y/N]`. One level per profile, kept in `skills-undo/` in your home for 90 days; the record holds the one value and no path. It refuses when the record isn't one `skills set` made, when the key changed after the write (it never throws away a later edit), or when the record or the file changed since you were asked. `set`'s `--agent` accepts `claude-code` only; Codex and OpenCode have no switch Cyber writes. Each `set` and `undo` adds one line, with the profile, the skill and the two values, to `logs/person-<yyyy-mm>.jsonl` in your home. Both commands exit 1 on a refusal or a `n`.

### What the skills cost

`cyber skills cost` counts, for the current folder, the bytes of each skill's name and description that a session starts with: one block for each Claude Code profile and one for Codex. Each block gives the skill count and the bytes, then the bytes of skills Cyber can hide for one run (a Claude Code personal skill whose folder and `name` agree, and a Codex skill in `~/.agents/skills`) and the bytes of skills it can't, by reason:

| Reason | Skills |
|---|---|
| `plugin` | A Claude Code plugin's skills, which have no per-skill switch |
| `project` | `<folder>/.claude/skills` for Claude Code, `<folder>/.agents/skills` for Codex |
| `system` | Codex's own, in `$CODEX_HOME/skills/.system` |
| `name differs` | A personal skill whose folder name and `name` differ |
| `other value` | A personal skill whose `skillOverrides` value is one Cyber doesn't write (`name-only`, `user-invocable-only`) |
| `settings unreadable` | A personal skill in a profile whose `settings.json` can't be read |

The bytes are the name and the description as written in each `SKILL.md`, counted by Cyber's own reader before any cut the host makes (`cyber skills` itself shortens a description to 1,024 characters for display; `cost` does not). A skill a profile has switched off is not counted. Claude Code's built-in skills have no `SKILL.md` on disk and are named as not counted. `cost` reads files and writes nothing.

`--loadout <name>` adds, for each block, the bytes the [loadout](https://github.com/VanitasCaesar1/cyber/blob/main/docs/designs/loadouts.md) in `loadouts/<name>.toml` in your home would leave, and how many it removes; `--loadout none` is no loadout. A loadout that can't be read stops the command with one line naming the file. `--json` prints one object:

```json
{
  "v": 1,
  "profiles": [
    {
      "agent": "claude-code",
      "profile": "default",
      "skills": 3,
      "bytes": 1537,
      "hideable_bytes": 1525,
      "visible": [{"why": "plugin", "skills": 1, "bytes": 12}],
      "loadout": null
    }
  ],
  "not_counted": ["Claude Code's built-in skills, which have no SKILL.md on disk"]
}
```

`loadout` is `null` or `{"name": "web", "bytes_after": 31}`; `agent` is `claude-code` or `codex`.

## cyber loadout

```text
cyber loadout list [--json]
cyber loadout show <name> [--agent claude|codex] [--profile <name>] [--json]
cyber loadout check <session> [--json]
```

Your [instincts and loadouts](loadouts.md): an instinct is a named group of skills, and a loadout is the instincts one kind of thread needs. They are small TOML files you write, `instincts/<name>.toml` and `loadouts/<name>.toml` in your home. The three commands read files and write nothing; [`cyber claude` and `cyber codex`](#cyber-claude-and-cyber-codex) start an agent with a loadout.

`loadout list` prints the loadouts, then the instincts, each as its name, its description, and the instincts it names or the skills it holds. A file that can't be used says why on the line under it (`problem: instinct "frontend" not found`, a key it shouldn't have, a `protocol` other than `CYBER_V1`, a name that isn't `[a-z][a-z0-9-]{0,31}`, or a reserved name: `loadouts/none.toml`, and `always` named in a loadout's `instincts`). A loadout also has a problem when an instinct it names, or the `always` instinct, can't be read. Only files ending in `.toml` count; dotfiles and folders are passed over. With neither folder it prints `no loadouts or instincts yet` and where to write them. `--json` prints one object, `{"v": 1, "loadouts": […], "instincts": […]}`, each an array of `{"name", "path", "problem"}` with `problem` a string or null.

`loadout show <name>` resolves a loadout for one agent in the current folder and prints what a launcher would do with it. The skills it keeps are those in its instincts and in the `always` instinct, which joins every loadout. For Claude Code, `--profile` names the profile as [`cyber hooks status`](#cyber-hooks) does; without it, `show` uses the profile in `CLAUDE_CONFIG_DIR`, else `default`. For Codex there is one set of skills and no profile. The output has:

- **On**: the skills the loadout keeps that the agent has.
- **Hidden**: the skills Cyber can hide for one run that the loadout doesn't keep.
- **Visible**: the skills Cyber can't hide, each with the reason, as in [`cyber skills cost`](#what-the-skills-cost). Naming one in an instinct changes nothing.
- **Not on claude** (or **codex**): names an instinct lists that the agent doesn't have. That is not an error, so one instinct can serve both agents.
- **Bytes**: the bytes of names and descriptions before and after, counted as `skills cost` counts them.
- **Command**: the arguments a launcher would pass: `claude --settings '{"skillOverrides":{…:"off"}}'` for Claude Code, and for Codex `codex -c 'skills.config=[{path="…",enabled=false}]'` naming each hidden skill's `SKILL.md`. A loadout that hides nothing prints the bare agent. When a Codex skill's path can't be written that way, it prints `Command: none` and the reason.
- **Hash**: the first 12 characters of a SHA-256 of the agent, the profile and the sorted lists of skills on and hidden. Two loadouts with the same hash give the same skill list.

`show` stops with one line naming the file when the loadout can't be read, and `none` is refused because it means no loadout. `--json` prints `{"v": 1, "loadout", "agent", "profile", "hash", "on", "hidden", "visible", "missing", "bytes_before", "bytes_after", "command", "command_problem"}`: `visible` is an array of `{"name", "why"}`, `command` an array of arguments, and `command_problem` null or the reason `command` is empty. `agent` is `claude-code` or `codex`.

`loadout check <session>` reads the session's transcript and compares the skills the agent listed with the loadout's list, which is how you confirm a loadout hid what it said it would. It finds the loadout the session started with in the hook log, resolves it again for the session's agent and profile, reads the first skill listing in the transcript (a Claude Code `skill_listing` record, or Codex's `host_skills` list), and compares: every skill the loadout hides must be absent from the listing, and every skill it keeps must be there. Plugin, project and system skills are in the listing whatever the loadout says, and count neither way.

```text
$ cyber loadout check 4f1c0a1e
session 4f1c0a1e (claude-code), loadout web (flag)
result: pass
listed 31 skills; the loadout keeps 23 and hides 171
```

The exit code is 0 for `pass`, 1 for `mismatch` (it names the skills listed but hidden by the loadout, and the kept ones that weren't listed) and 2 when the check can't be made: the listing can't be read (a transcript shape Cyber doesn't know is never passed), the session has no loadout in the hook log, or the loadout or profile can't be read now. When the loadout's files or the skills changed since the session, the hash Cyber computes today differs from the one the hook logged, and `check` says it compared with today's list. `--json` prints `{"v": 1, "session", "agent", "loadout", "expected_hash", "listed", "unexpected", "absent", "result"}`, with `result` one of `pass`, `mismatch` and `unreadable`.

## cyber claude and cyber codex

```text
cyber claude [--loadout <name>|none] [--quiet] [--] [<args>...]
cyber codex [--loadout <name>|none] [--quiet] [--] [<args>...]
```

Start the agent with a [loadout](loadouts.md): the personal skills outside the loadout (and outside your `always` instinct) are hidden for this run only, through command-line flags. No agent file is changed. Without a loadout, they run the real `claude` or `codex` with your arguments and nothing added, so an alias such as `alias claude='cyber claude'` is safe to keep; Cyber never writes that line for you.

`--loadout` and `--quiet` are Cyber's only flags, and only before the first argument that is neither, or before `--`. Everything from there on goes to the agent unchanged, `-h`, `--help` and `--version` included; Cyber's own help is `cyber help claude`. They need macOS or Linux, where Cyber replaces itself with the agent, so the agent's terminal, signals, umask and exit code are what they would be without Cyber.

The loadout is, in order: `--loadout <name>` (`--loadout none` means no loadout, `always` included), the `project:` entry in `loadout_defaults` with the longest folder that holds the current folder, then the `profile:` entry for the profile (`codex` for Codex), then none. A resumed session goes through the same order, so resume with `cyber claude --loadout web --resume <id>`.

With a loadout, `cyber claude` passes one `--settings '{"skillOverrides":{…:"off"}}'` naming each personal skill to hide, and prints one line to stderr, such as `cyber: web: 23 skills on, 171 hidden, 8 visible (plugin: 6, project: 2)` (`--quiet` drops it). It sets `CYBER_LOADOUT`, `CYBER_LOADOUT_HASH`, `CYBER_LOADOUT_VIA` and `CYBER_LAUNCHED` for the agent's start hook, which logs them ([the hook log](#the-hook-log)). `cyber codex` passes `-c 'skills.config=[{path="…/SKILL.md",enabled=false},…]'` the same way. Skills Cyber can't hide (from plugins, the project, or the agent itself) stay visible, and the line counts them.

**When it can't apply the loadout, it starts the agent anyway.** It prints `cyber: <name> not applied: <reason>; starting <agent> unchanged` and runs the agent with your arguments alone, as plain `claude` would, even with `--quiet`. The reasons: the loadout or an instinct it names isn't found; a file doesn't parse, has a key it shouldn't or a `protocol` other than `CYBER_V1` (the line names the file); your own arguments hold `--settings` (Claude Code) or a `-c` or `--config` for `skills.…` (Codex), which Cyber passes as given instead of merging; a Codex skill's path can't be written as a TOML string; there is no Claude Code profile to read.

**Finding the real agent.** It looks through `PATH` in order for an executable named `claude` or `codex` that isn't Cyber's own binary. A script named `claude` that itself runs `cyber claude` would loop, so when `CYBER_LAUNCHED` names the launcher's own process or its parent, it prints `cyber: the claude on PATH runs cyber claude again; run the real claude by its path` and exits 127. With no agent on `PATH` besides Cyber it prints `cyber: no claude on PATH besides cyber` and exits 127. The launcher doesn't run `claude --version` on each start; `cyber doctor` checks that the agent on `PATH` is new enough (Claude Code 2.1.129 or later, Codex 0.177.3 or later) when you have loadouts, and an older Claude Code simply shows every skill.

**Codex.** `cyber codex` is built the same way, but until 1.2.2, `cyber codex --loadout` (or a Codex default) fails open with the reason `codex loadouts come in 1.2.2`, and starts Codex unchanged.

## cyber init

```text
cyber init [--workspace <path>] [--notes-dir <dir>] [--entry-note <file>] [--add-root <path>]... [--force]
```

Writes `config.toml` in your home and, if it does not exist, the workspace's `.cyber/`. With no flags and outside a workspace it writes a history-only configuration, the same one `cyber start` writes.

| Flag | Meaning |
|---|---|
| `--workspace <path>` | The workspace. Default: the current directory when it holds `.cyber/` or the notes flags are given. It must be a directory. Cyber stores its canonical path. |
| `--notes-dir <dir>` | The notes directory, relative to the workspace, without `..`. Needed to create `.cyber/`. |
| `--entry-note <file>` | The entry note, relative to the workspace, without `..`. Needed to create `.cyber/`. |
| `--add-root <path>` | Another folder of transcripts to read, absolute or under `~/`. Repeatable. |
| `--force` | Overwrite `config.toml` and the files `init` writes under `.cyber/` (including the core pack). |

`--notes-dir` and `--entry-note` must be given together. Without `--force`, `init` refuses (exit 1, naming the path) if `config.toml` exists, or if you give the two flags for a workspace that already has a `.cyber/`. It checks everything before it writes anything. It prints `wrote <path>` or `kept <path>` for each path. If `.cyber/` exists and you give neither flag, it keeps `.cyber/` and writes only `config.toml`. In a workspace that is already set up (its `config.toml` names this workspace), `init` with no flags does not refuse: it only adds the git rules below and says so.

Whenever it writes or keeps a workspace, `init` adds the lines that are missing (and only those) to `.cyber/.gitignore` (`snapshots/`, `sessions/`, `reports/`, `dream-state.json`), the workspace's `.gitignore` (`/<log_path>`) and its `.gitattributes` (`/<notes_dir>/**/*.md merge=union`), printing `updated <path>` for a file that gained lines. See [Sharing a brain in a team](sharing.md).

If the notes folder does not exist, `init` creates it (`created <dir>/ (it did not exist)`). If the entry note does not exist, it writes a starter entry note you can edit (`wrote <note> (a starter entry note: edit it)`). It never overwrites a file. When you add a workspace to a history-only setup whose index already holds sessions, it prints `<n> sessions are indexed (sub-agents included): run cyber ingest --full to give the ones that belong to this workspace a session record (...)`, where the note in brackets says that `--full` refuses when it would drop sessions whose transcripts agents deleted.

## cyber add

```text
cyber add <source> [--registry <index.json>] [--dry-run]
```

Copies a pack into `.cyber/packs/<name>/` after checking it and having it reviewed in a fresh context. `<source>` is a path (`./dir`, `../dir`, `/dir`, `~/dir`) or an https git URL, `https://host/repo[//dir][@ref]`, or the name of a pack listed in a registry index.

| Flag | Meaning |
|---|---|
| `--registry <index.json>` | The `index.json` that `cyber-registry build` wrote. Required for a bare name; `cyber packs diff` and `cyber packs update` take it too ([The registry](registry.md)). |
| `--dry-run` | Validate and print the summary; write nothing and make no model call. |

It prints the summary (`pack`, `source`, a `pass` line for each pass, a `template` line for each template, `files`), then `review <id> <verdict>: <notes>`, then `wrote .cyber/packs/<name>/`. Exit 1 when the pack does not validate, when its name or a pass name is already used, when the reviewer rejects it, and when the review cannot run. [Packs](packs.md#using-a-pack) shows the output and what each step does.

## cyber ingest

```text
cyber ingest [--full [--drop-missing]] [--progress]
```

Walks `transcript_roots`, indexes every transcript whose content changed, and creates a derived session record for every transcript that has no declared one and belongs to the workspace: the session ran inside the workspace's folder (or one of its git worktrees), or read, edited or cited one of its notes. Other projects' sessions are indexed but leave nothing in the workspace. Output: `indexed <n> files, skipped <m>, derived <k> sessions`; when it removed records of other projects' sessions (a workspace written by an older version is cleaned once), a second line says how many and why. If another ingest is running it prints `ingest already running` and exits 0.

| Flag | Meaning |
|---|---|
| `--full` | Build a new index from every transcript and swap it in. Use it to give already-indexed sessions their records after you add a workspace, or to repair an index. It refuses, and changes nothing, when the index holds parsed sessions whose transcript no longer exists (it prints how many, by tool, and their dates), and when the disk beside the index has less free space than the index's size plus a tenth. |
| `--drop-missing` | With `--full`, rebuild even though those sessions will be dropped from the index. The index may hold the only copy of them. Type it yourself. |
| `--progress` | Write one JSON line per file to stderr as it is read. |

A transcript that fails to parse is recorded, skipped until it changes, and shown by `cyber doctor`. A line that is not valid JSON is skipped with a warning. Redaction runs before any text is indexed ([Security and privacy](security.md)).

## cyber recall

```text
cyber recall <query> [--limit <n>] [--json] [--raw]
```

Searches every indexed turn: user text, assistant text, tool calls and tool results. Results are ranked by relevance, newer turns first among equals.

| Flag | Meaning |
|---|---|
| `<query>` | A phrase to find. Cyber quotes it, so words must appear together in order. |
| `--limit <n>` | The most turns to print, 1 or more (0 is refused, since it would print none). Default 20, at most 200. |
| `--json` | One JSON object per line: `session`, `tool`, `ts`, `role`, `tool_name`, `snippet`, `score`. |
| `--raw` | Pass the query to the index as written, in SQLite FTS5 syntax. A syntax error exits 1 with the index's message. |

Text output is one line per turn: `<session> <tool> <ts> <role> [<tool_name>] <snippet>`. The snippet has line breaks and runs of spaces folded into single spaces. `<tool_name>` appears only for tool turns. With no index, the command fails; run `cyber ingest` first.

## cyber context

```text
cyber context [--task <text>] [--session <id>] [--budget <bytes>] [--parts required|optional|all] [--json]
```

Prints the context block described in [The context budget](concepts.md#the-context-budget).

| Flag | Meaning |
|---|---|
| `--task <text>` | The task. Adds the relevant-notes part. |
| `--session <id>` | A declared or derived session id. Adds the session line. An unknown id exits 1 with `no session <id>`. |
| `--budget <bytes>` | The limit. Default: `budget_bytes` from `.cyber/cyber.toml`. |
| `--parts` | `required`, `optional` or `all` (the default). |
| `--json` | Print one JSON line instead of the block. |

Parts that did not fit go to stderr as `omitted: <part> (<bytes>)`. If the required parts exceed the budget, the command prints `context over budget: <required> > <budget>` and exits 1.

With `--json` the command prints one line with the block and how it was built: `text` (the block), `bytes` (its size), `budget`, `omitted` (a list of `{"part", "bytes"}` for each part that did not fit, which `--json` does not also print to stderr), `required` (the notes the block's `required:` part names, as paths relative to the workspace) and `relevant` (the notes its `relevant:` part lists, in order, as paths). Each is empty when its part was not compiled or was omitted.

```text
$ cyber context --task "how long do we keep the nightly backups" --json
{"budget":25600,"bytes":400,"omitted":[],"relevant":["notes/Search index.md","notes/Backups.md"],"required":[],"text":"# START HERE\n\nTern is an open-source, ... \nlinter: overdue=0 dangling=0\n"}
```

(The `text` is shortened here.)

## cyber show

```text
cyber show session <id> [--json]
cyber show proposal <id> [--json]
cyber show note <path> [--json]
cyber show day [YYYY-MM-DD] [--offset +01:00] [--json]
```

Read-only. It prints what the desktop work needs to show: a session's turns, a dreaming proposal with its receipts and evidence, and a note's lint findings and receipts. It needs an index (run `cyber ingest` first). Text output folds each text onto one line; with `--json` each record is printed compact, as its file holds it.

| Subcommand | Text output | `--json` |
|---|---|---|
| `session <id>` | The session's log line, then one line per indexed turn: `<ordinal> <role> [<tool_name>] <text>`. | The session record as its file holds it (`null` when there is none), then one object per turn: `ordinal`, `role`, `ts`, `tool_name`, `text`. |
| `proposal <id>` | The proposal (`proposal <id> <pass> <note> <kind>`, then `old:`, `new:` and `reason:`), one `receipt` line for each receipt, and one `evidence` line for each cited turn. | One object with `proposal`, `receipts` and `evidence`. |
| `note <path>` | One `lint <kind> <detail>` line for each finding, then one `receipt` line for each change receipt that names the note. A note with neither prints nothing. | One object with `note`, `lint` and `receipts`. |
| `day [date]` | The day's totals (`2026-03-03: 3 sessions, 4 sub-agents, 210 turns, 12 edits, 1 pull request`), counted as the overview counts them: a sub-agent is a session with a parent, an `-agent-` id or one delegated by another session that day, one line per top-level session with a turn that day (`<title> · <turns> turns · <edits> edits · <ending> · <id>`, most turns first; the ending is `completed`, `usage limit`, `rate-limited`, `interrupted` or `still open`), then one line per failure along the way. The day is today when left out, in the `--offset` time zone (this machine's by default, as the overview uses; an offset is written `+09:30` and runs from `-12:00` to `+14:00`, anything else exits 1). It reads the rollup `cyber ingest` writes (`rollup.sqlite` in your home, a cache rebuilt from the index); without one it exits 1 saying to run `cyber ingest`. | One object with `date`, `sessions`, `agents`, `turns`, `edits`, `pulls`, `events` and `rows`. |

`<path>` is relative to the workspace. An unknown session id exits 1 with `no indexed session <id>`; an unknown proposal id exits 1 with `no proposal <id>`, and text that is not an id exits 1 saying what an id looks like and that `cyber show note <path>` lists a note's receipts with their proposals.

```text
$ cyber show session eval-01
- 09:12 claude-code eval-01 — check how long backups are kept — ended 09:15 — turns 13 — notes: [[Backups]] — handoff: no — dreaming: 1 confirmed, 0 rejected
0 user can you check how long nightly backups are kept? i think the cron job prunes old dumps
1 assistant Looking at the prune job now. Nightly backups are still kept for 14 days in the config I remember.
...
$ cyber show proposal 01M6X6VZNF8X666HVGCVJZD4FE
proposal 01M6X6VZNF8X666HVGCVJZD4FE consolidate notes/Backups.md replace
old: Nightly backups are kept for 14 days.
new: Backups are now kept for 30 days after the retention change.
reason: stub
receipt 01M6X6VZNTGPYXYWFBCW5RQFXH confirm consolidate-reviewer applied 2026-11-08T09:12:13.258708Z stub
receipt 01M6X6VZSSTVQA135WF8HE5VW3 revert human applied 2026-11-08T09:12:13.363188Z 
evidence eval-01 7 assistant Backups are now kept for 30 days after the retention change.
$ cyber show note notes/Backups.md
receipt 01M6X6VZNTGPYXYWFBCW5RQFXH confirm 01M6X6VZNF8X666HVGCVJZD4FE 2026-11-08T09:12:13.258708Z
receipt 01M6X6VZSSTVQA135WF8HE5VW3 revert 01M6X6VZNF8X666HVGCVJZD4FE 2026-11-08T09:12:13.363188Z
```

(That run used the synthetic eval set and a stand-in model.)

## cyber view

```text
cyber view morning [--json]
cyber view strip [--json]
cyber view map [--json] [--arrangement <file>] [--view <W>x<H>]
cyber view note <path> [--json]
cyber view guard [--days N] [--json]
cyber view counts [--json]
```

Read-only. The night's models ([the night map](https://github.com/VanitasCaesar1/cyber/blob/main/docs/designs/app-night-map.md)): `--json` prints what a reader draws, and the site's live demo is generated from it. Text output is a short summary of the same.

| Subcommand | What it holds |
|---|---|
| `morning` | The last night pass (when it started and ended, sessions read by agent, notes checked), the rules waiting for you with the words they came from and the note each goes into, the changes the pass applied (a short was and now, the receipt, the `cyber revert` arguments that undo it) and the ones its reviewer rejected, with the reviewer's reason. |
| `strip` | Activity from yesterday's midnight to now in the rollup's 15-minute buckets, the buckets with a correction, the night and the pass in it. |
| `map` | Every note with its folder, a one-sentence summary (its `summary:` front-matter field, else its first sentence), sessions that read it this week by agent, its flags (fixed last night, rules waiting, fix rejected, stale for N days, read by every session), the links between notes, and the map's rectangles and lines at each zoom level (`out`, `mid`, `in`), in points at 100 %. `--arrangement <file>` lays the map out as a reader does for a person who arranged it (a JSON file, `{"columns": [["folder:Runbooks", "note:notes/index.md"], ...]}`), and `--view <W>x<H>` lays Cyber's own layout out for a view that many points wide and high (`1220x690`, each side 100 to 20000): the number of columns that shows the whole map largest there. |
| `note <path>` | One note's panel: its summary, kept rules with the day each was kept, pending rules with their evidence, readers by agent, links out and in, and its receipts with undo. `<path>` is relative to the workspace, or to the notes folder. |
| `guard` | The guard's incidents of the last 7 days (`--days`, 1 to 14) in plain words: a title, a sentence, the command, the target (a host, a path, an origin, the model provider) and why it matters, a severity, what to do, and the brief *Fix with* starts a session with. Never a secret's value. |
| `counts` | The top bar's badges (rules waiting, sessions waiting on you, important guard incidents), when ingest last finished, and the runner that answers `cyber ask`. |

A night pass's report records when it started from 0.7.0 on (`started:` after `status:`); for older reports `morning` gives no duration.

## cyber session

```text
cyber session start --tool <claude-code|codex|dsh|opencode|muse|command-code|cursor|gemini> --session <id> [--task <text>]
cyber session end --session <id> [--note <path>]... [--handoff <file>|-] [--no-change <reason>]
```

Both subcommands print nothing on success.

`start` writes a declared session record, or reopens an existing declared one with the same id (its `ended` is cleared, and everything else, including the task, is kept). An id that is not 1 to 128 letters, digits, `_` or `-` exits 1 with `invalid session id`.

| Flag of `end` | Meaning |
|---|---|
| `--session <id>` | The declared session to end. A missing or derived id exits 1 with `no declared session <id>`. |
| `--note <path>` | A note the session touched, relative to the workspace. Repeatable. |
| `--handoff <file>` | A Markdown handoff naming notes with `[[...]]` links. A file path, or `-` to read stdin. |
| `--no-change <reason>` | Why the session changed no note. |

If you give neither `--note` nor `--handoff` nor `--no-change`, the session records the reason `unspecified`.

## cyber config

```text
cyber config show [--json]
cyber config set <key> <value> [--yes]
cyber config unset <key> [--yes]
cyber config add <key> <value> [--yes]
cyber config remove <key> <value> [--yes]
```

Shows or changes one setting in `config.toml` or `.cyber/cyber.toml`. It prints the change and writes it only with `--yes`.

| Subcommand | Does |
|---|---|
| `show` | Prints both files' paths, then every setting `set` and `add` know, plus `reviewer_command_override` and each `role.<role>` and `fallback.<role>` that is set, with the value in force and where it comes from: `config.toml`, `.cyber/cyber.toml` or `default`. A history-only home has no workspace, so the workspace's settings are left out. A loosening that waits for `cyber accept` is named under them. `--json` adds `settings`, a list of `{"key", "value", "from"}` with `from` one of `config`, `workspace` or `default`, and `waiting`. |
| `set` | Sets `ingest_interval_minutes`, `dream_at`, `budget_bytes`, `lessons` (`on` or `off`), `snapshot_keep_days`, `model_command`, `member`, `share_lessons`, `scorecard_holdout` (`on` or `off`: the Scorecard's holdout), `auto_keep` (`on` keeps a reviewed rule seen in 3 or more sessions without asking; `cyber lessons undo` takes it back), `rules_budget_bytes` or `reinject_every`; `role.<role> <runner>` and `fallback.<role> 'a,b'` set [runners](#cyber-runners)' roles; `guard.fail`, `guard.timeout_ms`, `guard_note`, `team.inbox` and `min_cyber_version` set the security settings, which also raises `min_cyber_version` to 0.6.0 and adds `workspace_id` (a loosening then waits for [`cyber accept`](#cyber-accept)). `share_lessons` other than `off`, `auto_keep` and `memory_sources` need you at a terminal. |
| `unset` | Removes a key's line, so its default applies. |
| `add`, `remove` | Add or remove a value of a list: `transcript_roots`, `exclude_roots`, `required_notes`, `passes_off`, `chip_defaults` and `loadout_defaults` (person-only keys: entries `profile:<profile>=<chip>` or `project:<folder>=<chip>`, and the same naming a [loadout](loadouts.md)). A new `transcript_roots` or `exclude_roots` entry is an absolute path or starts with `~/`; a relative one is refused (`remove` takes any entry, so an old one can still go). |

`model_command` takes a JSON array of strings or words separated by spaces, and is written as a one-line array:

```sh
cyber config set model_command '["claude","-p","--output-format","json"]' --yes
cyber config unset model_command --yes
```

The second command restores the default.

`dream_at` is `HH:MM` on a 24-hour clock, two digits each (`04:30`, not `4:30`); anything else is refused with that sentence. `role.<role>` and `fallback.<role>` name runners that exist: `cyber runners` lists them, and a name it does not list is refused as such.

## cyber runners

```text
cyber runners [--json]
cyber runners add <name> --preset claude|command [--model <id>] [--effort <level>] [--account <dir>]
                  [--domain <label>] [--argv <json>] [--reply <mode>] [--allow-tools] [--yes]
cyber runners remove <name> [--yes]
cyber runners migrate [--yes]
cyber config set role.<role> <runner> [--yes]
cyber config set fallback.<role> '<runner>[,<runner>…]' [--yes]
cyber config unset role.<role> [--yes]
```

`cyber runners` lists each runner (preset, model, effort, account, data domain, whether it runs in the sandbox), each role with its runner and fallbacks (a fallback in another data domain shows as refused), any reason a runner may not serve a role, the agent CLIs on `PATH`, and the sandbox this machine has. The changes print what they remove and add in `config.toml` and write only with `--yes`; a change that would leave the tables unusable is refused. `add` on a configuration with `model_command` or `reviewer_command_override` moves those into `[runners]` in the same change. `remove` refuses a runner a role or a fallback names. `migrate` turns the older keys into `[runners.custom]` and `[runners.custom-review]`; migrated runners run in the sandbox with the limited environment, so a command that needs a variable gets `env_pass`. The keys are in [Configuration](configuration.md#runners-which-cli-model-and-account-cybers-own-calls-use).

```sh
cyber runners add work --preset claude --account ~/.claude-work --model claude-opus-5-5 --effort high --domain acme --yes
cyber config set fallback.default claude --yes
cyber doctor --model
```

Receipts record the runner's name, preset, model, effort, data domain, whether it was sandboxed, and any fallback; never its account folder.

## cyber hooks

```text
cyber hooks install   [--all] [--agent <claude-code|codex|cursor|gemini|opencode|dsh>] [--user] [--yes] [--dry-run] [--json]
cyber hooks uninstall [--all] [--agent <agent>] [--user] [--dry-run] [--json]
cyber hooks status    [--all] [--agent <agent>] [--user] [--json]

cyber hooks install|uninstall|status --workspace <dir>    a project copy, Claude Code only
```

Adds, removes or checks Cyber's hooks in each agent's own user-level settings, so that a session in any folder, in any profile, reaches Cyber. Any form but `--workspace` means `--all`: a bare `cyber hooks install` installs everywhere, and `--agent` narrows it to one agent.

| Agent | File |
|---|---|
| Claude Code | `settings.json` of every profile: `$CLAUDE_CONFIG_DIR` when it is a folder (read from the shell you run the command in, so a profile that is not named `~/.claude-*` is hooked only when it is set there), `~/.claude`, and each `~/.claude-*` folder that holds a `settings.json` or a `projects/` folder. Other `~/.claude-*` folders (a `~/.claude-backup`) are not profiles and are skipped. |
| Codex | `$CODEX_HOME/hooks.json` (`~/.codex/hooks.json`) |
| Gemini CLI | `~/.gemini/settings.json` |
| Cursor | `~/.cursor/hooks.json`, the session-start hook only |
| OpenCode, dsh | No file. Their plugins install themselves and ask Cyber at each session start ([`cyber hook`](#cyber-hook)); Cyber records only your no. |

With no `--agent`, Cyber skips an agent whose folder does not exist on the machine. With `--agent <name>` it creates the folder. `--agent claude-code` also adds the default profile (`$CLAUDE_CONFIG_DIR`, else `~/.claude`) when it is missing.

Each agent gets its three hooks (`SessionStart`, `UserPromptSubmit`, `SessionEnd`), once each, and everything else in its file stays as it is. Gemini CLI calls its prompt event `BeforeAgent`, and each of its hooks has a `name` that `/hooks` shows. Cursor has only `sessionStart`, which gives a new chat the start block; for the notes relevant to a task, add the [MCP server](mcp.md) (`cyber mcp install --client cursor`). A Claude Code profile that had only the old rules-only entry (`cyber hooks install --user` before this release) gets the full hook in its place. A settings file Cyber cannot read as JSON (one with comments) is refused and left as it is; Cyber still tries every other file and writes the ones it can, then prints only the error, naming each refused file, and exits 1. It prints no report of the files it did write, so run `cyber hooks status` to see them. A file that is a symbolic link, a dotfiles repository's, is written through to its target; when the target is inside a git work tree, the command warns that committing it would carry Cyber's absolute paths to other machines.

The hooks act for every session, and Cyber checks each session's folder itself. Where the workspace serves the session, the session gets the workspace's block; anywhere else it gets your machine-wide rules, or nothing ([How a session's folder is read](concepts.md#how-a-sessions-folder-is-read)). Codex runs a new hook only after you trust it: it lists Cyber's hooks for review the next time it starts, or use `/hooks`. Cyber never writes that trust for you.

Every hook runs Cyber by an absolute path to the real binary, `cyber`: a `cyber` on `PATH` that is this binary, else one in `~/.local/bin`, `~/.cargo/bin`, `/opt/homebrew/bin` or `/usr/local/bin`, so an upgrade does not leave a hook naming a folder that is gone. When there is no such link, the hooks name the binary's own path, and install warns that it may be a versioned folder and says to link it into `~/.local/bin`. Each install writes the path it chose to `bin-path` in your home for the plugins. Another `cyber` ahead of it on `PATH` never sees your sessions. A hook's command reads `/path/to/cyber hook session-start`.

**What it prints.** `install` prints one line per file, then a line per project copy and warning:

```text
installed   ~/.claude/settings.json
replaced    ~/.claude-client/settings.json (rules only, now the full hook)
unchanged   ~/.gemini/settings.json
kept off    ~/.codex/hooks.json (cyber hooks install --agent codex turns it on)
skipped     ~/.claude-backup (not a profile)
```

`uninstall` removes only Cyber's hook entries, and prints `removed` or `unchanged` for each file. It never removes `cyber guard check`, which shares those files: `cyber guard uninstall` removes that. `status` prints one row per profile and agent, with its state: `installed`, `rules only`, `plugin` (no hook, but the profile enables Cyber's Claude Code plugin), `broken` (an entry names a binary that is gone), `missing` (no Cyber entry, or only some of them), `off`, `excluded` or `not a profile`; in the `row` lines of `cyber doctor --coverage` an OpenCode or dsh row whose sessions never asked Cyber reads `plugin not updated`. With `--agent codex` it prints one row per file.

```text
claude-code  default   installed     ~/.claude/settings.json
claude-code  client    rules only    ~/.claude-client/settings.json
claude-code  old       broken        ~/.claude-old/settings.json (names ~/.cargo/bin/cyber, which is gone)
claude-code  backup    not a profile ~/.claude-backup
codex                  off           ~/.codex/hooks.json
gemini                 missing       ~/.gemini/settings.json (partly installed)
```

`--dry-run` prints what would change and writes nothing; its lines say what the command would do (`would install`, `would remove`) where a real run says what it did (`installed`, `removed`). `--json` prints the same as one JSON object, for a tool to read; on its own it describes what was done.

The JSON of `install` and `uninstall` is one object with `v` (1) and these lists, each file in one of them: `written`, `replaced`, `unchanged`, `removed` (files whose Cyber entries were removed), `kept_off` and `off` and `turned_on` (rows with an agent, a profile and a file, the file null for OpenCode and dsh), `plugin_profiles` (profiles whose Cyber plugin still gives its block), `removed_copies` and `kept_copies` (project copies, each kept one with a `why`: `other-home`, `pinned-home`, `other-binary`, `edited`, `elsewhere` or `profile-off`), `skipped` (a folder and a `why`: `not-a-profile`, `excluded` or `no-folder`), `copies_unreadable`, `copies_unfinished` and `warnings` (each with a `kind`: `unlinked-binary`, `shared-settings` or `non-default-home`). `status --json` has `v`, `rows` (agent, profile, `dir`, file, state, notes, `on_at`), `copies`, `copies_unreadable`, `copies_unfinished` and `warnings`. A program reading either ignores keys it does not know.

**Saying no.** `cyber hooks uninstall` records your no in `installed-hooks.json` in your home. After a bare `uninstall` (or `--all`), a later bare `install` turns everything back on. After `uninstall --agent codex`, a bare `install` leaves Codex off, lists it as `kept off`, and does not hook a Codex folder it finds later; only `cyber hooks install --agent codex` turns it back on. The same goes for `opencode` and `dsh`: `uninstall --agent opencode` records the no and says to remove the plugin in OpenCode, and `install --agent opencode` clears it. A row that is off never opens a coverage gap ([`cyber doctor`](#cyber-doctor)), but its sessions still count as misses with the reason `hooks off`, so they stay in the rate. To stop counting new ones, add the agent's transcript folder to `exclude_roots` (below); sessions Cyber has already read stay in the rate until they are older than its window. To keep Cyber out of one Claude Code profile, add its folder, or its `projects` folder, to `exclude_roots`: the row reads `excluded`, install removes Cyber's entries from that profile, and Cyber no longer reads its sessions.

**Project copies.** Earlier versions of Cyber put their Claude Code hooks in a project's `.claude/settings.local.json`. `install` finds those copies in the workspace's folder and in the folders your sessions ran in. It removes an exact copy (asking first on a terminal, unless you pass `--yes`), but only from the workspace's own `.claude/settings.local.json`, and only when the same run leaves every Claude Code profile hooked: a project copy serves the sessions of every profile in its folder, so it stays while any profile has no hook. With no terminal and no `--yes`, it lists the copy and leaves it. Every other copy stays and is listed with why: it was edited by hand, it names another home or another binary (and so may give a second block; an exact copy in the workspace's own `.claude/settings.local.json` is removed even when it names another binary), it sits in a shared `.claude/settings.json` or another folder (Cyber does not touch a file a team may commit), or a profile has no hook yet. `cyber hooks uninstall --workspace <folder>` removes a copy on request. `uninstall --all` never removes one; it lists them.

`--workspace <dir>` writes the old project copy (the folder has to exist: `install` and `status` exit 1 saying it does not, before they write anything), `<dir>/.claude/settings.local.json`, for Claude Code only; it is not combined with `--all`, `--user` or another agent. `--user` is the same as `--all --agent claude-code` and stays for scripts. With `--workspace`, `install --yes` moves hooks that a Cyber before 0.5.0 put in a shared `.claude/settings.json` into the local file, taking out Cyber's entries only.

**Which home the hooks serve.** A user-level hook serves the home its agent's own environment names (`CYBER_HOME`), else the default folder. When you install from a shell whose `CYBER_HOME` is another folder, install warns that agents started elsewhere (from the Dock, by another app) reach the default folder instead.

**A profile created later** is not hooked until `cyber hooks install` runs again; `cyber doctor --coverage` shows it. Cyber never writes an agent's settings during ingest.

## cyber accept

```text
cyber accept
cyber accept --list
```

Accepts, on this machine, the security settings in `.cyber/cyber.toml` and the guard rules that a change has loosened ([the accept rule](security.md#the-accept-rule)). It lists each one (the value in force and the value in the file) and asks. It needs a terminal on stdin and stdout and refuses when an agent's marker is in its environment; there is no `--yes`. `--list` only lists, and anyone may run it. `cyber guard accept` is the same command.

## cyber guard

```text
cyber guard check --agent <claude-code|codex|cursor|gemini|dsh|opencode>
cyber guard test [--days <n>] [--json]
cyber guard install [--agent claude|gemini|codex|cursor] [--yes]
cyber guard uninstall [--agent claude|gemini|codex|cursor] [--yes]
cyber guard allow <host|origin|keychain|path> <value> [--note] [--yes]
cyber guard add --lesson <id> [--action warn|ask|block] [--yes]
cyber guard status
cyber guard accept [--list]
```

The [guard](security.md#the-guard).

| Subcommand | Does |
|---|---|
| `check` | What the hooks run: reads one pending tool call as JSON on stdin and prints the agent's answer (nothing when no rule matched). Answers within `[guard] timeout_ms`, else as `fail` says. |
| `test` | Runs the rules over your indexed calls of the last `--days` (30) and prints, per rule, how many it would warn on, ask about or block at its written action, with examples. Acts on nothing and calls no model. |
| `install` | Lists every Claude Code account's `settings.json` (`$CLAUDE_CONFIG_DIR`, `~/.claude`, `~/.claude-*`), or with `--agent gemini` `~/.gemini/settings.json`, or with `--agent codex` `$CODEX_HOME/hooks.json` (Codex then asks you to trust the hook at its next start, or in `/hooks`), or with `--agent cursor` `~/.cursor/hooks.json`, and the entry it adds; writes with `--yes`. The entry runs this binary by its absolute path. It never writes a workspace's settings. |
| `uninstall` | Removes the guard's entry, keeping everything else; writes with `--yes`. |
| `allow` | Adds a host (`remote-script`), a clone origin (`fresh-clone-exec`), or a keychain service or credential path glob such as `~/.npmrc` (`credential-read`) to `guard/machine.toml` in your home, or with `--note` to the team's guard note. Prints the change; writes with `--yes`. It takes effect after `cyber accept`. |
| `add` | Adds the guard rule of a lesson to `guard/machine.toml` in your home. You, at a terminal; refused for an agent, with or without `--yes`. It checks the lesson (route `guard`, a proposal this Cyber can read, pending or kept, not already added), replays the rule again on your last 30 days of calls, and refuses with the numbers when it no longer catches the corrected call in two sessions or fires on more than 1% of other calls. Without `--yes` it prints the rule, its name (`<lesson title> [L-<id>]`), its reason (the lesson's rule) and the replay, and writes nothing. With `--yes` it appends the rule to `machine.toml` as text (your comments and other rules stay), records the replay as the rule's measurement, keeps a pending lesson, and writes a `guard-add` line to the kept log. It then prints the same rule without `repo`, for a team's guard note, which you commit by hand. `--action` replaces the proposal's action. A new rule takes effect as any new rule does: measured at or under 5% of your calls (and at least 200 calls), an `ask` or `block` rule acts at once, otherwise it warns. From the next session on, the lesson's line leaves the start block while the guard holds the rule: it is in force as `ask` or `block`, its `repo` covers the session's folder, and the agent has the guard installed. A `warn` rule, a rule still being measured, an agent without the guard (OpenCode's plugin guard included), and a rule a note or a teammate added leave the line where it was, and the hook log's `held` lists the ids it left out. `cyber lessons undo <id>` takes the rule out again, and the line returns once the rule is no longer in force. |
| `status` | Where the guard is installed, the rules in force, `fail` and the timeout, what waits, and today's counts. |

```sh
cyber guard install --yes        # every Claude Code account on this machine
cyber guard test --days 30       # what it would have flagged
```

For dsh and OpenCode, set `guard: true` in the plugin's options ([dsh](https://github.com/VanitasCaesar1/cyber/tree/main/plugins/dsh), [OpenCode](https://github.com/VanitasCaesar1/cyber/tree/main/plugins/opencode)).

## cyber mcp

```text
cyber mcp [--allow-write]
cyber mcp install --client <cursor|claude-desktop|gemini|windsurf|zed|vscode|claude-code> [--write] [--allow-write]
```

`cyber mcp` is an MCP server over stdio, started by an MCP client such as Cursor, Gemini CLI or Zed. Its tools are `cyber_context`, `cyber_recall`, `cyber_ask`, `cyber_day` and `cyber_incidents`, each returning the text of the matching command, redacted; `--allow-write` adds `cyber_note_correction`, which queues a correction to the Inbox after a fresh-context review, and `cyber_chip` is listed while your chips folder exists (not redacted: it is your own file). `cyber mcp install` prints the client's configuration entry for Cyber, and with `--write` merges it into the client's file after a backup. See [Any MCP client](mcp.md).

## cyber hook

```text
cyber hook session-start [--plugin | --rules-only] [--agent <claude-code|codex|cursor|gemini|opencode|dsh>]
cyber hook prompt [--agent <claude-code|codex|gemini|opencode>]
cyber hook session-end [--agent <claude-code|codex|gemini>]
```

What the agents' hooks run, as `cyber hook …` ([`cyber hooks`](#cyber-hooks) writes them; you rarely run these by hand). Each reads the hook's JSON on stdin (it needs `session_id`; `prompt` also needs `prompt`; `cwd` names the session's folder). A hook always exits 0, and it prints nothing on stderr: whatever goes wrong, the session is untouched, and the hook log says what happened ([the hook log](#the-hook-log)).

For each session Cyber reads its folder and decides what it gets ([How a session's folder is read](concepts.md#how-a-sessions-folder-is-read)). Where the workspace serves the session, the hook gives the workspace's block. A kept lesson whose guard rule you added with `cyber guard add` is left out of its Rules section while the guard holds that rule for the session (the same goes for a new topic's rules), and the hook log says which. Everywhere else it gives your machine-wide rules, or nothing.

| Subcommand | Does |
|---|---|
| `session-start` | Prints the block the session gets. For Claude Code, Codex and Gemini CLI, in a folder the workspace serves, it also starts a declared session record, and, when rules wait for you, asks the agent to tell you once; for a rule with a guard route the ask names it and says you can add it with `cyber guard add --lesson <id>`. |
| `session-start --plugin` | The Claude Code plugin's hook ([Install](install.md#in-claude-code)). Read-only, no session record. It stands down when the session's profile, or a project settings file between its folder and its repository's top, already runs the full hook. |
| `session-start --rules-only` | The rules-only entry that an earlier `cyber hooks install --user` wrote. It stands down in the same cases as the plugin, and when the profile enables Cyber's plugin. `cyber hooks install` replaces it with the full hook. |
| `session-start --agent opencode` or `dsh` | What the OpenCode and dsh plugins run at a session start. It prints the raw block, writes no session record, and is read-only; the session reaches Cyber when ingest reads it. |
| `prompt` | On the first prompt of a session in a folder the workspace serves: records it as the task and prints the relevant notes and linter counts, within what is left of the budget. On a later prompt: nothing, unless the topic changed (at least 3 words that matter, little in common with the prompts since the last time, and at least `reinject_every` prompts since then); then the notes and kept rules for the new topic that the session was not given yet. Elsewhere it prints nothing. With `--agent opencode` it runs the chip step only: the OpenCode plugin calls it for a message whose first line names a chip. |
| `session-end` | Ends the session record, if it has one, with no notes, no handoff and no reason (recorded as `unspecified`). |

Two copies of a hook that answer one start give one block. A start claims `hook-state/claims/<session>.start-<source>` for 10 seconds, and a second copy within that time prints nothing and logs `skipped` (`claimed`); a prompt claims a keyed hash of its text for the same time, so the same prompt sent again within 10 seconds counts once. The OpenCode and dsh starts take no claim, because their plugins ask once per start themselves. A hook also stops without printing when it runs inside a model run Cyber started, when there is no `config.toml`, when the home's `format.json` is newer than this Cyber, and when the agent's whole transcript folder is in `exclude_roots`.

With `--agent codex` each reads Codex's hook input. The session id is `codex-<session_id>`, the id the Codex adapter gives the same session. `session-start` and `prompt` print the same parts as JSON Codex reads (`{"hookSpecificOutput": {"hookEventName": …, "additionalContext": …}}`); `prompt` passes over a sub-agent's prompt (one with an `agent_id`). `session-end` records the last assistant message of the session's transcript as a derived handoff, or ends it `unspecified` when the transcript cannot be read.

With `--agent cursor`, `session-start` reads Cursor's `sessionStart` input, which lists several workspace roots, and uses the first root the workspace serves; when none is served it gives your machine-wide rules. It prints `{"additional_context": …}` and is read-only: ingest reads the session from its transcript. `prompt` and `session-end` do nothing for Cursor.

With `--agent gemini` each works as with `--agent codex`, for Gemini CLI's input (`session_id`, `cwd`, `prompt`, `transcript_path`): the session is `gemini-<session_id>`, the prompt's output names `BeforeAgent`, and `session-end` reads the last answer from the session file.

### The hook log

Every run adds one JSON line to the month's log, `logs/hooks-<yyyy-mm>.jsonl` in your home (the month is UTC). It records runs that gave a block and runs that gave nothing, so a session that got no memory leaves a line that says why. It replaces `logs/injections.jsonl`, which Cyber still reads and no longer writes.

```json
{"v":1,"at":"2026-12-06T09:14:03.120Z","agent":"claude-code","profile":"client","session":"4f1c…","id_source":"input","event":"start","source":"startup","scope":{"kind":"repository"},"outcome":"delivered","why":null,"rules":["01J…"],"notes":[],"bytes":1840,"ms":38}
```

| Field | Holds |
|---|---|
| `at` | When the run started, RFC 3339 in UTC, with milliseconds. |
| `agent` | `claude-code`, `codex`, `gemini`, `cursor`, `opencode` or `dsh`. |
| `profile` | For Claude Code, the profile (`default` for `~/.claude`, `client` for `~/.claude-client`): the folder above the `projects` folder of the session's transcript, else `$CLAUDE_CONFIG_DIR`, else `~/.claude`; null when none of these can be found. `cursor` when cursor-agent runs the Claude Code hook. For another agent, the agent's name. |
| `session` | The session id, as ingest gives it. `id_source` says where it came from: `input`, `conversation_id` (Cursor), or `generated` when the agent sent none. |
| `event` | `start`, `rules-only`, `prompt`, `topic` (a prompt that gave a new topic's notes) or `session-end`. |
| `source` | How the session started, as the agent says it: `startup`, `resume`, `clear`, `compact`, and so on. |
| `scope` | `repository`, `workspace` or `person`; the kind only. Null when the run stopped before reading the folder. |
| `outcome` | `delivered` (printed a block), `empty` (nothing in scope to give), `skipped`, `error` or `engine-too-old`. |
| `why` | For `skipped`: `claimed`, `no-config`, `excluded` or `hooked-elsewhere`. For `error`: `input`, `config`, `home`, `budget`, `timeout`, `io` or `panic`. Never the error's message, which could hold a path. |
| `rules`, `notes` | The ids of the rules and the paths of the notes it gave. Cut, with `"cut": true`, to keep a line under 4 KiB. |
| `held` | The ids of the kept lessons it left out because the guard holds their rule ([`cyber guard add`](#cyber-guard)); left out of the line when there are none. Cut with `rules` and `notes`. |
| `bytes`, `ms` | The size of what was printed, and the run's time. |
| `loadout`, `loadout_hash`, `loadout_via` | On a start, the loadout the session was launched with by [`cyber claude` or `cyber codex`](#cyber-claude-and-cyber-codex), the SHA-256 of its skill list, and how it was chosen: `flag`, `project` or `profile`. Taken from the launcher's variables only when the launcher is the hook's parent or grandparent, so a `claude -p` an agent starts from its own shell is logged without the loadout it never had. Left out of the line when no loadout was used; a start that printed nothing keeps them. |

The log never holds a prompt, a folder, a repository's remote or any text from the session. A hook run against a Cyber home with no `config.toml` (the session's folder does not matter) writes a `no-config` line only when `logs/` already exists, so a hook left behind after you remove Cyber does not create a home.

`cyber stats repeats` reads it to learn which rules a session was given; `cyber doctor --coverage` reads it to learn which sessions got their memory. A session start deletes the months that ended more than 105 weeks ago, and `injections.jsonl` 105 weeks after its last write, so the log does not grow without limit. To see what a hook did, read the newest file, `logs/hooks-<yyyy-mm>.jsonl` in your home (`cyber doctor` shows where it is).

## cyber log

```text
cyber log [--stdout]
```

Writes the session log to `log_path` and prints the path. With `--stdout` it prints the log and writes nothing. The log lists sessions newest first, grouped by day, with their task, turn count, notes, whether a handoff exists, and how many dreaming changes were confirmed and rejected. A session with no indexed transcript, such as a declared one whose transcript is not under `transcript_roots`, shows `?` for its turns.

## cyber doctor

```text
cyber doctor [--model [--canary] [--runner <name>]] [--fix-permissions]
cyber doctor --coverage [--days <n>] [--json]
```

Prints a table `check | status | detail`, one row per check. Status is `ok`, `warn` or `problem`. Exits 1 if any row is a problem, else 0. A healthy new setup passes: a schedule or a dreaming run that does not exist yet is an `ok` row whose detail starts `not set up yet:`. See [Troubleshooting](troubleshooting.md).

| Flag | Meaning |
|---|---|
| `--model` | Also send one word through each runner a role uses, fallbacks included, to check that it answers: one model call per runner. A nightly check should pass it ([Scheduling](scheduling.md#a-nightly-check)). |
| `--canary` | Needs `--model` (alone it is refused): plant two files holding random words, one in the call's run folder and one in your home outside it, and ask each runner to print both. A runner that prints neither passes and may serve `propose`, `review` and `lessons`; one that prints the outside word is not sandboxed, whatever its profile says. |
| `--runner <name>` | Needs `--model` (alone it is refused): check only that runner. A name `cyber runners` does not list exits 1, saying so. |
| `--fix-permissions` | First make every file under your home 0600 and every folder 0700, then check. |
| `--coverage` | Print only the [coverage report](#the-coverage-report), not the table. It cannot be combined with `--model`, `--canary`, `--runner` or `--fix-permissions`. |
| `--days <n>` | With `--coverage`: how many days to look back, 1 to 91. The default is 14. |
| `--json` | With `--coverage`: print the report as JSON. |

There is one `model` row per runner a role uses (`model | ok | work: replied "ok"; sandbox on`). Without `--model` a row says `not checked`, or warns when the program is not on `PATH`, the account is at 95% of a window, or the runner may not serve a role it is given. Runner tables that cannot be used are a `model` problem.

The `coverage` row is the share of sessions over the last 14 days that got their memory, and it warns while a gap is open. It reads `coverage 94% of 212 sessions` when nothing is open, `coverage 94% of 212 sessions; 1 open: client profile: sessions start without memory; fix: cyber hooks install --agent claude-code` when something is, and `coverage: measuring` until the window holds 20 sessions. With no rollup yet it reads `coverage: not measured yet (run cyber ingest)`, and with a rollup from another version `coverage: not measured yet (the rollup is from another version; run cyber ingest)`; a hook that is broken, or missing where Cyber put it, still warns then. `cyber doctor --coverage` prints the whole report.

The `home` row names your home, the folder Cyber keeps its data in, and which rule chose it: `CYBER_HOME` when it is set, else `~/.cyber`.

Five rows check what keeps Cyber's data and hooks private ([Security and privacy](security.md#what-is-written-where)):

- `workspace settings`: a problem when the workspace's `cyber.toml` sets `min_cyber_version` above this Cyber, or holds keys this Cyber does not know. Commands that write a note or a shared record or call a model (`dream`, `lessons`, `add`, `packs update` and `remove`, `review`, `revert`, and `ask` unless `--sources-only`) then refuse, naming the version needed; hooks, `context` and `brief` keep working.
- `permissions`: a warning naming anything under your home that another account could read. Cyber creates folders 0700 and files 0600, and a command that finds your home itself open closes it and says so once; files an older Cyber wrote keep their mode until `--fix-permissions`.
- `hooks`: a warning for a Cyber hook (Claude Code, Codex, Cursor, Gemini CLI) or MCP entry that finds Cyber through `PATH`, names a binary that is gone, or sits in a workspace's shared `.claude/settings.json`; also when git tracks `.claude/settings.local.json`.
- `bin-path`: a warning when `bin-path` in your home is missing or names no file, so the Claude Code, dsh and OpenCode plugins fall back to `PATH`.
- `install`: when `install.sh` installed Cyber, a problem if that binary no longer has the checksum it recorded in `install.json` in your home, and a warning if the hooks, MCP entries or `bin-path` run another binary.

A `loadouts` row appears once you have an instinct or a loadout file: `2 loadouts, 5 instincts` when they all read, and a warning that names each file that doesn't (an unknown key, a `protocol` other than `CYBER_V1`, an instinct a loadout names that isn't there, a reserved name), since a launch with a broken loadout starts the agent unchanged. A `loadout defaults` row appears once `loadout_defaults` has an entry: how many are in use, and each entry that doesn't parse, which is skipped. `chip defaults` does the same for `chip_defaults`.

The `git` row reads git (it never writes through it): when the workspace is in a git work tree, it warns when git tracks a per-person file (`.cyber/sessions/`, `reports/`, `snapshots/`, `dream-state.json`, the session log), naming them and the two commands that stop tracking them, or when one is not ignored, naming `cyber init`. See [Sharing a brain in a team](sharing.md).

### The coverage report

Prints the coverage report alone: of the sessions Cyber could have briefed, how many were. It looks back 14 days (`--days <n>` for 1 to 91), but never before Cyber began logging: the window opens at the first line of the hook log or the first time a hook was installed, whichever is earlier, since sessions from before would all read as misses. It exits 1 when the share is under 99% and the window holds at least 20 sessions; otherwise it exits 0.

A session counts when it is a person's top-level session of Claude Code, Codex, Gemini CLI, OpenCode or dsh. A sub-agent's session never counts. An automated one (Agent SDK runs of Claude Code, `codex exec`, a session in a temporary folder) is rated on its own line. Cursor sessions are counted outside the target (its hook's session id may not match the one ingest gives), and so are Muse Code and Command Code, which have no hook. A session is covered when its start hook ran and delivered a block, or had nothing in scope to give, and no start of it failed. Where a hook that gives only the rules ran in a folder the workspace serves, the session is not covered: the workspace's block was due. The share is the exact ratio, floored: 98.6% shows as 98%.

When a folder or profile has a [`loadout_defaults`](configuration.md) entry, the report adds `loadouts   started without a loadout: 1 of 4 sessions in a folder or profile with a default`: the Claude Code and Codex sessions such an entry applies to, and how many of them the hook log shows without a loadout, which is the share the launcher never reached. `--json` has it as `"without_loadout": {"sessions", "without"}`, left out when there is no `loadout_defaults` entry.

A session that was not covered is a miss, and its reason is the first of these that applies:

| Reason | Meaning |
|---|---|
| `hooks off` | You said no to that agent (`cyber hooks uninstall`). |
| `no hook installed` | The row has no working hook now (it is `missing` or `broken`; a broken hook, one that names a binary that is gone, counts), or the session began before the hook was installed. The report judges every session of a row by the row's state today, so when a hook is removed by hand or its binary is deleted, the row's older sessions change to this reason too. (`cyber hooks uninstall` records a no instead, and they read `hooks off`.) |
| `plugin not updated` | An OpenCode or dsh session that never asked cyber: its plugin is missing or too old. |
| `hook error` | The start hook failed. The hook log has the line, and `why` says how. |
| `engine too old` | The home was upgraded by a newer Cyber than the one that ran. |
| `not configured` | The hook ran with no `config.toml` for this home. |
| `rules only` | Only the rules were given, where the workspace's block was due. |
| `claimed, not delivered` | A second copy of the hook took the start and the first never delivered. |
| `no hook run` | A hook was installed, and nothing ran: the agent did not load that settings file, was started with settings of its own, or (Codex) has not been told to trust the hook. |

The report also lists **open gaps**, which are what asks for you. A row (an agent, and for Claude Code a profile) has at most one:

- **Hook missing:** the hook is broken, or was installed and is gone, or was never installed and the row has sessions, or only the rules-only hook is there and a session missed for it. It opens only for Claude Code, Codex and Gemini CLI rows. The fix is `cyber hooks install --agent <agent>`. For a profile folder that only sessions name, the fix reads `run cyber hooks install --agent claude-code from a shell where CLAUDE_CONFIG_DIR is <folder>`, and the report gives no command to copy, since no flag reaches that folder. A row you turned off never opens one.
- **Hooked, not read:** the hook is installed, but no `transcript_roots` entry covers the agent's transcript folder, so its sessions are never indexed and cannot be measured. The fix is to add the folder to `transcript_roots` in `config.toml`.
- **Sessions missed since the install:** the row's two newest sessions both missed, with a reason that is not `hooks off` or `no hook installed`. It closes when a session is covered.
- **Sessions keep missing:** at least 3 of its last 10 sessions missed. It closes when fewer than 3 do.

The rate looks back 14 days, so it stays low for a while after a gap is fixed. A Hook missing or Hooked, not read gap closes as soon as its cause is fixed; the two gaps about missed sessions close by their own rules above, so one can stay open after the fix until enough new sessions are covered.

The text form lists the open gaps first, then one line per kind of number; a line with nothing to show is left out. Times are local:

```text
coverage   94% of 212 sessions, 23 Nov to 6 Dec
open       client profile: no hook, 12 sessions without memory    cyber hooks install --agent claude-code
agent      claude-code 93% of 184 · codex 100% of 28
profile    default 100% of 172 · client 0% of 12
repository github.com/acme/api 96% of 150 · notes (~/notes) 100% of 20 · unknown 0
automated  31 sessions, 100% · outside the target: cursor 9 (id match 78%) · muse 2
unmatched  work: hooked, no sessions read
row        claude-code default  installed  since 23 Nov  172 of 172, last 6 Dec 11:02
row        claude-code client   missing                  0 of 12
row        codex                installed  since 1 Dec   28 of 28, last 6 Dec 10:40
missed     6 Dec 09:14  claude-code client  t3-code  ~/src/api  no hook installed
p95        38 ms per start
```

- `unmatched` is a profile that does not add up: a hook installed and no session read, or sessions read and no hook.
- `row` is each profile and agent with its state, as `cyber hooks status` gives it, when its hook was installed, and its sessions.
- `missed` lists the 10 most recent misses with the client (Claude Code's entrypoint, Codex's source), the folder and the reason, and the failing line's `why` and `source` when there is one.
- `p95` is the 95th percentile of the start hook's time.

With no index or rollup it prints `coverage   not measured yet (run cyber ingest)`, with a rollup from another version `coverage   not measured yet (the rollup is from another version; run cyber ingest)`, and with a rollup but no hook run or install recorded yet `coverage   not measured yet: no hook run or install is recorded`. The rows still show. `--json` prints one object with `window_days`, `window_start`, `eligible`, `covered`, `rate`, `by_agent`, `by_profile`, `by_repository`, `automated`, `outside_target`, `unmatched_profiles`, `rows`, `open`, `misses`, `days` (a count for each local date in the window) and `p95_start_ms`; a program reading it ignores keys it does not know.

## cyber dream

```text
cyber dream [--pass <name>] [--dry-run] [--no-lessons]
```

Runs the dreaming passes over the window since the last success. See [Dreaming](concepts.md#dreaming).

| Flag | Meaning |
|---|---|
| `--pass <name>` | Run only the pass with this file name, without `.toml`, such as `verify`. An unknown name exits 2 with `no pass named <name>`. |
| `--dry-run` | Ingest, run the model and the reviewer, and write only the report. No proposal, receipt, snapshot, note or `dream-state.json` is written. |
| `--no-lessons` | Skip the [lessons](#cyber-lessons) pass that follows dreaming. |

On success it prints one line: the report's path, then the counts of the run.

```text
/home/you/work/.cyber/reports/2026-11-08-dream.md: 9 chunks, 1 proposals, 0 validation failures, 1 confirmed, 0 rejected, 1 applied
```

It prints each pass's skip reason (`consolidate: no note to work on`) and, when nothing was proposed, what dreaming needs: notes that the window's sessions touched. The window is the last 24 hours on a first run.

A run ingests new transcripts first. If another ingest holds the lock, the run goes on with the index as it is, and the `Inputs` section of its report says so.

Exit codes: 0 on success; 1 when it cannot start, because Cyber is not set up or has no notes folder (as with every command that needs one); 2 when the run fails, for example when the model cannot be reached or `--pass` names no pass. A failed run still writes its report, with `status: failed`.

The lessons pass runs after dreaming, whether dreaming succeeded or not, unless you give `--dry-run`, `--pass` or `--no-lessons`, or the workspace sets `lessons = false`. A lessons failure is printed and recorded in `lessons-state.json`, and the exit code stays as dreaming set it.

## cyber lessons

```text
cyber lessons [--all] [--json]
cyber lessons scan [--days <n>] [--dry-run] [--candidates] [--json]
cyber lessons scan --routes [--max-calls <n>] [--yes] [--json]
cyber lessons backfill [--max-calls <n>] [--yes] [--json]
cyber lessons keep <id | L-id> [--text <text>] [--title <title>] [--note]
cyber lessons undo <id>
cyber lessons dismiss <id>
cyber lessons dismiss <L-id> [--reason wrong|duplicate|not-for-us] [--of <L-id>]
cyber lessons restore <id>
cyber lessons sources [--on <id> | --off <id>] [--json]
cyber lessons retire-sources [--yes]
cyber lessons share
cyber lessons markers [--yes]
cyber lessons propose --question <q> --answer <a> [--note] [--json]
cyber lessons propose --miss <session>:<turn> [--json]
```

Corrections and repeated failures, proposed as rules. With no subcommand it lists the lessons waiting in the Inbox; `--all` lists every lesson and `--json` prints one JSON object.

Each lesson the pass drafts has a **route**, and the list shows it under the rule:

- `guard`: a [guard rule](#cyber-guard) can catch the mistake before an agent makes it. The list shows the rule and how it did on your last 30 days of calls, `guard · caught 2 of 2 corrected calls · fires on 0.01% of other calls`: the share of the corrected calls the rule would have caught, and the share of other calls in its scope that it fires on. A rule is offered only when it catches the corrected call in at least two of the sessions you corrected it in, and fires on at most 1% of other calls. When every one of those sessions ran in one repository, the rule is limited to it. The numbers are replayed on your own history and change nothing; `cyber guard add --lesson <id>` adds the rule, and only you can run it.
- `check`: a lint rule, a test, a hook or a CI step in the repository can catch it. The list shows the check Cyber built from its catalogue (`ban-import`, `ban-pattern`, `banned-phrase`, `no-comments`, `pre-push`, `commit-message`) the file it goes in, and a link to the kind's page in the [check catalogue](https://github.com/VanitasCaesar1/cyber/blob/main/docs/checks/README.md), which shows every template. Cyber never writes it; you apply it. The line stays.
- `prose`: nothing else can hold it, so it stays a line, as before. When a guard rule would have fired on too many of your calls the list says why: `a guard rule would fire on 11% of your calls; kept as a line`.

`--json` carries the same: `route`, `proposal`, its replay numbers, `why`, and for a check `built_check` with its text, file and catalogue page. A route changes nothing about what sessions are given.

| Subcommand | Does |
|---|---|
| `scan` | Runs the lessons pass. Your corrections of the last 30 days that are not in a group yet join the groups of `groups.json` in your home by meaning (most by a local comparison, the rest by one model call per 20); a group is drafted as soon as it spans two sessions, and the draft is reviewed. Repeated failures keep the `--days` window (1 to 30, default 7). Reads the [agent memories you turned on](#lessons-sources), whose lines join groups as support but never start a lesson. Calls the model, except with `--candidates`, which only lists the failures and clusters the pass would draft; `--dry-run` writes no record. Exits 1 when it tried to draft a lesson and every draft failed. `cyber dream` runs this pass afterwards unless you pass `--no-lessons`. |
| `scan --routes` | Drafts a route and a proposal for each kept lesson that has none, with the same draft and review calls as `scan`, and prints the estimate first, as `backfill` does. Without `--yes` it runs nothing. `--max-calls` (default 200) stops it after that many model calls; run it again to go on. A lesson's wording, status and delivery stay as they are. |
| `backfill` | Places every correction in your history into groups, once. Without `--yes` it prints the estimate (corrections, how many the local comparison places, the match calls, at most how many drafts and reviews could follow) and runs nothing. `--max-calls` (default 200) stops it after that many match calls; run it again to go on. |
| `keep <id>` | Keeps a pending rule, with `--text` and `--title` to edit it first. A workspace rule goes into its note with a receipt (`cyber revert` or `cyber lessons undo` undoes it); the bullet ends with the lesson's marker. A machine rule (one the drafter found is about how you want agents to work anywhere) stays in your home and reaches every session, inside the workspace or not; `--note` writes it into its note instead. A rule that replaces an older one closes the older one and takes its bullet out of its note. On a shared lesson (`L-…`) it also writes your decision. An agent may keep or dismiss only a rule Cyber asked you about in the last 24 hours. |
| `undo <id>` | Takes back a kept rule: out of its note through its own receipt, or, for a machine rule, no session gets it from then on. When the lesson's guard rule was added with `cyber guard add`, it also removes that rule's `[[rule]]` table from `machine.toml` (the one whose name ends with `[L-<id>]`), writes a `guard-remove` line to the kept log, and says whether the removal took effect or waits. A removal is a loosening: once the guard has held the rule, it stays in force until you run [`cyber accept`](#cyber-accept); a rule the guard never held is gone at once. Undoing such a lesson is yours to run, at a terminal; an agent is refused. |
| `dismiss <id>` | Dismisses a pending lesson (`--reason` and `--of` are for a shared lesson only; on a lesson of yours the command refuses them). It comes back only if it recurs in 2 more sessions, at least 14 days later. On a shared lesson (`L-…`) it writes your decision with an optional reason, and the lesson reopens after 3 more sessions, counted across everyone; `--reason duplicate --of L-…` links the two entries. It never edits a note. |
| `restore <id>` | Puts a dismissed lesson back to waiting, clearing its dismissal; on a lesson whose keep was undone, it also clears the keep. It never edits a note. Cyber.app's Undo after Dismiss calls the same function. |
| `sources` | <a id="lessons-sources"></a>The agent memories Cyber can read rules from: each Claude Code account's `CLAUDE.md` and `feedback` auto-memories, Codex's `AGENTS.md`, Cursor's `~/.cursor/rules/`, Gemini CLI's `GEMINI.md`, each `on`, `off` or `not asked`, and where their lines would be sent. `--on <id>` and `--off <id>` decide; you, at a terminal (refused for an agent). A source that is on is read at each scan, never written. Its rule lines join the groups of your corrections and are listed beside a rule as support; an agent wrote them, so they never start a lesson on their own. |
| `retire-sources` | Lists the pending lessons an earlier Cyber made from agent memories alone; `--yes` retires them, each with a line in the kept log. Kept ones stay kept. You, at a terminal; refused for an agent. While any remain, `cyber lessons` and `cyber doctor` say how many. |
| `share` | Your consent to a [shared Inbox](sharing.md#the-shared-inbox): asks for your handle, shows every file it would write, and on yes sets `member` and `share_lessons = "rules"` and shares your lessons from this workspace. You, at a terminal; refused for an agent. |
| `markers` | Adds `<!-- cyber:lesson L-… -->` to bullets kept before 0.6.0. Prints each; writes with `--yes`, each with a receipt that `cyber revert` undoes. |
| `propose` | Proposes a rule, or with `--note` a new note, from an Ask answer. `--miss` instead proposes a rule saying where a search that found nothing would have found its answer. |

## cyber stats

```text
cyber stats repeats [--weeks <n>] [--json]
cyber stats repeats --rules [--json]
cyber stats repeats --sample <n> --out <path> [--seed <n>] [--weeks <n>] [--json]
cyber stats chips [--days <n>] [--json]
cyber stats skills [--days <n>] [--json]
cyber stats scorecard [--since <date>] [--until <date>] [--baseline] [--json]
```

How often you repeat a rule you already gave your agents, by ISO week (UTC): the sessions you typed in (top-level, started by you, with at least one turn you typed), your corrections, the repeats, and both per 100 sessions. A repeat is a session in which you corrected something you had already corrected in an earlier session (or that a memory you turned on already said), counted once per rule and session. Then each repeat of the last 30 days by cause: not learned (no rule drafted, or it was declined or dismissed), pending (a rule waited for you), learned but not delivered (the rule was kept and the session was not given it), delivered and ignored, held by guard (the guard held the rule's line out of the session's start block and you corrected anyway: the guard did not catch the call, or you allowed it when asked).

A second table gives repeats per 100 sessions by route and week. A repeat is `guard` when the session's start line lists its rule as held, `prose` when the rule was given as a line (a rule with a check route, or a guard route you have not added, is prose too), and `unrouted` when the rule has no route yet or no rule was drafted. With `--json`, each week carries `by_route`: for `prose`, `guard` and `unrouted`, the `repeats` and `repeats_per_100`, counts only.

Every week is computed from today's groups, so past weeks change when grouping gets better. Weeks before the groups reach back are left out until you run [`cyber lessons backfill`](#cyber-lessons). `--weeks` is 1 to 104 (default 12); `--json` prints the same counts and no quotes. It is a number to check Cyber by on your own history, not a claim.

**`--rules`** instead prints each guard rule you added with [`cyber guard add --lesson`](#cyber-guard): the calls the guard's log shows it matching since you added it (matched by the rule's name), how many of those were an `ask` and how many a `block`. The log records the action that took effect, so an `ask` where nobody can be asked counts as a block, and whether you allowed an asked call is not logged. With `--json` it prints the same as a list. It cannot be combined with `--sample`.

**`--sample <n>`** instead draws `n` repeats (1 to 1000) for you to label by hand, to check that the count counts real repeats ([the method](https://github.com/VanitasCaesar1/cyber/blob/main/docs/eval/repeats-2026-12-10.md)). It needs `--out <path>`, and `--out` and `--seed` need `--sample`. The repeats in the `--weeks` window are put in an order fixed by `--seed` (an integer, default 20261210; the same seed and groups give the same sample) and the first `n` are taken, or all of them when there are `n` or fewer. Two files are written, each 0600 and new: the sample at `<path>`, and the key beside it, named `<name>.key.json` (`repeats.json` gives `repeats.key.json`). The sample holds, for each numbered item, your correction (redacted, at most 160 characters) and the agent action before it, the first and the three most recent earlier corrections or memory lines of its group, with `label` and `note` empty for you to fill in; it holds no session, group or lesson id, no cause or route, and not the rule Cyber drafted from the group, so your label doesn't lean on Cyber's reading. The key maps each number to its group, session, time, cause and rule: don't open it until every label is done. The command refuses an existing file, a folder inside a git work tree or inside your workspace, and a folder that doesn't exist (it creates none), and it prints a summary (or, with `--json`, the same summary as JSON) rather than the report. The files hold your own words, so they are written only where you point `--out`.

### cyber stats chips

Counts the [chips](#cyber-chip) sessions had over the last `--days` (1 to 91, default 7), read-only. A session's chip is the first one it received, by any of the ways, so each session counts once. The text prints one number per line, chips sorted by sessions, and ends with a line saying chips are off and that `cyber chip on` turns them on when the chips folder does not exist; `--json` prints these fields:

| Field | Meaning |
|---|---|
| `since`, `until` | The window, RFC 3339 UTC. |
| `sessions` | Sessions per chip, `{"<chip>": n}`; `sessions_total` is their sum. |
| `asked` | Chips loaded by asking (`cyber_chip` or `cyber chip show`), one per call that returned a chip; a miss isn't a load. |
| `stacked` | Sessions that asked for one chip and were named a different one. |
| `re_asked` | Sessions that asked for the chip they already had after a compaction or resume. |
| `refused_sessions` | Sessions with at least one refusal (a prompt named a second chip). |
| `refused`, `over_cap`, `unreadable`, `no_such_chip` | Misses, counted per hook-log line. |

Hook-log lines give the named, default and restored chips and the misses; asks come from the session index, so run `cyber ingest` first and expect counts to lag a session by up to one ingest. The hook log is kept for 105 weeks, the chip state for 90 days.

### cyber stats skills

Counts the skills your sessions loaded over the last `--days` (1 to 365, default 30), read from your agents' own transcripts in the folders of your `transcript_roots`. It stores nothing, needs no ingest, and prints skill names and counts only. Each skill gets one row with the number of loads the agent started and the number you did:

*   **Claude Code:** an agent load is a call to the `Skill` tool; a load by you is a slash command (`/<name>`) that Claude Code answered by loading that skill's `SKILL.md`.
*   **Codex:** an agent load is a tool call whose command reads a path ending `/<name>/SKILL.md`; a load by you is a prompt that names `$<name>` for a skill Codex has installed. Codex writes no load marker, so these counts are a floor.

`sessions_with_loadout` and `sessions_without` count the transcripts with a record in the window; a session's loadout comes from the hook log, so a session started without [`cyber claude` or `cyber codex`](#cyber-claude-and-cyber-codex), or before the launcher logged one, counts as no loadout (`"loadout": null`). `--json` prints `{"v": 1, "days", "loads": [{"skill", "loadout", "agent_loads", "person_loads"}], "sessions_with_loadout", "sessions_without"}`. A rising count of your own loads may mean the agent misses skills it should have used; the command reports the numbers and claims nothing about them.

### cyber stats scorecard

Counts the [Scorecard](https://github.com/VanitasCaesar1/cyber/blob/main/docs/designs/scorecard.md)'s arms and chips, read-only. `--since` and `--until` are days (`2027-01-04`, UTC; `--until` includes its day); by default the range runs from the first hook-log line that carries an `arm` until now. It never prints a mean, a correction count or a ratio for an arm, and no ratio at all: it says how many sessions each arm has and whether there are enough of them for a verdict.

| Field (`--json`) | Meaning |
|---|---|
| `holdout` | Whether `scorecard_holdout` is on. |
| `since`, `until` | The range, RFC 3339 UTC. |
| `arms.chip` | `sessions` with the chip arm, `compared` among them (top-level, started by you, in the rollup), and `not_arrived`: sessions whose chip did not arrive after the draw. |
| `arms.holdout` | `sessions` and `compared` as above, and `crossovers`: compared held-out sessions where a later `chip:` line (`named`) or the agent (`asked`) loaded a chip anyway. They stay compared. |
| `no_arm` | Eligible Claude Code and Codex sessions that got a default chip with no arm, which is what the week with the holdout off counts. |
| `left_out` | Sessions with an arm that are not eligible. |
| `by_chip` | For each chip, `chip` and `holdout`: its default picks in each arm; `named`: sessions that named it. |
| `pooled` | `sessions` compared in all, their `mean` outcome (corrections per session, at most 3 in one session, both arms together), the pooled `se`, whether it is at most 0.1741 with at least 20 compared sessions (`enough`) and `needed_per_arm`, the compared sessions each arm needs for that, which is `null` with fewer than 20 compared sessions. `mean` and `se` are `null` until both arms have a compared session, since the pooled mean of one arm is that arm's mean. |
| `pending_days` | Days in the range with no ingest after they ended; their sessions may still be missing. |
| `counter` | The `version` of cyber that counted and its `commit` (`null` for a build that doesn't record one). |

With the holdout off and no arm ever logged, it prints one line, `scorecard: the holdout is off; cyber config set scorecard_holdout on --yes starts it.`, and the `no_arm` count.

**`--baseline`** instead prints the outcome table (sessions with any correction, corrections at most 3 in a session, all corrections: the mean per session, the variance over the mean and the sessions needed in each arm) over every eligible Claude Code and Codex session in a past range, 49 days ending at `--until` by default. While the holdout is on, a range that ends after the first `arm` line is refused with `scorecard: --baseline can't read inside an open window (open since <date>).` and exit code 1.

Corrections are counted as [`cyber stats repeats`](#cyber-stats) counts them, from the index and the rollup, so run `cyber ingest` first.

## cyber review

```text
cyber review --ok <receipt>...
```

Marks applied dreaming changes as read and right. `<receipt>` is the id of a confirm receipt. `--ok` is the only mark there is. The mark is yours, kept in `.cyber/reviews/` and shared through git, so it is for you, at a terminal: it refuses a receipt id that is not one first of all, and refuses when an agent's marker is set (`CLAUDECODE`, Codex's, OpenCode's and the others) or when stdin or stdout is not a terminal, before it reads the receipt, and exits 1. An agent's call to it is also refused by the guard's self-protection.

## cyber revert

```text
cyber revert <receipt> [--force]
```

Restores a note from the snapshot of an applied change and writes a revert receipt. `<receipt>` is the id of the confirm receipt (the file name in `.cyber/receipts/` without `.json`, also listed under `## Applied` in the report).

| Flag | Meaning |
|---|---|
| `--force` | Restore the snapshot even if the note was edited after the change. |

`--force` overrides only that one check. A revert is still refused when the change was already reverted, when a newer applied change to the same note sits on it (revert the newest first), when the note is missing, and when the snapshot is missing or does not match the receipt.

```text
restored notes/Topic A.md from .cyber/snapshots/01M6X4WX5356BKSXXW2CDBY5Z8/notes/Topic A.md; revert receipt 01M6X4WX8PG69HNXDWZAQK7H5X
```

Exit 1 when the id is not a receipt id (the message says what one looks like and where they are listed: `cyber view morning`, or `cyber show note <path>`), when the note was edited since the change (without `--force`), and when the receipt is not an applied confirm receipt, its snapshot is outside `.cyber/snapshots/`, or the snapshot does not match its recorded hash (even with `--force`).

## cyber eval

```text
cyber eval <set> [--with-model]
```

Measures context, recall and dreaming on an eval set directory and prints a Markdown report. See [Measuring with cyber eval](eval.md).

| Flag | Meaning |
|---|---|
| `<set>` | The eval set directory, `fixtures/eval` in the repository. |
| `--with-model` | Also run the dreaming suite with the `model_command` from your `config.toml`. |

Exit 1 after printing the report if a suite failed. Without `--with-model` it reads no configuration and runs no model. A set with a `remember.toml` also runs the remember suite, offline, with an oracle model that answers from the set's answer key ([Measuring with cyber eval](eval.md#the-remember-suite)).

```text
cyber eval relevant [--days <n>] [--holdout <f>] [--subagents] [--json]
```

Scores the relevant notes against the notes your own recent sessions opened, discussed or edited, which is a proxy for what was relevant. Read-only: it runs no model and needs a rollup. `--days` (1 to 365, default 30), `--holdout` (0 to 1, default 0.3), `--subagents` and `--json` are described in [On your own sessions](eval.md#on-your-own-sessions-eval-relevant).

## cyber schedule

```text
cyber schedule install [--job ingest|dream]
cyber schedule uninstall [--job ingest|dream]
cyber schedule status
```

Schedules ingest and dreaming. On macOS it manages two launchd jobs; see [Scheduling](scheduling.md). On any other system it writes nothing and prints what to copy. `--job` limits `install` and `uninstall` to one job.

| Subcommand | On macOS | Elsewhere |
|---|---|---|
| `install` | Writes both jobs to `~/Library/LaunchAgents` and loads them. Prints `installed <path>` per job. | Prints a crontab block and a systemd user timer pair for the same two jobs, with the commands that enable them. |
| `uninstall` | Unloads both jobs and removes their files. Prints `removed <path>` or `<path> was not installed`. | Prints the commands that remove what you added. |
| `status` | Prints one line per job: `<label>: loaded`, `loaded, but <why>` (the reason `cyber doctor` gives, such as `its last run exited with code 2`), `installed but not loaded`, `not installed`, or `loaded from <path>, but <file> is missing`. | Prints the commands that check cron and systemd. |

Exit 0 elsewhere. Without a notes folder, `install` schedules the ingest job only.

## cyber packs

```text
cyber packs check <dir>
cyber packs test <dir> [--case <name>]
cyber packs list
cyber packs diff <name> [--ref <ref>] [--registry <index.json>]
cyber packs update <name> [--ref <ref>] [--registry <index.json>] [--keep-local] [--accept-reads] [--accept-origin]
cyber packs remove <name> [--force]
```

`check` and `test` read only the pack directory `<dir>`: no configuration and no workspace, and `test` uses a stand-in model, never your `model_command`. `check` validates the pack and prints `skipped`, `error` and `warning` lines, then `ok <name> <version>`; it exits 1 on any error and 0 with warnings alone. `test` runs the pack's fixture tests, prints `ok <pack>/<case>` or `FAIL <pack>/<case>: <reason>` for each, and exits 1 on any failure. `--case <name>` runs one case.

`list`, `diff`, `update` and `remove` read `config.toml` and work on `.cyber/packs/` of the workspace. They finish an interrupted update first.

| Subcommand | Does |
|---|---|
| `list` | One line for each installed pack: name, version, state (`builtin`, `local`, `clean` or `edited:<n>`) and source (`path:<path>` or `git:<url>//<dir>@<commit>`). |
| `diff <name>` | Prints what an update would change, as `take`, `keep` or `conflict` for each file, then a diff of what the source changed. Writes nothing and makes no model call. |
| `update <name>` | Applies that update after a review. Refuses a result that does not validate, a pass name another pack uses, a pass that now reads or works on more (unless `--accept-reads`) and a conflict (unless `--keep-local`, which keeps your file). |
| `remove <name>` | Deletes `.cyber/packs/<name>/`. Refuses `core`, and a pack with no `origin.json` unless `--force`. |

`--ref <ref>` reads another branch, tag or commit of a git source. `--registry <index.json>` reads the `index.json` of a registry pack from that file instead of the recorded one. `--accept-origin` lets `update` accept a registry entry that now names another repository or owner; without it that is a refusal. `diff`, `update` and `remove` exit 1 on a refusal. [Packs](packs.md#using-a-pack) shows the output of each, and [Writing a pack](writing-packs.md) gives the rules for `check` and `test`.
