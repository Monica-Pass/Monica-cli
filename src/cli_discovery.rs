//! Build documentation from the parser used to execute commands. The JSON form
//! is locale-independent and contains public parameter metadata only.
use clap::{Command, CommandFactory};
use monica_pass_cli::error::{GatewayError, Result};
use monica_pass_cli::i18n::Language;
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::cli_input::{MAX_SECRET_BYTES, required_fields};
use crate::cli_output::Output;

pub fn run(topic: &[String], summary: bool, language: Language, output: Output) -> Result<()> {
    let mut command = Cli::command();
    command.build();
    command =
        crate::cli_language::localize(command, if output.json { Language::En } else { language });
    let mut path = Vec::new();
    for name in topic {
        let child = command
            .get_subcommands()
            .filter(|child| discoverable(child, &path))
            .find(|child| {
                child.get_name() == name || child.get_all_aliases().any(|alias| alias == name)
            })
            .cloned()
            .ok_or(GatewayError::InvalidRequest)?;
        command = child;
        path.push(command.get_name().to_owned());
    }
    if summary {
        let mut entries = Vec::new();
        summarize(&command, &path, &mut entries);
        let human = entries
            .iter()
            .map(|entry| {
                format!(
                    "{}  {}",
                    entry["path"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(" "),
                    entry["summary"].as_str().unwrap_or_default()
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        output.result_text("commands", json!({"schema_version":1,"format":"summary","commands":entries,"detail":"monica commands <COMMAND> --json","discovery_grants_authority":false}), Some(human))
    } else if output.json {
        let data = describe(&command, &path);
        output.result("commands", data, None)
    } else {
        command
            .print_long_help()
            .map_err(|_| GatewayError::StateUnavailable)?;
        println!();
        Ok(())
    }
}

pub(crate) fn describe(command: &Command, path: &[String]) -> Value {
    let name = path.join(" ");
    let arguments: Vec<_> = command.get_arguments().filter(|arg| !arg.is_hide_set()).map(|arg| {
        let possibles: Vec<_> = arg.get_possible_values().into_iter()
            .filter(|value| !value.is_hide_set()).collect();
        let values: Vec<_> = possibles.iter().map(|value| value.get_name().to_owned()).collect();
        // Clap matches a choice against the name *and* its aliases, and only
        // ignores case when `ignore_case` is set. That is why `language zh-cn`
        // is accepted while `--provider GITHUB` is not; neither fact is
        // visible from the list of canonical names alone.
        let aliases: Vec<_> = possibles.iter()
            .flat_map(|value| value.get_name_and_aliases().skip(1).map(str::to_owned))
            .collect();
        let defaults: Vec<_> = arg.get_default_values().iter()
            .map(|value| value.to_string_lossy().into_owned()).collect();
        json!({
            "id": arg.get_id().as_str(),
            "role": crate::cli_contract::argument_role(&name, arg),
            "long": arg.get_long(),
            "short": arg.get_short().map(|short| short.to_string()),
            "aliases": arg.get_visible_aliases().unwrap_or_default(),
            "positional": arg.is_positional(),
            "required": arg.is_required_set(),
            "global": arg.is_global_set(),
            "takes_value": arg.get_action().takes_values(),
            "repeatable": matches!(arg.get_action(), clap::ArgAction::Append | clap::ArgAction::Count),
            "value_names": arg.get_value_names().unwrap_or_default().iter().map(|name| name.as_str()).collect::<Vec<_>>(),
            "choices": values,
            "choice_details": possibles.iter().map(|value| json!({
                "name": value.get_name(),
                "help": value.get_help().map(ToString::to_string),
            })).collect::<Vec<_>>(),
            "choice_aliases": aliases,
            "ignore_case": arg.is_ignore_case_set(),
            "defaults": defaults,
            "help": arg.get_help().map(ToString::to_string),
            "conflicts_with": command.get_arg_conflicts_with(arg).iter().map(|other| other.get_id().as_str()).collect::<Vec<_>>(),
        })
    }).collect();
    let groups: Vec<_> = command
        .get_groups()
        .filter(|group| group.is_required_set())
        .map(|group| {
            // `multiple` decides whether a command may take several of the group at
            // once (`keys edit --title --note`) or exactly one (`check name | --client`),
            // which is not visible from the arguments themselves.
            let mut group = group.clone();
            json!({
                "required_one_of": group.get_args().map(|id| id.as_str()).collect::<Vec<_>>(),
                "multiple": group.is_multiple(),
            })
        })
        .collect();
    let children: Vec<_> = command
        .get_subcommands()
        .filter(|child| child.get_name() != "help" && discoverable(child, path))
        .map(|child| {
            let mut path = path.to_vec();
            path.push(child.get_name().to_owned());
            describe(child, &path)
        })
        .collect();
    let secret_fields: Vec<_> = required_fields(&name)
        .iter()
        .map(|field| field.name())
        .collect();
    json!({
        "schema_version": 1,
        "name": command.get_name(),
        "execution_command": crate::cli_contract::execution_name(&name),
        "semantics": crate::cli_contract::describe(&name),
        "path": path,
        "aliases": command.get_visible_aliases().collect::<Vec<_>>(),
        "summary": command.get_about().map(ToString::to_string),
        "arguments": arguments,
        "argument_groups": groups,
        "secret_input": {"transport": "stdin_json", "flag": "--secrets-stdin", "required": secret_fields, "max_bytes": MAX_SECRET_BYTES,
            "key_file": {"flag":"--key-file", "argument":"public_file_path", "required_when":"vault_requires_combined_password_and_key_file", "max_bytes":monica_pass_cli::credentials::MAX_KEY_FILE_BYTES, "persisted":false}},
        "json_supported": !matches!(name.as_str(), "mcp" | "desktop mcp" | "tui"),
        "long_running": matches!(name.as_str(), "serve" | "mcp" | "desktop mcp" | "tui"),
        "subcommand_required": command.is_subcommand_required_set(),
        "commands": children,
    })
}

fn summarize(command: &Command, path: &[String], entries: &mut Vec<Value>) {
    let name = path.join(" ");
    if !path.is_empty() {
        let semantics = crate::cli_contract::describe(&name).unwrap_or(Value::Null);
        entries.push(json!({
            "path":path,
            "aliases":command.get_visible_aliases().collect::<Vec<_>>(),
            "summary":command.get_about().map(ToString::to_string),
            "target":semantics["target"],
            "trust_boundary":semantics["trust_boundary"],
            "secret_fields":required_fields(&name).iter().map(|field| field.name()).collect::<Vec<_>>(),
            "subcommand_required":command.is_subcommand_required_set(),
        }));
    }
    for child in command
        .get_subcommands()
        .filter(|child| child.get_name() != "help" && discoverable(child, path))
    {
        let mut child_path = path.to_vec();
        child_path.push(child.get_name().to_owned());
        summarize(child, &child_path, entries);
    }
}

/// Key management is intentionally hidden from the ordinary top-level help because it is a
/// human-only surface, but its public metadata is still needed by trusted local executors.
/// Private key export remains outside the AI discovery contract.
fn discoverable(command: &Command, parent_path: &[String]) -> bool {
    if command.get_name() == "export" && parent_path.last().is_some_and(|name| name == "keys") {
        return false;
    }
    !command.is_hide_set() || (parent_path.is_empty() && command.get_name() == "keys")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_discovered_command_has_semantics_and_summary_stays_small() {
        let mut root = Cli::command();
        root.build();
        let full = describe(&root, &[]);
        fn check(node: &Value) {
            let semantics = &node["semantics"];
            assert!(semantics.is_object(), "missing semantics: {}", node["path"]);
            assert_eq!(semantics["discovery_grants_authority"], false);
            assert_eq!(semantics["mcp_tool"], false);
            assert!(semantics["prerequisites"].is_array());
            assert!(semantics["effects"].is_array());
            assert!(semantics["retry"].is_string());
            let name = node["path"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" ");
            let fields: Vec<_> = required_fields(crate::cli_contract::execution_name(&name))
                .iter()
                .map(|f| f.name())
                .collect();
            assert_eq!(node["secret_input"]["required"], json!(fields));
            for child in node["commands"].as_array().unwrap() {
                check(child);
            }
        }
        check(&full);
        let mut summary = Vec::new();
        summarize(&root, &[], &mut summary);
        assert!(
            serde_json::to_vec(&summary).unwrap().len() * 4
                < serde_json::to_vec(&full).unwrap().len()
        );
        assert!(
            !summary
                .iter()
                .any(|entry| entry["path"] == json!(["keys", "export"]))
        );
        let settings = full["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == "mcp-config")
            .unwrap();
        assert_eq!(settings["execution_command"], "settings");
        assert!(
            settings["semantics"]["effects"]
                .as_array()
                .unwrap()
                .contains(&json!({"when":"--install", "effect":"merge_client_config"}))
        );
    }
}
