use serde::{Deserialize, Serialize};
use serde_with::skip_serializing_none;

/// Sentinel title that identifies structured CLI-agent events sent via OSC 777.
pub const CLI_AGENT_NOTIFICATION_SENTINEL: &str = "warp://cli-agent";

/// Schema version emitted by the current CLI-agent notification protocol.
pub const CLI_AGENT_PROTOCOL_VERSION: u32 = 1;

/// Environment variable that advertises the host's CLI-agent protocol version.
pub const WARP_CLI_AGENT_PROTOCOL_VERSION_ENV: &str = "WARP_CLI_AGENT_PROTOCOL_VERSION";

/// Environment variable that identifies the hosting Warp client version.
pub const WARP_CLIENT_VERSION_ENV: &str = "WARP_CLIENT_VERSION";

/// Wire representation of a structured CLI-agent notification.
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CLIAgentNotification {
    pub v: Option<u32>,
    pub agent: Option<String>,
    pub event: String,
    pub session_id: Option<String>,
    pub cwd: Option<String>,
    pub project: Option<String>,
    pub query: Option<String>,
    pub response: Option<String>,
    pub transcript_path: Option<String>,
    pub summary: Option<String>,
    pub tool_name: Option<String>,
    pub tool_input: Option<serde_json::Value>,
    pub plugin_version: Option<String>,
    pub error_type: Option<String>,
    /// Background tasks (shell, subagent, monitor, ...) still running when the agent stopped.
    pub background_task_count: Option<u32>,
    /// Session-scoped scheduled wakeups (cron, loop) pending when the agent stopped.
    pub session_cron_count: Option<u32>,
    /// Every shell the agent has running in the background. Any event may carry the list, and it
    /// replaces the previous one; omit it to leave the previous list as is.
    pub background_shells: Option<Vec<CLIAgentBackgroundShell>>,
    /// Every wakeup the agent has scheduled for itself, reported under the same rule as
    /// `background_shells`.
    pub scheduled_wakeups: Option<Vec<CLIAgentScheduledWakeup>>,
}

/// A shell the agent started in the background (Bash `run_in_background`, Monitor).
#[skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CLIAgentBackgroundShell {
    /// What the agent wrote the shell is for; agents that give none leave it out.
    pub description: Option<String>,
    pub command: Option<String>,
    /// Whether the agent's plugin judged the shell a long-lived service, such as one listening on
    /// a port.
    #[serde(default)]
    pub is_service: bool,
}

/// A timer that will start another turn in an agent session that is otherwise idle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CLIAgentScheduledWakeup {
    /// What the agent will be asked to do when the timer fires.
    pub prompt: String,
    /// When it fires, in the agent plugin's own words, such as a cron expression or a clock time.
    pub schedule: String,
}

impl CLIAgentNotification {
    pub fn new(agent: impl Into<String>, event: impl Into<String>) -> Self {
        Self {
            v: Some(CLI_AGENT_PROTOCOL_VERSION),
            agent: Some(agent.into()),
            event: event.into(),
            session_id: None,
            cwd: None,
            project: None,
            query: None,
            response: None,
            transcript_path: None,
            summary: None,
            tool_name: None,
            tool_input: None,
            plugin_version: None,
            error_type: None,
            background_task_count: None,
            session_cron_count: None,
            background_shells: None,
            scheduled_wakeups: None,
        }
    }
}
