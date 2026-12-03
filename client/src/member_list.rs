//! What the member list decides, apart from drawing it: who may do what to whom,
//! who is in a call here, and how the online are grouped.

use crate::protocol::{Id, LevelTier, Leveling, Member, Permission, VoiceState};
use crate::state::AppState;

pub(crate) fn member_menu_permissions(
    state: &AppState,
    member: &Member,
) -> (bool, bool, bool, bool) {
    if member.bot {
        return (false, false, false, false);
    }
    let gid = member.guild_id;
    let protected = state
        .self_user
        .as_ref()
        .is_some_and(|u| u.pubkey == member.user.pubkey)
        || state
            .guilds
            .iter()
            .any(|g| g.id == gid && g.owner_pubkey == member.user.pubkey);
    (
        !protected && state.can(gid, Permission::KickMembers),
        !protected && state.can(gid, Permission::BanMembers),
        state.can(gid, Permission::ManageRoles) && (!protected || state.is_owner(gid)),
        !protected && state.can(gid, Permission::DisconnectMembers),
    )
}

/// Owners only, by choice: `ManageXp` on a role still lets the server accept it.
pub(crate) fn can_adjust_xp(state: &AppState, member: &Member) -> bool {
    !member.bot && state.is_owner(member.guild_id)
}

pub(crate) fn voice_here<'a>(
    voice_states: &'a [VoiceState],
    guild: Id,
    pubkey: &str,
) -> Option<&'a VoiceState> {
    voice_states
        .iter()
        .find(|v| v.guild_id == guild && v.user_pubkey == pubkey && v.channel_id.is_some())
}

/// A role's id and name, and the online members listed under it.
pub(crate) type RoleRun = (Option<(Id, String)>, Vec<Member>);

/// Consecutive runs of the same top role, so `members` must already be in
/// role order. `None` is the run of members holding no role.
pub(crate) fn group_by_top_role(
    members: Vec<Member>,
    top: impl Fn(&Member) -> Option<(Id, String)>,
) -> Vec<RoleRun> {
    let mut groups: Vec<RoleRun> = Vec::new();
    for m in members {
        let role = top(&m);
        match groups.last_mut() {
            Some((last, run)) if last.as_ref().map(|r| r.0) == role.as_ref().map(|r| r.0) => {
                run.push(m)
            }
            _ => groups.push((role, vec![m])),
        }
    }
    groups
}

/// Consecutive runs of the same rank, so `members` must already be in rank
/// order. `None` is the run below the first rank.
pub(crate) fn group_by_rank(
    members: Vec<Member>,
    rules: &Leveling,
) -> Vec<(Option<LevelTier>, Vec<Member>)> {
    let mut groups: Vec<(Option<LevelTier>, Vec<Member>)> = Vec::new();
    for m in members {
        let tier = rules.tier_at(m.xp).cloned();
        match groups.last_mut() {
            Some((last, run)) if last.as_ref().map(|t| t.xp) == tier.as_ref().map(|t| t.xp) => {
                run.push(m)
            }
            _ => groups.push((tier, vec![m])),
        }
    }
    groups
}

/// "Playing Factorio" — the one line a member row has space for.
pub fn activity_line(a: &crate::protocol::Activity) -> String {
    format!("{} {}", crate::i18n::label(a.kind.verb()), a.name)
}

/// The line under a member's name: an activity, which is drawn in accent, else a custom status.
pub(crate) fn subtitle(s: &AppState, pubkey: &str) -> Option<(String, bool)> {
    if let Some(a) = s.activities.get(pubkey) {
        return Some((activity_line(a), true));
    }
    s.profiles
        .get(pubkey)
        .and_then(|p| p.custom_status.clone())
        .map(|status| (status, false))
}

/// `Lv{n}` beside a name: Lv1 is where everyone starts, so it is drawn only when it
/// separates someone, and a ranked member wears the rank instead.
pub(crate) fn level_badge(rules: &Leveling, xp: u64) -> Option<u32> {
    let ranked = rules.tier_at(xp).is_some();
    let lv = crate::protocol::level_progress(xp).0;
    (rules.enabled && !ranked && (!rules.tiers.is_empty() || lv > 1)).then_some(lv)
}

/// The owner's crown, unless they hide it, and the operator's mark.
pub(crate) fn crown_and_operator(s: &AppState, member: &Member) -> (bool, bool) {
    let pk = &member.user.pubkey;
    let profile = s.profile_of(pk);
    let owner = s
        .guilds
        .iter()
        .any(|g| g.id == member.guild_id && &g.owner_pubkey == pk);
    (
        owner && !profile.is_some_and(|p| p.hide_guild_owner),
        profile.is_some_and(|p| p.operator),
    )
}

/// What a profile card shows of someone. The guild's part is the selected guild's,
/// and absent where the card is embedded beside a DM.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CardFacts {
    pub pubkey: String,
    pub name: String,
    pub bio: Option<String>,
    pub status: String,
    pub custom_status: Option<String>,
    pub global: Option<crate::nostr::xp::GlobalXp>,
    pub is_self: bool,
    pub is_contact: bool,
    pub progress: crate::leveling::Progress,
    pub roles: Vec<crate::protocol::Role>,
}

pub(crate) fn card_facts(s: &AppState, pubkey: String, embedded: bool) -> CardFacts {
    let name = s.display_name(&pubkey);
    let bio = s.bio_of(&pubkey).map(str::to_owned);
    let status = s.presence_of(&pubkey).to_string();
    let custom_status = s
        .profile_of(&pubkey)
        .and_then(|p| p.custom_status.clone())
        .filter(|s| !s.trim().is_empty());
    let global = s.global_xp_of(&pubkey).filter(|g| g.xp > 0);
    let is_self = s
        .self_user
        .as_ref()
        .map(|u| u.pubkey == pubkey)
        .unwrap_or(false);
    let is_contact = s.contacts.contains(&pubkey);
    let guild = s.selected_guild.filter(|_| !embedded);
    let member = guild.and_then(|gid| {
        s.members
            .iter()
            .find(|m| m.guild_id == gid && m.user.pubkey == pubkey)
    });
    let xp = member.map(|m| m.xp).unwrap_or(0);
    let rules = guild.map(|gid| s.leveling_of(gid)).unwrap_or_default();
    let progress = crate::leveling::progress(&rules, xp);
    let roles = guild
        .map(|gid| {
            let assigned = member.map(|m| m.roles.clone()).unwrap_or_default();
            let mut held: Vec<_> = s
                .roles_of(gid)
                .iter()
                .filter(|r| assigned.contains(&r.id))
                .cloned()
                .collect();
            held.sort_by_key(|r| r.position);
            held
        })
        .unwrap_or_default();
    CardFacts {
        pubkey,
        name,
        bio,
        status,
        custom_status,
        global,
        is_self,
        is_contact,
        progress,
        roles,
    }
}

/// What a run of online members is listed under.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Run {
    Rank(LevelTier),
    Role(Id, String),
    Online,
}

/// The online members' runs, as the guild's `member_sort` groups them; `online`
/// must already be in `members_of` order.
pub(crate) fn online_runs(
    online: Vec<Member>,
    rules: &Leveling,
    by_role: bool,
    by_rank: bool,
    top: impl Fn(&Member) -> Option<(Id, String)>,
) -> Vec<(Run, Vec<Member>)> {
    if by_rank {
        group_by_rank(online, rules)
            .into_iter()
            .map(|(tier, run)| (tier.map_or(Run::Online, Run::Rank), run))
            .collect()
    } else if by_role {
        group_by_top_role(online, top)
            .into_iter()
            .map(|(role, run)| {
                (
                    role.map_or(Run::Online, |(id, name)| Run::Role(id, name)),
                    run,
                )
            })
            .collect()
    } else if online.is_empty() {
        Vec::new()
    } else {
        vec![(Run::Online, online)]
    }
}

/// The whole list, online runs then everyone offline, as the member panel draws it.
pub(crate) fn sections(s: &AppState, gid: Id) -> (Vec<(Run, Vec<Member>)>, Vec<Member>) {
    let members: Vec<Member> = s.members_of(gid).into_iter().cloned().collect();
    let rules = s.leveling_of(gid);
    let by_role = rules.member_sort == crate::protocol::MemberSort::Role;
    let by_rank = rules.member_sort == crate::protocol::MemberSort::Rank && rules.enabled;
    let (online, offline): (Vec<Member>, Vec<Member>) = members.into_iter().partition(|m| m.online);
    let runs = online_runs(online, &rules, by_role, by_rank, |m| {
        by_role
            .then(|| s.top_role(gid, m).map(|r| (r.id, r.name.clone())))
            .flatten()
    });
    (runs, offline)
}

/// The picture `Avatar` draws: the account's own before any server's when it is
/// `account`'s row, else what this guild or profile says. A `media:` sentinel or a data URL.
pub(crate) fn picture_address<'a>(
    s: &'a AppState,
    pubkey: &str,
    banner: bool,
    account: bool,
) -> Option<&'a str> {
    let personal = s
        .account_pictures
        .as_ref()
        .filter(|(owner, _)| owner == pubkey)
        .and_then(|(_, pictures)| pictures.avatar.as_deref())
        .map(String::as_str);
    if account {
        personal.or_else(|| s.profiles.get(pubkey)?.avatar.as_deref())
    } else if banner {
        s.banner_address(pubkey)
    } else {
        s.avatar_address(pubkey)
    }
}
