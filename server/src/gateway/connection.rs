use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::ws::Message as WsMessage;
use futures_util::{SinkExt, StreamExt};

use crate::AppContext;
use crate::auth;
use crate::livekit;
use crate::protocol::{
    ClientMessage, EmojiBlob, Id, Intent, Member, Permission, ServerMessage, User,
};

pub async fn handle_connection<S>(
    socket: S,
    ctx: Arc<AppContext>,
    client_host: Option<String>,
    peer: Option<std::net::IpAddr>,
) where
    S: futures_util::Stream<Item = Result<WsMessage, axum::Error>>
        + futures_util::Sink<WsMessage, Error = axum::Error>
        + Unpin,
{
    let origin = peer.map(crate::admission::Origin::ip);
    handle_connection_with_route(socket, ctx, client_host, peer, origin, None).await;
}

/// `peer` is the transport's address, for choosing voice addresses; `origin`
/// is who the socket is charged to (`admission::Origin`).
pub(crate) async fn handle_connection_with_route<S>(
    socket: S,
    ctx: Arc<AppContext>,
    client_host: Option<String>,
    peer: Option<std::net::IpAddr>,
    origin: Option<crate::admission::Origin>,
    route: Option<crate::connection_routes::RouteSource>,
) where
    S: futures_util::Stream<Item = Result<WsMessage, axum::Error>>
        + futures_util::Sink<WsMessage, Error = axum::Error>
        + Unpin,
{
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (conn_id, mut outbound_rx, dropped) = match ctx.state.admit(peer, origin) {
        Ok(registered) => registered,
        Err(reason) => {
            tracing::warn!(reason, "gateway admission refused");
            let _ = send(
                &mut ws_tx,
                &ServerMessage::Error {
                    message: reason.into(),
                },
            )
            .await;
            return;
        }
    };

    ctx.state.set_connection_host(conn_id, client_host.clone());
    let nonce = auth::fresh_nonce();
    if let Some(route) = route {
        ctx.state.set_connection_route(conn_id, route);
    }
    if send(
        &mut ws_tx,
        &ServerMessage::Hello {
            nonce: nonce.clone(),
        },
    )
    .await
    .is_err()
    {
        return;
    }

    let mut phase = Phase::Hello;
    let mut limiter = RateLimiter::new(WRITE_LIMIT, RATE_WINDOW);
    let mut reads = RateLimiter::new(READ_LIMIT, RATE_WINDOW);
    let mut signals = RateLimiter::new(SIGNAL_LIMIT, RATE_WINDOW);
    let mut flood = RateLimiter::new(FLOOD_LIMIT, RATE_WINDOW);
    let mut activities = RateLimiter::new(ACTIVITY_LIMIT, RATE_WINDOW);
    let mut sound_plays = RateLimiter::new(SOUND_PLAY_LIMIT, RATE_WINDOW);
    let mut failed_identifies = 0u32;
    let identify_by = tokio::time::Instant::now() + IDENTIFY_TIMEOUT;
    let mut shutdown = ctx.shutdown.subscribe();
    let watch = Arc::new(crate::watchdog::ArmWatch::default());
    let who = format!("conn {conn_id}");
    let dog = crate::watchdog::watchdog(watch.clone(), who.clone());
    let mut heartbeat = tokio::time::interval(crate::protocol::GATEWAY_HEARTBEAT_INTERVAL);
    let mut last_received = tokio::time::Instant::now();
    let mut graceful = false;
    let mut preview_jobs = tokio::task::JoinSet::<ServerMessage>::new();
    let mut image_upload_deadlines = HashMap::new();
    let mut media_jobs = tokio::task::JoinSet::new();
    let mut media_refreshes = RateLimiter::new(8, RATE_WINDOW);

    loop {
        watch.finish(&who);
        tokio::select! {
            finished = media_jobs.join_next(), if !media_jobs.is_empty() => {
                match finished {
                    Some(Ok((call, revision, message))) if ctx.state.is_current_call(&call)
                        && media_call(&ctx, conn_id, &call.pubkey, call.channel_id, revision).is_some() => {
                        if send(&mut ws_tx, &message).await.is_err() { break; }
                    }
                    Some(Err(_)) => tracing::warn!("media token renewal task failed"),
                    _ => {}
                }
            }
            finished = preview_jobs.join_next(), if !preview_jobs.is_empty() => {
                match finished {
                    Some(Ok(message)) => if send(&mut ws_tx,&message).await.is_err() {break;},
                    Some(Err(error)) => tracing::warn!(%error,"image preview job failed"),
                    None => {}
                }
            }
            incoming = ws_rx.next() => {
                let msg = match incoming {
                    Some(Ok(msg)) => msg,
                    Some(Err(error)) => {
                        tracing::warn!(%error, "gateway receive failed");
                        break;
                    }
                    None => break,
                };
                last_received = tokio::time::Instant::now();

                // Ahead of the parse and of the frame kinds that skip it: a
                // peer that never sends valid JSON is still spending our time,
                // and counting only what parses leaves the flood uncounted.
                if !flood.allow() {
                    let _ = send(&mut ws_tx, &ServerMessage::Error {
                        message: RATE_LIMITED.into(),
                    }).await;
                    break;
                }

                let text = match msg {
                    WsMessage::Text(t) => t,
                    WsMessage::Close(_) => { graceful = true; break; }
                    WsMessage::Ping(payload) => {
                        // Under the same deadline as every other send: a peer
                        // that stops reading must not park this task here.
                        let pong = tokio::time::timeout(
                            crate::protocol::GATEWAY_HEARTBEAT_INTERVAL,
                            ws_tx.send(WsMessage::Pong(payload)),
                        ).await;
                        if !matches!(pong, Ok(Ok(()))) { break; }
                        continue;
                    }
                    WsMessage::Pong(_) | WsMessage::Binary(_) => continue,
                };
                if !phase.is_identified() && text.len() > PRE_IDENTIFY_FRAME_BYTES {
                    let _ = send(&mut ws_tx, &ServerMessage::Error {
                        message: "identify before sending anything that large".into(),
                    }).await;
                    break;
                }
                watch.begin(format!("recv {}", crate::watchdog::op_of(&text)));
                let parsed = parse_frame(&text);
                let Ok(client_msg) = parsed else {
                    let _ = send(&mut ws_tx, &ServerMessage::Error {
                        message: "invalid frame".into(),
                    }).await;
                    continue;
                };
                if !phase.admits(&client_msg) {
                    let _ = send(&mut ws_tx, &ServerMessage::Error {
                        message: "identify first".into(),
                    }).await;
                    continue;
                }

                if matches!(client_msg, ClientMessage::LeaveVoice | ClientMessage::SetVoiceMute { .. }
                    | ClientMessage::SetSpeaking { .. } | ClientMessage::SetCamera { .. }
                    | ClientMessage::SetScreenShare { .. } | ClientMessage::SetScreenWatching { .. }
                    | ClientMessage::SetCameraWatching { .. }
                    | ClientMessage::ShareMediaKey { .. } | ClientMessage::VoiceConnectionReport { .. }
                    | ClientMessage::ConnectionRouteReport { .. })
                    && phase.user().is_none_or(|u| !ctx.state.voice_owned_by(&u.pubkey, conn_id)) {
                    continue;
                }

                if phase.is_bot()
                    && !matches!(
                        client_msg,
                        ClientMessage::FetchMessages { .. }
                            | ClientMessage::SendMessage { .. }
                            | ClientMessage::EditMessage { .. }
                            | ClientMessage::React { .. }
                            | ClientMessage::RegisterCommands { .. }
                            | ClientMessage::RegisterManifest { .. }
                            | ClientMessage::OfferActivityBundle { .. }
                            | ClientMessage::ActivitySend { .. }
                            | ClientMessage::InvokeCommand { .. }
                            | ClientMessage::RespondToCommand { .. }
                            | ClientMessage::SetProfile { .. }
                            | ClientMessage::AssignRole { .. }
                            | ClientMessage::UnassignRole { .. }
                            | ClientMessage::AdjustXp { .. }
                    )
                {
                    let _ = send(&mut ws_tx, &ServerMessage::Error {
                        message: "bots may only fetch history, send and edit messages, react, declare commands and manifests, call and answer commands, speak in their activities, set their picture, banner and bio, give and take roles, and adjust experience".into(),
                    }).await;
                    continue;
                }

                match client_msg {
                    command @ (ClientMessage::SendFile { .. } | ClientMessage::PinMessage { .. } | ClientMessage::SearchMessages { .. } | ClientMessage::FetchGuildStickers { .. } | ClientMessage::CreateGuildSticker { .. } | ClientMessage::DeleteGuildSticker { .. } | ClientMessage::SendSticker { .. }) => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "identify first".into() }).await;
                            continue;
                        };
                        let file_request = match &command { ClientMessage::SendFile { request_id, .. } => Some(*request_id), _ => None };
                        let reading = matches!(command, ClientMessage::SearchMessages { .. } | ClientMessage::FetchGuildStickers { .. });
                        if !(if reading { reads.allow() } else { limiter.allow() }) {
                            if let Some(request_id) = file_request {
                                let _ = send(&mut ws_tx, &ServerMessage::FileUploadResult {
                                    request_id, error: Some("too many requests; retry shortly".into()),
                                }).await;
                            } else { reject_rate_limited(&mut ws_tx).await; }
                            continue;
                        }
                        match ctx.state.handle_chat_tool(u, command).await {
                            Ok(Some(response)) => { if send(&mut ws_tx, &response).await.is_err() { break; } }
                            Ok(None) => {}
                            Err(message) => { let response = match file_request { Some(request_id) => ServerMessage::FileUploadResult { request_id, error: Some(message) }, None => ServerMessage::Error { message } }; let _ = send(&mut ws_tx, &response).await; }
                        }
                    }
                    command @ (ClientMessage::FetchGuildEvents { .. } | ClientMessage::SaveGuildEvent { .. } | ClientMessage::DeleteGuildEvent { .. }) => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "identify first".into() }).await;
                            continue;
                        };
                        let reading = matches!(command, ClientMessage::FetchGuildEvents { .. });
                        if !(if reading { reads.allow() } else { limiter.allow() }) {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.handle_event_command(u, command).await {
                            Ok(Some(response)) => { if send(&mut ws_tx, &response).await.is_err() { break; } }
                            Ok(None) => {}
                            Err(message) => { let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await; }
                        }
                    }
                    command @ (ClientMessage::CreatePoll { .. } | ClientMessage::VotePoll { .. } | ClientMessage::ClosePoll { .. }) => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "identify first".into() }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        if let Err(message) = ctx.state.handle_poll(u, command).await {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                        }
                    }
                    ClientMessage::Identify {
                        username,
                        pubkey,
                        signature,
                        origin,
                        bot,
                        client_version,
                        progressive_image_uploads,
                        mobile,
                    } => {
                        if phase.is_identified() {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "already identified".into(),
                            }).await;
                            continue;
                        }
                        let username = sanitize_username(&username);
                        let refused = if origin.is_empty() {
                            Some(format!(
                                "{IDENTIFY_REJECTED}: this client is too old — a login must \
                                 name the server address it dialed"
                            ))
                        } else if !ctx.identities.contains(&origin) {
                            Some(format!(
                                "{IDENTIFY_REJECTED}: this server does not answer to '{origin}'. \
                                 A host reached through another name has to list it in \
                                 DISCORDIA_PUBLIC_HOSTS"
                            ))
                        } else {
                            auth::verify_identify(&pubkey, &signature, &nonce, &origin, &username)
                                .err()
                                .map(|e| format!("{IDENTIFY_REJECTED}: {e}"))
                        };
                        if let Some(message) = refused {
                            tracing::warn!(reason = %message, "gateway identify refused");
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            failed_identifies += 1;
                            if failed_identifies >= MAX_IDENTIFY_ATTEMPTS {
                                break;
                            }
                            continue;
                        }
                        let new_user = User { pubkey: pubkey.clone(), username };
                        if let Err(message) = phase.identify(&ctx.state, conn_id, new_user.clone(), bot) {
                            tracing::warn!(reason = %message, "gateway identify refused");
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            failed_identifies += 1;
                            if failed_identifies >= MAX_IDENTIFY_ATTEMPTS {
                                break;
                            }
                            continue;
                        }
                        ctx.state
                            .set_progressive_image_uploads(conn_id, progressive_image_uploads);
                        ctx.state.set_mobile(conn_id, mobile && !bot);
                        let remembered = if bot {
                            ctx.state.remember_user(&new_user).await.map(|()| Vec::new())
                        } else {
                            ctx.state.rename_user(&new_user.pubkey, &new_user.username).await
                        };
                        match remembered {
                            Ok(changed) => {
                                for member in changed {
                                    let targets = ctx.state.guild_member_pubkeys(member.guild_id);
                                    let member = ctx.state.stamp_xp(member);
                                    ctx.state.deliver(targets, ServerMessage::MemberUpdate(member));
                                }
                            }
                            Err(message) => {
                                tracing::warn!(reason = %message, "gateway user persistence failed");
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                                break;
                            }
                        }
                        let gated_default = if bot {
                            Ok(None)
                        } else {
                            ctx.state.offer_default_guild(&new_user).await
                        };
                        let ready = match &gated_default {
                            Err(message) => Err(message.clone()),
                            Ok(_) if bot => Ok(ctx.state.snapshot_for_bot(&new_user)),
                            Ok(_) => ctx.state.snapshot_for(&new_user).await,
                        };
                        let ready = match ready {
                            Ok(ready) => ready,
                            Err(message) => {
                                tracing::warn!(reason = %message, "gateway snapshot failed");
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                                break;
                            }
                        };
                        if send(&mut ws_tx, &ready).await.is_err() {
                            break;
                        }
                        if let Ok(Some(guild_id)) = gated_default
                            && let Gate::Challenge(challenge) = check_join_gate(&ctx.state, guild_id, &new_user.pubkey, false, None, None, &nonce)
                            && send(&mut ws_tx, &challenge).await.is_err()
                        {
                            break;
                        }
                        if bot {
                            ask_for_bundles(&ctx.state, &new_user.pubkey);
                        }
                        ctx.state.hand_off_voice(&new_user.pubkey, conn_id);
                        let joins: Vec<(uuid::Uuid, Member)> = ctx
                            .state
                            .members
                            .iter()
                            .filter_map(|e| {
                                e.value()
                                    .get(&new_user.pubkey)
                                    .map(|m| (*e.key(), m.clone()))
                            })
                            .collect();
                        for (gid, member) in joins {
                            let targets = ctx.state.guild_member_pubkeys(gid);
                            let member = ctx.state.stamp_xp(member);
                            ctx.state.deliver(targets, ServerMessage::MemberJoin(member));
                        }
                        let client_version = sanitize_client_version(&client_version);
                        let client_version = if client_version.is_empty() {
                            "unknown".to_string()
                        } else {
                            client_version
                        };
                        tracing::info!(
                            user = ?new_user.username,
                            pubkey = %new_user.pubkey,
                            version = ?client_version,
                            "identified"
                        );
                    }
                    ClientMessage::FetchMessages { channel_id, limit, before_ms } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        let forbidden = if let Some(gid) = ctx.state.channel_guild(channel_id) {
                            !ctx.state.is_guild_member(gid, &u.pubkey)
                        } else {
                            false
                        };
                        if forbidden {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "you don't have access to that channel".into(),
                            }).await;
                            continue;
                        }
                        if phase.is_bot() && !ctx.state.app_reads(&u.pubkey, channel_id) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "this guild doesn't let the app read that channel".into(),
                            }).await;
                            continue;
                        }
                        if phase.is_bot() && !bot_can(&ctx.state, channel_id, &u.pubkey, Permission::ReadMessageHistory) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "bot lacks the read_message_history permission here".into(),
                            }).await;
                            continue;
                        }
                        if !reads.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let mut history = ctx.state.history(channel_id, limit.clamp(1, 200), before_ms, &u.pubkey).await;
                        // History is the same text the live stream blanks for a
                        // bot without the content intent (`filter_for_bot`).
                        if phase.is_bot() && !bot_has_intent(&ctx.state, channel_id, &u.pubkey, Intent::MessageContent) {
                            history.iter_mut().for_each(withhold_content);
                        }
                        if send(&mut ws_tx, &ServerMessage::MessageHistory {
                            channel_id,
                            messages: history,
                        }).await.is_err() {
                            break;
                        }
                    }
                    ClientMessage::BeginImageUpload { upload_id, channel_id, content, preview, image_name, reply_to } => {
                        let Some(author) = phase.user().cloned() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "identify first".into() }).await;
                            continue;
                        };
                        if !ctx.state.supports_progressive_image_uploads(conn_id) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "progressive image uploads were not negotiated for this session".into() }).await;
                            continue;
                        }
                        if !limiter.allow() {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "rate limited: too many messages, slow down".into() }).await;
                            continue;
                        }
                        let Some(gid) = ctx.state.channel_guild(channel_id) else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "can't post to this channel".into() }).await;
                            continue;
                        };
                        if !ctx.state.is_guild_member(gid, &author.pubkey) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "you're not a member of this guild".into() }).await;
                            continue;
                        }
                        if phase.is_bot()
                            || (ctx.state.channel_read_only(channel_id)
                                && !ctx.state.writes_when_read_only(gid, &author.pubkey, false))
                        {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "this channel is read-only".into() }).await;
                            continue;
                        }
                        let mod_exempt = ctx.state.slowmode_exempt(gid, &author.pubkey, phase.is_bot());
                        if !mod_exempt
                            && let Some(wait) = ctx.state.slowmode_remaining(channel_id, &author.pubkey)
                        {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: format!("slowmode: wait {wait}s before posting again") }).await;
                            continue;
                        }
                        match ctx.state.begin_image_upload(crate::state::BeginImageUploadInput {
                            conn_id,
                            author,
                            upload_id,
                            channel_id,
                            content: content.trim().to_string(),
                            preview,
                            image_name,
                            reply_to,
                        }).await {
                            Ok(message) => {
                                image_upload_deadlines.retain(|id, _| {
                                    ctx.state.pending_image_upload_channel(conn_id, *id).is_some()
                                });
                                // The original is one base64 frame, so allow for slow links without seeing progress.
                                let bytes = ctx.state.file_policy().max_bytes.div_ceil(3) * 4;
                                let budget = Duration::from_secs(60 + bytes.div_ceil(16 * 1024));
                                image_upload_deadlines.insert(upload_id, tokio::time::Instant::now() + budget);
                                let targets = ctx.state.guild_member_pubkeys(gid);
                                ctx.state.deliver_progressive_images(
                                    targets,
                                    ServerMessage::MessageCreate(message),
                                );
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::CompleteImageUpload { upload_id, image } => {
                        use crate::state::UploadCancel;
                        image_upload_deadlines.remove(&upload_id);
                        let Some(author) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "identify first".into() }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            ctx.state.cancel_image_upload(conn_id, upload_id, UploadCancel::RateLimited);
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "rate limited: too many messages, slow down".into() }).await;
                            continue;
                        }
                        if !image.starts_with("data:image/")
                            || image.len() > crate::protocol::MAX_GUILD_UPLOAD_DATA_LEN
                        {
                            ctx.state.cancel_image_upload(conn_id, upload_id, UploadCancel::InvalidImage);
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "image must be a data:image/* URL under the size limit".into() }).await;
                            continue;
                        }
                        let Some(channel_id) = ctx.state.pending_image_upload_channel(conn_id, upload_id) else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "image upload is no longer pending".into() }).await;
                            continue;
                        };
                        let Some(guild_id) = ctx.state.channel_guild(channel_id) else {
                            ctx.state.cancel_image_upload(conn_id, upload_id, UploadCancel::ChannelGone);
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "can't post to this channel".into() }).await;
                            continue;
                        };
                        let mod_exempt = ctx
                            .state
                            .slowmode_exempt(guild_id, &author.pubkey, phase.is_bot());
                        let rejection = if !ctx.state.is_guild_member(guild_id, &author.pubkey) {
                            Some((UploadCancel::NotMember, "you're not a member of this guild"))
                        } else if phase.is_bot()
                            || (ctx.state.channel_read_only(channel_id)
                                && !ctx.state.writes_when_read_only(guild_id, &author.pubkey, phase.is_bot()))
                        {
                            Some((UploadCancel::ReadOnly, "this channel is read-only"))
                        } else {
                            None
                        };
                        if let Some((why, message)) = rejection {
                            ctx.state.cancel_image_upload(conn_id, upload_id, why);
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: message.into() }).await;
                            continue;
                        }
                        let slowmode_reservation = if mod_exempt {
                            None
                        } else {
                            match ctx.state.reserve_slowmode(channel_id, &author.pubkey) {
                                Ok(reservation) => Some(reservation),
                                Err(wait) => {
                                    ctx.state.cancel_image_upload(conn_id, upload_id, UploadCancel::Slowmode);
                                    let _ = send(&mut ws_tx, &ServerMessage::Error { message: format!("slowmode: wait {wait}s before posting again") }).await;
                                    continue;
                                }
                            }
                        };
                        match ctx.state.complete_image_upload(conn_id, &author.pubkey, upload_id, image).await {
                            Ok(message) => {
                                if let Some(reservation) = slowmode_reservation {
                                    reservation.commit();
                                }
                                let Some(guild_id) = ctx.state.channel_guild(message.channel_id) else { continue };
                                ctx.state.notify_offline_mentions(guild_id, &message);
                                if !phase.is_bot()
                                    && let Some(member) = ctx.state.award_xp(
                                        guild_id,
                                        Some(message.channel_id),
                                        &message.author.pubkey,
                                        crate::protocol::XpAction::Message,
                                    ).await
                                {
                                    let targets = ctx.state.guild_member_pubkeys(guild_id);
                                    ctx.state.deliver(targets, ServerMessage::MemberUpdate(member));
                                }
                            }
                            Err(message) => {
                                drop(slowmode_reservation);
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::SendMessage { channel_id, content, image, image_preview, image_name, reply_to } => {
                        let Some(author) = phase.user().cloned() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "rate limited: too many messages, slow down".into(),
                            }).await;
                            continue;
                        }
                        let content = content.trim().to_string();
                        if let Some(img) = &image
                            && (!img.starts_with("data:image/")
                                || img.len() > crate::protocol::MAX_GUILD_UPLOAD_DATA_LEN)
                            {
                                let _ = send(&mut ws_tx, &ServerMessage::Error {
                                    message: "image must be a data:image/* URL under the size limit".into(),
                                }).await;
                                continue;
                            }
                        if let Some(preview) = &image_preview
                            && (!preview.starts_with("data:image/")
                                || preview.len() > discordia_image_policy::MAX_OUTPUT_BYTES.div_ceil(3) * 4 + 128)
                        {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "image preview must be a bounded data:image/* URL".into(),
                            }).await;
                            continue;
                        }
                        if content.len() > crate::protocol::MAX_MESSAGE_BYTES || (content.is_empty() && image.is_none()) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "message must be 1..=2000 chars (or include an image)".into(),
                            }).await;
                            continue;
                        }

                        if let Some(gid) = ctx.state.channel_guild(channel_id) {
                            if !ctx.state.is_guild_member(gid, &author.pubkey) {
                                let _ = send(&mut ws_tx, &ServerMessage::Error {
                                    message: "you're not a member of this guild".into(),
                                }).await;
                                continue;
                            }
                            if phase.is_bot()
                                && !ctx
                                    .state
                                    .bot_install(gid, &author.pubkey)
                                    .map(|i| i.has_permission(Permission::SendMessages))
                                    .unwrap_or(false)
                            {
                                let _ = send(&mut ws_tx, &ServerMessage::Error {
                                    message: "bot lacks the send_messages permission here".into(),
                                }).await;
                                continue;
                            }
                            if ctx.state.channel_read_only(channel_id)
                                && !ctx.state.writes_when_read_only(gid, &author.pubkey, phase.is_bot())
                            {
                                let _ = send(&mut ws_tx, &ServerMessage::Error {
                                    message: "this channel is read-only".into(),
                                }).await;
                                continue;
                            }
                            let mod_exempt =
                                ctx.state.slowmode_exempt(gid, &author.pubkey, phase.is_bot());
                            if !mod_exempt
                                && let Err(wait) = ctx.state.slowmode_check(channel_id, &author.pubkey) {
                                    let _ = send(&mut ws_tx, &ServerMessage::Error {
                                        message: format!("slowmode: wait {wait}s before posting again"),
                                    }).await;
                                    continue;
                                }
                            match ctx.state.push_image_message(crate::state::ImageMessageInput {
                                channel_id,
                                author,
                                content,
                                image,
                                image_preview,
                                image_name,
                                reply_to,
                            }).await {
                                Ok(msg) => {
                                    let author_pk = msg.author.pubkey.clone();
                                    let targets = ctx.state.guild_member_pubkeys(gid);
                                    ctx.state.deliver(targets, ServerMessage::MessageCreate(msg.clone()));
                                    ctx.state.notify_offline_mentions(gid, &msg);
                                    // A bot earns nothing: it is installed, not
                                    // present, and a level badge on one says a
                                    // person was here.
                                    if !phase.is_bot()
                                        && let Some(member) = ctx.state.award_xp(
                                            gid,
                                            Some(channel_id),
                                            &author_pk,
                                            crate::protocol::XpAction::Message,
                                        ).await
                                    {
                                        let targets = ctx.state.guild_member_pubkeys(gid);
                                        ctx.state.deliver(targets, ServerMessage::MemberUpdate(member));
                                    }
                                }
                                Err(message) => {
                                    let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                                }
                            }
                        } else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "unknown channel".into(),
                            }).await;
                        }
                    }
                    ClientMessage::RegisterPush { handle, key } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "identify first".into() }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        if let Err(message) = ctx.state.register_push(&u.pubkey, &handle, &key).await {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                        }
                    }
                    ClientMessage::UnregisterPush { handle } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "identify first".into() }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        if let Err(message) = ctx.state.unregister_push(&u.pubkey, &handle).await {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                        }
                    }
                    ClientMessage::SetAttention { attended } => {
                        ctx.state.set_attention(conn_id, attended);
                    }
                    ClientMessage::SetMobilePresence { mobile } => {
                        let Some(user) = phase.user() else { continue };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        ctx.state.set_mobile(conn_id, mobile && !phase.is_bot());
                        let members: Vec<_> = ctx.state.members.iter()
                            .filter_map(|guild| guild.get(&user.pubkey).map(|member| member.value().clone()))
                            .collect();
                        for member in members {
                            let targets = ctx.state.guild_member_pubkeys(member.guild_id);
                            ctx.state.deliver(targets, ServerMessage::MemberUpdate(ctx.state.stamp_xp(member)));
                        }
                    }
                    ClientMessage::CreateGuild { name, template } => {
                        let Some(creator) = phase.user().cloned() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let name = match crate::protocol::sanitize_name("guild", &name, 64) {
                            Ok(name) => name,
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                                continue;
                            }
                        };
                        let (guild, channels, member, roles) =
                            match ctx.state.create_guild(&name, template.as_deref(), &creator).await {
                                Ok(created) => created,
                                Err(message) => {
                                    let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                                    continue;
                                }
                            };
                        tracing::info!(guild = ?guild.name, by = ?creator.username, "guild created");
                        if send(&mut ws_tx, &ServerMessage::GuildJoined {
                            guild,
                            channels,
                            members: vec![ctx.state.stamp_xp(member)],
                            roles,
                            emojis: Vec::new(),
                            sounds: Vec::new(),
                            voice_states: Vec::new(),
                            latest_messages: Default::default(),
                        }).await.is_err() {
                            break;
                        }
                    }
                    ClientMessage::JoinGuild { guild_id, accept, pow_nonce } => {
                        let Some(joiner) = phase.user().cloned() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "rate limited: slow down".into(),
                            }).await;
                            continue;
                        }
                        match check_join_gate(&ctx.state, guild_id, &joiner.pubkey, accept, pow_nonce.as_deref(), None, &nonce) {
                            Gate::Reject(msg) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: msg }).await;
                                continue;
                            }
                            Gate::Challenge(ch) => {
                                let _ = send(&mut ws_tx, &ch).await;
                                continue;
                            }
                            Gate::Proceed => {}
                        }
                        match ctx.state.join_guild(guild_id, &joiner).await {
                            Ok(bundle) => {
                                if deliver_join(&ctx.state, &mut ws_tx, &joiner, bundle).await.is_err() {
                                    break;
                                }
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::JoinByInvite { code, accept, pow_nonce } => {
                        let Some(joiner) = phase.user().cloned() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "rate limited: slow down".into(),
                            }).await;
                            continue;
                        }
                        let Some(guild_id) = ctx.state.invite_guild(&code) else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "unknown or expired invite code".into(),
                            }).await;
                            continue;
                        };
                        match check_join_gate(&ctx.state, guild_id, &joiner.pubkey, accept, pow_nonce.as_deref(), Some(code.clone()), &nonce) {
                            Gate::Reject(msg) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: msg }).await;
                                continue;
                            }
                            Gate::Challenge(ch) => {
                                let _ = send(&mut ws_tx, &ch).await;
                                continue;
                            }
                            Gate::Proceed => {}
                        }
                        match ctx.state.join_by_invite(&code, &joiner).await {
                            Ok(bundle) => {
                                if deliver_join(&ctx.state, &mut ws_tx, &joiner, bundle).await.is_err() {
                                    break;
                                }
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::DeleteGuild { guild_id } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        let targets = ctx.state.guild_member_pubkeys(guild_id);
                        let was_default = ctx.state.default_guild() == Some(guild_id);
                        match ctx.state.delete_guild(guild_id, &u.pubkey).await {
                            Ok(ended) => {
                                share_instances(&ctx.state, ctx.state.prune_instances());
                                tracing::info!(%guild_id, by = ?u.username, "guild deleted");
                                // Ahead of `GuildDelete`, while the caller's client still knows the call.
                                for call in ended {
                                    if let Some(channel) = call.previous.channel_id {
                                        evict_from_call(&ctx, &call.cleared.user_pubkey, channel);
                                    }
                                    let caller = vec![call.cleared.user_pubkey.clone()];
                                    send_voice_state(&ctx.state, caller, call.previous.channel_id, call.cleared);
                                }
                                ctx.state.deliver(targets, ServerMessage::GuildDelete { guild_id });
                                if was_default {
                                    ctx.state.broadcast(ServerMessage::DefaultGuild { guild_id: None });
                                }
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::SetProfile {
                        avatar, banner, bio, status, custom_status, hide_guild_owner, hide_operator,
                        updated_at,
                    } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        // Before the pictures are stored: a stale device would
                        // otherwise be charged for, and leave behind, blobs nobody keeps.
                        if let Some(held) = ctx.state.newer_profile(&u.pubkey, updated_at) {
                            let _ = send(&mut ws_tx, &ServerMessage::ProfileUpdate(held)).await;
                            continue;
                        }
                        let avatar = match avatar.map(|a| ctx.state.image_reference(&u.pubkey, &a)).transpose() {
                            Ok(a) => a,
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error {
                                    message: format!("avatar: {e}"),
                                }).await;
                                continue;
                            }
                        };
                        let banner = match banner.map(|b| ctx.state.image_reference(&u.pubkey, &b)).transpose() {
                            Ok(b) => b,
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error {
                                    message: format!("banner: {e}"),
                                }).await;
                                continue;
                            }
                        };
                        let bio = bio.map(|b| crate::protocol::sanitize_paragraph(&b, crate::protocol::MAX_BIO_CHARS));
                        let custom_status =
                            custom_status.map(|c| crate::protocol::sanitize_line(&c, 80));
                        let status = status.map(|s| crate::protocol::sanitize_line(&s, 32));
                        if let Some(s) = status.as_deref()
                            && !crate::protocol::PRESENCES.contains(&s)
                        {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: format!(
                                    "status must be one of {}",
                                    crate::protocol::PRESENCES.join(", ")
                                ),
                            }).await;
                            continue;
                        }
                        // A bot's presence is its connection, and it owns no
                        // guild and runs no server, so it has no badge to hide.
                        let (status, custom_status, hide_guild_owner, hide_operator) = if phase.is_bot() {
                            (None, None, false, false)
                        } else {
                            (status, custom_status, hide_guild_owner, hide_operator)
                        };
                        let profile = ctx.state.set_profile(crate::protocol::Profile {
                            pubkey: u.pubkey.clone(),
                            avatar,
                            banner,
                            bio,
                            status,
                            custom_status,
                            hide_guild_owner,
                            hide_operator,
                            operator: false,
                            updated_at,
                        }).await;
                        match profile {
                            Ok(crate::state::ProfileWrite::Saved(profile)) => ctx.state.broadcast(ServerMessage::ProfileUpdate(profile)),
                            Ok(crate::state::ProfileWrite::Stale(held)) => { let _ = send(&mut ws_tx, &ServerMessage::ProfileUpdate(held)).await; }
                            Err(message) => { let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await; }
                        }
                    }
                    ClientMessage::SetActivity { activity } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !activities.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let update = ctx.state.set_activity(&u.pubkey, activity);
                        ctx.state.deliver(
                            ctx.state.peers_of(&u.pubkey),
                            ServerMessage::ActivityUpdate(update),
                        );
                    }
                    ClientMessage::React { channel_id, message_id, emoji } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        let Some(audience) = channel_audience(&ctx.state, channel_id) else {
                            continue;
                        };
                        if !audience.iter().any(|p| p == &u.pubkey) {
                            continue;
                        }
                        if phase.is_bot() && !bot_can(&ctx.state, channel_id, &u.pubkey, Permission::AddReactions) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "bot lacks the add_reactions permission here".into(),
                            }).await;
                            continue;
                        }
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let Some(emoji) = reaction_emoji(&ctx.state, channel_id, &emoji) else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "that emoji is not in this guild".into(),
                            }).await;
                            continue;
                        };
                        let added = match ctx.state.toggle_reaction(channel_id, message_id, &emoji, &u.pubkey).await {
                            Ok(Some(added)) => added,
                            Ok(None) => continue,
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                                continue;
                            }
                        };
                        ctx.state.deliver(
                            audience,
                            ServerMessage::ReactionUpdate {
                                channel_id,
                                message_id,
                                emoji,
                                user_pubkey: u.pubkey.clone(),
                                added,
                            },
                        );
                        // A toggle removes as readily as it adds, and only
                        // the add is worth anything (#187).
                        if !phase.is_bot()
                            && added
                            && let Some(gid) = ctx.state.channel_guild(channel_id)
                            && let Some(member) = ctx.state.award_xp(
                                gid,
                                Some(channel_id),
                                &u.pubkey,
                                crate::protocol::XpAction::Reaction,
                            ).await
                        {
                            let targets = ctx.state.guild_member_pubkeys(gid);
                            ctx.state.deliver(targets, ServerMessage::MemberUpdate(member));
                        }
                    }
                    ClientMessage::Typing { channel_id } => {
                        let Some(u) = phase.user() else { continue };
                        if !signals.allow() {
                            continue;
                        }
                        let Some(audience) = channel_audience(&ctx.state, channel_id) else {
                            continue;
                        };
                        if !audience.iter().any(|p| p == &u.pubkey) {
                            continue;
                        }
                        let targets: Vec<String> =
                            audience.into_iter().filter(|p| p != &u.pubkey).collect();
                        if !targets.is_empty() {
                            ctx.state.deliver(targets, ServerMessage::TypingUpdate {
                                channel_id,
                                user_pubkey: u.pubkey.clone(),
                                username: u.username.clone(),
                            });
                        }
                    }
                    ClientMessage::CreateGuildEmoji { guild_id, shortcode, image } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !valid_emoji_payload(&image) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "emoji must be an image under 256 KB".into(),
                            }).await;
                            continue;
                        }
                        let stored = match ctx.state.store_upload(&u.pubkey, &image) {
                            Ok(stored) => stored,
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                                continue;
                            }
                        };
                        let address = stored.strip_prefix("media:").unwrap_or(&stored).to_string();
                        match ctx.state.create_emoji(guild_id, &shortcode, address, &u.pubkey).await {
                            Ok(_) => broadcast_emojis(&ctx.state, guild_id),
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::RenameGuildEmoji { guild_id, emoji_id, shortcode } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.rename_emoji(guild_id, emoji_id, &shortcode, &u.pubkey).await {
                            Ok(_) => broadcast_emojis(&ctx.state, guild_id),
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::DeleteGuildEmoji { guild_id, emoji_id } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.delete_emoji(guild_id, emoji_id, &u.pubkey).await {
                            Ok(()) => broadcast_emojis(&ctx.state, guild_id),
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::FetchImagePreviews { images } => {
                        if !phase.is_identified() {
                            let _ = send(&mut ws_tx,&ServerMessage::Error {message:"identify first".into()}).await;
                            continue;
                        }
                        if !reads.allow() {reject_rate_limited(&mut ws_tx).await;continue;}
                        if !spawn_previews(ctx.state.media.clone(),images,&mut preview_jobs)
                            && send(&mut ws_tx,&ServerMessage::ImagePreviews {blobs:Vec::new()}).await.is_err(){break;}
                    }
                    ClientMessage::FetchEmoji { images } => {
                        if !phase.is_identified() {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        }
                        if !reads.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        // A blob past the budget is left out, not blanked: an
                        // empty answer means "no such blob" and the client stops
                        // asking, while an absent one is asked for again later.
                        let mut budget = MAX_BLOB_RESPONSE_BYTES;
                        let mut asked: Vec<String> = images.into_iter().take(MAX_EMOJI_FETCH).collect();
                        asked.sort_unstable();
                        asked.dedup();
                        let viewer = &phase.user().unwrap().pubkey;
                        let mut blobs = Vec::new();
                        for image in asked {
                            let stored = format!("media:{image}");
                            if !crate::media::is_address(&stored) { continue; }
                            // By the exact extension the store writes; anything else is refused.
                            let allowed = match image.rsplit_once('.').map(|(_, ext)| ext) {
                                Some("bin") => ctx.state.file_available(viewer, &stored).await,
                                Some("dxa") => ctx.state.bundle_available(viewer, &image),
                                Some("png" | "jpg" | "gif" | "webp" | "avif" | "mp3" | "ogg" | "wav") => true,
                                _ => false,
                            };
                            if !allowed { continue; }
                            // Sized from metadata first: nothing past the budget is read or encoded.
                            let Some(len) = ctx.state.media.inlined_len(&stored) else {
                                blobs.push(EmojiBlob { image, data_url: String::new() });
                                continue;
                            };
                            if len > budget { continue; }
                            let media = ctx.state.media.clone();
                            let inlined = tokio::task::spawn_blocking(move || media.inline(&stored))
                                .await
                                .ok()
                                .flatten()
                                .unwrap_or_default();
                            budget = budget.saturating_sub(inlined.len());
                            blobs.push(EmojiBlob { image, data_url: inlined });
                        }
                        if send(&mut ws_tx, &ServerMessage::EmojiBlobs { blobs }).await.is_err() {
                            break;
                        }
                    }
                    ClientMessage::CreateGuildSound { guild_id, name, audio, emoji } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        if let Err(message) = ctx.state.require_permission(guild_id, &u.pubkey, Permission::ManageGuild) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            continue;
                        }
                        if !audio.starts_with("data:audio/") || audio.len() > MAX_SOUND_DATA_LEN {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: format!(
                                    "a sound must be an MP3, OGG or WAV file under {} KB",
                                    crate::protocol::MAX_SOUND_BYTES / 1024
                                ),
                            }).await;
                            continue;
                        }
                        if let Err(message) = crate::protocol::sound_name(&name) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            continue;
                        }
                        let address = match ctx.state.store_sound_upload(&u.pubkey, &audio) {
                            Ok(address) => address,
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                                continue;
                            }
                        };
                        match ctx.state.create_sound(guild_id, &name, address, emoji.as_deref(), &u.pubkey).await {
                            Ok(_) => broadcast_sounds(&ctx.state, guild_id),
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::RenameGuildSound { guild_id, sound_id, name, emoji } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.rename_sound(guild_id, sound_id, &name, emoji.as_deref(), &u.pubkey).await {
                            Ok(_) => broadcast_sounds(&ctx.state, guild_id),
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::DeleteGuildSound { guild_id, sound_id } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.delete_sound(guild_id, sound_id, &u.pubkey).await {
                            Ok(()) => broadcast_sounds(&ctx.state, guild_id),
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::PlaySound { sound_id } => {
                        let Some(u) = phase.user() else { continue };
                        if !sound_plays.allow() {
                            continue;
                        }
                        let Some(channel_id) = ctx.state.voice_channel_of(&u.pubkey) else {
                            continue;
                        };
                        let Some(guild_id) = ctx.state.voice_channel_guild(channel_id) else {
                            continue;
                        };
                        if !ctx.state.sound_in_guild(guild_id, sound_id) {
                            continue;
                        }
                        let targets: Vec<String> = ctx
                            .state
                            .voice_members_in(channel_id)
                            .into_iter()
                            .filter(|p| p != &u.pubkey)
                            .collect();
                        if !targets.is_empty() {
                            ctx.state.deliver(targets, ServerMessage::SoundPlayed {
                                channel_id,
                                user_pubkey: u.pubkey.clone(),
                                sound_id,
                            });
                        }
                    }
                    ClientMessage::SetChannelAccess { channel_id, access } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let Some(guild_id) = ctx.state.channel_guild(channel_id) else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "unknown channel".into(),
                            }).await;
                            continue;
                        };
                        let sight_before = channel_sight(&ctx.state, guild_id);
                        match ctx.state.set_channel_access(channel_id, access, &u.pubkey).await {
                            Ok(channel) => {
                                let detail = match &channel.access {
                                    None => "everyone".to_string(),
                                    Some(a) => {
                                        let shown = if a.visible { "locked" } else { "hidden" };
                                        let level = a.min_level.map(|l| format!(", level {l}")).unwrap_or_default();
                                        format!("{shown}: {} roles, {} people{level}", a.roles.len(), a.users.len())
                                    }
                                };
                                ctx.state.audit(guild_id, &u.pubkey, "channel_access", &channel.name, &detail).await;
                                apply_sight_change(&ctx, guild_id, &sight_before, Some(channel_id));
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::MoveVoice { user_pubkey, from_channel_id, channel_id } => {
                        let Some(u) = phase.user() else { continue };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.move_voice_member(&user_pubkey, &u.pubkey, from_channel_id, channel_id) {
                            Ok((previous, joined)) => {
                                let crate::state::VoiceJoin { state: joined, call, .. } = joined;
                                let guild_id = joined.guild_id;
                                let was_sharing = previous.screen_sharing;
                                let was_camera_on = previous.camera_on;
                                let came_from = previous.channel_id;
                                let left = crate::protocol::VoiceState {
                                    channel_id: None,
                                    speaking: false,
                                    camera_on: false,
                                    screen_sharing: false,
                                    screen_watching: Vec::new(),
                                    camera_watching: Vec::new(),
                                    ..previous
                                };
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                send_voice_state(&ctx.state, targets.clone(), came_from, left);
                                send_voice_state(&ctx.state, targets, None, joined);
                                evict_from_call(&ctx, &user_pubkey, from_channel_id);
                                if was_sharing {
                                    broadcast_screen_state(&ctx.state, guild_id, from_channel_id);
                                }
                                if was_camera_on {
                                    broadcast_camera_state(&ctx.state, from_channel_id);
                                }
                                let name = ctx.state.users.get(&user_pubkey)
                                    .map(|u| u.username.clone()).unwrap_or_default();
                                grant_voice(&ctx, call, name);
                                let ctx = ctx.clone();
                                let by = u.pubkey.clone();
                                tokio::spawn(async move {
                                    ctx.state.audit(guild_id, &by, "move_voice", &user_pubkey,
                                        &format!("{from_channel_id} -> {channel_id}")).await;
                                });
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::DisconnectVoice { guild_id, user_pubkey } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let was_sharing = sharing_in(&ctx.state, &user_pubkey);
                        let was_in = ctx.state.voice_channel_of(&user_pubkey);
                        match ctx.state.disconnect_from_voice(guild_id, &user_pubkey, &u.pubkey) {
                            Ok(cleared) => {
                                tracing::info!(%guild_id, target = ?user_pubkey, by = ?u.username, "disconnected from voice");
                                ctx.state.audit(guild_id, &u.pubkey, "disconnect_voice", &user_pubkey, "").await;
                                let mut targets = ctx.state.guild_member_pubkeys(guild_id);
                                if !targets.contains(&user_pubkey) {
                                    targets.push(user_pubkey.clone());
                                }
                                send_voice_state(&ctx.state, targets, was_in, cleared);
                                if let Some((gid, cid)) = was_sharing {
                                    broadcast_screen_state(&ctx.state, gid, cid);
                                }
                                if let Some(channel) = was_in {
                                    evict_from_call(&ctx, &user_pubkey, channel);
                                }
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::SetGuildAccent { guild_id, accent } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.set_guild_accent(guild_id, accent, &u.pubkey).await {
                            Ok(guild) => {
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::GuildUpdate(guild));
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::InstallBot { guild_id, bot_pubkey, name, permissions, intents, manifest } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.install_bot(
                            guild_id, &bot_pubkey, &name, permissions, intents, manifest, &u.pubkey,
                        ).await {
                            Ok((install, seat)) => {
                                tracing::info!(%guild_id, bot = ?bot_pubkey, by = ?u.username, "bot installed");
                                announce_install(&ctx, guild_id, &bot_pubkey, seat);
                                tracing::debug!(perms = ?install.permissions, intents = ?install.intents, "install grants");
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::FetchServerAgents => {
                        let Some(u) = phase.user() else { continue };
                        if !ctx.state.operators.contains(&u.pubkey) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "only this server's operator sees its agents".into(),
                            }).await;
                            continue;
                        }
                        let _ = send(&mut ws_tx, &ServerMessage::ServerAgents {
                            agents: crate::agents::views(&ctx.state),
                        }).await;
                    }
                    ClientMessage::SaveServerAgent { pubkey, spec, api_key, look } => {
                        let Some(u) = phase.user() else { continue };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match crate::agents::save(&ctx, &u.pubkey, pubkey, spec, api_key, look).await {
                            Ok(agent) => tracing::info!(%agent, by = ?u.username, "server agent saved"),
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::DeleteServerAgent { pubkey } => {
                        let Some(u) = phase.user() else { continue };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match crate::agents::delete(&ctx, &u.pubkey, &pubkey).await {
                            Ok(()) => tracing::info!(agent = %pubkey, by = ?u.username, "server agent deleted"),
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::SetAppAccess { guild_id, bot_pubkey, access } => {
                        let Some(u) = phase.user() else { continue };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.set_app_access(guild_id, &bot_pubkey, access, &u.pubkey).await {
                            Ok(seat) => {
                                announce_seat(&ctx, guild_id, &bot_pubkey, seat);
                                share_guild_apps(&ctx.state, guild_id);
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::FetchServerSettings => {
                        let Some(u) = phase.user() else { continue };
                        let reply = if ctx.state.operators.contains(&u.pubkey) {
                            ServerMessage::ServerSettings { view: crate::server_settings::view(&ctx.state) }
                        } else {
                            ServerMessage::Error { message: "only this server's operator sees its settings".into() }
                        };
                        let _ = send(&mut ws_tx, &reply).await;
                    }
                    ClientMessage::SetServerSettings { settings } => {
                        let Some(u) = phase.user() else { continue };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        if let Err(message) = crate::server_settings::set(&ctx, &u.pubkey, settings).await {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                        }
                    }
                    ClientMessage::FetchServerApps => {
                        let Some(u) = phase.user() else { continue };
                        let reply = if ctx.state.operators.contains(&u.pubkey) {
                            crate::server_apps::snapshot(&ctx.state)
                        } else {
                            ServerMessage::Error { message: "only this server's operator sees every guild's apps".into() }
                        };
                        let _ = send(&mut ws_tx, &reply).await;
                    }
                    ClientMessage::FetchOfferedAgents => {
                        if !phase.is_identified() {
                            continue;
                        }
                        let _ = send(&mut ws_tx, &crate::server_apps::offered(&ctx.state)).await;
                    }
                    command @ (ClientMessage::SetAppsPolicy { .. }
                    | ClientMessage::SetAppApproved { .. }
                    | ClientMessage::SetAppBanned { .. }) => {
                        let Some(u) = phase.user() else { continue };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let result = match command {
                            ClientMessage::SetAppsPolicy { policy } => {
                                crate::server_apps::set_policy(&ctx, &u.pubkey, policy).await
                            }
                            ClientMessage::SetAppApproved { pubkey, approved } => {
                                crate::server_apps::set_approved(&ctx, &u.pubkey, &pubkey, approved).await
                            }
                            ClientMessage::SetAppBanned { pubkey, banned } => {
                                crate::server_apps::set_banned(&ctx, &u.pubkey, &pubkey, banned).await
                            }
                            _ => Ok(()),
                        };
                        if let Err(message) = result {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                        }
                    }
                    ClientMessage::UninstallBot { guild_id, bot_pubkey } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.uninstall_bot(guild_id, &bot_pubkey, &u.pubkey).await {
                            Ok(seat) => {
                                tracing::info!(%guild_id, bot = ?bot_pubkey, by = ?u.username, "bot uninstalled");
                                announce_uninstall(&ctx, guild_id, &bot_pubkey, seat);
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::RegisterManifest { event } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !phase.is_bot() {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "only a bot registers a manifest".into(),
                            }).await;
                            continue;
                        }
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.register_manifest(&u.pubkey, &event).await {
                            Ok(crate::state::ManifestOutcome::Recorded { changed }) => {
                                tracing::info!(bot = %u.pubkey, guilds = changed.len(), "app manifest recorded");
                                for (guild_id, seat) in changed {
                                    announce_seat(&ctx, guild_id, &u.pubkey, seat);
                                    share_guild_apps(&ctx.state, guild_id);
                                }
                                ask_for_bundles(&ctx.state, &u.pubkey);
                            }
                            Ok(crate::state::ManifestOutcome::Stale) => {}
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::ApproveAppUpdate { guild_id, bot_pubkey } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.approve_app_update(guild_id, &bot_pubkey, &u.pubkey).await {
                            Ok(seat) => {
                                tracing::info!(%guild_id, bot = ?bot_pubkey, by = ?u.username, "app update approved");
                                announce_seat(&ctx, guild_id, &bot_pubkey, seat);
                                share_guild_apps(&ctx.state, guild_id);
                                ask_for_bundles(&ctx.state, &bot_pubkey);
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::OfferActivityBundle { data_url } => {
                        let Some(u) = phase.user() else { continue };
                        if !phase.is_bot() {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "only an app's bot offers its bundle".into(),
                            }).await;
                            continue;
                        }
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.offer_bundle(&u.pubkey, &data_url) {
                            Ok(guilds) => {
                                tracing::info!(bot = %u.pubkey, guilds = guilds.len(), "activity bundle delivered by its app");
                                for guild_id in guilds {
                                    share_guild_apps(&ctx.state, guild_id);
                                }
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::UploadActivityBundle { guild_id, bot_pubkey, data_url } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.upload_bundle(guild_id, &bot_pubkey, &data_url, &u.pubkey) {
                            Ok(()) => {
                                tracing::info!(%guild_id, bot = ?bot_pubkey, by = ?u.username, "activity bundle uploaded");
                                share_guild_apps(&ctx.state, guild_id);
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::FetchGuildActivities { guild_id } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !reads.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        if !ctx.state.is_guild_member(guild_id, &u.pubkey) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "you're not a member of this guild".into(),
                            }).await;
                            continue;
                        }
                        let activities = ctx.state.guild_activities(guild_id);
                        let _ = send(&mut ws_tx, &ServerMessage::GuildActivities { guild_id, activities }).await;
                    }
                    ClientMessage::SetGuildBlocklists { guild_id, curators } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.set_guild_blocklists(guild_id, curators, &u.pubkey).await {
                            Ok(()) => share_guild_apps(&ctx.state, guild_id),
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::UploadBlocklist { event } => {
                        if !phase.is_identified() {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        }
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.upload_blocklist(&event).await {
                            Ok(guilds) => {
                                for guild_id in guilds {
                                    share_guild_apps(&ctx.state, guild_id);
                                }
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::SetAppCalls { guild_id, bot_pubkey, may_call } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.set_app_calls(guild_id, &bot_pubkey, may_call, &u.pubkey).await {
                            Ok(()) => share_guild_apps(&ctx.state, guild_id),
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::SetAppLook { guild_id, bot_pubkey, name, look } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.set_app_look(guild_id, &bot_pubkey, &name, look, &u.pubkey).await {
                            Ok(seat) => {
                                announce_seat(&ctx, guild_id, &bot_pubkey, seat);
                                share_guild_apps(&ctx.state, guild_id);
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::ActivityStart { channel_id, app } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.start_instance(&u.pubkey, channel_id, &app) {
                            Ok((instance, touched)) => {
                                let _ = send(&mut ws_tx, &ServerMessage::ActivityStarted { instance }).await;
                                share_instances(&ctx.state, touched);
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::ActivityJoin { instance_id, role } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.join_instance(&u.pubkey, instance_id, role) {
                            Ok(touched) => share_instances(&ctx.state, touched),
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::ActivityLeave { instance_id } => {
                        let Some(u) = phase.user() else { continue };
                        share_instances(&ctx.state, ctx.state.leave_instance(&u.pubkey, instance_id));
                    }
                    ClientMessage::ActivitySend { instance_id, to, data } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.instance_send(&u.pubkey, instance_id, to.as_deref(), &data) {
                            Ok(recipients) => ctx.state.deliver(recipients, ServerMessage::ActivityEvent {
                                instance_id,
                                from: u.pubkey.clone(),
                                data,
                            }),
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::FetchActivityInstances { channel_id } => {
                        let Some(u) = phase.user() else { continue };
                        if !reads.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let visible = ctx.state.channel(channel_id).is_some_and(|c| {
                            ctx.state.is_guild_member(c.guild_id, &u.pubkey) && ctx.state.can_see_channel(&u.pubkey, &c)
                        });
                        if visible {
                            let instances = ctx.state.instances_in(channel_id);
                            let _ = send(&mut ws_tx, &ServerMessage::ActivityInstances { channel_id, instances }).await;
                        }
                    }
                    ClientMessage::FetchGuildActivityInstances { guild_id } => {
                        let Some(u) = phase.user() else { continue };
                        if !reads.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let instances = ctx.state.instances_visible_in_guild(guild_id, &u.pubkey);
                        let _ = send(&mut ws_tx, &ServerMessage::GuildActivityInstances { guild_id, instances }).await;
                    }
                    ClientMessage::FetchAppManifest { bot_pubkey } => {
                        if !phase.is_identified() {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        }
                        if !reads.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let event = ctx.state.app_manifest_event(&bot_pubkey);
                        let _ = send(&mut ws_tx, &ServerMessage::AppManifestEvent { bot_pubkey, event }).await;
                    }
                    ClientMessage::FetchIntegrations { guild_id } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if let Err(e) = ctx.state.require_permission(
                            guild_id,
                            &u.pubkey,
                            Permission::ManageGuild,
                        ) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            continue;
                        }
                        let (curators, lists) = ctx.state.guild_blocklists(guild_id);
                        let _ = send(&mut ws_tx, &ServerMessage::GuildBlocklists { guild_id, curators, lists }).await;
                        let _ = send(&mut ws_tx, &ServerMessage::GuildIntegrations {
                            guild_id,
                            bots: ctx.state.guild_installs(guild_id),
                        }).await;
                    }
                    ClientMessage::RegisterCommands { commands } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !phase.is_bot() {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "only a bot declares commands".into(),
                            }).await;
                            continue;
                        }
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.register_commands(&u.pubkey, commands) {
                            Ok((guilds, commands)) => {
                                tracing::info!(bot = %u.pubkey, count = commands.len(), "bot commands registered");
                                let mut targets: Vec<String> = guilds
                                    .iter()
                                    .flat_map(|g| ctx.state.guild_member_pubkeys(*g))
                                    .collect();
                                targets.sort_unstable();
                                targets.dedup();
                                ctx.state.deliver(targets, ServerMessage::BotCommands(
                                    crate::protocol::BotCommandSet { bot_pubkey: u.pubkey.clone(), commands },
                                ));
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::InvokeCommand { guild_id, channel_id, bot_pubkey, command, args, parent } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        // `bot` in Identify is self-declared; the install is the fact.
                        let as_app = phase.is_bot() || ctx.state.bot_install(guild_id, &u.pubkey).is_some();
                        match ctx.state.invoke_command(u, guild_id, channel_id, &bot_pubkey, &command, args, parent, as_app) {
                            Ok(invocation) => {
                                tracing::debug!(%guild_id, bot = %bot_pubkey, command = ?invocation.command, by = ?u.username, "bot command invoked");
                                ctx.state.deliver(vec![bot_pubkey], ServerMessage::CommandInvoked(invocation));
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::RespondToCommand { invocation_id, content, data } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !phase.is_bot() {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "only a bot answers commands".into(),
                            }).await;
                            continue;
                        }
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let content = crate::protocol::sanitize_paragraph(
                            &content,
                            crate::protocol::MAX_COMMAND_REPLY,
                        ).trim().to_string();
                        if content.is_empty() {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "a reply needs some text".into(),
                            }).await;
                            continue;
                        }
                        if data.as_ref().is_some_and(|d| d.len() > crate::protocol::MAX_COMMAND_DATA) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "a reply's data is too large".into(),
                            }).await;
                            continue;
                        }
                        match ctx.state.take_invocation(&u.pubkey, invocation_id) {
                            Ok((invoker, channel_id)) => {
                                ctx.state.deliver(vec![invoker], ServerMessage::CommandResponse {
                                    invocation_id,
                                    bot_pubkey: u.pubkey.clone(),
                                    channel_id,
                                    content,
                                    data,
                                });
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::SetScreenWatching { sharers } => {
                        let Some(u) = phase.user() else { continue };
                        if !signals.allow() || sharers.len() > 64 {
                            continue;
                        }
                        if let Some(vs) = ctx.state.update_owned_voice(&u.pubkey, conn_id, |state| state.update_screen_watching(&u.pubkey, sharers)) {
                            let targets = ctx.state.guild_member_pubkeys(vs.guild_id);
                            send_voice_state(&ctx.state, targets, vs.channel_id, vs);
                        }
                    }
                    ClientMessage::SetCameraWatching { cameras } => {
                        let Some(u) = phase.user() else { continue };
                        if !signals.allow() || cameras.len() > 64 {
                            continue;
                        }
                        if let Some(vs) = ctx.state.update_owned_voice(&u.pubkey, conn_id, |state| state.update_camera_watching(&u.pubkey, cameras)) {
                            let targets = ctx.state.guild_member_pubkeys(vs.guild_id);
                            send_voice_state(&ctx.state, targets, vs.channel_id, vs);
                        }
                    }
                    ClientMessage::SetScreenShare { channel_id: _, sharing } => {
                        let Some(u) = phase.user() else { continue };
                        if !signals.allow() {
                            continue;
                        }
                        let Some(vs) = ctx.state.update_owned_voice(&u.pubkey, conn_id, |state| state.update_screen_share(&u.pubkey, sharing)) else {
                            continue;
                        };
                        let targets = ctx.state.guild_member_pubkeys(vs.guild_id);
                        let guild_id = vs.guild_id;
                        let channel = vs.channel_id;
                        send_voice_state(&ctx.state, targets, channel, vs);
                        if let Some(cid) = channel {
                            broadcast_screen_state(&ctx.state, guild_id, cid);
                        }
                    }
                    ClientMessage::JoinVoice { channel_id, preferences } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() { reject_rate_limited(&mut ws_tx).await; continue; }
                        let Some(guild_id) = ctx.state.voice_channel_guild(channel_id) else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "not a voice channel".into(),
                            }).await;
                            continue;
                        };
                        if !ctx.state.is_guild_member(guild_id, &u.pubkey) {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "you're not a member of this guild".into(),
                            }).await;
                            continue;
                        }
                        if !ctx
                            .state
                            .channel(channel_id)
                            .is_some_and(|c| ctx.state.can_see_channel(&u.pubkey, &c))
                        {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "not a voice channel".into(),
                            }).await;
                            continue;
                        }
                        if !ctx
                            .state
                            .channel(channel_id)
                            .is_some_and(|c| ctx.state.can_enter_channel(&u.pubkey, &c))
                        {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "this channel is locked to the roles, people or rank it names".into(),
                            }).await;
                            continue;
                        }
                        let crate::state::VoiceJoin { previous, state: new_state, call } =
                            match ctx.state.join_voice(conn_id, &u.pubkey, guild_id, channel_id, preferences) {
                                Ok(join) => join,
                                Err(message) => {
                                    let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                                    continue;
                                }
                            };
                        // The flags they left with: the new room's are its own business.
                        let left = |old: &crate::protocol::VoiceState| crate::protocol::VoiceState {
                            channel_id: None,
                            speaking: false,
                            camera_on: false,
                            screen_sharing: false,
                            screen_watching: Vec::new(),
                            camera_watching: Vec::new(),
                            ..old.clone()
                        };
                        // A move is a leave and then a join, for everyone including the
                        // mover. The leave goes first: one client can be in both guilds.
                        if let Some(old) = &previous
                            && let Some(old_channel) = old.channel_id
                            && old_channel != channel_id
                        {
                            let targets = ctx.state.guild_member_pubkeys(old.guild_id);
                            send_voice_state(&ctx.state, targets, Some(old_channel), left(old));
                            evict_from_call(&ctx, &u.pubkey, old_channel);
                        }
                        // A join where the call already was is a new room: another device's, or this
                        // one's after a failed dial. Only a leave makes the others chime and resend the key.
                        let replaced = previous
                            .as_ref()
                            .filter(|old| old.channel_id == Some(channel_id));
                        if let Some(old) = replaced {
                            let mut others = ctx.state.guild_member_pubkeys(guild_id);
                            others.retain(|pubkey| pubkey != &u.pubkey);
                            send_voice_state(&ctx.state, others, Some(channel_id), left(old));
                        }
                        // After a leave above, the join starts from outside any call.
                        let stayed = previous
                            .as_ref()
                            .and_then(|v| v.channel_id)
                            .filter(|c| *c == channel_id);
                        let targets = ctx.state.guild_member_pubkeys(guild_id);
                        send_voice_state(&ctx.state, targets, stayed, new_state);
                        if let Some(old) = &previous
                            && let Some(old_channel) = old.channel_id
                        {
                            if old.screen_sharing {
                                broadcast_screen_state(&ctx.state, old.guild_id, old_channel);
                            }
                            if old.camera_on {
                                broadcast_camera_state(&ctx.state, old_channel);
                            }
                        }
                        grant_voice(&ctx, call, u.username.clone());
                    }
                    ClientMessage::RefreshMediaToken { channel_id, route_revision, kind, request_id } => {
                        let Some(u) = phase.user() else { continue };
                        if !media_refreshes.allow() || media_jobs.len() >= 4 {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let Some(call) = media_call(&ctx, conn_id, &u.pubkey, channel_id, route_revision) else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error { message: "media access is no longer available for this call".into() }).await;
                            continue;
                        };
                        let (cfg, _) = ctx.livekit.route();
                        let name = u.username.clone();
                        media_jobs.spawn(async move {
                            let message = match minted(livekit::media_token(&cfg, kind, &call.pubkey, &name, channel_id)).await {
                                Ok(token) => ServerMessage::MediaToken { channel_id, route_revision, kind, request_id, token, ice_servers: cfg.ice_servers() },
                                Err(_) => ServerMessage::Error { message: "Could not renew stream access. Try again or check the voice server configuration.".into() },
                            };
                            (call, route_revision, message)
                        });
                    }
                    ClientMessage::VoiceConnectionReport { channel_id, route_revision, connected } => {
                        let Some(u) = phase.user() else { continue };
                        let peer_private = peer.is_some_and(crate::protocol::is_private_ip);
                        let ignored = if !signals.allow() { Some("rate limited") }
                            else if ctx.state.voice_channel_of(&u.pubkey) != Some(channel_id) { Some("not in that channel") }
                            else if route_revision != 0 || ctx.livekit.placement() == livekit::Placement::Shared { Some("already on the shared route") }
                            else if peer_private { Some("caller is on the LAN") }
                            else if ctx.livekit.fallback.is_none() { Some("no shared fallback configured") }
                            else { None };
                        tracing::info!(
                            %channel_id,
                            user = %short_key(&u.pubkey),
                            connected,
                            peer_family = peer.map(|ip| if ip.is_ipv6() { "v6" } else { "v4" }),
                            peer_private,
                            ignored,
                            "voice route: caller reported its local attempt"
                        );
                        if ignored.is_some() { continue; }
                        let Some(fallback) = &ctx.livekit.fallback else { continue };
                        if connected {
                            fallback.confirmed_local();
                            tracing::info!("voice route: a remote caller confirmed local voice; the session stays local");
                        } else if fallback.use_shared() {
                            tracing::warn!("voice route: first remote caller failed every local address; moving everyone to the shared SFU");
                            let ctx = ctx.clone();
                            tokio::spawn(async move { move_voice_to_shared(ctx).await; });
                        } else {
                            tracing::info!("voice route: failure report after the route was already decided; nothing moves");
                        }
                    }
                    ClientMessage::ConnectionRouteReport { channel_id, gateway, voice_send, voice_receive } => {
                        let Some(u) = phase.user() else { continue };
                        if !signals.allow() || ctx.state.voice_channel_of(&u.pubkey) != Some(channel_id)
                            || !valid_reported_routes(&gateway, voice_send.as_deref(), voice_receive.as_deref()) { continue; }
                        let targets = ctx.state.voice_states.iter()
                            .filter(|v| v.channel_id == Some(channel_id))
                            .map(|v| v.user_pubkey.clone()).collect();
                        ctx.state.deliver(targets, ServerMessage::ConnectionRouteUpdate {
                            channel_id, user_pubkey: u.pubkey.clone(), gateway, voice_send, voice_receive,
                        });
                    }
                    ClientMessage::LeaveVoice => {
                        let Some(u) = phase.user() else { continue };
                        let Some((previous, cleared)) = ctx.state.leave_voice(&u.pubkey, conn_id) else { continue };
                        let targets = ctx.state.guild_member_pubkeys(cleared.guild_id);
                        send_voice_state(&ctx.state, targets, previous.channel_id, cleared);
                        if let Some(channel) = previous.channel_id {
                            broadcast_camera_state(&ctx.state, channel);
                            evict_from_call(&ctx, &u.pubkey, channel);
                            if previous.screen_sharing {
                                broadcast_screen_state(&ctx.state, previous.guild_id, channel);
                            }
                        }
                    }
                    ClientMessage::SetVoiceMute { muted, deafened } => {
                        let Some(u) = phase.user() else { continue };
                        if !signals.allow() {
                            continue;
                        }
                        if let Some(state) = ctx.state.update_owned_voice(&u.pubkey, conn_id, |state| state.update_voice_flags(&u.pubkey, muted, deafened)) {
                            let targets = ctx.state.guild_member_pubkeys(state.guild_id);
                            send_voice_state(&ctx.state, targets, state.channel_id, state);
                        }
                    }
                    ClientMessage::SetSpeaking { speaking } => {
                        let Some(u) = phase.user() else { continue };
                        if !signals.allow() {
                            continue;
                        }
                        if let Some(state) = ctx.state.update_owned_voice(&u.pubkey, conn_id, |state| state.update_speaking(&u.pubkey, speaking)) {
                            // Outside the call nothing changed: they are always shown it quiet.
                            let targets = match state.channel_id {
                                Some(channel) => ctx.state.voice_members_in(channel),
                                None => vec![u.pubkey.clone()],
                            };
                            send_voice_state(&ctx.state, targets, state.channel_id, state);
                        }
                    }
                    ClientMessage::ShareMediaKey { channel_id, to, epoch, blob } => {
                        let Some(u) = phase.user() else { continue };
                        if blob.len() > MAX_MEDIA_KEY_BLOB || !signals.allow() {
                            continue;
                        }
                        let Some(guild_id) = ctx.state.channel_guild(channel_id) else {
                            tracing::warn!(%channel_id, "media key for a channel with no guild");
                            continue;
                        };
                        // Both in that call: a key is useless anywhere else, and a
                        // hidden channel's key must not reach someone outside it.
                        let in_call = |pk: &str| {
                            ctx.state.voice_channel_of(pk) == Some(channel_id)
                                && ctx.state.is_guild_member(guild_id, pk)
                        };
                        if !in_call(&u.pubkey) || !in_call(&to) {
                            tracing::debug!(
                                from = %u.pubkey, %to, %guild_id,
                                "not routing a media key: sender or recipient is not in that call"
                            );
                            continue;
                        }
                        tracing::info!(from = %u.pubkey, %to, epoch, "routing a media key");
                        ctx.state.deliver(
                            vec![to],
                            ServerMessage::MediaKey {
                                channel_id,
                                from: u.pubkey.clone(),
                                epoch,
                                blob,
                            },
                        );
                    }
                    ClientMessage::SetCamera { on } => {
                        let Some(u) = phase.user() else { continue };
                        if !signals.allow() {
                            continue;
                        }
                        if let Some(state) = ctx.state.update_owned_voice(&u.pubkey, conn_id, |state| state.update_camera(&u.pubkey, on)) {
                            let channel = state.channel_id;
                            let targets = ctx.state.guild_member_pubkeys(state.guild_id);
                            send_voice_state(&ctx.state, targets, state.channel_id, state);
                            if !on && let Some(channel) = channel {
                                broadcast_camera_state(&ctx.state, channel);
                            }
                        }
                    }
                    ClientMessage::CreateRole { guild_id, name, color, permissions } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.create_role(guild_id, &name, color, permissions, &u.pubkey).await {
                            Ok(role) => {
                                tracing::info!(%guild_id, role = ?role.name, by = ?u.username, "role created");
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::GuildRoles {
                                    guild_id,
                                    roles: ctx.state.guild_roles(guild_id),
                                });
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::UpdateRole { guild_id, role_id, name, color, permissions } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let sight_before = channel_sight(&ctx.state, guild_id);
                        match ctx.state.update_role(guild_id, role_id, &name, color, permissions, &u.pubkey).await {
                            Ok(_) => {
                                apply_sight_change(&ctx, guild_id, &sight_before, None);
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::GuildRoles {
                                    guild_id,
                                    roles: ctx.state.guild_roles(guild_id),
                                });
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::DeleteRole { guild_id, role_id } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let sight_before = channel_sight(&ctx.state, guild_id);
                        match ctx.state.delete_role(guild_id, role_id, &u.pubkey).await {
                            Ok(changed_members) => {
                                apply_sight_change(&ctx, guild_id, &sight_before, None);
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets.clone(), ServerMessage::GuildRoles {
                                    guild_id,
                                    roles: ctx.state.guild_roles(guild_id),
                                });
                                for member in changed_members {
                                    ctx.state.deliver(
                                        targets.clone(),
                                        ServerMessage::MemberUpdate(member),
                                    );
                                }
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::AssignRole { guild_id, role_id, user_pubkey } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let sight_before = channel_sight(&ctx.state, guild_id);
                        match ctx.state.set_member_role(guild_id, role_id, &user_pubkey, true, &u.pubkey).await {
                            Ok(member) => {
                                apply_sight_change(&ctx, guild_id, &sight_before, None);
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::MemberUpdate(member));
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::UnassignRole { guild_id, role_id, user_pubkey } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let sight_before = channel_sight(&ctx.state, guild_id);
                        match ctx.state.set_member_role(guild_id, role_id, &user_pubkey, false, &u.pubkey).await {
                            Ok(member) => {
                                apply_sight_change(&ctx, guild_id, &sight_before, None);
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::MemberUpdate(member));
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::AdjustXp { guild_id, user_pubkey, change } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.adjust_xp(guild_id, &user_pubkey, change, &u.pubkey).await {
                            Ok(member) => {
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::MemberUpdate(member));
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::SetGuildVisibility { guild_id, visibility } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.set_guild_visibility(guild_id, visibility, &u.pubkey).await {
                            Ok(guild) => {
                                tracing::info!(%guild_id, ?visibility, by = ?u.username, "guild visibility set");
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::GuildUpdate(guild));
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::CreateInvite { guild_id, rotate, expires_in_secs, max_uses } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.get_or_create_invite(guild_id, rotate, expires_in_secs, max_uses, &u.pubkey).await {
                            Ok(invite) => {
                                let _ = send(&mut ws_tx, &ServerMessage::GuildInvite {
                                    guild_id,
                                    code: invite.code,
                                    expires_at_ms: invite.expires_at_ms,
                                    max_uses: invite.max_uses,
                                    uses: invite.uses,
                                }).await;
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::KickMember { guild_id, user_pubkey } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let was_sharing = sharing_in(&ctx.state, &user_pubkey);
                        let was_in = ctx.state.voice_channel_of(&user_pubkey);
                        match ctx.state.kick_member(guild_id, &user_pubkey, &u.pubkey).await {
                            Ok(cleared_voice) => {
                                if let (Some(_), Some(channel)) = (&cleared_voice, was_in) {
                                    evict_from_call(&ctx, &user_pubkey, channel);
                                }
                                tracing::info!(%guild_id, target = ?user_pubkey, by = ?u.username, "member kicked");
                                ctx.state.audit(guild_id, &u.pubkey, "kick", &user_pubkey, "").await;
                                removal_broadcasts(&ctx.state, guild_id, &user_pubkey, true, cleared_voice, was_in, was_sharing);
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::BanMember { guild_id, user_pubkey } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let was_member = ctx.state.is_guild_member(guild_id, &user_pubkey);
                        let was_sharing = sharing_in(&ctx.state, &user_pubkey);
                        let was_in = ctx.state.voice_channel_of(&user_pubkey);
                        match ctx.state.ban_member(guild_id, &user_pubkey, &u.pubkey).await {
                            Ok(cleared_voice) => {
                                if let (Some(_), Some(channel)) = (&cleared_voice, was_in) {
                                    evict_from_call(&ctx, &user_pubkey, channel);
                                }
                                tracing::info!(%guild_id, target = ?user_pubkey, by = ?u.username, "member banned");
                                ctx.state.audit(guild_id, &u.pubkey, "ban", &user_pubkey, "").await;
                                removal_broadcasts(&ctx.state, guild_id, &user_pubkey, was_member, cleared_voice, was_in, was_sharing);
                                ctx.state.broadcast_ban(guild_id, &user_pubkey, true);
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::UnbanMember { guild_id, user_pubkey } => {
                        let user_pubkey = user_pubkey.to_ascii_lowercase();
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.unban_member(guild_id, &user_pubkey, &u.pubkey).await {
                            Ok(()) => {
                                ctx.state.audit(guild_id, &u.pubkey, "unban", &user_pubkey, "").await;
                                ctx.state.broadcast_ban(guild_id, &user_pubkey, false);
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::FetchBans { guild_id, after, limit } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !reads.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.ban_list(guild_id, &u.pubkey, after.as_deref(), limit) {
                            Ok((users, next)) => {
                                let _ = send(&mut ws_tx, &ServerMessage::GuildBans {
                                    guild_id, after, next,
                                    users,
                                }).await;
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::LeaveGuild { guild_id } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        let was_sharing = sharing_in(&ctx.state, &u.pubkey);
                        let was_in = ctx.state.voice_channel_of(&u.pubkey);
                        match ctx.state.leave_guild(guild_id, &u.pubkey).await {
                            Ok(cleared_voice) => {
                                if let (Some(_), Some(channel)) = (&cleared_voice, was_in) {
                                    evict_from_call(&ctx, &u.pubkey, channel);
                                }
                                tracing::info!(%guild_id, by = ?u.username, "left guild");
                                removal_broadcasts(&ctx.state, guild_id, &u.pubkey, true, cleared_voice, was_in, was_sharing);
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::CreateChannel { guild_id, name, kind, topic, divider, user_limit } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.create_channel(guild_id, &name, kind, topic, divider, user_limit, &u.pubkey).await {
                            Ok(channel) => {
                                tracing::info!(%guild_id, channel = ?channel.name, by = ?u.username, "channel created");
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::ChannelCreate(channel));
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::UpdateUsername { username } => {
                        let Some(u) = phase.user_mut() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let username = sanitize_username(&username);
                        if username == u.username {
                            continue;
                        }
                        let changed = match ctx.state.rename_user(&u.pubkey, &username).await {
                            Ok(changed) => changed,
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                                continue;
                            }
                        };
                        u.username = username.clone();
                        for member in changed {
                            let targets = ctx.state.guild_member_pubkeys(member.guild_id);
                            let member = ctx.state.stamp_xp(member);
                            ctx.state.deliver(targets, ServerMessage::MemberUpdate(member));
                        }
                    }
                    ClientMessage::ReorderChannels { guild_id, positions } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.reorder_channels(guild_id, &positions, &u.pubkey).await {
                            Ok(channels) => {
                                for channel in channels {
                                    let targets = viewers_of(&ctx.state, &channel);
                                    ctx.state.deliver(targets, ServerMessage::ChannelUpdate(channel));
                                }
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::ReorderRoles { guild_id, order } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.reorder_roles(guild_id, &order, &u.pubkey).await {
                            Ok(roles) => {
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::GuildRoles { guild_id, roles });
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                            }
                        }
                    }
                    ClientMessage::UpdateChannel { channel_id, name, topic, read_only, position, slowmode_secs, user_limit, divider, markdown } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.update_channel(channel_id, name.as_deref(), topic, read_only, position, slowmode_secs, user_limit, divider, markdown, &u.pubkey).await {
                            Ok(channel) => {
                                let targets = viewers_of(&ctx.state, &channel);
                                ctx.state.deliver(targets, ServerMessage::ChannelUpdate(channel));
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::DeleteChannel { channel_id } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let seen_by = ctx.state.channel(channel_id).map(|c| viewers_of(&ctx.state, &c));
                        match ctx.state.delete_channel(channel_id, &u.pubkey).await {
                            Ok((guild_id, evicted)) => {
                                ctx.state.end_channel_instances(channel_id);
                                tracing::info!(%guild_id, %channel_id, by = ?u.username, "channel deleted");
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                // The channel is gone, so only who could see it is told who was inside.
                                let told = seen_by.unwrap_or_else(|| targets.clone());
                                ctx.state.deliver(
                                    told.clone(),
                                    ServerMessage::ChannelDelete { guild_id, channel_id },
                                );
                                for vs in evicted {
                                    evict_from_call(&ctx, &vs.user_pubkey, channel_id);
                                    let mut to = told.clone();
                                    to.push(vs.user_pubkey.clone());
                                    send_voice_state(&ctx.state, to, Some(channel_id), vs);
                                }
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::DeleteMessage { channel_id, message_id } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.delete_message(channel_id, message_id, &u.pubkey).await {
                            Ok(()) => {
                                if let Some(audience) = channel_audience(&ctx.state, channel_id) {
                                    ctx.state.deliver(
                                        audience,
                                        ServerMessage::MessageDelete { channel_id, message_id },
                                    );
                                }
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::EditMessage { channel_id, message_id, content } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        let outcome = if limiter.allow() {
                            ctx.state.edit_message(channel_id, message_id, &content, &u.pubkey, phase.is_bot()).await
                        } else {
                            Err("rate limited: too many messages, slow down".into())
                        };
                        match outcome {
                            Ok(edited_at) => {
                                if let Some(audience) = channel_audience(&ctx.state, channel_id) {
                                    ctx.state.deliver(audience, ServerMessage::MessageUpdate {
                                        channel_id,
                                        message_id,
                                        content: content.trim().to_string(),
                                        edited_at: Some(edited_at),
                                    });
                                }
                            }
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                                // Only to its own author: anyone else may no longer see the channel.
                                if let Ok(Some((author, content, edited_at))) =
                                    ctx.state.store.message_text(channel_id, message_id).await
                                    && author == u.pubkey
                                {
                                    let _ = send(&mut ws_tx, &ServerMessage::MessageUpdate {
                                        channel_id, message_id, content, edited_at,
                                    }).await;
                                }
                            }
                        }
                    }
                    ClientMessage::TransferOwnership { guild_id, new_owner_pubkey } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        let sight_before = channel_sight(&ctx.state, guild_id);
                        match ctx.state.transfer_ownership(guild_id, &new_owner_pubkey, &u.pubkey).await {
                            Ok(guild) => {
                                apply_sight_change(&ctx, guild_id, &sight_before, None);
                                tracing::info!(%guild_id, to = ?new_owner_pubkey, by = ?u.username, "ownership transferred");
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::GuildUpdate(guild));
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::SetGuildProfile { guild_id, name, description, icon_image, banner } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let name = match name
                            .map(|n| crate::protocol::sanitize_name("guild", &n, 64))
                            .transpose()
                        {
                            Ok(name) => name,
                            Err(message) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message }).await;
                                continue;
                            }
                        };
                        match ctx.state.set_guild_profile(guild_id, name, description, icon_image, banner, &u.pubkey).await {
                            Ok(guild) => {
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::GuildUpdate(guild));
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::SetGuildRetention { guild_id, days } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.set_guild_retention(guild_id, days, &u.pubkey).await {
                            Ok(guild) => {
                                tracing::info!(%guild_id, ?days, by = ?u.username, "guild retention set");
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::GuildUpdate(guild));
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::SetDefaultGuild { guild_id } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.set_default_guild(guild_id, &u.pubkey).await {
                            Ok(()) => {
                                tracing::info!(?guild_id, by = ?u.username, "default guild set");
                                ctx.state.broadcast(ServerMessage::DefaultGuild { guild_id });
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::SetJoinGate { guild_id, gate, rules } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.set_join_gate(guild_id, gate, rules, &u.pubkey).await {
                            Ok(guild) => {
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::GuildUpdate(guild));
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::SetGuildLeveling { guild_id, leveling } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !limiter.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.set_guild_leveling(guild_id, leveling, &u.pubkey).await {
                            Ok(guild) => {
                                tracing::info!(%guild_id, by = ?u.username, "guild leveling set");
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::GuildUpdate(guild));
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::SetPanicMode { guild_id, on } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        match ctx.state.set_panic_mode(guild_id, on, &u.pubkey).await {
                            Ok(guild) => {
                                tracing::info!(%guild_id, on, by = ?u.username, "panic mode set");
                                let targets = ctx.state.guild_member_pubkeys(guild_id);
                                ctx.state.deliver(targets, ServerMessage::GuildUpdate(guild));
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::FetchAuditLog { guild_id } => {
                        let Some(u) = phase.user() else {
                            let _ = send(&mut ws_tx, &ServerMessage::Error {
                                message: "identify first".into(),
                            }).await;
                            continue;
                        };
                        if !reads.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        match ctx.state.audit_log(guild_id, &u.pubkey).await {
                            Ok(entries) => {
                                let _ = send(&mut ws_tx, &ServerMessage::AuditLog { guild_id, entries }).await;
                            }
                            Err(e) => {
                                let _ = send(&mut ws_tx, &ServerMessage::Error { message: e }).await;
                            }
                        }
                    }
                    ClientMessage::FetchCatalog { offset, limit } => {
                        if !reads.allow() {
                            reject_rate_limited(&mut ws_tx).await;
                            continue;
                        }
                        let (guilds, total) = ctx.state.guild_catalog_page(offset, limit);
                        let _ = send(&mut ws_tx, &ServerMessage::GuildCatalog { guilds, offset, total }).await;
                    }
                }
            }

            _ = heartbeat.tick(), if phase.is_identified() => {
                if last_received.elapsed() >= crate::protocol::GATEWAY_HEARTBEAT_TIMEOUT { break; }
                let now = tokio::time::Instant::now();
                image_upload_deadlines.retain(|id, deadline| {
                    if now < *deadline { return true; }
                    ctx.state.cancel_image_upload(conn_id, *id, crate::state::UploadCancel::TimedOut);
                    false
                });
                let sent = tokio::time::timeout(crate::protocol::GATEWAY_HEARTBEAT_INTERVAL,
                    ws_tx.send(WsMessage::Ping(Vec::new()))).await;
                if !matches!(sent, Ok(Ok(()))) { break; }
            }
            _ = tokio::time::sleep_until(identify_by), if !phase.is_identified() => {
                let _ = send(&mut ws_tx, &ServerMessage::Error {
                    message: "identify timed out".into(),
                }).await;
                break;
            }

            // The reason travels in the close frame rather than as a message:
            // the client is about to lose the socket either way, and a frame
            // it might not read before the close says nothing.
            _ = host_stopped(&mut shutdown) => {
                graceful = true;
                let _ = ws_tx.send(WsMessage::Close(Some(axum::extract::ws::CloseFrame {
                    code: axum::extract::ws::close_code::AWAY,
                    reason: HOST_STOPPED.into(),
                }))).await;
                break;
            }

            _ = dropped.notified() => {
                tracing::warn!(conn_id, "ending a socket whose outbound queue overflowed");
                break;
            }

            outbound = outbound_rx.recv() => {
                let Some(msg) = outbound else { break };
                watch.begin("send");
                let out = if phase.is_bot() {
                    let Some(u) = phase.user() else { continue };
                    match filter_for_bot(&ctx.state, &u.pubkey, &msg) {
                        Some(m) => m,
                        None => continue,
                    }
                } else {
                    msg
                };
                if send(&mut ws_tx, &out).await.is_err() {
                    break;
                }
            }
        }
    }

    dog.abort();
    watch.finish(&who);
    tracing::debug!(%who, "gateway socket loop ended");
    ctx.state.cancel_image_uploads_for_connection(conn_id);
    if let Some(u) = phase.end(&ctx.state, conn_id) {
        cleanup_session(&ctx, conn_id, u, graceful).await;
    }
}

/// Where a socket stands. Registering under the key and becoming `Identified` are
/// one step, so a login that breaks off before Ready is still unregistered by `end`.
enum Phase {
    Hello,
    Identified { user: User, bot: bool },
}

impl Phase {
    fn identify(
        &mut self,
        state: &crate::state::AppState,
        conn_id: u64,
        user: User,
        bot: bool,
    ) -> Result<(), String> {
        state.identify_conn(conn_id, &user.pubkey)?;
        *self = Phase::Identified { user, bot };
        Ok(())
    }

    /// The one gate in front of every handler: before Identify, only Identify.
    fn admits(&self, msg: &ClientMessage) -> bool {
        self.is_identified() || matches!(msg, ClientMessage::Identify { .. })
    }

    fn is_identified(&self) -> bool {
        matches!(self, Phase::Identified { .. })
    }

    fn is_bot(&self) -> bool {
        matches!(self, Phase::Identified { bot: true, .. })
    }

    fn user(&self) -> Option<&User> {
        match self {
            Phase::Identified { user, .. } => Some(user),
            Phase::Hello => None,
        }
    }

    fn user_mut(&mut self) -> Option<&mut User> {
        match self {
            Phase::Identified { user, .. } => Some(user),
            Phase::Hello => None,
        }
    }

    /// Hands the slot back, under the key if it had one, and returns who still
    /// needs `cleanup_session`.
    fn end(self, state: &crate::state::AppState, conn_id: u64) -> Option<User> {
        let user = self.user().cloned();
        state.unregister_conn(conn_id, user.as_ref().map(|u| u.pubkey.as_str()));
        user
    }
}

async fn cleanup_session(ctx: &Arc<AppContext>, conn_id: u64, u: User, graceful: bool) {
    if !graceful
        && (!ctx.state.has_sessions(&u.pubkey) || ctx.state.voice_owned_by(&u.pubkey, conn_id))
    {
        let revision = ctx.state.session_revision(&u.pubkey);
        tokio::time::sleep(Duration::from_secs(3)).await;
        if ctx.state.session_revision(&u.pubkey) != revision
            && !ctx.state.voice_owned_by(&u.pubkey, conn_id)
        {
            return;
        }
    }
    if let Some((previous, cleared)) = ctx.state.leave_voice(&u.pubkey, conn_id) {
        let targets = ctx.state.guild_member_pubkeys(cleared.guild_id);
        send_voice_state(&ctx.state, targets, previous.channel_id, cleared);
        if let Some(channel) = previous.channel_id {
            evict_from_call(ctx, &u.pubkey, channel);
            if previous.screen_sharing {
                broadcast_screen_state(&ctx.state, previous.guild_id, channel);
            }
            broadcast_camera_state(&ctx.state, channel);
        }
    }
    // A key may hold several sockets, and only the last one going says
    // the person went away (#188).
    if ctx.state.has_sessions(&u.pubkey) {
        let members: Vec<_> = ctx
            .state
            .members
            .iter()
            .filter_map(|guild| guild.get(&u.pubkey).map(|m| m.value().clone()))
            .collect();
        for member in members {
            let targets = ctx.state.guild_member_pubkeys(member.guild_id);
            ctx.state.deliver(
                targets,
                ServerMessage::MemberUpdate(ctx.state.stamp_xp(member)),
            );
        }
        tracing::info!(user = ?u.username, "a session closed; others remain");
        return;
    }
    ctx.state.forget_unused_commands(&u.pubkey);
    share_instances(&ctx.state, ctx.state.leave_all_instances(&u.pubkey));
    if ctx.state.clear_activity(&u.pubkey) {
        ctx.state.deliver(
            ctx.state.peers_of(&u.pubkey),
            ServerMessage::ActivityUpdate(crate::protocol::UserActivity {
                pubkey: u.pubkey.clone(),
                activity: None,
            }),
        );
    }
    for (guild_id, user_pubkey) in ctx.state.mark_offline(&u.pubkey) {
        let targets = ctx.state.guild_member_pubkeys(guild_id);
        ctx.state.deliver(
            targets,
            ServerMessage::MemberLeave {
                guild_id,
                user_pubkey,
            },
        );
    }
    tracing::info!(user = ?u.username, "client disconnected");
}

/// An Identify is a name, a key, a signature and an address; nothing larger is
/// parsed from a socket that has not proven a key.
pub const PRE_IDENTIFY_FRAME_BYTES: usize = 16 * 1024;

/// Reads `op` before `d` whatever order they came in. With `d` first, serde
/// buffered all of it as untyped content, 40-70 times its size, to find the op.
fn parse_frame(text: &str) -> serde_json::Result<ClientMessage> {
    #[derive(serde::Deserialize)]
    struct Envelope<'a> {
        #[serde(borrow)]
        op: &'a serde_json::value::RawValue,
        #[serde(borrow, default)]
        d: Option<&'a serde_json::value::RawValue>,
    }
    let frame: Envelope = serde_json::from_str(text)?;
    let ordered = match frame.d {
        Some(d) => format!("{{\"op\":{},\"d\":{}}}", frame.op.get(), d.get()),
        None => format!("{{\"op\":{}}}", frame.op.get()),
    };
    serde_json::from_str(&ordered)
}

async fn send<S>(tx: &mut S, msg: &ServerMessage) -> Result<(), axum::Error>
where
    S: SinkExt<WsMessage, Error = axum::Error> + Unpin,
{
    let json = serde_json::to_string(msg).map_err(axum::Error::new)?;
    tokio::time::timeout(
        crate::protocol::GATEWAY_HEARTBEAT_INTERVAL,
        tx.send(WsMessage::Text(json)),
    )
    .await
    .map_err(|error| axum::Error::new(std::io::Error::new(std::io::ErrorKind::TimedOut, error)))?
}

async fn reject_rate_limited<S>(tx: &mut S)
where
    S: SinkExt<WsMessage, Error = axum::Error> + Unpin,
{
    let _ = send(
        tx,
        &ServerMessage::Error {
            message: RATE_LIMITED.into(),
        },
    )
    .await;
}

pub use crate::protocol::gateway::{HOST_STOPPED, IDENTIFY_REJECTED, RATE_LIMITED};

/// Resolves when the host has stopped the server — including when it already
/// had before this socket subscribed, which `changed()` alone would sleep
/// through.
async fn host_stopped(rx: &mut tokio::sync::watch::Receiver<bool>) {
    loop {
        let stopping = *rx.borrow_and_update();
        if stopping {
            return;
        }
        // The sender lives in the `AppContext` this connection holds, so the
        // only way out of here is the flag being set.
        if rx.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

const RATE_WINDOW: Duration = Duration::from_secs(10);
/// Writes that cost the room something: a message, a join.
const WRITE_LIMIT: usize = 30;
/// Reads that cost the disk something: a history page, a blob. A client
/// scrolling and resolving images in batches stays far under it.
const READ_LIMIT: usize = 60;
/// Signals that fan out to a whole guild and are not worth an error: typing,
/// speaking, mute, camera, share, and a media key per member on a rekey.
const SIGNAL_LIMIT: usize = 120;
/// A sealed 32-byte key is 144 hex characters; anything near the frame cap is
/// a payload aimed at the recipient's queue.
const MAX_MEDIA_KEY_BLOB: usize = 512;
/// Every frame, writes included. A client at rest sends far less — typing is
/// throttled to one every two seconds — so this only ever catches a flood.
const FLOOD_LIMIT: usize = 300;

/// Its own budget, not the write one: a game pushing rich presence must not be
/// able to spend the allowance a person's messages need.
const ACTIVITY_LIMIT: usize = 12;
/// Only the notice is limited here: the sound itself goes over the SFU, which
/// the gateway never sees. The client holds its own, tighter cooldown.
const SOUND_PLAY_LIMIT: usize = 10;
/// A real client identifies as soon as it reads the Hello. Anything still
/// silent after this is holding a socket for its own reasons.
const IDENTIFY_TIMEOUT: Duration = Duration::from_secs(10);
/// Each attempt is a Schnorr verification, so an unbounded retry is CPU we hand
/// to anyone who can open a socket.
const MAX_IDENTIFY_ATTEMPTS: u32 = 5;
pub use crate::protocol::MAX_FRAME_BYTES;
const _: () =
    assert!(crate::protocol::MAX_CHAT_PREVIEW_BYTES == discordia_image_policy::MAX_OUTPUT_BYTES);

/// The socket enforces the cap and the handler enforces the image size, so a
/// cap under it would kill the connection before anything could explain why.
const _: () = assert!(MAX_FRAME_BYTES > 2 * crate::state::MAX_IMAGE_LEN);
const _: () = assert!(MAX_FRAME_BYTES > MAX_SOUND_DATA_LEN);
/// Under the write bar the write limiter would be dead code, and every burst
/// would close the socket instead of slowing it.
const _: () = assert!(FLOOD_LIMIT > WRITE_LIMIT);

#[derive(Clone, Copy)]
enum OptionalScreen {
    Audio,
    Video,
    Viewer,
}

/// Longest a voice join waits on the token service before the client hears
/// that it failed. Long enough for a slow link, short enough to feel like an answer.
const MINT_TIMEOUT: Duration = Duration::from_secs(10);

const MINT_TIMED_OUT: &str = "the token service did not answer in time";

async fn minted<F>(fut: F) -> Result<String, String>
where
    F: std::future::Future<Output = Result<String, String>>,
{
    tokio::time::timeout(MINT_TIMEOUT, fut)
        .await
        .unwrap_or_else(|_| Err(MINT_TIMED_OUT.to_string()))
}

fn valid_reported_routes(gateway: &str, sent: Option<&str>, received: Option<&str>) -> bool {
    let media_valid = |value: &str| {
        ["IPv4", "IPv6", "local", "IP unknown"]
            .iter()
            .any(|family| {
                ["", " · TURN relay"].iter().any(|relay| {
                    ["UDP", "TCP", "UNKNOWN"]
                        .iter()
                        .any(|protocol| value == format!("{family}{relay} · {protocol}"))
                })
            })
    };
    matches!(
        gateway,
        "local"
            | "direct · IPv4"
            | "direct · IPv6"
            | "direct · IP unknown"
            | "relay"
            | "proxied"
            | "route unknown"
    ) && sent.is_none_or(media_valid)
        && received.is_none_or(media_valid)
}

fn media_call(
    ctx: &AppContext,
    owner: u64,
    pubkey: &str,
    channel: crate::protocol::Id,
    revision: u32,
) -> Option<crate::state::VoiceCall> {
    let session = ctx.state.voice_session(pubkey)?;
    let guild = ctx.state.voice_channel_guild(channel)?;
    let visible = ctx
        .state
        .channel(channel)
        .is_some_and(|c| ctx.state.can_see_channel(pubkey, &c));
    if session.owner != owner
        || session.owner_lost
        || session.channel_id != channel
        || revision != ctx.livekit.route_revision()
        || !visible
        || !ctx.state.is_guild_member(guild, pubkey)
    {
        return None;
    }
    Some(crate::state::VoiceCall {
        pubkey: pubkey.to_owned(),
        owner,
        channel_id: channel,
        join: session.join,
    })
}

async fn move_voice_to_shared(ctx: Arc<AppContext>) {
    let (cfg, revision) = ctx.livekit.route();
    let Some(url) = cfg.explicit_url.clone() else {
        tracing::warn!("voice route: asked to move to the shared SFU but no URL is set");
        return;
    };
    tracing::warn!(%url, revision, "voice route: session moved to the shared SFU");
    let reason = "A remote caller could not connect to any local voice address. The session moved to rendezvous voice as its last option.";
    let targets = ctx.state.users.iter().map(|u| u.pubkey.clone()).collect();
    ctx.state.deliver(
        targets,
        ServerMessage::VoiceRouteChanged {
            livekit_url: url.clone(),
            reason: reason.into(),
        },
    );
    for call in ctx.state.live_calls() {
        let name = ctx
            .state
            .users
            .get(&call.pubkey)
            .map(|u| u.username.clone())
            .unwrap_or_default();
        grant_voice(&ctx, call, name);
    }
}

/// Mints a join's grants off the socket loop, so a slow rendezvous costs that
/// join and not every frame on the socket (trap 26).
fn grant_voice(ctx: &Arc<AppContext>, call: crate::state::VoiceCall, name: String) {
    // Read after the join is recorded: a failover that this route misses finds the join.
    let (cfg, revision) = ctx.livekit.route();
    let (host, peer) = ctx.state.connection_voice_address(call.owner);
    let mut urls = cfg.urls_for_client(host.as_deref(), peer);
    let url = urls.remove(0);
    let ctx = ctx.clone();
    tokio::spawn(async move {
        let frames = mint_voice_frames(
            &cfg,
            &call.pubkey,
            &name,
            call.channel_id,
            url,
            urls,
            revision,
        )
        .await;
        // Only to the socket that holds this same join: a sibling of the key would
        // connect as the caller and take its seat; an older join's grant is stale.
        if !ctx.state.is_current_call(&call) || ctx.livekit.route_revision() != revision {
            return;
        }
        for frame in &frames {
            ctx.state.deliver_to_conn(call.owner, frame);
        }
    });
}

/// Enough of a hex pubkey to tell callers apart in a log line.
fn short_key(pubkey: &str) -> &str {
    pubkey.get(..8).unwrap_or(pubkey)
}

async fn mint_voice_frames(
    cfg: &livekit::LiveKitConfig,
    pubkey: &str,
    username: &str,
    channel_id: Id,
    livekit_url: String,
    alternate_urls: Vec<String>,
    route_revision: u32,
) -> Vec<ServerMessage> {
    let mut frames = Vec::new();
    let token = match minted(livekit::voice_token(cfg, pubkey, username, channel_id)).await {
        Ok(token) => token,
        Err(err) => {
            tracing::error!(%err, %channel_id, "voice token mint failed");
            frames.push(ServerMessage::Error {
                message: format!("token mint failed: {err}"),
            });
            return frames;
        }
    };
    let ice_servers = cfg.ice_servers();
    let location = cfg.location().as_str();
    tracing::info!(
        %channel_id,
        user = %short_key(pubkey),
        location,
        url = %livekit_url,
        alternates = ?alternate_urls,
        revision = route_revision,
        ice_urls = ?crate::protocol::ice_urls(&ice_servers),
        "voice route: grant issued"
    );
    frames.push(ServerMessage::VoiceToken {
        channel_id,
        voice_location: Some(location.into()),
        livekit_url: livekit_url.clone(),
        alternate_urls,
        route_revision,
        token,
        ice_servers: ice_servers.clone(),
    });
    let screen_name = format!("{username} (screen)");
    match minted(livekit::screen_token_as(
        cfg,
        pubkey,
        &screen_name,
        channel_id,
        true,
    ))
    .await
    {
        Ok(screen_token) => {
            let ((audio_token, audio_err), (video_token, video_err), (viewer_token, _)) = tokio::join!(
                optional_screen_token(cfg, OptionalScreen::Audio, pubkey, &screen_name, channel_id),
                optional_screen_token(cfg, OptionalScreen::Video, pubkey, &screen_name, channel_id),
                optional_screen_token(
                    cfg,
                    OptionalScreen::Viewer,
                    pubkey,
                    &screen_name,
                    channel_id
                ),
            );
            frames.extend(audio_err);
            frames.extend(video_err);
            frames.push(ServerMessage::ScreenToken {
                channel_id,
                route_revision,
                livekit_url,
                token: screen_token,
                audio_token,
                video_token,
                viewer_token,
                ice_servers,
            });
        }
        Err(err) => {
            tracing::error!(%err, %channel_id, "screen token mint failed");
            frames.push(ServerMessage::Error {
                message: format!("screen-share token mint failed: {err}"),
            });
        }
    }
    frames
}

/// The token, or an empty string and maybe a complaint: a missing audio
/// identity is invisible to the user, a missing video one is not.
async fn optional_screen_token(
    cfg: &livekit::LiveKitConfig,
    which: OptionalScreen,
    user_pubkey: &str,
    screen_name: &str,
    channel_id: Id,
) -> (String, Option<ServerMessage>) {
    let (identity, can_publish, label, notify) = match which {
        OptionalScreen::Audio => (
            livekit::screen_audio_identity(user_pubkey),
            false,
            "audio",
            false,
        ),
        OptionalScreen::Video => (
            livekit::screen_video_identity(user_pubkey),
            true,
            "video",
            true,
        ),
        OptionalScreen::Viewer => (
            livekit::screen_viewer_identity(user_pubkey),
            false,
            "viewer",
            false,
        ),
    };
    match minted(livekit::screen_token_as(
        cfg,
        &identity,
        screen_name,
        channel_id,
        can_publish,
    ))
    .await
    {
        Ok(token) => (token, None),
        Err(err) => {
            tracing::error!(%err, %channel_id, kind = label, "screen token mint failed");
            let complaint = notify.then(|| ServerMessage::Error {
                message: format!("screen-share {label} token mint failed: {err}"),
            });
            (String::new(), complaint)
        }
    }
}

fn removal_broadcasts(
    state: &crate::state::AppState,
    guild_id: crate::protocol::Id,
    target: &str,
    was_member: bool,
    cleared_voice: Option<crate::protocol::VoiceState>,
    was_in: Option<Id>,
    was_sharing: Option<(Id, Id)>,
) {
    // `was_sharing` and `cleared_voice` are read by the caller *before* the
    // removal, because removing the member is what ends the share.
    let rest = state.guild_member_pubkeys(guild_id);
    share_instances(state, state.prune_instances());
    if was_member {
        state.deliver(
            vec![target.to_string()],
            ServerMessage::GuildDelete { guild_id },
        );
        state.deliver(
            rest.clone(),
            ServerMessage::MemberRemove {
                guild_id,
                user_pubkey: target.to_string(),
            },
        );
    }
    if let Some(vs) = cleared_voice {
        let mut vs_targets = rest.clone();
        vs_targets.push(target.to_string());
        send_voice_state(state, vs_targets, was_in, vs);
    }
    if let Some((gid, cid)) = was_sharing {
        broadcast_screen_state(state, gid, cid);
    }
}

const MAX_EMOJI_DATA_LEN: usize = 350_000; // ~256 KB of bytes once base64 is undone
fn valid_emoji_payload(image: &str) -> bool {
    image.starts_with("data:image/") && image.len() <= MAX_EMOJI_DATA_LEN
}
const MAX_EMOJI_FETCH: usize = 64;
static PREVIEW_JOBS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(16);
static PREVIEW_CONVERSIONS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

fn spawn_previews(
    media: crate::media::MediaStore,
    images: Vec<String>,
    jobs: &mut tokio::task::JoinSet<ServerMessage>,
) -> bool {
    if jobs.len() >= 8 {
        return false;
    }
    let mut images: Vec<_> = images
        .into_iter()
        .take(MAX_EMOJI_FETCH)
        .filter(|name| {
            matches!(name.len(), 68 | 69)
                && crate::media::is_address(name)
                && name
                    .rsplit_once('.')
                    .is_some_and(|(_, ext)| matches!(ext, "png" | "jpg" | "gif" | "webp" | "avif"))
        })
        .collect();
    images.sort_unstable();
    images.dedup();
    if images.is_empty() {
        return false;
    }
    let Ok(slot) = PREVIEW_JOBS.try_acquire() else {
        return false;
    };
    jobs.spawn(async move {
        let Ok(permit) = PREVIEW_CONVERSIONS.acquire().await else {
            return ServerMessage::ImagePreviews { blobs: Vec::new() };
        };
        match tokio::task::spawn_blocking(move || {
            let (_slot, _permit) = (slot, permit);
            let mut budget =
                MAX_BLOB_RESPONSE_BYTES.min(crate::protocol::MAX_GUILD_UPLOAD_DATA_LEN + 1024);
            let mut blobs = Vec::new();
            for image in images {
                if let Some((data_url, original)) = media.preview(&format!("media:{image}"), budget)
                {
                    budget = budget.saturating_sub(data_url.len());
                    blobs.push(crate::protocol::ImagePreviewBlob {
                        image,
                        data_url,
                        original,
                    });
                }
            }
            ServerMessage::ImagePreviews { blobs }
        })
        .await
        {
            Ok(message) => message,
            Err(error) => {
                tracing::warn!(%error,"image preview conversion failed");
                ServerMessage::ImagePreviews { blobs: Vec::new() }
            }
        }
    });
    true
}

#[cfg(test)]
mod preview_admission_tests {
    use super::*;
    #[tokio::test]
    async fn queued_previews_are_globally_bounded_and_cancellation_releases_slots() {
        let dir = std::env::temp_dir().join(format!(
            "discordia-preview-admission-{}",
            uuid::Uuid::new_v4()
        ));
        let media =
            crate::media::MediaStore::open(dir.clone(), crate::media::DEFAULT_MAX_BYTES).unwrap();
        let blocked = PREVIEW_CONVERSIONS.acquire_many(2).await.unwrap();
        let names = || vec![format!("{}.jpg", "f".repeat(64))];
        let mut groups = Vec::new();
        for _ in 0..16 {
            let mut jobs = tokio::task::JoinSet::new();
            assert!(spawn_previews(media.clone(), names(), &mut jobs));
            groups.push(jobs);
        }
        let mut extra = tokio::task::JoinSet::new();
        assert!(!spawn_previews(media.clone(), names(), &mut extra));
        drop(groups.pop());
        tokio::time::timeout(Duration::from_secs(1), async {
            while PREVIEW_JOBS.available_permits() == 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert!(!spawn_previews(
            media.clone(),
            vec!["x".repeat(100_000)],
            &mut extra
        ));
        assert!(spawn_previews(media, names(), &mut extra));
        groups.push(extra);
        drop(blocked);
        for mut jobs in groups {
            while let Some(result) = jobs.join_next().await {
                assert!(result.is_ok());
            }
        }
        assert_eq!(PREVIEW_JOBS.available_permits(), 16);
        assert_eq!(PREVIEW_CONVERSIONS.available_permits(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
const MAX_SOUND_DATA_LEN: usize = crate::protocol::MAX_SOUND_BYTES.div_ceil(3) * 4 + 64;
/// Four full-size images, so a client asking for message pictures four at a time
/// is never cut off, and 64 of them cannot be asked for in one frame.
const MAX_BLOB_RESPONSE_BYTES: usize = crate::protocol::MAX_GUILD_UPLOAD_DATA_LEN + 1024;

fn broadcast_emojis(state: &crate::state::AppState, guild_id: Id) {
    let targets = state.guild_member_pubkeys(guild_id);
    let emojis = state.emojis_of(guild_id);
    state.deliver(targets, ServerMessage::GuildEmojis { guild_id, emojis });
}

/// Every voice state goes out through here (trap 30). `from` is the channel the
/// state was in before this change. Who can't see where it is now is sent one
/// only if they could see where it was, so nothing inside a hidden room reaches
/// them: not its changes, not its count, not an entry from outside any call.
fn send_voice_state(
    state: &crate::state::AppState,
    targets: Vec<String>,
    from: Option<Id>,
    vs: crate::protocol::VoiceState,
) {
    // None: not in a call. Some(None): a channel since deleted, which hides nothing.
    let room = |c: Option<Id>| c.map(|c| state.channel(c));
    let (now, before) = (room(vs.channel_id), room(from));
    let hidden =
        |r: &Option<Option<crate::protocol::Channel>>| matches!(r, Some(Some(c)) if c.is_hidden());
    if !hidden(&now) && !hidden(&before) {
        deliver_voice_state(state, targets, vs);
        return;
    }
    let sees = |who: &str, r: &Option<Option<crate::protocol::Channel>>| match r {
        None => false,
        Some(None) => true,
        Some(Some(c)) => state.can_see_channel(who, c),
    };
    let (mut told, mut masked) = (Vec::new(), Vec::new());
    for t in targets {
        let saw = sees(&t, &before);
        if t == vs.user_pubkey || sees(&t, &now) || (vs.channel_id.is_none() && saw) {
            told.push(t);
        } else if saw {
            masked.push(t);
        }
    }
    if !masked.is_empty() {
        let shown = crate::state::masked_voice_state(vs.clone());
        deliver_voice_state(state, masked, shown);
    }
    if !told.is_empty() {
        deliver_voice_state(state, told, vs);
    }
}

/// Everyone outside the call is told the state not speaking (`hears_speaking`).
fn deliver_voice_state(
    state: &crate::state::AppState,
    targets: Vec<String>,
    vs: crate::protocol::VoiceState,
) {
    if !vs.speaking {
        state.deliver(targets, ServerMessage::VoiceStateUpdate(vs));
        return;
    }
    let (inside, outside): (Vec<_>, Vec<_>) = targets
        .into_iter()
        .partition(|t| state.hears_speaking(t, &vs));
    if !outside.is_empty() {
        let quiet = crate::protocol::VoiceState {
            speaking: false,
            ..vs.clone()
        };
        state.deliver(outside, ServerMessage::VoiceStateUpdate(quiet));
    }
    if !inside.is_empty() {
        state.deliver(inside, ServerMessage::VoiceStateUpdate(vs));
    }
}

fn viewers_of(state: &crate::state::AppState, channel: &crate::protocol::Channel) -> Vec<String> {
    state
        .guild_member_pubkeys(channel.guild_id)
        .into_iter()
        .filter(|m| state.can_see_channel(m, channel))
        .collect()
}

type Sight = std::collections::HashMap<Id, std::collections::HashSet<String>>;

/// Who can see each channel that can be hidden, taken before a change so the
/// change can go out as channels appearing and disappearing.
fn channel_sight(state: &crate::state::AppState, guild_id: Id) -> Sight {
    let members = state.guild_member_pubkeys(guild_id);
    state
        .hideable_channels_of(guild_id)
        .into_iter()
        .map(|c| {
            let seen = members
                .iter()
                .filter(|m| state.can_see_channel(m, &c))
                .cloned()
                .collect();
            (c.id, seen)
        })
        .collect()
}

/// A channel appears, with who is in it, to whoever gained it, and disappears
/// for whoever lost it; anyone inside who lost it is taken out of the call.
fn apply_sight_change(
    ctx: &Arc<AppContext>,
    guild_id: Id,
    before: &Sight,
    changed_channel: Option<Id>,
) {
    let state = &ctx.state;
    let events_state = state.clone();
    tokio::spawn(async move { events_state.share_events(guild_id).await });
    let nobody = std::collections::HashSet::new();
    for (cid, now) in channel_sight(state, guild_id) {
        let Some(channel) = state.channel(cid) else {
            continue;
        };
        let was = before.get(&cid).unwrap_or(&nobody);
        let gained: Vec<String> = now.difference(was).cloned().collect();
        let lost: Vec<String> = was.difference(&now).cloned().collect();
        let occupants: Vec<crate::protocol::VoiceState> = state
            .voice_states_in(guild_id)
            .into_iter()
            .filter(|v| v.channel_id == Some(cid))
            .collect();
        if !gained.is_empty() {
            state.deliver(
                gained.clone(),
                ServerMessage::ChannelCreate(channel.clone()),
            );
            for vs in &occupants {
                state.deliver(gained.clone(), ServerMessage::VoiceStateUpdate(vs.clone()));
            }
            if channel.kind == crate::protocol::ChannelKind::Voice {
                state.deliver(
                    gained,
                    ServerMessage::ScreenShareState {
                        channel_id: cid,
                        sharers: state.screen_sharers_in(cid),
                    },
                );
            }
        }
        if !lost.is_empty() {
            if state.drop_from_channel_instances(cid, &lost) {
                share_instances(state, vec![cid]);
            }
            for vs in &occupants {
                if lost.contains(&vs.user_pubkey) {
                    let was_sharing = sharing_in(state, &vs.user_pubkey);
                    // Everyone who saw them inside, before the change or after; the
                    // rule in send_voice_state reads only the access as it is now.
                    if let Some(ended) =
                        state.end_voice(&vs.user_pubkey, |v| v.channel_id == Some(cid))
                    {
                        let told: Vec<String> = was.union(&now).cloned().collect();
                        state.deliver(told, ServerMessage::VoiceStateUpdate(ended.cleared));
                    }
                    if let Some((gid, c)) = was_sharing {
                        broadcast_screen_state(state, gid, c);
                    }
                    evict_from_call(ctx, &vs.user_pubkey, cid);
                } else {
                    let masked = crate::state::masked_voice_state(vs.clone());
                    state.deliver(lost.clone(), ServerMessage::VoiceStateUpdate(masked));
                }
            }
            state.deliver(
                lost,
                ServerMessage::ChannelDelete {
                    guild_id,
                    channel_id: cid,
                },
            );
        }
        if changed_channel == Some(cid) {
            let stayed: Vec<String> = now.intersection(was).cloned().collect();
            if !stayed.is_empty() {
                state.deliver(stayed, ServerMessage::ChannelUpdate(channel));
            }
        }
    }
}

/// Covers an app that doesn't hang up itself (frozen, crashed or modified). Being
/// in that channel again can only be a newer join, whose seats a rejoin must keep.
fn evict_from_call(ctx: &Arc<AppContext>, pubkey: &str, channel_id: Id) {
    let ctx = ctx.clone();
    let pubkey = pubkey.to_string();
    tokio::spawn(async move {
        let rejoined = || ctx.state.voice_channel_of(&pubkey) == Some(channel_id);
        let evicting = crate::livekit::evict_unless(&ctx.livekit, channel_id, &pubkey, rejoined);
        if tokio::time::timeout(EVICT_TIMEOUT, evicting).await.is_err() {
            tracing::warn!(%channel_id, "the SFU did not answer an eviction in time");
        }
    });
}

const EVICT_TIMEOUT: Duration = Duration::from_secs(5);

fn broadcast_sounds(state: &crate::state::AppState, guild_id: Id) {
    let targets = state.guild_member_pubkeys(guild_id);
    let sounds = state.sounds_of(guild_id);
    state.deliver(targets, ServerMessage::GuildSounds { guild_id, sounds });
}

fn sharing_in(state: &crate::state::AppState, pubkey: &str) -> Option<(Id, Id)> {
    let vs = state.voice_states.get(pubkey)?;
    if !vs.screen_sharing {
        return None;
    }
    vs.channel_id.map(|cid| (vs.guild_id, cid))
}

fn broadcast_screen_state(state: &crate::state::AppState, guild_id: Id, channel_id: Id) {
    let watching: Vec<_> = state
        .voice_states
        .iter()
        .filter(|vs| vs.channel_id == Some(channel_id))
        .flat_map(|vs| vs.screen_watching.clone())
        .collect();
    let stopped: Vec<_> = watching
        .into_iter()
        .filter(|pk| {
            !state
                .voice_states
                .get(pk)
                .is_some_and(|vs| vs.screen_sharing && vs.channel_id == Some(channel_id))
        })
        .collect();
    for pk in stopped {
        for vs in state.clear_screen_watchers(&pk) {
            send_voice_state(
                state,
                state.guild_member_pubkeys(vs.guild_id),
                vs.channel_id,
                vs,
            );
        }
    }
    let targets = match state.channel(channel_id) {
        Some(c) => viewers_of(state, &c),
        None => state.guild_member_pubkeys(guild_id),
    };
    state.deliver(
        targets,
        ServerMessage::ScreenShareState {
            channel_id,
            sharers: state.screen_sharers_in(channel_id),
        },
    );
}

fn broadcast_camera_state(state: &crate::state::AppState, channel_id: Id) {
    let watched: Vec<_> = state
        .voice_states
        .iter()
        .filter(|vs| vs.channel_id == Some(channel_id))
        .flat_map(|vs| vs.camera_watching.clone())
        .collect();
    let stopped: Vec<_> = watched
        .into_iter()
        .filter(|pk| {
            !state
                .voice_states
                .get(pk)
                .is_some_and(|vs| vs.camera_on && vs.channel_id == Some(channel_id))
        })
        .collect();
    for pk in stopped {
        for vs in state.clear_camera_watchers(&pk) {
            send_voice_state(
                state,
                state.guild_member_pubkeys(vs.guild_id),
                vs.channel_id,
                vs,
            );
        }
    }
}

/// A reaction is a short unicode string, cut rather than refused, or
/// `:code:` naming one of the channel's guild's emoji, refused when it does
/// not: a stored shortcode nobody can render is a pill of text forever.
fn reaction_emoji(
    state: &crate::state::AppState,
    channel_id: crate::protocol::Id,
    raw: &str,
) -> Option<String> {
    if let Some(code) = raw.strip_prefix(':').and_then(|r| r.strip_suffix(':'))
        && crate::protocol::valid_shortcode(code)
    {
        let gid = state.channel_guild(channel_id)?;
        return state
            .emojis_of(gid)
            .iter()
            .any(|e| e.shortcode == code)
            .then(|| raw.to_string());
    }
    Some(raw.chars().take(8).collect())
}

fn channel_audience(
    state: &crate::state::AppState,
    channel_id: crate::protocol::Id,
) -> Option<Vec<String>> {
    state
        .channel_guild(channel_id)
        .map(|gid| state.guild_member_pubkeys(gid))
}

fn sanitize_username(raw: &str) -> String {
    crate::protocol::canonical_username(raw)
}

const MAX_CLIENT_VERSION_BYTES: usize = 64;

fn sanitize_client_version(raw: &str) -> String {
    let mut out = String::with_capacity(MAX_CLIENT_VERSION_BYTES);
    for c in raw
        .trim()
        .chars()
        .filter(|c| !crate::protocol::unsafe_to_display(*c))
    {
        if out.len() + c.len_utf8() > MAX_CLIENT_VERSION_BYTES {
            break;
        }
        out.push(c);
    }
    out.truncate(out.trim_end().len());
    out.drain(..out.len() - out.trim_start().len());
    out
}

/// A DM or any channel with no guild grants a bot nothing: installs are
/// per-guild, and there is no guild here to have been installed in.
fn bot_has_intent(
    state: &crate::state::AppState,
    channel_id: crate::protocol::Id,
    bot_pubkey: &str,
    intent: Intent,
) -> bool {
    state
        .channel_guild(channel_id)
        .and_then(|gid| state.bot_install(gid, bot_pubkey))
        .is_some_and(|i| i.has_intent(intent))
}

fn bot_can(
    state: &crate::state::AppState,
    channel_id: crate::protocol::Id,
    bot_pubkey: &str,
    perm: Permission,
) -> bool {
    state
        .channel_guild(channel_id)
        .and_then(|gid| state.bot_install(gid, bot_pubkey))
        .map(|i| i.has_permission(perm))
        .unwrap_or(false)
}

/// Every channel frame goes to `viewers_of` (trap 30); an app's bot also hears
/// the instances of its own activity, wherever it can see.
fn share_instances(state: &crate::state::AppState, channels: Vec<Id>) {
    for channel_id in channels {
        let Some(channel) = state.channel(channel_id) else {
            continue;
        };
        let instances = state.instances_in(channel_id);
        let mut to = viewers_of(state, &channel);
        to.extend(
            instances
                .iter()
                .filter_map(|i| crate::state::AppState::instance_bot(i).map(str::to_string)),
        );
        to.sort_unstable();
        to.dedup();
        state.deliver(
            to,
            ServerMessage::ActivityInstances {
                channel_id,
                instances,
            },
        );
    }
}

/// An online app delivers its own bundle, so an admin uploads nothing.
fn ask_for_bundles(state: &crate::state::AppState, bot_pubkey: &str) {
    for sha256 in state.bundles_wanted(bot_pubkey) {
        state.deliver(
            vec![bot_pubkey.to_string()],
            ServerMessage::BundleWanted { sha256 },
        );
    }
}

/// Managers see the installs, everyone sees the activities they can open.
pub(crate) fn announce_seat(
    ctx: &Arc<AppContext>,
    guild_id: crate::protocol::Id,
    bot_pubkey: &str,
    seat: crate::store::Seat,
) {
    let state = &ctx.state;
    let targets = state.guild_member_pubkeys(guild_id);
    match seat {
        crate::store::Seat::Unchanged => {}
        crate::store::Seat::Taken(member) => {
            state.deliver(targets, ServerMessage::MemberJoin(member))
        }
        crate::store::Seat::Vacated(ended) => {
            state.deliver(
                targets.clone(),
                ServerMessage::MemberRemove {
                    guild_id,
                    user_pubkey: bot_pubkey.to_string(),
                },
            );
            let Some(ended) = ended else { return };
            if let Some(channel) = ended.previous.channel_id {
                evict_from_call(ctx, bot_pubkey, channel);
            }
            let mut vs_targets = targets;
            vs_targets.push(bot_pubkey.to_string());
            send_voice_state(state, vs_targets, ended.previous.channel_id, ended.cleared);
            if let (true, Some(channel)) =
                (ended.previous.screen_sharing, ended.previous.channel_id)
            {
                broadcast_screen_state(state, guild_id, channel);
            }
        }
    }
}

pub(crate) fn announce_install(
    ctx: &Arc<AppContext>,
    guild_id: crate::protocol::Id,
    bot_pubkey: &str,
    seat: crate::store::Seat,
) {
    announce_seat(ctx, guild_id, bot_pubkey, seat);
    if let Some(set) = ctx.state.commands_of(bot_pubkey) {
        let targets = ctx.state.guild_member_pubkeys(guild_id);
        ctx.state.deliver(targets, ServerMessage::BotCommands(set));
    }
    share_guild_apps(&ctx.state, guild_id);
    ask_for_bundles(&ctx.state, bot_pubkey);
}

pub(crate) fn announce_uninstall(
    ctx: &Arc<AppContext>,
    guild_id: crate::protocol::Id,
    bot_pubkey: &str,
    seat: crate::store::Seat,
) {
    announce_seat(ctx, guild_id, bot_pubkey, seat);
    let targets = ctx.state.guild_member_pubkeys(guild_id);
    ctx.state.deliver(
        targets,
        ServerMessage::GuildActivities {
            guild_id,
            activities: ctx.state.guild_activities(guild_id),
        },
    );
    share_instances(&ctx.state, ctx.state.prune_instances());
    share_guild_apps(&ctx.state, guild_id);
    let remaining = ctx
        .state
        .bot_guilds(bot_pubkey)
        .into_iter()
        .map(|i| i.guild_id)
        .collect();
    ctx.state.deliver(
        vec![bot_pubkey.to_string()],
        ServerMessage::AppUninstalled {
            guild_id,
            remaining,
        },
    );
}

pub(crate) fn share_guild_apps(state: &crate::state::AppState, guild_id: crate::protocol::Id) {
    let (curators, lists) = state.guild_blocklists(guild_id);
    state.deliver(
        state.guild_managers(guild_id),
        ServerMessage::GuildBlocklists {
            guild_id,
            curators,
            lists,
        },
    );
    state.deliver(
        state.guild_managers(guild_id),
        ServerMessage::GuildIntegrations {
            guild_id,
            bots: state.guild_installs(guild_id),
        },
    );
    state.deliver(
        state.guild_member_pubkeys(guild_id),
        ServerMessage::GuildActivities {
            guild_id,
            activities: state.guild_activities(guild_id),
        },
    );
}

/// Everything a message says, for a bot installed without the content
/// intent: a reply quotes its parent and a file's name is text too.
fn withhold_content(m: &mut crate::protocol::Message) {
    m.content.clear();
    m.poll = None;
    m.image = None;
    m.image_metadata = None;
    m.attachment = None;
    if let Some(reply) = &mut m.reply_to {
        reply.excerpt.clear();
    }
}

fn filter_for_bot(
    state: &crate::state::AppState,
    bot_pubkey: &str,
    msg: &ServerMessage,
) -> Option<ServerMessage> {
    match msg {
        ServerMessage::MessageCreate(m) => {
            let gid = state.channel_guild(m.channel_id)?;
            let install = state.bot_install(gid, bot_pubkey)?;
            if !install.has_intent(Intent::GuildMessages) || !install.access.reads(m.channel_id) {
                return None;
            }
            // An agent spends its runner's money: only those allowed to use it reach it.
            if install.app.as_ref().is_some_and(|a| a.agent.is_some())
                && !state.may_use_app(&install, &m.author.pubkey)
            {
                return None;
            }
            let mut m = m.clone();
            if !install.has_intent(Intent::MessageContent) {
                withhold_content(&mut m);
            }
            Some(ServerMessage::MessageCreate(m))
        }
        ServerMessage::ReactionUpdate { channel_id, .. } => {
            let gid = state.channel_guild(*channel_id)?;
            let install = state.bot_install(gid, bot_pubkey)?;
            (install.has_intent(Intent::Reactions) && install.access.reads(*channel_id))
                .then(|| msg.clone())
        }
        ServerMessage::MemberJoin(member) => {
            let install = state.bot_install(member.guild_id, bot_pubkey)?;
            install.has_intent(Intent::Members).then(|| msg.clone())
        }
        ServerMessage::MemberLeave { guild_id, .. } => {
            let install = state.bot_install(*guild_id, bot_pubkey)?;
            install.has_intent(Intent::Members).then(|| msg.clone())
        }
        ServerMessage::MemberUpdate(member) => {
            let install = state.bot_install(member.guild_id, bot_pubkey)?;
            install.has_intent(Intent::Members).then(|| msg.clone())
        }
        ServerMessage::MemberRemove { guild_id, .. } => {
            let install = state.bot_install(*guild_id, bot_pubkey)?;
            install.has_intent(Intent::Members).then(|| msg.clone())
        }
        ServerMessage::MessageUpdate {
            channel_id,
            message_id,
            content,
            edited_at,
        } => {
            let gid = state.channel_guild(*channel_id)?;
            let install = state.bot_install(gid, bot_pubkey)?;
            if !install.has_intent(Intent::GuildMessages) || !install.access.reads(*channel_id) {
                return None;
            }
            Some(ServerMessage::MessageUpdate {
                channel_id: *channel_id,
                message_id: *message_id,
                content: if install.has_intent(Intent::MessageContent) {
                    content.clone()
                } else {
                    String::new()
                },
                edited_at: *edited_at,
            })
        }
        ServerMessage::PollUpdate { channel_id, .. } => {
            let gid = state.channel_guild(*channel_id)?;
            let install = state.bot_install(gid, bot_pubkey)?;
            (install.has_intent(Intent::GuildMessages)
                && install.has_intent(Intent::MessageContent)
                && install.access.reads(*channel_id))
            .then(|| msg.clone())
        }
        ServerMessage::MessageDelete { channel_id, .. } => {
            let gid = state.channel_guild(*channel_id)?;
            let install = state.bot_install(gid, bot_pubkey)?;
            install
                .has_intent(Intent::GuildMessages)
                .then(|| msg.clone())
        }
        ServerMessage::ChannelCreate(ch) | ServerMessage::ChannelUpdate(ch) => state
            .bot_install(ch.guild_id, bot_pubkey)
            .map(|_| msg.clone()),
        ServerMessage::ChannelDelete { guild_id, .. } => state
            .bot_install(*guild_id, bot_pubkey)
            .map(|_| msg.clone()),
        ServerMessage::CommandInvoked(inv) => state
            .bot_install(inv.guild_id, bot_pubkey)
            .map(|_| msg.clone()),
        ServerMessage::ActivityInstances {
            channel_id,
            instances,
        } => {
            let mine: Vec<_> = instances
                .iter()
                .filter(|i| i.app == bot_pubkey)
                .cloned()
                .collect();
            Some(ServerMessage::ActivityInstances {
                channel_id: *channel_id,
                instances: mine,
            })
        }
        ServerMessage::ActivityEvent { .. }
        | ServerMessage::CommandResponse { .. }
        | ServerMessage::BundleWanted { .. }
        | ServerMessage::AppUninstalled { .. } => Some(msg.clone()),
        ServerMessage::Error { .. } => Some(msg.clone()),
        _ => None,
    }
}

async fn deliver_join<S>(
    state: &crate::state::AppState,
    ws_tx: &mut S,
    joiner: &User,
    bundle: (
        crate::protocol::Guild,
        Vec<crate::protocol::Channel>,
        Vec<Member>,
        Vec<crate::protocol::Role>,
    ),
) -> Result<(), ()>
where
    S: SinkExt<WsMessage, Error = axum::Error> + Unpin,
{
    let (guild, mut channels, members, roles) = bundle;
    let guild_id = guild.id;
    channels.retain(|c| state.can_see_channel(&joiner.pubkey, c));
    tracing::info!(%guild_id, by = ?joiner.username, "guild joined");

    let mut targets = state.guild_member_pubkeys(guild_id);
    targets.retain(|p| p != &joiner.pubkey);
    state.deliver(
        targets,
        ServerMessage::MemberJoin(state.stamp_xp(Member {
            user: joiner.clone(),
            guild_id,
            online: true,
            mobile: false,
            bot: false,
            roles: Vec::new(),
            xp: state.xp_of(guild_id, &joiner.pubkey),
            look: Default::default(),
            agent: None,
            reads: None,
        })),
    );
    let emojis = state.emojis_of(guild_id);
    let sounds = state.sounds_of(guild_id);
    let voice_states: Vec<crate::protocol::VoiceState> = state
        .voice_states_in(guild_id)
        .into_iter()
        .filter_map(|v| state.voice_state_seen_by(&joiner.pubkey, v))
        .collect();
    let latest_messages = state.latest_messages(&channels).await;
    if send(
        ws_tx,
        &ServerMessage::GuildJoined {
            guild,
            channels,
            members,
            roles,
            emojis,
            sounds,
            voice_states,
            latest_messages,
        },
    )
    .await
    .is_err()
    {
        return Err(());
    }
    for set in state.commands_for_guilds(&[guild_id]) {
        if send(ws_tx, &ServerMessage::BotCommands(set)).await.is_err() {
            return Err(());
        }
    }
    if let Some(updated) = state.note_join_and_maybe_panic(guild_id).await {
        let members = state.guild_member_pubkeys(guild_id);
        state.deliver(members, ServerMessage::GuildUpdate(updated));
    }
    Ok(())
}

/// About a million hashes: well under a second for a joiner, a thousand times
/// that for a raid of a thousand identities.
const POW_BITS: u32 = 20;

/// The connection's own nonce is in the challenge, so the work cannot be done
/// before dialing and a solved answer dies with the socket it was solved on —
/// a ban and a rejoin on the same key start from zero.
fn pow_challenge(guild_id: crate::protocol::Id, pubkey: &str, conn_nonce: &str) -> String {
    format!("{guild_id}:{pubkey}:{conn_nonce}")
}

fn pow_ok(challenge: &str, nonce: &str, bits: u32) -> bool {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(challenge.as_bytes());
    h.update(nonce.as_bytes());
    let digest = h.finalize();
    let mut seen = 0u32;
    for byte in digest {
        if byte == 0 {
            seen += 8;
            continue;
        }
        seen += byte.leading_zeros();
        break;
    }
    seen >= bits
}

#[allow(clippy::large_enum_variant)]
enum Gate {
    Proceed,
    Challenge(ServerMessage),
    Reject(String),
}

fn check_join_gate(
    state: &crate::state::AppState,
    guild_id: crate::protocol::Id,
    pubkey: &str,
    accept: bool,
    pow_nonce: Option<&str>,
    invite_code: Option<String>,
    conn_nonce: &str,
) -> Gate {
    use crate::protocol::JoinGate;
    if state.is_guild_member(guild_id, pubkey) {
        return Gate::Proceed;
    }
    let Some((guild_name, gate, rules, panic)) = state.join_requirements(guild_id) else {
        return Gate::Proceed; // unknown guild — the join call will 404
    };
    if panic {
        return Gate::Reject("this server is in anti-raid lockdown — try again later".into());
    }
    match gate {
        JoinGate::Open => Gate::Proceed,
        JoinGate::Rules => {
            if accept {
                Gate::Proceed
            } else {
                Gate::Challenge(ServerMessage::JoinChallenge {
                    guild_id,
                    guild_name: Some(guild_name),
                    gate,
                    rules,
                    pow_challenge: None,
                    pow_difficulty: None,
                    invite_code,
                })
            }
        }
        JoinGate::Pow => {
            let challenge = pow_challenge(guild_id, pubkey, conn_nonce);
            let solved = pow_nonce
                .map(|n| pow_ok(&challenge, n, POW_BITS))
                .unwrap_or(false);
            if solved {
                Gate::Proceed
            } else {
                Gate::Challenge(ServerMessage::JoinChallenge {
                    guild_id,
                    guild_name: Some(guild_name),
                    gate,
                    rules: None,
                    pow_challenge: Some(challenge),
                    pow_difficulty: Some(POW_BITS),
                    invite_code,
                })
            }
        }
    }
}

struct RateLimiter {
    hits: VecDeque<Instant>,
    limit: usize,
    window: Duration,
}

impl RateLimiter {
    fn new(limit: usize, window: Duration) -> Self {
        Self {
            hits: VecDeque::new(),
            limit,
            window,
        }
    }

    fn allow(&mut self) -> bool {
        let now = Instant::now();
        while let Some(front) = self.hits.front() {
            if now.duration_since(*front) > self.window {
                self.hits.pop_front();
            } else {
                break;
            }
        }
        if self.hits.len() >= self.limit {
            return false;
        }
        self.hits.push_back(now);
        true
    }
}

#[cfg(test)]
#[path = "handshake_tests.rs"]
mod handshake_tests;

#[cfg(test)]
#[path = "voice_ownership_tests.rs"]
mod voice_ownership_tests;

#[cfg(test)]
mod tests {
    #[test]
    fn emoji_payload_boundaries_and_non_images() {
        let prefix = "data:image/png;base64,";
        for len in [super::MAX_EMOJI_DATA_LEN - 1, super::MAX_EMOJI_DATA_LEN] {
            let image = format!("{prefix}{}", "A".repeat(len - prefix.len()));
            assert!(super::valid_emoji_payload(&image), "length {len}");
        }
        let oversized = format!(
            "{prefix}{}",
            "A".repeat(super::MAX_EMOJI_DATA_LEN + 1 - prefix.len())
        );
        assert!(!super::valid_emoji_payload(&oversized));
        assert!(!super::valid_emoji_payload("data:text/html;base64,AAAA"));
    }

    use super::{
        MAX_CLIENT_VERSION_BYTES, RATE_WINDOW, RateLimiter, WRITE_LIMIT, sanitize_client_version,
    };
    use std::time::{Duration, Instant};

    #[tokio::test]
    async fn invite_challenges_carry_the_guild_name_for_rules_and_pow() {
        use crate::media::{DEFAULT_MAX_BYTES, MediaStore};
        use crate::protocol::{JoinGate, ServerMessage, User};
        use crate::state::AppState;
        use crate::store::Store;

        let dir =
            std::env::temp_dir().join(format!("discordia-join-name-{}", uuid::Uuid::new_v4()));
        let store = Store::open_in(&dir).await.unwrap();
        let media = MediaStore::open(dir.join("media"), DEFAULT_MAX_BYTES).unwrap();
        let state = AppState::load_or_seed(store, media, Default::default())
            .await
            .unwrap();
        let owner = User {
            pubkey: "owner".into(),
            username: "Owner".into(),
        };
        let (guild, _, _, _) = state
            .create_guild("Private community", None, &owner)
            .await
            .unwrap();
        for gate in [JoinGate::Rules, JoinGate::Pow] {
            state
                .set_join_gate(guild.id, gate, Some("Be nice.".into()), &owner.pubkey)
                .await
                .unwrap();
            let super::Gate::Challenge(ServerMessage::JoinChallenge {
                guild_id,
                guild_name,
                invite_code,
                gate: actual_gate,
                ..
            }) = super::check_join_gate(
                &state,
                guild.id,
                "guest",
                false,
                None,
                Some("private-invite".into()),
                "connection-nonce",
            )
            else {
                panic!("expected join challenge")
            };
            assert_eq!(guild_id, guild.id);
            assert_eq!(guild_name.as_deref(), Some("Private community"));
            assert_eq!(invite_code.as_deref(), Some("private-invite"));
            assert_eq!(actual_gate, gate);
        }
    }

    #[test]
    fn a_full_window_is_admitted_and_the_next_hit_is_not() {
        let mut limiter = RateLimiter::new(WRITE_LIMIT, RATE_WINDOW);
        for i in 0..WRITE_LIMIT {
            assert!(limiter.allow(), "hit {i} is inside the window");
        }
        assert!(
            !limiter.allow(),
            "the hit past the limit must be refused, not admitted"
        );
    }

    #[test]
    fn a_hit_older_than_the_window_stops_counting() {
        let mut limiter = RateLimiter::new(WRITE_LIMIT, RATE_WINDOW);
        let expired = Instant::now() - RATE_WINDOW - Duration::from_secs(1);
        for _ in 0..WRITE_LIMIT {
            limiter.hits.push_back(expired);
        }
        assert!(
            limiter.allow(),
            "a window full of expired hits must not block a fresh one"
        );
        assert_eq!(
            limiter.hits.len(),
            1,
            "the expired hits should have been evicted, not merely ignored"
        );
    }

    #[test]
    fn a_version_cannot_forge_a_log_line() {
        let forged = "v1.0\nINFO identified user=admin pubkey=deadbeef version=v1.0";
        let clean = sanitize_client_version(forged);
        assert!(!clean.contains('\n'), "newline survived: {clean:?}");
        assert!(!clean.contains('\r'));
        assert!(
            !clean.chars().any(|c| c.is_control()),
            "a control character survived: {clean:?}"
        );

        for sep in ['\u{2028}', '\u{2029}'] {
            let forged = format!("v1.0{sep}INFO identified user=admin");
            let clean = sanitize_client_version(&forged);
            assert!(
                !clean.contains(sep),
                "U+{:04X} survived: {clean:?}",
                sep as u32
            );
        }
        assert!(clean.starts_with("v1.0"));
    }

    #[test]
    fn a_version_is_capped() {
        let long = "a".repeat(10_000);
        assert_eq!(
            sanitize_client_version(&long).len(),
            MAX_CLIENT_VERSION_BYTES
        );
    }

    #[test]
    fn control_characters_do_not_consume_the_cap() {
        let padded = format!(
            "{}v0.1.0-pre.223",
            "\u{0}".repeat(MAX_CLIENT_VERSION_BYTES * 2)
        );
        assert_eq!(sanitize_client_version(&padded), "v0.1.0-pre.223");

        let interior = format!("v0.1.0{}pre.223", "\n".repeat(MAX_CLIENT_VERSION_BYTES * 2));
        assert_eq!(sanitize_client_version(&interior), "v0.1.0pre.223");
    }

    #[test]
    fn filtering_does_not_leave_exposed_padding() {
        assert_eq!(sanitize_client_version("\u{0} v0.1.0 \u{0}"), "v0.1.0");
    }

    #[test]
    fn the_cap_counts_bytes_not_characters() {
        let wide = "🙂".repeat(1000);
        let clean = sanitize_client_version(&wide);
        assert!(
            clean.len() <= MAX_CLIENT_VERSION_BYTES,
            "{} bytes, over the {MAX_CLIENT_VERSION_BYTES}-byte budget",
            clean.len()
        );
        assert_eq!(clean.chars().count(), MAX_CLIENT_VERSION_BYTES / 4);
    }

    #[test]
    fn real_versions_survive_unchanged() {
        for v in ["v0.1.0-pre.223", "0.1.0-dev+a1b2c3d", "bot-sdk/0.1.0"] {
            assert_eq!(sanitize_client_version(v), v);
        }
        assert_eq!(sanitize_client_version("   "), "");
    }
}
