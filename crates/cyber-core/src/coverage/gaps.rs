use std::collections::HashMap;

use time::OffsetDateTime;

use super::{Context, Miss, Open, OpenKind, Reason, Row};
use crate::config::Config;
use crate::hooks::{self, AgentDirs, GapKind, HookGap, RowAgent, RowState, StatusRow};

pub(super) struct Entry {
    pub started: OffsetDateTime,
    pub miss: Option<Miss>,
}

fn install_command(agent: RowAgent) -> Vec<String> {
    ["hooks", "install", "--agent", agent.as_str()]
        .map(String::from)
        .to_vec()
}

fn counts_toward_a_gap(entry: &Entry) -> Option<&Miss> {
    entry
        .miss
        .as_ref()
        .filter(|m| !matches!(m.reason, Reason::HooksOff | Reason::NoHookInstalled))
}

pub(super) fn open_gaps(
    ctx: &Context,
    entries: &HashMap<String, Vec<Entry>>,
    cfg: &Config,
    dirs: &AgentDirs,
) -> Vec<Open> {
    let status: Vec<StatusRow> = ctx.rows.iter().filter_map(Row::status).collect();
    let declined = hooks::declined_agents(&cfg.home, &status);
    let session_free: HashMap<String, HookGap> = hooks::fallback_gaps(&status, cfg, dirs)
        .into_iter()
        .map(|g| (g.row.clone(), g))
        .collect();
    let mut out = Vec::new();
    for row in &ctx.rows {
        let (Some(state), Some(me)) = (row.state, row.status()) else {
            continue;
        };
        if matches!(
            state,
            RowState::Off | RowState::Excluded | RowState::NotAProfile
        ) || row.agent == RowAgent::Cursor
            || declined.contains(&row.agent)
        {
            continue;
        }
        let key = row.key();
        let list = entries.get(&key).map(Vec::as_slice).unwrap_or(&[]);
        let n = list.iter().filter(|e| e.miss.is_some()).count();
        let label = hooks::row_label(&me, &status, ctx.user_home.as_deref());
        let gap = hook_gap(ctx, row, state, &label, list, n)
            .or_else(|| not_read(row, session_free.get(&key)))
            .or_else(|| missed_since_install(ctx, row, &label, list, n))
            .or_else(|| keep_missing(ctx, row, &label, list, n));
        out.extend(gap);
    }
    out
}

fn open(
    row: &Row,
    kind: OpenKind,
    reason: Option<Reason>,
    texts: (String, String, String),
) -> Open {
    let (sentence, menu, fix) = texts;
    Open {
        agent: row.agent,
        profile: row.profile.clone(),
        dir: row.dir.clone(),
        row: row.key(),
        kind,
        reason,
        sentence,
        menu,
        fix,
        command: None,
    }
}

fn hook_gap(
    ctx: &Context,
    row: &Row,
    state: RowState,
    label: &str,
    list: &[Entry],
    n: usize,
) -> Option<Open> {
    if !matches!(
        row.agent,
        RowAgent::ClaudeCode | RowAgent::Codex | RowAgent::Gemini
    ) {
        return None;
    }
    let kind = match state {
        RowState::Broken => GapKind::Broken,
        RowState::Missing if row.on_at.is_some() || !list.is_empty() => GapKind::HookMissing,
        RowState::RulesOnly
            if list.iter().any(|e| {
                e.miss
                    .as_ref()
                    .is_some_and(|m| m.reason == Reason::RulesOnly)
            }) =>
        {
            GapKind::RulesOnly
        }
        _ => return None,
    };
    let folder = row
        .dir
        .as_deref()
        .map(|d| hooks::shorten(d, ctx.user_home.as_deref()))
        .unwrap_or_default();
    let kind = if !row.installable && kind == GapKind::HookMissing {
        GapKind::FolderOnly
    } else {
        kind
    };
    let (sentence, menu, mut fix) = hooks::gap_texts(kind, label, row.agent, &folder, n);
    let mut command = Some(install_command(row.agent));
    if !row.installable {
        fix = hooks::gap_texts(GapKind::FolderOnly, label, row.agent, &folder, n).2;
        command = None;
    }
    let mut gap = open(row, OpenKind::HookMissing, None, (sentence, menu, fix));
    gap.command = command;
    Some(gap)
}

fn not_read(row: &Row, found: Option<&HookGap>) -> Option<Open> {
    let g = found?;
    let mut gap = open(
        row,
        OpenKind::HookedNotRead,
        None,
        (g.sentence.clone(), g.menu.clone(), g.fix.clone()),
    );
    gap.command = g.command.clone();
    Some(gap)
}

fn missed_since_install(
    ctx: &Context,
    row: &Row,
    label: &str,
    list: &[Entry],
    n: usize,
) -> Option<Open> {
    let newest = list.get(..2)?;
    let both = newest
        .iter()
        .all(|e| counts_toward_a_gap(e).is_some() && row.on_at.is_none_or(|on| e.started > on));
    if !both {
        return None;
    }
    let miss = counts_toward_a_gap(&newest[0])?;
    Some(sessions_gap(
        ctx,
        row,
        label,
        n,
        OpenKind::MissedSinceInstall,
        miss,
    ))
}

fn keep_missing(ctx: &Context, row: &Row, label: &str, list: &[Entry], n: usize) -> Option<Open> {
    let last: Vec<&Miss> = list
        .iter()
        .filter(|e| row.on_at.is_none_or(|on| e.started > on))
        .take(10)
        .filter_map(counts_toward_a_gap)
        .collect();
    if last.len() < 3 {
        return None;
    }
    let mut order: Vec<Reason> = Vec::new();
    for m in &last {
        if !order.contains(&m.reason) {
            order.push(m.reason);
        }
    }
    let count = |r: Reason| last.iter().filter(|m| m.reason == r).count();
    let mut best = order[0];
    for r in &order {
        if count(*r) > count(best) {
            best = *r;
        }
    }
    let miss = last.iter().find(|m| m.reason == best)?;
    Some(sessions_gap(
        ctx,
        row,
        label,
        n,
        OpenKind::KeepMissing,
        miss,
    ))
}

fn sessions_gap(
    ctx: &Context,
    row: &Row,
    label: &str,
    n: usize,
    kind: OpenKind,
    miss: &Miss,
) -> Open {
    let sessions = if n == 1 { "session" } else { "sessions" };
    let (fix, command) = miss.reason.fix(ctx, row, miss.why.as_deref());
    let mut gap = open(
        row,
        kind,
        Some(miss.reason),
        (
            format!("{label}: {n} {sessions} missed, {}", miss.reason.gap_name()),
            format!("{label}: sessions miss their memory"),
            fix,
        ),
    );
    gap.command = command;
    gap
}
