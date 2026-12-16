use discordia_server::media::{DEFAULT_MAX_BYTES, MediaStore};
use discordia_server::protocol::{
    ChannelKind, Id, LevelTier, LevelUpPost, Leveling, Message, ServerMessage, User, XpAction,
};
use discordia_server::state::AppState;
use discordia_server::store::Store;
use tokio::sync::mpsc::Receiver;

fn person(n: u32, name: &str) -> User {
    User {
        pubkey: format!("{n:064x}"),
        username: name.into(),
    }
}

fn notices(rx: &mut Receiver<ServerMessage>) -> Vec<Message> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter_map(|frame| match frame {
            ServerMessage::MessageCreate(m) if m.level_up.is_some() => Some(m),
            _ => None,
        })
        .collect()
}

struct World {
    state: AppState,
    gid: Id,
    general: Id,
    banter: Id,
    owner: User,
    member: User,
    rx: Receiver<ServerMessage>,
}

async fn world() -> World {
    let dir = std::env::temp_dir().join(format!("discordia-level-up-{}", uuid::Uuid::new_v4()));
    let store = Store::open_in(&dir).await.unwrap();
    let media = MediaStore::open(dir.join("media"), DEFAULT_MAX_BYTES).unwrap();
    let state = AppState::load_or_seed(store, media, Default::default())
        .await
        .unwrap();
    let owner = person(1, "Owner");
    let member = person(2, "Ana");
    let (guild, ..) = state.create_guild("Plaza", None, &owner).await.unwrap();
    let gid = guild.id;
    state.add_member(gid, &member).await.unwrap();
    let text = |name: &'static str| {
        let state = &state;
        let by = owner.pubkey.clone();
        async move {
            state
                .create_channel(
                    gid,
                    name,
                    ChannelKind::Text,
                    None,
                    Default::default(),
                    0,
                    &by,
                )
                .await
                .unwrap()
                .id
        }
    };
    let general = text("general").await;
    let banter = text("banter").await;
    let (conn, rx) = state.register_conn(None).unwrap();
    state.identify_conn(conn, &member.pubkey).unwrap();
    World {
        state,
        gid,
        general,
        banter,
        owner,
        member,
        rx,
    }
}

impl World {
    async fn rules(&self, post: LevelUpPost, message: &str) -> Leveling {
        let leveling = Leveling {
            per_message: 10,
            cooldown_secs: 0,
            level_up_post: post,
            level_up_message: message.into(),
            ..Default::default()
        };
        self.state
            .set_guild_leveling(self.gid, leveling, &self.owner.pubkey)
            .await
            .unwrap()
            .leveling
    }

    async fn speak(&self, channel: Id) {
        self.state
            .award_xp(
                self.gid,
                Some(channel),
                &self.member.pubkey,
                XpAction::Message,
            )
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn a_new_level_is_announced_once_where_it_was_earned_and_names_the_person() {
    let mut w = world().await;
    w.rules(LevelUpPost::Earned, "").await;
    w.speak(w.banter).await;
    let posted = notices(&mut w.rx);
    assert_eq!(posted.len(), 1, "10 XP is level 2");
    let notice = &posted[0];
    assert_eq!(notice.channel_id, w.banter);
    assert_eq!(
        notice.content,
        "Congratulations @Ana, you've reached level 2!"
    );
    assert!(
        notice.author.pubkey.is_empty(),
        "nobody may edit it, and Ana is not its author, so she is pinged"
    );
    assert_eq!(notice.level_up.as_ref().unwrap().pubkey, w.member.pubkey);
    assert_eq!(notice.level_up.as_ref().unwrap().level, 2);
    let held = w
        .state
        .store
        .history(w.banter, 10, None, None)
        .await
        .unwrap();
    assert_eq!(
        held[0].level_up, notice.level_up,
        "committed, not only sent"
    );

    w.speak(w.banter).await;
    assert!(notices(&mut w.rx).is_empty(), "20 XP is still level 2");
}

#[tokio::test]
async fn a_chosen_channel_takes_every_notice_and_off_posts_nothing() {
    let mut w = world().await;
    w.rules(LevelUpPost::Channel(w.general), "{user} is now {rank}")
        .await;
    w.speak(w.banter).await;
    let posted = notices(&mut w.rx);
    assert_eq!(posted.len(), 1);
    assert_eq!(posted[0].channel_id, w.general);
    assert_eq!(posted[0].content, "@Ana is now Lv2");

    w.rules(LevelUpPost::Off, "").await;
    for _ in 0..3 {
        w.speak(w.banter).await;
    }
    assert!(notices(&mut w.rx).is_empty());
}

#[tokio::test]
async fn a_channel_from_another_guild_is_not_kept() {
    let w = world().await;
    let (other, ..) = w
        .state
        .create_guild("Elsewhere", None, &w.owner)
        .await
        .unwrap();
    let foreign = w
        .state
        .create_channel(
            other.id,
            "theirs",
            ChannelKind::Text,
            None,
            Default::default(),
            0,
            &w.owner.pubkey,
        )
        .await
        .unwrap()
        .id;
    let saved = w.rules(LevelUpPost::Channel(foreign), "").await;
    assert_eq!(saved.level_up_post, LevelUpPost::Off);
}

#[tokio::test]
async fn a_guild_with_ranks_announces_a_new_rank_and_not_a_new_level() {
    let mut w = world().await;
    let leveling = Leveling {
        per_message: 10,
        cooldown_secs: 0,
        level_up_post: LevelUpPost::Channel(w.general),
        level_up_message: "{user} is now {rank}".into(),
        tiers: vec![LevelTier {
            xp: 20,
            name: "Cabo".into(),
            emoji: String::new(),
            color: None,
        }],
        ..Default::default()
    };
    w.state
        .set_guild_leveling(w.gid, leveling, &w.owner.pubkey)
        .await
        .unwrap();

    w.speak(w.banter).await;
    assert!(
        notices(&mut w.rx).is_empty(),
        "10 XP is level 2, but no rank"
    );
    w.speak(w.banter).await;
    let posted = notices(&mut w.rx);
    assert_eq!(posted.len(), 1);
    assert_eq!(posted[0].content, "@Ana is now Cabo");
    w.speak(w.banter).await;
    assert!(
        notices(&mut w.rx).is_empty(),
        "30 XP is level 3, still Cabo"
    );
}
