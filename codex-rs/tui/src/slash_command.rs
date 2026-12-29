use strum::IntoEnumIterator;
use strum_macros::AsRefStr;
use strum_macros::EnumIter;
use strum_macros::EnumString;
use strum_macros::IntoStaticStr;

/// Commands that can be invoked by starting a message with a leading slash.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, EnumString, EnumIter, AsRefStr, IntoStaticStr,
)]
#[strum(serialize_all = "kebab-case")]
pub enum SlashCommand {
    // DO NOT ALPHA-SORT! Enum order is presentation order in the popup, so
    // more frequently used commands should be listed first.
    Model,
    Presets,
    Daybreak,
    Ide,
    Permissions,
    Keymap,
    Vim,
    #[strum(serialize = "setup-default-sandbox")]
    ElevateSandbox,
    Experimental,
    #[strum(to_string = "approve")]
    AutoReview,
    Memories,
    Skills,
    Import,
    Hooks,
    Review,
    Rename,
    New,
    Archive,
    Delete,
    Resume,
    Fork,
    Worktree,
    App,
    Init,
    Compact,
    Config,
    Recap,
    Plan,
    Voice,
    Goal,
    Agents,
    Side,
    Btw,
    Copy,
    Export,
    Raw,
    Tui,
    Diff,
    Mention,
    Status,
    Daemon,
    #[strum(to_string = "rc", serialize = "remote")]
    Rc,
    Warnings,
    Cd,
    #[strum(to_string = "pwd", serialize = "cwd")]
    Pwd,
    Usage,
    DebugConfig,
    Title,
    Statusline,
    Theme,
    #[strum(to_string = "pets", serialize = "pet")]
    Pets,
    Mcp,
    Apps,
    Plugins,
    Logout,
    Quit,
    Exit,
    Feedback,
    Rollout,
    Ps,
    #[strum(to_string = "stop", serialize = "clean")]
    Stop,
    Clear,
    TestApproval,
    #[strum(serialize = "subagents")]
    MultiAgents,
    // Debugging commands.
    #[strum(serialize = "debug-m-drop")]
    MemoryDrop,
    #[strum(serialize = "debug-m-update")]
    MemoryUpdate,
    /// SayCode (PATCHES.md #14).
    Rewind,
    Powered,
    Day,
    Proof,
    Jobs,
}

impl SlashCommand {
    /// User-visible description shown in the popup.
    pub fn description(self) -> &'static str {
        match self {
            SlashCommand::Config => "change how SayCode looks and behaves",
            SlashCommand::Feedback => "send logs to maintainers or save a ZIP",
            SlashCommand::New => "start a new chat",
            SlashCommand::Init => "write a short guide to this project (AGENTS.md) for SayCode",
            SlashCommand::Compact => "shorten a long chat so there is room to go on",
            SlashCommand::Recap => "a short summary of this chat so far",
            SlashCommand::Review => "read my changes and look for mistakes",
            SlashCommand::Rename => "give this chat a name",
            SlashCommand::Resume => "open an earlier chat and go on",
            SlashCommand::Archive => "put this chat away",
            SlashCommand::Delete => "delete this chat for good",
            SlashCommand::Clear => "clear the screen and start a new chat",
            SlashCommand::Fork => "go on in a copy of this chat",
            SlashCommand::Worktree => "work in a separate copy of the project",
            SlashCommand::App => "continue this session in the Desktop app",
            SlashCommand::Quit | SlashCommand::Exit => "exit SayCode",
            SlashCommand::Copy => "copy the last answer or part of it",
            SlashCommand::Export => "save this chat as a file",
            SlashCommand::Raw => "show plain text that is easy to select and copy",
            SlashCommand::Tui => "choose the kind of screen for the next start",
            SlashCommand::Diff => "show what changed in the files",
            SlashCommand::Mention => "point to a file",
            SlashCommand::Skills => "see and use skills: ready ways to do a kind of work",
            SlashCommand::Import => {
                "bring in setup, this project and recent chats from Claude Code"
            }
            SlashCommand::Hooks => "your own commands that run at set moments",
            SlashCommand::Daemon => "the helper that runs in the background",
            SlashCommand::Rc => "manage remote control for the local background server",
            SlashCommand::Warnings => "read the warnings again",
            SlashCommand::Status => "what is running, with which settings, and what it used",
            SlashCommand::Cd => "work in another folder",
            SlashCommand::Pwd => "show the folder SayCode works in",
            SlashCommand::Usage => "what your jobs used, by day and by agent",
            SlashCommand::DebugConfig => "show config layers and requirement sources for debugging",
            SlashCommand::Title => "choose what the window title shows",
            SlashCommand::Statusline => "choose what the bottom line shows",
            SlashCommand::Theme => "choose the colours of code",
            SlashCommand::Pets => "choose or hide the terminal pet",
            SlashCommand::Ps => "programs running in the background",
            SlashCommand::Stop => "stop the programs running in the background",
            SlashCommand::MemoryDrop => "DO NOT USE",
            SlashCommand::MemoryUpdate => "DO NOT USE",
            SlashCommand::Model => "choose what does the work: SayCode, or your own plan or key",
            SlashCommand::Presets => "use or save a prompt you write often",
            SlashCommand::Daybreak => "turn Daybreak on or off",
            SlashCommand::Ide => "use the file and the text open in your editor",
            SlashCommand::Plan => "plan first, change nothing yet",
            SlashCommand::Voice => "start or stop voice; use /voice settings to choose a voice",
            SlashCommand::Goal => "set or see the goal of a long job",
            SlashCommand::Agents => "all agents at work, on one screen",
            SlashCommand::MultiAgents => "look at the helpers of this chat",
            SlashCommand::Side | SlashCommand::Btw => {
                "ask something beside the job, without stopping it"
            }
            SlashCommand::Permissions => "choose what SayCode is allowed to do",
            SlashCommand::Keymap => "change the keyboard shortcuts",
            SlashCommand::Vim => "use Vim keys in the text box",
            SlashCommand::ElevateSandbox => "set up the full protection (needs an administrator)",
            SlashCommand::Experimental => "try features that are not finished",
            SlashCommand::AutoReview => "let a refused step run one time",
            SlashCommand::Memories => "choose what SayCode should remember",
            SlashCommand::Mcp => "connected tools (MCP); /mcp login <name> to sign in",
            SlashCommand::Apps => "manage apps",
            SlashCommand::Plugins => "look at plugins and add them",
            SlashCommand::Logout => "log out of SayCode",
            SlashCommand::Rewind => "take back the files SayCode changed in a turn",
            SlashCommand::Powered => "the same as /model",
            SlashCommand::Day => "a list of jobs that SayCode works through by itself",
            SlashCommand::Proof => "what was asked, changed and checked in the last job",
            SlashCommand::Jobs => "all jobs of this project, and /jobs new to start one",
            SlashCommand::Rollout => "print the rollout file path",
            SlashCommand::TestApproval => "test approval request",
        }
    }

    /// Command string without the leading '/'. Provided for compatibility with
    /// existing code that expects a method named `command()`.
    pub fn command(self) -> &'static str {
        self.into()
    }

    /// Whether this command supports inline args (for example `/review ...`).
    pub fn supports_inline_args(self) -> bool {
        matches!(
            self,
            SlashCommand::Review
                | SlashCommand::Model
                | SlashCommand::Permissions
                | SlashCommand::Title
                | SlashCommand::Statusline
                | SlashCommand::Rename
                | SlashCommand::New
                | SlashCommand::Clear
                | SlashCommand::Fork
                | SlashCommand::Plan
                | SlashCommand::Goal
                | SlashCommand::Voice
                | SlashCommand::Ide
                | SlashCommand::Keymap
                | SlashCommand::Mcp
                | SlashCommand::Export
                | SlashCommand::Raw
                | SlashCommand::Cd
                | SlashCommand::Pwd
                | SlashCommand::Usage
                | SlashCommand::Powered
                | SlashCommand::Day
                | SlashCommand::Proof
                | SlashCommand::Jobs
                | SlashCommand::Pets
                | SlashCommand::Side
                | SlashCommand::Btw
                | SlashCommand::Resume
                | SlashCommand::Rc
        )
    }

    /// Whether this command remains available inside an active side conversation.
    pub fn available_in_side_conversation(self) -> bool {
        matches!(
            self,
            SlashCommand::Copy
                | SlashCommand::Agents
                | SlashCommand::Export
                | SlashCommand::Raw
                | SlashCommand::Diff
                | SlashCommand::Mention
                | SlashCommand::Status
                | SlashCommand::Daemon
                | SlashCommand::Rc
                | SlashCommand::Warnings
                | SlashCommand::Pwd
                | SlashCommand::Usage
                | SlashCommand::Ide
                | SlashCommand::Rename
        )
    }

    /// Whether dispatch needs thread state to validate this command before consuming its draft.
    /// The composer must defer busy-state rejection and draft clearing for these commands.
    pub(crate) fn requires_dispatch_validation(self) -> bool {
        matches!(self, SlashCommand::Fork | SlashCommand::Review)
    }

    /// Commands that do not require a writable current thread. The server must still be connected.
    pub(crate) fn available_when_thread_unavailable(self) -> bool {
        matches!(
            self,
            SlashCommand::New
                | SlashCommand::Clear
                | SlashCommand::Resume
                | SlashCommand::Agents
                | SlashCommand::MultiAgents
                | SlashCommand::Quit
                | SlashCommand::Exit
                | SlashCommand::Status
                | SlashCommand::Rc
                | SlashCommand::Warnings
                | SlashCommand::DebugConfig
                | SlashCommand::Pwd
                | SlashCommand::Rollout
                | SlashCommand::Copy
                | SlashCommand::Raw
        )
    }

    /// Whether this command can be run while a task is in progress.
    pub fn available_during_task(self) -> bool {
        match self {
            SlashCommand::New
            | SlashCommand::Delete
            | SlashCommand::Fork
            | SlashCommand::Worktree
            | SlashCommand::Init
            | SlashCommand::Compact
            | SlashCommand::Recap
            | SlashCommand::Export
            | SlashCommand::Keymap
            | SlashCommand::Tui
            | SlashCommand::Vim
            | SlashCommand::ElevateSandbox
            | SlashCommand::Experimental
            | SlashCommand::Memories
            | SlashCommand::Import
            | SlashCommand::Review
            | SlashCommand::Plan
            | SlashCommand::Cd
            | SlashCommand::Clear
            | SlashCommand::Logout
            | SlashCommand::MemoryDrop
            | SlashCommand::MemoryUpdate
            | SlashCommand::Rewind => false,
            SlashCommand::Diff
            | SlashCommand::Archive
            | SlashCommand::Resume
            | SlashCommand::Model
            | SlashCommand::Presets
            | SlashCommand::Daybreak
            | SlashCommand::Permissions
            | SlashCommand::Copy
            | SlashCommand::Raw
            | SlashCommand::Rename
            | SlashCommand::Mention
            | SlashCommand::Skills
            | SlashCommand::Hooks
            | SlashCommand::Status
            | SlashCommand::Daemon
            | SlashCommand::Rc
            | SlashCommand::Warnings
            | SlashCommand::Pwd
            | SlashCommand::Usage
            | SlashCommand::Powered
            | SlashCommand::Day
            | SlashCommand::Proof
            | SlashCommand::Jobs
            | SlashCommand::DebugConfig
            | SlashCommand::Ps
            | SlashCommand::Stop
            | SlashCommand::App
            | SlashCommand::Goal
            | SlashCommand::Voice
            | SlashCommand::Mcp
            | SlashCommand::Apps
            | SlashCommand::Plugins
            | SlashCommand::Title
            | SlashCommand::Statusline
            | SlashCommand::AutoReview
            | SlashCommand::Feedback
            | SlashCommand::Ide
            | SlashCommand::Quit
            | SlashCommand::Exit
            | SlashCommand::Side
            | SlashCommand::Btw => true,
            SlashCommand::Rollout => true,
            SlashCommand::TestApproval => true,
            SlashCommand::Agents | SlashCommand::MultiAgents => true,
            SlashCommand::Config | SlashCommand::Theme | SlashCommand::Pets => false,
        }
    }

    fn is_visible(self) -> bool {
        match self {
            SlashCommand::Copy => !cfg!(target_os = "android"),
            // SayCode (PATCHES.md #15): these open upstream's app, write to upstream, or sign out of an account that
            // stays linked.
            SlashCommand::App | SlashCommand::Feedback | SlashCommand::Logout => false,
            SlashCommand::Voice => true,
            SlashCommand::Rollout | SlashCommand::TestApproval => cfg!(debug_assertions),
            _ => true,
        }
    }
}

/// Return all built-in commands in a Vec paired with their command string.
pub fn built_in_slash_commands() -> Vec<(&'static str, SlashCommand)> {
    SlashCommand::iter()
        .filter(|command| command.is_visible())
        .map(|c| (c.command(), c))
        .collect()
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use std::str::FromStr;

    use super::SlashCommand;

    #[test]
    fn stop_command_is_canonical_name() {
        assert_eq!(SlashCommand::Stop.command(), "stop");
    }

    #[test]
    fn clean_alias_parses_to_stop_command() {
        assert_eq!(SlashCommand::from_str("clean"), Ok(SlashCommand::Stop));
    }

    #[test]
    fn pet_alias_parses_to_pets_command() {
        assert_eq!(SlashCommand::Pets.command(), "pets");
        assert_eq!(SlashCommand::from_str("pet"), Ok(SlashCommand::Pets));
    }

    #[test]
    fn certain_commands_are_available_during_task() {
        assert!(SlashCommand::Goal.available_during_task());
        assert!(SlashCommand::Ide.available_during_task());
        assert!(SlashCommand::Title.available_during_task());
        assert!(SlashCommand::Statusline.available_during_task());
        assert!(SlashCommand::Raw.available_during_task());
        assert!(SlashCommand::Raw.available_in_side_conversation());
        assert!(SlashCommand::Raw.supports_inline_args());
        assert!(SlashCommand::App.available_during_task());
    }

    #[test]
    fn auto_review_command_is_approve() {
        assert_eq!(SlashCommand::AutoReview.command(), "approve");
        assert_eq!(
            SlashCommand::from_str("approve"),
            Ok(SlashCommand::AutoReview)
        );
    }
}
