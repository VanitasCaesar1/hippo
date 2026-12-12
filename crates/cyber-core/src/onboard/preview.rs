use serde::Serialize;
use ulid::Ulid;

use crate::config::{Config, Workspace};
use crate::context::{self, PartSelection};
use crate::error::Result;
use crate::lessons::{self, Rule};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StartBlock {
    pub text: String,
    pub rules: Vec<Ulid>,
}

pub fn preview(cfg: &Config, ws: Option<&Workspace>) -> Result<StartBlock> {
    let rules = lessons::rules_view(&cfg.home, false).rules(ws);
    preview_of(cfg, ws, &rules)
}

pub fn preview_of(cfg: &Config, ws: Option<&Workspace>, rules: &[Rule]) -> Result<StartBlock> {
    let cap = cfg.remember.rules_budget();
    let Some(ws) = ws else {
        let refs: Vec<&Rule> = rules.iter().filter(|r| r.machine).collect();
        let (text, given) = context::rules_text(&refs, cap);
        let text = if text.is_empty() { text } else { text + "\n" };
        return Ok(StartBlock { text, rules: given });
    };
    let mut compiled = context::compile(
        ws,
        None,
        None,
        None,
        None,
        ws.budget_bytes,
        PartSelection::Required,
    )?;
    let given = compiled.add_rules(rules, true, cap, ws.budget_bytes);
    Ok(StartBlock {
        text: compiled.text(),
        rules: given,
    })
}
