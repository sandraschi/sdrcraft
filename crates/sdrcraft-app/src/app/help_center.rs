//! Tabbed Craft Help Center parsed from embedded `HELP.md` + project docs.

use eframe::egui;

const HELP_MD: &str = include_str!("../../../../HELP.md");
const README_MD: &str = include_str!("../../../../README.md");
const TIERED_PLAN_MD: &str = include_str!("../../../../docs/TIERED_PLAN.md");
const COMMANDS_MD: &str = include_str!("../../../../docs/commands.md");
const CHANGELOG_MD: &str = include_str!("../../../../CHANGELOG.md");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HelpCenterTab {
    GetStarted,
    Functions,
    Usage,
    Tips,
    Pitfalls,
    Planned,
    OtherCrafts,
    BundledSkills,
    ProjectDocs,
}

impl HelpCenterTab {
    pub(super) const ALL: &'static [HelpCenterTab] = &[
        Self::GetStarted,
        Self::Functions,
        Self::Usage,
        Self::Tips,
        Self::Pitfalls,
        Self::Planned,
        Self::OtherCrafts,
        Self::BundledSkills,
        Self::ProjectDocs,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::GetStarted => "Get Started",
            Self::Functions => "Functions",
            Self::Usage => "Usage",
            Self::Tips => "Tips & Tricks",
            Self::Pitfalls => "Pitfalls & Safety",
            Self::Planned => "Planned Extensions",
            Self::OtherCrafts => "Other Crafts",
            Self::BundledSkills => "Bundled Skills",
            Self::ProjectDocs => "Project Files & Docs",
        }
    }

    fn heading(self) -> Option<&'static str> {
        match self {
            Self::GetStarted => Some("Get Started"),
            Self::Functions => Some("Functions"),
            Self::Usage => Some("Usage (GUI, CLI & MCP)"),
            Self::Tips => Some("Tips & Tricks"),
            Self::Pitfalls => Some("Common Pitfalls & Safety"),
            Self::Planned => Some("Planned Extensions"),
            Self::OtherCrafts => Some("Other Crafts"),
            Self::BundledSkills | Self::ProjectDocs => None,
        }
    }
}

const PROJECT_DOCS: &[(&str, &str)] = &[
    ("HELP.md", HELP_MD),
    ("README.md", README_MD),
    ("docs/TIERED_PLAN.md", TIERED_PLAN_MD),
    ("docs/commands.md", COMMANDS_MD),
    ("CHANGELOG.md", CHANGELOG_MD),
];

/// Extract the body of a top-level `## <heading>` section from `HELP.md`.
pub(super) fn extract_help_section(heading: &str) -> String {
    let target = format!("## {heading}");
    let mut in_section = false;
    let mut lines = Vec::new();
    for line in HELP_MD.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            if in_section {
                break;
            }
            if rest.trim() == heading || line.trim() == target {
                in_section = true;
                continue;
            }
        } else if in_section {
            lines.push(line);
        }
    }
    if lines.is_empty() {
        format!("Section `{heading}` not found in HELP.md.")
    } else {
        lines.join("\n").trim().to_string()
    }
}

/// Render readable prose / headings / bullet points from embedded Markdown.
fn render_markdown_prose(ui: &mut egui::Ui, body: &str) {
    for raw_line in body.lines() {
        let line = raw_line.trim_end();
        if line.is_empty() {
            ui.add_space(6.0);
        } else if let Some(h) = line.strip_prefix("### ") {
            ui.add_space(4.0);
            ui.strong(h);
        } else if let Some(h) = line.strip_prefix("## ") {
            ui.add_space(6.0);
            ui.heading(h);
        } else if let Some(item) = line.strip_prefix("- ") {
            ui.horizontal_wrapped(|ui| {
                ui.label("  *");
                ui.label(item);
            });
        } else {
            ui.label(line);
        }
    }
}

/// Render the tabbed Craft Help Center body (used inside the Help Center modal).
pub(super) fn draw_help_center_body(
    ui: &mut egui::Ui,
    active_tab: &mut HelpCenterTab,
    doc_idx: &mut usize,
) {
    ui.horizontal_wrapped(|ui| {
        for tab in HelpCenterTab::ALL {
            if ui
                .selectable_label(*active_tab == *tab, tab.label())
                .clicked()
            {
                *active_tab = *tab;
            }
        }
    });
    ui.separator();

    if *active_tab == HelpCenterTab::BundledSkills {
        egui::ScrollArea::vertical()
            .id_salt("help_bundled_skills_scroll")
            .show(ui, |ui| {
                for skill in sdrcraft_core::skills::SKILLS {
                    ui.heading(skill.name);
                    ui.small(format!("URI: {}", skill.uri));
                    ui.add_space(4.0);
                    render_markdown_prose(ui, skill.content);
                    ui.separator();
                }
            });
        return;
    }

    if *active_tab == HelpCenterTab::ProjectDocs {
        ui.horizontal_wrapped(|ui| {
            for (idx, (name, _)) in PROJECT_DOCS.iter().enumerate() {
                if ui.selectable_label(*doc_idx == idx, *name).clicked() {
                    *doc_idx = idx;
                }
            }
        });
        ui.separator();
        let (_, content) = PROJECT_DOCS
            .get(*doc_idx)
            .copied()
            .unwrap_or(PROJECT_DOCS[0]);
        egui::ScrollArea::vertical()
            .id_salt("help_project_docs_scroll")
            .show(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(content).monospace()).wrap());
            });
        return;
    }

    if let Some(heading) = active_tab.heading() {
        let body = extract_help_section(heading);
        egui::ScrollArea::vertical()
            .id_salt(("help_center_scroll", heading))
            .show(ui, |ui| {
                render_markdown_prose(ui, &body);
            });
    }
}
