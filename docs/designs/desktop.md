# hippo for desktop: flows, screens, components, look and feel

*   **Author:** Chakravarthi Chintapatla
*   **Status:** Draft, revised after review
*   **Date:** 2026-12-06
*   **Parent:** [hippo-1.0.md](hippo-1.0.md), [The desktop app](hippo-1.0.md#the-desktop-app-desktopmd) and Goal 13

This is the child design for the desktop app. The parent decides that the app exists, that it is built on [Rune](https://github.com/anomalyco/rune), and that it writes only through `hippo-core`. This document decides what a person sees and does in it: the jobs, the flows, every screen, the components, the look and feel, what it reads and writes, how it updates, what it removes, and its risks.

**Revision.** A fresh-context review (design, comprehension, scope) found that the first draft gave the app controls the CLI lacks (a pause, a snooze, redo), skipped the parent's confirmation for person-only actions, measured coverage on an agent that can't be measured, and left Welcome, Needs you, Activity and Forget unspecified. This version settles each. The look the maintainer chose stays.

--------------------------------------------------------------------------------

## What the app is for

Four jobs, in the order a person meets them:

1.  **Set hippo up without a terminal.** From a downloaded app to a rule the next session starts with.
2.  **See that it works.** In five seconds: is every session getting its memory, and what did hippo learn?
3.  **Find something and fix it.** Search what hippo remembers, read where it came from, undo it, and decide what waits for the person.
4.  **Change what hippo does.** Agents, sources, schedule, learning, backup.

Joining a team comes in 1.x, with the hub. 1.0 has no screen for it.

**What it is not:**
*   **Not a transcript reader.** Past sessions open as short excerpts around the evidence, not as full conversations.
*   **Not a notes editor.** Notes open in the person's editor.
*   **Not for agents.** Agents keep the CLI, the hooks and MCP. Nothing an agent needs is only in the app.
*   **Not a second CLI.** Every write it makes is a CLI command too ([What the app reads and writes](#what-the-app-reads-and-writes)). It has no pause, snooze or redo of its own.
*   **Not online.** It opens no network connection. Backups to a bucket go through `hippo-sync`, and updates come from the Homebrew cask or `hippo app install`.

## Principles

1.  **One sentence first.** Home and Welcome open with one sentence that answers their question ("hippo is working: 99% of sessions got their memory"). Memory and Activity open with their count.
2.  **Every number opens its evidence.** A count is a link to the list behind it, and every item in a list links to the turns it came from.
3.  **Undo for what undoes; a confirmation for what only the person may do.**
    *   Keeping, dismissing and undoing a rule or item happen at once, with Undo in a toast and in the item's history. Each is a person-only command in the CLI; in the app the click is the person's ([Person-only actions](#person-only-actions)).
    *   A confirmation sheet, with a confirm button that is not the default, comes before each action that loosens a setting, writes outside `$HIPPO_HOME`, sends data to a new place, or can't be undone: turning `Propose` on, applying a proposal, turning automatic keeping on, setting up or changing the backup, a new recovery key, forget, and an undo that rewrites a note.
4.  **The CLI's words.** Rule, fact, decision, open work, coverage, digest, start block, proposal, person, repository. A person who learns them in the app can read `hippo --help`.
5.  **Calm.** The app is opened a few times a week. It shows a badge only when something needs the person, never for "new things learned", and it posts no notifications.
6.  **Keyboard first.** `⌘K` searches from anywhere; every button and section has a key listed under [Keys](#accessibility-and-keys).
7.  **Honest about data.** Every action that could send something off the machine says what, where and why, before it does ([Data that leaves the machine](#data-that-leaves-the-machine)).

--------------------------------------------------------------------------------

## Information architecture

```text
┌ Window ──────────────────────────────────────────────────────────────────┐
│ ● ● ●  hippo     ( HOME · MEMORY · ACTIVITY · SETTINGS )        (⌕) (bell) │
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
*   **Memory:** everything hippo remembers, filtered by kind, scope and state, with search, detail, and the decisions that wait for the person.
*   **Activity:** the digest, day by day. Home's "This week" tile opens it.
*   **Settings** is the fourth section (`⌘,` or `⌘4` opens it), not a separate window.
*   **Welcome** is not a section. On first launch it takes the window, and the capsule shows its steps instead of the sections. It can be run again from Settings › General; on a home that is already set up it starts at Draft and keeps what exists.
*   **The menu-bar item** is on by default (Settings › General has the switch). It shows the status, 14 days of coverage, three counts and **Open hippo**.
*   **The window's life.** Closing the window leaves the app in the menu bar when the item is on, and quits it when the item is off. The app has a Dock icon while a window is open. With the item off, the app is reopened from the Dock, Spotlight or Launchpad.

--------------------------------------------------------------------------------

## Flows

### F1. First launch

```text
Welcome ─► Install ─► Detect ─► Index ─► Draft ─► Keep ─► Deliver ─► Schedule ─► Home
            │           │          │ no model CLI found
            │           │          └─► Home, with "Add a model to draft rules" in Needs you
            │           └─ "Do you have a hippo backup?" yes ─► Restore (in a terminal) ─► Home
            └─ a home already set up (from the CLI or a restore) ─────────────────────► Home
```

The steps are the parent's [first run](hippo-1.0.md#install-and-the-first-ten-minutes-first-runmd), through `hippo_core::onboard`, with the same names. Quitting at any step resumes there. [Welcome](#welcome) gives each step's screen.

### F2. The weekly glance

Menu bar: the status dot → the panel ("hippo is working", 14 days of coverage, kept 3) → **Open hippo** → Home. Home's sentence says whether anything needs the person. If nothing does, there is nothing to do.

### F3. Undo something hippo learned

Home, "This week" → **Kept by hippo 3** → Activity, filtered to automatic keeps in the last 7 days → the row "Run migrations before tests" → Memory opens on it → its evidence (three quoted corrections, each with session, agent and date) → **Undo** → the item shows "Undone" in its history, and a toast says "Undone. Same as `hippo lessons undo 01JEXAMPLE…`". Undoing an undo is keeping the rule again, from its Waiting state.

### F4. Find something

`⌘K` → type "migrations" → results grouped: Memory (2), Notes (1), Sessions (6), at most 5 a group with **Show all** → `↵` on a fact → Memory opens on it → "From session 4f2a…, Claude Code, 2 Dec" → **Show turns** opens the excerpt around the evidence in a sheet.

### F5. Apply a proposal to an agent file

Home, Needs you: "2 proposed edits to CLAUDE.md" → **Review** → the proposal sheet: the diff (`DiffView`, unified), the reason for each hunk and its evidence → **Apply** (applies the whole proposal; Return does not press it) or **Not now** (closes the sheet; the proposal stays in Needs you). After Apply, a toast with Undo.

### F6. Fix a coverage gap

Home's lead tile: "99% of sessions got their memory", a red ring in the coverage field, and "1 started without memory: the Claude Code profile work2 has no hook." → **Install hook in work2** → toast "Installed. The next session in work2 gets its memory." The line and its button go when a session in work2 is delivered.

### F7. Change a setting only the person may change

Settings › Memory sources → "Claude Code memory, work profile" `Read` → `Propose` → a confirmation sheet: "hippo will propose fixes to this file. Nothing in it changes until you apply one." → **Turn on proposals** (not the default button) → the setting applies. The same change from an agent, through `hippo memory sources`, is refused.

### F8. Set up the backup

Home, Needs you: "No backup yet" → **Set up** → a sheet: where (a folder, or an S3-compatible bucket with its endpoint, name and access keys) → what will be sent and where → **Set up backup** → the recovery key, shown once as 12 words, with **Print…** and **I stored it** → the first backup runs in the background, and a toast says when it is done. Settings › Backup shows it from then on. The fields and checks are `backup.md`'s.

### F9. Decide what waits

Home, Needs you: "2 rules wait for you" → **Review** → Memory, filtered to Waiting → the first item: its text, its evidence, and why it waited ("names a command: `docker`") → **Keep**, **Edit and keep** or **Dismiss** → the next one. A merge or a contradiction upkeep found shows in the same list as a proposal, with **Apply** (behind the confirmation sheet when it changes an agent file) or **Dismiss**.

### F10. Forget a session

Memory, an item's evidence → **Show turns** → the excerpt sheet → **Forget this session…** → a confirmation sheet that lists what will be removed (the session in the index, everything derived from it, its copies in the backup) and what hippo can't reach (notes already committed, copies outside hippo), with a checkbox **Also delete the agent's own transcript** → **Forget** (not the default button) → a progress line while the backup is rewritten → the report, as `hippo forget` prints it. Forget has no undo, and the sheet says so.

--------------------------------------------------------------------------------

## Screens

### Welcome

Two tiles under the step capsule (`Install · Detect · Index · Draft · Keep · Deliver · Schedule`; finished steps carry a dot). The left tile holds the step's content and its buttons at the bottom right, the primary one in lime; the right tile shows the number the step found and how it was found.

| Step | Left tile | Right tile | Buttons | Sends data |
|---|---|---|---|---|
| **Install** | "Add `hippo` to your terminal": where the engine goes ([The engine the app uses](#the-engine-the-app-uses)), and the `PATH` line when `~/.local/bin` is not on it | The version and the checked signature | **Continue** | No |
| **Detect** | The table of agents, profiles, sessions and date span, and where the index will live; then "Do you have a hippo backup?" | Agents found | **Index my sessions**; **Restore from a backup** shows the `hippo restore` command to run in a terminal and waits for the restored home | No |
| **Index** | A progress bar with a running count; then the first result: the corrections repeated most, quoted (the mockup) | Corrections, in dot-matrix numerals, and per agent | **Draft rules**; **Not now** goes to Home with "Draft rules" in Needs you | No; the consent note for the next step sits above its button |
| **Draft** | Each draft streams in with the reviewer's verdict; rejections show their reason | Drafts confirmed, of drafted | **Continue** | Redacted turns, to the person's model provider, after the press on Index's **Draft rules** |
| **Keep** | Each confirmed draft with its evidence: **Keep**, **Edit and keep**, **Dismiss** | Kept so far | **Continue** | No |
| **Deliver** | The agents and profiles, the files hooks will be written to, then the exact start block the next session gets | Agents with hooks | **Install hooks** | No |
| **Schedule** | "Run every night at 03:30?" (a time picker), how to undo a rule, and how to remove hippo | — | **Finish** | No |

*   **Branches.** No agents found: Detect says which folders it looked in and offers **Look again**. No corrections: Index says so and goes to Deliver, since a start block still helps. No model CLI: Index stops with the commands hippo looks for, and Home lists "Add a model to draft rules". A model call fails: Draft shows the error, keeps what was drafted, and offers **Try again**. Every draft rejected: Keep says so and goes on to Deliver.
*   **Esc** closes a sheet first. With none open, it goes back one step, but never back past Draft, Deliver or Schedule once done: their effects (model calls made, hooks written, a schedule installed) stay, and Settings changes them.

```text
 ( • INSTALL · • DETECT · [INDEX] · DRAFT · KEEP · DELIVER · SCHEDULE )
 ┌──────────────────────────────────────────────┐ ┌ READ IN 41 S ─────────┐
 │ YOU CORRECTED YOUR AGENTS 212 TIMES           │ │ 1 240 SESSIONS        │
 │ IN 30 DAYS. THE THREE YOU REPEATED MOST:      │ │                       │
 │ ┌──────────────────────────────────────────┐ │ │       2 1 2           │
 │ │ "no, run the migrations first"  11 times │ │ │    (dot matrix)       │
 │ │  Claude Code, Codex · last on 3 Dec      │ │ │     CORRECTIONS       │
 │ ├──────────────────────────────────────────┤ │ │                       │
 │ │ "use pnpm here, never npm"       7 times │ │ │ Claude Code   131 ●●● │
 │ ├──────────────────────────────────────────┤ │ │ Codex          58 ●●  │
 │ │ "don't push to main"             5 times │ │ │ Cursor         23 ●   │
 │ └──────────────────────────────────────────┘ │ │                       │
 │ ⓘ Next, hippo drafts rules with your own      │ │ Found without a       │
 │   `claude -p`: about 9 calls. The redacted    │ │ model.                │
 │   turns go to your model provider, nowhere    │ │                       │
 │   else.            [ Not now ] [ Draft rules ] │ │                       │
 └──────────────────────────────────────────────┘ └───────────────────────┘
```

### Home

A bento grid: one lead tile, three small tiles under it, one tall tile on the right.

```text
 ┌ HIPPO IS WORKING ─────────────────────────────────┐ ┌ LEARNING FROM ────────┐
 │ 99% OF SESSIONS GOT THEIR MEMORY    ┌ acme/api ─┐┌─│ │ 4 AGENTS · 2 REPOS    │
 │   ·  · ◉ ·  ·  ✚ TODAY               │ 23 rules  ││ │ │                       │
 │ · ·· ·· ·· · ○ ·                     │ 214 sess. ││ │ │   (the hippo mark)    │
 │ ··············                       │ Cl Cx Cu  ││ │ │                       │
 │ 100 sessions in 14 days, one dot     │ [OPEN]    ││ │ │ AUTO KEEP (⏻) ON|OFF  │
 │ each. 1 started without memory…      └───────────┘└─│ │                       │
 │                    [ INSTALL HOOK IN WORK2 ]        │ │   ╭── 11 ──╮  REPEATS │
 └─────────────────────────────────────────────────────┘ │   of 13      AVOIDED │
 ┌ START BLOCK ─┐ ┌ NEEDS YOU   ● 2 ─┐ ┌ THIS WEEK ─────┐ │                       │
 │  ┌──────┐    │ │ 2 proposed edits │ │ Kept by hippo 3│ │                       │
 │  │1.9 KB│    │ │ to CLAUDE.md     │ │ Kept by you   1│ │ Hooks 6 agents ·      │
 │  └──────┘    │ │ [REVIEW]         │ │ Reverted      1│ │ Backup 9 days ago     │
 │ Budget 2.3 KB│ │ No backup, 9 days│ │ Went stale    1│ │                       │
 │ [DETAILS ›]  │ │ [BACK UP NOW]    │ │ Retired 1 · Waiting 2│                   │
 └──────────────┘ └──────────────────┘ └────────────────┘ └───────────────────────┘
```

**The status sentence**, first match wins:

| State | When | First line (lime, or muted when not working) | Second line |
|---|---|---|---|
| **Engine too old** | `format.json` is newer than the app's engine | hippo needs an update | "This home was upgraded by hippo <version>. Update the app." |
| **Error** | The last ingest or nightly run failed, or the index can't be opened | hippo hit a problem | The error in one sentence and its fix, with **Copy diagnostics** |
| **Not working** | No hooks installed, or the coverage row is Problem (below 90% with at least 20 eligible sessions) | hippo is not working | Why, with the fix as the tile's button |
| **Indexing** | An ingest is running | hippo is reading | "Indexing 1 240 new sessions", a progress bar; data shown is from before |
| **Working** | Otherwise | hippo is working | "<rate> of sessions got their memory" |

What needs the person doesn't change the sentence: it shows in Needs you and on the bell.

*   **The lead tile's coverage field** shows exactly `hippo doctor --coverage`'s report for 14 days: one column per day, one dot per eligible session, at most 15 a column (a busier day shows its count above the column). A red ring is a miss; a ringed lime node above a column is a day hippo kept a rule; the cross marks today. Agents outside Goal 1's target (Cursor, Muse, Command Code) are not dots; they are listed under the field as "not measured". When a miss has a fix, the fix is the tile's button.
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
*   **This week** counts the last 7 days from the digest: kept by hippo, kept by you, reverted, went stale, retired, waiting. Each number opens Activity, filtered to it.
*   **The tall tile**:
    *   "Learning from N agents · M repositories": agents and repositories with a session in the 14 days.
    *   **Auto keep**, the switch for `auto_keep`. Turning it off is immediate; turning it on is person-only and takes the confirmation sheet. When the brake turned it off, the switch says "Off: 2 of 6 automatic keeps were reverted".
    *   **Repeats avoided**: of this week's sessions a rule applied to, how many did not see its correction again. It shows only once the Stage 2 audit has passed (the parent's Goal 8); until then the gauge reads "Not measured yet", and with no session a rule applied to, "No rule applied this week".
    *   At its foot, two chips: **Hooks** (agents with hooks installed; ok when every agent found has one, warn when one lacks it, bad when the coverage row is Problem) and **Backup** (age of the last snapshot; ok under 2 days, warn up to 3, bad beyond or failing).

### Memory

Three tiles: filters, the list, the selected item.

```text
 ┌ KIND ────────┐┌ 45 ITEMS ──────────────────────────┐┌ RULE · acme/api · ● From you ──┐
 │ [All      45]││ EVERYTHING HIPPO REMEMBERS          ││ Run migrations before tests    │
 │  Rules    23 ││ ( ⌕ Search memory             ⌘F )  ││ Kept by hippo on Sat, after a  │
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
    | In use | **Undo**, **Copy command** | `hippo lessons undo <id>` or `hippo memory undo <id>` |
    | Waiting | **Keep**, **Edit and keep**, **Dismiss** | `hippo lessons keep <id> [--text …]`, `dismiss <id>`; `hippo memory keep|dismiss <id>` |
    | Stale | **Undo the mark**, **Retire now** | `hippo memory undo <id>`, `hippo memory retire <id>` |
    | Retired | **Copy command** | — |
    | Proposal | **Review** (the proposal sheet), **Dismiss** | `hippo memory apply|dismiss <id>` |

    **Copy command** copies the CLI command that does the same, so the person can run it or read it.

### Activity

The digest, day by day, from the same model `hippo digest --since <date> --until <date> --json` reads (`lesson-gates.md`'s digest, built on `hippo-view`'s `night::morning`).

```text
 ┌ 14 DAYS ─────────────────────────────────────────────────────────────┐
 │ CHANGES HIPPO MADE                     ( All · Kept · Reverted · … )   │
 │ Sun 6 Dec   kept 2 · reverted 1 · stale 0 · notes changed 1     ›    │
 │ Sat 5 Dec   kept 1 · waiting +1                                   ›    │
 │ Fri 4 Dec   nightly run failed: model CLI not found               ›    │
 │ …                                              [ Show 14 more days ]   │
 └──────────────────────────────────────────────────────────────────────┘
```

*   **A day opens its changes:** each rule or item kept, reverted, marked stale or retired, each note dreaming changed, and what the reviewer rejected and why. Each change has its undo; an undo that rewrites a note asks first (`CONTRIBUTING.md`'s revert rule).
*   **The filter** chips are the This week counters. Home's counters open Activity with one chosen and the 7 days shown.
*   **A failed or skipped night** is a row of its own with its reason. A run started from Settings › Schedule appears on its day.
*   It replaces today's morning screen and `hippo view morning`.

### Search

`⌘K` or the top bar's search button opens a search sheet over memory items, notes and sessions, the same as `hippo recall`. Results are grouped (Memory, Notes, Sessions), at most 5 a group, with **Show all** opening Memory with the query. `↵` on an item opens it in Memory; on a note, opens it in the person's editor; on a session, opens its excerpt sheet. It has no commands in 1.0.

### Settings

The fourth section. A tile with the section list sits on the left; the chosen section fills the tile on the right. Each control writes one config key or runs one CLI command.

| Section | Control | Type, default | CLI or key |
|---|---|---|---|
| **General** | Launch at login | Toggle, on | macOS login item (`SMAppService`) |
| | Menu-bar item | Toggle, on | App preferences |
| | Appearance | System, light, dark | App preferences |
| | Run Welcome again | Button | `hippo setup` |
| **Agents** | Each agent and profile found: its hook state, its last delivered session | **Install** or **Repair** | `hippo hooks install --agent <a>` (`--all` for every profile) |
| **Memory sources** | Each source: `Off`, `Read`, `Propose` | Segmented capsule, `off`; `Propose` takes the confirmation sheet; Codex's memories have no `Propose` | `hippo memory sources <id> <level>` |
| **Learning** | Automatic keeping | Toggle, on; on takes the confirmation sheet | `hippo lessons auto on|off` |
| | Model command | A choice of the model CLIs found, or **Other…** for a command line; a change asks for consent again | `hippo settings set model_command …` |
| | Nightly call budget | Number, 0–100, 20 | `hippo settings set memory.max_calls_per_night …` |
| **Schedule** | The nightly time | Time picker, 03:30 | `hippo settings set dream_at <time>`, then `hippo schedule install` |
| | **Run now** | Button | `hippo dream`, the nightly job's own command |
| **Backup** | The repository, the last snapshot and its result, whether the key is stored | Read only | `hippo backup status` |
| | **Back up now**, **Check**, **New recovery key…**, **Change destination…** | Buttons; the last two take the confirmation sheet | `hippo backup`, `hippo check`, `hippo backup rekey`, `hippo backup setup` |
| **Advanced** | `$HIPPO_HOME`'s path, size and free space; the path to `config.toml` | Read only | `hippo doctor` |
| | **Open in editor** | Button | Opens `config.toml` in the default text editor |
| | **Copy diagnostics** | Button | `hippo doctor --json`, with paths under the home folder written as `~` and never a key |

Start-block budgets are not in Settings: they are untested starting guesses, and `config.toml` holds them.

### Menu-bar item

On by default. The icon is the hippo mark with a dot: lime when something needs the person, otherwise the status colour (green, amber, red). The panel is frosted glass.

```text
 ● hippo is working                  ( ● 2 need you )
 ┌ COVERAGE · 14 DAYS ───────────────────────── 99% ┐
 │ one column of dots a day, one dot a session       │
 └───────────────────────────────────────────────────┘
 ┌ KEPT 3 ┐ ┌ AVOIDED 11 ┐ ┌ BACKUP 9 d ┐
 [ OPEN HIPPO ]
 ──────────────────────────────
 Settings…                    ⌘,
 Quit hippo                   ⌘Q
```

*   The counts are the last 7 days. **Avoided** follows the gauge's rule: "–" until the audit has passed. Each tile and the "need you" chip open the window on what they count.
*   If Rune has no status item, the item is deferred to 1.x; nothing else depends on it ([Components](#components)).

### Mockups

Static mockups of the screens above, drawn in HTML with the tokens below and synthetic data. They fix the look and feel, not the pixels: the app is built with Rune's components. Where the text and a mockup differ, the text wins. The direction (glass tiles in a bento grid, a capsule nav, round icon buttons, one accent) was chosen by the maintainer from a reference dashboard on 2026-12-06; nothing from that reference is copied.

| | |
|---|---|
| ![Welcome, the first result](../assets/designs/desktop-welcome.webp) | ![Home, dark](../assets/designs/desktop-home-dark.webp) |
| ![Home, light](../assets/designs/desktop-home-light.webp) | ![Memory](../assets/designs/desktop-memory.webp) |
| ![Search](../assets/designs/desktop-search.webp) | ![Settings, memory sources](../assets/designs/desktop-settings.webp) |
| ![The menu-bar item](../assets/designs/desktop-menubar.webp) | ![A proposed change to CLAUDE.md](../assets/designs/desktop-sheet-proposal.webp) |

--------------------------------------------------------------------------------

## States

| State | What the person sees |
|---|---|
| **Loading** | After 200 ms, skeletons shaped like the content; never a spinner in the middle of a screen |
| **Empty, new install** | Home: the sentence "Nothing learned yet", the coverage field empty with "Sessions show here as they start", Needs you and This week empty, and "hippo learns from your sessions; the first nightly run is at <the scheduled time>" with **Run now** |
| **Empty lists** | Memory: "Nothing here yet" with the filter that hid things; Activity: "No changes in these days"; search: "Nothing found" and the query, which is logged as an empty search (the parent's `searches.jsonl`) |
| **No model CLI** | Home works; Needs you says "Add a model to draft rules" with the commands hippo looks for |
| **Indexing, or a nightly run in progress** | The sentence says so with a progress bar; the data shown is from before |
| **A write fails** | An action shown at once goes back, and one plain sentence says why, with **Try again** (`CONTRIBUTING.md`) |
| **Apply refused** | "CLAUDE.md changed since this was proposed. hippo will propose again tonight." The proposal closes |
| **Undo of an applied proposal after the file changed** | Refused the same way; the snapshot stays in `snapshots/agent-files/` and **Show snapshot** opens it |
| **Backup failing** | The Backup chip turns bad; Needs you names the reason (unreachable, full, the keychain locked, the key missing) |
| **Model CLI fails to sign in** | Activity's row for the night and a Needs-you item with the CLI's own message |
| **`$HIPPO_HOME` not mounted** | The sentence: "hippo's home on <volume> is not mounted", and nothing else loads |
| **Disk full** | The sentence names the volume and the space hippo needs |
| **Engine too old** | The status sentence's first row; the app writes nothing |

--------------------------------------------------------------------------------

## Person-only actions

The parent names the commands only the person may run, and requires the person's confirmation for each. The app is the person, but anything that can drive the app (an agent with Accessibility permission, a headless render, a URL) must not be.

*   **The actions the app exposes:** keep, edit-and-keep, dismiss and undo of a rule or item; `Propose` on a source; apply a proposal; automatic keeping on; set up or change the backup; a new recovery key; forget.
*   **Keep, dismiss and undo** take one click, with Undo in the toast. They loosen nothing that the agent path in the CLI doesn't already allow for asked lessons, and each is reversible.
*   **The rest take a confirmation sheet** whose confirm button is not the default (Return and Space don't press it) and names the action ("Turn on proposals", "Apply 2 edits", "Forget"). Only that button's handler builds the `hippo-core` value that proves the person (`PersonConfirmed`), the same value the CLI builds after its terminal check; `agent_files::apply` and the other person-only functions take nothing else.
*   **Refused, with a sentence saying why:** every person-only action when the app was started with an agent marker in its environment (`CLAUDECODE`, Codex's and the plugins' variables, `HIPPO_RUNNER`), and in headless mode.
*   **No URL scheme.** The app registers none, so no link can act in it.
*   **Residual risk.** A process with macOS Accessibility permission can press the confirm button, as an agent with a pseudo-terminal can type into the CLI. The digest records every person-only change, which is the remaining defence.

## Data that leaves the machine

| Action | What | Where | Asked |
|---|---|---|---|
| Draft (Welcome) and the nightly runs | Redacted turns, notes and items | The person's model provider, through their model CLI | Before the first call, and again when the model command changes |
| Backup to a bucket | Every transcript, the index and the per-person files, encrypted with the recovery key | The bucket | When the backup is set up, and again when its destination changes |

Nothing else leaves: the app opens no network connection of its own.

--------------------------------------------------------------------------------

## Components

hippo's components, built from Rune and its kit, `rune-kit`. "Custom" means drawn with Rune's own paths and text. The first pull request of Stage 10 checks every custom component and the status item against Rune's drawing API; a custom one Rune can't draw falls back to the plain form named.

| hippo component | Built from | Fallback | Used in |
|---|---|---|---|
| **Top bar** | Custom row in the window's title area: traffic lights, name, section capsule, round buttons | — | Every screen |
| **Section capsule** | `SegmentedControl` styled as a capsule; on Welcome it shows the steps | — | Every screen |
| **Round icon button** | `Button` (icon, circular) with an optional lime dot | — | Top bar |
| **Bento tile** | `Card` with the glass fill and 22-point corners, placed on the grid | — | Every screen |
| **Glass sub-card** | `Card`, 16-point corners, raised glass | — | Repository cards, needs-you items, evidence |
| **Tile title** | Two-line uppercase `text`; the lead tile's first line in lime | — | Every tile |
| **Chip** | `Badge` as a capsule, with an optional dot | — | Tile footers, kinds, agents |
| **Capsule button** | `Button`, fully round, uppercase label; lime when it is the screen's one primary action | — | Everywhere |
| **Button group** | One glass capsule holding related actions (Keep · Edit and keep · Dismiss; Undo · Copy command; the top bar's search and bell), with hairline separators. It is a toolbar: one tab stop, arrow keys move between its items, Home and End go to its ends; an icon-only item has an accessible name and shows its word beside the icon on hover or focus. It holds actions only: a choice that stays selected is the section capsule or a segmented capsule | Separate capsule buttons | Memory, Welcome's Keep, sheets, top bar |
| **Coverage field** | Custom: a dot grid, one dot per session, rings for misses, a lime node for a kept rule | One bar per day, misses in red | Home, menu bar |
| **Dot-matrix numeral** | Custom: 5 × 7 dots per digit, unlit dots faint | Geist, tabular | Home, Welcome, repository cards |
| **Gauge** | Custom: a 220° arc with ticks and a lime end dot | A plain line, "11 of 13" | Home |
| **Start-block chip** | Custom: a chip drawing with its size in dot-matrix numerals | The size in Geist | Home |
| **Auto-keep switch** | `Toggle` drawn as a round power button with an On/Off capsule; the button and the capsule both toggle | `Toggle` | Home |
| **Memory list** | `Table` with `TableState`, virtualised, sortable, rows as capsules | — | Memory |
| **Evidence quote** | Glass sub-card: quote text, agent chip, mono session id and date, "Show turns" | — | Memory, sheets |
| **Session excerpt** | `Markdown` (selectable) around the evidence turns, with the turns highlighted | — | Excerpt sheet |
| **Proposal diff** | `diff::DiffView`, unified, inside glass sub-cards, with the reason under each hunk | — | Proposal sheet |
| **Search** | `Dialog` with `Combobox`/`PopupList`, grouped results, `Keybind` hints | — | Everywhere, `⌘K` |
| **Segmented capsule** | `SegmentedControl` (`Off`, `Read`, `Propose`); a disabled option is struck through, with its reason under it | — | Settings |
| **Confirmation sheet** | `Dialog` with a non-default confirm button | — | Person-only actions |
| **Toast with undo** | `Toast` in a `ToastRegion`, bottom right, glass; 8 s with Undo, 4 s without; at most three stack | — | After every change |
| **Consent note** | `Callout` (`Info`) listing exactly what is sent and where | — | Welcome, Settings › Learning, backup setup |
| **Loading** | `Skeleton` in the shape of each tile | — | Every tile |
| **Status item** | Rune's tray or status-item API | None: deferred to 1.x | Menu bar |

Every component reads tokens from one `Kit`, built once from hippo's palette (below).

--------------------------------------------------------------------------------

## Look and feel

**Graphite glass.** Tiles of tinted glass on a warm graphite canvas, arranged as a bento grid, with lime as the only accent and the dot as the motif: one dot is one session.

### Colour

The app's palette starts from `brand/tokens.json` and changes it for glass. Stage 10 writes the values below back into `brand/tokens.json`, and rewrites `docs/site/check-tokens.mjs` to check them against the new app, because the two files it compares today (`app/hippo-app/src/ui/night/kit.rs` and `docs/site/demo/demo.css`) are removed. The app builds its `Kit` with `Kit::from_palette(PaletteSeed { bg, fg, accent })`, then hippo's semantic tokens on top:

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

*   **Lime is the one accent.** It marks what hippo learned from the person (the list's dots, the kept-rule nodes), what needs the person (the bell's dot), the auto-keep switch while on, the lead tile's first line, and the one primary button on a screen. On light backgrounds every lime mark and lime text uses the mark value, `#3F5A00`.
*   **Glass is drawn, not blurred.** A tile is a gradient fill, a 1-point highlight along its top edge, a soft border and a shadow (`0 18 40` black at 38% in dark, `0 14 32` at 10% in light), so it looks the same on every GPU and in headless renders. Real background blur is used only where macOS provides it: the menu-bar panel and the scrim behind a sheet.
*   **Kinds are told apart by a label,** not by colour.

### Type

*   **Geist** for the interface and **Geist Mono** for session ids, commands, paths and quoted terminal text. Both are under the SIL Open Font License and ship inside the app.
*   **Tile titles and buttons are uppercase**, a deliberate part of the look ([Alternatives](#alternatives-considered)). Titles are at most two lines; their accessible names are in sentence case, so a screen reader reads words, not letters. `CONTRIBUTING.md`'s "The app's interface" is updated in Stage 10 to allow them.
*   The type scale lives in the tokens: 20 for item titles, 15 for lead lines, 13–14 for body, 11–12 for labels.
*   **Dot-matrix numerals** for at most two hero numbers per screen. Every other number is Geist with tabular figures.

### Space and shape

*   **A bento grid** on an 8-point base: a 20-point margin and 14-point gaps between tiles.
*   **Corners:** 22 for tiles, 16 for sub-cards, fully round for capsules and round buttons, continuous (squircle) where Rune supports it.
*   **The window:** 1 100 × 720 by default, at least 880 × 600. Below 1 040 wide: on Home, the tall tile moves under the others and the grid scrolls; on Memory, the filters become a row of chips above the list and the detail opens as a sheet; in Settings, the section list becomes a capsule row.

### Motion

One tone for the whole app: **crisp**, because hippo is a work tool. Sheets spring in from where they were opened in about 220 ms and leave in about 150 ms; screens cross-fade; a removed row collapses and an undone one returns in place. The timings are tokens. **Reduce Motion** turns every move into an instant change or a plain cross-fade, and nothing moves that nobody caused, except skeletons while loading.

### Words

*   Plain sentences with real numbers: "11 repeats avoided this week", not "Great progress!".
*   No exclamation marks, no "AI", no "magic".
*   The CLI's terms, and the CLI command shown where it helps ("Same as `hippo lessons undo 01JEXAMPLE…`").
*   No caption narrates a control.

### Accessibility and keys

*   Every component fills Rune's accessibility tree: names, roles, values and live regions for toasts. The recovery key's words have the accessible name "recovery key, 12 words" and no value.
*   **Keys:** `⌘K` search; `⌘1`–`⌘4` Home, Memory, Activity, Settings (`⌘,` too); `⌘F` Memory's search; `Esc` closes the topmost sheet, then goes back a step in Welcome; arrows move in lists; `↵` opens; `Space` toggles; in a list, `K` keep, `D` dismiss, `U` undo. There is no `⌘Z`: undo is per item.
*   **Contrast** meets WCAG AA in both themes, each checked against the tile's fill, not the canvas: text and faint text at 4.5:1 (which is why dark faint is `#929290`), and lime marks at 3:1 (which is why light marks use `#3F5A00`). Stage 10's token check computes each pair.

--------------------------------------------------------------------------------

## What the app reads and writes

*   **Reads,** through the same `hippo-core` functions the CLI's `--json` output comes from:

    | Screen | Model |
    |---|---|
    | Home, menu bar | `coverage::report` (`doctor --coverage`), the digest (`hippo digest`), the hook log's start-block sizes |
    | Memory | `memory::show` and the lessons store; proposals |
    | Activity | The digest over a date range |
    | Search | `recall` |
    | Settings | `config`, `hooks::status`, `memory::sources`, the backup's last log line |

    The index is opened read-only. The app reloads a screen when `logs/`, `lessons/`, `memory/` or `config.toml` change (file events, debounced by a second), so it never polls the index.
*   **Writes, every one a CLI command too:**

    | Action | `hippo-core` function | CLI |
    |---|---|---|
    | Keep, edit and keep, dismiss, undo a rule | `lessons::keep_rule`, `dismiss`, `undo` | `hippo lessons keep|dismiss|undo` |
    | Keep, dismiss, undo, retire an item | `memory::keep`, `dismiss`, `undo`, `retire` | `hippo memory keep|dismiss|undo|retire` |
    | Apply or dismiss a proposal | `agent_files::apply`, `memory::dismiss` | `hippo memory apply|dismiss` |
    | Set a source's level | `memory::set_source` | `hippo memory sources` |
    | Automatic keeping on or off | `lessons::set_auto` | `hippo lessons auto on|off` |
    | Model command, call budget, the nightly time | `settings::set` | `hippo settings set` |
    | Install or repair hooks | `hooks::install` | `hippo hooks install` |
    | Schedule | `schedule::install` | `hippo schedule install` |
    | Run now, back up, check, rekey, set up the backup, forget | the CLI itself, as a child process | `hippo dream`, `backup`, `check`, `backup rekey`, `backup setup`, `forget` |
    | Confirm the recovery key is stored | `backup::confirm_stored` | `hippo backup confirm-stored` |
    | Welcome's steps | `onboard::*` | `hippo setup` |

    The commands this table names that the CLI lacks today (`hippo memory keep|dismiss|retire`, `hippo lessons auto off`, `hippo backup confirm-stored`) are added by the child design that owns their area.
*   **App preferences** (appearance, the menu-bar switch) live in one file, the app's macOS preferences domain. It is the only thing the app writes outside `hippo-core`, enforced as `app/clippy.toml` enforces today's rule.
*   **A test** compares the app's calls into `hippo-core` with this table and with the CLI's own calls: every function the app calls to write must have a CLI caller.

### Long jobs

Ingest, a nightly run, backup, check, rekey and forget run as the CLI in a child process, with JSON progress on stdout, which the app draws. The child takes the same locks the scheduled job takes, so a job already running is shown, not started twice. Quitting the app doesn't stop a running job: the child finishes, and the app reads its result from `logs/<job>.jsonl` when it next opens.

### The engine the app uses

*   **One engine, at one stable path.** The bundle carries `hippo` and `hippo-sync`. At Welcome's Install step the app looks at `~/.local/bin/hippo` and the Homebrew path:
    *   none there: it copies both binaries to `~/.local/bin`, records the path in `bin-path`, and shows the `PATH` line when `~/.local/bin` is not on `PATH`;
    *   the same or a newer engine there: it uses that one;
    *   an older one from `install.sh`: it offers to replace it; an older one from Homebrew: it says to run `brew upgrade hippo`.
*   **Hooks name the stable path,** never the bundle, so moving or updating the app breaks no hook.
*   **Not from Downloads.** A translocated app (run from Downloads under Gatekeeper's path randomisation) asks to be moved to Applications before Welcome goes on.
*   **One engine version writes a home.** The app reads `format.json` at start. A newer format than its engine is the "Engine too old" state; Needs you also names any engine on the machine older than the app's, such as the one launchd runs at night.
*   **Keychain.** The app never reads the keychain. Backups, restore and rekey run in `hippo-sync`, the same binary the nightly job runs, so the keychain items have one owner and no prompt appears at 03:30.

### Updates

1.0 updates through the Homebrew cask (`brew upgrade --cask hippo`) or `hippo app install`, which downloads with the system `curl`, checks the release's signature, replaces the bundle atomically, and keeps the old one if the new one fails to start. The app has no updater and makes no update check, because it opens no network connection.

### Removing today's app

Stage 10 removes the GPUI crate in `app/`, its workflow `app.yml`, and the `hippo-view` modules only it used. The parent lists those modules; the final set kept is what the CLI's `brief`, `fleet` and `start` read plus `night::morning`, `reach` and `recent`, and the Stage 10 pull request lists it from the CLI's imports. `hippo-view`'s `home`, `digest` (a dreaming report) and `dreaming` models are not used by the new screens.

### Size

The new app aims at no more than 15 000 lines of Rust in `app/`, reported in the Stage 10 pull request beside the lines removed.

--------------------------------------------------------------------------------

## Checked without a person

*   **Renders,** headless in CI, light and dark, from the synthetic home (`scripts/demo-home.sh`, which Stage 10 extends to seed a hook log, memory items, proposals, waiting lessons and backup state):
    *   every section, in the empty, populated and needs-you states;
    *   each Welcome step;
    *   every sheet: proposal, backup setup, recovery key (with a synthetic key), forget, confirmation, excerpt;
    *   search and the menu-bar panel;
    *   the loading, indexing, error, not-working and engine-too-old states.
*   **Element-tree assertions that protect behaviour:** the status sentence exists and is a heading; every count is a link; every In use row has Undo and every Waiting row has Keep and Dismiss; every person-only action's confirm button is not the default; no person-only action is enabled in headless mode; the recovery key's words appear in no element's value.
*   **Style checks,** reported but not blocking: no lime text on a light background, at most one lime primary button per screen.
*   **The PNGs** are kept as CI artifacts and attached to pull requests that change a screen.

--------------------------------------------------------------------------------

## Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| Rune stalls or breaks | The app can't be built or updated | `app/` pins one Rune revision and vendors it. A bump happens at most once per minor release and must pass `app/`'s checks and the headless renders with no unexplained change. The app is thin over `hippo-core`, so moving to Tauri 2 costs screen code only |
| Rune can't draw a custom component, or has no status item | A screen differs from the mockups | Each custom component has a plain fallback; the status item defers to 1.x |
| Two engine versions on one home | An older engine misreads a newer home, or the night stops | `format.json`, the stable path, the "Engine too old" state, and the Needs-you item for an older engine |
| An agent drives the app | A person-only action without the person | [Person-only actions](#person-only-actions) |
| The recovery key on screen | The key leaks through screen capture, accessibility or diagnostics | No accessible value, a synthetic key in CI, never in **Copy diagnostics**, cleared from memory when the sheet closes |
| macOS file-access prompts | A prompt at night with nobody there | The nightly job runs the engine at the stable path, not the app; the app's own reads are inside `$HIPPO_HOME` and the agents' folders the person chose in Detect |

--------------------------------------------------------------------------------

## Alternatives Considered

#### A sidebar instead of a top bar
*   **Pros:** room for more sections; the common Mac layout.
*   **Cons:** four sections don't need it, and it takes width from the bento grid.
*   **Reason for rejection:** the maintainer chose the top bar with the look.

#### Activity folded into Home
*   **Pros:** one fewer section.
*   **Cons:** the day-by-day digest needs a list of its own.
*   **Reason for rejection:** the maintainer left it open; the design keeps the section, backed by the digest model so it costs no model of its own.

#### No menu-bar item, or off by default
*   **Pros:** no always-running process.
*   **Cons:** the glance (F2) needs the window.
*   **Reason for rejection:** settled by the maintainer: on by default, one switch to remove it.

#### No bundled CLI
*   **Pros:** a smaller bundle; the CLI stays one channel's.
*   **Cons:** a person who downloads the app also needs a terminal install.
*   **Reason for rejection:** settled by the maintainer; the stable-path rule keeps hooks off the bundle.

#### Flat tiles instead of drawn glass
*   **Pros:** simpler to draw.
*   **Cons:** loses the look the maintainer chose.
*   **Reason for rejection:** glass is drawn with gradients and a highlight, which Rune can do; blur stays where macOS provides it.

#### Sentence-case titles, as `CONTRIBUTING.md` asks today
*   **Pros:** easier to read; no change to the contributing rules.
*   **Cons:** loses the look the maintainer chose.
*   **Reason for rejection:** titles stay uppercase and short, with sentence-case accessible names, and `CONTRIBUTING.md` is updated with the new app.

#### Restore inside the app
*   **Pros:** no terminal on a new laptop.
*   **Cons:** the restore needs the recovery key and a bucket's keys typed into a window an agent might drive, and it replaces the whole home.
*   **Reason for rejection:** restore stays in the terminal in 1.0; Welcome shows the command and waits for the restored home.

#### A ready-made glass component library ([Liquid Glass UI](https://liquidglass.onemorethink.dev/docs/button-group), MIT)
*   **Pros:** real refraction, springs and accessible components (button group, tabs, sheets, toasts) already built and documented.
*   **Cons:** its components are React, drawn with WebGL2 on a canvas behind the DOM. The app is Rust on Rune, with no web view, and the docs site runs no script.
*   **Reason for rejection:** not usable as a dependency. Its button group's behaviour is adopted as the Button group component above (actions only, a toolbar with one tab stop and arrow keys, words revealed beside icons), and its rule that a lasting choice is tabs, not a button group, is the section capsule's.

--------------------------------------------------------------------------------

## Decisions

Settled by the maintainer on 2026-12-06:

1.  **The app carries the CLI.** The `.app` bundles `hippo` and `hippo-sync`, and puts them at a stable path, so one download sets up both.
2.  **The menu-bar item is on by default,** with one switch in Settings › General to remove it.
3.  **No Linux app in 1.0.** The CLI covers Linux; an app build there is reconsidered after 1.0 if people ask for it.
4.  **Activity stays its own section in 1.0,** reached from the capsule and from Home's "This week" tile, and backed by the digest.
5.  **No Account screen in 1.0.** Sign-in comes with the hub in 1.x.
6.  **The app releases through today's `app` job in `release.yml` and `app-release-check.yml`,** modified to sign with a Developer ID, notarise and staple. The pull-request check builds unsigned and needs no signing secret. `app.yml`, today's app workflow, is replaced by the new app's checks and the `app-screens` job.

Settled with this revision, after review:

7.  **No pause.** The only learning switch is automatic keeping (`auto_keep`). Stopping delivery isn't offered: it works against the product's first job, and the CLI has no such command.
8.  **No redo, no snooze, no `⌘Z`.** Undo is per item and in the toast; "Not now" closes a sheet.
