# cyber for desktop: flows, screens, components, look and feel

*   **Author:** Chakravarthi Chintapatla
*   **Status:** Draft, revised after review; amended 2026-12-10 for 1.0 and chips, and the amendment revised the same day after its own review (the revision waits for review); amended 2026-12-12 for Welcome's pacing (waits for review)
*   **Date:** 2026-12-06, amended 2026-12-10 and 2026-12-12
*   **Amended by:** [app-system.md](app-system.md), in the sections its [What changes and what stays](app-system.md#what-changes-and-what-stays) lists; each carries a note.
*   **Parent:** [cyber-1.0.md](cyber-1.0.md), [The desktop app](cyber-1.0.md#the-desktop-app-desktopmd) and Goal 13; for the Loadout and the Scorecard, [chips.md](chips.md) and [scorecard.md](scorecard.md)
*   **Merge order:** after [#227](https://github.com/VanitasCaesar1/cyber/pull/227) (scorecard.md, which adds the default chip and the `default` and `held-out` words this document uses) and [#236](https://github.com/VanitasCaesar1/cyber/pull/236) (skill-toggles.md). chips.md's write path ([#234](https://github.com/VanitasCaesar1/cyber/pull/234)) is merged. Until the other two merge, links to their sections don't resolve.

This is the child design for the desktop app. The parent decides that the app exists, that it is built on [Rune](https://github.com/anomalyco/rune), and that it writes only through `cyber-core`. This document decides what a person sees and does in it: the jobs, the flows, every screen, the components, the look and feel, what it reads and writes, how it updates, what it removes, and its risks.

**Revision.** A fresh-context review (design, comprehension, scope) found that the first draft gave the app controls the CLI lacks (a pause, a snooze, redo), skipped the parent's confirmation for person-only actions, measured coverage on an agent that can't be measured, and left Welcome, Needs you, Activity and Forget unspecified. This version settles each. The look the maintainer chose stays.

**Amendment (2026-12-10).** The maintainer moved the app back into 1.0, added chips and the Scorecard to 1.0, and then set the 1.0 tag within two days of 10 December, with the first run, the lesson gates, one memory, backup, Activity, the menu-bar item and notarisation in 1.x. This amendment:

*   says which parts 1.0 ships: only those whose engine work is in 1.0 and that can be built and checked by the tag ([What 1.0 ships](#what-10-ships));
*   adds the **Loadout**, where the person sees and edits their chips, as a section of its own ([Loadout](#loadout));
*   adds the Scorecard's counts to Home, a Chips section to Settings, and each session's chip to search results;
*   renames the small capsule component from "Chip" to "Badge", so "chip" means one thing in the app.

A fresh-context review of the amendment's first version found that it wrote chips with no design owning the write, rested on a Codex limit nobody had cited, and never said how a session gets its chip. This version settles each: chips.md's [Writing a chip](chips.md#writing-a-chip) owns the write, the Loadout shows only chips.md's 9 000-byte cap, and the paragraph below says what a chip is.

**Chips, in short.** A chip is a Markdown file in `$CYBER_HOME/chips/` holding the person's instructions for one kind of work. The **base** is the person's own instruction file, which every session loads; it ends with a chip menu saying which chip fits which work. A session gets at most one chip: **named** on the first line of its first prompt (`chip: craft`); its profile's or project's **default** chip, when the first prompt names none, which the person sets in `chip_defaults` or a launcher sets with `CYBER_CHIP`; **asked** for by the agent through cyber's `cyber_chip` tool; or **restored** by cyber after compaction or resume. While the Scorecard's holdout is on, half of the default picks on Claude Code and Codex are **held-out** instead ([scorecard.md](scorecard.md)). `cyber xray <session>` prints a session's chip and how it came, in those words, and `cyber stats chips` counts them ([chips.md](chips.md)).

--------------------------------------------------------------------------------

## What the app is for

Five jobs, in the order a person meets them:

1.  **Set cyber up without a terminal.** From a downloaded app to a rule the next session starts with.
2.  **See that it works.** In five seconds: is every session getting its memory, and what did cyber learn?
3.  **Find something and fix it.** Search what cyber remembers, read where it came from, undo it, and decide what waits for the person.
4.  **Change what cyber does.** Agents, sources, schedule, learning, backup.
5.  **Keep the chips in shape.** Write and edit each chip under the cap, see how many sessions each one reaches, and, once the Scorecard has a verdict, whether chips cut corrections.

Joining a team comes in 1.x, with the hub. 1.0 has no screen for it.

**What it is not:**
*   **Not a transcript reader.** Past sessions open as short excerpts around the evidence, not as full conversations.
*   **Not a notes editor.** Notes open in the person's editor. Chips are the one text the app edits ([Loadout](#loadout)).
*   **Not for agents.** Agents keep the CLI, the hooks and MCP. Nothing an agent needs is only in the app.
*   **Not a second CLI.** Every write it makes, and every list it shows, is a CLI command too ([What the app reads and writes](#what-the-app-reads-and-writes)). It has no pause, snooze or redo of its own.
*   **Not online.** It opens no network connection. Backups to a bucket go through `cyber-sync`, and updates come from the Homebrew cask or `cyber app install`.

## Principles

1.  **One sentence first.** Home and Welcome open with one sentence that answers their question ("cyber is working: 99% of sessions got their memory"). Memory, the Loadout and Activity open with their count ("45 ITEMS", "3 CHIPS").
2.  **Every number opens its evidence.** A count is a link to the list behind it, and every item in a list links to the turns it came from. The Scorecard's counts are the one exception: in 1.0 they open nothing, because scorecard.md publishes counts, not the sessions behind them ([The Scorecard on Home](#the-scorecard-on-home)).
3.  **Undo for what undoes; a confirmation for what only the person may do.**
    *   Keeping, dismissing and undoing a rule or item happen at once, with Undo in a toast and in the item's history. Each is a person-only command in the CLI; in the app the click is the person's ([Person-only actions](#person-only-actions)).
    *   A confirmation sheet, with a confirm button that is not the default, comes before each action that loosens a setting, writes outside `$CYBER_HOME`, sends data to a new place, or can't be undone: turning `Propose` on, applying a proposal, turning automatic keeping on, setting up or changing the backup, a new recovery key, forget, an undo that rewrites a note, saving or undoing a chip, and turning a Claude Code skill on or off or undoing that.
4.  **The CLI's words.** Rule, fact, decision, open work, coverage, digest, start block, proposal, person, repository, chip, skill. A person who learns them in the app can read `cyber --help`. The app's own names for three of its parts, **Loadout**, **socket** and **Instincts**, are the exception; each shows the CLI command it matches.
5.  **Calm.** The app is opened a few times a week. It shows a dot or a count only when something needs the person, never for "new things learned", and it posts no notifications.
6.  **Keyboard first.** `⌘K` searches from anywhere; every button and section has a key listed under [Keys](#accessibility-and-keys).
7.  **Honest about data.** Every action that could send something off the machine says what, where and why, before it does ([Data that leaves the machine](#data-that-leaves-the-machine)).

--------------------------------------------------------------------------------

## What 1.0 ships

> Amended by [app-system.md](app-system.md#what-changes-and-what-stays): AUTO-KEEP is hidden until automatic keeping ships, and the 1.0 tag waits for that document's app pull requests and an empty debt file, not two days.

1.0 ships only the parts whose engine work is in 1.0, built and checked by the tag: coverage and delivery, rules as the lessons store keeps them today, chips with the Loadout, and the Scorecard's counts. A part that depends on work moved to 1.x (the first run, the lesson gates' digest, one memory, backup, memory beyond corrections, automatic keeping) moves with it. Each row below that names a 1.x item overrides the sections after it. The last column says what a 1.0 part shows if the pull request it reads hasn't merged by the tag: less, never a guess.

| Part | In 1.0 | In 1.x, with | If its PR misses the tag |
|---|---|---|---|
| **Welcome** | Not in 1.0. A home is set up with `cyber setup` in a terminal; with no hooks installed, Home's sentence says "cyber is not working" and its button shows the command | Every step, from `cyber_core::onboard` (the first run) | — |
| **Home** | The lead tile; Start block; Needs you with three items (rules waiting, add a model, a hook failing); This week from the lessons store ([Home](#home)); the tall tile with Repeats avoided, the Scorecard block (1.0 or 1.0.x, with scorecard.md's PR 4) and the Hooks badge | The auto-keep switch (automatic keeping); the Backup badge and the backup items in Needs you (backup); proposals, merges and contradictions (memory beyond corrections); "Automatic keeping was turned off"; This week from the digest (the lesson gates) | The Scorecard block is hidden (scorecard.md's PR 4) |
| **Memory** | Rules only, in the states In use, Waiting and Retired (mapped from the lessons store below), with their evidence, keep, edit and keep, dismiss and undo | Facts, decisions, open work, Stale and proposals (memory beyond corrections) | — |
| **Loadout** | The socket board, the editor, saving and undoing a chip through the confirmation sheet, each chip's size against the cap | (none) | Without chips.md's PR 8: the read-only view with **Open in editor**, and the Loadout writes nothing. Without its PR 6: no session counts on the sockets |
| **Search** | Rules, notes and sessions, each session with its chip | Memory items | Without chips.md's PR 6: no chip on a session |
| **Settings** | General (launch at login, appearance), Agents, Learning (the model command), Schedule, Instincts, chips and skills (the base, the holdout, chips and their defaults, Claude Code's and Codex's skills, and the switch for Claude Code's personal skills), Advanced | The menu-bar switch and Run Welcome again; Memory sources; automatic keeping; the nightly call budget; Backup; changing the holdout or the default chips from the app; Codex's skill switch; repository skills and other agents' skills; the skills a chip expects | Without skill-toggles.md's PR 1: no switch; the skills are listed read-only with "Use `/skills` in Claude Code" if its read path (`skills::installed`) merged, and the Skills part is hidden if not. Without scorecard.md's PR 4: no holdout row |
| **Activity** | Not in 1.0 | Activity, with the digest | — |
| **The menu-bar item** | Not in 1.0; closing the window quits the app | The menu-bar item | — |
| **Flows** | F3 (its 1.0 path), F4, F6, F9 (rules only), F11, F12 (1.0 or 1.0.x) | F1, F2, F5, F7, F8, F10 | F11 is done in the person's editor (chips.md's PR 8); F12 waits for scorecard.md's PR 4 |
| **Release** | Built from the repository and ad-hoc signed; it uses the `cyber` that `install.sh` or Homebrew installed and bundles none | The signed, notarised download, the cask, `cyber app install` and the bundled engine (notarisation) | — |

**Memory's states in 1.0** come from the lessons store's own (`Status` in `crates/cyber-core/src/lessons.rs`):

*   `Kept` → **In use**;
*   `Pending` → **Waiting**;
*   `Dismissed`, including a rule undone after it was kept (`cyber lessons undo` marks it `Dismissed`) → **Retired**;
*   `Declined` and `Rejected`, drafts the checks turned away before the person saw them → not shown.

## Information architecture

```text
┌ Window ──────────────────────────────────────────────────────────────────┐
│ ● ● ●  cyber     ( HOME · MEMORY · LOADOUT · SETTINGS )         (⌕) (bell) │
│ ┌ lead tile ──────────────────────────────┐ ┌ tall tile ───────┐          │
│ │                                         │ │                  │          │
│ └─────────────────────────────────────────┘ │                  │          │
│ ┌ tile ───────┐ ┌ tile ───────┐ ┌ tile ───┐ │                  │          │
│ └─────────────┘ └─────────────┘ └─────────┘ └──────────────────┘          │
└───────────────────────────────────────────────────────────────────────────┘
   ⌘K search over memory, notes and sessions       Menu-bar item: status
```

*   **A top bar, not a sidebar.** The traffic lights and the name sit on the left, a capsule of four sections in the middle, and two round buttons on the right: search (`⌘K`) and the bell. The bell carries a lime dot when something needs the person; clicking it opens Home and moves focus to Needs you.
*   **Home:** the dashboard. Is it working, what needs me, what changed this week.
*   **Memory:** everything cyber remembers, filtered by kind, scope and state, with search, detail, and the decisions that wait for the person.
*   **Loadout:** the person's chips on a socket board, the editor, and each chip's size against the cap ([Loadout](#loadout)).
*   **Activity (1.x):** the digest, day by day. Home's "This week" tile opens it. When it comes, it sits between Loadout and Settings and takes `⌘5`.
*   **Settings** is the last section (`⌘,` or `⌘4` opens it), not a separate window.
*   **Welcome (1.x)** is not a section. On first launch it takes the window, and the capsule shows its steps instead of the sections. It can be run again from Settings › General (**Run Welcome again**), which starts on Hello; on a home that is already set up, Install to Index show what exists, and Draft is the first step that changes anything.
*   **The menu-bar item (1.x)** is on by default (Settings › General has the switch). It shows the status, 14 days of coverage, three counts and **Open cyber**.
*   **The window's life.** Closing the window leaves the app in the menu bar when the item is on, and quits it when the item is off. The app has a Dock icon while a window is open. With the item off, the app is reopened from the Dock, Spotlight or Launchpad. 1.0 has no menu-bar item, so closing the window quits the app.

**Why the Loadout is a section, not part of Memory.** Memory holds what cyber learned from the person's sessions: each item has evidence, a history, a delivered row and an undo, and the person decides on it. A chip is none of that. It is a file the person writes, edits and fits under limits, and its question is "does it fit and does it help", not "is it true". Putting chips in Memory would give them rows with no evidence and an Undo that restores text rather than reversing a decision, or give Memory an editor it otherwise doesn't need. In 1.0 the capsule still has four sections, because Activity waits for 1.x.

--------------------------------------------------------------------------------

## Flows

### F1. First launch

```text
Hello ─► Install ─► Detect ─► Index ─► Draft ─► Keep ─► Deliver ─► Schedule ─► Home
  │                  │          │ Skip drafting ─────────────►│          │ Skip schedule ─► Home
  │                  │          │ no model command ─► Home, "Add a model to draft rules" in Needs you
  │                  │          │ no corrections ────────────►│
  │                  │          └─ Stop drafting (on Draft) ─► Keep
  │                  └─ Restore a backup (in a terminal) ─► Home
  └─ Skip setup, on Hello, Install or Detect ─► Home, with Set up Cyber
A home already set up (from the CLI or a restore) opens on Home.
```

The steps are the parent's [first run](cyber-1.0.md#install-and-the-first-ten-minutes-first-runmd), through `cyber_core::onboard`, with the same names. Quitting at any step resumes there. Hello is the app's opening screen and is not a step of `onboard`: it shows when `onboard` has not started, and a skip on it is recorded through `onboard` like any other. [Welcome](#welcome) gives each screen.

### F2. The weekly glance

Menu bar: the status dot → the panel ("cyber is working", 14 days of coverage, kept 3) → **Open cyber** → Home. Home's sentence says whether anything needs the person. If nothing does, there is nothing to do.

### F3. Undo something cyber learned

**In 1.0,** with no Activity and no automatic keeping: Home, "This week" → **Kept 1** → Memory, on In use, newest change first → the row "Run migrations before tests" → its evidence → **Undo** → the rule moves to Retired (the store marks an undone rule `Dismissed`), and a toast says "Undone. Same as `cyber lessons undo 01JEXAMPLE…`".

**In 1.x:** Home, "This week" → **Kept by cyber 3** → Activity, filtered to automatic keeps in the last 7 days → the row "Run migrations before tests" → Memory opens on it → its evidence (three quoted corrections, each with session, agent and date) → **Undo** → the item shows "Undone" in its history, and a toast says "Undone. Same as `cyber lessons undo 01JEXAMPLE…`". Undoing an undo is keeping the rule again, from its Waiting state.

### F4. Find something

`⌘K` → type "migrations" → results grouped: Memory (2), Notes (1), Sessions (6), at most 5 a group with **Show all** → `↵` on a fact → Memory opens on it → "From session 4f2a…, Claude Code, 2 Dec" → **Show turns** opens the excerpt around the evidence in a sheet.

### F5. Apply a proposal to an agent file

Home, Needs you: "2 proposed edits to CLAUDE.md" → **Review** → the proposal sheet: the diff (`DiffView`, unified), the reason for each hunk and its evidence → **Apply** (applies the whole proposal; Return does not press it) or **Not now** (closes the sheet; the proposal stays in Needs you). After Apply, a toast with Undo.

### F6. Fix a coverage gap

Home's lead tile: "99% of sessions got their memory", a red ring in the coverage field, and "1 started without memory: the Claude Code profile work2 has no hook." → **Install hook in work2** → toast "Installed. The next session in work2 gets its memory." The line and its button go when a session in work2 is delivered.

### F7. Change a setting only the person may change

Settings › Memory sources → "Claude Code memory, work profile" `Read` → `Propose` → a confirmation sheet: "cyber will propose fixes to this file. Nothing in it changes until you apply one." → **Turn on proposals** (not the default button) → the setting applies. The same change from an agent, through `cyber memory sources`, is refused.

### F8. Set up the backup

Home, Needs you: "No backup yet" → **Set up** → a sheet: where (a folder, or an S3-compatible bucket with its endpoint, name and access keys) → what will be sent and where → **Set up backup** → the recovery key, shown once as 12 words, with **Print…** and **I stored it** → the first backup runs in the background, and a toast says when it is done. Settings › Backup shows it from then on. The fields and checks are `backup.md`'s.

### F9. Decide what waits

Home, Needs you: "2 rules wait for you" → **Review** → Memory, filtered to Waiting → the first item: its text, its evidence, and why it waited ("names a command: `docker`") → **Keep**, **Edit and keep** or **Dismiss** → the next one. A merge or a contradiction upkeep found shows in the same list as a proposal, with **Apply** (behind the confirmation sheet when it changes an agent file) or **Dismiss**.

### F10. Forget a session

Memory, an item's evidence → **Show turns** → the excerpt sheet → **Forget this session…** → a confirmation sheet that lists what will be removed (the session in the index, everything derived from it, its copies in the backup) and what cyber can't reach (notes already committed, copies outside cyber), with a checkbox **Also delete the agent's own transcript** → **Forget** (not the default button) → a progress line while the backup is rewritten → the report, as `cyber forget` prints it. Forget has no undo, and the sheet says so.

### F11. Fit a chip under the cap

Loadout → the socket **A architect** prints "Over the cap" and "9 120 / 9 000 B" (another editor saved it; cyber never writes a chip over the cap) → select it → the editor opens on its text (`chips::read_for_edit` reads a chip up to 64 KiB for editing; a larger one shows **Open in editor** instead), with the fraction above it and **Save** disabled, saying why → cut a section → the fraction changes as the person types, and the editor's title prints "Unsaved" → **Save** (`⌘S`) → the confirmation sheet: "Write chip architect: 9 120 → 8 730 bytes of 9 000, 4 lines changed. This save can't be undone: the chip on disk is over the cap." → **Write chip** (not the default button) → the socket prints "Fits". No Undo is offered: chips.md keeps no undo record for a save that replaced a chip over the cap ([Editing a chip over the cap](chips.md#editing-a-chip-over-the-cap)). Same as `cyber chip write architect --from <file>`.

### F12. Read the Scorecard

In 1.0 or 1.0.x, with scorecard.md's PR 4. Home, the tall tile's Scorecard block: "Holdout on" (the first day an arm was logged in its hover text), the compared sessions in each arm, the crossovers, "Enough sessions: not yet", and the top chips' rows → **By chip** opens a sheet with each chip's default picks in each arm and its named picks, as counts that open nothing. 1.0 shows no ratio and no verdict ([scorecard.md](scorecard.md#the-rule)).

--------------------------------------------------------------------------------

## Screens

### Welcome

> Rewritten on 2026-12-12 to set the pacing: one decision per step, in one frame. It replaces the earlier two-tile layout, its table and its mockup. The engine's side of this change is in the parent's [first run](cyber-1.0.md#install-and-the-first-ten-minutes-first-runmd) (its 2026-12-12 amendment). Welcome ships in 1.x ([decision 17](#decisions)).

Welcome walks a person through the parent's seven steps, after an opening screen, **Hello**. Each step asks one thing. The order of the moves was studied from public recordings of another app's first launch; none of its look, words or art is used.

**The rules.**

1.  **One decision per step, in one frame.** A headline of at most five words, at most two sentences, one group of controls, and two buttons in fixed places at the foot of the decision column: the Primary on the trailing edge and, on a step that writes, installs or sends, its **leave** button before it. Both are verb and object, at most three words. The leave button is `Secondary`, so it has the same height and frame as the Primary and is never below the fold. Any other action sits in the evidence, as a row action or a Quiet line.
2.  **The first screen waits for the person.** Hello's headline, sentence and button arrive once, in that order, then nothing moves until a press: no loop and no moving background. The button can be pressed from the first frame.
3.  **A choice shows its result in the same frame.** Ticking an agent changes the total beside it before the next paint; keeping a rule adds it to the start block's preview at once.
4.  **Every default is chosen and visible.** The agents found are ticked; Deliver ticks the agent used most. Each is one press from undone. A step with nothing chosen disables its Primary and says why in its sentence.
5.  **The wait hides inside the next question.** Indexing starts, into a scratch index, while the person reads Detect's list. Index shows quotes as they are counted, under the heading "Quotes so far", and shows the ranked three once the last 30 days are counted ([Index, step by step](#index-step-by-step)).
6.  **Every step that writes, installs or sends can be declined in place,** with its leave button. Nothing is required to reach Home, and there is no account.
7.  **The smallest commitment first.** Deliver starts with hooks for one agent, the one used most; the others are a tick away.
8.  **It ends on the real thing.** The last press opens Home with the kept rules in it and the start block's first line.

**The frame.** Under the step capsule (`Install · Detect · Index · Draft · Keep · Deliver · Schedule`, sentence case, finished steps carry a dot), the left two thirds hold the **evidence**: what Cyber found, in the person's own words and numbers, led by at most one hero number in Geist with tabular digits. The right third is the **decision column**: headline, sentence, the controls, the consent note where the step sends data, and the two buttons along its foot. The panels follow [app-console.md](app-console.md): greys, a hairline, 10 point corners, `bright` for the one Primary, state colour only on dots, no wash and no gradient.

At the window's minimum (880 × 600) the column keeps 300 points and the evidence takes the rest. The column never scrolls: its sentence wraps, and its consent note and buttons stay pinned to its foot. The evidence scrolls inside its panel.

| Step | Headline and sentence | Evidence | Primary · leave | Leaving |
|---|---|---|---|---|
| **Hello** | "Teach your agents." "Cyber reads your coding agent sessions on this Mac and turns what you keep correcting into rules. Nothing leaves this Mac until you press Draft rules." | The step capsule, with no step marked | **Set up Cyber** · **Skip setup** | **Skip setup**, below |
| **Install** | "Add Cyber to your terminal." "It goes in one folder, and your shell finds it there." | Where the engine goes ([The engine the app uses](#the-engine-the-app-uses)), the version and its checked signature; the `PATH` line in Geist Mono when `~/.local/bin` is not on it | **Add to terminal** · **Skip setup** | As Hello |
| **Detect** | "Which agents to read?" "Cyber found 3 agents and 1 240 sessions on this Mac. Untick any to leave them out." | The agents and profiles as ticked rows, each with its sessions and date span; the hero total of sessions changes as a row is ticked; a Quiet line, **Restore a backup**, which shows the `cyber restore` command to run in a terminal and waits for the restored home | **Read sessions** · **Skip setup** | Unticking every row disables the Primary, and the sentence says "Tick one agent to read." |
| **Index** | Counting: "Counting your corrections." "Read 480 of 1 240 sessions." Then: "Your repeated corrections." "You corrected your agents 212 times in 30 days. The three you repeated most:" | The quotes from the person's sessions, each with its count, last date and agents; the hero total of corrections; the corrections per agent, one row each | **Draft rules** · **Skip drafting** | **Skip drafting** goes to Deliver, since a start block still helps, and Home lists "Draft rules" in Needs you |
| **Draft** | "Drafting rules." "About 9 calls to claude -p, one at a time." | Each draft as it arrives, with the reviewer's verdict; rejections with their reasons | **Review drafts** · **Stop drafting** | **Stop drafting** ends the calls in flight, keeps the drafts already confirmed, and goes to Keep |
| **Keep** | "Keep these rules?" "You decide each one; a dismissed draft is not asked again." | One confirmed draft at a time with its evidence and "2 of 5" (of the drafts confirmed); its Dismiss (a leading ✕), **Edit**, and **Keep** in its row, as app-system.md places a waiting rule's; beside it, the start block as the next session will get it, growing as rules are kept | **Review hooks** · none: each draft is decided in its row | Drafts left unreviewed stay in Needs you |
| **Deliver** | "Start with one agent?" "Hooks add the start block to each new session. Cyber writes only the files listed." | One ticked row per agent read, the agent used most ticked and the others not; under each, the files its hooks write; the exact start block | **Install hooks** · **Skip hooks** | Agents left unticked are recorded as declined, not as missing ([Deliver's choice](#delivers-choice)). **Skip hooks** goes to Schedule |
| **Schedule** | "Run every night?" "At 03:30, while this Mac is awake." | The time picker; "Undo a rule from Memory"; "Remove Cyber with `cyber hooks uninstall` and `cyber schedule uninstall`", with a Quiet Copy inside Details | **Run nightly** · **Skip schedule** | Both open Home; **Skip schedule** says the switch is in Settings › Schedule |

*   **Skip setup** is the leave button on Hello, Install and Detect. It asks `onboard` to record the skip ([the parent's amendment](cyber-1.0.md#install-and-the-first-ten-minutes-first-runmd)) and opens Home. It stops Detect's read and deletes its scratch parts, writes no config and installs no hooks; an engine that Install already placed, and its `bin-path`, stay. Home then shows its first-open state ([CUJ 4](app-system.md#cuj-4-the-first-open)) as written, whose one action, the next step, is **Set up Cyber**: it reopens Welcome where it stopped (on Hello if no step was done). Welcome does not open by itself again. **Run Welcome again** in Settings starts on Hello.
*   **Draft sends nothing earlier.** Redacted turns go to the person's model provider only after the press on Index's **Draft rules**. The consent note above that button says: "Next, Cyber drafts rules with claude -p: about 9 calls. The redacted turns go to your model provider and nowhere else. Drafts can be wrong, and redaction is pattern matching." The command shown is the person's `model_command`, set in Geist Mono, and the number of calls is `onboard`'s estimate.
*   **Branches.** No agents found: Detect says which folders it looked in and offers **Look again**. No corrections: Index says so and goes to Deliver. No model command found: Index stops with the commands Cyber looks for, and Home lists "Add a model to draft rules". A model call fails: Draft shows the error, keeps what was drafted, and offers **Try again**. Every draft rejected: Keep says so and goes to Deliver.
*   **Keys and focus.** A step ignores clicks and keys until `motion.step` has finished, so a double click can't press the next step's button. On Hello, Install, Detect and Keep, focus starts on the Primary and Return presses it. On Index, Deliver and Schedule, whose Primary sends data, writes hooks or installs a schedule, Return presses nothing and focus starts on the evidence: the Primary needs a click, or Space on it. Draft rules enabling does not move focus. Esc closes a sheet first, then goes back one step, but never back to Detect once **Read sessions** is pressed, nor past Draft, Deliver or Schedule once done (their effects stay, and Settings changes them). On Hello, Esc does nothing. VoiceOver announces "Step 3 of 7, Index" and the headline when a step arrives.

#### Index, step by step

*   **One read, in one child.** When Detect appears, the app starts the read as a [long job](#long-jobs): one `cyber` child, holding the ingest lock, reading every agent it found, newest sessions first, redacting on ingest as every read does. Until **Read sessions**, each agent goes into its own scratch part, and nothing reaches the index. **Read sessions** commits the ticked agents' parts, deletes the others at once, and from then on the same child writes the ticked agents straight to the index.
*   **Leaving before the commit.** **Skip setup** or Esc back to Install stops the child and deletes every scratch part. A quit stops it too; the next launch deletes scratch parts left behind once it holds the ingest lock, and Detect starts the read again.
*   **After the commit,** the read is an ordinary long job: a quit lets it finish, as Long jobs says, and Welcome resumes at Index. **Skip drafting** does not stop it; Deliver and Home show it running.
*   **Quotes so far.** While the last 30 days are counted, the evidence lists repeated corrections in the order they were found, at most five, each with its count rolling up. Rows are only added below; none moves. The list's heading says "Quotes so far". The Primary is disabled, and the column's sentence counts the sessions read.
*   **The ranked three.** Since the newest sessions are read first, the last 30 days are final before the rest of the history. Then the list is replaced once, in one cross-fade, by the three most repeated in those 30 days, with the final total in the sentence. From there no row changes.
*   **The rest of the history.** Older sessions keep being read behind the ranked three. **Draft rules** is enabled when the whole read is done, and until then the sentence under the three says how far it is ("Reading older sessions: 2 of 5 years").
*   **The two-second target.** The first quote is a target, not a promise on screen: `scripts/first-run-check.sh` ([the parent's measure](cyber-1.0.md)) times it on the synthetic home and on a 2 GB history. If it is missed, the screen is the same, only slower to fill.

#### Deliver's choice

*   **One agent first.** `onboard`'s Deliver step takes the ticked agents and installs each one's hooks in its profiles that Detect kept, never in one left out; the app writes no hooks file itself, and [Invariant 7](../site/src/architecture.md) is unchanged.
*   **Declined is not missing.** An agent left unticked is recorded by `onboard` as declined. Home's hooks reading counts only the agents not declined, so one agent by choice reads as covered, and Needs you does not list the others. Settings › Agents shows each declined agent as it shows any agent without hooks, with **Install**.
*   **Unticked at Detect** means left out: the agent's folder goes to `exclude_roots` in `config.toml` when **Read sessions** is pressed, so the nightly read leaves it out too, and Deliver does not list it. Settings › Agents lists it as left out, with **Include**, which removes it from `exclude_roots`.

**Motion.** Three moves, each caused by a press or by the window opening, each playing once, built from the durations in `tokens.rs`. Reduce Motion replaces each as its column says.

| Move | Token | Motion | Reduce Motion |
|---|---|---|---|
| Hello's arrival | `motion.arrive` | Headline, sentence, button, 80 ms apart, each over `SHEET_IN` (220 ms) from a 6 point blur and transparent to sharp. Where Rune cannot blur text, the same timing with opacity and a 4 point rise | All at once |
| A step to the next | `motion.step` | The column's contents and the evidence slide 24 points toward the leading edge and fade over `SLIDE_QUICK` (120 ms); the next step's arrive from the trailing edge over `SHEET_IN`. The capsule, the frame and the button places do not move. Esc back reverses the direction | Instant |
| A quote added in Index | `motion.appear` | The new row fades in over `SHEET_OUT` (150 ms) at the end of the list; the swap to the ranked three is one cross-fade of the same length | At once |

A total or a preview changes in the same frame as the tick; a number rolls as on Home. Every other page keeps switching at once, as [app-console.md](app-console.md) decides: these three are [decision 26](#decisions), not a precedent. The first Welcome pull request proves Rune can draw a blurred text layer at 60 frames a second; if it can't, the fallback above ships. Headless renders show each step at rest.

**The mockup.** Index at 1 100 × 720, with the ranked three:

```text
 ( • Install · • Detect · [Index] · Draft · Keep · Deliver · Schedule )
 ┌─────────────────────────────────────────────┐ ┌──────────────────────────────┐
 │  212  corrections in 1 240 sessions         │ │ Your repeated corrections    │
 │  Claude Code 131   Codex 58   Cursor 23     │ │                              │
 │ ┌─────────────────────────────────────────┐ │ │ You corrected your agents    │
 │ │ "no, run the migrations first" 11 times │ │ │ 212 times in 30 days. The    │
 │ │  Claude Code, Codex · last on 3 Dec     │ │ │ three you repeated most:     │
 │ ├─────────────────────────────────────────┤ │ │                              │
 │ │ "use pnpm here, never npm"      7 times │ │ │ ⓘ Next, Cyber drafts rules   │
 │ ├─────────────────────────────────────────┤ │ │ with claude -p: about 9      │
 │ │ "don't push to main"            5 times │ │ │ calls. The redacted turns go │
 │ └─────────────────────────────────────────┘ │ │ to your model provider and   │
 │                                             │ │ nowhere else. Drafts can be  │
 │                                             │ │ wrong, and redaction is      │
 │                                             │ │ pattern matching.            │
 │                                             │ │                              │
 │                                             │ │ [Skip drafting] [Draft rules]│
 └─────────────────────────────────────────────┘ └──────────────────────────────┘
```

**What Welcome needs from elsewhere.**

*   From `onboard` (the parent's 2026-12-12 amendment): the scratch index and the included set; index events (a running count, each candidate and its count, the 30-day result, done); Deliver taking a list of agents and recording the rest as declined; a recorded skip; and a read of the start block for a set of rules, for Keep's preview.
*   From Settings › Agents: a left-out state with **Include**, and declined agents shown as agents without hooks.
*   From the app: the three motion tokens, built on existing durations; no new dependency, colour or typeface. [Rune](https://github.com/anomalyco/rune) and Geist are what the screens use.

### Home

A bento grid: one lead tile, three small tiles under it, one tall tile on the right. The drawing shows Home as it is in 1.x; in 1.0 the tall tile holds the Scorecard where the auto-keep switch is, and the backup items and badge are absent ([What 1.0 ships](#what-10-ships)).

```text
 ┌ CYBER IS WORKING ─────────────────────────────────┐ ┌ LEARNING FROM ────────┐
 │ 99% OF SESSIONS GOT THEIR MEMORY    ┌ acme/api ─┐┌─│ │ 4 AGENTS · 2 REPOS    │
 │   ·  · ◉ ·  ·  ✚ TODAY               │ 23 rules  ││ │ │                       │
 │ · ·· ·· ·· · ○ ·                     │ 214 sess. ││ │ │   (the Cyber mark)    │
 │ ··············                       │ Cl Cx Cu  ││ │ │                       │
 │ 100 sessions in 14 days, one dot     │ [OPEN]    ││ │ │ AUTO KEEP (⏻) ON|OFF  │
 │ each. 1 started without memory…      └───────────┘└─│ │                       │
 │                    [ INSTALL HOOK IN WORK2 ]        │ │   ╭── 11 ──╮  REPEATS │
 └─────────────────────────────────────────────────────┘ │   of 13      AVOIDED │
 ┌ START BLOCK ─┐ ┌ NEEDS YOU   ● 2 ─┐ ┌ THIS WEEK ─────┐ │                       │
 │  ┌──────┐    │ │ 2 proposed edits │ │ Kept by cyber 3│ │                       │
 │  │1.9 KB│    │ │ to CLAUDE.md     │ │ Kept by you   1│ │ Hooks 6 agents ·      │
 │  └──────┘    │ │ [REVIEW]         │ │ Reverted      1│ │ Backup 9 days ago     │
 │ Budget 2.3 KB│ │ No backup, 9 days│ │ Went stale    1│ │                       │
 │ [DETAILS ›]  │ │ [BACK UP NOW]    │ │ Retired 1 · Waiting 2│                   │
 └──────────────┘ └──────────────────┘ └────────────────┘ └───────────────────────┘
```

**The status sentence**, first match wins:

| State | When | First line (lime, or muted when not working) | Second line |
|---|---|---|---|
| **Engine too old** | `format.json` is newer than the app's engine | cyber needs an update | "This home was upgraded by cyber <version>. Update the app." |
| **Error** | The last ingest or nightly run failed, or the index can't be opened | cyber hit a problem | The error in one sentence and its fix, with **Copy diagnostics** |
| **Not working** | No hooks installed, or the coverage row is Problem (below 90% with at least 20 eligible sessions) | cyber is not working | Why, with the fix as the tile's button |
| **Indexing** | An ingest is running | cyber is reading | "Indexing 1 240 new sessions", a progress bar; data shown is from before |
| **Working** | Otherwise | cyber is working | "<rate> of sessions got their memory" |

What needs the person doesn't change the sentence: it shows in Needs you and on the bell.

*   **The lead tile's coverage field** shows exactly `cyber doctor --coverage`'s report for 14 days: one column per day, one dot per eligible session, at most 15 a column (a busier day shows its count above the column). A red ring is a miss; a ringed lime node above a column is a day cyber kept a rule; the cross marks today. Agents outside Goal 1's target (Cursor, Muse, Command Code) are not dots; they are listed under the field as "not measured". When a miss has a fix, the fix is the tile's button.
*   **Repository cards** sit in the lead tile, one per repository with a session in the 14 days, most recent first, scrolling sideways. Each shows the repository rules in use (person rules not counted), sessions in the 14 days, sessions today, and the agents seen (Cl Claude Code, Cx Codex, Ge Gemini CLI, Cu Cursor, Oc OpenCode, Ds dsh). **Open repository** opens Memory filtered to it. With no repository, there are no cards.
*   **Start block** shows the largest start block delivered in the 14 days, from the hook log, against `budget_bytes`. **Details** opens a sheet with that block's text and its parts' sizes.
*   **Needs you** lists what only the person can do. When it is empty, the tile says "Nothing needs you".

    | Item | Shown when | Button | Clears when |
    |---|---|---|---|
    | Proposed edits to a file | A proposal waits | **Review** (F5) | Applied or dismissed |
    | Rules or items wait for you | A lesson or item is Waiting | **Review** (F9) | None waits |
    | Merges and contradictions to decide | Upkeep proposed one | **Review** (F9) | None waits |
    | Add a model to draft rules | No model CLI found | **Show commands** | A model CLI is found |
    | No backup yet / no backup for N days | No backup set up, after the first rules are kept / the last snapshot is older than 3 days | **Set up** (F8) / **Back up now** | A snapshot succeeds |
    | Store your recovery key | The person hasn't confirmed storing it | **Show it again** is not offered; **New recovery key…** | Confirmed, or a new key is stored |
    | Automatic keeping was turned off | The brake fired | **Review reverts** (Activity, filtered) | Turned back on, or dismissed |
    | A hook is failing | `error` outcomes in the hook log in the last day | **Repair** | A clean run |

    Items are ordered as in the table; the tile shows three and **All N**. The bell's dot and the menu bar's count are this list's length.
*   **This week** counts the last 7 days from the digest: kept by cyber, kept by you, reverted, went stale, retired, waiting. Each number opens Activity, filtered to it. **In 1.0** there is no digest, no Activity and no automatic keeping, so the tile counts from the lessons store: **Kept**, rules whose `kept.at` is in the last 7 days (kept in a session or in the app); **Waiting**, rules `Pending` now; **Retired**, rules `Dismissed` whose `updated` is in the last 7 days. Each number opens Memory on the state of that name (In use, Waiting, Retired), newest change first.
*   **The tall tile**:
    *   "Learning from N agents · M repositories": agents and repositories with a session in the 14 days.
    *   **Auto keep**, the switch for `auto_keep`. Turning it off is immediate; turning it on is person-only and takes the confirmation sheet. When the brake turned it off, the switch says "Off: 2 of 6 automatic keeps were reverted".
    *   **Repeats avoided**: of this week's sessions a rule applied to, how many did not see its correction again. It shows only once the Stage 2 audit has passed (the parent's Goal 8); until then the gauge reads "Not measured yet", and with no session a rule applied to, "No rule applied this week".
    *   **The Scorecard,** while the chips folder exists and once scorecard.md's PR 4 is merged, in 1.0 or 1.0.x ([The Scorecard on Home](#the-scorecard-on-home), [the cut line](scorecard.md#the-cut-line)). In 1.0 it takes the auto-keep switch's place, below Repeats avoided.
    *   At its foot, two badges: **Hooks** (agents with hooks installed; ok when every agent found has one, warn when one lacks it, bad when the coverage row is Problem) and **Backup** (age of the last snapshot; ok under 2 days, warn up to 3, bad beyond or failing). 1.0 shows Hooks only.

#### The Scorecard on Home

The Scorecard asks whether chips cut corrections. While its holdout is on, half of the sessions that would get a default chip run on the base alone, and the two halves are compared once enough sessions have come in ([scorecard.md](scorecard.md)). In 1.0 the app shows its counts only, from `cyber_core::scorecard`, the model `cyber stats scorecard --json` prints ([scorecard.md](scorecard.md#cyber-stats-scorecard)). It shows no correction rate, ratio or verdict: scorecard.md holds those back until the verdict is due, so the person, who also labels the sample, can't watch the result move, and its verdict comes in 1.x.

```text
 ┌ SCORECARD ─────────── HOLDOUT ON ┐
 │ Compared   chip arm     104      │
 │            holdout       98      │
 │ Crossovers                7      │
 │ Enough sessions   not yet        │
 │ ○ C craft       51 · 49          │
 │ △ A architect   12 · 15          │
 │ □ O ops         30 · 28          │
 │ + 2 more            [ BY CHIP › ]│
 └──────────────────────────────────┘
```

*   **The head line:** "Holdout on", with the first day an arm was logged in the tile's hover text, or "Holdout off".
*   **Compared,** per arm: the sessions scorecard.md compares (every eligible session with an arm, whatever happened after the draw), in tabular digits. **Crossovers:** held-out sessions that got a chip another way; they stay compared. **Enough sessions:** "yes" or "not yet", from the pooled SE ([scorecard.md](scorecard.md#how-many-sessions-and-where-the-number-comes-from)).
*   **One row per chip,** at most three, the chips with the most default picks first: its mark and name ([Telling chips apart](#telling-chips-apart)), then its default picks in each arm. The rest are in **By chip**, behind "+ N more".
*   **By chip** opens a sheet with every chip's default picks in each arm and its named picks (never held out), as counts. In 1.0 no number on the tile or the sheet opens anything (the exception to Principle 2): scorecard.md's model has counts, not the sessions behind them, and a list of sessions by arm is the comparison its [Blinding](scorecard.md#blinding) asks the person not to make while the comparison runs.
*   **Holdout off:** the tile says "Holdout off", one sentence ("Turn it on in a terminal to start the comparison.") and the command, `cyber config set scorecard_holdout on --yes`, with **Copy**. Settings › Chips shows the same.
*   **With no chips folder** the tile isn't shown.

### Memory

Three tiles: filters, the list, the selected item.

```text
 ┌ KIND ────────┐┌ 45 ITEMS ──────────────────────────┐┌ RULE · acme/api · ● From you ──┐
 │ [All      45]││ EVERYTHING CYBER REMEMBERS          ││ Run migrations before tests    │
 │  Rules    23 ││ ( ⌕ Search memory             ⌘F )  ││ Kept by cyber on Sat, after a  │
 │  Facts    14 ││ [RULE Run migrations before…   ● ]  ││ second model checked it.       │
 │  Decisions 6 ││  FACT Integration tests need db     ││ EVIDENCE, IN YOUR WORDS        │
 │  Open work 2 ││  RULE Use pnpm here, never npm   ●  ││ ┌"no, run the migrations first"┐│
 │  Proposals 2 ││  DEC. Payments stay on Stripe    ●  ││ └Claude Code 4f2a… 2 Dec TURNS ┘│
 │ SCOPE        ││  OPEN Migration 0042 not run        ││ DELIVERED ●●●●●●●●●●●●●●○○     │
 │  Person …    ││  …                                  ││ HISTORY Drafted─Checked─Kept   │
 │ STATE        ││                                     ││ (UNDO)          (COPY COMMAND) │
 └──────────────┘└─────────────────────────────────────┘└────────────────────────────────┘
```

*   **Filters.** One choice per facet; facets combine. Counts are for the current choice in the other facets.
    *   **Kind:** All (rules, facts, decisions and open work), each kind, and **Proposals** (agent-file proposals, merges and contradictions), which All doesn't include.
    *   **Scope:** Person, and each repository or workspace.
    *   **State:** In use, Stale, Waiting, Retired. Superseded items are Retired with that reason. The default is In use and Waiting; Retired shows only when chosen. Unverifiable is a mark on an In use item, not a state.
*   **Search** (`⌘F`) filters this list in place. `⌘K` searches everything ([Search](#search)).
*   **The list** sorts by last change (default), kind or sessions confirming. A lime dot marks items whose evidence includes a turn the person typed: rules and decisions.
*   **The detail tile**: evidence quoted in the person's words (**Show turns** opens the excerpt sheet); **Delivered**: one dot per session in scope in the last 14 days, at most 30, filled when the item was in its start block and hollow when it was cut for budget; **History**: drafted, checked, kept (by whom), marked stale, superseded, retired, undone, each dated.
*   **Actions by state:**

    | State | Actions | CLI |
    |---|---|---|
    | In use | **Undo**, **Copy command** | `cyber lessons undo <id>` or `cyber memory undo <id>` |
    | Waiting | **Keep**, **Edit and keep**, **Dismiss** | `cyber lessons keep <id> [--text …]`, `dismiss <id>`; `cyber memory keep|dismiss <id>` |
    | Stale | **Undo the mark**, **Retire now** | `cyber memory undo <id>`, `cyber memory retire <id>` |
    | Retired | **Copy command** | — |
    | Proposal | **Review** (the proposal sheet), **Dismiss** | `cyber memory apply|dismiss <id>` |

    **Copy command** copies the CLI command that does the same, so the person can run it or read it.

### Loadout

> Amended by [app-system.md](app-system.md#what-changes-and-what-stays): with chips off, first use is a `FirstUse` block, "Chips are off", with Turn on chips, not faint sockets.

Where the person sees their chips and edits them under the cap. Two tiles: the socket board on the left, the selected chip's editor on the right. "Loadout" and "socket" are the app's own words (Principle 4); the board's title shows `cyber chip list` on hover, and the editor's title `cyber chip show <name>`.

```text
 ┌ 3 CHIPS ─────────────────────────────┐ ┌ ○ C CRAFT ──────────────── UNSAVED ┐
 │ ┌ ○ C ─────────┐ ┌ △ A ─────────┐    │ │ 3 590 / 9 000 B                    │
 │ │ craft        │ │ architect    │    │ │ ┌────────────────────────────────┐ │
 │ │ 3 412/9 000 B│ │ 9 120/9 000 B│    │ │ │ # Craft                        │ │
 │ │ UNSAVED      │ │ OVER THE CAP │    │ │ │ UI work: native feel, motion,  │ │
 │ │ 51 sessions  │ │ 12 sessions  │    │ │ │ empty states ...               │ │
 │ └──────────────┘ └──────────────┘    │ │ └────────────────────────────────┘ │
 │ ┌ □ O ─────────┐ ┌ ─ ─ ─ ─ ─ ─ ┐    │ │ [UNDO LAST SAVE] [REVERT] [SAVE ⌘S]│
 │ │ ops          │   + NEW CHIP        │ └─────────────────────────────────────┘
 │ │ 2 090/9 000 B│ └ ─ ─ ─ ─ ─ ─ ┘    │
 │ │ FITS         │                     │
 │ │ 30 sessions  │                     │
 │ └──────────────┘                     │
 └──────────────────────────────────────┘
```

**The socket board.** One socket per chip `chips::list` returns, in name order, plus one empty socket that makes a new chip. A socket is a glass sub-card; the board is a grid of them, two or three across as the tile's width allows.

*   **On each socket:** the chip's mark and name, its size on disk against the cap as a fraction, one line of state, and its sessions in the last 14 days (from `cyber stats chips`).
*   **A socket judges the file on disk,** never the editor's text: its size and state change when a save lands, not as the person types. The editor shows the text's own size.
*   **The state line** is printed in words on the socket, never shown by colour alone. One line, the first that holds:

    | State | When | Health dot |
    |---|---|---|
    | Bad name | The file name doesn't match chips.md's name pattern, so no prompt can name it | bad |
    | Unreadable | Not a regular file, empty, or not UTF-8 | bad |
    | Changed on disk | The editor holds unsaved changes to this chip, and the file's bytes are no longer the bytes the editor opened | warn |
    | Over the cap | Larger than 9 000 bytes, so chips.md delivers it to no session. Another editor wrote it; cyber never writes a chip over the cap | bad |
    | Unsaved | The editor holds changes to this chip | none |
    | Fits | Otherwise; a warn dot when it is above 90% of the cap | ok |

*   **Selection** is the raised glass and the strong edge, as a selected row in Memory. It is not lime.
*   **Order and keys.** Arrows move between sockets, `↵` opens the editor, `N` makes a new chip.

**The cap.** The Loadout shows one limit: chips.md's cap of 9 000 bytes per chip ([chips.md](chips.md#chips-on-disk)), as a fraction (`3 412 / 9 000 B`). It is the only limit a chip has to fit. Claude Code takes at most 10 000 characters from one string of a hook's output, and chips.md gives a session's other notes less room so the chip fits whole at a prompt ([chips.md](chips.md#claude-codes-output-limit)); Codex's hooks are installed with no output limit. Neither is a number the person has to write to, so neither is shown.

**The editor.** The chip's file as plain text, in Geist Mono. It opens the chip with `chips::read_for_edit`, which reads up to 64 KiB, so a chip another editor saved over the cap can be cut down here; a larger file shows a read-only notice and **Open in editor** ([chips.md](chips.md#editing-a-chip-over-the-cap)).

*   **Above the text:** the text's size against the cap, updated as the person types; a warn dot above 90%, a bad dot and the word "over" past it.
*   **Save** (`⌘S`, the screen's one primary button while there are changes) opens the confirmation sheet ([Saving a chip](#saving-and-undoing-a-chip)). Over the cap, **Save** is disabled and says why. **Revert** goes back to what is on disk and asks nothing. Text editing inside the field has the system's own undo and redo; decision 8's no-`⌘Z` rule is about items, not typing.
*   **Changed on disk.** When the file changes outside the app while the editor holds no changes, the editor reloads it. While it holds changes, the editor says so and offers **Reload** (losing the edits) or **Copy my text**; Save is refused until the person reloads, because the write checks the bytes it opened ([chips.md](chips.md#writing-a-chip)). It never merges.
*   **New chip** asks for a name, checked against chips.md's pattern as the person types ("lower case letters, digits and hyphens, starting with a letter, at most 32"), and opens an empty editor. Nothing is written until **Save**. A new chip is not in the base's chip menu; the sheet says that the agent can't ask for it until the person adds it there.
*   **No delete or rename in the app.** **Show in Finder** opens the folder; the person deletes or renames there. Both change what a `chip:` line or a default names, so they stay deliberate.
*   **The base** (the person's own instruction file) is not edited here. cyber doesn't write it.

#### Saving and undoing a chip

A chip is an instruction to every session that loads it, so writing one is person-only. The Loadout writes only through chips.md's write path ([Writing a chip](chips.md#writing-a-chip)): `chips::write` and `chips::undo`, the functions behind `cyber chip write <name> --from <file>` and `cyber chip undo <name>`.

*   **The proof of the person.** The CLI proves the person with a terminal: it refuses a command run under an agent's marker or without a terminal on stdin and stdout. The app has no terminal, so it uses its existing rule for person-only actions ([Person-only actions](#person-only-actions)): a confirmation sheet whose confirm button isn't the default, refused in headless mode and when the app started with an agent marker. Only that button's handler builds the `PersonConfirmed` value `chips::write` takes, after the click, bound to this chip and the exact bytes shown ([chips.md](chips.md#who-may-write-the-person-only)).
*   **Save's sheet** shows what the CLI shows: the diff of the chip on disk against the editor's text, then "Write chip craft: 3 412 → 3 590 bytes of 9 000, 6 lines changed", or for a new chip "New chip craft: 3 590 bytes of 9 000". Hidden characters in the diff are shown escaped, as the CLI shows them (`packs::escape_block`). When the chip on disk is over the cap, the sheet adds "This save can't be undone: the chip on disk is over the cap." Its button is **Write chip**. It writes the text the sheet showed. The app passes the bytes its editor opened, so a file changed since then is refused, not overwritten. A save over the cap never reaches the sheet: **Save** is disabled.
*   **Undo** is offered in the toast after a save and as **Undo last save** in the editor only while the record can be undone: `chips::undo_record` reports `undoable`, which is true when chips.md's undo record exists, passes its checks, and its `after` matches the chip on disk ([Undo](chips.md#undo)). It takes a sheet too, since it writes: the diff from the chip on disk back to the text before the save, then "Put back craft as it was before your save on 10 Dec at 14:02?" For a chip the last save created, Undo deletes it, and the sheet says so: "Delete chip craft, which you created on 10 Dec at 14:02?" with the button **Delete chip**. The sheet's confirm handler builds the proof with the hash of the undo record whose diff it showed (`ChipUndo { name, record_sha256 }`), so if another save replaced the record while the sheet was open, chips.md refuses the undo. It also refuses when the chip changed after the save, or when the record fails its checks; the sheet then says so and closes. The undo record lives in `$CYBER_HOME/chips-undo/`, outside the chips folder.
*   **Chips off.** With no chips folder, the Loadout makes nothing: a write never creates the folder (chips.md). See the empty state below.
*   **Known limit.** An agent with its own file tools can write `$CYBER_HOME/chips/*.md` directly, past the app and the CLI. chips.md names this limit and leaves it open; a socket then shows the file's new state, and nothing records who wrote it. Every write through cyber, the app's included, is recorded in `logs/person-<yyyy-mm>.jsonl` ([chips.md](chips.md#the-log-of-writes)), a record of honest use, not proof against tampering.

#### Telling chips apart

Chips are told apart by **name, glyph and letter**, never by colour. Both marks come from the chip's name alone, so they never change when another chip is added or removed.

*   **The letter** is the name's first letter in upper case.
*   **The glyph** is one of eight outline shapes (circle, triangle, square, diamond, pentagon, hexagon, plus, chevron), drawn in the text colour: the first byte of the SHA-256 of the name, modulo 8. Two chips can share a glyph, or a letter, or both; the name tells them apart.
*   **Wherever a chip appears** (a socket, Home's rows, a search result, the editor's title) it shows glyph, letter and name together, or glyph and letter with the name as the accessible name where room is short.
*   **Lime stays the one accent** (Look and feel). No chip has a hue of its own; on the Loadout, lime is only the primary button.

**Empty.** With no chips folder (chips are off), the board keeps its frame and shows three faint sockets with sample names, the headline "Chips are off", one sentence ("A chip holds your instructions for one kind of work; create the chips folder to turn them on.") and **Read how chips work**, which opens chips.md in the browser; the folder's path is shown with **Copy**. With the folder and no chip in it, the headline is "Split your instructions by work" and the action is **New chip**.

### Activity

The digest, day by day, from the same model `cyber digest --since <date> --until <date> --json` reads (`lesson-gates.md`'s digest, built on `cyber-view`'s `night::morning`).

```text
 ┌ 14 DAYS ─────────────────────────────────────────────────────────────┐
 │ CHANGES CYBER MADE                     ( All · Kept · Reverted · … )   │
 │ Sun 6 Dec   kept 2 · reverted 1 · stale 0 · notes changed 1     ›    │
 │ Sat 5 Dec   kept 1 · waiting +1                                   ›    │
 │ Fri 4 Dec   nightly run failed: model CLI not found               ›    │
 │ …                                              [ Show 14 more days ]   │
 └──────────────────────────────────────────────────────────────────────┘
```

*   **A day opens its changes:** each rule or item kept, reverted, marked stale or retired, each note dreaming changed, and what the reviewer rejected and why. Each change has its undo; an undo that rewrites a note asks first (`CONTRIBUTING.md`'s revert rule).
*   **The filter** capsules are the This week counters. Home's counters open Activity with one chosen and the 7 days shown.
*   **A failed or skipped night** is a row of its own with its reason. A run started from Settings › Schedule appears on its day.
*   It replaces today's morning screen and `cyber view morning`.

### Search

`⌘K` or the top bar's search button opens a search sheet over memory items, notes and sessions, the same as `cyber recall`. Results are grouped (Memory, Notes, Sessions), at most 5 a group, with **Show all** opening Memory with the query. `↵` on an item opens it in Memory; on a note, opens it in the person's editor; on a session, opens its excerpt sheet. Above them, a Go to group lists the app's own places and commands that match: a page, a settings pane, New chip, Read again and Toggle sidebar, each with its shortcut; `↵` on one goes there or does it and closes the sheet. One word matches the start of a word in the name; two or more also match where it lives ("settings sch" finds Schedule). The sheet's foot names what `↵` does on the chosen row.

**Each session shows its chip.** A session result carries, after its agent and date, the chip it had (glyph, letter and name) and how it came, in `cyber xray`'s own words: `named`, `default`, `asked` or `restored` ([chips.md](chips.md#what-is-logged-and-what-is-never-logged)). A held-out session shows `held-out` and the name of the chip withheld, without its mark. A session with no chip shows nothing. The excerpt sheet's header repeats it. The chip comes from the hook log through `xray`'s model, which chips.md's PR 6 adds; until it lands, results show no chip.

### Settings

The last section. A tile with the section list sits on the left; the chosen section fills the tile on the right. Each control writes one config key or runs one CLI command.

| Section | Control | Type, default | CLI or key |
|---|---|---|---|
| **General** | Launch at login | Toggle, on | macOS login item (`SMAppService`) |
| | Menu-bar item (1.x) | Toggle, on | App preferences |
| | Appearance | System, light, dark | App preferences |
| | Run Welcome again (1.x) | Button | `cyber setup` |
| **Agents** | Each agent and profile found: its hook state, its last delivered session | **Install** or **Repair** | `cyber hooks install --agent <a>` (`--all` for every profile) |
| **Memory sources** (1.x) | Each source: `Off`, `Read`, `Propose` | Segmented capsule, `off`; `Propose` takes the confirmation sheet; Codex's memories have no `Propose` | `cyber memory sources <id> <level>` |
| **Learning** | Automatic keeping (1.x) | Toggle, on; on takes the confirmation sheet | `cyber lessons auto on|off` |
| | Model command | A choice of the model CLIs found, or **Other…** for a command line; a change asks for consent again | `cyber config set model_command … --yes` |
| | Nightly call budget (1.x) | Number, 0–100, 20 | `cyber config set memory.max_calls_per_night … --yes`, a key one memory adds |
| **Schedule** | The nightly time | Time picker, 03:30 | `cyber config set dream_at <time> --yes`, then `cyber schedule install` |
| | **Run now** | Button | `cyber dream`, the nightly job's own command |
| **Backup** (1.x) | The repository, the last snapshot and its result, whether the key is stored | Read only | `cyber backup status` |
| | **Back up now**, **Check**, **New recovery key…**, **Change destination…** | Buttons; the last two take the confirmation sheet | `cyber backup`, `cyber check`, `cyber backup rekey`, `cyber backup setup` |
| **Instincts, chips and skills** | Its own page, below | Read only, except the Loadout's write path and the skill switch, each behind the confirmation sheet | [Below](#instincts-chips-and-skills) |
| **Advanced** | `$CYBER_HOME`'s path, size and free space; the path to `config.toml` | Read only | `cyber doctor` |
| | **Open in editor** | Button | Opens `config.toml` in the default text editor |
| | **Copy diagnostics** | Button | `cyber doctor --json`, with paths under the home folder written as `~` and never a key |

Start-block budgets are not in Settings: they are untested starting guesses, and `config.toml` holds them.

#### Instincts, chips and skills

One Settings page for what every session starts with. **Instincts** is the page's name for the base and the chips together (an app word, like Loadout; Principle 4). The page follows the rule for every Settings control: it shows what is on disk, and a change either copies a real CLI command or goes through the Loadout's person-only write path with its confirmation sheet. Nothing on it writes silently.

```text
 ┌ INSTINCTS, CHIPS AND SKILLS ──────────────────────────────────────────┐
 │ INSTINCTS   Chips on · ~/.cyber/chips                                  │
 │   Base   Claude Code (default)  ~/.claude/CLAUDE.md     4 210 B  OPEN  │
 │          Codex                  ~/.codex/AGENTS.md      3 980 B  OPEN  │
 │   Holdout on · compared 104 / 98 of about 686 each                    │
 │           no verdict yet                         [ COPY OFF COMMAND ]  │
 │ CHIPS                                                                  │
 │   ○ C craft       3 412 / 9 000 B   Fits           [ OPEN IN LOADOUT ] │
 │   △ A architect   9 120 / 9 000 B   Over the cap                       │
 │   Defaults   default → craft · codex → craft · 1 more    [ COPY ]      │
 │ SKILLS · 14                                                            │
 │   design     your skills folder  Claude Code (default)   (●) ON         │
 │   review     plugin review-kit   Claude Code (default)   COPY COMMAND   │
 │   release    ~/.agents/skills    Codex                   1.x            │
 └────────────────────────────────────────────────────────────────────────┘
```

**Instincts.**

| Row | Shows | Change | Source |
|---|---|---|---|
| **Chips on or off** | On when `$CYBER_HOME/chips/` exists, with its path | Off: the sentence "Create this folder to turn chips on", the path with **Copy**, and **Read how chips work**. cyber never creates the folder ([chips.md](chips.md#writing-a-chip)) | `chips::on` |
| **The base, per agent** | For each Claude Code profile and for Codex: the instruction file the agent treats as its user-level base, its path and its size in bytes, or "none" | None. cyber never writes the base; **Open** opens it in the person's editor | Claude Code: `CLAUDE.md` in each profile folder (`~/.claude`, each `~/.claude-<name>`, `CLAUDE_CONFIG_DIR`), the profiles skill-toggles.md's read path finds (`skills::installed`, its PR 1). Codex: `AGENTS.md` in `CODEX_HOME`, else `~/.codex` (`AgentDirs`). Other agents in 1.x |
| **The Scorecard's holdout** | "Holdout on" or "Holdout off", with the first day an arm was logged in the hover text, as on Home; the compared sessions in each arm against the number needed in each; "Enough sessions" or "no verdict yet". When on, the rate is always 1 in 2, scorecard.md's only rate | None in the app in 1.0. The command that turns it on or off, `cyber config set scorecard_holdout on|off --yes`, with **Copy**; it is person-only, so it runs in a terminal | `scorecard` (`cyber stats scorecard --json`, scorecard.md's PR 4): `holdout`, `arms.*.compared` and `pooled.needed_per_arm` |

The number needed is scorecard.md's estimate from the window's own pooled data, and it moves as sessions come in; with fewer than 20 compared sessions it reads "not known yet". The app shows no verdict in 1.0. When scorecard.md's verdict comes (1.x), this row shows it in words.

**Chips.**

| Row | Shows | Change | Source |
|---|---|---|---|
| **The folder** | `$CYBER_HOME/chips/`'s path | **Show in Finder** | `chips::on` |
| **Each chip** | Its mark, name, size against the 9 000-byte cap and state, as on its socket ([Loadout](#loadout)) | **Open in Loadout**; every edit goes through its sheet | `chips::list` |
| **Default chips** | Each `chip_defaults` entry: the profile or project folder, and its chip's mark and name; an entry naming no chip shows chips.md's no-such-chip words. One line under them: "A launcher can set one default for what it starts with `CYBER_CHIP=<name>`", and a link to [chips.md](chips.md#the-default-chip) | None in the app in 1.0. The commands `cyber config add chip_defaults <entry> --yes` and `cyber config remove chip_defaults <entry> --yes`, with **Copy**; the key is person-only, so they run in a terminal. While the holdout is on, the row says a change alters the Scorecard's window | `config` (`chip_defaults`) |

*   **No launcher settings.** cyber writes no launcher's settings, and the page offers no launcher entry per chip: a default is one per profile or project, and choosing a chip for a session's work is a `chip:` line ([scorecard.md](scorecard.md#the-launchers-variable-picks-the-chip-per-session)).

**Skills.** Each installed skill, read from the agents' own skill folders, and for Claude Code's personal skills a switch that turns one on or off for a profile. The switch writes the agent's own settings, so it has its own design, [skill-toggles.md](skill-toggles.md); this page only follows it.

| Agent | Folders read | "Comes from" | Seen by | Switch in 1.0 |
|---|---|---|---|---|
| Claude Code | `<profile>/skills/*/SKILL.md`, for each profile above | Your skills folder | That profile; for `~/.claude`, OpenCode too, which reads that folder and which the switch doesn't reach | **On or off** ([skill-toggles.md](skill-toggles.md#per-agent)): writes `skillOverrides.<name>` in the profile's `settings.json` |
| Claude Code | `<installPath>/skills/*/SKILL.md` for each plugin in `<profile>/plugins/installed_plugins.json` | Plugin `<name>` | Each profile whose `settings.json` enables the plugin (`enabledPlugins`), a check skill-toggles.md's PR 1 adds | None: Claude Code has no per-skill switch for a plugin's skills. The row shows `claude plugin disable <plugin>@<marketplace>`, which turns the whole plugin off, with **Copy** |
| Codex | `~/.agents/skills/*/SKILL.md`, Codex's user skills folder ([Codex docs](https://developers.openai.com/codex/skills)) | Your skills folder | Codex, and OpenCode, which reads the same folder | None in 1.0; Codex's switch is designed in skill-toggles.md for 1.x |

*   **What is read:** the folder's name and, from `SKILL.md`'s frontmatter, `name` and `description` only. The rest of the file is never read. A folder without `SKILL.md` isn't a skill. A linked folder is followed once, and its target is shown under "comes from".
*   **One row per skill name and source,** with every agent and profile that sees it.
*   **What the switch shows** ([skill-toggles.md](skill-toggles.md#what-the-switch-shows-and-which-name-it-uses)): On when the profile's `skillOverrides.<name>` is absent or `"on"`, Off when it is `"off"`. `"name-only"` and `"user-invocable-only"` are shown in words ("Name only", "You only") with the switch disabled, and so is a skill whose frontmatter `name` differs from its folder's name; each says "Change it in Claude Code's `/skills` menu". Any other value is shown as "Unknown value", with the switch disabled. Off writes `"off"`; On removes the key.
*   **Only with a known Claude Code.** The switch shows only when Claude Code is 2.1.129 or later, the release that made `skillOverrides` work. The app can't rely on `PATH` (an app started from Finder gets launchd's), so it finds `claude` as [skill-toggles.md](skill-toggles.md#the-version-check) says: the fixed install paths first, then the login shell, each with a 2-second timeout. The page names the binary it checked ("Claude Code 2.1.340 at ~/.local/bin/claude"). Otherwise the rows are read-only, say why, and show "Use `/skills` in Claude Code", with **Copy**.
*   **Undo** of a switch binds to the record it showed (`SkillUndo { agent, profile, skill, before, after }`), so a switch made elsewhere while the sheet was open makes the undo refuse rather than reverse a different skill.
*   **The switch** is person-only: it opens the confirmation sheet, with Undo in the toast and on the row while skill-toggles.md's undo record exists. The sheet shows the one key and the file it lands in, never the rest of the file ("Turn off design for Claude Code (default): sets `skillOverrides.design` to `"off"` in `~/.claude/settings.json`"), says when the file will be reformatted, and says only what is documented about sessions: "New Claude Code sessions in default use this. A running session may not; restart it to be sure." A file changed since the page read it is refused, not overwritten. No switch writes a permission rule, and none moves, renames or edits a skill.
*   **OpenCode's skills** are read-only: its only per-skill switch is a permission rule ([skill-toggles.md](skill-toggles.md#per-agent)). Its own folders are listed in 1.x.
*   **In 1.x:** Codex's switch; skills in a repository (`.claude/skills/`, `.agents/skills/`); OpenCode's and Gemini CLI's own folders.
*   **Which chips expect which skills (1.x).** chips.md gives a chip no frontmatter and no way to name the skills it expects, so in 1.0 the page doesn't guess from the chip's words, and there is no "expected but missing" state. A chip's expected skills need a field in the chip file, which changes a file format and so needs its own design; it is not added to [Writing a chip](chips.md#writing-a-chip) because the tag is two days away. When it comes, this page lists each chip's expected skills with "missing" for any no agent can see.
*   **Model and CLI:** `skills::installed`, `skills::set` and `skills::undo` in `cyber-core`, and `cyber skills [--json]`, `cyber skills set` and `cyber skills undo`, from skill-toggles.md's PR 1.

### Menu-bar item

In 1.x ([What 1.0 ships](#what-10-ships)). On by default. The icon is the mark's 16-pixel cut ([cyber-mark.md](cyber-mark.md#the-16-pixel-cut)) with a dot: lime when something needs the person, otherwise the status colour (green, amber, red). The panel is frosted glass.

```text
 ● cyber is working                  ( ● 2 need you )
 ┌ COVERAGE · 14 DAYS ───────────────────────── 99% ┐
 │ one column of dots a day, one dot a session       │
 └───────────────────────────────────────────────────┘
 ┌ KEPT 3 ┐ ┌ AVOIDED 11 ┐ ┌ BACKUP 9 d ┐
 [ OPEN CYBER ]
 ──────────────────────────────
 Settings…                    ⌘,
 Quit cyber                   ⌘Q
```

*   The counts are the last 7 days. **Avoided** follows the gauge's rule: "–" until the audit has passed. Each tile and the "need you" badge open the window on what they count.
*   If Rune has no status item, the item is deferred to 1.x; nothing else depends on it ([Components](#components)).

### Mockups

Static mockups of the screens above, drawn in HTML with the tokens below and synthetic data. They were drawn before the 2026-12-10 amendment: they show the 1.x Home, and there is none yet of the Loadout or the Scorecard. They fix the look and feel, not the pixels: the app is built with Rune's components. Where the text and a mockup differ, the text wins. The direction (glass tiles in a bento grid, a capsule nav, round icon buttons, one accent) was chosen by the maintainer from a reference dashboard on 2026-12-06; nothing from that reference is copied.

| | |
|---|---|
| ![Welcome, the first result](../assets/designs/desktop-welcome.webp) | ![Home, dark](../assets/designs/desktop-home-dark.webp) |
| ![Home, light](../assets/designs/desktop-home-light.webp) | ![Memory](../assets/designs/desktop-memory.webp) |
| ![Search](../assets/designs/desktop-search.webp) | ![Settings, memory sources](../assets/designs/desktop-settings.webp) |
| ![The menu-bar item](../assets/designs/desktop-menubar.webp) | ![A proposed change to CLAUDE.md](../assets/designs/desktop-sheet-proposal.webp) |

--------------------------------------------------------------------------------

## States

> Amended by [app-system.md](app-system.md#what-changes-and-what-stays): each view's states are `Loadable`'s five, and search's empty result is a `NoResults` block.

| State | What the person sees |
|---|---|
| **Loading** | After 200 ms, skeletons shaped like the content; never a spinner in the middle of a screen |
| **Empty, new install** | Home: the sentence "Nothing learned yet", the coverage field empty with "Sessions show here as they start", Needs you and This week empty, and "cyber learns from your sessions; the first nightly run is at <the scheduled time>" with **Run now** |
| **Empty lists** | Memory: "Nothing here yet" with the filter that hid things; Activity: "No changes in these days"; search: "Nothing found" and the query, which is logged as an empty search (the parent's `searches.jsonl`) |
| **No model CLI** | Home works; Needs you says "Add a model to draft rules" with the commands cyber looks for |
| **Indexing, or a nightly run in progress** | The sentence says so with a progress bar; the data shown is from before |
| **A write fails** | An action shown at once goes back, and one plain sentence says why, with **Try again** (`CONTRIBUTING.md`) |
| **Apply refused** | "CLAUDE.md changed since this was proposed. cyber will propose again tonight." The proposal closes |
| **Undo of an applied proposal after the file changed** | Refused the same way; the snapshot stays in `snapshots/agent-files/` and **Show snapshot** opens it |
| **Backup failing** | The Backup badge turns bad; Needs you names the reason (unreachable, full, the keychain locked, the key missing) |
| **Model CLI fails to sign in** | Activity's row for the night and a Needs-you item with the CLI's own message |
| **`$CYBER_HOME` not mounted** | The sentence: "cyber's home on <volume> is not mounted", and nothing else loads |
| **Disk full** | The sentence names the volume and the space cyber needs |
| **Engine too old** | The status sentence's first row; the app writes nothing |

--------------------------------------------------------------------------------

## Person-only actions

> Amended by [app-system.md](app-system.md#what-changes-and-what-stays): turning chips on (`cyber chip on`) is added; the sheet takes that document's look.

The parent names the commands only the person may run, and requires the person's confirmation for each. The app is the person, but anything that can drive the app (an agent with Accessibility permission, a headless render, a URL) must not be.

*   **The actions the app exposes:** keep, edit-and-keep, dismiss and undo of a rule or item; saving a chip and undoing a save; turning a skill on or off and undoing it; and, in 1.x, `Propose` on a source, apply a proposal, automatic keeping on, set up or change the backup, a new recovery key, forget.
*   **Keep, dismiss and undo** take one click, with Undo in the toast. They loosen nothing that the agent path in the CLI doesn't already allow for asked lessons, and each is reversible.
*   **Saving a chip and undoing a save** take the confirmation sheet ([Saving and undoing a chip](#saving-and-undoing-a-chip)). A chip is an instruction to every later session, so its write is guarded like the actions below it, not like keep; the CLI's `cyber chip write` and `cyber chip undo` refuse agents the same way. **A skill's switch** takes the sheet too, since it writes a file cyber doesn't own ([skill-toggles.md](skill-toggles.md)).
*   **The rest take a confirmation sheet** whose confirm button is not the default (Return and Space don't press it) and names the action ("Turn on proposals", "Apply 2 edits", "Forget"). Only that button's handler builds the `cyber-core` value that proves the person (`PersonConfirmed`), after the click, the same type the CLI builds after the person's `y`. Each value is bound to one action and its target (this chip and these bytes, this skill and this value), passed by value and used once, so a value built by one sheet can't be used by another action ([chips.md](chips.md#who-may-write-the-person-only)). `chips::write`, `chips::undo`, `skills::set`, `skills::undo`, and in 1.x `agent_files::apply` and the other person-only functions, take nothing else. `PersonConfirmed` comes with chips.md's PR 8, with the terminal's constructor; the app's first pull request adds the sheet's, `PersonConfirmed::sheet(action)`, and a test lists every caller of each.
*   **Refused, with a sentence saying why:** every person-only action when the app was started with an agent marker in its environment (`CLAUDECODE`, Codex's and the plugins' variables, `CYBER_RUNNER`), and in headless mode.
*   **No URL scheme.** The app registers none, so no link can act in it.
*   **Residual risk.** A process with macOS Accessibility permission can press the confirm button, as an agent with a pseudo-terminal and its markers removed can answer the CLI's question ([chips.md](chips.md#known-bypasses-of-the-person-check)). Neither is closed in 1.0. `logs/person-<yyyy-mm>.jsonl` records every chip write and skill switch, and in 1.x the digest records every person-only change; both are records of honest use, not a defence, since an agent that got past the check can edit them too.

## Data that leaves the machine

| Action | What | Where | Asked |
|---|---|---|---|
| Draft (Welcome) and the nightly runs | Redacted turns, notes and items | The person's model provider, through their model CLI | Before the first call, and again when the model command changes |
| Backup to a bucket | Every transcript, the index and the per-person files, encrypted with the recovery key | The bucket | When the backup is set up, and again when its destination changes |

Nothing else leaves: the app opens no network connection of its own. It does run two programs that aren't cyber's, for the skill switch's version check ([skill-toggles.md](skill-toggles.md#the-version-check)): the person's login shell, `$SHELL -lc 'command -v claude'`, when `claude` isn't at a fixed install path, and `claude --version`. cyber sends nothing to either, but whether `claude --version` contacts a server isn't documented.

--------------------------------------------------------------------------------

## Components

cyber's components, built from Rune and its kit, `rune-kit`. "Custom" means drawn with Rune's own paths and text. The first pull request of Stage 10 checks every custom component and the status item against Rune's drawing API, and checks that Rune's text input takes many lines, reports its text on each change and keeps the system's text undo; a component Rune can't provide falls back to the plain form named.

| cyber component | Built from | Fallback | Used in |
|---|---|---|---|
| **Top bar** | Custom row in the window's title area: traffic lights, name, section capsule, round buttons | — | Every screen |
| **Section capsule** | `SegmentedControl` styled as a capsule; on Welcome it shows the steps | — | Every screen |
| **Round icon button** | `Button` (icon, circular) with an optional lime dot | — | Top bar |
| **Bento tile** | `Card` with the glass fill and 22-point corners, placed on the grid | — | Every screen |
| **Glass sub-card** | `Card`, 16-point corners, raised glass | — | Repository cards, needs-you items, evidence |
| **Tile title** | Two-line uppercase `text`; the lead tile's first line in lime | — | Every tile |
| **Badge** | `Badge` as a capsule, with an optional dot (named "Chip" before the 2026-12-10 amendment) | — | Tile footers, kinds, agents |
| **Capsule button** | `Button`, fully round, uppercase label; lime when it is the screen's one primary action | — | Everywhere |
| **Button group** | One glass capsule holding related actions (Keep · Edit and keep · Dismiss; Undo · Copy command; the top bar's search and bell), with hairline separators. It is a toolbar: one tab stop, arrow keys move between its items, Home and End go to its ends; an icon-only item has an accessible name and shows its word beside the icon on hover or focus. It holds actions only: a choice that stays selected is the section capsule or a segmented capsule | Separate capsule buttons | Memory, Welcome's Keep, sheets, top bar |
| **Coverage field** | Custom: a dot grid, one dot per session, rings for misses, a lime node for a kept rule | One bar per day, misses in red | Home, menu bar |
| **Dot-matrix numeral** | Custom: 5 × 7 dots per digit, unlit dots faint | Geist, tabular | Home, Welcome, repository cards |
| **Gauge** | Custom: a 220° arc with ticks and a lime end dot | A plain line, "11 of 13" | Home |
| **Start-block mark** | Custom: a drawing of a square circuit package with its size in dot-matrix numerals | The size in Geist | Home |
| **Auto-keep switch** | `Toggle` drawn as a round power button with an On/Off capsule; the button and the capsule both toggle | `Toggle` | Home |
| **Memory list** | `Table` with `TableState`, virtualised, sortable, rows as capsules | — | Memory |
| **Evidence quote** | Glass sub-card: quote text, agent badge, mono session id and date, "Show turns" | — | Memory, sheets |
| **Session excerpt** | `Markdown` (selectable) around the evidence turns, with the turns highlighted | — | Excerpt sheet |
| **Proposal diff** | `diff::DiffView`, unified, inside glass sub-cards, with the reason under each hunk | — | Proposal sheet |
| **Search** | `Dialog` with `Combobox`/`PopupList`, grouped results, `Keybind` hints | — | Everywhere, `⌘K` |
| **Segmented capsule** | `SegmentedControl` (`Off`, `Read`, `Propose`); a disabled option is struck through, with its reason under it | — | Settings |
| **Confirmation sheet** | `Dialog` with a non-default confirm button | — | Person-only actions |
| **Toast with undo** | `Toast` in a `ToastRegion`, bottom right, glass; 8 s with Undo, 4 s without; at most three stack | — | After every change |
| **Consent note** | `Callout` (`Info`) listing exactly what is sent and where | — | Welcome, Settings › Learning, backup setup |
| **Loading** | `Skeleton` in the shape of each tile | — | Every tile |
| **Status item** | Rune's tray or status-item API | None: deferred to 1.x | Menu bar |
| **Socket** | Glass sub-card holding a chip's mark, name, size fraction, state line and session count; the empty socket has a dashed edge | A plain list row with the same parts | Loadout |
| **Socket board** | A grid of sockets, two or three across | A list | Loadout |
| **Chip mark** | Custom: the glyph (one of eight outline shapes) beside the letter, in the text colour | The letter alone | Loadout, Home, search, the excerpt sheet |
| **Cap fraction** | Geist with tabular figures, `used / 9 000 B`, with a health dot near or over the cap | — | Loadout, the editor |
| **Chip editor** | Rune's multi-line text input (plain text, Geist Mono) with the cap fraction above it | A read-only view of the chip with **Open in editor**, which opens the file in the person's editor; the Loadout then writes nothing | Loadout |
| **Scorecard rows** | `Table` rows: chip mark, name, default picks per arm in tabular figures | — | Home, the By chip sheet |

Every component reads tokens from one `Kit`, built once from cyber's palette (below).

--------------------------------------------------------------------------------

## Look and feel

**Graphite glass.** Tiles of tinted glass on a warm graphite canvas, arranged as a bento grid, with lime as the only accent and the dot as the motif: one dot is one session.

### Colour

The app's palette starts from `brand/tokens.json` and changes it for glass. Stage 10 writes the values below back into `brand/tokens.json`, and rewrites `docs/site/check-tokens.mjs` to check them against the new app, because the two files it compares today (`app/cyber-app/src/ui/night/kit.rs` and `docs/site/demo/demo.css`) are removed. The app builds its `Kit` with `Kit::from_palette(PaletteSeed { bg, fg, accent })`, then cyber's semantic tokens on top:

| Token | Dark | Light | Used for |
|---|---|---|---|
| canvas | `#121211`, lifted to `#1A1A18` in two soft pools, top left and bottom right | `#E9E8E4`, lifted to `#F2F1EE` | Window background |
| glass | white at 7.5% to 3%, top to bottom | white at 86% to 62% | Tiles |
| glass raised | white at 11% to 5% | white at 98% to 80% | Sub-cards, selected rows, capsules |
| edge / edge strong / highlight | white at 9% / 16% / a 1-point top line at 7% | black at 7% / 14% / white at 90% | Tile borders, sub-card borders, their top edge |
| text / muted / faint | `#EDEDED` / `#A1A1A1` / `#929290` | `#141413` / `#55554F` / `#6E6E68` | Text levels |
| dot / dot lit | white at 7% / 62% | black at 7% / 55% | The dot grid and the coverage field |
| you (fill) / you (mark) | `#C8F031` / `#C8F031` | `#C8F031` / `#3F5A00` | The primary button and the switch / lime dots, nodes and text |
| ok / warn / bad | `#4ADE80` / `#FBBF24` / `#F87171` | `#15803D` / `#B45309` / `#DC2626` | Health dots and misses only |

*   **Lime is the one accent.** It marks what cyber learned from the person (the list's dots, the kept-rule nodes), what needs the person (the bell's dot), the auto-keep switch while on (1.x), the lead tile's first line, and the one primary button on a screen. On light backgrounds every lime mark and lime text uses the mark value, `#3F5A00`.
*   **Glass is drawn, not blurred.** A tile is a gradient fill, a 1-point highlight along its top edge, a soft border and a shadow (`0 18 40` black at 38% in dark, `0 14 32` at 10% in light), so it looks the same on every GPU and in headless renders. Real background blur is used only where macOS provides it: the menu-bar panel and the scrim behind a sheet.
*   **Kinds are told apart by a label,** not by colour.
*   **Chips are told apart by name, glyph and letter,** not by colour ([Telling chips apart](#telling-chips-apart)). No chip has a hue of its own, so lime stays the one accent; on the Loadout it marks only the primary button.

### Type

*   **Geist** for the interface and **Geist Mono** for session ids, commands, paths and quoted terminal text. Both are under the SIL Open Font License and ship inside the app.
*   **Tile titles and buttons are uppercase**, a deliberate part of the look ([Alternatives](#alternatives-considered)). Titles are at most two lines; their accessible names are in sentence case, so a screen reader reads words, not letters. `CONTRIBUTING.md`'s "The app's interface" is updated in Stage 10 to allow them.
*   The type scale lives in the tokens: 20 for item titles, 15 for lead lines, 13–14 for body, 11–12 for labels.
*   **Dot-matrix numerals** for at most two hero numbers per screen. Every other number is Geist with tabular figures.

### Space and shape

*   **A bento grid** on an 8-point base: a 20-point margin and 14-point gaps between tiles.
*   **Corners:** 22 for tiles, 16 for sub-cards, fully round for capsules and round buttons, continuous (squircle) where Rune supports it.
*   **The window:** 1 100 × 720 by default, at least 880 × 600. Below 1 040 wide: on Home, the tall tile moves under the others and the grid scrolls; on Memory, the filters become a row of capsules above the list and the detail opens as a sheet; in Settings, the section list becomes a capsule row.

### Motion

Welcome's three moves (Hello's arrival, the step slide and a quote added in Index) are the exceptions, decided in [Welcome](#welcome). For the rest: one tone for the whole app: **crisp**, because cyber is a work tool. Sheets spring in from where they were opened in about 220 ms and leave in about 150 ms; pages switch at once ([app-console.md](app-console.md) replaced this draft's cross-fade); a removed row collapses and an undone one returns in place. The timings are tokens. **Reduce Motion** turns every move into an instant change or a plain cross-fade, and nothing moves that nobody caused, except skeletons while loading.

### Words

*   Plain sentences with real numbers: "11 repeats avoided this week", not "Great progress!".
*   No exclamation marks, no "AI", no "magic".
*   The CLI's terms, and the CLI command shown where it helps ("Same as `cyber lessons undo 01JEXAMPLE…`").
*   No caption narrates a control.

### Accessibility and keys

*   Every component fills Rune's accessibility tree: names, roles, values and live regions for toasts. The recovery key's words have the accessible name "recovery key, 12 words" and no value.
*   **Keys:** `⌘K` search; `⌘1`–`⌘4` Home, Memory, Loadout, Settings (`⌘,` too), and in 1.x `⌘5` Activity, so no key moves; `⌘S` opens the save sheet in the Loadout's editor; in the socket board, `N` makes a new chip; `⌘F` Memory's search; `Esc` closes the topmost sheet, then (1.x) goes back a step in Welcome; arrows move in lists; `↵` opens; `Space` toggles; in a list, `K` keep, `D` dismiss, `U` undo. There is no `⌘Z` for items: undo is per item. Inside the chip editor, `⌘Z` is the text field's own undo.
*   **Contrast** meets WCAG AA in both themes, each checked against the tile's fill, not the canvas: text and faint text at 4.5:1 (which is why dark faint is `#929290`), and lime marks at 3:1 (which is why light marks use `#3F5A00`). Stage 10's token check computes each pair.

--------------------------------------------------------------------------------

## What the app reads and writes

> Amended by [app-system.md](app-system.md#what-changes-and-what-stays): the checks run in the app's process through `doctor::run_for`; one runner starts `cyber dream`, `cyber schedule install` and Terminal; app preferences use `NSUserDefaults`, and Open at login uses `SMAppService`.

*   **Reads,** through the same `cyber-core` functions the CLI's `--json` output comes from:

    | Screen | Model |
    |---|---|
    | Home | `coverage::report` (`doctor --coverage`), the lessons store (the digest, `cyber digest`, in 1.x), the hook log's start-block sizes, `scorecard` (`cyber stats scorecard --json`, scorecard.md's PR 4) |
    | Memory | `memory::show` and the lessons store; proposals |
    | Activity (1.x) | The digest over a date range |
    | Search | `recall`, and each session's chip as `xray` gives it (chips.md's PR 6) |
    | Loadout | `chips::list` (`cyber chip list --json`); the editor's text from `chips::read_for_edit` and Undo last save from `chips::undo_record` (chips.md's PR 8); each chip's sessions from `chips::stats`, the model `cyber stats chips` prints (chips.md's PR 6), the hook log's count of sessions by chip and by how it came |
    | Settings | `config`, `hooks::status`, `chips::on`, `chips::list`, `scorecard`, `skills::installed` (`cyber skills --json`), each base file's size; in 1.x `memory::sources` and the backup's last log line |

    The index is opened read-only. The app reloads a screen when `logs/`, `lessons/`, `memory/`, `chips/`, `chips-undo/`, `skills-undo/`, `config.toml` or a Claude Code profile's `settings.json` change (file events, debounced by a second), so it never polls the index.
*   **Writes, every one a CLI command too:**

    | Action | `cyber-core` function | CLI |
    |---|---|---|
    | Keep, edit and keep, dismiss, undo a rule | `lessons::keep_rule`, `dismiss`, `undo` | `cyber lessons keep|dismiss|undo` |
    | Keep, dismiss, undo, retire an item | `memory::keep`, `dismiss`, `undo`, `retire` | `cyber memory keep|dismiss|undo|retire` |
    | Apply or dismiss a proposal | `agent_files::apply`, `memory::dismiss` | `cyber memory apply|dismiss` |
    | Set a source's level | `memory::set_source` | `cyber memory sources` |
    | Automatic keeping on or off | `lessons::set_auto` | `cyber lessons auto on|off` |
    | Model command, the nightly time (and the call budget in 1.x) | `settings::set` | `cyber config set <key> <value> --yes` |
    | Install or repair hooks | `hooks::install` | `cyber hooks install` |
    | Schedule | `schedule::install` | `cyber schedule install` |
    | Run now, back up, check, rekey, set up the backup, forget | the CLI itself, as a child process | `cyber dream`, `backup`, `check`, `backup rekey`, `backup setup`, `forget` |
    | Confirm the recovery key is stored | `backup::confirm_stored` | `cyber backup confirm-stored` |
    | Welcome's steps | `onboard::*` | `cyber setup` |
    | Save a chip, new or changed (person-only) | `chips::write` | `cyber chip write <name> --from <file>` |
    | Undo a chip's last save, a delete for a new chip (person-only) | `chips::undo` | `cyber chip undo <name>` |
    | Turn a Claude Code personal skill on or off, and undo it (person-only) | `skills::set`, `skills::undo` | `cyber skills set <name> on|off --agent claude-code --profile <p>`, `cyber skills undo` ([skill-toggles.md](skill-toggles.md)) |

    > Amended by [app-system.md](app-system.md#what-changes-and-what-stays): Set up hooks calls `hooks::install_file` for each agent's settings file, after `hooks::status_all`, not `hooks::install`.

    The commands this table names that the CLI lacks today (`cyber memory keep|dismiss|retire`, `cyber lessons auto off`, `cyber backup confirm-stored`) are added by the child design that owns their area, in 1.x. `cyber chip write` and `cyber chip undo` are chips.md's PR 8 ([Writing a chip](chips.md#writing-a-chip)); `cyber skills`, `set` and `undo` are skill-toggles.md's PR 1. The app doesn't change the holdout; `scorecard_holdout` is [scorecard.md](scorecard.md)'s, set in a terminal.
*   **App preferences** (appearance, and in 1.x the menu-bar switch) live in one file, the app's macOS preferences domain. It is the only thing the app writes outside `cyber-core`; a skill's switch writes an agent's settings through `cyber-core`, never from the app's own code, enforced as `app/clippy.toml` enforces today's rule.
*   **A test** compares the app's calls into `cyber-core` with this table and with the CLI's own calls: every function the app calls to write must have a CLI caller.

### Long jobs

> Amended by [app-system.md](app-system.md#what-changes-and-what-stays): one runner starts the long jobs; in 1.0 that is the nightly run.

Ingest, a nightly run, backup, check, rekey and forget run as the CLI in a child process, with JSON progress on stdout, which the app draws. The child takes the same locks the scheduled job takes, so a job already running is shown, not started twice. Quitting the app doesn't stop a running job: the child finishes, and the app reads its result from `logs/<job>.jsonl` when it next opens.

### The engine the app uses

> Amended by [app-system.md](app-system.md#what-changes-and-what-stays): the lookup tries the home's `bin-path` first and `~/.cargo/bin` last.

*   **One engine, at one stable path.** In 1.0 the app runs the `cyber` that `install.sh` or Homebrew put on the machine, found at the two paths below, and says so on Home when there is none. From 1.x, the bundle carries `cyber` and `cyber-sync`. At Welcome's Install step the app looks at `~/.local/bin/cyber` and the Homebrew path:
    *   none there: it copies both binaries to `~/.local/bin`, records the path in `bin-path`, and shows the `PATH` line when `~/.local/bin` is not on `PATH`;
    *   the same or a newer engine there: it uses that one;
    *   an older one from `install.sh`: it offers to replace it; an older one from Homebrew: it says to run `brew upgrade cyber`.
*   **Hooks name the stable path,** never the bundle, so moving or updating the app breaks no hook.
*   **Not from Downloads.** A translocated app (run from Downloads under Gatekeeper's path randomisation) asks to be moved to Applications before Welcome goes on.
*   **One engine version writes a home.** The app reads `format.json` at start. A newer format than its engine is the "Engine too old" state; Needs you also names any engine on the machine older than the app's, such as the one launchd runs at night.
*   **Keychain.** The app never reads the keychain. Backups, restore and rekey run in `cyber-sync`, the same binary the nightly job runs, so the keychain items have one owner and no prompt appears at 03:30.

### Updates

In 1.0 the app is built from the repository and updated by building it again; it uses the `cyber` on the machine and bundles none. In 1.x it updates through the Homebrew cask (`brew upgrade --cask cyber`) or `cyber app install`, which downloads with the system `curl`, checks the release's signature, replaces the bundle atomically, and keeps the old one if the new one fails to start. The app has no updater and makes no update check, because it opens no network connection.

### Removing today's app

Stage 10 removes the GPUI crate in `app/`, its workflow `app.yml`, and the `cyber-view` modules only it used. The parent lists those modules; the final set kept is what the CLI's `brief`, `fleet` and `start` read plus `night::morning`, `reach` and `recent`, and the Stage 10 pull request lists it from the CLI's imports. `cyber-view`'s `home`, `digest` (a dreaming report) and `dreaming` models are not used by the new screens.

### Size

The new app aims at no more than 15 000 lines of Rust in `app/`, reported in the Stage 10 pull request beside the lines removed.

--------------------------------------------------------------------------------

## Checked without a person

*   **Renders,** headless in CI, light and dark, from the synthetic home (`scripts/demo-home.sh`, which Stage 10 extends to seed a hook log, waiting lessons, a chips folder, an undo record, and hook-log lines with `chip`, `chip_via` and `arm` in both arms). In 1.0:
    *   Home, Memory (rules), the Loadout and Settings, each in the empty, populated and needs-you states;
    *   every 1.0 sheet: confirmation, save a chip, save over the cap (no undo), undo a save, undo a new chip (the delete), a skill's switch and its undo, excerpt, By chip;
    *   search, with a session of each chip kind;
    *   the loading, indexing, error, not-working and engine-too-old states;
    *   the Loadout with chips off, with an empty folder, with one chip in each state of [the state table](#loadout), and with the editor holding changes; Home's Scorecard with the holdout on, with it off, and with more chips than its rows.

    Welcome, the menu-bar panel and the backup, proposal and forget sheets are rendered with the 1.x pull requests that add them.
*   **Element-tree assertions that protect behaviour:** the status sentence exists and is a heading; every count is a link, except the Scorecard's; every In use row has Undo and every Waiting row has Keep and Dismiss; every person-only action's confirm button is not the default; no person-only action is enabled in headless mode; the recovery key's words appear in no element's value; every socket has a state line in words; every cap fraction has both numbers; the Scorecard shows no rate, ratio or verdict; every chip shown has its letter and an accessible name; no chip mark uses a colour other than the text colour; saving and undoing a chip are refused in headless mode and under an agent marker.
*   **Write tests,** in Rust, against a temporary home: the app's save calls `chips::write` with the bytes it opened, so a file changed on disk is refused; an undo of a new chip deletes it; with no chips folder nothing is written; a text over the cap never reaches the write; a skill's switch calls `skills::set` with the bytes the page read, and a plugin's skill has no switch.
*   **Style checks,** reported but not blocking: no lime text on a light background, at most one lime primary button per screen.
*   **The PNGs** are kept as CI artifacts and attached to pull requests that change a screen.

--------------------------------------------------------------------------------

## Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| Rune stalls or breaks | The app can't be built or updated | `app/` pins one Rune revision and vendors it. A bump happens at most once per minor release and must pass `app/`'s checks and the headless renders with no unexplained change. The app is thin over `cyber-core`, so moving to Tauri 2 costs screen code only |
| Rune can't draw a custom component, or has no status item | A screen differs from the mockups | Each custom component has a plain fallback; the status item defers to 1.x |
| Two engine versions on one home | An older engine misreads a newer home, or the night stops | `format.json`, the stable path, the "Engine too old" state, and the Needs-you item for an older engine |
| An agent drives the app | A person-only action without the person | [Person-only actions](#person-only-actions) |
| The recovery key on screen | The key leaks through screen capture, accessibility or diagnostics | No accessible value, a synthetic key in CI, never in **Copy diagnostics**, cleared from memory when the sheet closes |
| macOS file-access prompts | A prompt at night with nobody there | The nightly job runs the engine at the stable path, not the app; the app's own reads are inside `$CYBER_HOME` and the agents' folders Detect found (read into scratch before the person chooses, and kept only if chosen) |
| Detect's early read meets a protected folder | A file-access prompt for an agent the person may be about to untick | Detect reads early only from folders outside macOS's protected locations (Desktop, Documents, Downloads, iCloud Drive, removable volumes); an agent whose folder is in one is read only after **Read sessions**, and its row says so |
| Rune's text input can't hold a chip (no multi-line field, no change events, no text undo) | The Loadout can't edit | The first Stage 10 pull request checks it. If it fails, the editor becomes a read-only view with **Open in editor**, and the Loadout writes nothing in 1.0; the CLI's `cyber chip write` still works |
| The Scorecard later says chips don't help | The Loadout edits something that goes back to one text file | The Loadout is a thin layer over `chips::list`, `write` and `undo`; if chips go, it goes with them, and the rest of the app doesn't depend on it |
| The Loadout depends on chips.md's PR 6 and PR 8 and scorecard.md's PR 4 | The app is ready before the engine work it reads | Each screen part names the PR it reads ([What the app reads and writes](#what-the-app-reads-and-writes)); a part whose PR isn't merged by the tag shows nothing rather than a guess (no session counts, no chip in Search, no Scorecard tile) |
| An agent writes a chip with its own file tools | Instructions to every later session without the person | Named as a known limit in chips.md. The socket shows the new size and state at once, and Undo can't reverse it, since chips.md's undo refuses a chip that changed after the last save |
| A skill's switch writes an agent's settings file | A broken or changed `settings.json` for Claude Code | The write path is its own design, [skill-toggles.md](skill-toggles.md): one key, the bytes compared before writing, `permissions` checked unchanged, Undo of the one value, person-only |
| The skill switch's version check runs the person's login shell and `claude --version` | The shell's startup files run from the app; the binary may contact a server | The fixed install paths are tried before the shell; each run has a 2-second timeout; the page names the binary it checked; the check runs only for the Skills part ([skill-toggles.md](skill-toggles.md#the-version-check)) |
| A chip is renamed or deleted in Finder | A `chip:` line or a default names a chip that no longer exists; an undo record points at a name with no file | Sessions get chips.md's no-such-chip line; the socket disappears; Undo last save is offered only while `chips::undo_record` reports `undoable` (the record passes its checks and its `after` matches the file), so it isn't offered |
| Rune can't draw blurred text at 60 frames a second | Hello's arrival stutters or can't be drawn | The first Welcome pull request measures it; if it fails, the arrival uses opacity and a 4 point rise with the same timing |
| Detect's scratch index is left behind (a crash, a forced quit) | Sessions of an agent the person left out sit on disk | Scratch parts live in one folder of the home that the next launch deletes before anything else; nothing in them reaches the index without **Read sessions** |
| The first quote takes longer than two seconds on a large history | Index looks empty for longer | Reading starts while Detect is read, newest first; `scripts/first-run-check.sh` times it on a 2 GB history; the counting sentence always shows progress |
| Welcome's choices drift from the terminal's | The same person gets a different state from `cyber` than from the app | Every choice is an `onboard` input (the included set, Deliver's agents, the skip), and the parent's parity test drives both faces |

--------------------------------------------------------------------------------

## Alternatives Considered

#### A sidebar instead of a top bar
*   **Pros:** room for more sections; the common Mac layout.
*   **Cons:** four sections don't need it, and it takes width from the bento grid.
*   **Reason for rejection:** the Cons: four sections fit a top bar, and the grid keeps its width.

#### Activity folded into Home
*   **Pros:** one fewer section.
*   **Cons:** the day-by-day digest needs a list of its own.
*   **Reason for rejection:** the maintainer left it open; the design keeps the section, backed by the digest model so it costs no model of its own. Activity comes in 1.x, with the digest.

#### No menu-bar item, or off by default
*   **Pros:** no always-running process.
*   **Cons:** the glance (F2) needs the window.
*   **Reason for rejection:** settled by the maintainer: on by default, one switch to remove it. Superseded for 1.0 only: the item comes in 1.x, and until then closing the window quits the app.

#### No bundled CLI
*   **Pros:** a smaller bundle; the CLI stays one channel's.
*   **Cons:** a person who downloads the app also needs a terminal install.
*   **Reason for rejection:** settled by the maintainer; the stable-path rule keeps hooks off the bundle. Superseded for 1.0 only: the 1.0 app is built from the repository and uses the installed `cyber`; the bundle comes with notarisation in 1.x.

#### Flat tiles instead of drawn glass
*   **Pros:** simpler to draw.
*   **Cons:** loses the drawn-glass look the rest of this document specifies.
*   **Reason for rejection:** glass is drawn with gradients and a highlight, which Rune can do; blur stays where macOS provides it.

#### Sentence-case titles, as `CONTRIBUTING.md` asks today
*   **Pros:** easier to read; no change to the contributing rules.
*   **Cons:** loses the uppercase titles the look specifies ([Type](#type)).
*   **Reason for rejection:** titles stay uppercase and short, with sentence-case accessible names, and `CONTRIBUTING.md` is updated with the new app.

#### The Loadout as a section of Memory
*   **Pros:** no new section; a chip is something the person keeps, as a rule is.
*   **Cons:** Memory's items have evidence, a delivered row, a history and an undo; a chip has none of these and needs an editor and limits instead.
*   **Reason for rejection:** two kinds of thing in one list would each get controls that don't fit them ([Information architecture](#information-architecture)). With Activity in 1.x, the capsule keeps four sections in 1.0.

#### A hue per chip
*   **Pros:** chips are told apart at a glance.
*   **Cons:** it breaks the one-accent rule, colour alone fails people who can't tell the hues apart, and a palette per person's chips can't be checked for contrast in advance.
*   **Reason for rejection:** the project's look wins. Chips are told apart by name, glyph and letter ([Telling chips apart](#telling-chips-apart)).

#### A plain list of chips
*   **Pros:** the simplest table, and a list row carries the same parts (the socket's fallback).
*   **Cons:** none in what it shows; it is a look-and-feel choice.
*   **Reason for rejection:** the board matches the bento grid's tiles and gives each chip a fixed place with its size and state on it. Where Rune can't draw it, the list is the fallback.

#### Edit chips only in the person's editor
*   **Pros:** cyber keeps "never writes a chip"; the app stays "not a notes editor"; no write path to secure.
*   **Cons:** another editor saves whatever it holds straight into the file every new session reads. A chip over the cap is then delivered to no session until someone notices, and an edit saved over a change made elsewhere is lost with no record. cyber's write refuses both before the file changes: the cap is checked on write, the bytes the editor opened are compared, and the replaced text is kept for Undo ([chips.md](chips.md#writing-a-chip)).
*   **Reason for rejection:** the Cons: only cyber's write checks the cap and the bytes opened, and keeps the replaced text. Editing in another editor still works, and is the Loadout's fallback if Rune's text input can't hold a chip ([Risks](#risks-and-mitigations)).

#### Save a chip in one click, with Undo, as keep does
*   **Pros:** one less step; Principle 3 already allows one click for keep and undo.
*   **Cons:** keep changes one rule; a chip is an instruction to every later session, and the CLI asks before it writes one. A one-click save would make the app the easier path to a write the CLI guards.
*   **Reason for rejection:** save and undo take the same sheet as the CLI's question, so the person check is the same on both paths.

#### Delete and rename in the app
*   **Pros:** the whole life of a chip in one place.
*   **Cons:** both change what a `chip:` line or a default names, and chips.md's write path has neither command; adding them is a second write path to design and test.
*   **Reason for rejection:** not in two days. Show in Finder covers both, and undoing a new chip is the one delete.

#### Guess the skills a chip expects from its words
*   **Pros:** no change to the chip file.
*   **Cons:** the Loadout can't tell a skill's name from an ordinary word ("design", "review"), so "missing" would be wrong in both directions, and it could never say a skill is expected that the text doesn't spell.
*   **Reason for rejection:** expected skills need a field in the chip file, a format change with its own design, in 1.x ([Instincts, chips and skills](#instincts-chips-and-skills)).

#### Restore inside the app
*   **Pros:** no terminal on a new laptop.
*   **Cons:** the restore needs the recovery key and a bucket's keys typed into a window an agent might drive, and it replaces the whole home.
*   **Reason for rejection:** restore stays in the terminal in 1.0; Welcome shows the command and waits for the restored home.

#### A ready-made glass component library ([Liquid Glass UI](https://liquidglass.onemorethink.dev/docs/button-group), MIT)
*   **Pros:** real refraction, springs and accessible components (button group, tabs, sheets, toasts) already built and documented.
*   **Cons:** its components are React, drawn with WebGL2 on a canvas behind the DOM. The app is Rust on Rune, with no web view, and the docs site runs no script.
*   **Reason for rejection:** not usable as a dependency. Its button group's behaviour is adopted as the Button group component above (actions only, a toolbar with one tab stop and arrow keys, words revealed beside icons), and its rule that a lasting choice is tabs, not a button group, is the section capsule's.


#### Welcome: keep the two tiles, change only the copy
*   **Pros:** no new layout; the earlier mockup stands.
*   **Cons:** buttons sat inside the content tile, so a step's "no" moved with its content and could fall below the fold; two numbers competed on every step.
*   **Reason for rejection:** the fixed decision column puts both buttons in one place on every step.

#### Welcome: no Hello, open on Install
*   **Pros:** one screen fewer, and no screen outside `onboard`.
*   **Cons:** the first thing a person sees is a path and a signature, before being told what Cyber does or that nothing leaves the Mac unasked.
*   **Reason for rejection:** Hello carries that sentence and the way out, and costs one screen with no state of its own.

#### Welcome: index on Detect's press, then a running count
*   **Pros:** no scratch index; nothing read for an agent the person leaves out; no provisional list.
*   **Cons:** the person waits 10 to 60 seconds after choosing, with a bar and a number.
*   **Reason for rejection:** the maintainer kept the head start and the streamed quotes; the scratch index and the 30-day cut make them safe.

#### Welcome: hooks for every agent by default
*   **Pros:** full coverage at once, as `cyber setup` with no `--agent` does.
*   **Cons:** the largest write is the default at the moment trust is lowest.
*   **Reason for rejection:** one agent first, with the others one tick away and recorded as declined rather than missing.

#### Welcome: leave agents out only in Settings
*   **Pros:** Detect stays a list.
*   **Cons:** an agent the person does not want in the index is indexed, and read every night, until they find Settings.
*   **Reason for rejection:** the choice belongs before the read; Settings › Agents changes it later.
--------------------------------------------------------------------------------

## Decisions

Settled by the maintainer on 2026-12-06:

1.  **The app carries the CLI.** The `.app` bundles `cyber` and `cyber-sync`, and puts them at a stable path, so one download sets up both. (In 1.x, by decision 17; the 1.0 app uses the installed `cyber`.)
2.  **The menu-bar item is on by default,** with one switch in Settings › General to remove it. (In 1.x, by decision 17.)
3.  **No Linux app in 1.0.** The CLI covers Linux; an app build there is reconsidered after 1.0 if people ask for it.
4.  **Activity stays its own section,** reached from the capsule and from Home's "This week" tile, and backed by the digest. (Superseded for 1.0 by decision 17: Activity comes in 1.x, with the digest.)
5.  **No Account screen in 1.0.** Sign-in comes with the hub in 1.x.
6.  **The app releases through today's `app` job in `release.yml` and `app-release-check.yml`,** modified to sign with a Developer ID, notarise and staple. The pull-request check builds unsigned and needs no signing secret. `app.yml`, today's app workflow, is replaced by the new app's checks and the `app-screens` job. (Signing and notarising are 1.x, by decision 17; the 1.0 app is built from the repository and ad-hoc signed.)

Settled with this revision, after review:

7.  **No pause.** The only learning switch is automatic keeping (`auto_keep`). Stopping delivery isn't offered: it works against the product's first job, and the CLI has no such command.
8.  **No redo, no snooze, no `⌘Z`.** Undo is per item and in the toast; "Not now" closes a sheet.

Settled by the maintainer on 2026-12-09, with this amendment:

9.  **The app is back in 1.0,** with Welcome, Home, Memory (rules only), Search, Settings and the Loadout. Activity, the menu-bar item and every backup screen wait for 1.x. (Narrowed by decision 17: Welcome also waits for 1.x.)
10. **The Loadout is where chips are edited,** and it shows each chip's size against chips.md's 9 000-byte cap, the one limit a chip has to fit.
11. **Chips are told apart by name, glyph and letter; lime stays the only accent.**
12. **The Scorecard has no section of its own:** its counts on Home, the holdout in Settings › Instincts, chips and skills, and each session's chip in search results.

Settled with this amendment, for the maintainer to confirm:

13. **The Loadout is a section, not part of Memory** ([why](#information-architecture)).
14. **Saving a chip is a person-only write through chips.md's write path,** `cyber chip write` and `cyber chip undo` ([Writing a chip](chips.md#writing-a-chip)), each behind the confirmation sheet; undoing a new chip deletes it.
15. **No delete or rename of a chip in the app** in 1.0; Show in Finder.
16. **The small capsule component is called Badge,** so "chip" means only a chip.

Settled by the maintainer on 2026-12-10:

17. **1.0 is tagged within two days.** The app ships what [What 1.0 ships](#what-10-ships) lists; Welcome, Activity, the menu-bar item, backup, automatic keeping, proposals, the digest and notarisation come in 1.x.
18. **The Loadout edits chips in 1.0,** with the smallest write path: person-only, with Undo, and an agent's own file writes named as a known limit.
19. **Settings has a page for Instincts, chips and skills** in 1.0 ([Instincts, chips and skills](#instincts-chips-and-skills)), with a switch on each skill where the agent has a documented one.

Settled with this revision, for the maintainer to confirm:

20. **The Scorecard shows counts only in 1.0;** its verdict comes in 1.x, with scorecard.md's.
21. **The skills a chip expects wait for 1.x;** nothing records them in 1.0. The app offers no launcher entry per chip; a default chip is set per profile or project ([scorecard.md](scorecard.md#the-default-chip)).
22. **A chip's letter and glyph come from its name alone,** so they never change when another chip is added.
23. **Skill switches in 1.0 cover Claude Code's personal skills only,** through [skill-toggles.md](skill-toggles.md); Codex's comes in 1.x, plugin skills show Claude Code's own plugin command, and OpenCode's stay read-only.

Settled by the maintainer on 2026-12-12, after the design review:

24. **Welcome has one decision per step, in a fixed frame,** with the evidence at the left and a decision column at the right, and one Primary and one `Secondary` leave button per step ([Welcome](#welcome)).
25. **Welcome opens on Hello,** shown while `onboard` has not started. **Skip setup** on Hello, Install or Detect records the skip through `onboard`, and Home then offers **Set up Cyber**; Welcome does not reopen by itself.
26. **Welcome has three moves of its own:** Hello's arrival with a blur (an opacity fallback where Rune can't blur text), the step slide, and a quote added in Index. They are the only motion in the app that departs from "pages switch at once", and they use the existing durations.
27. **Detect reads into a scratch index while the person chooses, Index shows quotes as they are counted, and Deliver starts with the agent used most.** An agent unticked at Detect goes to `exclude_roots`; an agent unticked at Deliver is recorded as declined. The `onboard` side is the parent's 2026-12-12 amendment.
