import type { Mutation, Workspace, Status, Issue } from "./model";

// The revision guard makes allocation from the confirmed counter deterministic.
export function optimisticWorkspace(
  workspace: Workspace,
  operation: Mutation,
  now = Math.floor(Date.now() / 1000),
): Workspace {
  const completed = (issue: Issue | undefined, status: Status) =>
    status !== "Done"
      ? null
      : issue?.status === "Done"
        ? issue.completedAt
        : now;
  switch (operation.type) {
    case "moveIssue": {
      const old = workspace.issues.find((i) => i.id === operation.id);
      if (!old || operation.before === old.id) return workspace;
      const issues = workspace.issues.filter((i) => i !== old);
      const before =
        operation.before === null
          ? issues.findLastIndex((i) => i.status === operation.status)
          : issues.findIndex(
              (i) => i.id === operation.before && i.status === operation.status,
            );
      if (operation.before !== null && before < 0) return workspace;
      if (
        old.status === operation.status &&
        (workspace.issues
          .slice(workspace.issues.indexOf(old) + 1)
          .find((i) => i.status === old.status)?.id ?? null) ===
          operation.before
      )
        return workspace;
      const at =
        operation.before === null
          ? before < 0
            ? issues.length
            : before + 1
          : before;
      issues.splice(at, 0, {
        ...old,
        status: operation.status,
        completedAt: completed(old, operation.status),
      });
      return { ...workspace, issues };
    }
    case "moveProject": {
      const project = workspace.projects.find((p) => p.id === operation.id);
      if (!project || operation.before === project.id) return workspace;
      const projects = workspace.projects.filter((p) => p !== project);
      const index =
        operation.before === null
          ? projects.length
          : projects.findIndex((p) => p.id === operation.before);
      if (index < 0) return workspace;
      projects.splice(index, 0, project);
      return { ...workspace, projects };
    }
    case "saveIssue": {
      const input = operation.issue;
      const old = workspace.issues.find((i) => i.id === input.id);
      const project = workspace.projects.find((p) => p.id === input.projectId);
      if (!project || (input.id && !old)) return workspace;
      const issue = {
        ...input,
        id: old?.id ?? workspace.nextRecordId,
        number: old?.number ?? project.nextIssue,
        createdAt: old ? old.createdAt : now,
        completedAt: completed(old, input.status),
        pictures: old?.pictures ?? [],
      };
      return {
        ...workspace,
        nextRecordId: old
          ? workspace.nextRecordId
          : (BigInt(workspace.nextRecordId) + 1n).toString(),
        projects: old
          ? workspace.projects
          : workspace.projects.map((item) =>
              item === project
                ? {
                    ...item,
                    nextIssue: (BigInt(item.nextIssue) + 1n).toString(),
                  }
                : item,
            ),
        issues: old
          ? workspace.issues.map((i) => (i === old ? issue : i))
          : [...workspace.issues, issue],
      };
    }
    case "saveProject": {
      const input = operation.project;
      return {
        ...workspace,
        nextRecordId: input.id
          ? workspace.nextRecordId
          : (BigInt(workspace.nextRecordId) + 1n).toString(),
        projects: input.id
          ? workspace.projects.map((p) =>
              p.id === input.id ? { ...p, ...input, id: p.id } : p,
            )
          : [
              ...workspace.projects,
              { ...input, id: workspace.nextRecordId, nextIssue: "1" },
            ],
      };
    }
    case "deleteIssue":
      return {
        ...workspace,
        issues: workspace.issues.filter((i) => i.id !== operation.id),
      };
    case "deleteProject":
      return {
        ...workspace,
        projects: workspace.projects.filter((p) => p.id !== operation.id),
        issues: workspace.issues.filter((i) => i.projectId !== operation.id),
      };
    case "renameWorkspace":
      return { ...workspace, name: operation.name };
    case "addMember":
    case "removeMember":
      return workspace;
  }
}
