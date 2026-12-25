//! Agent của phòng (ai cũng thấy) và cấu hình chạy cục bộ (chỉ Host thấy).
use super::super::{err, list};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Agent {
    pub id: String,
    pub room_id: String,
    pub owner_member_id: String,
    pub name: String,
    pub role: String,
    pub cli_label: String,
    pub enabled: bool,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Local {
    pub workspace_id: String,
    pub cli: String,
    pub tier: String,
    pub execution_mode: String,
    pub instructions: String,
    pub skills: Vec<String>,
    pub auto_claim: bool,
    pub daily_limit: i64,
}

impl Default for Local {
    fn default() -> Self {
        Self {
            workspace_id: String::new(), cli: "claude".into(), tier: "balanced".into(),
            execution_mode: "auto".into(), instructions: String::new(), skills: Vec::new(),
            auto_claim: false, daily_limit: 20,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentView {
    #[serde(flatten)]
    pub agent: Agent,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local: Option<Local>,
}

const COLS: &str = "id, room_id, owner_member_id, name, role, cli_label, enabled, created_at";

fn row(r: &Row<'_>) -> rusqlite::Result<Agent> {
    Ok(Agent {
        id: r.get(0)?, room_id: r.get(1)?, owner_member_id: r.get(2)?, name: r.get(3)?,
        role: r.get(4)?, cli_label: r.get(5)?, enabled: r.get(6)?, created_at: r.get(7)?,
    })
}

pub fn get(conn: &Connection, room_id: &str, id: &str) -> Result<Agent, AppError> {
    let sql = format!("SELECT {COLS} FROM team_agents WHERE room_id = ?1 AND id = ?2");
    conn.query_row(&sql, [room_id, id], row)
        .optional()
        .map_err(err)?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy Agent trong phòng này.".into()))
}

pub fn local(conn: &Connection, agent_id: &str) -> Result<Option<Local>, AppError> {
    let sql = "SELECT workspace_id, cli, tier, execution_mode, instructions, skills_json, auto_claim,
               daily_limit FROM team_local_agents WHERE agent_id = ?1";
    conn.query_row(sql, [agent_id], |r| {
        Ok(Local {
            workspace_id: r.get(0)?, cli: r.get(1)?, tier: r.get(2)?, execution_mode: r.get(3)?,
            instructions: r.get(4)?,
            skills: serde_json::from_str(&r.get::<_, String>(5)?).unwrap_or_default(),
            auto_claim: r.get(6)?, daily_limit: r.get(7)?,
        })
    })
    .optional()
    .map_err(err)
}

pub fn views(conn: &Connection, room_id: &str, with_local: bool) -> Result<Vec<AgentView>, AppError> {
    let sql = format!("SELECT {COLS} FROM team_agents WHERE room_id = ?1 ORDER BY created_at, rowid");
    list(conn, &sql, [room_id], row)?
        .into_iter()
        .map(|agent| {
            let local = if with_local { local(conn, &agent.id)? } else { None };
            Ok(AgentView { agent, local })
        })
        .collect()
}

pub fn save(conn: &Connection, a: &Agent, local: Option<&Local>) -> Result<(), AppError> {
    conn.execute(
        &format!(
            "INSERT INTO team_agents ({COLS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(id) DO UPDATE SET name = ?4, role = ?5, cli_label = ?6, enabled = ?7"
        ),
        params![a.id, a.room_id, a.owner_member_id, a.name, a.role, a.cli_label, a.enabled, a.created_at],
    )
    .map_err(err)?;
    match local {
        Some(l) => save_local(conn, &a.id, &a.room_id, l),
        None => Ok(()),
    }
}

/// Cấu hình gắn với đúng phòng `room_ref`.
pub fn local_in(conn: &Connection, room_ref: &str, agent_id: &str) -> Result<Option<Local>, AppError> {
    let sql = "SELECT COUNT(*) FROM team_local_agents WHERE agent_id = ?1 AND room_ref = ?2";
    let n: i64 = conn.query_row(sql, [agent_id, room_ref], |r| r.get(0)).map_err(err)?;
    if n == 0 {
        return Ok(None);
    }
    local(conn, agent_id)
}

pub fn save_local(conn: &Connection, agent_id: &str, room_ref: &str, l: &Local) -> Result<(), AppError> {
    let skills = serde_json::to_string(&l.skills).unwrap_or_else(|_| "[]".into());
    conn.execute(
        "INSERT OR REPLACE INTO team_local_agents (agent_id, room_ref, workspace_id, cli, tier,
           execution_mode, instructions, skills_json, auto_claim, daily_limit)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![agent_id, room_ref, l.workspace_id, l.cli, l.tier, l.execution_mode, l.instructions,
            skills, l.auto_claim, l.daily_limit],
    )
    .map_err(err)?;
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> Result<(), AppError> {
    for sql in [
        "DELETE FROM team_agents WHERE id = ?1",
        "DELETE FROM team_local_agents WHERE agent_id = ?1",
        "UPDATE team_issues SET assignee_agent_id = '', assignee_label = '' WHERE assignee_agent_id = ?1",
    ] {
        conn.execute(sql, [id]).map_err(err)?;
    }
    Ok(())
}
