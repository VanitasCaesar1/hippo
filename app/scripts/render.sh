#!/bin/sh
# Render every screen of the app headless, in both appearances, to a PNG and an
# element tree each (Rune's --snap and --tree), then check them.
#
#   app/scripts/render.sh <cyber-app binary> <output dir> [scale] [demo dir] [one-repository demo dir] [many-repositories demo dir]
#
# The app reads a cyber home, so each render names one: an empty scratch home
# for the new-install screens, and, when a demo dir is given (what
# scripts/demo-home.sh made: <dir>/home and <dir>/profiles), that home for the
# rest. The real ~/.cyber and the real agent folders are never read: HOME and
# CYBER_HOME point into scratch, and the variables that name an agent's folder
# are unset. Home is also rendered on each of its bottom tabs and at the window's least size, and,
# when the two extra demo dirs are given (scripts/demo-home.sh with CYBER_DEMO_REPOS=1 and =14),
# over a home with one repository and a home with 14. Headless needs no display and no signing,
# and sends nothing anywhere.
# CI runs this on macOS and keeps the output as an artifact; so can a person.
set -eu

usage="usage: render.sh <cyber-app binary> <output dir> [scale] [demo dir] [one-repository demo dir] [many-repositories demo dir]"
bin=${1:?$usage}
out=${2:?$usage}
scale=${3:-2}
demo=${4:-}
one=${5:-}
many=${6:-}
here=$(cd "$(dirname "$0")" && pwd)

mkdir -p "$out"
empty=$(mktemp -d)
trap 'rm -rf "$empty"' EXIT

# render <scene> <theme> <name> <cyber home> <HOME> [more flags for the app]
render() {
  scene=$1 theme=$2 name=$3 home=$4 user=$5
  shift 5
  env -u CLAUDE_CONFIG_DIR -u CODEX_HOME CYBER_HOME="$home" HOME="$user" \
    "$bin" --scene "$scene" --theme "$theme" --scale "$scale" --settle "$@" \
    --snap "$out/$name.png" --tree "$out/$name.json" >"$out/$name.log" 2>&1 \
    || { echo "render failed: $name" >&2; cat "$out/$name.log" >&2; exit 1; }
}

# Home's tabs and its least size over one home. The leader line from the chosen block to the detail
# card draws over its first 120 ms, so these are taken a second in (--at 1).
home_scenes() {
  for scene in home-needs home-week home-start home-hooks; do
    render "$scene" "$1" "$scene-$1" "$2" "$3" --at 1
  done
  render home-small "$1" "home-small-$1" "$2" "$3" --size 880x600 --at 1
}

# A home with a few chips, made here: a chip that fits, one near the cap, one over it, an empty
# one and one whose file name is not a chip name. Made-up text, nothing from anyone's files.
chips="$empty/chips-home/chips"
mkdir -p "$chips"
printf '# Craft\nUI work: native feel, motion and empty states.\nPress answers at once; exits take about 70%% of the enter time.\n' >"$chips/craft.md"
printf '# Ops\nRunbooks and releases.\n' >"$chips/ops.md"
{ printf '# Architect\n'; head -c 8950 /dev/zero | tr '\0' 'x'; printf '\n'; } >"$chips/architect.md"
awk 'BEGIN { print "# Migrations"; for (i = 1; i <= 165; i++) printf "Step %d: run the migrations before the tests, then seed.\n", i }' >"$chips/migrations.md"
: >"$chips/notes.md"
printf '# Scratch\n' >"$chips/old_notes.md"

mkdir -p "$empty/chips-on-home/chips"

# An undo record for two chips, as cyber chip write leaves them: craft was replaced, ops was made.
python3 -I - "$chips" "$empty/chips-home/chips-undo" <<'PY'
import json, pathlib, sys
chips, undo = (pathlib.Path(p) for p in sys.argv[1:3])
undo.mkdir(parents=True, exist_ok=True)
def record(before, after):
    return {"at": "2026-12-10T14:02:11Z", "before": before, "after": after}
craft = (chips / "craft.md").read_text()
ops = (chips / "ops.md").read_text()
(undo / "craft.json").write_text(json.dumps(record("# Craft\nUI work: native feel and motion.\n", craft)))
(undo / "ops.json").write_text(json.dumps(record(None, ops)))
PY

# A home and a user folder for the Instincts, chips and skills page: the chips above, a config
# with the holdout on and three defaults (one names a chip that does not exist), a Claude Code
# profile "default" and one called "work", Codex's folder, a fake `claude` that only prints a
# version, skills of each kind (on, off, "name-only", "user-invocable-only", an unknown value, a
# name that differs from its folder's, a plugin's, Codex's) and an undo record for one switch.
# Made-up text, nothing from anyone's files. `user-noclaude` is the same without the fake claude.
ins="$empty/instincts-home"
cp -R "$empty/chips-home" "$ins"
cat >"$ins/config.toml" <<'TOML'
scorecard_holdout = true
chip_defaults = ["profile:default=craft", "project:~/code/site=architect", "profile:work=crafts"]
TOML
python3 -I - "$empty" <<'PY'
import json, pathlib, sys
root = pathlib.Path(sys.argv[1])
def skill(base, folder, name=None, description="A made-up skill for the render."):
    d = base / folder
    d.mkdir(parents=True, exist_ok=True)
    front = ["---"] + ([f"name: {name}"] if name else []) + [f"description: {description}", "---", "", "Body."]
    (d / "SKILL.md").write_text("\n".join(front) + "\n")
for variant in ("user", "user-noclaude"):
    user = root / f"instincts-{variant}"
    claude = user / ".claude"
    plugin = user / "plugin-store" / "review-kit"
    (claude / "plugins").mkdir(parents=True, exist_ok=True)
    (claude / "CLAUDE.md").write_text("# Base\n" + "Be brief.\n" * 400)
    skill(claude / "skills", "design", description="Native feel, motion and empty states for every screen.")
    skill(claude / "skills", "review", description="Review a change before it merges.")
    skill(claude / "skills", "wiki", description="Keep the notes folder tidy.")
    skill(claude / "skills", "legacy", description="Only you start this one.")
    skill(claude / "skills", "odd", description="Its override is a value Cyber does not know.")
    skill(claude / "skills", "tidy", name="tidy-up", description="Its name differs from its folder.")
    skill(plugin / "skills", "audit", description="A skill a plugin brings.")
    (claude / "plugins" / "installed_plugins.json").write_text(json.dumps(
        {"plugins": {"review-kit@market": [{"installPath": str(plugin)}]}}))
    (claude / "settings.json").write_text(json.dumps({
        "enabledPlugins": {"review-kit@market": True},
        "skillOverrides": {"review": "off", "wiki": "name-only", "legacy": "user-invocable-only", "odd": "maybe"},
    }, indent=2))
    work = user / ".claude-work"
    work.mkdir(parents=True, exist_ok=True)
    (work / "CLAUDE.md").write_text("# Work base\n")
    (work / "settings.json").write_text("{}\n")
    skill(work / "skills", "deploy", description="Ship the work profile's service.")
    skill(user / ".agents" / "skills", "release", description="Cut a release from Codex.")
    (user / ".codex").mkdir(parents=True, exist_ok=True)
    (user / ".codex" / "AGENTS.md").write_text("# Codex base\n" * 30)
    if variant == "user":
        bindir = user / ".local" / "bin"
        bindir.mkdir(parents=True, exist_ok=True)
        fake = bindir / "claude"
        fake.write_text("#!/bin/sh\necho '2.1.340 (Claude Code)'\n")
        fake.chmod(0o755)
undo = root / "instincts-home" / "skills-undo"
undo.mkdir(parents=True, exist_ok=True)
(undo / "claude-code-default.json").write_text(json.dumps({
    "at": "2026-12-10T14:02:11Z", "agent": "claude-code", "profile": "default",
    "skill": "review", "before": None, "after": "off", "added_parent": False}))
PY

for theme in dark light; do
  render home "$theme" "empty-$theme" "$empty/home" "$empty"
  render home-loading "$theme" "home-loading-$theme" "$empty/home" "$empty"
  for scene in home-error loadout-error settings-error; do
    render "$scene" "$theme" "$scene-$theme" "$empty/home" "$empty"
  done
  render parts "$theme" "parts-$theme" "$empty/home" "$empty" --size 1440x1000
  for scene in memory; do
    render "$scene" "$theme" "$scene-$theme" "$empty/home" "$empty"
  done
  # The search sheet, Home and Settings read the demo home when there is one.
  if [ -n "$demo" ]; then
    render home "$theme" "home-$theme" "$demo/home" "$demo/profiles" --at 1
    home_scenes "$theme" "$demo/home" "$demo/profiles"
    render search "$theme" "search-$theme" "$demo/home" "$demo/profiles"
    for scene in settings settings-agents settings-advanced; do
      render "$scene" "$theme" "$scene-$theme" "$demo/home" "$demo/profiles"
    done
  else
    home_scenes "$theme" "$empty/home" "$empty"
    render search "$theme" "search-$theme" "$empty/home" "$empty"
    for scene in settings settings-agents settings-advanced; do
      render "$scene" "$theme" "$scene-$theme" "$empty/home" "$empty"
    done
  fi
  # Home over a home with one repository and over a home with many.
  if [ -n "$one" ]; then
    render home "$theme" "home-one-$theme" "$one/home" "$one/profiles" --at 1
  fi
  if [ -n "$many" ]; then
    render home "$theme" "home-many-$theme" "$many/home" "$many/profiles" --at 1
  fi
  # Home's empty state, the repository panel, the Checks and Rules sheets (with the Rules sheet's
  # empty state) and one scene per
  # health code. Each draws a made-up overview, so they read nothing from the home; the two
  # window sizes are the full layout and the collapsed one.
  for scene in home-empty home-repository home-checks home-rules home-rules-empty home-rules-toast home-hooks-missing \
    home-nightly-missed home-nightly-failed home-usage-limit home-hook-failing home-nightly-late; do
    render "$scene" "$theme" "$scene-$theme" "$empty/home" "$empty" --at 1
  done
  for scene in home-empty home-repository; do
    render "$scene" "$theme" "$scene-small-$theme" "$empty/home" "$empty" --size 880x600 --at 1
  done
  for scene in search-empty search-loading search-error; do
    render "$scene" "$theme" "$scene-$theme" "$empty/home" "$empty"
  done
  # Welcome, each step over made-up engine lines; no engine is run. Index is also taken at the
  # window's least size, where the decision column keeps its 300 points.
  for scene in welcome-hello welcome-arriving welcome-install welcome-detect welcome-detect-none \
    welcome-counting welcome-ranked; do
    render "$scene" "$theme" "$scene-$theme" "$empty/home" "$empty" --at 1
  done
  for scene in welcome-counting welcome-ranked; do
    render "$scene" "$theme" "$scene-small-$theme" "$empty/home" "$empty" --size 880x600 --at 1
  done
  # The Loadout over the chips made above; its first-use block with no chips folder and with an
  # empty one; its skeleton; and the sheet that turns chips on.
  render loadout "$theme" "loadout-$theme" "$empty/chips-home" "$empty"
  render loadout-empty "$theme" "loadout-empty-off-$theme" "$empty/home" "$empty"
  render loadout-empty "$theme" "loadout-empty-on-$theme" "$empty/chips-on-home" "$empty"
  render loadout-loading "$theme" "loadout-loading-$theme" "$empty/home" "$empty"
  render loadout-sheet-on "$theme" "loadout-sheet-on-$theme" "$empty/home" "$empty"
  # The editor, its refusal over the cap, the sheets, the toast and the new-chip name. Each
  # reads the chips made above; none writes.
  for scene in loadout-edit loadout-overcap loadout-sheet-save loadout-sheet-fit \
    loadout-sheet-undo loadout-sheet-undo-new loadout-toast loadout-new; do
    render "$scene" "$theme" "$scene-$theme" "$empty/chips-home" "$empty"
  done
  # Instincts, chips and skills: filled, its two sheets, with no `claude` found, and with no
  # chips folder and no skills.
  for scene in settings-instincts settings-instincts-sheet settings-instincts-undo; do
    render "$scene" "$theme" "$scene-$theme" "$ins" "$empty/instincts-user"
  done
  render settings-instincts "$theme" "settings-instincts-readonly-$theme" "$ins" "$empty/instincts-user-noclaude"
  render settings-instincts "$theme" "settings-instincts-empty-$theme" "$empty/home" "$empty"
  # The rest of Settings: its panes' errors, its skeleton and its empty state, then its
  # busiest panes at the window's least size.
  if [ -n "$demo" ]; then
    shome="$demo/home" suser="$demo/profiles"
  else
    shome="$empty/home" suser="$empty"
  fi
  for scene in settings-learning settings-schedule settings-schedule-invalid settings-schedule-failed \
    settings-login-failed settings-empty; do
    render "$scene" "$theme" "$scene-$theme" "$shome" "$suser"
  done
  render settings-loading "$theme" "settings-loading-$theme" "$empty/home" "$empty"
  for scene in settings settings-agents settings-advanced settings-schedule-failed; do
    render "$scene" "$theme" "$scene-small-$theme" "$shome" "$suser" --size 880x600
  done
  for scene in settings-instincts settings-instincts-sheet; do
    render "$scene" "$theme" "$scene-small-$theme" "$ins" "$empty/instincts-user" --size 880x600
  done
  # The interface at 75% and at 200% (a window that cannot hold 200% shows the largest level that
  # fits, so at the least size that is 100%), for Home, Settings, the Loadout, Search and a sheet.
  for zoom in zoom-out zoom-in; do
    render "home-$zoom" "$theme" "home-$zoom-small-$theme" "$empty/home" "$empty" --size 880x600 --at 1
    render "search-$zoom" "$theme" "search-$zoom-small-$theme" "$empty/home" "$empty" --size 880x600
    render "settings-$zoom" "$theme" "settings-$zoom-small-$theme" "$shome" "$suser" --size 880x600
    render "loadout-$zoom" "$theme" "loadout-$zoom-small-$theme" "$empty/chips-home" "$empty" --size 880x600
    render "sheet-$zoom" "$theme" "sheet-$zoom-small-$theme" "$empty/chips-home" "$empty" --size 880x600
  done
done
# 46 renders over scratch homes, or 48 with the demo home; Home's four tabs and its least size add
# 5; the error scenes and the parts sheet add 4; Home's empty state, panel, two sheets and six
# health codes add 10 (12 with the Rules sheet's empty state and its toast, 24 renders), and the two small ones 2; Search's three states add 2; the Loadout's
# first-use blocks, skeleton and turn-on sheet add 3; Settings' six pane scenes and its skeleton
# add 7, and its six renders at the least size add 6; each extra demo home adds 1. All of them
# in two appearances; the interface at 75% and 200% adds 10 renders a theme; Welcome's seven
# scenes and Index's two at the least size add 9 a theme.
count=$([ -n "$demo" ] && echo 48 || echo 46)
count=$((count + 18 + 24 + 4 + 6 + 26 + 4 + 20 + 18))
[ -n "$one" ] && count=$((count + 2))
[ -n "$many" ] && count=$((count + 2))
python3 -I "$here/check-renders.py" "$out" "$scale" "$count"
