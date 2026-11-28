// ── Config file I/O ──────────────────────────────────────────

use color_eyre::{Result, eyre::Context};

use super::{Config, config_dir, config_file_path};
use crate::agent::ReasoningEffort;

/// Serialize the config to a TOML string (no disk write; reused by save_config and unit tests)
pub(super) fn config_to_toml(config: &Config) -> Result<String> {
    let mut providers_toml = toml::map::Map::new();
    for (pid, entry) in &config.providers {
        let mut table = toml::map::Map::new();
        table.insert("api_key".into(), toml::Value::String(entry.api_key.clone()));
        if let Some(ref url) = entry.base_url {
            table.insert("base_url".into(), toml::Value::String(url.clone()));
        }
        if !entry.models.is_empty() {
            let mut models_table = toml::map::Map::new();
            for (mid, custom) in &entry.models {
                let mut m = toml::map::Map::new();
                m.insert(
                    "max_tokens".into(),
                    toml::Value::Integer(custom.max_tokens as i64),
                );
                m.insert(
                    "context_window".into(),
                    toml::Value::Integer(custom.context_window as i64),
                );
                if let Some(vision) = custom.supports_vision {
                    m.insert("supports_vision".into(), toml::Value::Boolean(vision));
                }
                models_table.insert(mid.clone(), toml::Value::Table(m));
            }
            table.insert("models".into(), toml::Value::Table(models_table));
        }
        providers_toml.insert(pid.clone(), toml::Value::Table(table));
    }

    let mut root = toml::map::Map::new();
    root.insert(
        "main_model".into(),
        toml::Value::String(config.main_model.clone()),
    );
    root.insert("providers".into(), toml::Value::Table(providers_toml));
    root.insert(
        "compact_threshold".into(),
        toml::Value::Float(config.compact_threshold as f64),
    );
    root.insert(
        "compact_keep_tokens".into(),
        toml::Value::Integer(config.compact_keep_tokens as i64),
    );

    // Reasoning effort: omitted when equal to the default, keeping the config file minimal
    if config.reasoning_effort != ReasoningEffort::default() {
        root.insert(
            "reasoning_effort".into(),
            toml::Value::String(config.reasoning_effort.as_str().to_string()),
        );
    }

    // Retry policy: omitted when equal to the default, keeping the config file minimal
    if !config.retry.is_default() {
        let mut retry_table = toml::map::Map::new();
        retry_table.insert(
            "max_retries".into(),
            toml::Value::Integer(config.retry.max_retries as i64),
        );
        retry_table.insert(
            "initial_delay_ms".into(),
            toml::Value::Integer(config.retry.initial_delay_ms as i64),
        );
        retry_table.insert(
            "max_delay_ms".into(),
            toml::Value::Integer(config.retry.max_delay_ms as i64),
        );
        retry_table.insert(
            "multiplier".into(),
            toml::Value::Float(config.retry.multiplier),
        );
        root.insert("retry".into(), toml::Value::Table(retry_table));
    }

    // Session guardrails: omitted when equal to the default, keeping the config file minimal
    if !config.session.is_default() {
        let mut session_table = toml::map::Map::new();
        session_table.insert(
            "max_concurrent_runs".into(),
            toml::Value::Integer(config.session.max_concurrent_runs as i64),
        );
        root.insert("session".into(), toml::Value::Table(session_table));
    }

    // Permission settings
    let mut perm_table = toml::map::Map::new();
    if !config.permission.mode.is_empty() {
        perm_table.insert(
            "mode".into(),
            toml::Value::String(config.permission.mode.clone()),
        );
    }
    for (key, table) in [
        ("shell", &config.permission.shell),
        ("read", &config.permission.read),
        ("edit", &config.permission.edit),
        ("write", &config.permission.write),
        ("mcp", &config.permission.mcp),
        ("external_directory", &config.permission.external_directory),
    ] {
        if !table.is_empty() {
            let mut t = toml::map::Map::new();
            for (k, v) in table {
                t.insert(k.clone(), toml::Value::String(v.clone()));
            }
            perm_table.insert(key.into(), toml::Value::Table(t));
        }
    }
    if !perm_table.is_empty() {
        root.insert("permission".into(), toml::Value::Table(perm_table));
    }

    toml::to_string_pretty(&toml::Value::Table(root)).wrap_err("无法序列化配置")
}

pub fn save_config(config: &Config) -> Result<()> {
    let dir = config_dir()?;
    if !dir.exists() {
        std::fs::create_dir_all(&dir)
            .wrap_err_with(|| format!("无法创建配置目录: {}", dir.display()))?;
    }

    let toml_str = config_to_toml(config)?;
    let path = config_file_path()?;
    // Atomic write: write to a temp file first, then rename
    let tmp_path = path.with_extension("toml.tmp");
    std::fs::write(&tmp_path, &toml_str)
        .wrap_err_with(|| format!("无法写入配置文件: {}", path.display()))?;
    std::fs::rename(&tmp_path, &path)
        .wrap_err_with(|| format!("无法重命名配置文件: {}", path.display()))?;

    Ok(())
}
