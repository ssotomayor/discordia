//! Add guild → Discord (`DiscordImportPanel`): a bot token lists its servers, one
//! server's plan is read, and the import replays it here (`discord_import_flow`).

use super::*;
use crate::discord_import_flow::{
    self as flow, DISCORD, DcServer, Endpoints, ImportPlan, Panel, Progress, Step,
};
use crate::service_task::Owner;
use crate::store::StoreOwner;

const NOT_LISTED: &str = "That server is not in the list.";

/// The panel while the front end shows it.
pub(super) struct ImportPanel {
    panel: Panel,
    owner: Owner,
    _stores: [StoreOwner; 5],
    heard: tokio::task::JoinHandle<()>,
}

impl Drop for ImportPanel {
    fn drop(&mut self) {
        self.heard.abort();
    }
}

pub(super) struct ImportSlot {
    open: RefCell<Option<ImportPanel>>,
    /// Discord itself, but for the tests' loopback stand-in.
    pub(super) discord: Cell<Endpoints>,
}

impl Default for ImportSlot {
    fn default() -> Self {
        Self {
            open: RefCell::default(),
            discord: Cell::new(DISCORD),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DiscordImportStep {
    /// The token form and its three instructions.
    Token,
    /// "Servers the bot is in".
    Servers,
    /// "Reading “{0}” and fetching its pictures…".
    Reading,
    Preview,
    /// "Starting…": the import is spawned and has not written yet.
    Starting,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DiscordServer {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DiscordImportChannel {
    pub name: String,
    pub voice: bool,
    pub topic: Option<String>,
    pub slowmode_secs: u32,
    pub read_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DiscordImportRole {
    pub name: String,
    /// `#rrggbb`; none for Discord's default grey.
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DiscordImportEmoji {
    pub shortcode: String,
    /// A `data:` URL.
    pub image: String,
}

/// What will be created, in creation order.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DiscordImportPlan {
    pub name: String,
    pub description: Option<String>,
    /// `data:` URLs.
    pub icon: Option<String>,
    pub banner: Option<String>,
    pub channels: Vec<DiscordImportChannel>,
    pub roles: Vec<DiscordImportRole>,
    pub emojis: Vec<DiscordImportEmoji>,
    /// "Not imported", in the client's English, shown as the panel shows them: untranslated.
    pub skipped: Vec<String>,
    /// "About {0} changes, sent one at a time…".
    pub writes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DiscordImportProgress {
    /// The stage in the client's English, shown untranslated as the panel shows it.
    pub stage: String,
    pub done: u32,
    pub total: u32,
    /// The bar's width, 0–100.
    pub percent: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DiscordImport {
    pub step: DiscordImportStep,
    /// Whether a token is typed; the token itself never leaves the core.
    pub token_set: bool,
    /// Find servers is enabled.
    pub can_find: bool,
    /// "Asking Discord…".
    pub busy: bool,
    /// Shown above every step; the client's English, translated with `i18n::message`.
    pub error: Option<String>,
    pub servers: Vec<DiscordServer>,
    /// The server being read.
    pub reading: Option<String>,
    pub plan: Option<DiscordImportPlan>,
    pub progress: Option<DiscordImportProgress>,
    /// Done: the new guild, for Open guild.
    pub guild_id: Option<String>,
    /// Done: "{n} of {m} channels, …", untranslated as the panel shows it.
    pub summary: Option<String>,
    /// Failed: the client's English, translated with `i18n::message`.
    pub failure: Option<String>,
    /// The import is running: the Add guild dialog neither closes nor starts anything else.
    pub locked: bool,
}

#[uniffi::export]
impl Core {
    /// As the Discord tab mounting: the token form, nothing listed. A running import is kept.
    pub async fn open_discord_import(&self) -> Answer<()> {
        self.run(|inner| async move {
            if inner.import_locked() {
                return Ok(());
            }
            inner.close_import().await;
            inner.import_panel()?;
            inner.listener.changed();
            Ok(())
        })
        .await
    }

    pub async fn discord_import(&self) -> Answer<DiscordImport> {
        self.run(|inner| async move {
            let open = inner.discord_import.open.borrow();
            Ok(match open.as_ref().map(|o| o.panel) {
                Some(p) => discord_import(
                    &p.step.read(),
                    &p.token.read(),
                    p.error.read().as_deref(),
                    *p.busy.read(),
                    &p.progress.read(),
                ),
                None => discord_import(&Step::Token, "", None, false, &Progress::Idle),
            })
        })
        .await
    }

    /// The token field as typed.
    pub async fn set_discord_token(&self, token: String) -> Answer<()> {
        self.run(move |inner| async move {
            inner.import_panel()?.token.set(token);
            Ok(())
        })
        .await
    }

    /// Find servers.
    pub async fn find_discord_servers(&self) -> Answer<()> {
        self.run(|inner| async move {
            let panel = inner.import_panel()?;
            let discord = inner.discord_import.discord.get();
            inner.import_owned(|| panel.find_servers(discord));
            Ok(())
        })
        .await
    }

    /// A server of the list: its plan is read.
    pub async fn choose_discord_server(&self, server_id: String) -> Answer<()> {
        self.run(move |inner| async move {
            let panel = inner.import_panel()?;
            let server = match &*panel.step.read() {
                Step::Pick(servers) => servers.iter().find(|s| s.id == server_id).cloned(),
                _ => None,
            };
            let server = server.ok_or(NOT_LISTED)?;
            let discord = inner.discord_import.discord.get();
            inner.import_owned(|| panel.pick(discord, server));
            Ok(())
        })
        .await
    }

    /// ← Back, from the list or the preview.
    pub async fn discord_import_back(&self) -> Answer<()> {
        self.run(|inner| async move {
            let panel = inner.import_panel()?;
            if matches!(&*panel.step.read(), Step::Pick(_) | Step::Preview(_)) {
                panel.back();
            }
            Ok(())
        })
        .await
    }

    /// Import, from the preview.
    pub async fn start_discord_import(&self) -> Answer<()> {
        self.run(|inner| async move {
            let panel = inner.import_panel()?;
            let plan: Option<ImportPlan> = match &*panel.step.read() {
                Step::Preview(plan) => Some(plan.clone()),
                _ => None,
            };
            let Some(plan) = plan else { return Ok(()) };
            let (state, gateway) = (inner.state()?, inner.gateway_or_home());
            inner.import_owned(|| panel.start(plan, gateway, state));
            Ok(())
        })
        .await
    }

    /// Cancel and Close; false while the import runs, as the dialog will not close then.
    pub async fn close_discord_import(&self) -> Answer<bool> {
        self.run(|inner| async move {
            if inner.import_locked() {
                return Ok(false);
            }
            inner.close_import().await;
            inner.listener.changed();
            Ok(true)
        })
        .await
    }

    /// Open guild, on the result: selects it and closes the panel.
    pub async fn open_imported_guild(&self) -> Answer<()> {
        self.run(|inner| async move {
            let panel = inner.import_panel()?;
            let done = match (&*panel.step.read(), &*panel.progress.read()) {
                (Step::Running, Progress::Done { guild_id, .. }) => Some(*guild_id),
                _ => None,
            };
            let Some(guild) = done else { return Ok(()) };
            flow::open_guild(inner.state()?, guild);
            inner.close_import().await;
            inner.listener.changed();
            Ok(())
        })
        .await
    }
}

impl Inner {
    fn import_panel(self: &Rc<Self>) -> Answer<Panel> {
        if let Some(open) = self.discord_import.open.borrow().as_ref() {
            return Ok(open.panel);
        }
        self.account()?;
        let (step, step_owner) = Store::new(Step::Token);
        let (token, token_owner) = Store::new(String::new());
        let (error, error_owner) = Store::new(None);
        let (busy, busy_owner) = Store::new(false);
        let (progress, progress_owner) = Store::new(Progress::Idle);
        let panel = Panel {
            step,
            token,
            error,
            busy,
            progress,
        };
        let listener = self.listener.clone();
        let mut changes = [
            step.changes(),
            token.changes(),
            error.changes(),
            busy.changes(),
            progress.changes(),
        ];
        let heard = tokio::task::spawn_local(async move {
            loop {
                let [a, b, c, d, e] = &mut changes;
                let woke = tokio::select! {
                    w = a.changed() => w,
                    w = b.changed() => w,
                    w = c.changed() => w,
                    w = d.changed() => w,
                    w = e.changed() => w,
                };
                if woke.is_err() {
                    break;
                }
                tokio::time::sleep(QUIET).await;
                for seen in &mut changes {
                    seen.borrow_and_update();
                }
                listener.changed();
            }
        });
        *self.discord_import.open.borrow_mut() = Some(ImportPanel {
            panel,
            owner: Owner::new(),
            _stores: [
                step_owner,
                token_owner,
                error_owner,
                busy_owner,
                progress_owner,
            ],
            heard,
        });
        Ok(panel)
    }

    fn import_owned(&self, start: impl FnOnce()) {
        let owner = self.discord_import.open.borrow().as_ref().map(|o| o.owner);
        if let Some(owner) = owner {
            crate::service_task::owned_by(owner, start);
        }
    }

    pub(super) fn import_locked(&self) -> bool {
        self.discord_import
            .open
            .borrow()
            .as_ref()
            .is_some_and(|o| flow::running(&o.panel.step.peek(), &o.panel.progress.peek()))
    }

    /// Its tasks end before the stores they write go.
    pub(super) async fn close_import(&self) {
        let Some(open) = self.discord_import.open.borrow_mut().take() else {
            return;
        };
        crate::service_task::cancel_owned(open.owner);
        let gone = async {
            while crate::service_task::running_owned(open.owner) > 0 {
                tokio::task::yield_now().await;
            }
        };
        let _ = tokio::time::timeout(Duration::from_secs(5), gone).await;
        drop(open);
    }
}

pub(crate) fn discord_import(
    step: &Step,
    token: &str,
    error: Option<&str>,
    busy: bool,
    progress: &Progress,
) -> DiscordImport {
    let mut out = DiscordImport {
        step: DiscordImportStep::Token,
        token_set: !token.trim().is_empty(),
        can_find: flow::can_find(busy, token),
        busy,
        error: error.map(str::to_string),
        servers: Vec::new(),
        reading: None,
        plan: None,
        progress: None,
        guild_id: None,
        summary: None,
        failure: None,
        locked: flow::running(step, progress),
    };
    match step {
        Step::Token => {}
        Step::Pick(servers) => {
            out.step = DiscordImportStep::Servers;
            out.servers = servers.iter().map(server).collect();
        }
        Step::Reading(name) => {
            out.step = DiscordImportStep::Reading;
            out.reading = Some(name.clone());
        }
        Step::Preview(p) => {
            out.step = DiscordImportStep::Preview;
            out.plan = Some(plan(p));
        }
        Step::Running => match progress {
            Progress::Idle => out.step = DiscordImportStep::Starting,
            Progress::Working { stage, done, total } => {
                out.step = DiscordImportStep::Running;
                out.progress = Some(DiscordImportProgress {
                    stage: stage.clone(),
                    done: *done as u32,
                    total: *total as u32,
                    percent: flow::percent(*done, *total) as u32,
                });
            }
            Progress::Done { guild_id, summary } => {
                out.step = DiscordImportStep::Done;
                out.guild_id = Some(guild_id.to_string());
                out.summary = Some(summary.clone());
            }
            Progress::Failed(why) => {
                out.step = DiscordImportStep::Failed;
                out.failure = Some(why.clone());
            }
        },
    }
    out
}

fn server(s: &DcServer) -> DiscordServer {
    DiscordServer {
        id: s.id.clone(),
        name: s.name.clone(),
    }
}

fn plan(p: &ImportPlan) -> DiscordImportPlan {
    DiscordImportPlan {
        name: p.name.clone(),
        description: p.description.clone(),
        icon: p.icon.clone(),
        banner: p.banner.clone(),
        channels: p
            .channels
            .iter()
            .map(|c| DiscordImportChannel {
                name: c.name.clone(),
                voice: c.kind == crate::protocol::ChannelKind::Voice,
                topic: c.topic.clone(),
                slowmode_secs: c.slowmode_secs,
                read_only: c.read_only,
            })
            .collect(),
        roles: p
            .roles
            .iter()
            .map(|r| DiscordImportRole {
                name: r.name.clone(),
                color: r.color.clone(),
            })
            .collect(),
        emojis: p
            .emojis
            .iter()
            .map(|e| DiscordImportEmoji {
                shortcode: e.shortcode.clone(),
                image: e.image.clone(),
            })
            .collect(),
        skipped: p.skipped.clone(),
        writes: p.writes() as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord_import_flow::{PlannedChannel, PlannedRole};
    use crate::protocol::ChannelKind;

    #[test]
    fn the_snapshot_follows_the_panel_and_never_carries_the_token() {
        let token = "secret-bot-token";
        let blank = discord_import(&Step::Token, "  ", None, false, &Progress::Idle);
        assert!(!blank.token_set && !blank.can_find && !blank.locked);
        let asking = discord_import(&Step::Token, token, None, true, &Progress::Idle);
        assert!(asking.token_set && !asking.can_find && asking.busy);
        assert!(!format!("{asking:?}").contains(token));

        let listed = discord_import(
            &Step::Pick(vec![DcServer {
                id: "1".into(),
                name: "Zeta".into(),
            }]),
            token,
            None,
            false,
            &Progress::Idle,
        );
        assert_eq!(listed.step, DiscordImportStep::Servers);
        assert_eq!(listed.servers[0].name, "Zeta");

        let preview = ImportPlan {
            name: "Club".into(),
            channels: vec![PlannedChannel {
                name: "Lounge".into(),
                kind: ChannelKind::Voice,
                topic: None,
                slowmode_secs: 0,
                read_only: false,
            }],
            roles: vec![PlannedRole {
                name: "Mods".into(),
                color: Some("#ff0000".into()),
                permissions: Vec::new(),
            }],
            ..Default::default()
        };
        let shown = discord_import(
            &Step::Preview(preview.clone()),
            token,
            None,
            false,
            &Progress::Idle,
        );
        let p = shown.plan.expect("the plan");
        assert!(p.channels[0].voice);
        assert_eq!(p.writes as usize, preview.writes());

        let starting = discord_import(&Step::Running, token, None, false, &Progress::Idle);
        assert!(starting.locked && starting.step == DiscordImportStep::Starting);
        let working = Progress::Working {
            stage: "Creating roles (1/2)".into(),
            done: 3,
            total: 4,
        };
        let running = discord_import(&Step::Running, token, None, false, &working);
        assert!(running.locked);
        assert_eq!(running.progress.unwrap().percent, 75);
        let failed = Progress::Failed("not signed in".into());
        let failed = discord_import(&Step::Running, token, None, false, &failed);
        assert!(!failed.locked && failed.failure.as_deref() == Some("not signed in"));
        let done = Progress::Done {
            guild_id: Id::from_u128(9),
            summary: "1 of 1 channels".into(),
        };
        let done = discord_import(&Step::Running, token, None, false, &done);
        assert_eq!(done.step, DiscordImportStep::Done);
        assert_eq!(done.guild_id, Some(Id::from_u128(9).to_string()));
    }
}
