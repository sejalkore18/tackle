use super::design::{self, Icon};
use eframe::egui::{self, Align2, FontId, Id, Stroke, Vec2};
use tackle::model::{Issue, Workspace};

fn build(issue: &Issue, workspace: &Workspace, is_new: bool) -> String {
    let project = workspace
        .projects
        .iter()
        .find(|project| project.id == issue.project_id);
    let team = project.and_then(|project| {
        workspace
            .teamspaces
            .iter()
            .find(|team| team.id == project.teamspace_id)
    });
    let title = if issue.title.trim().is_empty() {
        "Untitled issue"
    } else {
        &issue.title
    };
    let identifier = if is_new {
        "New issue (unsaved)".into()
    } else {
        project.map_or_else(
            || format!("Issue {}", issue.number),
            |project| format!("{}-{}", project.key, issue.number),
        )
    };
    let estimate = match issue.estimate {
        0 => "Not estimated".into(),
        1 => "1 point".into(),
        n => format!("{n} points"),
    };
    let mut prompt = format!(
        "Help me fulfill the following issue. Use its description and subtasks as the task requirements. Work through the remaining tasks, preserve completed work, and ask a focused question if essential context is missing. Validate the result and summarize what was done, what was checked, and anything still outstanding.\n\n# {title}\n\n## Issue context\n- Issue: {identifier}\n- Workspace: {}\n- Project: {}\n- Status: {}\n- Priority: {}\n- Estimate: {estimate}\n- Assignee: {}\n- Label: {}\n- Cycle: {}\n- Starred: {}\n- Created: {}\n- Completed: {}\n\n## Description\n",
        team.map_or("Not specified", |team| team.name.as_str()),
        project.map_or_else(
            || "Not specified".into(),
            |project| format!("{} ({})", project.name, project.key)
        ),
        issue.status.label(),
        issue.priority.label(),
        if issue.assignee.is_empty() {
            "Unassigned"
        } else {
            &issue.assignee
        },
        if issue.label.is_empty() {
            "No label"
        } else {
            &issue.label
        },
        if issue.cycle.is_empty() {
            "No cycle"
        } else {
            &issue.cycle
        },
        if issue.starred { "Yes" } else { "No" },
        if is_new {
            "Not created yet".into()
        } else {
            date(issue.created_at)
        },
        date(issue.completed_at),
    );
    if issue.description.trim().is_empty() {
        prompt.push_str("No description provided.");
    } else {
        prompt.push_str(&issue.description);
    }
    let completed = issue.subtasks.iter().filter(|task| task.done).count();
    prompt.push_str(&format!(
        "\n\n## Subtasks ({completed}/{} complete)\n",
        issue.subtasks.len()
    ));
    if issue.subtasks.is_empty() {
        prompt.push_str("No subtasks listed.\n");
    }
    for task in &issue.subtasks {
        let text = if task.text.trim().is_empty() {
            "Untitled subtask"
        } else {
            &task.text
        };
        prompt.push_str(&format!(
            "- [{}] {}\n",
            if task.done { "x" } else { " " },
            text.replace('\n', "\n  ")
        ));
    }
    if !issue.pictures.is_empty() {
        prompt.push_str("\n## Image attachments\nThe issue has images that are not embedded in this text prompt. Attach them separately to give the agent the visual context.\n");
        for (index, picture) in issue.pictures.iter().enumerate() {
            prompt.push_str(&format!(
                "- Image {}: {} × {} pixels\n",
                index + 1,
                picture.width,
                picture.height
            ));
        }
    }
    prompt
}

fn date(timestamp: Option<i64>) -> String {
    timestamp
        .and_then(|timestamp| chrono::DateTime::from_timestamp(timestamp, 0))
        .map(|date| {
            date.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M:%S %:z")
                .to_string()
        })
        .unwrap_or_else(|| "Not recorded".into())
}

#[derive(Clone)]
struct Feedback {
    at: std::time::Instant,
    result: Result<(), String>,
}

pub fn show(ui: &mut egui::Ui, issue: &Issue, workspace: &Workspace, is_new: bool) {
    show_with(ui, issue, workspace, is_new, |prompt| {
        let mut clipboard = arboard::Clipboard::new()
            .map_err(|error| format!("Could not open the clipboard: {error}"))?;
        clipboard
            .set_text(prompt)
            .map_err(|error| format!("Could not copy the agent prompt: {error}"))
    });
}

fn show_with(
    ui: &mut egui::Ui,
    issue: &Issue,
    workspace: &Workspace,
    is_new: bool,
    copy: impl FnOnce(String) -> Result<(), String>,
) {
    let colors = crate::theme::palette(ui.ctx());
    let feedback_id = Id::new(("issue_prompt_feedback", issue.id));
    let feedback = ui
        .data_mut(|data| data.get_temp::<Feedback>(feedback_id))
        .filter(|feedback| {
            feedback.result.is_err() || feedback.at.elapsed() < std::time::Duration::from_secs(3)
        });
    let (label, color) = match feedback.as_ref().map(|feedback| &feedback.result) {
        Some(Ok(())) => ("Prompt copied", colors.categories[1]),
        Some(Err(_)) => ("Copy failed · Retry", ui.visuals().error_fg_color),
        None => ("Copy agent prompt", colors.muted),
    };
    let (_, rect) = ui.allocate_space(Vec2::new(145.0, 32.0));
    let response = ui.interact(
        rect,
        Id::new("issue_copy_agent_prompt"),
        egui::Sense::click(),
    );
    ui.painter().rect_filled(
        rect,
        6,
        if response.hovered() {
            super::mix(colors.card, colors.text, 0.035)
        } else {
            colors.card
        },
    );
    ui.painter().rect_stroke(
        rect,
        6,
        Stroke::new(1.0_f32, colors.border),
        egui::StrokeKind::Inside,
    );
    design::draw(
        ui.painter(),
        egui::Rect::from_center_size(rect.left_center() + Vec2::new(15.0, 0.0), Vec2::splat(13.0)),
        Icon::Copy,
        color,
    );
    ui.painter().text(
        rect.left_center() + Vec2::new(29.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.5),
        if response.hovered() && feedback.is_none() {
            colors.text
        } else {
            color
        },
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Copy agent prompt")
    });
    let tooltip = feedback.as_ref().and_then(|feedback| feedback.result.as_ref().err()).map_or(
        "Copy the current draft as a prompt for your AI agent. Includes the description, subtasks, priority, estimate, and issue context. Images must be attached separately. This does not save the issue.",
        String::as_str,
    );
    if response
        .on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        let result = copy(build(issue, workspace, is_new));
        ui.data_mut(|data| {
            data.insert_temp(
                feedback_id,
                Feedback {
                    at: std::time::Instant::now(),
                    result,
                },
            )
        });
        ui.ctx().request_repaint();
    }
    if let Some(feedback) = feedback.filter(|feedback| feedback.result.is_ok()) {
        ui.ctx().request_repaint_after(
            std::time::Duration::from_secs(3).saturating_sub(feedback.at.elapsed()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_preserves_markdown_subtasks_and_all_issue_context() {
        let workspace = Workspace::demo();
        let mut issue = workspace.issues[0].clone();
        issue.title = "Ship café search ☕".into();
        issue.description = "## Requirements\n\nKeep **bold**, `code`, and Unicode: café ☕.\n\n```rust\nsearch();\n```\n".into();
        issue.priority = tackle::model::Priority::High;
        issue.estimate = 5;
        issue.assignee = "You".into();
        issue.starred = true;
        issue.label = "Improvement".into();
        issue.cycle = "November release".into();
        issue.subtasks = vec![
            tackle::model::Subtask {
                text: "Keep completed work".into(),
                done: true,
            },
            tackle::model::Subtask {
                text: "Implement search\nInclude keyboard support".into(),
                done: false,
            },
        ];
        let before = serde_json::to_value(&issue).unwrap();
        let prompt = build(&issue, &workspace, false);
        for expected in [
            "# Ship café search ☕",
            "- Issue: PLT-1",
            "- Workspace: Studio",
            "- Project: Platform",
            "- Priority: High",
            "- Estimate: 5 points",
            "- Assignee: You",
            "- Label: Improvement",
            "- Cycle: November release",
            "- Starred: Yes",
            "## Subtasks (1/2 complete)",
            "- [x] Keep completed work",
            "- [ ] Implement search\n  Include keyboard support",
        ] {
            assert!(
                prompt.contains(expected),
                "Missing {expected:?} in {prompt}"
            );
        }
        assert!(prompt.contains(&issue.description));
        assert_eq!(serde_json::to_value(&issue).unwrap(), before);
        assert!(prompt.contains(&format!("- Status: {}", issue.status.label())));
    }

    #[test]
    fn empty_drafts_and_image_attachments_are_described_without_dumping_image_data() {
        let workspace = Workspace::demo();
        let mut issue = workspace.issues[0].clone();
        issue.title.clear();
        issue.description.clear();
        issue.subtasks.clear();
        issue.assignee.clear();
        issue.cycle.clear();
        issue.estimate = 0;
        issue.pictures =
            vec![tackle::pictures::Picture::from_rgba(1, 1, &[255, 0, 0, 255]).unwrap()];
        let prompt = build(&issue, &workspace, true);
        for expected in [
            "# Untitled issue",
            "New issue (unsaved)",
            "Not created yet",
            "No description provided.",
            "No subtasks listed.",
            "- Estimate: Not estimated",
            "- Assignee: Unassigned",
            "- Cycle: No cycle",
            "- Image 1: 1 × 1 pixels",
            "Attach them separately",
        ] {
            assert!(prompt.contains(expected), "Missing {expected:?}");
        }
        assert!(!prompt.contains("iVBOR"));
    }

    #[test]
    fn copy_action_exports_the_draft_and_exposes_clipboard_errors_without_saving() {
        let workspace = Workspace::demo();
        let mut issue = workspace.issues[0].clone();
        issue.title = "Unsaved title for agent".into();
        let ctx = egui::Context::default();
        let mut copied = None;
        let mut failed = false;
        let mut run = |events: Vec<egui::Event>| {
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        show_with(ui, &issue, &workspace, false, |prompt| {
                            copied = Some(prompt);
                            if failed {
                                Err("Clipboard is unavailable".into())
                            } else {
                                Ok(())
                            }
                        });
                    });
                },
            );
        };
        run(vec![]);
        let pos = ctx
            .read_response(Id::new("issue_copy_agent_prompt"))
            .unwrap()
            .rect
            .center();
        let pointer = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        run(vec![egui::Event::PointerMoved(pos), pointer(true)]);
        run(vec![pointer(false)]);
        drop(run);
        assert!(copied.unwrap().contains("# Unsaved title for agent"));
        assert_ne!(workspace.issues[0].title, issue.title);
        assert!(
            ctx.data_mut(
                |data| data.get_temp::<Feedback>(Id::new(("issue_prompt_feedback", issue.id)))
            )
            .unwrap()
            .result
            .is_ok()
        );
        failed = true;
        let _ = ctx.run(
            egui::RawInput {
                events: vec![pointer(true)],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show_with(ui, &issue, &workspace, false, |_| {
                        if failed {
                            Err("Clipboard is unavailable".into())
                        } else {
                            Ok(())
                        }
                    })
                });
            },
        );
        let _ = ctx.run(
            egui::RawInput {
                events: vec![pointer(false)],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show_with(ui, &issue, &workspace, false, |_| {
                        Err("Clipboard is unavailable".into())
                    })
                });
            },
        );
        assert!(
            ctx.data_mut(
                |data| data.get_temp::<Feedback>(Id::new(("issue_prompt_feedback", issue.id)))
            )
            .unwrap()
            .result
            .unwrap_err()
            .contains("Clipboard is unavailable")
        );
    }
}
