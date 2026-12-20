use std::env::consts::{ARCH, OS};

// Environment signals from @vercel/detect-agent. Never forward raw values.
fn detect_agent(get: &impl Fn(&str) -> Option<String>) -> Option<&'static str> {
    if get("DO_NOT_TRACK").as_deref() == Some("1")
        || get("OXARCHIVE_NO_AGENT_DETECT").as_deref() == Some("1")
    {
        return None;
    }
    if let Some(name) = get("AI_AGENT").filter(|s| !s.trim().is_empty()) {
        return Some(match name.trim().to_ascii_lowercase().as_str() {
            "claude" | "claude-code" => "claude-code",
            "cursor" | "cursor-cli" => "cursor",
            "codex" => "codex",
            "gemini" | "gemini-cli" => "gemini-cli",
            "opencode" => "opencode",
            "augment" | "augment-cli" => "augment",
            "replit" => "replit",
            "devin" => "devin",
            "windsurf" => "windsurf",
            "copilot" | "github-copilot" | "github-copilot-cli" => "copilot",
            _ => "other",
        });
    }
    let set = |key: &str| get(key).is_some_and(|v| !v.is_empty());
    if set("CURSOR_TRACE_ID")
        || set("CURSOR_AGENT")
        || get("CURSOR_EXTENSION_HOST_ROLE").as_deref() == Some("agent-exec")
    {
        Some("cursor")
    } else if set("GEMINI_CLI") {
        Some("gemini-cli")
    } else if set("CODEX_SANDBOX") || set("CODEX_CI") || set("CODEX_THREAD_ID") {
        Some("codex")
    } else if set("AUGMENT_AGENT") {
        Some("augment")
    } else if get("OPENCODE").as_deref() == Some("1") || set("OPENCODE_CLIENT") {
        Some("opencode")
    } else if (set("CLAUDECODE") || set("CLAUDE_CODE")) && !set("CLAUDE_CODE_IS_COWORK") {
        Some("claude-code")
    } else if set("COPILOT_CLI") || set("COPILOT_AGENT_SESSION_ID") {
        Some("copilot")
    } else {
        None
    }
}

pub(crate) fn build(integration: Option<String>, get: impl Fn(&str) -> Option<String>) -> String {
    let mut ua = format!(
        "0xarchive-sdk-rust/{} (rust/{}; {OS}/{ARCH})",
        env!("CARGO_PKG_VERSION"),
        env!("OXARCHIVE_RUSTC_VERSION"),
    );
    if let Some(agent) = detect_agent(&get) {
        ua.push_str(" agent/");
        ua.push_str(agent);
    }
    if let Some(value) = integration.or_else(|| get("OXARCHIVE_INTEGRATION")) {
        let tag: String = value
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || "._-".contains(*c))
            .take(40)
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if !tag.is_empty() {
            ua.push_str(" integration/");
            ua.push_str(&tag);
        }
    }
    ua
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_agent_grammar_and_fixed_ids() {
        let base = format!(
            "0xarchive-sdk-rust/{} (rust/{}; {OS}/{ARCH})",
            env!("CARGO_PKG_VERSION"),
            env!("OXARCHIVE_RUSTC_VERSION"),
        );
        assert_eq!(build(Some(" !/".into()), |_| None), base);
        assert_eq!(build(None, |k| (k == "REPL_ID").then(|| "x".into())), base);
        for (key, value, id) in [
            ("AI_AGENT", "replit", "replit"),
            ("AI_AGENT", " github-copilot-cli ", "copilot"),
            ("AI_AGENT", "private/secret", "other"),
            ("CLAUDECODE", "1", "claude-code"),
            ("CURSOR_TRACE_ID", "private", "cursor"),
            ("CODEX_THREAD_ID", "private", "codex"),
        ] {
            let ua = build(Some("My._-App /\r\n!".into()), |k| match k {
                "OXARCHIVE_INTEGRATION" => Some("env".into()),
                _ if k == key => Some(value.into()),
                _ => None,
            });
            assert_eq!(ua, format!("{base} agent/{id} integration/my._-app"));
            println!("{ua}");
        }
    }

    #[test]
    fn user_agent_opt_out_keeps_bounded_integration() {
        for flag in ["DO_NOT_TRACK", "OXARCHIVE_NO_AGENT_DETECT"] {
            let ua = build(None, |k| match k {
                "OXARCHIVE_INTEGRATION" => Some("A".repeat(45)),
                "AI_AGENT" => Some("codex".into()),
                _ if k == flag => Some("1".into()),
                _ => None,
            });
            assert!(ua.ends_with(&format!(") integration/{}", "a".repeat(40))));
        }
    }
}
