# cyber 1.0: one memory for a person's agents

*   **Author:** Chakravarthi Chintapatla
*   **Status:** Draft, revised after two reviews; third revision (2026-12-10, narrowed the same day for a tag on 12 December) waits for its review
*   **Date:** 2026-12-06, revised 2026-12-10
*   **Written against:** 0.8.6 (`main` at `57d35ae`); the third revision against 0.9.0 with chips' first pull requests (`main` at `3ff2163`)
*   **Name:** Cyber, with every name changed in one step and nothing reading an older one ([rename.md](rename.md)).

This is the parent design for cyber 1.0. It sets the rules every 1.0 part shares: terms, scopes, what is kept, what is backed up, what is erased, who decides, budgets and formats. Each part gets its own child design, listed in [Child designs](#child-designs). A child links here and does not restate these rules.

**Revision.** A five-stage fresh-context review of the first draft found that most of its problems came from three parts: a signed log for syncing between machines, a custom transcript archive under a restic backup, and an amendment to [org-brain.md](org-brain.md). This version drops the first and third from 1.0 and merges the second into one backup. Each is recorded under [Alternatives Considered](#alternatives-considered) with the reasons. The memory items and the desktop app stay, narrowed.

A second fresh-context review of that version (design, implementation readiness, comprehension) found where it did not hold together: person-only commands that broke the in-session ask, a `forget` that left copies, a hook log that dropped what `stats repeats` reads, a backup program linked into the offline engine, and rules that would expire because they work. This version settles each one; the review and how each finding was settled are kept with the design's review record.

**Third revision.** The maintainer's decisions of 8 to 10 December 2026 change what 1.0 holds and when it is tagged. The name changes everywhere in one step. Chips, a person-only way to save them, the Scorecard's default chip and holdout, and a desktop app with four screens make up 1.0, beside what 0.9.0 built. The tag is on 12 December 2026, and nothing measured over weeks holds it: the readings, Goal 1's 14 days and the Scorecard's verdict are published after it. One memory and the home merge, the lesson gates, the first run, backup, memory beyond corrections, automatic keeping, the speed budgets, the app's other screens and notarisation move to 1.x. Each decision, what it reverses and why, is in the [Revision record](#revision-record). Sections that describe a part now in 1.x keep their text, since 1.x builds from it, and say so at their top.

--------------------------------------------------------------------------------

## Overview

cyber 1.0 is the memory of one person's coding agents. It covers the six agents with start hooks (Claude Code, Codex, OpenCode, Gemini CLI, Cursor and dsh), every account and profile, and every repository the person works in. cyber also reads the transcripts of agents without hooks (Muse, Command Code).

What changes for that person, in 1.0:

*   **Sessions in every profile and folder get memory.** Every top-level session gets a start block, in any profile, folder or worktree, and cyber measures how many did and did not. Built and released in 0.9.0.
*   **Instructions by kind of work.** The person splits their instruction file into a short base and one *chip* per kind of work; cyber gives a session the chip it names, or the one the agent asks for, and keeps it through compaction ([chips.md](chips.md)). Only the person saves a chip, with a command an agent can't run or in the app's *Loadout*. Chips are off until the person creates the chips folder.
*   **A way to tell whether chips help.** The *Scorecard* adds a default chip per profile or project. While the person turns its holdout on, one default pick in two on Claude Code and Codex gets the base and a one-line note instead of its chip, and each session's arm is recorded. A chip the person names is never held out. `cyber stats scorecard` counts corrections by arm and by chip ([scorecard.md](scorecard.md)). Its rule is fixed before its window, which opens after the tag.
*   **cyber seen and set without the terminal.** A desktop app for macOS: Home (a dashboard), Search, Settings and the Loadout. Every change it makes is also a CLI command.
*   **A new name.** The binary, the crates, the home, the workspace's `.cyber/` folder, the format tag and the MCP tools all say `cyber`, in one step, and nothing reads an older name ([rename.md](rename.md), [decision 17](#revision-record)).

In 1.x, designed here and built after the tag:

*   **One memory per person.** Every profile, agent and repository feeds one home, with repositories as scopes. Today's separate homes are merged once, with a dry run and an undo.
*   **The person stops being the agent's clerk.** A daily digest says what changed; "remember this" in a session keeps a rule from the person's own words after a fresh-context check; one set of verbs (`keep`, `dismiss`, `undo`) acts on any id.
*   **Value in the first ten minutes.** The first run reads the history already on the machine, shows the corrections the person keeps repeating, drafts rules from them with the person's own model, and lets them keep the first ones before their next session starts. It runs from one command, or from the app's welcome screens.

*   **Memory beyond corrections, checked every night.** cyber learns facts, decisions and open work from sessions, not only rules from corrections. Every night it finds duplicates, contradictions and facts the code has outgrown, in its own memory. For the agents' own memory files (`CLAUDE.md`, `AGENTS.md`, Claude Code's memory) it proposes changes, and the person applies them.
*   **Deleted sessions survive a restore.** The index already keeps sessions whose transcript an agent deleted. 1.x backs it up, with the transcripts, so a lost disk no longer loses them. Only `cyber forget` removes a session from both the home and the backup; a rebuild with `--drop-missing` still drops sessions from the index alone, as today.
*   **Backup and restore tested in CI.** The memory is backed up in the restic repository format, encrypted with a recovery key the person keeps. A new or replacement machine starts from a restore. A restore onto a clean machine runs in CI.
*   **Rules that pass the gates are kept without waiting.** A rule learned from sessions is kept once a fresh-context reviewer confirms it, its evidence quotes the person's own words in at least three sessions, and it names nothing safety-related. The person sees each one in the daily digest and can revert it with one command. Every other rule waits for the person.

Sharing with other people (teams, an org hub, sign-in) is not in 1.0. Neither is one memory written by two machines at once. Both come in 1.x, designed together with the hub. 1.0 keeps a `scope` on every item that a team scope can extend.

1.0 also removes code nobody runs and replaces the app. The list is in [Removing what nobody uses](#removing-what-nobody-uses-cutsmd). In short: today's desktop app (GPUI, about 60 500 lines, macOS only) and `crates/cyber-feed` (a community site that was never deployed) are already gone, and 1.0 brings a smaller app on [Rune](https://github.com/anomalyco/rune), a Rust UI framework; `cyber view` goes in 1.x, once the first run's recording replaces the site's demo; packs and the registry are frozen as they are.

### Child designs

Each one is written and reviewed before its code. The [Detailed Implementation Plan](#detailed-implementation-plan) gives the stages, which add evaluations to these designs; [plan-1.0.md](../plan-1.0.md) gives the order, the pull requests and where each stands.

| # | Design | What it settles | Release | Status |
|---|---|---|---|---|
| 1 | [`coverage.md`](coverage.md) | Every hook run logged, `cyber doctor --coverage`, hooks installed for every profile and agent, resolving each session to its repository. | 1.0 | Approved, built |
| 2 | `one-memory.md` | One home per person, with repositories as scopes; workspaces as optional notes. | 1.x | Planned |
| 2a | `home-merge.md` | Merging today's separate homes into one, with a dry run, a snapshot and an undo. | 1.x | Planned |
| 2b | [`rename.md`](rename.md) | The name, everywhere, in one step: the binary, the crates, the home, the formats and the MCP tools, with no compatibility with an older name. | 1.0 | In rewrite |
| 3 | `lesson-gates.md` | Group A: the digest, the in-session keep, one set of verbs. Groups B and C: memory sources as context, and which lessons are kept without a person. | 1.x | Planned |
| 4 | `first-run.md` | One command from install to the first kept rule, drafted from the history already on the machine; the same flow in the app. | 1.x | Planned |
| 5 | [`cuts.md`](cuts.md) | Removing `cyber-feed`, the first app, `card` and `cyber view`; freezing packs and the registry. | 1.0, and `cyber view` in 1.x | Merged; built but for `cyber view` |
| 6 | `backup.md` | Backup and restore in the restic format, the recovery key, `cyber forget`, `cyber check`, the restore drill. | 1.x | Planned |
| 7 | `incremental.md` | The measured speed baseline and the budgets CI holds. Its first step, the [rules cache](rules-cache.md), comes with the lesson gates' group A, whose daily summary reads it. | 1.x | Planned |
| 8 | `memory.md` | Facts, decisions and open work besides rules; their gates; nightly upkeep; proposals for the agents' own memory files. | 1.x | Planned |
| 9 | [`desktop.md`](desktop.md) | The desktop app on Rune: Home, Search, Settings and the Loadout in 1.0; Welcome, Memory, Activity, the menu-bar item and notarisation in 1.x. | 1.0 and 1.x | Merged; the 1.0 amendment in review (#228) |
| 10 | [`chips.md`](chips.md) | Chips: one instruction file per kind of work, one per session, named, asked for or restored; and, in an amendment, the person-only command that saves one. | 1.0 | Merged (#220); the amendment in writing |
| 11 | [`scorecard.md`](scorecard.md) | Whether chips cut corrections: the default chip, a holdout of one default pick in two, the rule. | 1.0: the method, the default chip and the holdout. 1.0 or 1.0.x: the counts. After the tag: the window and the verdict | Draft, in review (#227, after #234) |

Delivery came first, in 0.9.0, because every later result depends on sessions getting their memory. Chips, their write path and the Scorecard's code need nothing from Stages 3 to 9, so they are 1.0. The rename moves no home, so it needs no migration and is 1.0 too. One memory and its home merge come first in 1.x, because the lesson gates' group A and the first run read and write the merged home. The readings of the repeat rate, Goal 1's 14 days and the Scorecard's verdict are published after the tag as 1.0.x reports.

--------------------------------------------------------------------------------

## Revision record

Decisions the maintainer made after the second review, in order. Each says what it changes in this design, what it reverses, and why. [plan-1.0.md](../plan-1.0.md#decisions) lists the same decisions under the same numbers, and, apart from them, the plan's own proposals for the maintainer to confirm. Decisions 11 to 13 were first recorded in the plan, under the numbers 3 to 5; they are here so that one list holds every decision.

| # | Date | Decision | Reverses | Why |
|---|---|---|---|---|
| 1 | 2026-12-08 | The new app is 1.1, not part of the 1.0 tag. | This design's Goal 13 in 1.0 | 1.0 would be the engine, the CLI and the plugins. Reversed by 6. |
| 2 | 2026-12-08 | Today's GPUI app is removed now, in the cuts, not when the new app lands. | "Removed with the new app" in [Removing what nobody uses](#removing-what-nobody-uses-cutsmd) | Keeping it meant every stage also changed an app that was going away. Done (#193); Goal 10 counts its lines. |
| 3 | 2026-12-09 | The product is **Cyber** and keeps every feature. The rename has its own design ([rename.md](rename.md)). | (new) | With chips, Cyber is more than memory, and before 1.0 there are few installs to migrate. |
| 4 | 2026-12-09 | **Chips, the Loadout and the Scorecard join 1.0.** Chips come right after the repeats audit's labelling; the Scorecard is that audit split by chip, with a holdout and a kill rule. | chips.md's first plan, "1.1, after the tag" | The whole instruction file loads into every session, and the split works when the chip arrives ([chips.md](chips.md#the-problem)). The Scorecard's kill rule keeps the feature only if it cuts corrections. |
| 5 | 2026-12-09 | **The two four-week readings no longer gate the tag.** They run, and are published after it as 1.0.x reports. | The calendar in plan-1.0.md, where the readings set the tag (about 4 February 2027), the install points that protected them, and the hook-path freeze before the tag | Two readings in a row held the tag eight weeks for a result that, positive or negative, changes no 1.0 code. Chips no longer wait on them: the Scorecard's holdout measures chips directly, and a before-and-after reading can't. The cost: 1.0 ships before its evidence, and `README.md` says so until the reports land. |
| 6 | 2026-12-09 | **The Rune app is back in 1.0,** with Welcome, Home, Memory (rules only), Search, Settings and the Loadout. Activity and the menu-bar item move to 1.x. | Decision 1 | The Loadout is where chips are edited, and the maintainer wants cyber seen and set up without a terminal at 1.0. The cost: Rune's risk and about 15 000 lines join 1.0 ([Risks](#risks-and-mitigations)). |
| 7 | 2026-12-09 | **1.0's scope:** the rename; Stages 1 and 2; chips with their delivery and the Scorecard; one memory, with the home moved to `~/.cyber` in the same migration as the home merge; the lesson gates' group A; the first run's steps 5.1 to 5.4; the app. **To 1.x:** backup and restore (Stage 7), memory beyond corrections (Stage 9), the lesson gates' groups B and C, the speed budgets in CI (Stage 8), the menu-bar item, Activity, `npx`, and both readings as reports. | Goals 2, 4, 5, 6 and 11 and most of Goal 7 in 1.0 | With the readings no longer setting the date, the work sets it. The narrower 1.0 is about 45 pull requests and six designs instead of about 75 and ten. The cost: "the machine is lost" (CUJ 5) has no answer in 1.0, and the home merge moves the person's real memory with no backup feature behind it, so its snapshot and undo carry that risk alone. |
| 8 | 2026-12-09 | **1.0 is local only:** one person, one machine, no hub or sign-in. | (none; restated) | Chips and the app could have pulled sign-in in. They don't. |
| 9 | 2026-12-09 | **Design review stays** for anything that touches homes, hooks or write paths. | (none; restated) | The migration moves the person's real memory, and hooks run in every session. |
| 10 | 2026-12-10 | Stage numbers stay as they were. Chips and the Scorecard are a new Stage 12; Stage 10, the app, moves into 1.0. The rename, first part of Stage 3, is Stage 13 since 16. | (none) | Existing links and pull requests name stages by number. |
| 11 | 2026-12-08 | The maintainer's Apple developer team signs the app, with a Developer ID Application certificate made for the project alone, its key in a protected CI environment used only by the tag job. Amended by 15: notarisation and the cask are 1.x, and 1.0's app is unsigned unless that certificate is ready by the tag. | (none) | A revocation then touches nothing else. Keychain access and a later `cyber app install` bind to the Team ID, so the choice is sticky. |
| 12 | 2026-12-08, revised 2026-12-10 | The maintainer starts the clock: installs 0.9.0 on their own machine with `cyber hooks install --all` and records the day as T0 and the install as I0 in `docs/eval/installs.md`. | (none) | Goal 1's 14 days and the first reading count from the install that put coverage on the machine. |
| 13 | 2026-12-08 | The maintainer labels the repeats sample, from a file written outside the repository. No agent labels it. Moved after the tag by 15. | (none) | It is the maintainer's judgement and private history. |
| 14 | 2026-12-10 | **1.0 is tagged by 12 December 2026.** Neither reading, Goal 1's 14 days nor the Scorecard's verdict gates it; each is published later as a report. The [plan](../plan-1.0.md#the-two-days) gives the order of the pull requests, the gates and a cut list. | The plan's tag on 7 January 2027 and its install points before the tag | The maintainer wants 1.0 out with chips and the new name. Nothing measured over weeks can be measured in two days, so nothing measured over weeks gates it. The cost: 1.0 ships before any evidence, of delivery at 99% included, and `README.md` says so until the reports land. |
| 15 | 2026-12-10 | **1.0's scope:** chips; the person-only chip write path (an amendment to [chips.md](chips.md)); the Scorecard's holdout, its logging and `stats` by chip, with the verdict read later (too few sessions means no verdict); the Rune app with Home, Search, Settings and the Loadout, unsigned unless a Developer ID certificate is available; the rename. **To 1.x:** one memory and the home merge, the lesson gates (group A included), the first run, backup, memory items, keeping rules without the person, the speed budgets, the menu-bar item, Activity, `npx` and notarisation. | 7's scope; Goals 3, 7 and 12 in 1.0; the app's Welcome and Memory screens in 1.0; 13's timing | What two days can hold, with design review kept for every hook and write path (9). Each moved stage keeps its design and its order in 1.x ([plan-1.0.md](../plan-1.0.md#1x-in-order)). The cost: 1.0 doesn't fix the split memory (problem 2) or the pile-up of rules (problem 5), and its app can't set cyber up. |
| 16 | 2026-12-10 | **The home is `$CYBER_HOME`, else `~/.cyber`,** with no older folder or variable read ([rename.md](rename.md)). | 3's "lands with the home merge", Goal 15's migration | The only person with an install is the maintainer; a clean break costs one move by hand and leaves no compatibility code to carry. |
| 17 | 2026-12-10 | **The rename is one step, not two.** The binary, the crates, the home, the formats and the MCP tools change together in 1.0, and no link, variable or folder keeps an older name alive. | 3's "the command is `cyber`" in 1.0; the first draft of rename.md | There is one user to move, and a second phase would carry compatibility code for no one. |

This revision also writes in what [coverage.md](coverage.md#where-this-departs-from-the-parent-design) and the 1.0 plan settled since the second review: automated sessions are rated outside the 99%; the hook log is kept 105 weeks; a session's scope lives in an added index table, so one memory needs no index format 3; only `.claude/settings.local.json` copies of the hooks are removed, and `.claude/settings.json` copies are listed; Goal 1's 14 days are counted from the install that put coverage on the machine, and are reported rather than gating the tag; and Goal 8's method is fixed before its data. Where coverage.md departs from this design in anything else, coverage.md wins for Stage 1.

--------------------------------------------------------------------------------

## The problem

cyber's promise is that a person's agents stop making the same mistake twice, across tools, accounts and machines. On one real history, the maintainer's (kept private; only the shape of the findings is given here), 0.8.6 falls short in eight ways.

1.  **Most sessions never get their memory.**
    *   **Where the hook is installed, delivery works.** In the folders that had hooks, every top-level session got a start block (20 of 20 in one folder over ten days).
    *   **Most folders never had the hook.** Hooks are installed per project, in that project's `.claude/settings.local.json`. Sessions in any other folder, in any git worktree (including those that agent workspace apps such as T3 Code create for each task), and in agents whose hooks were never installed got nothing. Over those ten days most top-level sessions ran outside the hooked folders. The exact share can't be recovered, because nothing logged the misses, which is the next point.
    *   **Nobody could see the gap.** cyber logs only the runs that injected something, so a session with no hook, an empty run and a failed run all leave no trace.
2.  **Memory is split by folder, not by person.**
    *   **Today's shape.** `$CYBER_HOME` holds one `workspace`. A person with several projects runs several homes (`CYBER_HOME=~/.cyber-<project>` in each project's hooks). Each home indexes the same transcripts again and learns its own rules.
    *   **The result.** A rule learned in one project's home never reaches a session in another. The person's 5 Claude profiles and several agents all feed whichever home their folder happens to point at.
3.  **Deleted sessions live only in the index, and the index is in no backup.**
    *   **Transcripts disappear by themselves.** Agents delete their own old transcripts: Claude Code's `cleanupPeriodDays` defaults to 30 days, and people clear folders.
    *   **The index keeps them.** `cyber ingest --full` refuses to drop sessions whose transcript is gone unless given `--drop-missing` (`crates/cyber-core/src/full_guard.rs`). So today `index.sqlite` is the only copy of every session an agent has deleted.
    *   **Nothing protects that copy.** Nothing backs the index up. Losing the disk, or a rebuild with `--drop-missing`, loses those sessions for good.
4.  **There is no backup, and a new machine starts from nothing.**
    *   **On disk today:** `$CYBER_HOME` is about 6 GB on the maintainer's machine. The transcripts behind it are about 12.7 GB.
    *   **What can't be done:** nothing backs either up, nothing restores them, and a new or replacement machine starts from nothing.
    *   **What git sharing covers:** the git sharing in [team-brain.md](team-brain.md) moves notes and receipts between people, not one person's index, rules or sessions.
5.  **Learned rules wait for a person who doesn't come.**
    *   **The pile-up.** Confirmed lessons wait until a person keeps or dismisses them. In the maintainer's history, all human decisions were made in one sitting: 37 kept and 34 dismissed. Then 78 confirmed lessons piled up.
    *   **What the dismissed ones were.** Most were not bad rules. 27 of the 34 came from instruction files the person had already written (`AGENTS.md`, `CLAUDE.md`), which cyber had imported as "new" lessons. 62 of the 78 pending have the same source.
    *   **What the kept ones were.** 33 of the 37 kept lessons were mined from sessions and carried evidence.
6.  **The software is larger than its use.**
    *   **What exists.** About 200 000 lines are maintained by one person, including a desktop app (about 60 500 lines), the views behind it and a community feed server that was never deployed.
    *   **What is used.** Agents use the CLI, the hooks and the MCP server. The rest costs review, CI time and dependency updates.
7.  **Memory is only what was corrected, and nobody keeps it true.**
    *   **What is made.** Rules from corrections, and edits to the notes a session touched. What a session learned while working (the test command that works, the fix for an error that keeps coming back, a decision and its reason, work left half done) stays in the transcript and nowhere else.
    *   **What is checked.** A lint for frontmatter, dangling links and `review_after`. Nothing finds two rules that disagree, a fact the code has outgrown, or the same thing said in three notes.
    *   **The agents' own memories are split and unmaintained.** On the maintainer's machine, Claude Code's auto-memory holds 454 files in 92 project folders across 5 profiles, and 13 projects have separate memories in more than one profile. Codex keeps its own (`~/.codex/memories`, with summaries of past sessions). None sees the others, and nothing checks any of them.
8.  **The first rule comes a day after install.**
    *   **What it takes.** `cyber setup` in one project, `cyber schedule install`, the nightly pass and a visit to the app's Inbox: at least one night and four decisions.
    *   **Setup asks for concepts first.** The quick start has four sections, with workspaces and a notes folder, before anything useful happens.
    *   **What people see is an app being removed.** The README's hero and half of its screenshots, and the site's live demo, show today's app.

Underneath all eight is a question 1.0 must answer rather than assume: whether delivered memory makes agents repeat fewer mistakes. `cyber stats repeats` reports repeats per 100 sessions, and on the maintainer's history it rose over four weeks. Either memory isn't helping yet, or the metric doesn't count what it claims to. 1.0 checks the metric right after the delivery fix (Stage 2), so the counts chips and the lesson gates rely on are known to be real. The readings of the rate itself follow the tag as 1.0.x reports, and chips are measured on their own by the Scorecard's holdout.

--------------------------------------------------------------------------------

## Terms

| Term | Meaning |
|---|---|
| **Memory** | Everything cyber keeps for one person on one machine: one `$CYBER_HOME`, taking in every profile, agent and folder. A restore copies it to another machine. Used alone, "memory" means this; a *memory item* and an *agent memory file* are defined below. |
| **Session** | One conversation with one agent, read from that agent's transcript. A *top-level* session was started by a person or a scheduler; a subagent's session was started by another session. |
| **Start block** | The text cyber's start hook gives a session before its first turn: the kept rules for its scope, notes, facts and open work, within byte budgets ([Finding memory](#finding-memory)). |
| **Delivered** | A start hook ran for the session and exited cleanly: with a block (outcome `delivered`), or with nothing in scope to give (`empty`). Both count toward Goal 1. A session with no clean start-hook run is a *miss*. |
| **Scope** | Where an item applies. *Person*: every session. *Repository*: sessions whose folder belongs to that repository. A repository is keyed by its `origin` remote, normalised as `org::repo::normalise` does: host and path in lower case, with no scheme, user, port or `.git`, so `git@github.com:Acme/API.git` becomes `github.com/acme/api` (the `contracts/org/fixtures/vectors/repo-url.json` cases). With no `origin`, or one `normalise` refuses, it is keyed by its root's absolute path on this machine. *Workspace*: today's lesson scope, kept for a workspace that binds no single repository ([One memory](#one-memory-one-memorymd)). Lesson files write person scope as `machine`, their existing value. A session's scope is resolved once, by its hook and at ingest, and stored with it. |
| **Workspace** | A notes folder set up with `cyber init`, as today, bound to one or more repositories. Optional: a repository needs no workspace to have rules, facts or open work. A memory has any number of them. |
| **Lesson** and **rule** | A *lesson* is a candidate the lessons pass drafted from a repeated correction. A *rule* is a lesson that was kept, by the person or by the gates. Rules are what start blocks carry. |
| **Memory item** | One thing cyber learned: a rule, a fact, a decision or open work, with a scope, its evidence and its history. |
| **Dreaming** | The nightly pass that edits the notes a session touched, through a proposal, a fresh-context review and a receipt. |
| **Lessons pass** | The nightly pass that groups repeated corrections and drafts lessons from them ([remember.md](remember.md)). |
| **Memory pass** | The nightly pass, new in 1.x, that drafts facts, decisions and open work ([The memory itself](#the-memory-itself-memorymd)). |
| **Upkeep** | The nightly pass, new in 1.x, that finds duplicate, contradictory and stale items. |
| **Receipt** | The recorded verdict of a fresh-context reviewer on one proposed change. Only a confirming receipt lets a pass write content a model judged (`AGENTS.md`). Records built in code from state, with no model, need none: open work and its closing, `stale` marks, and retirements by `forget` or by staleness. |
| **Digest** | What happened since the person last saw one (`state/digest.json` records when): rules kept or retired with their undo commands, lessons and proposals waiting, items gone stale, backup health and coverage. `cyber digest` prints it; the first top-level, non-automated session of each local day gets a three-line summary ([Lessons without a person](#lessons-without-a-person-lesson-gatesmd)). It replaces the app's Inbox and morning screen. |
| **Rollup** | `rollup.sqlite`, a per-session summary that cyber rebuilds from the index: project, profile, parent, whether the session was automated. |
| **Repeats** and **repeats avoided** | A *repeat* is a correction that matches the group of an earlier correction (`cyber stats repeats`). *Repeats avoided* counts sessions where a rule was delivered and the correction it covers did not come back, out of the sessions where it could have. |
| **Backup repository** | A restic-format repository holding snapshots of a memory, in a folder or a bucket the person owns. |
| **Recovery key** | 128 random bits, shown once when the backup is set up as 12 words of the BIP39 English wordlist (the 128 bits and their 4-bit checksum), and kept in the OS keychain for nightly backups. The backup repository's password is those 12 words, in lower case, joined by single spaces, so plain `restic` opens it. Lost, the backup cannot be opened. |
| **Agent memory file** | A file an agent reads as memory or instructions. The person writes some (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`, Cursor rules); the agent writes others (Claude Code's auto-memory, Codex's memories). |
| **`CYBER_V1`** | The version stamp of cyber's existing file formats: notes, receipts, proposals, lessons, declared session records, reports and the registry index. |
| **Invariants 1–4** | The rules every cyber change keeps, listed in [architecture.md](../site/src/architecture.md). 1.0 adds 5–7 ([Security and privacy](#security-and-privacy)). |

Other names, at first use: **dsh** (a terminal agent shell whose sessions cyber reads and whose plugin cyber ships), **Muse** and **Command Code** (coding agents whose transcripts cyber reads; they have no start hooks), **T3 Code** (an app that runs agents in a git worktree per task).

--------------------------------------------------------------------------------

## Goals

Each goal has a measure. A goal is met when the measure holds on the maintainer's real history and on the synthetic end-to-end runs, over the window the goal states, or at release when it states none. Each goal says whether it is in 1.0 or moved to 1.x by [decisions 7 and 15](#revision-record); a 1.x goal keeps its measure for that release. A measure over weeks of real history is published after the tag as a 1.0.x report ([decision 14](#revision-record)).

1.  **Delivery. (1.0, built in 0.9.0; the 14 days a 1.0.x report)**
    *   **Target:** at least 99% of eligible sessions get a start block, over any 14-day window, for the agents whose hook input carries a session id: Claude Code, Codex, Gemini CLI, OpenCode and dsh.
    *   **Who is eligible:** top-level sessions in any profile, folder or worktree. Automated sessions (`claude -p`, `codex exec`, SDK runs, sessions in a temporary folder) are rated on their own line, outside the 99%: tools that start them may skip user settings, which cyber can't install into ([coverage.md](coverage.md)). Subagents and cyber's own model runs are not eligible.
    *   **Reported, outside the target:** Cursor, whose hook input has no session id, and agents with no start hook (Muse, Command Code).
    *   **Measure:** `cyber doctor --coverage` reports the rate of [delivered](#terms) sessions per agent, profile and repository. On the maintainer's machine, the 14 days are counted from the install that put coverage there, not from a release.
2.  **Deleted sessions are kept, and forgetting works. (1.x)**
    *   **What survives:** a session whose transcript was deleted stays searchable and readable through the index, as today, and survives a restore, because the backup holds a consistent copy of the index.
    *   **What `forget` removes:** `cyber forget <session>` removes the session's index and rollup rows and everything derived from it ([Backup and restore](#backup-and-restore-backupmd) lists each), and rewrites the backup's snapshots without it.
    *   **Measure:** end-to-end tests for both, plus a check that scans the raw bytes of every file under `$CYBER_HOME`, and of a fresh restore of every snapshot in the backup repository, and finds no forgotten session id and no quoted text from it. `forgotten.json` holds keyed hashes, not ids, so it passes the scan too.
3.  **One memory per person. (1.x)**
    *   **What feeds it:** one `$CYBER_HOME` takes in every profile, agent and folder. Whether the migration that merges today's homes also moves an existing `~/.cyber` to `~/.cyber` is `home-merge.md`'s to decide; 1.0 moves no home ([decision 16](#revision-record)).
    *   **How sessions are grouped:** each session belongs to the repository of the folder it ran in. A rule kept in one repository reaches sessions in that repository from any profile or agent; a person rule reaches every session. No workspace is needed for either.
    *   **Measure:** an end-to-end test with three profiles, two agents and two repositories, one of them with no workspace. For the merge: on copies of real homes, the dry run's counts equal the applied counts, and the undo restores every home byte for byte.
4.  **A new machine from the old one's memory. (1.x)**
    *   **What it gets:** `cyber restore` on a clean machine gives it the same rules, lessons, memory items, workspace bindings and searchable sessions as the last backup. Repositories keyed by remote, and workspaces whose path exists on the new machine, keep their scope as they are; a repository keyed by path, or a workspace at a path that doesn't exist, keeps it through `cyber restore --map <old>=<new>`.
    *   **Measure:** the restore drill (Goal 5) followed by a session that gets the same start block it would have got on the old machine.
5.  **Backup and restore. (1.x)**
    *   **Restore:** a clean machine restores the whole memory from the backup repository and the recovery key.
    *   **Check:** `cyber check` verifies the repository and the files a restore needs.
    *   **Measure:** CI runs the restore drill on every change to the backup code or to a file the backup holds.
6.  **Speed. (1.x, the budgets in CI)**
    *   **What is budgeted:** the list under [Performance and footprint](#performance-and-footprint), with numbers from a measured 0.8.6 baseline on a named machine (`incremental.md`).
    *   **The rule:** after 1.0, CI fails when a change exceeds a budget.
7.  **Rules don't pile up. (1.x: first the person stops being the agent's clerk, then rules are kept without the person)**
    *   **First, group A:** `cyber digest` and its daily summary in the first session of the day, at most one ask per local day, the in-session keep, and one set of verbs. **Measure:** end-to-end tests in which "remember this" keeps a rule only when the quote is in a turn the person typed in that live session and a fresh-context receipt confirms it, and every such keep is in the next digest with an undo that works.
    *   **What happens to lessons (1.x):** a confirmed lesson that passes [the gates](#lessons-without-a-person-lesson-gatesmd) is kept without a person; one that names something safety-related waits.
    *   **Measure:** the pending queue doesn't grow week over week on the maintainer's history, over 4 weeks. Every rule kept without a person shows in the digest with its revert command.
    *   **Checked before the gates ship:** the share of the 33 mined lessons the maintainer kept that would pass the gates. Below half, `lesson-gates.md` revisits its default-deny classes before release.
8.  **Evidence that memory helps. (After the tag: the check, then the readings as 1.0.x reports)**
    *   **What ships:** a check that `cyber stats repeats` counts what it claims: 100 hand-labelled counted repeats, with the share that are real repeats.
    *   **Threshold:** if fewer than 70% of counted repeats are real, the metric is fixed before any rate is reported. The method (what counts as a real repeat, the window, the seed) is written down before the first label.
    *   **What it reports:** the repeat rate before and after the delivery fix lands, on the maintainer's history; a second reading after the lesson gates. Both are published after the tag as 1.0.x reports, and `README.md` states each result, positive or negative. They no longer hold the tag ([decision 5](#revision-record)).
9.  **Nothing in 1.0 blocks teams. (1.0)**
    *   **What it means:** every rule and memory item carries a `scope` whose values a later `team` scope can extend.
    *   **Measure:** a test round-trips every 1.0 rule through a reader that knows an added `team` scope value, with no migration; memory items join the test in 1.x.
10. **Smaller. (1.0)**
    *   **What goes:** the list in [Removing what nobody uses](#removing-what-nobody-uses-cutsmd).
    *   **What is left:** the workspace builds, tests and passes clippy without it.
    *   **Target:** the removal pull requests together remove at least 90 000 lines. The new app's size is reported on its own.
11. **Memory that stays true, and is found. (1.x)**
    *   **What ships:** facts, decisions and open work besides rules, each with a scope; the memory pass; nightly upkeep; proposals for the agents' own memory files.
    *   **True:** on the maintainer's history, no start block delivered over 14 days holds an item that had failed a staleness check at the previous night's upkeep, or that upkeep found a duplicate of another. `cyber memory check` runs upkeep's code checks on demand, with no model call, and reports both.
    *   **Found:** the miss breakdown that `cyber stats repeats` gives for rules (not learned, pending, learned and not delivered, delivered and ignored) also covers facts, with 100 hand-labelled misses. The decision on vector search is made from that sample and recorded.
    *   **Shared across agents:** an end-to-end test in which a fact learned in a Claude Code session in one profile reaches a Codex session in the same repository.
    *   **Safe:** end-to-end tests in which no agent memory file changes without the person's own apply, a file edited after its proposal is refused, and a settings file is never written.
12. **Value in the first ten minutes. (1.x)**
    *   **First, the flow:** `cyber_core::onboard` and its steps, the no-model summary, `cyber` with no arguments, and drafting and keeping with a fake model runner, each tested; the terminal and the app's Welcome reach the same state.
    *   **Target (1.x; provisional until `incremental.md`'s baseline):** on a clean machine, from running `cyber` to the list of repeated corrections in under 60 seconds with no model, and to the first kept rule in under 5 minutes. Measured on the synthetic home and on a 2 GB generated history.
    *   **Measure:** `scripts/first-run-check.sh` times both in CI with a fake model runner, and once by hand on a fresh account with real agents before release.
    *   **Parity:** the terminal, the plugins and the app's welcome screens reach the same state through `cyber_core::onboard`.
13. **A desktop app that does only what the CLI does. (1.0: four screens; 1.x: the rest)**
    *   **What it does in 1.0:** a dashboard (Home), search, settings and the Loadout, on macOS, unsigned unless a Developer ID certificate is ready ([decision 15](#revision-record)). Setup (Welcome), rules (Memory), Activity, the menu-bar item and notarisation come in 1.x. Linux is not in 1.0.
    *   **Measure:** every screen renders headless from the synthetic home in CI, light and dark, with its element tree checked; a test shows the app has no write path the CLI lacks.
14. **Chips arrive, and earn their place. (1.0; the eval and the verdict in 1.0.x reports)**
    *   **What ships:** chips as [chips.md](chips.md) defines them, named, asked for or restored, and logged; the person-only command that saves a chip; the Loadout; the Scorecard's method, the default chip (`chip_defaults`, and `CYBER_CHIP` as one standing default) and the holdout, with each arm in the hook log; `cyber stats scorecard` and the arm in `xray` in 1.0 or 1.0.x, before the window opens.
    *   **Measure, at the tag:** chips.md's goals; with no chips folder, every hook's output byte for byte 0.9.0's; with no default set, or the holdout off, every hook's output, log and state what chips.md's are.
    *   **Measure, after the tag:** chips' eval against the full instruction file passes before the maintainer turns chips on; then the Scorecard's rule, fixed before its window ([scorecard.md](scorecard.md#the-rule)). The window opens only after a week with at least 86 eligible default picks. The verdict falls due at the first weekly check from day 28 with enough sessions. Chips stay if chip sessions show at least 20% fewer corrections than held-out sessions, counting at most 3 in one session (about 27% fewer counted one by one); otherwise they go back to a text file. With too few sessions by day 112, or a failed check, there is no verdict: missing data never counts as chips failing. The verdict is published either way.
15. **The rename loses nothing. (1.0)**
    *   **What it means:** every hook, plugin, MCP client and schedule is written again under the new name by one command, `cyber setup`; nothing reads an older name; no home is moved for you.
    *   **Measure:** every detector matches `cyber` and nothing else; the home rule's table (`fixtures/home-rule.json`) gives the same answer in the CLI and in each plugin; `cyber setup` writes hooks that run `cyber hook …`.

--------------------------------------------------------------------------------

## Non-Goals

*   **Sharing with other people in 1.0.** Teams, digests of sessions for teammates, the share queue, the hub and sign-in are 1.x.
*   **Two machines writing one memory at once.** Each machine is its own memory; a new machine starts from a restore. Live sync between machines is designed in 1.x with the hub, which needs a protocol of its own.
*   **A hosted service, or other organisations on a hub.** The hub stays as [org-brain.md](org-brain.md) scopes it. 1.0 changes nothing in `contracts/org`, and in that design only the name of the log its hooks write to ([Relation to the org brain](#relation-to-the-org-brain)).
*   **Erasing copies cyber does not control.**
    *   **What `forget` reaches:** the person's `$CYBER_HOME` and their backup repository.
    *   **What it doesn't reach:** the agent's own transcript file (unless the person passes `--delete-transcript`), notes already committed to git, and copies made elsewhere (a disk image, Time Machine, a cloud folder's version history). `forget` names each in its output.
*   **Guaranteed redaction.** Redaction stays pattern matching: a safeguard, not a guarantee. 1.0 adds fuzzing; it does not claim to catch every secret.
*   **Re-redacting old sessions from their original bytes, and `cyber show --original`.** Both need a store of original bytes cyber reads on its own; they wait for 1.x. Until then a person restores one transcript with `restic restore`.
*   **Semantic or vector search in 1.0.** FTS5 and the BM25F note ranking stay. Goal 11's labelled misses decide whether a design for embeddings follows.
*   **A knowledge graph.** Items are one line each, with a scope and evidence. Entities and the relations between them, as Zep's Graphiti or Cognee build, are out until a measured miss needs them.
*   **Writing an agent's memory file without the person.** cyber proposes; only the person applies.
*   **Replacing SQLite**, adopting an async runtime in the engine, or live collaborative editing of notes (CRDTs).
*   **Scores on public memory benchmarks** (LoCoMo, LongMemEval). Goal 8's measurement on real history replaces them.
*   **Team sign-in.** The app has no Account screen in 1.0; it comes with the hub.
*   **Porting today's app.** The new app starts from its own screens; only `cyber-view`'s view models carry over.
*   **New packs or registry features.** Both are frozen; existing packs keep working.
*   **Windows.** 1.0 supports macOS and Linux, as 0.8.6 does.
*   **In 1.x, not 1.0** ([decisions 7 and 15](#revision-record)): one memory and the home merge; the lesson gates; the first run, its plugin skills, its timed CI job, the Homebrew tap and `npx`; backup, restore and `forget`; facts, decisions, open work, upkeep and proposals for the agents' files; keeping rules without the person; the speed budgets in CI; the app's Welcome, Memory, Activity and menu-bar item, its bundled CLI and its notarisation; removing `cyber view`.
*   **Moving a home in 1.0.** The rename changes names, not where the memory lives ([decision 16](#revision-record)).
*   **Holding the tag for anything measured over weeks.** The readings, Goal 1's 14 days, chips' eval and the Scorecard's verdict are reports after the tag ([decisions 5 and 14](#revision-record)).

--------------------------------------------------------------------------------

## Open Questions

Questions about parts now in 1.x stay open for 1.x. New with the third revision:

*   **Settled: the crates are not published.** Every workspace crate has `publish = false`. If the project ever publishes, `cybermem` is the name to check first, since `cyber` is taken on crates.io ([rename.md](rename.md#crates)).
*   **Does `CYBER_CHIP` reach the hooks?** It sets one standing default from a launcher, so Claude Code and Codex must pass the agent's environment to their hook processes. scorecard.md's PR 2 checks it first; `chip_defaults` works either way ([scorecard.md](scorecard.md#open-questions)).
*   **Will there be enough default picks?** The window opens only after a week with the holdout off counts at least 86 eligible default picks on Claude Code and Codex. With fewer, it doesn't open, and the counts are published ([scorecard.md](scorecard.md#how-many-sessions-and-where-the-number-comes-from)).

From the second review:

*   **What are the speed budgets?** The numbers for the hook's p99, the nightly pass, ingest and peak memory need a measured 0.8.6 baseline on a named machine (`incremental.md`).
*   **Can backup use `rustic_core`?** Is it mature enough, is its licence compatible, and does it remove a path from existing snapshots, which `forget` needs? If any answer is no, `cyber-sync` runs the `restic` binary instead, whose `rewrite` removes paths (`backup.md`).
*   **How much does the nightly index copy add?** FTS5 merges rewrite pages, so how well restic deduplicates one night's index copy against the last is unknown until measured on the real history (`backup.md`).
*   **How does a person keep the recovery key?** What does cyber show when it is lost, and should it offer to print or save it at setup (`backup.md`)?
*   **Does `repeats` count real repeats?** Or also corrections that only share words with an older rule? Stage 2's labelled sample answers this (Goal 8).
*   **Is `cyber card` kept?** Decided: no. It drew a PNG of one day's numbers (1 378 lines plus `tiny-skia`); agents don't use it, and `cuts.md` removes it.
*   **What start-block budgets do facts and open work get?** 1 500 and 800 bytes are starting guesses (`memory.md`).
*   **What is the `npx` package's name** on npm (`first-run.md`)?
*   **What do the agents do with old transcripts?** Confirm Claude Code's `cleanupPeriodDays` default and what the other agents do, for the backup's documentation (`backup.md`).

--------------------------------------------------------------------------------

## Critical User Journeys (CUJs)

CUJs marked 1.x describe parts that moved there with [decisions 7 and 15](#revision-record); they stay as the journeys 1.x is built for.

### CUJ 1: A session in any folder starts with its memory

*   **Given:** cyber 1.0 is installed and the person uses several Claude Code profiles and Codex. They open a session in a folder cyber has never seen, inside a git worktree of a repository cyber has rules for.
*   **When:** the session starts.
*   **Then:**
    *   The session gets the start block for that repository: its rules, facts and open work, the notes of the workspace bound to it if there is one, and the person rules.
    *   The hook run is logged.
    *   `cyber doctor --coverage` counts the session as delivered.
    *   A session that got nothing would be counted as missed, with the reason.

### CUJ 2: A session the agent deleted is still remembered (1.x)

*   **Given:** a session from two months ago whose transcript Claude Code has deleted.
*   **When:** an agent searches for the error that session fixed.
*   **Then:**
    *   The search finds the session in the index and shows the fix.
    *   The person can read the session's redacted turns with `cyber show <session>`.
    *   The session is in the last backup's copy of the index, so a restore keeps it.

### CUJ 3: Forgetting a session (1.x)

*   **Given:** a session in which the person pasted something that must not be kept.
*   **When:** the person runs `cyber forget <session>`.
*   **Then:**
    *   **In the home:** the session's index and rollup rows and everything derived from it are removed, and a keyed hash of the session id is recorded so ingest never reads it again.
    *   **In the backup:** every host's snapshots are rewritten without the session's transcript and without the copies of the index that held it, a new snapshot is taken, and the old data is pruned.
    *   **Afterwards:** the output lists what was removed and names what cyber did not touch: the agent's own transcript (offered with `--delete-transcript`), notes already committed, and copies outside cyber.

### CUJ 4: A new laptop (1.x)

*   **Given:** the person's memory is backed up to a bucket they own. They set up a new laptop.
*   **When:** they install cyber and run `cyber restore` with the bucket and the recovery key.
*   **Then:**
    *   The new machine has the same rules, lessons, memory items and workspace bindings, and can search every past session.
    *   Hooks are installed for the agents found on the new machine.
    *   The old machine, if kept, is its own memory from then on; each backs up as its own host in the repository. Local accepts (`accepted/`) come back only if the person says the old machine is retired.

### CUJ 5: The machine is lost (1.x)

*   **Given:** the person's only machine is gone. They have the backup repository's location and the recovery key.
*   **When:** they install cyber on a clean machine and run `cyber restore`.
*   **Then:**
    *   The memory is restored as of the last backup.
    *   `cyber check` passes.
    *   The next session gets the same start block it would have got before.

### CUJ 6: A rule is learned with no one watching (1.x)

*   **Given:** the person corrected their agents the same way in three sessions.
*   **When:** the nightly pass runs.
*   **Then:**
    *   A rule is drafted and reviewed in a fresh context, and kept because its evidence quotes the person's own words in each session and it names nothing in the default-deny classes: no command the repository doesn't use, no path outside it, no host, permission or secret.
    *   It appears in the next start block.
    *   The digest, and the first session of the next day, list it with `cyber lessons undo <id>`.
    *   A rule that named any of those would instead wait for the person.

### CUJ 7: A new agent knows what was learned in a repository (1.x)

*   **Given:** over a month, sessions in a repository found that its integration tests need the database container running, the person decided to keep payments on Stripe, and yesterday a session left a migration written but not run. The person now opens Codex there for the first time, in a profile that has never worked in it.
*   **When:** the session starts, and later the person asks about payments.
*   **Then:**
    *   The start block holds the repository's rules, the fact about the tests under "Known about this repository", and the migration under "Open work".
    *   When the prompt turns to payments, the prompt hook adds the decision and its reason. An agent that searches memory finds it too.

### CUJ 8: A fact goes stale (1.x)

*   **Given:** a kept fact says "run `make test`". A commit replaces the `Makefile` with a `justfile`.
*   **When:** the nightly upkeep runs.
*   **Then:**
    *   The fact is marked stale and left out of start blocks from then on.
    *   The digest lists it.
    *   Sessions that run `just test` successfully make a new candidate fact, kept under its gate once two sessions show it. Replacing the old fact with it is a supersede, which the digest proposes and the person applies with one command.
    *   Either way, the stale fact retires 14 days after it was marked.

### CUJ 9: The agents' own memory, kept in order (1.x)

*   **Given:** the person turned proposals on for Claude Code's memory and for their own `CLAUDE.md`. One project's memory folder holds the same note twice, and a line in `CLAUDE.md` names a script that was deleted.
*   **When:** the nightly upkeep runs.
*   **Then:**
    *   Each becomes a proposal. The digest and the next start block show them.
    *   Neither file changes until the person runs `cyber memory apply <id>` in a terminal or presses Apply in the app. An agent can show the proposal's diff, but can't apply it.
    *   An applied change is snapshotted first and reversed with `cyber memory undo <id>`.

### CUJ 10: The first ten minutes (1.x)

*   **Given:** a developer who has used Claude Code and Codex for a month and never heard of cyber installs it with one line.
*   **When:** they run `cyber`.
*   **Then:**
    *   Within a minute, with no model call, they see how often they corrected their agents and the three corrections they repeated most, quoted.
    *   After one yes, cyber drafts rules with their own `claude -p`; they see each draft and the reviewer's verdict, and keep two.
    *   cyber installs hooks for both agents, shows the start block, and their next Codex session starts with the two rules.

### CUJ 11: Seeing and changing cyber without the terminal

*   **Given:** the person downloaded the app from the release and opened it once from System Settings (1.0's build is unsigned; 1.x's comes notarised, from a Homebrew cask).
*   **When:** they open it a week later.
*   **Then:**
    *   Home shows coverage at 100% for the week and the Scorecard on day 12 of 28.
    *   They search "migrations" and open the session a rule came from. (Undoing the rule from the app comes with the Memory screen in 1.x; Settings shows the command meanwhile.)
    *   In the Loadout they see that one chip is over Codex's limit, cut it in the editor, and save it.

### CUJ 12: A session starts with the right chip

*   **Given:** the person keeps a short base in their instruction file, ending with a chip menu, and three chips in cyber's chips folder.
*   **When:** they start a Claude Code session whose first line is `chip: craft`, and later the agent compacts the conversation.
*   **Then:**
    *   The chip is in the session before the agent's first answer, and again after the compaction.
    *   A later `chip: ops` in the same session is refused with one line that says how to start a new session with it.
    *   `cyber xray` shows the session's chip and how it came; Search in the app shows it beside the session.

### CUJ 13: Do chips help?

*   **Given:** chips have run on every profile for a week; the person has set default chips for their profiles, Codex and some projects; a week with the holdout off counted at least 86 eligible default picks; the person turns the holdout on.
*   **When:** weekly checks run, from day 28, until there are enough sessions, or 16 weeks pass.
*   **Then:**
    *   One default pick in two ran on the base with a one-line note instead of its chip; every session where the person named a chip got it.
    *   The person labels a blind sample in each arm, counted corrections and sessions with none.
    *   The verdict follows the rule fixed before the start, or there is none if the sessions or the checks fall short. The holdout is turned off, and the report is published either way.

### CUJ 14: "Remember this" (1.x)

*   **Given:** in a Codex session the person says "remember this: run the migrations before the tests".
*   **When:** the agent runs cyber's keep command with the rule and the person's quote.
*   **Then:**
    *   cyber checks that the quote is in a turn the person typed in that live session, a fresh-context reviewer confirms the rule against the quote, and the rule is kept.
    *   The next day's first session opens with a three-line summary that lists it, and `cyber digest` gives its undo.

--------------------------------------------------------------------------------

## Technical Plan (Architecture)

### What changes, in one picture

```text
 agents' transcript files (any profile, any agent)
            │
            ▼
 ┌─────────────────────── cyber ingest ────────────────┐
 │ 1. read the files that changed                      │
 │ 2. parse with the adapter, redact ───► index.sqlite │
 │ 3. update the rollup                                │
 └─────────────────────────────────────────────────────┘

   start hooks (user level, every profile and agent)
     → resolve the session's repository → build its start block → log the run

   prompt hooks → the session's chip: named on the first line, else its
                  default (held out 1 in 2 while the holdout is on),
                  or restored; the agent may ask

   nightly: dreaming → notes (git); lessons pass → rules; digest
            1.x: memory pass and upkeep → items and proposals

   1.x: cyber backup (cyber-sync) ─► restic-format snapshots of the transcript
                                roots, a consistent copy of the index, and
                                the per-person files, in a repository the
                                person owns
```

Two rules hold this together:

*   **One writer per memory.** One machine writes a memory. Inside it, each file has one writer: ingest writes the index and the rollup; the nightly passes write lessons, items and notes; person commands go through the same functions. A new machine starts from a restore, not a merge.
*   **The index is not only a cache.** It holds the only copy of sessions whose transcript is gone, so `full_guard` stays and the backup keeps a consistent copy of it. Everything else in it can be rebuilt from the transcripts.

### Where things live

`$CYBER_HOME` keeps its current files and sorts every file into one of five classes. The rename names the variable `CYBER_HOME` and moves no home ([The rename](#the-rename-renamemd)); this section keeps today's names. `one-memory.md` and `backup.md` keep this table exact. A file that isn't listed is per-machine and not backed up.

| Class | Files | In backup |
|---|---|---|
| **Kept** | `index.sqlite` | Yes, as a copy made with `VACUUM INTO`, so it holds no deleted rows ([Backup and restore](#backup-and-restore-backupmd)) |
| **Per-person** | `lessons/`, `chips/`, `memory/`, `groups.json`, `lessons-state.json`, `lessons-asked.json`, `forgotten.json`, `snapshots/agent-files/`, `state/` (`digest.json`, `scorecard.json`, `brake.json`, the memory pass's watermark) | Yes |
| **Transcripts** | Each agent's transcript roots, and `$CYBER_HOME/restored/`, where a restore puts another host's | Yes |
| **Per-machine** | `config.toml`, `format.json`, `accepted/`, `install.json`, `bin-path`, `ingest-state.json`, `onboard-state.json`, `hook-state/` (claims a day, topic state 14 days, chip state 90 days), `logs/` (`hooks-<yyyy-mm>.jsonl` for 105 weeks, `searches.jsonl`, `<job>.jsonl`), `guard/`, `home-merge/` (the snapshots `cyber home merge` takes) | `config.toml` yes; `accepted/` yes, restored only on request; the rest no |
| **Cache** | `rollup.sqlite`, `usage.sqlite`, `cache/`, `model-runs/`, locks | No |

Besides `$CYBER_HOME`, the backup holds, for each workspace, its per-person `.cyber/` files (sessions, snapshots, reports, `dream-state.json`). `config.toml` holds no secret: a bucket's access keys live in the keychain beside the recovery key. `format.json` records the home's format and the engine version that last upgraded it ([The desktop app](#the-desktop-app-desktopmd)).

**Why `accepted/` restores only on request.** It holds local accepts, and the accept rule in [common.md](common.md) says loosening a shared security setting needs an accept on each machine. A restore onto a replacement machine is the same person's same machine, so `cyber restore --retire-old-host` brings `accepted/` back. A restore onto a second machine, while the old one is still in use, leaves it out, so each machine accepts for itself.

**Notes stay in git.** Workspaces stay where they are, and their notes travel through git as they do today; cyber still never commits or pushes. A note that dreaming changed but nobody has committed shows in `cyber doctor`. A restore puts the per-person `.cyber/` files back into each workspace whose path exists on the new machine, and lists the workspaces it could not find.

### Delivery and coverage (`coverage.md`)

*   **Install.** `cyber setup` and `cyber hooks install --all`:
    *   install cyber's full start hooks (`hooks::Agent::ClaudeCode`) at user level in every Claude Code profile that `guard::install::claude_accounts` finds (`$CLAUDE_CONFIG_DIR`, `~/.claude`, `~/.claude-*`). A profile is left out when `exclude_roots` lists its folder or a folder inside it; its values are transcript folders, such as `~/.claude-work2/projects`. `coverage.md` states which `~/.claude-*` folders count as profiles. This extends today's user-level hook (`Agent::ClaudeCodeUser`, which gives rules only) to the full start block, and replaces that entry;
    *   install them at user level for the other agents cyber already supports (Codex `hooks.json`, Gemini CLI, Cursor's start hook). The OpenCode and dsh plugins install through their own package managers and are not touched;
    *   remove the project-level copies cyber wrote earlier: in the workspace's `.claude/settings.local.json`, the cyber entries whose command runs `hook <event>` from any cyber binary path, with or without a `CYBER_HOME=` prefix. Copies in `.claude/settings.json`, which a team may commit, and in any other folder are listed, not removed, as is a copy with any other change. Removal asks first, unless `--yes` is given.

    The hook command stays what `hooks::Agent::command` builds today: an absolute path, with no `CYBER_HOME=` prefix. It names one stable link (`~/.local/bin/cyber`, or the install channel's own, such as Homebrew's), never a versioned path, so hooks always run the newest engine installed; `cyber doctor` names any second engine it finds on the machine. `cyber hooks uninstall --all` removes every entry `install --all` wrote. `one-memory.md` migrates the per-project homes that set `CYBER_HOME=` by hand.
*   **One start block per session start.** A start hook claims `hook-state/<session>.<event>.<source>` with an exclusive create (`create_new`). If the claim already exists, because a leftover project copy beside the user-level hook ran first or the two ran in parallel, it prints nothing and logs `skipped`. The `source` is the hook input's (`startup`, `resume`, `clear` or `compact`), so a resumed, cleared or compacted session gets its block again, as it does today. Claims older than 30 days are swept, as `topic::sweep` sweeps topic state.
*   **cyber's own model runs get no block.** Every model run cyber starts, through the default `claude -p` runner or a custom one such as `codex exec`, runs with `CYBER_RUNNER=1`, and every hook exits at once when it is set. Invariant 4 already isolates the default runner's settings; this covers custom runners too, so a runner's session neither marks an ask as asked nor counts in coverage.
*   **No configured home.** With no `config.toml`, every hook event exits 0, prints nothing, and writes only its hook-log line.
*   **Three gaps found in the code.**
    *   **The Claude Code hook has no scope check.** `hook()` (`crates/cyber/src/cmd/hook.rs`) starts a session record in the configured workspace for any folder, because it was only ever installed per project. It gains the resolver below: outside any repository and any workspace it gives person rules only, and it writes a session record only when the session's scope has a bound workspace. The prompt hook's topic state moves from that record to `hook-state/`, keyed by session, so topic injection works in a repository with no workspace.
    *   **Worktrees miss the in-workspace check.** The Codex, Gemini, Cursor, plugin and rules-only hook paths decide "inside the workspace" with a plain `starts_with(workspace root)`, at four places in `hook.rs`. That misses git worktrees. Every hook path moves to the resolver. Cursor gives several workspace roots: the first that resolves to a repository wins, and the others are logged.
    *   **The OpenCode and dsh plugins never run `cyber hook`.** They run `cyber context` directly (`plugins/*/src/start-block.ts`), so their sessions leave no hook log. They switch to `cyber hook session-start --agent opencode|dsh`, passing `{"session_id", "cwd"}` on stdin, and prints plain text. The hook forms the session id through `adapters::session_id(agent, raw)`, a new public function over the adapters' own rules (dsh's `id_part` hashes an id that isn't plain), so the id matches what ingest reads. Their prompt and session-end events stay as they are. A plugin whose binary is older than the flag falls back to `cyber context`.
*   **Resolving a session's repository, in the hook and in ingest.** One function, `scope::resolve`, from the session's working directory:
    1.  **Repository.** Walk up to the repository root, stopping at `$HOME`: a dotfiles repository at `$HOME` is not a project, as `rollup::work::Repos::of` already decides. In a worktree, `.git` is a file; follow its `gitdir` and `commondir` to the main repository with `dream::observed::common_dir`. Worktree folders that agents create (`.claude/worktrees/`, `.codex/worktrees/`) are git worktrees and resolve the same way. Read `[remote "origin"]` from the main repository's config, without running `git`, and normalise it with `org::repo::normalise`.
    2.  **Folder.** A repository with no `origin`, or one `normalise` refuses (a local path), is keyed by its root's path.
    3.  **Workspace.** Not in a git repository, but under a configured workspace's folder: the workspace's scope, as today.
    4.  **Person.** Otherwise: person rules only.

    A workspace binds its notes to a repository when the repository's main root is the workspace's folder or inside it, or, once [One memory](#one-memory-one-memorymd) lands, when its `remotes` list includes the repository's key. So a workspace that holds several repositories serves each of them, as today. A repository with no bound workspace gets its repository rules, the person rules, and its facts and open work once those exist. The result is cached per directory in `cache/scopes.json`, keyed by the directory and the modification time of the repository's git config, and written atomically; a directory outside any repository is cached for 60 seconds only, so a later `git init` is seen. Ingest stores each session's resolved scope with the session, and an old session is never resolved again, so a moved checkout or a restore on another machine doesn't move its evidence. `guard::check` and `rollup::work` keep their own origin readers: changing them would change what existing guard allow entries match (`org/repo.rs`).
*   **Hook log.** Every hook run, of every event, appends one line to `logs/hooks-<yyyy-mm>.jsonl`, including empty runs, skipped runs and errors. `coverage.md` defines each field's type and values: the time, the agent, the profile (named as `rollup::profile_of` names it), the session id and how it was obtained, the event (`start`, `rules-only`, `prompt`, `topic`, `session-end`), the input's `source`, the scope, the outcome (`delivered`, `empty`, `skipped`, `error`, `engine-too-old`), the rule and note ids it gave, the bytes and the milliseconds. It replaces `logs/injections.jsonl`, which carries the rule and note ids of start, rules-only, prompt and topic runs; every reader (`stats repeats`, coverage) reads the monthly files and the old file. Months older than 105 weeks are deleted, the largest window `cyber stats repeats` accepts, so it and both of Goal 8's readings keep their windows ([coverage.md](coverage.md#the-hook-log)). Chips add two optional fields, `chip` and `chip_via`, and the Scorecard one, `arm`.
*   **`cyber doctor --coverage`.** It joins sessions from the rollup with the hook log by session id, over a window (14 days by default, 91 at most). It uses a new rollup query that returns each session's id, agent, profile, project, parent and whether it was automated; `Rollup::top_level_in` returns ids only and leaves automated sessions out. It reports:
    *   the rate, per agent, profile and repository, with automated sessions on their own line;
    *   the agents outside Goal 1's target, counted but not rated;
    *   the 10 most recent misses, each with its folder;
    *   the likely reason for each miss: no hook for this agent, a hook error, `engine-too-old`, or no matching hook run.

    It exits non-zero below the target when the window holds at least 20 eligible sessions, and `--json` prints the same report. The plain `cyber doctor` gains a one-line coverage row, with or without a workspace: Ok at the target or with fewer than 20 eligible sessions (a fresh setup), Warn from 90%, Problem below 90%.

### One memory (`one-memory.md`)

*In 1.x ([decision 15](#revision-record)).*

*   **Config.** `workspace = "<path>"` becomes a list of optional notes bindings:

    ```toml
    [[workspaces]]
    path = "/Volumes/Code/project-a"
    remotes = ["github.com/acme/api", "github.com/acme/web"]

    [[workspaces]]
    path = "/Volumes/Code/project-b"
    ```

    A `config.toml` with the old single `workspace` key still loads, as one entry.
*   **Rules by scope.** A repository rule reaches sessions in that repository from any profile and agent. A person rule reaches every session. The lessons pass learns from all sessions. The drafter classifies each rule as person or repository by what it says, as it classifies `machine` or `workspace` today. Where the evidence came from only limits that:
    *   a repository rule takes the repository of its evidence; when its evidence spans several repositories, it is drafted as one lesson per repository, linked by their group, so each lesson keeps one scope;
    *   the gates keep a person rule without the person only when its evidence spans at least two repositories; otherwise it waits.
*   **Existing rules.** A kept rule with today's `workspace` scope becomes a repository rule when its workspace binds exactly one repository. A workspace that binds several repositories, or none, keeps its rules at `workspace` scope, delivered to sessions in any of its repositories or under its folder. A `workspace` rule writes its bullet into the workspace's note when kept, as today; a repository rule writes no note. `one-memory.md` lists the mapping and tests it on a copy of a real home's shape.
*   **Merging homes.** `cyber home merge <other-home>` folds a second `$CYBER_HOME` into this one:
    *   its workspaces and its lessons, deduplicated by lesson key and normalised rule text (lesson ids are made separately in each home and never match), with their groups merged;
    *   its kept rules and its per-person files.

    It does not merge the index: the merged home re-ingests. Sessions that exist only in the other home's index (their transcript is gone) are copied row by row, so none is lost. It has a `--dry-run` that lists every change, the duplicates included. It writes a snapshot of both homes to `home-merge/` first, and `cyber home merge --undo` restores them.
*   **Where the merged home lives.** 1.0's home is `$CYBER_HOME`, else `~/.cyber` ([decision 16](#revision-record)). `home-merge.md` decides what the merged home is called and where it lives. Until backup lands, the snapshot is the only copy cyber makes, so the merge asks the person to copy their homes to another disk first, refuses to start without the free space for the snapshot, and keeps it until the person removes it.

### Lessons without a person (`lesson-gates.md`)

*In 1.x ([decision 15](#revision-record)).* **Group A comes first:** the digest and its daily summary, at most one ask per local day, the in-session keep, and one set of verbs. The rest of this section, keeping a rule without the person, is groups B and C.

*   **The in-session keep (1.0).** When the person says "remember this", the agent runs one command with the rule and a quote. cyber checks in code that the quote is in a turn the person typed in that live session's transcript, and that the default-deny check below passes; then a fresh-context reviewer checks the rule against the quote and writes its receipt, and only a confirming receipt keeps the rule, listed in the digest with its undo. Otherwise the rule waits for the person. The person's own words in the live session, plus that receipt, stand in for the three sessions' evidence other rules need, because the person asked for the rule there and then; `lesson-gates.md` settles the new `kept.by` value. An agent never keeps a safety-related rule this way.
*   **One set of verbs (1.0).** `cyber keep`, `cyber dismiss` and `cyber undo <id>` act on any id, with the `lessons` forms kept as other names.

*   **Instruction and memory files stop being lesson candidates.** `memory_sources` stays, with a new meaning: a source's lines are indexed as context, and the lessons pass compares new lessons against them. A lesson that duplicates one is dropped, and a lesson that contradicts one is reported in the digest. Lessons that came from such sources and are still pending become `retired` with the reason `source-file`, through one migration. This removes the measured cause of the pile-up: 62 of the 78 pending lessons.
*   **A lesson is kept without a person when all of these hold:**
    *   its reviewer receipt confirms it;
    *   it was seen in at least 3 sessions, today's `AUTO_KEEP_SESSIONS`;
    *   it supersedes no other rule;
    *   its evidence quotes, in each of those sessions, a turn the person typed, never a tool result, file content or web text. Turns from automated sessions (`claude -p`, `codex exec`, SDK runs), turns from a parent session relayed to a subagent, and turns that contain cyber's own start-block or ask text never count. `lesson-gates.md` checks that every adapter sets `user` only for text a person typed;
    *   **default-deny:** it names nothing in these classes, which `lesson-gates.md` lists exactly:
        *   a command, unless one of the repository's manifests names it or its lockfile is checked in. So "Use pnpm in this repository, never npm" passes in a repository with `pnpm-lock.yaml`, and waits elsewhere. Commands are found in backticked spans, at the start of a clause, and against a list of known binaries;
        *   a path outside the repository;
        *   a host or URL;
        *   a permission or approval word (`sudo`, `chmod`, "allow", "approve", `--force`, `--yes`);
        *   a term the redactor's secret patterns match.

        A rule that names any of these waits for the person. The check is code, not a model call;
    *   its scope is a repository, or the person when its evidence spans at least two repositories. No team scope exists in 1.0.
*   **The manifests** are `package.json`'s scripts, `justfile`, `Makefile`, `Cargo.toml`, `pyproject.toml` and compose files (`compose.yaml`, `docker-compose.yml`), which make `docker compose` a known command. The fact gate and upkeep use the same list.
*   **Otherwise it waits.** Waiting lessons are listed in the digest, and the in-session question stays as today: the start block asks about one pending lesson, and the agent may record the person's answer ([person-only commands](#security-and-privacy)).
*   **The switch is today's `auto_keep` key,** on by default from this stage. `lessons::auto_keep` changes to take a scope instead of a `&Workspace`, so person rules can be kept on a machine with no workspace.
*   **Every lesson kept without a person:**
    *   is written with `kept.by = "auto"` on the lesson (`lessons::Keeper::Auto` already exists), with its confirming receipt;
    *   is listed in the next digest with `cyber lessons undo <id>`, the existing revert path (`lessons::undo`);
    *   never expires for lack of use. A rule that works prevents the very correction that would show it in use, so an "unused" test would retire the rules that work best. A rule leaves start blocks by undo, by a supersede the person applies, or when upkeep finds it stale.
*   **The brake.** When at least 5 automatic keeps were made in the last 30 days and more than 20% of them were reverted, automatic keeping turns off: `auto_keep` is set to `false`, `state/brake.json` records why, and the digest says so. `cyber lessons auto on`, a person-only command, turns it back on.
*   **The digest moves into the CLI and the start block.** Today it exists only as a model for Cyber.app's morning screen (`cyber-view/src/night/morning.rs`). With the app replaced:
    *   **`cyber digest`** prints it in text and JSON. Each line appears once the stage behind it has landed.
    *   **In the start block.** The first top-level, non-automated session of each local day on the machine gets a summary of at most three lines: what was kept or retired overnight, pointing to `cyber digest` for the undo commands; what waits for the person; and a health line (coverage, backup age) only when one is off. An agent can then tell the person ("cyber kept 2 rules overnight; say undo to drop one") and run `cyber lessons undo <id>` for them.
    *   **What "since the last one" means.** `state/digest.json` records when the person last ran `cyber digest` or opened the app's Home. The daily summary does not move it.
*   **What gets measured.** `cyber stats lessons` reports kept by the person, kept automatically, reverted after an automatic keep, waiting, and retired with each reason.

### Install and the first ten minutes (`first-run.md`)

*In 1.x ([decision 15](#revision-record)).*

Today the first learned rule arrives a day after install, after at least one night and four decisions, and the hooks cover one project. This part brings the first kept rule into the first ten minutes, from the history already on the machine.

**In 1.0:** `cyber_core::onboard` and its steps, the no-model summary, `cyber` with no arguments, and drafting and keeping (plan items 5.1 to 5.4), with the app's Welcome as the second face. **In 1.x:** the plugin skills' face, the timed `first-run` CI job, the Homebrew tap, the recording and quick start, and `npx`.

**One command after install: `cyber`.** The installer's last line says so. The same flow runs in the Claude Code and Codex plugins (`/cyber:setup`, `$cyber`) and in the desktop app's welcome screens. All three drive one implementation, `cyber_core::onboard`, a resumable state machine with no terminal or window code of its own. It keeps its step in `onboard-state.json`.

| Step | What the person sees | Time | Leaves the machine |
|---|---|---|---|
| 1. Install | The version, the checked sha256, the path, then "run `cyber`" | about 5 s | The download only |
| 2. Detect | A table of agents, profiles, sessions and date span, and where the index will live | under 1 s | Nothing |
| 3. Index | One progress bar with a running count of sessions and corrections. Then the first result, with no model: "You corrected your agents 212 times in 30 days. The three you repeated most:", each quoted with its date | 10–60 s | Nothing |
| 4. Draft | Asks first: "Draft rules from these with your own `claude -p`? About N calls; the redacted turns go to your model provider and nowhere else." Each draft streams in with the reviewer's verdict, rejections and their reasons included | 30–90 s | Redacted turns, to the person's own provider, after a yes |
| 5. Keep | Each rule with its evidence: keep, edit or dismiss. In the first run the person always chooses; automatic keeping starts after it. In `/cyber:setup` and `$cyber`, the agent shows each draft and records the person's answer, as it does for an ask | the person's pace | Nothing |
| 6. Deliver | "Install hooks for Claude Code (5 profiles) and Codex?", with the files it will write. Then the exact start block the next session will get | under 5 s | Nothing |
| 7. Schedule | "Run every night at 03:30?", then one line on how to undo (`cyber lessons undo`) and how to remove cyber (`cyber uninstall`) | under 5 s | Nothing |

*   **Prompts:** arrow-key choices in the style of `gh auth login`, a `--yes` mode, and a plain fallback when the output is not a terminal. No animation delays output. Interrupted at any step, `cyber` resumes there.
*   **On a machine already set up,** `cyber` with no arguments prints the digest.
*   **`cyber setup`** stays as another name for this flow. With no `--agent` it installs every agent's hooks; `--agent <name>` installs that agent's only (for `claude-code`, in every profile), and the plugin skills keep using it. `cyber init` is no longer needed before it.
*   **No model on the machine:** the flow stops after step 3, says which model CLIs it looked for, and how to add one.
*   **No notes folder needed.** Rules, facts and open work live in `$CYBER_HOME` by repository, so `cyber init` and a notes folder become optional. The quick start becomes two lines: install, then `cyber`.
*   **Kept off the first run:** the backup and the recovery key. The digest offers them once the first rules are kept, and no backup runs until the person sets one up.
*   **What the person is told:** rules are drafted and checked by models, not guaranteed; redaction is pattern matching; step 4 is the only point where content leaves the machine.

**Amended 2026-12-12, for the app's [Welcome](desktop.md#welcome).** Four `onboard` inputs and outputs, the same in every face:

*   **The included set.** Detect starts reading as soon as it lists the agents, newest sessions first, each agent into its own scratch part under the home, redacted on ingest. Confirming Detect commits the included agents' parts to the index, deletes the rest, and goes on reading the included agents straight into the index; the excluded agents' folders and profiles go to `exclude_roots` in `config.toml`, so the nightly read leaves them out too. Leaving Detect without confirming stops the read and deletes every scratch part, and the next run deletes any a crash left behind, once it holds the ingest lock. In the terminal, Detect is a checklist with every agent ticked; `--yes` keeps them all.
*   **Index events.** Index reports a running count, each repeated correction as it is first found and as its count changes, the 30-day result (the total and the three repeated most) once the last 30 days are read, and the end of the read. Reading newest first makes the 30-day result final early; Draft waits for the end. The terminal prints the running count and the 30-day result, as the table above says.
*   **Deliver takes a list of agents,** installs each one's hooks in its profiles that Detect kept (never in an excluded one), and records the other agents as declined in `onboard-state.json`. Hooks coverage counts only the agents not declined. In the terminal, Deliver is a checklist; `--yes` ticks every agent.
*   **A recorded skip.** Leaving before Index writes `skipped` and the step reached to `onboard-state.json`: no index, no config, no hooks. An engine Install placed, and its `bin-path`, stay. `cyber` with no arguments on a skipped home offers to resume.
*   **A start-block preview.** `onboard` renders the start block a set of kept rules would give the next session, for Keep's preview in the app and its last line in the terminal.
*   **`cyber onboard`, the face the app drives.** The app writes nothing itself; it runs each step as a CLI child, as it runs every long job ([desktop.md](desktop.md#long-jobs)), reading one JSON object per line on stdout and, where a step takes a choice while it runs, writing one per line on stdin. `cyber onboard status` and `detect` read; `read` streams the scratch read and Index's events and takes `{"confirm": [folders]}` or `{"abandon": true}`; `draft --calls <n>` refuses unless `n` matches the estimate `draft --estimate` printed, streams each draft and verdict, and stops on `{"stop": true}`; `keep <id> --keep`, `--edit <title> <rule>` or `--dismiss` decide one rule; `deliver --agent <name>`, repeated, or `--none`; `schedule --at <HH:MM>` or `--skip`; `preview`; and `skip`. Each prints a final `{"event": "end", …}` or `{"event": "error", "message": …}` and exits 0 only on success. `cyber` with no arguments runs the same steps as prompts.

**Install channels.** Today: `install.sh` (macOS and Linux, sha256-checked, no `sudo`), the Claude Code and Codex plugin marketplaces, `cargo install --git`, a Homebrew formula with no tap, and the OpenCode and dsh plugins. 1.0 adds two:

1.  **An official Homebrew tap** (`brew install vanitascaesar1/tap/cyber`, and the app as a cask). The release already writes `cyber.rb`; the tap is a repository and a CI step.
2.  **An `npx` package** that installs the right release binary for the platform, so it works where every Claude Code and Codex user already has Node.

The others considered (crates.io with `cargo binstall`, a short install URL, MCP registry listings, Nix and mise) are under [Future Improvements](#future-improvements).

**What people see before they install.** The README's hero and half of "See it in action" are screenshots of today's app, and the site has a live replica of it. Before either goes, they are replaced: a short terminal recording of the flow above, the share card, and screens of the new app rendered headless from the synthetic home.

### Removing what nobody uses (`cuts.md`)

*   **Remove:**
    *   `crates/cyber-feed` (about 33 100 lines) and `fixtures/feed/`, a community site that was never deployed;
    *   the `cyber view` command;
    *   the site's app replica (`docs/site/demo*`, and the `site-marks` CI job's render check of it) and the app screenshots, once the first run's recording replaces them.
*   **Today's GPUI app, removed here** ([decision 2](#revision-record), replacing "removed with the new app"): its code in `app/`, its CI workflows and release jobs, `cyber app`, `install.sh --app`'s download, and the `cyber-view` modules only it used. Done (#193 and the cuts after it). Between the cuts and 1.0 there is no app to install.
*   **`cyber view` and the site's replica wait for 1.x,** because the recording that replaces them is part of the first run's 1.x half.
*   **Keep:** `cyber app install`, `cyber_core::app_install` and `install.sh --app`, which install the new app (`cyber app install` downloads with the system `curl`, as `install.sh` does); `cyber-view`'s view models that `brief`, `fleet`, `start` and the new app read, under its current name; `crates/cyber-theme`, which pack validation and the registry site depend on.
*   **Move `app/scripts/demo-home.sh` to `scripts/demo-home.sh`.** Tests, `scripts/first-run-check.sh`, the fixtures, `CONTRIBUTING.md` and `AGENTS.md` use it as the synthetic home.
*   **The desktop theme format** (`theme.json` and `desktop_theme_format` in pack manifests) serves only Cyber.app. Removing it changes the pack format, so 1.0 leaves it in place, unused, and a later pack-format design removes it.
*   **Keep packs working.** Keep `cyber add` and `cyber packs`, and accept no new pack features. Keep the registry's static site and its reviews as they are.
*   **Update every document that would describe a removed part as present.** `cuts.md` lists each file.

### Backup and restore (`backup.md`)

**In 1.x** ([decision 7](#revision-record)), after the home merge. Until then, the home merge's snapshot is the only copy cyber makes of a home.

*   **What a snapshot holds.** `cyber backup` writes a snapshot to a restic-format repository in a folder or a bucket the person owns:
    *   each agent's transcript roots, as files. Sessions that share one database file (OpenCode) are first exported one file per session, as their adapter reads them;
    *   a copy of `index.sqlite`, so sessions whose transcript is gone survive. It is made with `VACUUM INTO` a temporary file, after an FTS5 `optimize` and a WAL checkpoint (`TRUNCATE`), so it holds no free page with deleted text. cyber first checks that the disk has the index's size free, plus a tenth;
    *   the per-person files, `config.toml` and `accepted/` ([Where things live](#where-things-live));
    *   each workspace's per-person `.cyber/` files.

    It doesn't include caches. Each machine backs up as its own host in the repository.
*   **One program opens the repository: `cyber-sync`.** It is a separate binary, which `cyber` spawns for `backup`, `restore`, `check`, `forget`'s rewrite and `backup rekey`. It links `rustic_core` and the bucket backends; `cyber` and `app/` don't link it, so `crates/cyber/tests/network_crates.rs`, which walks every dependency of those programs, never reaches its network crates. It ships beside `cyber` in the release archives, `install.sh`, the Homebrew formula, the `npx` package and the app bundle. If `rustic_core` fails the checks in [Open Questions](#open-questions), `cyber-sync` runs the `restic` binary instead, and a test checks that nothing but `cyber-sync` spawns `restic`. Either way the repository is readable with plain `restic`, without cyber.
*   **When.** Nightly, after the passes, once the person has set the backup up; the digest offers that after the first rules are kept. Snapshots are kept by age: daily for 14 days, weekly for 8 weeks, monthly for 12 months, by default.
*   **The recovery key is the repository's password.** Generated when the backup is set up and shown once as 12 BIP39 words ([Terms](#terms)). It is kept in the OS keychain through `keyring`: the macOS Keychain, or on Linux the Secret Service through `keyring`'s synchronous D-Bus backend, with no async runtime. Where there is no keychain, as on a headless Linux box, nightly backups are skipped with a digest line, and `cyber backup` asks for the key when run by hand.
*   **A bucket's access keys** are kept in the keychain beside the recovery key, never in `config.toml`, so they are in no snapshot. Restore needs the repository's location, the recovery key and, for a bucket, its access keys.
*   **Setting up or changing the backup is person-only.** An agent that could point the backup at a bucket it controls could send every transcript there ([person-only commands](#security-and-privacy)).
*   **`cyber forget <session>…`:**
    1.  Record a keyed hash of each session id in `forgotten.json`: HMAC-SHA-256 with a random key kept in the same file, so the file holds no id. Ingest never reads those sessions again, and the backup excludes their transcripts from then on.
    2.  Delete the session's index and rollup rows with SQLite's `secure_delete` on, then merge the FTS5 tables (`optimize`) and truncate the WAL, so the deleted text is on no page.
    3.  Delete what cyber derived from it. `backup.md` keeps the complete list as a table, and a test fails when a store that holds session ids or quotes has no row in it. As of this design the list is:
        *   lesson evidence that quotes it, and its members in `groups.json`;
        *   memory items' evidence and history entries that name it;
        *   its declared session records, and the proposals and reports in `.cyber/` that quote it;
        *   receipts that quote it, rewritten without the quote;
        *   its claims in `hook-state/`, its rows in `usage.sqlite`, the `model-runs/` that carried its turns, and the `snapshots/agent-files/` entries of proposals drawn from it;
        *   its lines in every file under `logs/`, `injections.jsonl` included.

        A lesson or item left with no evidence is retired with the reason `forgotten`. One left with other evidence loses the quote; if it was kept automatically and now falls below its gate's session floor, it is retired too. Notes and proposals already committed to git are out of reach, and the report names them.
    4.  Rewrite every host's snapshots without the session's transcript files and without `index.sqlite`; take a new snapshot, whose index copy is made after step 3; then prune. From then on only the newest snapshot holds an index; restoring an older one gives its transcripts, which ingest reads again. Removing paths is all this needs, so the `restic` fallback can do it too (`restic rewrite`).
    5.  Stop other hosts from backing it up again. `forgotten.json` is in the new snapshot, and each host's nightly backup first reads the newest one from any host and excludes the sessions it lists, using that file's key. Another machine's own home is out of reach: the report says to run `forget` there too.
    6.  Report: what was removed; what was not (the agent's own transcript, unless `--delete-transcript` was given and confirmed; notes already committed to git, which cyber never rewrites; copies outside cyber).

    Prune needs the repository's exclusive lock. If another host's backup holds it, `forget` retries for 10 minutes, then leaves the prune for the next night and says so. An interrupted rewrite or prune resumes with `cyber forget --resume`; both are safe to run again.
*   **`cyber restore`:**
    *   It asks for the repository's location and the recovery key, lists the hosts with their newest snapshots, and restores the newest snapshot of any host unless the person picks another. It restores into a clean `$CYBER_HOME`.
    *   Transcripts go under `$CYBER_HOME/restored/<host>/`, which ingest reads as an extra root. Their ingest state is restored with them, so ingest doesn't read them again, and sessions are matched to index rows by agent and session id, never by path.
    *   Repositories keyed by path, and workspace paths that don't exist here, are listed; `--map <old>=<new>` moves them. `accepted/` is restored only with `--retire-old-host`.
    *   Then it installs hooks for the agents found and runs `cyber check`.
*   **`cyber check`:** the repository's own check (`check --read-data-subset`), plus that the newest snapshot holds an index copy that opens and every file in [Where things live](#where-things-live) that should be there. `--read-data` reads every pack.
*   **The restore drill.** A CI job builds a synthetic memory with `cyber-bench`, backs it up to a folder, deletes some transcripts, restores onto a clean `$CYBER_HOME`, and compares the restored start blocks, search results (deleted sessions included) and `cyber check` output against the original. A second run checks that a forgotten session is in no restored file, and a third forgets a session on one host and then backs up from a second.
*   **The network.** Backup to a folder is file I/O; to a bucket, `cyber-sync` reaches the network, and it is the only program that does. The engine stays offline (invariant 6).

### Speed (`incremental.md`)

**The budgets in CI are 1.x** ([decision 7](#revision-record)). The rules cache ([rules-cache.md](rules-cache.md)), the compiled start block's first step, comes with the lesson gates' group A in 1.x, because the digest's daily summary and the ask read it.

*   **Baseline first.** `incremental.md` measures 0.8.6 on a named machine: the hook's p99, the nightly pass, ingest per GB and peak memory. It records a profile (`samply`) of each.
*   **Budgets.** The list under [Performance and footprint](#performance-and-footprint), set from the baseline. CI runs the synthetic benchmark (`cyber-bench`) and fails on a regression beyond a set margin.
*   **Changes only where a profile points.** Reading the code found passes that re-read the whole history or a 30-day window on every run: `lessons::scan_with` (through `index.user_turns_since`), dreaming's `index.last_ordinals` and `sessions_between`, `incidents::rebuild`, `stats repeats` and `session_meta::origins`. For each pass the profile shows over its budget, `incremental.md` adds a watermark and the summary it needs. Index format 3 (a `seq` counter on `sessions`, and indexes on `seq` and `last_turn`), which watermarks need because `turns.rowid` changes on re-ingest, goes in only if one of them does.
*   **The hook path is already off the index.** `context::compile` ignores its index argument, and no hook opens `index.sqlite`. A start-block cache (`cache/start/<scope>.txt`, holding the unranked block) and the SQLite PRAGMAs (`mmap_size`, `cache_size`, a nightly FTS5 `optimize`) go in only if the measurement shows they help.
*   **Every speed pull request** carries the profile of the path it changes and the before and after numbers.

### The memory itself (`memory.md`)

**In 1.x** ([decision 7](#revision-record)). 1.0's memory is rules, notes and the chips the person writes.

The parts above decide how memory reaches sessions, how it is kept without waiting, and how it survives. This part decides what the memory is, how it is made, how it is kept true and how it is found.

**What cyber remembers today:**
*   **Two kinds:** notes in workspaces (`policy`, `decision`, `log`, `evidence`, `topic`) and rules (lessons mined from corrections).
*   **Made two ways:** dreaming edits the notes a session touched, and the lessons pass turns repeated corrections into rules.
*   **Kept true by a lint:** frontmatter, dangling links, `review_after` (`notes::LintFinding`).
*   **Found two ways:** BM25F over notes picks at most 5 for the start block (`context/rank.rs`), and FTS5 over turns answers `cyber recall`. Only the delivery of rules is measured (`cyber stats repeats`).
*   **The agents' own memory is read, never written.** [remember.md](remember.md) states it as a non-goal: "cyber reads them … and never writes them".

**What changes, and the one reversal.** 1.0 adds facts, decisions and open work, and proposals for the agents' own memory files. A proposal that the person applies is the first time cyber writes such a file. This reverses `remember.md`'s non-goal for that one path, on purpose: the files are split and unmaintained (Problem 7), and only cyber sees every agent's. cyber still never writes one by itself.

**When it starts.** After the repeats audit (Stage 2) and the lesson gates. The audit's miss breakdown picks which kind ships first; it does not decide whether this part ships.

#### Memory items

| Kind | What it says | Evidence it needs | Example |
|---|---|---|---|
| **Rule** | How to act | A turn the person typed ([the gates](#lessons-without-a-person-lesson-gatesmd)) | "Use pnpm in this repository, never npm" |
| **Fact** | How things are | A tool result that shows it (a command that exited 0 after others failed, a file that was read), and a code check that it still holds | "The integration tests need `docker compose up db` first" |
| **Decision** | What was chosen, and why | A turn the person typed that states it, or a `decision` note | "Payments stay on Stripe; Adyen was turned down over fees" |
| **Open work** | What was left unfinished | The session's own state: a failing check, edits not committed, a branch not merged, a declared handoff | "Migration 0042 written, not run; `orders` tests failing" |

*   **Rules stay lessons,** in `lessons/`, as today.
*   **A decision is always an item,** in `memory/decision/`. The memory pass never writes one into a note, so the start block's notes part can't carry it. A person who wants it in a `decision` note writes it there, and dreaming treats that note as any other.
*   **Facts, decisions and open work are new,** in `memory/<kind>/<id>.json` (`cyber-memory/1`). They have a folder of their own so that a 0.8 reader never takes a fact for a rule. They reuse the lessons machinery rather than copy it: groups, the reviewer, receipts and undo.
*   **Every item has one scope.** A fact always has a repository's, so a planted fact can't reach every session. A decision or open work has a repository's, or the person's when its session ran outside any repository.

#### Gates by kind

Each kind is kept without a person only under its own gate. Anything else waits, and is listed in the digest.

| Kind | Kept without a person when | Review |
|---|---|---|
| **Rule** | [The lesson gates](#lessons-without-a-person-lesson-gatesmd) | Fresh-context reviewer, receipt |
| **Fact** | Seen in at least 2 sessions whose evidence differs (not the same text read from the same file); every piece of evidence is the person's own turn, the output of a command the agent ran in the repository that exited 0, or a file tracked in the repository, and never the output of a web-fetch or MCP tool, `curl`, `wget`, or a file outside the repository (`memory.md` lists the tools by name and argv); a code check passes now ([Upkeep](#upkeep)); it names no URL and no command outside the repository's [manifests](#lessons-without-a-person-lesson-gatesmd); it is not phrased as an instruction ("always", "never", "you must") | Fresh-context reviewer, receipt |
| **Decision** | The person's own turn states it, under the same quote rule as rules. One session is enough, because a decision is stated once. The rules' default-deny check applies | Fresh-context reviewer, receipt |
| **Open work** | Built in code from the session's state, with no model. It carries no claim beyond "this was left open" | None; it is a record of state, not a judgment |
| **A merge of duplicates, or a resolved contradiction** | Never: proposed in the digest, applied by the person | Fresh-context reviewer, receipt |

Facts are shown to agents as data under "Known about this repository", never as instructions, because their evidence is tool output an attacker can write. For the same reason, a fact leads to a proposal for an agent memory file only after the person has kept it.

#### How items are made

A **memory pass** runs nightly after the lessons pass, over the sessions since its own watermark.

1.  **Candidates, in code.** From the rollup and the index, with no model:
    *   a command that failed and then passed after a change (a fact);
    *   a person's turn with a decision cue such as "let's go with", "we decided" or "because" (a decision);
    *   a session that ended with a failing check, uncommitted edits, an unmerged branch or a declared handoff (open work).
2.  **Draft.** One batched model call per repository turns fact and decision candidates into one-line items, each naming its evidence turns. All transcript text is marked untrusted, as in dreaming (`dream/prompt.rs`).
3.  **Validate, in code.** The evidence turns exist, and every quote occurs in them. A fact names the command or file it comes from. The checks of its gate pass.
4.  **Review.** A fresh-context reviewer, with a persona that ships inside cyber, sees only the item and its evidence, and confirms or rejects it.
5.  **Keep** under [its gate](#gates-by-kind).

**Open work** is built in code from the rollup and declared handoffs: the branch, the failing check's name, the files edited, the handoff's text. It is delivered until a later session in the repository closes it (the branch merges, the check passes), or until 14 days after its last evidence session. It is the only kind that expires.

**One agent's memory reaches the others.** An item comes only from session evidence, and once kept it reaches every agent and profile. Lines from agent memory files the person set to `read` or `propose` are context: the memory pass compares candidates with them, and upkeep checks them, but a line never becomes an item by itself. The files are never copied into each other.

**Budget.** The memory pass and upkeep make at most `memory.max_calls_per_night` model calls (20 by default), on the person's own model CLI. Repositories are taken by their most recent session first, and facts before decisions; what the budget doesn't reach waits for the next night. The first run over an existing history is a backfill: `cyber memory backfill` shows its estimate first and takes `--max-calls`, as `remember.md`'s backfill does.

#### Upkeep

`cyber memory upkeep` runs nightly after the memory pass. It looks at items, notes and the agents' memory files the person turned proposals on for.

*   **Duplicates.** The pre-filter from `lessons/groups.rs` (term and trigram scores), then one batched model call, as the lessons pass groups corrections. A merge is proposed: the oldest item would keep all the evidence.
*   **Contradictions.** Two items on one subject that disagree ("tests: `make test`" and "tests: `just test`"). The reviewer names the one the newer evidence supports, and the change is proposed. When the reviewer can't tell, the digest asks the person.
*   **Staleness, checked in code.** Every path, script and command named in a backticked span of an item, a rule or a note is checked, and nothing is run. The check reads the repository's default branch as git has it (`git ls-tree`), in the checkout of that repository the rollup saw used most recently on this machine:
    *   the path exists;
    *   the script exists in a [manifest](#lessons-without-a-person-lesson-gatesmd);
    *   a bare command is a manifest's script, or a binary on the person's login `PATH`. `cyber setup` records that `PATH` in `config.toml` (`memory.check_path`), because a scheduler's own `PATH` is minimal.

    An item that fails on two nights running is marked `stale` and left out of start blocks. It retires 14 days later unless a session confirms it again. An item whose repository is not checked out on this machine gets the `unverifiable` flag, which is not stale: it stays delivered.
*   **No expiry by age** for rules, facts or decisions: a stale check, a supersede or an undo retires them. Open work expires as above.
*   **Every change is undoable.** Each change to an item records its reason in the item's history, and `cyber memory undo <id>` reverses it.
*   **Notes.** Upkeep never changes a note itself. A stale line in a note, or a duplicate across notes, becomes a dreaming proposal, reviewed with a receipt and applied through `notes::apply` as today; a merge or a contradiction fix in a note waits for the person, as for items.

#### The agents' own memory files

cyber keeps them in order through proposals: a duplicate line, a line that contradicts an item the person kept, a line naming a path or script that no longer exists, or an index entry (Claude Code's `MEMORY.md`) that points at a missing file.

**The sources in 1.0**, each a source id in `cyber memory sources`:
*   each Claude Code profile's own `CLAUDE.md`, and Codex's user-level `AGENTS.md`;
*   the `CLAUDE.md`, `AGENTS.md` and `GEMINI.md` at the root of each repository the person works in. They are shared through git, so an applied proposal is a change the person reviews and commits;
*   Claude Code's auto-memory files, of every type;
*   Codex's memories, read only.

| File | Examples | What cyber may do |
|---|---|---|
| **Written by the person** | `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`, Cursor rules | Propose. Only the person applies. |
| **Written by an agent** | Claude Code's auto-memory | Propose. Only the person applies. |
| **Written by an agent, format undocumented** | Codex's memories | Read only. Their format isn't documented and has already changed once (`memories` and `memories_v2`). |
| **Permissions and settings** | Codex `rules/*.rules`, `settings.json`, `hooks.json` | Never touched by the memory pass. Written only by the paths invariant 7 lists ([Security and privacy](#security-and-privacy)). |

*   **Opt-in per source.** `cyber memory sources` takes over from `cyber lessons sources`. Each source is `off`, `read` (its lines are context and candidates) or `propose` (it also gets proposals). Today's `on` becomes `read`; `off` and `not asked` become `off`. Codex's memories have no `propose` level. Only the person can choose `propose` ([person-only commands](#security-and-privacy)).
*   **Applying a proposal.** `cyber memory apply <id>` in a terminal, or the app's Apply button. An agent can't: `memory apply` has no agent path ([person-only commands](#security-and-privacy)). `agent_files::apply` is the only code that writes an agent's memory file (invariant 7). It:
    *   takes a value only the person's own apply can produce;
    *   refuses when the file's hash has changed since the proposal read it, and checks the hash again just before it writes;
    *   writes a snapshot to `snapshots/agent-files/` first;
    *   resolves a symbolic link and writes its target, so `CLAUDE.md -> AGENTS.md` stays a link, and refuses a file with more than one hard link;
    *   changes only the lines the proposal names, and writes by atomic rename.

#### Finding memory

*   **The start block, in order, each part within its own budget under `[context]`, all counting toward `budget_bytes`:**

    | Part | What | Budget |
    |---|---|---|
    | 1 | Rules for the scope (repository or workspace, then person) | `rules_budget_bytes`, as today |
    | 2 | The pending-lesson ask, at most one, as today | inside part 1's budget |
    | 3 | The daily summary, in the first top-level session of each local day ([the digest](#lessons-without-a-person-lesson-gatesmd)) | at most 3 lines and 400 bytes |
    | 4 | Proposals waiting for the person: a count, and `cyber digest` to see them | 1 line |
    | 5 | "Known about this repository": facts | `facts_budget_bytes` (1 500 to start) |
    | 6 | "Open work": at most 3 items | `open_budget_bytes` (800 to start) |
    | 7 | Notes of the bound workspace, as today | the rest of `budget_bytes` |

    *   **Overflow.** Parts 1–4 are never cut. When what is left of `budget_bytes` is too small for the rest, notes are cut first, then open work, then facts, each by rank, and the hook log records what was cut. Required notes still fail the compile, as today.
    *   **Outside any repository** the block holds parts 1–4 and the person's open work.
    *   **Ranking.** Within a part, items are ranked by how many sessions confirmed them. Stale and superseded items are left out.
    *   **Decisions are not in the start block.** The prompt hook adds a decision when its text and the prompt share terms above the topic hook's threshold ([remember.md](remember.md)), at most one per prompt; search finds them too.
*   **On demand:**
    *   `cyber memory show [--repo <remote>]` prints everything known in a scope, and MCP gains `cyber_memory`;
    *   `cyber recall` and MCP search return items and notes first, labelled, then turns.
*   **Misses, measured:**
    *   `cyber stats repeats` breaks down repeated rules as not learned, pending, learned and not delivered, or delivered and ignored. The same breakdown covers facts: a correction that matches a kept fact (through the same groups) is a miss of that fact.
    *   Every `recall` and MCP search that finds nothing appends its redacted query to `logs/searches.jsonl`, so empty searches can be seen.
*   **When vector search comes in.** Goal 11 labels 100 misses. If more than 25% of the "existed, not delivered" misses share no word stem with the prompt or query that should have found them, keyword search is the bottleneck, and a design for embeddings follows. Otherwise it stays out.

### The desktop app (`desktop.md`)

Agents use the CLI, the hooks and MCP. People need a place to set cyber up, see that it works, change what it does and find something. Today's app (GPUI, about 60 500 lines, macOS only) is built around screens 1.0 drops, so it is replaced by a smaller app built for those jobs.

*   **Built on [Rune](https://github.com/anomalyco/rune),** a native, GPU-rendered Rust UI framework (MIT) for macOS, Linux and Windows:
    *   **It is Rust,** so the app calls `cyber-core` and `cyber-view` directly instead of parsing CLI output.
    *   **Every screen can render headless** to a PNG and an element tree, so CI and agents check screens without a person (AGENTS.md asks for the app to be checked by running it).
    *   **It ships components** the app needs (lists, tables, segmented controls, dialogs, a diff view).
*   **Where it lives:** `app/`, its own Cargo workspace, as today. Rune needs `[patch.crates-io]` entries at the workspace root, and a separate workspace keeps them, and Rune's dependency tree, out of the engine's lockfile.
*   **Its screens**, as `desktop.md` draws them, with the release each ships in ([decision 6](#revision-record)):

    | Screen | What it does | Release |
    |---|---|---|
    | **Welcome** | The first-run flow, step by step, in a window. Same code (`cyber_core::onboard`), same consent, same results as the CLI | 1.x, with the first run |
    | **Home** | A dashboard: the share of sessions that got their memory, what needs the person, the week's changes, the Scorecard by chip once its window is open, and hook health. Repeats avoided, backup health and the auto-keep switch come with their stages | 1.0 |
    | **Memory** | Everything cyber remembers, filtered by kind, scope and state. An item opens with its evidence, where it was delivered, its history and undo. Waiting items are decided here. Rules first; facts, decisions, open work and proposals with their stages | 1.x |
    | **Loadout** | The person's chips: a socket board, the editor, each chip's size against each agent's limit, and the skills each chip expects | 1.0 |
    | **Search** | One search over rules, notes and past sessions from anywhere (⌘K), as `cyber recall`, each session with its chip | 1.0 |
    | **Settings** | Agents and their hooks, the model command, the schedule, chips (the folder, the default chips, whether the holdout is on); in 1.x also memory sources, automatic keeping, the nightly call budget and backup | 1.0 |
    | **Activity** | The digest, day by day: what was kept, reverted, marked stale or retired, what each pass rejected and why, each change with its undo | 1.x |
    | **The menu-bar item** | Whether cyber is healthy, 14 days of coverage and the week's counts | 1.x |

*   **The app carries the CLI (1.x, with notarisation).** The bundle includes the `cyber` binary, and `cyber-sync` once backup lands in 1.x. On first launch it copies them to `~/.local/bin`, or uses a same-or-newer engine already installed, so one download sets up both and hooks never name the bundle.
*   **One engine version writes a home (1.x, with the bundled CLI).** `format.json` in `$CYBER_HOME` records the home's format and the engine version that last upgraded it. Every binary reads it at start, hooks included:
    *   a CLI from another channel (Homebrew, `install.sh`) that finds a newer format says "this home was upgraded by cyber <version>; upgrade this CLI" and writes nothing, as 0.8 already does for an unknown index version;
    *   a hook that finds a newer format prints nothing and logs `engine-too-old`, which `doctor --coverage` shows as a miss reason.

    Hooks name one stable link ([Delivery and coverage](#delivery-and-coverage-coveragemd)), so the newest engine installed is the one that runs them.
*   **The app is the person, not an agent.** It may do what only the person may (save a chip; in 1.x, turn `propose` on, apply a proposal, turn automatic keeping on). Each person-only action takes a confirmation sheet whose confirm button is not the default; that click builds the same proof of the person that the CLI's terminal check builds, and only that proof reaches `agent_files::apply` or the other person-only functions. The app refuses person-only actions when it was started with an agent marker in its environment or in headless mode, and registers no URL scheme. The residual risk is a process with macOS Accessibility permission clicking the sheet, as a pseudo-terminal is for the CLI. It changes nothing through a path of its own: every write goes through the same `cyber-core` function the CLI calls, and a test checks that the app's crate has no other writer. `desktop.md` lists every write and its CLI command.
*   **Design:** `desktop.md` has the screens and mockups: a dark graphite look with tiles in a grid, one accent colour, colours that start from `brand/tokens.json` and are written back to it, one motion tone with reduced motion respected, and the platform behaviours people already know (Escape closes, ⌘K searches, undo for what can be undone, and a confirmation only for person-only actions).
*   **Checked headless:** every screen, light and dark, is rendered from the synthetic home (`scripts/demo-home.sh`) in CI, with assertions on its element tree and the PNGs kept as review artifacts.
*   **Today's app is already gone,** removed in the cuts with the `cyber-view` modules only it used ([decision 2](#revision-record)). `cyber-view`'s no-write rule stays.
*   **Shipped:**
    *   **macOS, in 1.0:** a zip of the app attached to the release by the `app` job in `release.yml`. It is signed with the project's Developer ID if that certificate is in the job's protected environment by the tag ([decision 11](#revision-record)), and unsigned otherwise. Either way it is not notarised, so Gatekeeper refuses the first open, and the person allows it once in System Settings; `README.md` and the release notes say so. It can also be built from `app/`.
    *   **macOS, in 1.x:** signed with a Developer ID, hardened runtime, notarised and stapled, by the same job and `app-release-check.yml`; `install.sh --app`, `cyber app install` and a Homebrew cask install it.
    *   **Linux:** not in 1.0. The CLI covers Linux.
    *   **Updates (1.x):** through the Homebrew cask, or `cyber app install`, which downloads with the system `curl`, checks the release's signature, replaces the bundle atomically, and keeps the old one if the new one fails to start. In 1.0, the person downloads the next zip.
*   **Rune is pre-release.** Its risks are under [Risks and Mitigations](#risks-and-mitigations).

### Chips, the Loadout and the Scorecard (`chips.md`, `scorecard.md`)

Together, the parts that give each session the right instructions for its work ([decision 4](#revision-record)).

*   **Chips** ([chips.md](chips.md)). The person's instruction file becomes a short base, ending with a chip menu, plus one Markdown file per kind of work in the chips folder. A session holds at most one chip: named on the first line of its first prompt, asked for by the agent through `cyber_chip`, or restored after compaction or resume. The folder is the switch. Chips are the person's own text: cyber never writes the base, and writes a chip only when the person saves it in the Loadout or with a person-only command ([desktop.md](desktop.md#loadout)).
*   **A default chip** ([scorecard.md](scorecard.md#the-default-chip), which amends chips.md). `chip_defaults` in `config.toml` sets a chip for a Claude Code profile, for Codex or for a project folder (`profile:<profile>=<chip>`, `project:<folder>=<chip>`); only the person can change it. A session whose first prompt names no chip gets its scope's default, at the first prompt only. `CYBER_CHIP=<chip>` in an agent's environment is one standing default for everything a launcher starts. No release shipped `CYBER_CHIP`, so it has no fallback ([rename.md](rename.md#environment-variables)).
*   **The Loadout** ([desktop.md](desktop.md#loadout)). The app's section where chips are written and edited, with each chip's size against each agent's limit and the skills it expects.
*   **The Scorecard** ([scorecard.md](scorecard.md)). While the person turns the holdout on (`scorecard_holdout`), each default pick on Claude Code or Codex is put, by a published hash of its session id, in one of two arms: the chip, or the base with a one-line note. A chip the person names is never withheld. Every eligible session with an arm is compared, typed in or not: corrections per session, counting at most 3 in one. Its rule is fixed before its window: chips stay only if chip sessions show at least 20% fewer corrections on that capped count; too few sessions means no verdict.
*   **Where they sit in the order.** In 1.0, because they need nothing from Stages 3 to 9. Off until the person creates the chips folder; the maintainer does that after chips' eval passes. The Scorecard's window opens after that, once every profile and Codex is on the base, the defaults are set, and a week has counted at least 86 eligible default picks, so its verdict is read after the tag, and its labelled sample uses Stage 2's checked tools. The holdout's arms run in the same weeks, so a 1.x change such as the home merge reaches both at once.

### The rename (`rename.md`)

The name is Cyber and every feature stays ([decisions 3 and 16](#revision-record)). [rename.md](rename.md) decides each name; here is the summary.

*   **One step** ([decision 17](#revision-record)). The binary, the crates, the home, the workspace's `.cyber/` folder and `cyber.toml`, the format tag `CYBER_V1`, the MCP key and `cyber_*` tools, the launchd labels and the plugins' ids all say `cyber` at once.
*   **The home** is `$CYBER_HOME`, else `~/.cyber`. Nothing reads an older folder or variable.
*   **Nothing reads an older name,** in a transcript, a hook entry, a setting or a file. Settings written under an older name are written again by `cyber setup`.
*   **The repository** is renamed with the product, and every crate has `publish = false`.

### Formats and versions

*   **`CYBER_V1` is a format's version stamp** that every reader checks ([rename.md](rename.md#the-file-contract)).
*   **What stays `CYBER_V1`:** notes, receipts, proposals, lessons, declared session records, reports and the registry index. 1.0 adds fields to some of them (for example `kept.by = "auto"` on a lesson, and a repository key on a repository rule). Older readers ignore unknown fields today.
*   **Lesson statuses.** 1.0 adds one lesson status, `retired`, with a new `retired_reason` field (`source-file`, `forgotten` or `stale`). A superseded lesson stays `dismissed` with `superseded_by`, as today. Memory items (`cyber-memory/1`) have their own statuses: `pending`, `kept`, `stale` and `retired`, with `unverifiable` as a flag, not a status.
*   **New enum values are not additive.** The lesson status `retired` and the lesson scope `repository` are values 0.8's enums don't have, and a 0.8 reader that deserialises them fails today. So the release that carries Stage 1 makes `lessons::Status` and `lessons::Scope` keep a value they don't know as `Unknown(String)` and write it back unchanged; `kept_rules` and `closed()` skip it, so an unknown value is neither delivered nor reopened, and a save never overwrites it. A later stage that writes a new value requires that release or newer on the machine. A new field, such as `retired_reason`, needs nothing: older readers ignore unknown fields.
*   **New, each with its own version:**
    *   memory items (`cyber-memory/1`), in a folder of their own;
    *   the config's `[[workspaces]]`, which the old key maps onto;
    *   the hook log, `logs/hooks-<yyyy-mm>.jsonl`;
    *   `format.json`, the home's format and the engine version that wrote it (1.x);
    *   the chips folder, the chip state and the hook log's `chip`, `chip_via` and `arm` fields ([chips.md](chips.md#formats-this-touches), [scorecard.md](scorecard.md#formats-this-touches));
*   **The index format.** A session's resolved scope lives in an added table, `session_scopes`, which Stage 1 writes ([coverage.md](coverage.md)), so [One memory](#one-memory-one-memorymd) needs no new index format. Format 3 comes only if `incremental.md`'s `seq` counter is needed (1.x). A 0.8 binary refuses a format-3 index, as it does today for an unknown `user_version`. Format 3 is one-way: a rebuild under 0.8 would drop every session whose transcript is gone (`full_guard` refuses such a rebuild without `--drop-missing`). So the upgrade first takes a backup snapshot when a backup is set up, and otherwise copies `index.sqlite` beside itself; a downgrade restores that copy.
*   **The backup** is a restic repository. Its format is restic's, versioned by restic.
*   **New config keys** in `config.toml`, each defined by the child design named:

    | Key | Default | Child |
    |---|---|---|
    | `[[workspaces]]` with `path` and `remotes` | the old `workspace` key, as one entry | `one-memory.md` |
    | `chip_defaults` | empty | `scorecard.md` (amending `chips.md`) |
    | `scorecard_holdout` | off | `scorecard.md` |
    | `exclude_roots` (existing; now also excludes a profile) | empty | `coverage.md` |
    | `auto_keep` (existing) | `true` from Stage 4's group C (1.x) | `lesson-gates.md` |
    | `[context] facts_budget_bytes`, `open_budget_bytes` | 1 500, 800 | `memory.md` |
    | `[memory] pass`, `upkeep` | `true` | `memory.md` |
    | `[memory] max_calls_per_night` | 20 | `memory.md` |
    | `[memory] check_path` | the login `PATH` at setup | `memory.md` |
    | `[memory.sources]`, one per source id | `off` | `memory.md` |
    | `[backup] destination`, `keep_daily`, `keep_weekly`, `keep_monthly` | none; 14, 8, 12 | `backup.md` |

### Relation to the org brain

1.0 changes nothing in [org-contracts.md](org-contracts.md) or `contracts/org`. In [org-brain.md](org-brain.md) it changes one thing: the injection log that its `team` and `pointer` events go to (its Terms, `$CYBER_HOME/logs/injections.jsonl`) becomes the hook log, `logs/hooks-<yyyy-mm>.jsonl`, with the same fields and more. Stage 1 updates that line of `org-brain.md`. The 1.x hub design decides how a person's memory and a team's space meet, starting from `org-brain.md` as written. 1.0 keeps that cheap: every rule and item carries a `scope` a team value can extend (Goal 9).

--------------------------------------------------------------------------------

## Alternatives Considered

Each entry gives what the option offered, what it cost, and why it was not chosen.

### Scope and delivery

#### Scope by folder path, or by a marker file

*   **Pros:**
    *   No git needed.
    *   A marker file (`.cyber-scope`) lets a person group folders by hand.
*   **Cons:**
    *   The same repository has a different path on every machine and in every worktree, so a path-keyed rule would not survive a restore or reach a worktree.
    *   A marker file is one more file to add to every repository.
*   **Reason for rejection:** the git remote names the repository the same way everywhere. Paths remain the key only for a repository with no remote.

#### Keep scopes tied to workspaces

*   **Pros:**
    *   No new idea: today's lessons already have workspace scope.
*   **Cons:**
    *   A repository with no workspace could never get repository rules, so a person who skipped `cyber init` would get only person rules, and a rule like "use pnpm in this repository" would reach every repository.
*   **Reason for rejection:** a workspace is a place for notes. Rules, facts and open work belong to the repository, so they work without one.

#### Project-level hooks only, as today

*   **Pros:**
    *   Nothing changes in the person's user settings.
    *   A project opts in explicitly.
*   **Cons:**
    *   Every folder, worktree and profile without the file misses its memory, which is Problem 1.
*   **Reason for rejection:** the miss is the main problem 1.0 fixes. User-level hooks with a resolver give a folder outside any repository person rules only, so they add nothing where they don't apply.

#### A managed block of kept items in every agent's instruction file

*   **Pros:**
    *   Works for agents with no hook.
*   **Cons:**
    *   For agents with hooks, it repeats what the start hook gives.
    *   It means writing into files the person wrote.
*   **Reason for rejection:** Goal 1 targets 99% delivery through hooks. A block stays a future improvement for agents with no hook.

### What memory is

#### Make the agents' own memory files the store

*   **Pros:**
    *   Every agent already reads its own files; nothing new to deliver.
*   **Cons:**
    *   The lines carry no evidence and get no review.
    *   Each tool's format differs and changes (Codex has two memory formats on disk).
    *   Copying spreads one wrong line to every agent.
*   **Reason for rejection:** items carry evidence and reach every agent through the start block instead.

#### A knowledge graph (Zep's Graphiti, Cognee)

*   **Pros:**
    *   Relations between things can answer questions flat lines can't.
*   **Cons:**
    *   Extracting entities and relations costs a model call per session and adds a store to keep true.
*   **Reason for rejection:** no measured miss shows that relations are what agents lack. Items are flat, scoped lines with evidence.

#### Let a model rewrite memory freely while idle (Letta's sleep-time agents)

*   **Pros:**
    *   Memory is reorganised with no rules to write.
*   **Cons:**
    *   A free rewrite has no receipt, and no way to tell which change broke something.
*   **Reason for rejection:** upkeep changes one item at a time, with a reason, a fresh-context review for every model judgment, and undo.

#### Keep facts only when the person typed them, as rules are

*   **Pros:**
    *   A planted fact in tool output can never be kept.
*   **Cons:**
    *   Most of what a session learns is never typed by the person, such as the test command that finally worked. Requiring the person's words would keep almost none of it.
*   **Reason for rejection:** facts get their own gate instead ([Gates by kind](#gates-by-kind)): two sessions, a code check, no fetched content, and delivery as data.

#### Defer facts, decisions, open work and agent-file upkeep to 1.x

*   **Pros:**
    *   1.0 is smaller and ships sooner.
    *   The repeats audit could decide whether any of it is needed.
*   **Cons:**
    *   cyber's purpose is maintaining what a person's agents know. 1.0 would ship with rules and delivery only, and the agents' own memory files would stay split and unchecked (Problem 7).
*   **Reason for rejection:** the review's objections were specific (no gates for the new kinds, automatic writes to agent files, no budget), and each is fixed above: gates by kind, proposals only, a nightly call budget. The audit still runs first and picks which kind ships first.

#### Let cyber apply upkeep to agent-written memory files without the person

*   **Pros:**
    *   Claude Code's auto-memory stays tidy with no one acting.
*   **Cons:**
    *   It reverses `remember.md`'s "never writes" for a whole class of files, adds an automatic writer with its own invariant, and the 454-file count shows clutter, not harm to sessions.
*   **Reason for rejection:** proposals the person applies give the same result one step later, with no automatic writer.

### Product shape

#### No desktop app: the CLI and the agent plugins only

*   **Pros:**
    *   The audience lives in a terminal and inside Claude Code and Codex; the plugins already give setup without a terminal.
    *   Any app needs a Developer ID, notarisation and an updater, and macOS-only work forever.
    *   A reviewing model advised this in the first review, and the full review repeated it.
*   **Cons:**
    *   1.0 would delete today's Cyber.app with nothing in its place.
    *   People deciding whether to install cyber, and later teams, need to see it working and change its settings without reading `config.toml`.
*   **Reason for rejection:** the maintainer chose an app. Its cost is held down by building it on `cyber-core` and `cyber-view`, writing only through the CLI's functions, and checking it headless.

#### Keep today's GPUI app and trim it

*   **Pros:**
    *   No new framework.
*   **Cons:**
    *   It is about 60 500 lines, macOS only, built around screens 1.0 drops, and pinned to one Zed commit of GPUI, which has no stable API.
*   **Reason for rejection:** its view models in `cyber-view` are kept; its window code is not.

#### Tauri 2

*   **Pros:**
    *   Stable releases, built-in installers, signing and updates, and a web interface that could reuse the site's tokens.
*   **Cons:**
    *   A web view and a second UI language (TypeScript) beside the Rust engine, and no headless render of real screens for CI.
*   **Reason for rejection:** not first. It stays the fallback if Rune stalls.

#### SwiftUI

*   **Pros:**
    *   The most native macOS app.
*   **Cons:**
    *   macOS only, a second language, and the engine reached only through the CLI.
*   **Reason for rejection:** the cons outweigh it for one maintainer.

#### A CLI-only first run

*   **Pros:**
    *   One implementation, in the terminal, and nothing else to keep in step.
*   **Cons:**
    *   The plugins' setup skills and the app's welcome screens would each reimplement it, and drift.
*   **Reason for rejection:** one state machine (`cyber_core::onboard`) with three faces costs little more and keeps them equal (Goal 12's parity).

#### A hosted cyber with sign-in and teams in 1.0

*   **Pros:**
    *   It reaches teams sooner.
    *   WorkOS gives SSO and SCIM for companies.
*   **Cons:**
    *   It reverses `org-brain.md`'s non-goals: other organisations, and a hosted service.
    *   It brings tenant isolation, billing, support and compliance.
    *   No team of other people is waiting for it. The first users are one person's own accounts and machines.
*   **Reason for rejection:** building the service first would freeze a protocol before one person has used it across machines.

#### Keep one home per project, and copy rules between homes

*   **Pros:**
    *   No config migration.
    *   Each project stays isolated.
*   **Cons:**
    *   Every home indexes the same transcripts again: on the maintainer's machine, three times.
    *   A rule learned in one home never reaches the others unless it is copied.
    *   The person can't see which home a session fed.
*   **Reason for rejection:** the split is by folder, but the person, their agents and their mistakes cross folders. Scopes inside one memory keep repository rules separate without separate homes.

### Release shape (third revision)

#### The readings set the tag (the plan before decision 5)

*   **Pros:**
    *   1.0 would ship with its evidence: whether delivered memory cuts repeats, measured twice.
    *   Nothing new would reach the maintainer's machine inside a reading, so each reading would measure one change.
*   **Cons:**
    *   The tag would wait for two four-week readings in a row, about eight weeks, whatever they found.
    *   Chips would wait behind them, though a before-and-after reading can't measure chips in weeks when other changes land too.
*   **Reason for rejection:** the readings change no 1.0 code, so they run and are published after the tag. Chips are measured by the Scorecard's holdout, which other changes in the same weeks don't upset.

#### The app in 1.1 (decision 1)

*   **Pros:** 1.0 stays the engine, the CLI and the plugins; Rune's risk stays out of the tag.
*   **Cons:** chips would have no place to be edited and checked against limits but a text editor, and 1.0 would ship with no way to see cyber work without a terminal.
*   **Reason for rejection:** reversed by decision 6. The app's 1.0 screens are cut to what 1.0's stages feed.

#### Backup and memory beyond corrections in 1.0

*   **Pros:** "the machine is lost" would have an answer at 1.0, and the home merge would run with a backup behind it.
*   **Cons:** backup alone is a security review, a restic spike, ten pull requests and a restore drill; memory beyond corrections is three designs and about twenty pull requests.
*   **Reason for rejection:** they set the date more than anything else in the plan. They move to 1.x; the home merge carries its own snapshot and undo instead ([Risks](#risks-and-mitigations)).

#### Rename in its own migration, after 1.0

*   **Pros:** the home merge stays a smaller change, and the rename could wait for the name on crates.io.
*   **Cons:** every home would move twice, once to merge and once to rename, and every hook would be rewritten twice.
*   **Reason for rejection:** one migration moves each home once, with one snapshot and one undo.

### Machines, archive and backup

#### A signed per-device log with live sync, and a custom transcript archive (this design's first draft)

*   **What it was:** each machine appended signed, encrypted records (`cyber-record/1`) to its own log in a folder or bucket; a lease chose which machine ran the nightly passes; short-lived remote boxes could add records they could not read; transcripts went into a content-chunked, encrypted archive; a restic backup sat over both.
*   **Pros:**
    *   Several machines write one memory at once.
    *   Remote sandboxes add their sessions.
    *   The original bytes of every transcript are kept for re-redaction and `show --original`.
*   **Cons:** the review traced most of its Blockers here:
    *   person actions on a machine without the lease had no defined way to reach the others;
    *   the lease relied on clocks agreeing;
    *   a write-only box held a key that could sign any record type, including rules;
    *   `forget` could not remove records from immutable signed packs, or bytes from packs shared with other sessions, and a backup rewrite could not reach inside the archive's packs;
    *   restore was circular: the backup's password was wrapped to a key stored inside the backup;
    *   the envelope promised an author it did not carry;
    *   the fixes (intent records, fencing tokens, per-device rules, compaction, delta records, key rotation) would make 1.0 a distributed protocol for one person.
*   **Reason for rejection:** the one need Problem 4 shows, a new machine starting from nothing, is met by restore. Sync between machines is designed in 1.x with the hub, which needs a protocol anyway, so it is designed once.

#### Sync the SQLite index between machines (Litestream, LiteFS, Turso replicas)

*   **Pros:**
    *   A new machine is ready without re-parsing anything.
*   **Cons:**
    *   The index is about 6 GB and changes on every ingest. Replicating pages moves far more bytes than the facts behind them.
    *   It ties every machine to the same schema version.
    *   LiteFS Cloud's shutdown in 2024 shows the risk of depending on a managed replication layer.
*   **Reason for rejection:** continuous replication is not needed with one writing machine. The nightly backup keeps one consistent copy, which is what a restore needs.

#### Put `$CYBER_HOME` in a synced folder (iCloud Drive, Dropbox, Syncthing)

*   **Pros:**
    *   Nothing to build.
*   **Cons:**
    *   SQLite files under a file-sync tool get corrupted when a file is copied while it is open.
    *   Nothing is encrypted end to end on iCloud or Dropbox.
    *   Nothing tells a person what was lost.
*   **Reason for rejection:** unsafe for the index. A synced folder works as the backup repository's location, because restic writes each file once.

#### Back up redacted turns only, not transcripts

*   **Pros:**
    *   A secret that redaction caught never reaches the backup, even encrypted.
*   **Cons:**
    *   A restored machine could never re-parse with an improved adapter or re-redact with better patterns.
    *   The redacted turns are already in the index copy.
*   **Reason for rejection:** the transcripts are the only input every later improvement can use. The risk (a secret in an encrypted snapshot in the person's own repository) is bounded by encryption and by `forget`.

#### kopia or borg instead of restic

*   **Pros:**
    *   kopia has faster maintenance and a built-in server; borg is long-proven.
*   **Cons:**
    *   borg needs SSH or a local disk, not a bucket, and has no Rust library.
    *   kopia has no Rust library, so cyber would drive a Go binary.
*   **Reason for rejection:** restic's format has a Rust implementation (`rustic_core`), a documented format, path rewriting for `forget`, and the plain `restic` binary as a fallback reader.

#### A key per session, so `forget` destroys the key (crypto-shredding)

*   **Pros:**
    *   Erasure reaches every copy of the data, old backups included, without rewriting them.
*   **Cons:**
    *   About 15 new keys a day to store, back up and protect, and the key store must itself be erasable from backups.
    *   It is incompatible with restic's single repository key.
*   **Reason for rejection:** with transcripts as files in a restic repository, `rewrite --exclude` and `prune` erase a session's file directly.

#### Change `org-brain.md`'s envelope in 1.0 so the hub carries the same records

*   **Pros:**
    *   One envelope for personal and team records, fixed before either ships.
*   **Cons:**
    *   A hub that can't read record bodies can't serve hub tools to an agent with no cyber installed, admin reads, org search, version checks on plans or per-agent write limits, which are `org-brain.md`'s main uses.
    *   It paused contract work already in progress.
*   **Reason for rejection:** freezing the hub's protocol before one person has used cyber across machines is the mistake the hosted-hub alternative above rejects. A reader accepts every older version, so a later envelope stays cheap.

#### CRDTs (Automerge, Loro) for notes and rules

*   **Pros:**
    *   Concurrent edits merge automatically.
*   **Cons:**
    *   Notes are written by people in git, or by dreaming through a reviewer. Neither edits the same text concurrently.
    *   A CRDT's history grows with every keystroke, and erasing from one is hard.
*   **Reason for rejection:** one writer per file means there is nothing to merge. Git handles the rare conflict in notes.

### Search and speed

#### Vector or hybrid search, as Mem0, Zep and supermemory do

*   **Pros:**
    *   Finds a match that uses other words.
*   **Cons:**
    *   It needs an embedding model at ingest and at query time, either local (CPU and disk) or hosted (data leaves the machine).
    *   Published memory benchmarks are too unreliable to show the gain. One audit of LoCoMo found 6.4% of its answer key wrong.
    *   Agents search by literal error text and file names, where full-text search does well.
*   **Reason for rejection:** no measurement on cyber's real use shows that recall quality is the gap; delivery is (Problem 1). Goal 11 measures the gap first.

#### Replace FTS5 with tantivy, or SQLite with redb or RocksDB

*   **Pros:**
    *   tantivy ranks and indexes faster at large sizes.
    *   An embedded key-value store has a simpler write path.
*   **Cons:**
    *   A second store to keep in step with SQLite, or a migration of every query.
    *   The time goes into the store instead of into the passes that scan the whole history, which is where reading the code points.
*   **Reason for rejection:** cyber's speed gains in 2026 came from doing less work: ranking before reading rows, skipping unchanged files, removing a full scan. Swapping the store is reconsidered only if a profile points at FTS5.

#### Rewrite the engine from scratch

*   **Pros:**
    *   A clean structure.
*   **Cons:**
    *   A rewrite loses the tests and fixes the current code carries.
*   **Reason for rejection:** 1.0 changes the architecture where a profile shows the cost, and raises the bar in place: profiles in every speed pull request, CI budgets, and fuzzing of the parsers and the redactor.

#### An async runtime (tokio) for backup

*   **Pros:**
    *   Many uploads at once.
*   **Cons:**
    *   The engine is short-lived processes and batch jobs; an async runtime adds a second execution model to test.
*   **Reason for rejection:** any async code stays inside `cyber-sync`, which needs it for buckets. The engine stays synchronous.

### Who decides

#### Keep a person as the gate for every lesson

*   **Pros:**
    *   No rule enters a start block without a person seeing it.
*   **Cons:**
    *   The maintainer's history shows the gate isn't used: one sitting, then 78 confirmed lessons waiting.
    *   Most of the queue (62 of 78) was rules the person had already written in instruction files.
*   **Reason for rejection:** of 149 confirmed lessons in that history, the person decided 71 in one sitting and 78 waited. 1.0 keeps a person as the gate where a rule names something safety-related, and makes every automatic keep visible and revertible.

#### Let the model keep everything it extracts (Mem0, Windsurf, Cursor)

*   **Pros:**
    *   No queue at all.
*   **Cons:**
    *   Rules nobody checked accumulate with no review or expiry.
    *   A planted "correction" in a tool result or a web page could become a standing instruction.
*   **Reason for rejection:** the fresh-context reviewer, the three-session floor, the person's-own-words rule and the default-deny check stop both.

--------------------------------------------------------------------------------

## Risks and Mitigations

| Risk | Impact | Mitigation | Owner |
|---|---|---|---|
| The recovery key is lost | The backup can't be opened; a lost machine means a lost memory | Shown once as 12 words with a prompt to store it; kept in the keychain; `cyber doctor` reminds until the person confirms it is stored; `cyber backup rekey` sets a new one while the old machine still works | `backup.md` |
| The backup repository is unreachable or full | Nights pass with no backup | The digest and `doctor` show the last backup's age; a backup more than 3 days old is a digest line every day | `backup.md` |
| An agent changes its hook input or transcript format | Delivery or ingest breaks for that agent | The hook log records errors per agent; `doctor --coverage` shows the drop; adapter tests use recorded fixtures per agent version | `coverage.md` |
| Automatic keeping keeps a bad rule | A wrong instruction in every start block | Three-session floor, default-deny check, fresh-context review, the digest with undo, and the 20% brake | `lesson-gates.md` |
| A planted fact in tool output | A false fact delivered to agents | The fact gate (two sessions, code check, no fetched content), delivery as data, nightly staleness checks | `memory.md` |
| The repeats audit shows memory doesn't help | 1.0's premise is wrong | The audit runs right after the delivery fix; its result is published either way, and the order of later stages is revisited on it | Stage 2 |
| Rune stalls or breaks | The app can't be built or updated | `app/` pins one Rune revision and vendors it; bumps compare headless renders; the app is thin over `cyber-core`, so Tauri 2 costs screen code only | `desktop.md` |
| Two engine versions on one home | An older engine misreads a newer home; a hook silently stops | `format.json` read by every binary, hooks included; hooks name one stable link; `engine-too-old` in the hook log and `doctor --coverage`; `doctor` names a second engine | `coverage.md`, `desktop.md` |
| The default-deny check holds back almost every rule | Goal 7 is missed and the queue grows again | Measured on the 33 kept mined lessons before Stage 4 ships; the classes are revisited below half | `lesson-gates.md` |
| `forget` misses a store that holds the session | A quote survives an erasure | The store table in `backup.md`, a test that fails on a store without a row, and Goal 2's raw-byte scan of the home and of every snapshot | `backup.md` |
| An agent drives the app | A person-only action without the person | Confirmation sheets with a non-default button, refusal under an agent marker or headless, no URL scheme; residual risk named | `desktop.md` |
| A secret slips past redaction | It reaches the index, a lesson, or a model prompt | Fuzzing the redactor; `forget` and its backup rewrite; the security page states the limit | `backup.md` |
| The home merge (1.x) loses part of a real memory before backup exists | Rules, lessons or deleted sessions lost on the maintainer's machine | A copy of every home to another disk first, a snapshot, a free-space check, a dry run whose counts must equal the applied counts on copies of the real homes, an undo tested byte for byte, and the snapshot kept until the person removes it | `home-merge.md` |
| The rename breaks a hook, the guard or a plugin | Sessions lose their memory; with the guard set to fail closed, every tool call is refused | Every entry is written again by one command, `cyber setup`, and the setup-e2e check runs it on a machine with nothing | `rename.md` |
| Two days are too few | A part ships half built, or unreviewed | A merge order with the core first, a cut list decided in advance, and no merge without an approved design | plan-1.0.md |
| The app is unsigned | Gatekeeper refuses its first open, and a person has reason to distrust it | `README.md` and the release notes say it is unsigned and how to open it; it can be built from source; notarised in 1.x | `desktop.md` |
| Chips don't cut corrections | A feature that costs every session reading time and helps nothing | The Scorecard's holdout and its rule, fixed before its window | `scorecard.md` |
| Too few sessions for a verdict | The rule decides on noise | A holdout of 1 in 2; the window opens only after a week with at least 86 eligible default picks; the verdict falls due only when the pooled SE reaches its bar, and 16 weeks without it means no verdict | `scorecard.md` |
| 1.0 ships before the readings | People read 1.0 as proof that memory helps | `README.md` says the readings come after the tag, and states each result when it lands | Stage 11 |

--------------------------------------------------------------------------------

## Non-Functional Requirements

### Security and privacy

**Who can see what, once 1.0 is built:**

| Party | Can see | Cannot see |
|---|---|---|
| The person, on their machine | Everything: the redacted index, the transcripts, the per-person files, the recovery key (through the keychain) | – |
| The backup repository's host | restic's own metadata: pack sizes, snapshot times, how many | Any content (restic encrypts with the recovery key) |
| A model run (dreaming, lessons, memory pass, reviewer) | Redacted turns, notes and items, as today | The backup, keys |
| An MCP client or hook | The redacted index, notes and memory items, as today | The backup, keys |
| An agent reading its own memory file | What the person applied there, with the change also in `snapshots/agent-files/` | Anything from another profile or agent: proposals never copy lines between files |

**New invariants**, added to [architecture.md](../site/src/architecture.md) after invariants 1–4, and to `AGENTS.md`:

*   **5. Only `cyber-sync` opens the backup repository,** and only when `cyber backup`, `restore`, `check`, `forget` or `backup rekey` spawns it. `cyber doctor` reads the last backup's log line and never contacts the repository. A test checks that no MCP tool, hook, pack pass or model prompt reaches it. Added by Stage 7.
*   **6. The engine stays offline.** Only `cyber-sync`, a separate binary, reaches the network. `crates/cyber/tests/network_crates.rs` walks every dependency of `cyber` and of `app/` and must not reach a network crate, and a test checks that only `cyber-sync` spawns `restic`. The one other exception stays as today: `cyber app install` runs the system `curl` to fetch a public release asset, and sends nothing else. Added by Stage 7.
*   **7. cyber writes an agent's memory file only through `agent_files::apply`.** Only for a source the person set to `propose`; only from the person's own apply; only the lines the proposal names, and only while the file's hash is the one the proposal read. `agent_files::apply` writes no permission or settings file. An agent's settings, hooks or MCP configuration file is written only by: `hooks::install_file` and `hooks::uninstall_file`, for cyber's own hook entries; `SettingsPlan::apply`, for the hook and guard entries its plans name; `hooks::remove_project_copies`, for cyber's own unedited project copies; `cyber mcp install --write` (`cmd/mcp/install.rs`), for cyber's own MCP-server entry; and `skills::set` and `skills::undo`, for the one key `skillOverrides.<name>` in a Claude Code profile's `<profile>/settings.json`, for the person only ([skill-toggles.md](skill-toggles.md)). No path writes an agent's permission rules, and a new writer or a new key needs a design that amends this list. Added by Stage 9; amended 2026-12-10 by skill-toggles.md, which says why.

**Person-only commands.** `forget`, `restore`, setting up the backup or changing its destination or access keys, `backup rekey`, `lessons auto on`, `memory apply|undo|sources`, `chip write|undo` ([chips.md](chips.md#writing-a-chip)), `skills set|undo` ([skill-toggles.md](skill-toggles.md)), and `lessons keep|dismiss|undo` except as below.
*   **What each requires:** stdin is a terminal; no agent marker is set (`CLAUDECODE`, Codex's and the plugins' session variables, `CYBER_RUNNER`); and the person confirms.
*   **The one agent path, kept from today.** An agent may run `lessons keep`, `dismiss` or `undo` only on a lesson cyber put in front of the person in the last 24 hours: the start block's ask, the draft list of `/cyber:setup` and `$cyber`, or an automatic keep in the daily summary. This is today's rule (`agent_may_decide` in `cmd/lessons.rs`, over `lessons-asked.json`), widened from the ask to those three lists, which cyber records the same way. `memory apply` has no agent path: an agent can show a proposal's diff, and the person applies it.
*   **The app counts as the person.** It calls the same functions after its own confirmation sheet ([The desktop app](#the-desktop-app-desktopmd)).
*   **The guard adds a second check.** Its self-protection refuses the known command strings when an agent runs them, as it already refuses `--on`.
*   **Residual risk:** an agent that opens a pseudo-terminal and clears its environment can still reach these commands, and one with macOS Accessibility can press the app's confirm button. The guard refuses the command forms it parses. The record of such changes (in 1.0 `logs/person-*.jsonl` for chip writes and skill switches, [chips.md](chips.md#the-log-of-writes); in 1.x the digest) is a record of honest use, not a defence: an agent that got past the check can edit it too.

**Secrets in cyber's own code:**
*   **Holding keys:** the recovery key is held in `zeroize` types.
*   **Where it is stored:** the OS keychain, with a bucket's access keys. With no keychain, nightly backups are skipped and say so in the digest, and a backup run by hand asks for the key.
*   **What is never written:** the recovery key never appears in logs, errors, `doctor` output or receipts. A test feeds a known key through every error path and checks the output.

**Redaction.**
*   **What changes:** it is still pattern matching. 1.0 adds a fuzz target for the redactor.
*   **What doesn't:** the claim in `docs/site/src/security.md`, "a safeguard and not a guarantee", stays.

**Erasure** is defined once, in [Backup and restore](#backup-and-restore-backupmd); [Non-Goals](#non-goals) lists what it cannot reach.

**A security review gate.** Before code, `memory.md` (it lets cyber write the agents' files) and `backup.md` (it holds the recovery key and every transcript) each get a fresh-context security review, recorded with the design. This matches AGENTS.md's rule that the security model changes only through a reviewed design.

### Performance and footprint

*   **Budgets.** `incremental.md` sets them from a measured 0.8.6 baseline on a named machine, then enforces them in CI:
    *   the start hook's p99;
    *   the nightly pass, in seconds per 100 new sessions;
    *   ingest, in seconds per GB of new transcript;
    *   peak resident memory, for ingest and for the nightly pass.
*   **Backup size.** Restic compresses and deduplicates. A sample of the maintainer's transcripts compresses to about 1/8 with zstd, so the first snapshot of 12.7 GB of transcripts is expected near 1.6 GB, plus the index copy. Later snapshots add what changed in the transcripts, plus whatever restic can't deduplicate of the night's index copy. `backup.md` measures both on the real history before release; if the index copy adds more than a tenth of the index's size a night, it moves to a weekly copy.
*   **Backup time.** It runs nightly after the passes and never blocks ingest or a hook. The first backup runs when the person sets it up, in the background.
*   **A restored machine** has its index at once, from the copy. Restored transcripts are not read again, because their ingest state is restored with them.

### Rollout and rollback

*   **One child per release step.** Each child design ships in its own pull requests and minor release, in the order of the stages. Each ends with its measured result in the pull request and in `CHANGELOG.md`.
*   **Formats change with a way back.**
    *   **The `Unknown` fallback** ships first, with Stage 1 ([Formats and versions](#formats-and-versions)).
    *   **`[[workspaces]]`.** A 1.0 `config.toml` that still has a single workspace keeps writing the old `workspace` key, so 0.8 can still read it. With two or more workspaces it can't, and `cyber` says so before it writes.
    *   **Home merges (1.x).** `cyber home merge` snapshots both homes first; `--undo` restores them.
    *   **The rename** changes no format; a rollback to 0.9.0 is a fresh install of 0.9.0 under its own names.
    *   **Index format 3** upgrades in place and is one-way; the upgrade first takes a backup snapshot, or a copy of the index, and a downgrade restores it ([Formats and versions](#formats-and-versions)).
*   **Each stage has a switch:**
    *   `auto_keep = false`;
    *   no backup configured;
    *   `memory.pass = false` and `memory.upkeep = false`, and every agent-file source `off` until the person sets `propose`;
    *   no chips folder, which turns chips off; no `chip_defaults` and no `CYBER_CHIP`, which leaves default chips off; and `scorecard_holdout` off, which turns the holdout off;
    *   the app, which is a separate download.

    Each turns its part off without a downgrade. Each switch stays for one release after 1.0, then is removed.

### Operability

*   **Logs.** Every long-running job writes one JSON line per run to `logs/<job>.jsonl`: ingest, dream, lessons, memory, backup. Hook runs go to the hook log. Each line holds the start, the end, the outcome, the counts and the error.
*   **`cyber doctor`** gains rows for:
    *   coverage;
    *   the last backup, with its age and outcome, read from its log line (doctor never contacts the repository);
    *   a second cyber engine on the machine, or hooks naming a path that isn't the stable link;
    *   whether the recovery key is in the keychain and the person confirmed storing it;
    *   automatic keeping, on or braked.
*   **`cyber digest`** carries the same health lines in its first section, and so does the start block's daily summary.

### Dependencies

Every new crate needs a reason, a licence that `deny.toml` already allows, and an owner who maintains it actively. `backup.md` confirms the last two with the then-current versions.

| Crate | Where | Why | Licence |
|---|---|---|---|
| `rustic_core` (or the `restic` binary) | `cyber-sync` | Backups in the restic format | MIT or Apache-2.0 |
| `keyring` (its synchronous Secret Service backend on Linux) | `cyber-core`, `cyber-sync` | The recovery key and a bucket's access keys in the OS keychain | MIT or Apache-2.0 |
| `zeroize` | `cyber-core` | Clearing the recovery key from memory | MIT or Apache-2.0 |
| `rune` (git, pinned revision) | `app/` only | The desktop app's UI, rendered on the GPU and headless | MIT |
| `divan` (dev) and `iai-callgrind` (dev, Linux CI only: it needs valgrind) | `cyber-bench` | Benchmarks and instruction-count gates | MIT or Apache-2.0 |

--------------------------------------------------------------------------------

## Additional Resources

*   **cyber's own docs:**
    *   [architecture.md](../site/src/architecture.md), how cyber works and invariants 1–4;
    *   [remember.md](remember.md), the lessons pass;
    *   [org-brain.md](org-brain.md), the org hub, unchanged by 1.0;
    *   [desktop.md](desktop.md), the app's screens and mockups;
    *   [team-brain.md](team-brain.md), sharing notes through git;
    *   [common.md](common.md), the accept rule;
    *   [setup.md](setup.md), first-run setup today;
    *   [codex-hooks.md](codex-hooks.md);
    *   [secrets.md](secrets.md);
    *   [security.md](../site/src/security.md).
*   **Backup:**
    *   [The restic repository format](https://restic.readthedocs.io/en/stable/100_references.html)
    *   [rustic compared with restic](https://rustic.cli.rs/docs/comparison-restic.html)
    *   [kopia's architecture](https://kopia.io/docs/advanced/architecture/)
    *   [Litestream, how it works](https://litestream.io/how-it-works/)
*   **For the 1.x sync design:**
    *   [Atuin's record store and packfiles](https://blog.atuin.sh/making-atuin-sync-32x-faster-with-packfiles/) and [its encryption](https://blog.atuin.sh/new-encryption/)
    *   [The age specification](https://age-encryption.org/v1)
    *   [The 1Password security white paper](https://1passwordstatic.com/files/security/1password-white-paper.pdf), on vault keys and recovery
    *   [TigerBeetle's VOPR](https://docs.tigerbeetle.com/about/vopr), deterministic simulation
*   **Why not chase public memory benchmarks:** [an audit of LoCoMo's answer key](https://dev.to/penfieldlabs/we-audited-locomo-64-of-the-answer-key-is-wrong-and-the-judge-accepts-up-to-63-of-intentionally-33lg)

## Future Improvements

*   **Sync between machines, and teams (1.x, with the hub).** Several machines writing one memory, short-lived remote boxes that add sessions they can't read, and team spaces, designed once with the hub's protocol. This design's first draft (a signed per-device log) and its review are the starting material.
*   **Re-redaction from original bytes, and `cyber show --original`,** once cyber keeps original bytes it can read on its own.
*   **A read-only view,** web or terminal, built on `cyber digest --json` and `cyber-view`, once the formats settle.
*   **Semantic search,** only if Goal 11's labelled misses show keyword search is the gap.
*   **A managed block of kept items in each agent's instruction file,** for agents with no hook at all.
*   **More install channels:** crates.io with `cargo binstall` metadata, a short install URL, listings in the MCP registries and the agents' plugin directories, and Nix and mise entries.
*   **Removing the desktop theme format** from pack manifests, through a pack-format design.
*   **Release-build tuning:** `lto = "fat"` and PGO (`cargo-pgo`), if a budget is missed after the slow path has been profiled and fixed.
*   **Windows.**

--------------------------------------------------------------------------------

## Detailed Implementation Plan

There are thirteen stages, 0 to 12:
*   **Stage 0** is this document.
*   **Stages 2 and 11** are evaluations, with no child design.
*   **Every other stage** has one or more child designs, written first at `docs/designs/<name>.md`, and one or more pull requests.

**What 1.0 holds** ([decision 15](#revision-record)): Stage 1 (built in 0.9.0); Stage 6 except `cyber view`; Stage 12's code (chips, the write path, the Scorecard's method, default chip and holdout, with `stats scorecard` in 1.0 or 1.0.x); Stage 10's Home, Search, Settings and Loadout; Stage 13, the rename. **1.x, in this order:** Stage 3; Stage 4's group A with the rules cache; Stage 5; the rest of Stage 10; Stage 7; Stage 9; Stage 4's groups B and C; Stage 8; `npx`. **After the tag, as 1.0.x reports:** Goal 1's 14 days, Stage 2 and its first reading, chips' eval, the Scorecard's verdict, and Stage 11 after 1.x's one memory. Stage numbers are names, not the order. [plan-1.0.md](../plan-1.0.md) gives the pull requests and the two days.

**How far each stage is planned.** Stages 0 and 1 come next and are planned file by file. Stage 2 is planned file by file because it is small. Each later stage is summarised here, and its child design writes its own file plan against the code as it is then.

**What every pull request does.** It does one thing and passes:
*   `cargo fmt --all --check`
*   `cargo clippy --workspace --all-targets --locked -- -D warnings`
*   `cargo test --workspace --locked`
*   `cargo deny check`

Paths are relative to the repository root. Line numbers are from `57d35ae`; the child design refreshes them.

### Stage 0: this design

#### 1. `docs/designs/cyber-1.0.md` (Create)
*   **Type / Scope:** Design.
*   **Proposed Changes:** this document, after review.
*   **Why:** the child designs need one set of terms, scopes and rules to build against.

#### 2. `docs/designs/desktop.md` and `docs/assets/designs/desktop-*.webp` (Create)
*   **Type / Scope:** Child design, drafted early.
*   **Proposed Changes:** the app's screens and mockups, matching [The desktop app](#the-desktop-app-desktopmd): no Account screen in 1.0, the release path in `release.yml`, every write with its CLI command, person-only confirmations, and a Rune bump policy (at most once per minor release, passing the headless renders).
*   **Why:** the maintainer chose the app's look before the plan was reviewed. It had its own fresh-context review with this one, and is reviewed again before Stage 10.

#### 3. `ROADMAP.md` (Modify)
*   **Type / Scope:** Docs.
*   **Proposed Changes:** a "1.0" section listing Stages 1–11 as Planned, with links. The org brain entry is reworded to "1.x, designed with sync between machines".
*   **Why:** the roadmap must say what is next (AGENTS.md).

### Stage 1: delivery and coverage (`coverage.md`)

**Pull requests, in order, each green on its own:**
0.  `coverage.md`, reviewed (item 1).
1.  The `Unknown` fallback for status and scope enums, with `app/`'s match on them (item 12).
2.  `scope.rs` and its tests (items 2, 13).
3.  The hook log, with the hook-log assertions in `tests/cli.rs` (items 4, 5).
4.  The scope check in `hook()` and in the four `starts_with` places, the dedupe, `CYBER_RUNNER`, `format.json`, and `--agent opencode|dsh` (item 3).
5.  `install --all` and `setup` (items 8, 9, 11).
6.  The plugins (item 10).
7.  `coverage.rs` and `doctor` (items 6, 7).
8.  The docs (item 14).

#### 1. `docs/designs/coverage.md` (Create)
*   **Type / Scope:** Child design.
*   **Proposed Changes:**
    *   **Eligibility:** which sessions are eligible, per adapter.
    *   **The hook log:** each field's type and values, including how `profile` is read per agent (`CLAUDE_CONFIG_DIR` or the transcript path, named as `rollup::profile_of` names it) and the session id form per agent.
    *   **The resolver:** its rules and edge cases: worktrees, several remotes, `url.insteadOf`, no remote, a remote `normalise` refuses, a repository inside another, `$HOME`, Cursor's several roots.
    *   **`install --all`:** how profiles are found, which `~/.claude-*` folders count, how `exclude_roots` excludes one, how project copies are matched, and `uninstall --all`.
    *   **The doctor row:** its Ok, Warn and Problem rules, and the empty case.
    *   **The signatures and line references** of this stage's file plan.
*   **Why:** this stage changes what every session receives. Its contracts are written and reviewed before code.

#### 2. `crates/cyber-core/src/scope.rs` (Create)
*   **Type / Scope:** Engine module.
*   **Proposed Changes:**
    *   **The types:** `pub enum RepoKey { Remote(org::common::Repo), Path(PathBuf) }` and `pub enum Where { Repository(RepoKey), Workspace(PathBuf), Person }`. `Where` has a distinct name because `sessions::Scope` and `lessons::Scope` already exist.
    *   **`pub fn resolve(cfg: &Config, cwd: &Path) -> Resolved`:** returns the `Where` and the bound workspace, if any. A workspace binds a repository whose main root is its folder or inside it; a folder outside any repository but under a workspace's folder resolves to `Workspace`.
    *   **`pub fn remote(dir: &Path) -> Option<RepoKey>`:** walks up to the repository root, stopping at `$HOME`. When `.git` is a file, it follows `gitdir` and `commondir` with `dream::observed::common_dir` (made `pub(crate)`); agent worktree folders (`.claude/worktrees/`, `.codex/worktrees/`) resolve this way too. It reads `[remote "origin"]` and normalises it with `org::repo::normalise`; with no `origin`, or a remote `normalise` refuses, the key is `Path` of the root.
    *   **Cursor:** `resolve_roots` takes its roots and returns the first that resolves to a repository.
    *   **The cache:** results go in `cache/scopes.json`, keyed by the directory and the modification time of the repository's git config, written with `util::write_atomic_relaxed`. A directory outside any repository is cached for 60 seconds.
    *   **`crates/cyber-core/src/lib.rs`:** `pub mod scope;` and `pub mod coverage;`.
    *   **What it leaves alone:** `guard::check` and `rollup::work` keep their own origin readers (`org/repo.rs`).
*   **Why:** hooks and ingest need one rule for which repository a session belongs to. Without it, worktrees miss their memory and a repository with no workspace can't have rules.

#### 3. `crates/cyber/src/cmd/hook.rs` and `crates/cyber/src/cmd/hooks.rs` (Modify)
*   **Type / Scope:** CLI.
*   **Proposed Changes:**
    *   **Before any event:** with `CYBER_RUNNER` set, every hook exits 0 at once. With no `config.toml`, it exits 0 silently and writes only its hook-log line, instead of printing `cyber hook: ...` from `cmd::load()`. With a `format.json` newer than this engine, it prints nothing and logs `engine-too-old`.
    *   **`hook()`, the Claude Code path (lines 124–212):**
        *   It resolves the session's scope first.
        *   For `Person`, it prints person rules only and writes no session record.
        *   For `Workspace`, it builds today's block for that workspace.
        *   For `Repository`, it builds the start block for that repository: its workspace's block when one is bound, and machine rules only when none is, until Stage 3 adds repository rules. It starts a session record only when a workspace is bound, as today.
        *   The prompt and topic state that today lives in the session record moves to `hook-state/<session>.json`.
    *   **The other hook paths:** replace the four `starts_with(ws.root)` checks (about lines 268, 421, 513 and 590) with `scope::resolve`. Cursor resolves each of its workspace roots.
    *   **`AgentArg` (`cmd/hooks.rs`, lines 23–34)** gains `Opencode` and `Dsh`.
        *   `run()` sends their `session-start` to a new `plugin_start_block()` (named apart from the existing `plugin_session_start` at line 491). It reads `{"session_id", "cwd"}` from stdin, forms the id with `cyber_core::adapters::session_id(agent, raw)`, a new public function over `adapters::dsh::id_part` and OpenCode's rule, and prints plain text. It writes no session record.
        *   `cyber hooks install --agent opencode|dsh` refuses with "the plugin installs itself".
    *   **One block per session start:** the hook claims `hook-state/<session>.<event>.<source>` with `OpenOptions::create_new`. An existing claim prints nothing and logs `skipped`; a new `source` (`resume`, `clear`, `compact`) gets the block again. Claims older than 30 days are swept with the topic state.
    *   **The hook log:** each run is timed, and a `HookRun` line is written for every outcome.
    *   **Missing session ids:** when the agent gives no session id, one is generated and marked `"id_source": "generated"`.
*   **Why:** a user-level hook must not write a session record for every folder on the machine, or deliver twice. The plugins need a hook that logs their sessions.

#### 4. `crates/cyber-core/src/context/topic.rs` (Modify)
*   **Type / Scope:** Engine.
*   **Proposed Changes:**
    *   **`HookRun`**, with the fields `coverage.md` defines: the event (`start`, `rules-only`, `prompt`, `topic`, `session-end`), its `source`, and the rule and note ids it gave, among them.
    *   **`log_run()`** replaces every `log_injection` call (the start, rules-only, prompt and topic lines at `hook.rs` 706–715 and 731 among them). It writes `logs/hooks-<yyyy-mm>.jsonl` and deletes files older than 13 weeks.
    *   **`read_log()`** reads the monthly files and the old `injections.jsonl`; `Injection` stays readable, and `injections.jsonl` is no longer written.
*   **Why:** coverage needs a line for every hook run, including empty, skipped and failed runs, which today leave no trace, and `stats repeats` needs the delivered rule ids of every event for 12 weeks.

#### 5. `crates/cyber-core/src/lessons/repeats.rs` (Modify)
*   **Type / Scope:** Engine.
*   **Proposed Changes:** build delivered rules (today at lines 293–296) from `topic::read_log()`, so days before and after the change count alike.
*   **Why:** `cyber stats repeats` must keep working across the change, because Stage 2 measures with it.

#### 6. `crates/cyber-core/src/coverage.rs` (Create)
*   **Type / Scope:** Engine module.
*   **Proposed Changes:**
    *   **`pub fn report(rollup: &Rollup, home: &Path, window: std::time::Duration) -> Coverage`.**
    *   **Which sessions count:** a new query, `Rollup::sessions_in(window)`, returns each session's id, agent, profile, project, parent and whether it was automated (`top_level_in` returns ids only and leaves automated sessions out). Subagents are dropped, automated sessions go on their own line, and agents outside Goal 1's target in their own section.
    *   **The join:** it joins the sessions with the hook log by session id.
    *   **The misses:** each is classified as no hook for the agent, error, `engine-too-old`, or no matching run, with the folder taken from the rollup's `project`. An `empty` run is delivered, not a miss.
    *   **The `Coverage` struct** holds the rate per agent, profile and repository, and the misses.
*   **Why:** it is Goal 1's measure. The rollup already knows which sessions are subagents or automated, and the index doesn't.

#### 7. `crates/cyber/src/cmd/doctor.rs` and `crates/cyber-core/src/doctor.rs` (Modify)
*   **Type / Scope:** CLI and engine.
*   **Proposed Changes:**
    *   **`--coverage`:** add `--coverage [--days N] [--json]` to `Args`, with `--days` (at most 91) and `--json` requiring `--coverage`. It exits 1 below the target when the window holds at least 20 eligible sessions. `--json` prints `{window_days, rate, by_agent, by_profile, by_repository, outside_target, misses}`.
    *   **The coverage row:** a one-line row in both `run_history()` (no workspace) and `run_with()` (a workspace): Ok at the target or under 20 eligible sessions, Warn from 90%, Problem below 90%. So a fresh setup passes `tests/first_run.rs` (line 136) and `scripts/first-run-check.sh` (line 151) as today.
    *   **Profile settings files:** `user_hook_files()` lists each Claude Code profile's `settings.json`, so `security::hooks_check` and `install_check` cover them.
    *   **Fix-it text:** it says `cyber hooks install --all`.
*   **Why:** every person, with a workspace or not, needs to see coverage. The security checks must see every file `install --all` writes.

#### 8. `crates/cyber-core/src/hooks.rs` and `crates/cyber/src/cmd/hooks.rs` (Modify)
*   **Type / Scope:** Engine and CLI.
*   **Proposed Changes:**
    *   **`install_all()`:**
        *   **Claude Code:** for each profile from `guard::install::claude_accounts`, minus `exclude_roots`, it writes the full `Agent::ClaudeCode` events into that profile's `settings.json` and removes the `ClaudeCodeUser` rules-only entry.
        *   **Codex, Gemini CLI and Cursor:** it installs at user level, as today.
    *   **`remove_project_copies()`:**
        *   **Where it looks:** in each workspace `config.toml` lists, in `.claude/settings.json` and `.claude/settings.local.json`.
        *   **What it removes:** cyber entries whose command runs `hook <event>` from any cyber binary path, with or without a `CYBER_HOME=` prefix. It lists the entries it leaves, and asks before removing unless `--yes` is given.
    *   **`hooks install --all`, `hooks uninstall --all` and `hooks status --all`:** the last prints one row per profile and agent. `--all` conflicts with `--agent`, `--workspace` and `--user`. `--user` installs the full start hooks in every Claude Code profile, and the rules-only `Agent::ClaudeCodeUser` entry is retired.
    *   **`exclude_roots`:** a profile is left out when a listed path is its folder or inside it.
    *   **`claude_settings_path(profile_dir: &Path)`:** it replaces the three `$CLAUDE_CONFIG_DIR` lookups: `user_settings` at `hook.rs` line 737, inline at lines 763–766, and `claude_user_settings_path` at `hooks.rs` line 141.
*   **Why:** hooks must be installed wherever a session can start. Reusing the guard's account discovery keeps the two lists the same.

#### 9. `crates/cyber/src/cmd/setup.rs` (Modify)
*   **Type / Scope:** CLI.
*   **Proposed Changes:**
    *   **`--agent`** becomes `Option<SetupAgent>`, so "not given" is told apart from `claude-code` (today it has `default_value_t`, lines 50–51).
    *   **`plan()`** builds the step `hooks install --all --yes` when `--agent` is not given, which `run()` starts as a subprocess like its other steps; with `--agent claude-code` the step installs Claude Code in every profile, and with another agent that agent's user-level hooks.
    *   **`cyber init`** is no longer a required step. `--yes` removes cyber's own unedited project copies without asking.
    *   **The text that mentions `cyber app install`** goes (printed at line 211).
*   **Why:** `cyber setup` is how most people install hooks, so it has to reach every profile and agent.

#### 10. `plugins/opencode/src/cyber.ts`, `plugins/opencode/src/start-block.ts`, the same two in `plugins/dsh`, their `lib/*.js` builds and `test/start-block.test.ts` (Modify)
*   **Type / Scope:** Plugins (TypeScript).
*   **Proposed Changes:**
    *   **`runCyber`** gains an `input` option. It writes the input to the child's stdin and ends it. Without this, `cyber hook`, which reads stdin to the end, would wait until the timeout.
    *   **`start-block.ts`** runs `cyber hook session-start --agent opencode` (or `dsh`) with `{"session_id", "cwd"}`, instead of `cyber config show` followed by `cyber context`.
    *   **Older binaries:** when the binary rejects `--agent`, it falls back to `cyber context` and logs once.
    *   **Builds and tests:** rebuild `lib/`, and update the tests' stub binary in `plugins/*/test/helpers.ts`.
*   **Why:** OpenCode and dsh sessions then appear in the hook log and count toward coverage.

#### 11. `plugin/skills/setup/SKILL.md` and `plugins/codex/skills/cyber/SKILL.md` (Modify)
*   **Type / Scope:** Agent skills.
*   **Proposed Changes:**
    *   **Commands:** setup runs `cyber setup --yes`, which now covers every profile. The Codex skill keeps `--agent codex` where it installs one agent.
    *   **The Cyber.app step:** it changes with Stage 10.
*   **Why:** people who set up cyber from inside an agent must get the same hooks as people who use the terminal.

#### 12. `crates/cyber-core/src/lessons.rs` and every status or scope enum a 1.0 value extends (Modify)
*   **Type / Scope:** Engine formats.
*   **Proposed Changes:**
    *   **The fallback:** `lessons::Status` and `lessons::Scope` gain `Unknown(String)`, with a hand-written `Deserialize` that keeps the raw value and a `Serialize` that writes it back, so a save never overwrites it. `kept_rules` (line 577) and `Status::closed()` skip `Unknown`, so it is neither delivered nor reopened.
    *   **`app/cyber-app/src/incidents.rs` (line 958):** its match on `Status` gains the new arm, and `app/`'s checks run in this pull request.
    *   **Tests:** a lesson with a 1.0-only status and scope loads, is not delivered, and is written back unchanged by a lessons-pass save.
*   **Why:** later stages write values that 0.8's enums lack. This release lets a reader skip them instead of failing or overwriting them.

#### 13. Tests (Modify and Create)
*   **Type / Scope:** Tests.
*   **Proposed Changes:**
    *   **`crates/cyber/tests/coverage.rs` (Create):**
        *   **The rate:** 10 eligible sessions, one of them with no hook run, plus 2 subagent transcripts, reports 90%, leaves out the subagents, and names the miss and its reason.
        *   **Outside the target:** an automated session is reported on its own line. A Cursor session is reported outside the target.
    *   **`crates/cyber-core/src/scope.rs` unit tests:**
        *   resolution by remote, by folder with no remote, and to person;
        *   a git worktree whose `.git` is a file;
        *   the cache invalidated by a changed git config.
    *   **`crates/cyber/tests/cli.rs` (Modify):**
        *   the hook-log assertions at line 1416 read the monthly hook log;
        *   a Codex hook in a git worktree gets the start block;
        *   the Claude Code hook in a folder outside any repository gives person rules and writes no session record;
        *   a second run for the same session logs `skipped`;
        *   every outcome writes a line;
        *   `hooks status --all`;
        *   the doctor coverage row, with and without a workspace.
    *   **`crates/cyber/tests/setup.rs` and `crates/cyber/src/cmd/setup.rs` unit tests (lines 229–260) (Modify):**
        *   **The fixture:** a fake `HOME` with `~/.claude` and `~/.claude-work`, one of them in `exclude_roots`.
        *   **What setup does there:** `setup --yes` installs in the other, replaces a `ClaudeCodeUser` entry, and removes a matching project copy (including one with a `CYBER_HOME=` prefix) but not an edited one.
    *   **Other suites that cover changed paths:**
        *   `crates/cyber/tests/cursor_hook.rs`: Cursor's check per root;
        *   `crates/cyber/tests/is_it_safe.rs`: the hook commands match `docs/is-it-safe.md`.
    *   **New cases in `tests/cli.rs`:** a `compact` start after a `startup` start gets the block again; two parallel runs print one block; `CYBER_RUNNER=1` prints nothing; a newer `format.json` logs `engine-too-old`; a prompt with no `config.toml` prints nothing to stderr.
    *   **The plugins' tests:** the hook call, the closed stdin and the fallback.
    *   **Existing tests and scripts that change, by pull request:**
        *   PR 1: `app/cyber-app/src/incidents.rs` line 958.
        *   PR 3: `tests/cli.rs` line 1416 reads the monthly hook log.
        *   PR 4: `tests/cli.rs` lines 208–275 and 277–294, whose fixture workspace is not a git repository and whose hook input has no `cwd` (the folder still resolves to its workspace), and line 266, which expects an error for a missing `session_id` and now finds a generated id.
        *   PR 5: `tests/setup.rs` lines 173–185, which assert `.claude/settings.local.json`; `scripts/setup-e2e/run.sh` lines 115–117 and 144–146.
        *   PR 6: `tests/plugins.rs` lines 139–140 and 171.
        *   PR 7: `tests/first_run.rs` line 136 keeps passing through the empty-case rule.
*   **Why:** each behaviour this stage changes needs a test that fails without it, and the existing suites that assert the old behaviour must change with it.

#### 14. Docs (Modify)
*   **Type / Scope:** Docs.
*   **Proposed Changes:**
    *   **The site's pages:** document `hooks install --all`, the scope rules, `doctor --coverage` and the hook log, and drop the project-level install as the default. The pages are `commands.md` (including line 540), `quick-start.md`, `install.md`, `troubleshooting.md`, `limits.md`, `concepts.md`, `security.md`, `sharing.md` and `architecture.md`, all under `docs/site/src/`.
    *   **The other docs:** `README.md` (line 173), `docs/site/src/configuration.md`, `docs/mcp.md` (line 103), `docs/is-it-safe.md`, the plugin READMEs, `CHANGELOG.md`, and `docs/designs/org-brain.md` (line 94, the log's new name).
*   **Why:** every page that describes project-level hooks or `injections.jsonl` would otherwise be wrong.

### Stage 2: the repeats audit (Goal 8, first reading)

This stage's labelling and any fix to the metric land right after Stage 1, in 1.0: the Scorecard counts with the same tools. Its first reading compares the weeks before the delivery fix was installed on the maintainer's machine with the weeks after, up to the day chips turn on there, and is published after the tag as a 1.0.x report ([decision 5](#revision-record)).

#### 1. `docs/eval/repeats-<date>.md` (Create)
*   **Type / Scope:** Evaluation record.
*   **Proposed Changes:**
    *   **The labelled sample:** 100 counted repeats from the maintainer's history, hand-labelled, giving the share that are real repeats. Only the shape is published, as [remember.md](remember.md) did.
    *   **The rate (1.0.x report):** the repeat rate for the four weeks before the delivery fix was installed and the weeks after it, until chips turn on; at least 14 days.
*   **Why:** Goal 8 needs the metric checked before any rate from it is believed, and the Scorecard reads the same counters. Measuring right after the delivery fix, before chips, isolates that fix.

#### 2. `crates/cyber-core/src/lessons/repeats.rs` (Modify, if fewer than 70% are real)
*   **Type / Scope:** Engine.
*   **Proposed Changes:** fix what the labels show it counts wrongly, with a test per kind of mistake, before the first reading.
*   **Why:** a rate from a metric that miscounts says nothing.

### Stage 3: one memory and the home merge (`one-memory.md`, `home-merge.md`), in 1.x

*   **Config:** `[[workspaces]]` in `config.rs` and the template, with the old key still loading.
*   **Workspace optional:** today's code loads one workspace through `Workspace::load` and `load_optional` and `cmd::load*()` (`cmd/mod.rs`), in about 20 command modules and `cyber-view`. Each one moves to the resolver from Stage 1 and to "a bound workspace, if any".
*   **Per repository:** sessions, ingest and dreaming run per bound workspace. The lessons pass places each rule in its scope, as the drafter classifies it and its evidence limits it.
*   **Scope in the index:** `session_scopes`, the added table Stage 1 writes at ingest from `scope::resolve`, never re-resolved; one memory adds the rows for sessions indexed before it. No index format 3.
*   **Existing rules:** a `workspace` rule whose workspace binds exactly one repository maps to that repository; the rest keep `workspace` scope.
*   **`cyber home merge`,** with `--dry-run` and `--undo`, in `cmd/home.rs` and `home_merge.rs`. Index rows for sessions whose transcript is gone are copied. If `home-merge.md` keeps the move of an existing `~/.cyber` to `~/.cyber`, the same migration does it and repoints every hook, plugin, MCP client and schedule, and renames the launchd labels.
*   **Tests:** `tests/one_memory.rs`, with three profiles, two agents and two repositories, one of them with no workspace.

### Stage 4: lessons without a person (`lesson-gates.md`), in 1.x

**Group A first:** `cyber digest` with its daily summary and at most one ask a day, the in-session keep, and one set of verbs, with the rules cache before the summary. Then groups B and C.

*   **The rule for keeping without a person,** in `lessons/gates.rs`. It replaces today's check in `lessons::auto_keep`. A lesson is kept when all of these hold:
    1. a confirming receipt;
    2. three sessions;
    3. no supersede;
    4. evidence from turns the person typed, with automated, relayed and cyber-injected turns excluded;
    5. the default-deny check.
*   **Today's `auto_keep` key:** it is turned on by default, and `auto_keep` takes a scope.
*   **First, a measurement:** the default-deny check run over the 33 mined lessons the maintainer kept. Below half passing, `lesson-gates.md` revisits its classes before the stage ships.
*   **Memory sources become context:** a one-time migration retires their pending lessons (`retired`, `retired_reason = "source-file"`).
*   **The brake** (`state/brake.json`) **and `cyber lessons auto on`.**
*   **The agent path:** `agent_may_decide` accepts lessons from the first-run draft list and the daily summary, recorded in `lessons-asked.json` as asks are.
*   **`cyber digest`:** built on `cyber-view`'s `night::morning`, plus the daily summary in the first start block, `state/digest.json`, and `cyber stats lessons`.
*   **Tests:** each case that waits, the pnpm example with and without a lockfile, the migration, the digest, the brake, and an agent's keep refused for a lesson it wasn't shown.

### Stage 5: install and the first ten minutes (`first-run.md`), in 1.x

**5.1 to 5.4 first:** `onboard`, the no-model summary, `cyber` with no arguments, and draft and keep with a fake model runner. Then the app's Welcome, the plugin skills, the timed job, the tap and the recording; `npx` last.

*   **`cyber_core::onboard`:** the resumable state machine with no terminal code. Its steps, in order:
    1. detect;
    2. index;
    3. the no-model summary of repeated corrections;
    4. drafting with consent;
    5. keep;
    6. deliver;
    7. schedule.

    It keeps its step in `onboard-state.json`.
*   **The terminal face:**
    *   **New machine:** `cyber` with no arguments, replacing today's `start` and `setup` paths (`cmd/start.rs`, `cmd/setup.rs`), with arrow-key prompts, `--yes` and a plain fallback.
    *   **Machine already set up:** `cyber` prints the digest.
    *   **`cyber setup`** stays as another name for the flow. `--agent` keeps working.
*   **Install channels:** the Homebrew tap and the `npx` package.
*   **README and site:** the terminal recording, the two-line quick start, and `docs/site/src/quick-start.md` and `install.md` rewritten.
*   **`scripts/first-run-check.sh` (Modify):** it now runs the hooks and a fake model runner, and times both of Goal 12's targets. It runs on the synthetic home and on a 2 GB generated history.
*   **The `first-run` CI job (Create).**
*   **Tests:**
    *   the flow resumes after an interruption at each step;
    *   with no model CLI, it stops after step 3.

### Stage 6: cuts (`cuts.md`)

*   **Delete:**
    *   `crates/cyber-feed/` and `fixtures/feed/`;
    *   `cyber view`;
    *   the site's demo (`docs/site/demo.html`, `demo-data.sh`) and the `site-marks` job's step that runs `docs/site/check-demo-render.mjs` against it;
    *   the app screenshots, once Stage 5's recording replaces them.

    Tests that other commands still need move out of `tests/view.rs` first.
*   **Move** `app/scripts/demo-home.sh` to `scripts/demo-home.sh`, and update `AGENTS.md` (line 6) and `CONTRIBUTING.md`.
*   **Decided:** `cyber card` goes (`cuts.md`).
*   **Update** the workspace members, `Cargo.lock`, `deny.toml`, `tests/network_crates.rs`, the release scripts, and every document that names a removed part. `cuts.md` lists them.
*   **Done when** the workspace builds, tests and passes clippy without them, and the pull request reports the lines removed.

### Stage 7: backup and restore (`backup.md`), in 1.x

*   **`backup.md`** gets a fresh-context security review before code.
*   **`crates/cyber-sync` (Create), a binary:**
    *   **The backup itself:** restic-format backups, through `rustic_core` or the `restic` binary (an [open question](#open-questions)), with the bucket backends.
    *   **How `cyber` calls it:** as a child process, with JSON progress on stdout; `cyber` and `app/` never link it.
    *   **The network rule:** `tests/network_crates.rs` walks from `cyber` and `app/` and must not reach it; a test checks that only `cyber-sync` spawns `restic`.
    *   **Shipped** beside `cyber` in the release archives, `install.sh`, the Homebrew formula, the `npx` package and the app bundle.
*   **In the engine:**
    *   **Keys:** the recovery key and a bucket's access keys in the keychain (`keyring`, `zeroize`).
    *   **The index copy:** `VACUUM INTO` after an FTS5 `optimize` and a WAL truncate, with a free-space check.
    *   **OpenCode:** sessions exported one file per session.
    *   **`forgotten.json`** with keyed hashes, and the store table that `forget` deletes from.
*   **Commands:** `backup` (setup, `rekey`), `restore` (`--map`, `--retire-old-host`), `check`, `forget` (`--resume`, `--delete-transcript`), and the nightly schedule.
*   **Invariants 5 and 6:** added to `architecture.md` and `AGENTS.md`.
*   **Tests:**
    *   `tests/forget.rs`: no forgotten id or quote in the raw bytes of any file in the home or in a fresh restore of any snapshot; a store without a row in the table fails it;
    *   `tests/restore_drill.rs`, plus a CI job, with two hosts;
    *   a test that the recovery key and a bucket's access keys appear in no output.

### Stage 8: speed (`incremental.md`), in 1.x but for the rules cache

*   **Baseline first:** the 0.8.6 numbers and profiles on a named machine, recorded in `incremental.md`.
*   **Budgets:**
    *   benches and `budgets.toml` in `cyber-bench`;
    *   a CI job that fails a regression;
    *   fuzz targets for the parsers and the redactor, written with `bolero`, which runs them as property tests under `cargo test` on stable Rust; coverage-guided runs use nightly in a separate, non-blocking job.
*   **Only where the profile points:** watermarks, index format 3, the start-block cache and the PRAGMAs, each with its before and after numbers.

### Stage 9: the memory itself (`memory.md`), in 1.x

*   **Before code:** `memory.md` gets a fresh-context security review, because it lets cyber write the agents' files.
*   **When it starts:** after Stage 2's reading. The audit's miss breakdown picks the first kind of item to ship.
*   **The item store:**
    *   `memory.rs`, `memory/store.rs` and the `cyber-memory/1` format;
    *   candidates in code (`memory/candidates.rs`, which also builds open work);
    *   the draft, review and validation (`memory/draft.rs`);
    *   the gates by kind (`memory/gates.rs`);
    *   the nightly call budget and `cyber memory backfill`.
*   **Upkeep:**
    *   its staleness checks (`memory/upkeep.rs`, `memory/check.rs`), sharing the pre-filter in `lessons/groups.rs`;
    *   the `unverifiable` state.
*   **Agent files:**
    *   `agent_files.rs` is the only writer of an agent's memory file (invariant 7, added to `architecture.md` and `AGENTS.md` in this stage);
    *   `memory_sources` becomes `off`, `read` or `propose`, with the value mapping and the 1.0 source list;
    *   the person-only commands refuse agents.
*   **Upkeep's `PATH`:** `cyber setup` records the login `PATH` in `memory.check_path`.
*   **Delivery and search:**
    *   the start-block parts and budgets in `context.rs` and `context/rank.rs`;
    *   misses for facts in `lessons/repeats.rs`;
    *   `cyber memory`, MCP's `cyber_memory`, and `recall` returning items first;
    *   digest lines.
*   **Tests:**
    *   a fact crossing from Claude Code to Codex;
    *   injection attempts through tool output and web content;
    *   a stale fact, and one on a repository not checked out here;
    *   every agent-file refusal;
    *   `undo`;
    *   a planted secret that reaches no item, proposal, snapshot or log.

### Stage 10: the desktop app (`desktop.md`), in 1.0 and 1.x

*   **`desktop.md`:** its own review before code, including the 2026-12-10 amendment (the Loadout, the Scorecard on Home, the 1.0 screens).
*   **First, a spike:** Rune pinned and vendored, one window, one headless render, in the separate `app/` workspace (today's GPUI app is already gone).
*   **`app/`, in 1.0:** a Rune app with Home, Search (⌘K), Settings and the Loadout, reading the home through `cyber-core` and writing nothing but chips, through the write path.
*   **In 1.x:** Welcome and Memory, Activity and the menu-bar item; the bundled CLI and `format.json`, which every binary reads.
*   **Around the app:**
    *   `scripts/demo-home.sh` (Modify) seeds a hook log, memory items, proposals, waiting lessons and backup state;
    *   `brand/tokens.json` takes the app's palette, and `docs/site/check-tokens.mjs` is rewritten to check it against the new app;
    *   `CONTRIBUTING.md`'s "The app's interface" (Modify) allows the app's short uppercase titles.
*   **Release:**
    *   **1.0:** the `app` job in `release.yml` (Modify) attaches a zip, signed with the project's Developer ID only if the certificate is ready;
    *   **1.x:** notarisation and stapling, `app-release-check.yml`, the Homebrew cask, and `cyber app install` with signature checks and atomic replacement.
*   **Tests:**
    *   headless renders of every screen, light and dark, from the synthetic home, with element-tree assertions;
    *   a test that the app has no write path of its own;
    *   `cargo fmt`, `clippy`, `test` and `deny` in `app/`, as AGENTS.md asks, and a run of the app on the synthetic home.

### Stage 11: the second reading (Goals 8 and 11), a 1.0.x report after the tag

#### 1. `docs/eval/repeats-<date>.md` (Create)
*   **Type / Scope:** Evaluation record.
*   **Proposed Changes:**
    *   **The repeat rate** for the four weeks before and after the lesson gates (Stage 4).
    *   **The misses:** 100 hand-labelled misses (rules and facts that existed and were not delivered), with the fraction that has no word stem in common with the prompt or query that should have found them.
    *   **The decision on vector search** that follows from it.
*   **Why:** Goal 8's second reading and Goal 11's measure.

#### 2. `README.md` (Modify)
*   **Type / Scope:** Docs.
*   **Proposed Changes:** state both readings, positive or negative.
*   **Why:** AGENTS.md asks that the README stay honest about status.

### Stage 12: chips and the Scorecard (`chips.md`, `scorecard.md`), in 1.0

Ordered after Stage 2's labelling and before Stage 3, though numbered last ([decision 10](#revision-record)).

*   **Chips, in 1.0:** chips.md's pull requests 1 to 6 (2 to 4 merged as #221, #223 and #224; 5, OpenCode, if it makes the tag), each inert until the chips folder exists; and the write path, from chips.md's amendment. **After the tag:** PR 7, the eval against the full instruction file.
*   **The Scorecard, in 1.0:** scorecard.md's PRs 1 (the method), 2 (the default chip) and 3 (the holdout and its arms). **In 1.0 or 1.0.x, before the window opens:** PR 4 (`cyber stats scorecard` and the arm in `xray`) and the app's Scorecard counts. **After the tag:** the verdict's tools, and skills by chip if the report wants them ([scorecard.md](scorecard.md#in-1x-the-verdict)).
*   **On the maintainer's machine:** the eval passes before the chips folder is created; one profile runs chips for a week; then every profile and Codex moves to the base and the defaults are set; a week with the holdout off must count at least 86 eligible default picks; then the holdout is turned on and the Scorecard's window opens.
*   **The verdict** comes after the tag and is published as a 1.0.x report, whatever it says.

### Stage 13: the rename (`rename.md`), in 1.0

Numbered last, like Stage 12, so earlier numbers keep their meaning ([decision 10](#revision-record)). [rename.md](rename.md#rollout) gives its pull requests and their order. In 1.0, everything at once: the names every detector reads, the home rule, the binary, the crates, the plugins, the hooks, the MCP names and the text.

### Verification Plan

*   **Build, lint and test on every pull request** (Linux and macOS, as today):
    *   `cargo fmt --all --check`
    *   `cargo clippy --workspace --all-targets --locked -- -D warnings`
    *   `cargo test --workspace --locked`
    *   `cargo deny check`
    *   `gitleaks`
*   **New CI jobs:**
    *   **In 1.0: `app-screens`** (below), and the plugins' tests as today. **In 1.x:** `fuzz-smoke`, `bench`, `restore-drill` and the timed `first-run`.
    *   **`fuzz-smoke`:** the `bolero` targets for the parsers and the redactor, as property tests under `cargo test` on stable Rust with a fixed number of cases; a nightly, non-blocking job runs each target coverage-guided for 60 seconds.
    *   **`bench`:** `iai-callgrind` against `budgets.toml`, on Linux only, because it needs valgrind.
    *   **`restore-drill`:** backs a synthetic memory up to a folder, deletes transcripts, restores, and compares start blocks, search results and `cyber check`; then checks a forgotten session is gone.
    *   **`first-run`:** `scripts/first-run-check.sh` against Goal 12's budgets.
    *   **`app-screens`:** headless renders of every app screen, light and dark, with element-tree checks.
    *   **The plugins' tests**, as today.
*   **End-to-end:**
    *   `scripts/setup-e2e/run.sh` with the real Claude Code and Codex CLIs, now checking every profile;
    *   `scripts/codex-e2e/run.sh`, for the changed Codex hook path;
    *   `scripts/agent-e2e/run.sh`;
    *   `scripts/first-run-check.sh`.
*   **Code coverage:** no percentage target. Each stage's tests cover its user journeys and its failure paths, and the fuzz targets cover the parsers and the redactor.
*   **Before 1.0 is tagged:** the gates in [plan-1.0.md](../plan-1.0.md#what-gates-the-tag): CI green on Linux and macOS, every design behind merged code approved, the release check, rename.md's upgrade and rollback cases from 0.9.0, the inert tests for chips and the holdout, and the maintainer's own machine upgraded and delivering.
*   **After the tag, as 1.0.x reports** ([decisions 5 and 14](#revision-record)): Goal 1's 14 days, the first and second readings (Goal 8), chips' eval, and the Scorecard's verdict (Goal 14).
*   **Before 1.x's one memory is tagged:** the home merge run on the maintainer's real homes, after a dry run whose counts equal the applied counts on copies of those homes and an undo tested on the copies. **Before its first run is tagged:** the flow walked through by hand on a fresh macOS account with real agents. **Before notarisation is tagged:** the app installed from the cask on a Mac account that has never run cyber.
*   **Before 1.x is tagged:** a restore of the maintainer's memory onto a second machine, with `cyber check --read-data` passing and deleted sessions searchable; `cyber memory check` with no stale or duplicate item in any start block delivered over 14 days; Goal 11's evaluation; the first run timed by hand (Goal 12).

--------------------------------------------------------------------------------

*Drafted with EGM*
