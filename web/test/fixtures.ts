import type { Records } from "../src/server/records";
export const id = "0123456789abcdef01234567";
export function nativeRecords(version = 5): Records {
  return {
    metadata: {
      _id: id,
      workspace_id: id,
      username: "test-user",
      owner: "test-user",
      collaborators: [],
      name: "Studio",
      local_id: "1",
      format_version: version,
      revision: "initial",
      next_id: "20",
      project_order: ["2", "3", "4"],
      issue_order: ["5", "6", "7", "8", "9", "10", "11", "12", "13", "14"],
    },
    projects: [
      {
        _id: "2",
        id: 2n,
        teamspace_id: 1n,
        name: "Platform",
        key: "PLT",
        description: "A little less friction. A lot more flow.",
        color: 0n,
        next_issue: 11n,
      },
      {
        _id: "3",
        id: 3n,
        teamspace_id: 1n,
        name: "Website",
        key: "WEB",
        description: "Our next chapter on the web.",
        color: 1n,
        next_issue: 1n,
      },
      {
        _id: "4",
        id: 4n,
        teamspace_id: 1n,
        name: "Mobile app",
        key: "MOB",
        description: "Great work, wherever you are.",
        color: 2n,
        next_issue: 1n,
      },
    ],
    issues: [
      "Explore keyboard-first navigation",
      "Add workspace activity feed",
      "Design the project overview",
      "Build notification preferences",
      "Write the onboarding guide",
      "Make search feel instantaneous",
      "Create the component library",
      "Refine the sign-in experience",
      "Set up the project foundation",
      "Define our design principles",
    ].map((title, i) => ({
      _id: String(i + 5),
      id: BigInt(i + 5),
      project_id: 2n,
      number: BigInt(i + 1),
      title,
      description: [
        "Make every action accessible from the keyboard, with intuitive shortcuts and effortless focus management.",
        "Stream real-time events and status transitions into a clean chronological timeline.",
        "Bring project goals, milestones, and progress together in one focused overview.",
      ][i % 3],
      status:
        i < 5
          ? "Backlog"
          : i < 7
            ? "InProgress"
            : i === 7
              ? "InReview"
              : "Done",
      priority: i % 3 === 0 ? "High" : "Medium",
      assignee: i % 3 === 0 ? "" : "test-user",
      label: ["Design", "Feature", "Improvement", "Docs"][i % 4],
      picture_ids: [],
      ...(version >= 3 ? { created_at: 1794000000n } : {}),
      ...(version >= 5
        ? {
            starred: i === 0,
            estimate: BigInt((i % 5) + 1),
            cycle: "Cycle 14 · Active",
            subtasks:
              i % 2 === 0
                ? [
                    { text: "Define acceptance criteria", done: true },
                    { text: "Build and refine the experience", done: false },
                  ]
                : [],
          }
        : {}),
    })),
    pictures: [],
  };
}
