//! Translate per-database IDs into a stable, collision-free account-local namespace.
use super::workspace_accounts::Link;
use std::collections::{BTreeMap, HashSet};
use tackle::model::Workspace;

pub(super) fn ids(state: &Workspace, team: u64) -> Vec<u64> {
    let projects: HashSet<_> = state
        .projects
        .iter()
        .filter(|p| p.teamspace_id == team)
        .map(|p| p.id)
        .collect();
    let cycles = state
        .teamspaces
        .iter()
        .filter(|t| t.id == team)
        .flat_map(|t| t.cycles.iter().map(|c| c.id));
    std::iter::once(team)
        .chain(cycles)
        .chain(
            state
                .projects
                .iter()
                .filter(|p| projects.contains(&p.id))
                .map(|p| p.id),
        )
        .chain(
            state
                .issues
                .iter()
                .filter(|i| projects.contains(&i.project_id))
                .map(|i| i.id),
        )
        .collect()
}
pub(super) fn same_scope(before: &Workspace, after: &Workspace, team: u64) -> bool {
    if before.teamspaces.iter().find(|item| item.id == team)
        != after.teamspaces.iter().find(|item| item.id == team)
    {
        return false;
    }
    if !before
        .projects
        .iter()
        .filter(|p| p.teamspace_id == team)
        .eq(after.projects.iter().filter(|p| p.teamspace_id == team))
    {
        return false;
    }
    let projects: HashSet<_> = before
        .projects
        .iter()
        .filter(|p| p.teamspace_id == team)
        .map(|p| p.id)
        .collect();
    before
        .issues
        .iter()
        .filter(|i| projects.contains(&i.project_id))
        .eq(after
            .issues
            .iter()
            .filter(|i| projects.contains(&i.project_id)))
}

fn increment(id: u64) -> Result<u64, String> {
    id.checked_add(1)
        .ok_or("Workspace record IDs are exhausted.".into())
}

pub(super) fn prepare(link: &mut Link, state: &Workspace) -> Result<(), String> {
    if !state.teamspaces.iter().any(|team| team.id == link.local_id) {
        return Ok(());
    }
    let local = ids(state, link.local_id);
    if link.id_map.is_empty() {
        link.id_map = local.iter().map(|id| (*id, *id)).collect();
        link.remote_next_id = state.next_id;
    } else {
        link.remote_next_id = link
            .remote_next_id
            .max(increment(*link.id_map.keys().next_back().unwrap_or(&0))?);
        for id in local {
            if !link.id_map.values().any(|value| *value == id) {
                let remote = link.remote_next_id;
                link.remote_next_id = increment(remote)?;
                link.id_map.insert(remote, id);
            }
        }
    }
    Ok(())
}

pub(super) fn import(
    state: &mut Workspace,
    known: Option<&Link>,
    cached: Option<&Workspace>,
    reserved: &mut HashSet<u64>,
    next: &mut u64,
) -> Result<BTreeMap<u64, u64>, String> {
    let team = state.teamspaces[0].id;
    let mut map = known.map(|link| link.id_map.clone()).unwrap_or_default();
    if let Some(link) = known {
        if map.is_empty() {
            if team != link.local_id {
                return Err("The remote workspace identity has changed.".into());
            }
            if let Some(cached) = cached
                && cached
                    .teamspaces
                    .iter()
                    .any(|team| team.id == link.local_id)
            {
                map.extend(ids(cached, link.local_id).into_iter().map(|id| (id, id)));
            }
        } else if map.get(&team) != Some(&link.local_id) {
            return Err("The remote workspace identity does not match its cache.".into());
        }
    }
    *next = (*next).max(state.next_id);
    for id in ids(state, team) {
        if let Some(local) = map.get(&id) {
            reserved.insert(*local);
            *next = (*next).max(increment(*local)?);
            continue;
        }
        let local = if !reserved.contains(&id) {
            id
        } else {
            while reserved.contains(next) {
                *next = increment(*next)?;
            }
            *next
        };
        reserved.insert(local);
        *next = (*next).max(increment(local)?);
        map.insert(id, local);
    }
    translate(state, &map)?;
    state.next_id = *next;
    state.validate()?;
    Ok(map)
}

pub(super) fn translate(state: &mut Workspace, map: &BTreeMap<u64, u64>) -> Result<(), String> {
    let id = |value: u64| {
        map.get(&value)
            .copied()
            .ok_or_else(|| "A workspace record is missing its identity mapping.".to_string())
    };
    for team in &mut state.teamspaces {
        team.id = id(team.id)?;
        for cycle in &mut team.cycles {
            cycle.id = id(cycle.id)?;
        }
    }
    for project in &mut state.projects {
        project.id = id(project.id)?;
        project.teamspace_id = id(project.teamspace_id)?;
    }
    for issue in &mut state.issues {
        issue.id = id(issue.id)?;
        issue.project_id = id(issue.project_id)?;
    }
    Ok(())
}
