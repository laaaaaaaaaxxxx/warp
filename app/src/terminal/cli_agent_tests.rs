use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ai::skills::SkillProvider;
use chrono::Local;
use cloud_objects::ids::ServerId;
use pathfinder_color::ColorU;
use smol_str::SmolStr;
use warp_core::ui::icons::Icon;
use warp_editor::render::model::LineCount;
use warp_util::local_or_remote_path::LocalOrRemotePath;
use warp_util::path::EscapeChar;
use warpui::App;

use super::{
    CLIAgent, UBER_TEAM_UID, build_diff_hunk_prompt, build_review_prompt,
    build_selection_line_range_prompt, build_selection_substring_prompt,
};
use crate::ai::agent::{AgentReviewCommentBatch, DiffSetHunk};
use crate::code::editor::line::EditorLineLocation;
use crate::code_review::comments::{
    AttachedReviewComment, AttachedReviewCommentTarget, CommentOrigin, LineDiffContent,
};
use crate::server::server_api::team::MockTeamClient;
use crate::server::server_api::workspace::MockWorkspaceClient;
use crate::workspaces::team::Team;
use crate::workspaces::user_workspaces::UserWorkspaces;
use crate::workspaces::workspace::Workspace;

/// Helper to build an alias map from pairs.
fn aliases(pairs: &[(&str, &str)]) -> HashMap<SmolStr, String> {
    pairs
        .iter()
        .map(|(k, v)| (SmolStr::new(k), v.to_string()))
        .collect()
}

// ---------------------------------------------------------------------------
// Helpers for prompt-building tests
// ---------------------------------------------------------------------------

fn make_comment(
    content: &str,
    target: AttachedReviewCommentTarget,
    outdated: bool,
) -> AttachedReviewComment {
    AttachedReviewComment {
        id: Default::default(),
        content: content.to_string(),
        target,
        last_update_time: Local::now(),
        base: None,
        head: None,
        outdated,
        origin: CommentOrigin::Native,
    }
}

fn batch(comments: Vec<AttachedReviewComment>) -> AgentReviewCommentBatch {
    AgentReviewCommentBatch {
        comments,
        diff_set: HashMap::new(),
    }
}

fn local_path(path: &str) -> LocalOrRemotePath {
    LocalOrRemotePath::Local(path.into())
}

// ---------------------------------------------------------------------------
// build_review_prompt tests
// ---------------------------------------------------------------------------

#[test]
fn test_build_review_prompt_current_line_is_1_indexed() {
    // LineCount 0 (0-indexed) should appear as L1 in the prompt.
    let comment = make_comment(
        "fix this",
        AttachedReviewCommentTarget::Line {
            absolute_file_path: local_path("/repo/src/main.rs"),
            line: EditorLineLocation::Current {
                line_number: LineCount::from(0),
                line_range: LineCount::from(0)..LineCount::from(1),
            },
            content: LineDiffContent::default(),
        },
        false,
    );
    let prompt = build_review_prompt(&batch(vec![comment]));
    assert!(
        prompt.contains("/repo/src/main.rs L1"),
        "expected 1-indexed L1, got: {prompt}",
    );
    assert!(prompt.contains("fix this"));
}

#[test]
fn test_build_review_prompt_removed_line_is_1_indexed() {
    let comment = make_comment(
        "why was this deleted?",
        AttachedReviewCommentTarget::Line {
            absolute_file_path: local_path("/repo/old.rs"),
            line: EditorLineLocation::Removed {
                line_number: LineCount::from(9),
                line_range: LineCount::from(9)..LineCount::from(10),
                index: 0,
            },
            content: LineDiffContent::default(),
        },
        false,
    );
    let prompt = build_review_prompt(&batch(vec![comment]));
    assert!(
        prompt.contains("(deleted, was L10"),
        "expected 1-indexed L10, got: {prompt}",
    );
}

#[test]
fn test_build_review_prompt_collapsed_range_is_1_indexed_start() {
    let comment = make_comment(
        "check this hunk",
        AttachedReviewCommentTarget::Line {
            absolute_file_path: local_path("/repo/lib.rs"),
            line: EditorLineLocation::Collapsed {
                line_range: LineCount::from(4)..LineCount::from(10),
            },
            content: LineDiffContent::default(),
        },
        false,
    );
    let prompt = build_review_prompt(&batch(vec![comment]));
    // line_range is [4, 10) 0-indexed -> L5-L10 (1-indexed, both ends inclusive)
    assert!(prompt.contains("L5-L10"), "expected L5-L10, got: {prompt}",);
}

#[test]
fn test_build_review_prompt_file_level_comment() {
    let comment = make_comment(
        "needs refactoring",
        AttachedReviewCommentTarget::File {
            absolute_file_path: local_path("/repo/src/utils.rs"),
        },
        false,
    );
    let prompt = build_review_prompt(&batch(vec![comment]));
    assert!(prompt.contains("/repo/src/utils.rs: needs refactoring"));
    // Not a deleted file (empty diff_set), so no "deleted file" text.
    assert!(!prompt.contains("deleted file"));
}

#[test]
fn test_build_review_prompt_deleted_file_comment() {
    let comment = make_comment(
        "why remove this?",
        AttachedReviewCommentTarget::File {
            absolute_file_path: local_path("/repo/src/old.rs"),
        },
        false,
    );
    let mut review = batch(vec![comment]);
    review.diff_set.insert(
        "src/old.rs".to_string(),
        vec![DiffSetHunk {
            line_range: LineCount::from(0)..LineCount::from(5),
            diff_content: String::new(),
            lines_added: 0,
            lines_removed: 5,
        }],
    );
    let prompt = build_review_prompt(&review);
    assert!(
        prompt.contains("(deleted file"),
        "expected deleted file annotation, got: {prompt}",
    );
}

#[test]
fn test_build_review_prompt_general_comment() {
    let comment = make_comment(
        "overall looks good",
        AttachedReviewCommentTarget::General,
        false,
    );
    let prompt = build_review_prompt(&batch(vec![comment]));
    assert!(prompt.contains("General: overall looks good"));
}

#[test]
fn test_build_review_prompt_skips_outdated_comments() {
    let active = make_comment("keep me", AttachedReviewCommentTarget::General, false);
    let outdated = make_comment("skip me", AttachedReviewCommentTarget::General, true);
    let prompt = build_review_prompt(&batch(vec![active, outdated]));
    assert!(prompt.contains("keep me"));
    assert!(!prompt.contains("skip me"));
}

#[test]
fn test_build_review_prompt_multiple_comments() {
    let c1 = make_comment(
        "first",
        AttachedReviewCommentTarget::Line {
            absolute_file_path: local_path("/repo/a.rs"),
            line: EditorLineLocation::Current {
                line_number: LineCount::from(4),
                line_range: LineCount::from(4)..LineCount::from(5),
            },
            content: LineDiffContent::default(),
        },
        false,
    );
    let c2 = make_comment("second", AttachedReviewCommentTarget::General, false);
    let prompt = build_review_prompt(&batch(vec![c1, c2]));
    assert!(prompt.contains("/repo/a.rs L5: first"));
    assert!(prompt.contains("General: second"));
}

#[test]
fn test_build_review_prompt_exports_internal_markdown_without_punctuation_escapes() {
    let comment = make_comment("Fix this\\.", AttachedReviewCommentTarget::General, false);
    let prompt = build_review_prompt(&batch(vec![comment]));
    assert!(prompt.contains("General: Fix this."));
    assert!(!prompt.contains("Fix this\\."));
}

// ---------------------------------------------------------------------------
// build_diff_hunk_prompt tests
// ---------------------------------------------------------------------------

#[test]
fn test_build_diff_hunk_prompt_format() {
    let prompt = build_diff_hunk_prompt("/repo/src/main.rs", 10, 20, 3, 2);
    assert_eq!(
        prompt,
        "/repo/src/main.rs L10-L20 (+3 -2) -- run `git diff` to see the full context.",
    );
}

// ---------------------------------------------------------------------------
// build_selection_line_range_prompt tests
// ---------------------------------------------------------------------------

#[test]
fn test_build_selection_line_range_prompt_format() {
    let result = build_selection_line_range_prompt("src/foo.rs", 5, 10);
    assert_eq!(result, "src/foo.rs L5-L10");
}

#[test]
fn test_build_selection_substring_prompt_format() {
    let result = build_selection_substring_prompt("src/foo.rs", 5, "let x = 42;");
    assert_eq!(result, "src/foo.rs L5: let x = 42;");
}

#[test]
fn test_detect_known_agents() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            for (command, expected) in [
                ("claude", CLIAgent::Claude),
                ("claude-bridge", CLIAgent::ClaudeBridge),
                ("claude-bridge-OpenAI", CLIAgent::ClaudeBridge),
                (
                    "/usr/local/bin/claude-bridge --model opus",
                    CLIAgent::ClaudeBridge,
                ),
                ("gemini", CLIAgent::Gemini),
                ("codex", CLIAgent::Codex),
                ("codex-bridge", CLIAgent::CodexBridge),
                ("/Users/me/.local/bin/codex-bridge -m gpt", CLIAgent::CodexBridge),
                ("amp", CLIAgent::Amp),
                ("droid", CLIAgent::Droid),
                ("opencode", CLIAgent::OpenCode),
                ("copilot", CLIAgent::Copilot),
                ("agent", CLIAgent::CursorCli),
                ("goose", CLIAgent::Goose),
                ("vibe", CLIAgent::Vibe),
                ("agy", CLIAgent::Antigravity),
                ("omp", CLIAgent::OhMyPi),
                ("grok", CLIAgent::Grok),
                ("muse", CLIAgent::Muse),
                ("devin", CLIAgent::Devin),
                ("mcode", CLIAgent::MiniMax),
                ("openclaw tui", CLIAgent::OpenClaw),
                ("openclaw chat --message hi", CLIAgent::OpenClaw),
                ("qwen", CLIAgent::Qwen),
                ("kimi", CLIAgent::Kimi),
                ("codebuddy", CLIAgent::CodeBuddy),
                ("cbc", CLIAgent::CodeBuddy),
                ("kilo", CLIAgent::Kilo),
                ("cline", CLIAgent::Cline),
                ("letta", CLIAgent::Letta),
                ("aider --model x", CLIAgent::Aider),
                ("dsh tui", CLIAgent::DeepSeek),
                ("dsh dsh-tui", CLIAgent::DeepSeek),
                ("dsh-tui", CLIAgent::DeepSeek),
                ("warp", CLIAgent::WarpTui),
                ("warp-dev", CLIAgent::WarpTui),
                ("./script/run-tui", CLIAgent::WarpTui),
            ] {
                assert_eq!(
                    CLIAgent::detect(command, None, None, ctx),
                    Some(expected),
                    "failed to detect {command}",
                );
            }
        });
    });
}

#[test]
fn test_detect_with_arguments() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            assert_eq!(
                CLIAgent::detect("claude --model opus", None, None, ctx),
                Some(CLIAgent::Claude),
            );
            assert_eq!(
                CLIAgent::detect("gemini chat", None, None, ctx),
                Some(CLIAgent::Gemini),
            );
            assert_eq!(
                CLIAgent::detect(r#"muse exec "ping""#, None, None, ctx),
                Some(CLIAgent::Muse),
            );
            assert_eq!(CLIAgent::detect("npx muse", None, None, ctx), None);
        });
    });
}

#[test]
fn test_detect_does_not_match_launches_without_a_prompt() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            for command in [
                "openclaw",
                "openclaw gateway",
                "openclaw status --json",
                "dsh",
                "dsh web",
            ] {
                for escape_char in [None, Some(EscapeChar::Backslash)] {
                    assert_eq!(
                        CLIAgent::detect(command, escape_char, None, ctx),
                        None,
                        "unexpected session for {command:?} with {escape_char:?}",
                    );
                }
            }
        });
    });
}

#[test]
fn test_detect_does_not_match_auth_commands() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            for command in [
                "codex login",
                "codex login status",
                "codex login --device-auth",
                "codex logout",
                "claude auth",
                "claude auth status --json",
                "claude auth login",
                "claude auth logout",
                "/usr/local/bin/codex login status",
                r"C:\tools\claude auth status --json",
            ] {
                for escape_char in [
                    None,
                    Some(EscapeChar::Backslash),
                    Some(EscapeChar::Backtick),
                ] {
                    assert_eq!(
                        CLIAgent::detect(command, escape_char, None, ctx),
                        None,
                        "unexpected session for {command:?} with {escape_char:?}",
                    );
                }
            }
        });
    });
}

#[test]
fn test_detect_does_not_match_auth_commands_with_shell_syntax() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            for command in [
                "FOO=bar codex login status",
                "FOO=bar claude auth status --json",
                "'/opt/CLI Tools/codex' 'login' status",
                "'/opt/CLI Tools/claude' 'auth' status --json",
                "codex login status && claude",
            ] {
                assert_eq!(
                    CLIAgent::detect(command, Some(EscapeChar::Backslash), None, ctx),
                    None,
                    "unexpected session for {command:?}",
                );
            }
            assert_eq!(
                CLIAgent::detect(
                    r#""C:\Program Files\Claude\claude" auth status --json"#,
                    Some(EscapeChar::Backtick),
                    None,
                    ctx,
                ),
                None,
            );
        });
    });
}

#[test]
fn test_detect_does_not_match_auth_commands_through_aliases() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            let map = aliases(&[
                ("cx", "codex"),
                ("cc", "claude"),
                ("cx-status", "FOO=bar codex login status"),
                ("cc-status", "FOO=bar claude auth status --json"),
            ]);
            for command in [
                "cx login status",
                "cc auth status --json",
                "cx-status",
                "cc-status",
            ] {
                assert_eq!(
                    CLIAgent::detect(command, Some(EscapeChar::Backslash), Some(&map), ctx),
                    None,
                    "unexpected session for {command:?}",
                );
            }
        });
    });
}

#[test]
fn test_detect_matches_auth_words_as_prompt_arguments() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            for (command, expected) in [
                ("codex --model gpt-5 'fix login'", CLIAgent::Codex),
                ("claude --model opus 'fix auth'", CLIAgent::Claude),
                ("codex 'fix login status'", CLIAgent::Codex),
                ("claude 'fix auth status'", CLIAgent::Claude),
                ("codex resume", CLIAgent::Codex),
                ("claude --continue", CLIAgent::Claude),
            ] {
                assert_eq!(
                    CLIAgent::detect(command, Some(EscapeChar::Backslash), None, ctx),
                    Some(expected),
                    "failed to detect {command:?}",
                );
            }
        });
    });
}

#[test]
fn test_grok_public_configuration() {
    assert_eq!(CLIAgent::Grok.command_prefix(), "grok");
    assert_eq!(CLIAgent::Grok.display_name(), "Grok Build");
    assert!(CLIAgent::Grok.supports_bash_mode());
    assert_eq!(CLIAgent::Grok.skill_command_prefix(), "/");
    assert_eq!(CLIAgent::Grok.icon(), Some(Icon::GrokLogo));
}

#[test]
fn test_muse_public_configuration() {
    assert_eq!(CLIAgent::Muse.command_prefix(), "muse");
    assert_eq!(CLIAgent::Muse.display_name(), "Muse Code");
    assert!(CLIAgent::Muse.supports_bash_mode());
    assert_eq!(CLIAgent::Muse.skill_command_prefix(), "/");
    assert_eq!(CLIAgent::Muse.icon(), Some(Icon::MuseLogo));
    assert_eq!(
        CLIAgent::Muse.supported_skill_providers(),
        &[
            SkillProvider::Agents,
            SkillProvider::Claude,
            SkillProvider::Codex,
        ]
    );
}

#[test]
fn test_detect_vibe_acp_binary() {
    // The mistral-vibe package ships a `vibe-acp` ACP-mode binary alongside
    // the user-facing `vibe` TUI. Both must be detected as the same agent.
    App::test((), |mut app| async move {
        app.update(|ctx| {
            assert_eq!(
                CLIAgent::detect("vibe-acp", None, None, ctx),
                Some(CLIAgent::Vibe),
            );
            assert_eq!(
                CLIAgent::detect("vibe-acp --some-flag", None, None, ctx),
                Some(CLIAgent::Vibe),
            );
            // Distinct binary names should not bleed into Vibe.
            assert_eq!(CLIAgent::detect("vibe-other", None, None, ctx), None);
        });
    });
}

#[test]
fn test_detect_with_leading_whitespace() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            assert_eq!(
                CLIAgent::detect("  claude", None, None, ctx),
                Some(CLIAgent::Claude),
            );
            assert_eq!(
                CLIAgent::detect("\tclaude --help", None, None, ctx),
                Some(CLIAgent::Claude),
            );
        });
    });
}

#[test]
fn test_detect_no_match() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            assert_eq!(CLIAgent::detect("ls -la", None, None, ctx), None);
            assert_eq!(CLIAgent::detect("vim", None, None, ctx), None);
            assert_eq!(CLIAgent::detect("claude_wrapper", None, None, ctx), None);
        });
    });
}

#[test]
fn test_detect_with_alias() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            let map = aliases(&[("c", "claude")]);
            assert_eq!(
                CLIAgent::detect("c", None, Some(&map), ctx),
                Some(CLIAgent::Claude),
            );
            assert_eq!(
                CLIAgent::detect("c --help", None, Some(&map), ctx),
                Some(CLIAgent::Claude),
            );

            let map = aliases(&[("o", "omp")]);
            assert_eq!(
                CLIAgent::detect("o", None, Some(&map), ctx),
                Some(CLIAgent::OhMyPi),
            );
        });
    });
}

#[test]
fn test_detect_alias_not_matching() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            let map = aliases(&[("c", "cat")]);
            assert_eq!(CLIAgent::detect("c", None, Some(&map), ctx), None);
        });
    });
}

#[test]
fn test_detect_alias_multi_word_value() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            // Alias whose value starts with "gemini" but has extra words
            let map = aliases(&[("g", "gemini chat --verbose")]);
            assert_eq!(
                CLIAgent::detect("g", None, Some(&map), ctx),
                Some(CLIAgent::Gemini),
            );
        });
    });
}

#[test]
fn test_detect_with_env_var_prefix() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            assert_eq!(
                CLIAgent::detect(
                    "EXAMPLE=true opencode",
                    Some(EscapeChar::Backslash),
                    None,
                    ctx,
                ),
                Some(CLIAgent::OpenCode),
            );
            assert_eq!(
                CLIAgent::detect("FOO=1 omp", Some(EscapeChar::Backslash), None, ctx,),
                Some(CLIAgent::OhMyPi),
            );
        });
    });
}

#[test]
fn test_detect_with_multiple_env_vars() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            assert_eq!(
                CLIAgent::detect(
                    "FOO=1 BAR=2 opencode --flag",
                    Some(EscapeChar::Backslash),
                    None,
                    ctx,
                ),
                Some(CLIAgent::OpenCode),
            );
        });
    });
}

#[test]
fn test_detect_with_alias_and_env_var() {
    App::test((), |mut app| async move {
        app.update(|ctx| {
            let map = aliases(&[("oc", "EXAMPLE=1 opencode")]);
            assert_eq!(
                CLIAgent::detect("oc --flag", Some(EscapeChar::Backslash), Some(&map), ctx,),
                Some(CLIAgent::OpenCode),
            );
        });
    });
}

/// Creates a workspace containing a team with the given UID.
fn workspace_with_team_uid(uid: &str) -> Workspace {
    Workspace::from_local_cache(
        ServerId::from_string_lossy("test-workspace-uid-001").into(),
        "Test Workspace".to_string(),
        Some(vec![Team::from_local_cache(
            ServerId::from_string_lossy(uid),
            "Test Team".to_string(),
            None,
            None,
            None,
            None,
        )]),
        None,
    )
}

#[test]
fn test_detect_aifx_agent_run_claude_on_uber_team() {
    App::test((), |mut app| async move {
        let uber_workspace = workspace_with_team_uid(UBER_TEAM_UID);
        app.add_singleton_model(|ctx| {
            UserWorkspaces::mock(
                Arc::new(MockTeamClient::new()),
                Arc::new(MockWorkspaceClient::new()),
                vec![uber_workspace],
                ctx,
            )
        });

        app.update(|ctx| {
            assert_eq!(
                CLIAgent::detect("aifx agent run claude", None, None, ctx),
                Some(CLIAgent::Claude),
            );
            // With extra args
            assert_eq!(
                CLIAgent::detect("aifx agent run claude --verbose", None, None, ctx),
                Some(CLIAgent::Claude),
            );
        });
    });
}

#[test]
fn test_detect_aifx_agent_run_claude_via_alias_on_uber_team() {
    App::test((), |mut app| async move {
        let uber_workspace = workspace_with_team_uid(UBER_TEAM_UID);
        app.add_singleton_model(|ctx| {
            UserWorkspaces::mock(
                Arc::new(MockTeamClient::new()),
                Arc::new(MockWorkspaceClient::new()),
                vec![uber_workspace],
                ctx,
            )
        });

        app.update(|ctx| {
            let map = aliases(&[("ai", "aifx agent run claude")]);
            assert_eq!(
                CLIAgent::detect("ai", None, Some(&map), ctx),
                Some(CLIAgent::Claude),
            );
            assert_eq!(
                CLIAgent::detect("ai --flag", None, Some(&map), ctx),
                Some(CLIAgent::Claude),
            );
        });
    });
}

#[test]
fn test_detect_aifx_agent_run_claude_not_on_uber_team() {
    App::test((), |mut app| async move {
        // Register UserWorkspaces with no Uber team membership
        app.add_singleton_model(UserWorkspaces::default_mock);

        app.update(|ctx| {
            assert_eq!(
                CLIAgent::detect("aifx agent run claude", None, None, ctx),
                None,
            );
        });
    });
}

#[test]
fn test_serialized_name_round_trips_known_agents() {
    for agent in enum_iterator::all::<CLIAgent>() {
        let name = agent.to_serialized_name();
        if agent == CLIAgent::Unknown {
            assert_eq!(name, "Unknown");
        } else {
            assert!(!name.is_empty(), "empty serialized name for {agent:?}");
        }
        assert_eq!(
            CLIAgent::from_serialized_name(&name),
            agent,
            "round-trip failed for {agent:?} with serialized name {name:?}",
        );
    }
}

#[test]
fn test_every_named_agent_reads_its_own_avatar_file() {
    let mut paths = HashSet::new();
    for agent in enum_iterator::all::<CLIAgent>().filter(|agent| *agent != CLIAgent::Unknown) {
        let path = agent
            .avatar_path()
            .expect("named agents have an avatar path");
        assert!(paths.insert(path), "{agent:?} shares its avatar file");
    }
}

#[test]
fn test_from_serialized_name_falls_back_to_unknown() {
    assert_eq!(CLIAgent::from_serialized_name(""), CLIAgent::Unknown);
    assert_eq!(
        CLIAgent::from_serialized_name("nonexistent"),
        CLIAgent::Unknown
    );
}

#[test]
fn test_detect_aifx_agent_run_claude_wrong_team() {
    App::test((), |mut app| async move {
        let other_workspace = workspace_with_team_uid("some-other-team-uid-01");
        app.add_singleton_model(|ctx| {
            UserWorkspaces::mock(
                Arc::new(MockTeamClient::new()),
                Arc::new(MockWorkspaceClient::new()),
                vec![other_workspace],
                ctx,
            )
        });

        app.update(|ctx| {
            assert_eq!(
                CLIAgent::detect("aifx agent run claude", None, None, ctx),
                None,
            );
        });
    });
}

#[test]
fn test_oh_my_pi_supports_bash_mode() {
    assert!(CLIAgent::OhMyPi.supports_bash_mode());
}

#[test]
fn test_warp_tui_matches_binaries_and_launchers() {
    // Direct binary names.
    assert!(CLIAgent::WarpTui.matches_command("warp", None));
    assert!(CLIAgent::WarpTui.matches_command("warp-preview", None));
    assert!(CLIAgent::WarpTui.matches_command("warp-dev", None));
    assert!(CLIAgent::WarpTui.matches_command("warp-tui", None));
    assert!(CLIAgent::WarpTui.matches_command("warp-tui-oss", None));
    // The dev launcher script.
    assert!(CLIAgent::WarpTui.matches_command("./script/run-tui", None));
    assert!(CLIAgent::WarpTui.matches_command("script/run-tui", None));
    // Absolute / relative paths to the binary.
    assert!(CLIAgent::WarpTui.matches_command("/workspace/warp/target/debug/warp-tui", None,));
    assert!(CLIAgent::WarpTui.matches_command("./target/debug/warp-tui", None));
    assert!(CLIAgent::WarpTui.matches_command(
        "/Applications/WarpPreview.app/Contents/MacOS/warp-preview --resume abc",
        None,
    ));
    // With arguments and leading whitespace.
    assert!(CLIAgent::WarpTui.matches_command("  warp --resume abc", None));
}

#[test]
fn test_warp_tui_matches_with_env_var_prefix() {
    // Env-var assignments before the command are skipped when an escape char is
    // provided (mirrors `CLIAgent::detect`).
    assert!(
        CLIAgent::WarpTui.matches_command("WARP_API_KEY=secret warp", Some(EscapeChar::Backslash),)
    );
}

#[test]
fn test_warp_tui_does_not_match_other_commands() {
    assert!(!CLIAgent::WarpTui.matches_command("vim", None));
    assert!(!CLIAgent::WarpTui.matches_command("htop", None));
    assert!(!CLIAgent::WarpTui.matches_command("claude", None));
    // Lookalikes / substrings should not match.
    assert!(!CLIAgent::WarpTui.matches_command("warp-preview-wrapper", None));
    assert!(!CLIAgent::WarpTui.matches_command("mywarp-dev", None));
    assert!(!CLIAgent::WarpTui.matches_command("warp-tui-wrapper", None));
    assert!(!CLIAgent::WarpTui.matches_command("mywarp-tui", None));
    assert!(!CLIAgent::WarpTui.matches_command("", None));
    // `cargo run` is a known non-match (the first token is `cargo`).
    assert!(!CLIAgent::WarpTui.matches_command("cargo run -p warp_tui", None));
}

#[test]
fn test_warp_tui_does_not_match_acp_bridge() {
    assert!(
        !CLIAgent::WarpTui.matches_command("warp acp-bridge --launch-file /tmp/launch.json", None)
    );
    assert!(!CLIAgent::WarpTui.matches_command(
        "/Applications/WarpLocal.app/Contents/MacOS/warp acp-bridge --launch-file /tmp/launch.json",
        Some(EscapeChar::Backslash),
    ));
    assert!(
        !CLIAgent::WarpTui
            .matches_command("warp-dev acp-bridge --launch-file /tmp/launch.json", None,)
    );
}

#[test]
fn test_warp_tui_does_not_match_acp_bridge_with_shell_syntax() {
    assert!(!CLIAgent::WarpTui.matches_command(
        "FOO=bar '/Applications/Warp Local.app/Contents/MacOS/warp' 'acp-bridge' --launch-file /tmp/launch.json",
        Some(EscapeChar::Backslash),
    ));
    assert!(!CLIAgent::WarpTui.matches_command(
        r#""C:\Program Files\Warp\warp" acp-bridge --launch-file launch.json"#,
        Some(EscapeChar::Backtick),
    ));
}

#[test]
fn test_warp_tui_matches_acp_bridge_as_an_argument() {
    assert!(CLIAgent::WarpTui.matches_command("warp --prompt acp-bridge", None));
    assert!(CLIAgent::WarpTui.matches_command(
        "FOO=bar warp --prompt 'acp-bridge'",
        Some(EscapeChar::Backslash),
    ));
}

#[test]
fn test_warp_tui_variant_properties() {
    assert!(CLIAgent::Claude.supports_cli_agent_footer());
    assert_eq!(CLIAgent::WarpTui.command_prefix(), "warp");
    assert_eq!(
        CLIAgent::WarpTui.command_prefixes(),
        &[
            "warp",
            "warp-preview",
            "warp-dev",
            "warp-tui",
            "warp-tui-oss",
            "run-tui",
        ]
    );
    assert_eq!(CLIAgent::WarpTui.display_name(), "Warp TUI");
    assert_eq!(CLIAgent::WarpTui.brand_color(), Some(ColorU::black()));
    assert_eq!(CLIAgent::WarpTui.icon(), Some(Icon::Warp));
    assert_eq!(CLIAgent::WarpTui.brand_icon_color(), ColorU::white());
    assert!(CLIAgent::WarpTui.supported_skill_providers().is_empty());
    assert!(!CLIAgent::WarpTui.supports_bash_mode());
    assert!(!CLIAgent::WarpTui.supports_cli_agent_footer());
    // Serialized name round-trips (also covered by
    // `test_serialized_name_round_trips_known_agents`, asserted explicitly here).
    assert_eq!(
        CLIAgent::from_serialized_name(&CLIAgent::WarpTui.to_serialized_name()),
        CLIAgent::WarpTui
    );
}

#[test]
fn claude_bridge_identity_is_distinct_from_claude() {
    assert_eq!(CLIAgent::ClaudeBridge.to_serialized_name(), "ClaudeBridge");
    assert_eq!(CLIAgent::ClaudeBridge.display_name(), "Claude Bridge");
    assert_eq!(CLIAgent::ClaudeBridge.icon(), Some(Icon::ClaudeBridgeLogo));
    assert_ne!(CLIAgent::ClaudeBridge, CLIAgent::Claude);
    assert_eq!(
        CLIAgent::ClaudeBridge.brand_color(),
        Some(ColorU::new(207, 234, 222, 255))
    );
    assert_ne!(
        CLIAgent::ClaudeBridge.brand_color(),
        CLIAgent::Claude.brand_color()
    );
    assert_eq!(
        CLIAgent::ClaudeBridge.supported_skill_providers(),
        CLIAgent::Claude.supported_skill_providers()
    );
    assert!(CLIAgent::ClaudeBridge.supports_bash_mode());
    assert!(!CLIAgent::Claude.matches_command("claude-bridge", Some(EscapeChar::Backslash)));
    assert!(!CLIAgent::ClaudeBridge.matches_command("claude", Some(EscapeChar::Backslash)));
}

#[test]
fn runtime_identity_is_reported_by_the_tool_not_detected_from_commands() {
    assert_eq!(CLIAgent::Runtime.to_serialized_name(), "Runtime");
    assert_eq!(CLIAgent::Runtime.display_name(), "Runtime");
    assert_eq!(CLIAgent::Runtime.icon(), Some(Icon::RuntimeLogo));
    assert_eq!(
        CLIAgent::Runtime.brand_color(),
        Some(ColorU::new(36, 131, 123, 255))
    );
    assert_eq!(CLIAgent::Runtime.brand_icon_color(), ColorU::white());
    assert!(!CLIAgent::Runtime.supports_cli_agent_footer());
    assert!(!CLIAgent::Runtime.supports_bash_mode());
    assert!(CLIAgent::Runtime.supported_skill_providers().is_empty());

    let event = crate::terminal::cli_agent_sessions::event::parse_event(
        Some("warp://cli-agent"),
        r#"{"v":1,"agent":"runtime","event":"prompt_submit"}"#,
    )
    .unwrap();
    assert_eq!(event.agent, CLIAgent::Runtime);

    App::test((), |mut app| async move {
        app.update(|ctx| {
            for command in ["make census_dev", "just dev"] {
                assert_eq!(CLIAgent::detect(command, None, None, ctx), None);
            }
        });
    });
}

#[test]
fn codex_bridge_identity_is_distinct_from_codex() {
    assert_eq!(CLIAgent::CodexBridge.to_serialized_name(), "CodexBridge");
    assert_eq!(CLIAgent::CodexBridge.display_name(), "Codex Bridge");
    assert_eq!(CLIAgent::CodexBridge.icon(), Some(Icon::CodexBridgeLogo));
    assert_ne!(CLIAgent::CodexBridge, CLIAgent::Codex);
    assert_eq!(
        CLIAgent::CodexBridge.brand_color(),
        Some(ColorU::new(207, 234, 222, 255))
    );
    assert_eq!(
        CLIAgent::CodexBridge.supported_skill_providers(),
        CLIAgent::Codex.supported_skill_providers()
    );
    assert_eq!(CLIAgent::CodexBridge.skill_command_prefix(), "$");
    assert_eq!(CLIAgent::CodexBridge.plugin_agent(), CLIAgent::Codex);
    assert_eq!(CLIAgent::ClaudeBridge.plugin_agent(), CLIAgent::Claude);
    assert!(!CLIAgent::Codex.matches_command("codex-bridge", Some(EscapeChar::Backslash)));
    assert!(!CLIAgent::CodexBridge.matches_command("codex", Some(EscapeChar::Backslash)));
}
