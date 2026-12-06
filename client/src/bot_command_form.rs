//! The bot command form (`bot_commands::CommandView`): which fields show for the
//! choices so far, and what the form holds turned into the arguments the server checks.

use std::collections::HashMap;

use crate::protocol::{
    ArgValue, BotCommand, ChannelKind, CommandArg, CommandOption, Id, OptionKind, option_shown,
};
use crate::state::AppState;

/// Enough to find someone by typing; the rest are a narrower search away.
pub(crate) const PICKER_ROWS: usize = 50;

fn arg_of(
    opt: &CommandOption,
    values: &HashMap<String, String>,
    picked: &HashMap<String, Vec<String>>,
) -> Result<Option<ArgValue>, String> {
    let raw = values.get(&opt.id).map(|v| v.trim()).unwrap_or("");
    Ok(match &opt.kind {
        OptionKind::Text { .. } if !raw.is_empty() => Some(ArgValue::Text(raw.to_string())),
        OptionKind::Integer { .. } if !raw.is_empty() => {
            Some(ArgValue::Integer(raw.parse().map_err(|_| {
                format!("{} must be a whole number", opt.label)
            })?))
        }
        OptionKind::Choice { .. } if !raw.is_empty() => Some(ArgValue::Choice(raw.to_string())),
        OptionKind::Members { .. } => picked
            .get(&opt.id)
            .filter(|keys| !keys.is_empty())
            .map(|keys| ArgValue::Members(keys.clone())),
        _ => None,
    })
}

/// What the form holds, turned into what the server accepts. Runs the same
/// check the server does, so a mistake is named here instead of in a toast.
/// A field the current choices hide is left out even if it was filled in.
pub(crate) fn build_args(
    cmd: &BotCommand,
    values: &HashMap<String, String>,
    picked: &HashMap<String, Vec<String>>,
) -> Result<Vec<CommandArg>, String> {
    let mut args = Vec::new();
    for opt in &cmd.options {
        if !option_shown(opt, &args) {
            continue;
        }
        if let Some(value) = arg_of(opt, values, picked)? {
            args.push(CommandArg {
                id: opt.id.clone(),
                value,
            });
        }
    }
    crate::protocol::check_args(cmd, args)
}

/// The fields to draw, in order, for the choices made so far.
pub(crate) fn shown_options<'a>(
    cmd: &'a BotCommand,
    values: &HashMap<String, String>,
) -> Vec<&'a CommandOption> {
    let mut choices = Vec::new();
    let mut shown = Vec::new();
    for opt in &cmd.options {
        if !option_shown(opt, &choices) {
            continue;
        }
        if let (OptionKind::Choice { .. }, Some(v)) = (&opt.kind, values.get(&opt.id))
            && !v.is_empty()
        {
            choices.push(CommandArg {
                id: opt.id.clone(),
                value: ArgValue::Choice(v.clone()),
            });
        }
        shown.push(opt);
    }
    shown
}

pub(crate) fn first_choices(cmd: &BotCommand) -> HashMap<String, String> {
    cmd.options
        .iter()
        .filter(|o| o.required)
        .filter_map(|o| match &o.kind {
            OptionKind::Choice { choices } => {
                choices.first().map(|c| (o.id.clone(), c.value.clone()))
            }
            _ => None,
        })
        .collect()
}

#[derive(Clone, PartialEq)]
pub(crate) struct Person {
    pub(crate) pubkey: String,
    pub(crate) name: String,
    pub(crate) npub: String,
    /// Online people are offered as one-press picks under a members field.
    pub(crate) online: bool,
}

/// A name anywhere in it, or the start of a key in either spelling.
pub(crate) fn person_matches(p: &Person, needle: &str) -> bool {
    let needle = needle.trim().to_lowercase();
    needle.is_empty()
        || p.name.to_lowercase().contains(&needle)
        || p.pubkey.starts_with(&needle)
        || p.npub.starts_with(&needle)
}

pub(crate) fn selected_text_channel(s: &AppState, guild_id: Id) -> Option<(Id, String)> {
    s.selected_channel
        .and_then(|id| {
            s.channels
                .iter()
                .find(|c| c.id == id && c.guild_id == guild_id && c.kind == ChannelKind::Text)
        })
        .map(|c| (c.id, c.name.clone()))
}

/// Whether `bot` is a bot member of the guild and online; `None` when it is not one.
pub(crate) fn bot_online(s: &AppState, guild_id: Id, bot: &str) -> Option<bool> {
    s.members
        .iter()
        .find(|m| m.guild_id == guild_id && m.user.pubkey == bot && m.bot)
        .map(|m| m.online)
}

pub(crate) fn online(s: &AppState, guild_id: Id, bot: &str) -> bool {
    s.members
        .iter()
        .any(|m| m.guild_id == guild_id && m.user.pubkey == bot && m.bot && m.online)
}

/// Hidden where the viewer lacks a command's permission; the server refuses it regardless (trap 5).
pub(crate) fn visible_commands(s: &AppState, guild_id: Id, bot: &str) -> Vec<BotCommand> {
    s.bot_commands
        .get(bot)
        .map(|list| {
            list.iter()
                .filter(|c| c.permission.is_none_or(|p| s.can(guild_id, p)))
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn command(s: &AppState, guild_id: Id, bot: &str, command: &str) -> Option<BotCommand> {
    s.bot_commands
        .get(bot)
        .and_then(|list| list.iter().find(|c| c.id == command).cloned())
        .filter(|c| c.permission.is_none_or(|p| s.can(guild_id, p)))
}

/// Who a members field may name: the guild's people, never its bots.
pub(crate) fn people(s: &AppState, guild_id: Id) -> Vec<Person> {
    s.members_of(guild_id)
        .into_iter()
        .filter(|m| !m.bot)
        .map(|m| Person {
            pubkey: m.user.pubkey.clone(),
            name: s.display_name(&m.user.pubkey),
            npub: crate::identity::npub_of(&m.user.pubkey),
            online: m.online,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::CommandOption;

    fn cmd() -> BotCommand {
        BotCommand::new("lechear", "Lechear")
            .option(CommandOption::choice(
                "game",
                "Juego",
                &[("smash", "Smash")],
            ))
            .option(CommandOption::integer("kills", "Kills", 0, 30).optional())
    }

    #[test]
    fn a_form_becomes_the_args_the_server_checks() {
        let mut values = first_choices(&cmd());
        values.insert("kills".into(), " 12 ".into());
        let args = build_args(&cmd(), &values, &HashMap::new()).unwrap();
        assert_eq!(args[0].value, ArgValue::Choice("smash".into()));
        assert_eq!(args[1].value, ArgValue::Integer(12));
    }

    #[test]
    fn a_bad_number_is_named_before_it_is_sent() {
        let mut values = first_choices(&cmd());
        values.insert("kills".into(), "doce".into());
        let err = build_args(&cmd(), &values, &HashMap::new()).unwrap_err();
        assert!(err.contains("Kills"), "{err}");
        values.insert("kills".into(), "99".into());
        assert!(build_args(&cmd(), &values, &HashMap::new()).is_err());
    }

    fn per_game() -> BotCommand {
        BotCommand::new("lechear", "Lechear")
            .option(CommandOption::choice(
                "game",
                "Juego",
                &[("smash", "Smash"), ("cod", "CoD")],
            ))
            .option(
                CommandOption::integer("players", "Jugadores", 1, 8).shown_when("game", &["smash"]),
            )
            .option(
                CommandOption::integer("kills", "Kills", 1, 30)
                    .optional()
                    .shown_when("game", &["cod"]),
            )
    }

    #[test]
    fn the_fields_follow_the_choice() {
        let cmd = per_game();
        let mut values = first_choices(&cmd);
        let ids = |v: &HashMap<String, String>| -> Vec<String> {
            shown_options(&cmd, v)
                .iter()
                .map(|o| o.id.clone())
                .collect()
        };
        assert_eq!(ids(&values), ["game", "players"]);
        values.insert("game".into(), "cod".into());
        assert_eq!(ids(&values), ["game", "kills"]);
    }

    #[test]
    fn a_field_filled_in_and_then_hidden_is_not_sent() {
        let cmd = per_game();
        let mut values = first_choices(&cmd);
        values.insert("players".into(), "4".into());
        values.insert("game".into(), "cod".into());
        let args = build_args(&cmd, &values, &HashMap::new()).unwrap();
        assert_eq!(args.len(), 1, "only the game: players belongs to smash");
    }

    #[test]
    fn a_person_is_found_by_name_or_either_spelling_of_their_key() {
        let p = Person {
            pubkey: "ab12".repeat(16),
            name: "Pepe Argento".into(),
            npub: "npub1xyz".into(),
            online: true,
        };
        for needle in ["", "pepe", " ARGENTO ", "ab12ab", "npub1x"] {
            assert!(person_matches(&p, needle), "{needle:?}");
        }
        for needle in ["moni", "12ab", "xyz"] {
            assert!(!person_matches(&p, needle), "{needle:?}");
        }
    }

    #[test]
    fn an_empty_optional_field_is_left_out() {
        let args = build_args(&cmd(), &first_choices(&cmd()), &HashMap::new()).unwrap();
        assert_eq!(args.len(), 1);
    }
}
