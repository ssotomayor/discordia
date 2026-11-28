use dioxus::html::HasFileData;
use dioxus::prelude::*;
use dioxus_grid_layout::NoDrag;
use serde_json::Value;

use crate::identity::discriminator;
use crate::protocol::{ClientMessage, GuildEmoji, Id, Message};
use crate::state::{use_app_state, use_gateway};

/// Named so `:fi` can offer 🔥. Names follow the usual shortcode set.
#[rustfmt::skip]
/// Every emoji in Unicode 14 and earlier, in CLDR order, as `(glyph, name)`:
/// later ones draw as empty boxes on Android 12L and macOS 12, which we support.
pub(crate) static EMOJIS: std::sync::LazyLock<Vec<(&'static str, &'static str)>> =
    std::sync::LazyLock::new(|| EMOJI_TABLE.iter().map(|(e, n, _)| (*e, *n)).collect());

/// Where each CLDR group starts and ends in `EMOJIS`.
static EMOJI_GROUPS: std::sync::LazyLock<Vec<(emojis::Group, std::ops::Range<usize>)>> =
    std::sync::LazyLock::new(|| {
        let mut out: Vec<(emojis::Group, std::ops::Range<usize>)> = Vec::new();
        for (i, (_, _, group)) in EMOJI_TABLE.iter().enumerate() {
            match out.last_mut() {
                Some((g, range)) if g == group => range.end = i + 1,
                _ => out.push((*group, i..i + 1)),
            }
        }
        out
    });

static EMOJI_TABLE: std::sync::LazyLock<Vec<(&'static str, &'static str, emojis::Group)>> =
    std::sync::LazyLock::new(|| {
        let mut seen = std::collections::HashSet::new();
        emojis::iter()
            .filter(|e| e.unicode_version() <= emojis::UnicodeVersion::new(14, 0))
            .filter_map(|e| {
                // A name is a list key and a search term, so it must be unique.
                let name = e
                    .shortcodes()
                    .find(|c| {
                        c.len() >= 2
                            && c.chars()
                                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                    })
                    .or(e.shortcode())?;
                seen.insert(name).then_some((e.as_str(), name, e.group()))
            })
            .collect()
    });

fn emoji_group_label(group: emojis::Group) -> &'static str {
    use emojis::Group;
    match group {
        Group::SmileysAndEmotion => "Smileys & emotion",
        Group::PeopleAndBody => "People & body",
        Group::AnimalsAndNature => "Animals & nature",
        Group::FoodAndDrink => "Food & drink",
        Group::TravelAndPlaces => "Travel & places",
        Group::Activities => "Activities",
        Group::Objects => "Objects",
        Group::Symbols => "Symbols",
        Group::Flags => "Flags",
    }
}

fn emoji_group_glyph(group: emojis::Group) -> &'static str {
    use emojis::Group;
    match group {
        Group::SmileysAndEmotion => "😀",
        Group::PeopleAndBody => "👋",
        Group::AnimalsAndNature => "🐻",
        Group::FoodAndDrink => "🍔",
        Group::TravelAndPlaces => "🚗",
        Group::Activities => "⚽",
        Group::Objects => "💡",
        Group::Symbols => "🔣",
        Group::Flags => "🏁",
    }
}

/// Marks the rail button whose section is at the top of the scroller.
const EMOJI_RAIL_JS: &str = r#"
(function (pid) {
  const scroller = document.getElementById(pid + '-scroll');
  const rail = document.getElementById(pid + '-rail');
  if (!scroller || !rail || scroller.__dxfRail) return;
  scroller.__dxfRail = true;
  let frame = 0;
  const mark = () => {
    frame = 0;
    let active = null;
    for (const s of scroller.querySelectorAll('[data-emoji-section]')) {
      if (s.offsetTop > scroller.scrollTop + 8) break;
      active = s.dataset.emojiSection;
    }
    for (const b of rail.querySelectorAll('[data-emoji-target]')) {
      b.toggleAttribute('data-active', b.dataset.emojiTarget === active);
    }
  };
  const soon = () => { if (!frame) frame = requestAnimationFrame(mark); };
  scroller.addEventListener('scroll', soon, { passive: true });
  new MutationObserver(soon).observe(scroller, { childList: true });
  mark();
})
"#;

/// Waits for a section that may not be mounted yet, then puts it at the top.
const EMOJI_JUMP_JS: &str = r#"
(function (pid, target) {
  let tries = 0;
  const go = () => {
    const scroller = document.getElementById(pid + '-scroll');
    const s = scroller && scroller.querySelector('[data-emoji-section="' + target + '"]');
    if (s) { scroller.scrollTop = s.offsetTop; return; }
    if (++tries < 60) requestAnimationFrame(go);
  };
  go();
})
"#;

const QUICK_REACTIONS: &[&str] = &["👍", "❤️", "😂", "🎉", "🔥", "👀", "🙏", "✅"];

const GROUP_WINDOW_SECS: i64 = 300;

const SCROLL_JS: &str = r#"
return (async function () {
  if (window.__dxfChatScrollOff) window.__dxfChatScrollOff();
  let node = null, content, channel, following = true, lastTop = 0, lastHeight = 0, anchor = null;
  let alive = true, wake = null, frame = null, intent = 0, dragging = false, opening = null;
  // Where each conversation was left, for the session: none means its bottom.
  const saved = window.__dxfChatScrollSaved || (window.__dxfChatScrollSaved = new Map());
  // Both callbacks run after layout and before paint, so a correction made in
  // them is never seen; a round trip through Rust always showed a frame first.
  const resize = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(() => settle()) : null;
  const switched = typeof MutationObserver !== 'undefined' ? new MutationObserver(() => settle()) : null;
  const edge = () => node.getBoundingClientRect().top;
  const bind = () => {
    const el = document.getElementById('dxf-chat-scroll');
    if (!el) return false;
    if (el !== node) {
      if (node) for (const name in inputs) node.removeEventListener(name, inputs[name]);
      node = el; content = undefined; channel = undefined;
      for (const name in inputs) node.addEventListener(name, inputs[name], { passive: true });
      if (switched) {
        switched.disconnect();
        switched.observe(node, { attributes: true, attributeFilter: ['data-chat-channel'] });
      }
    }
    const inner = document.getElementById('dxf-chat-content');
    if (inner !== content) {
      content = inner;
      if (resize) { resize.disconnect(); resize.observe(node); if (inner) resize.observe(inner); }
    }
    return true;
  };
  const capture = () => {
    let items = node.querySelectorAll('[data-chat-row]');
    if (!items.length) items = node.querySelectorAll('[data-chat-page]');
    const top = edge();
    let lo = 0, hi = items.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (items[mid].getBoundingClientRect().bottom > top) hi = mid; else lo = mid + 1;
    }
    const el = items[lo];
    if (!el) return null;
    const key = el.dataset.chatRow ? '[data-chat-row="' + el.dataset.chatRow + '"]'
      : '[data-chat-page="' + el.dataset.chatPage + '"]';
    const at = el.getBoundingClientRect().top - top + node.scrollTop;
    const page = el.closest ? el.closest('[data-chat-page]') : null;
    return { el, key, at, page: page && '[data-chat-page="' + page.dataset.chatPage + '"]',
      inPage: page ? at - (page.getBoundingClientRect().top - top + node.scrollTop) : 0 };
  };
  const position = el => el.getBoundingClientRect().top - edge() + node.scrollTop;
  const keep = () => {
    if (channel === undefined || channel === null || opening) return;
    if (following || !anchor) saved.delete(channel);
    else saved.set(channel, { key: anchor.key, page: anchor.page, inPage: anchor.inPage,
      offset: anchor.at - lastTop });
  };
  // Pinned until messages are there; then the first unread, else where it was
  // left, else the bottom.
  const place = () => {
    if (!node.querySelector('[data-chat-row]')) return false;
    const divider = node.querySelector('[data-chat-unread]');
    const left = opening.saved;
    const row = !divider && left ? node.querySelector(left.key) : null;
    const page = !divider && left && !row && left.page ? node.querySelector(left.page) : null;
    if (divider) node.scrollTop = position(divider) - node.clientHeight / 4;
    else if (row) node.scrollTop = position(row) - left.offset;
    else if (page) node.scrollTop = position(page) + left.inPage - left.offset;
    else node.scrollTop = node.scrollHeight;
    following = node.scrollHeight - node.scrollTop - node.clientHeight <= 2;
    return true;
  };
  // How far the reading line moved in the content: layout, never scrolling.
  const drift = () => {
    if (!anchor) return 0;
    const el = anchor.el.isConnected ? anchor.el : node.querySelector(anchor.key);
    return el ? el.getBoundingClientRect().top - edge() + node.scrollTop - anchor.at : 0;
  };
  const hold = () => {
    const by = drift();
    if (Math.abs(by) > 0.5) node.scrollTop += by;
  };
  const report = () => {
    if (frame !== null) return;
    frame = requestAnimationFrame(() => {
      frame = null;
      if (!alive || !node) return;
      const top = edge();
      const pages = Array.from(node.querySelectorAll('[data-chat-page]'), page => {
        const bounds = page.getBoundingClientRect();
        return { id: page.dataset.chatPage, top: bounds.top - top, height: bounds.height };
      });
      dioxus.send({ channel, viewport: node.clientHeight, pages });
    });
  };
  const settle = () => {
    if (!alive || !bind() || !node.clientHeight) return;
    const cid = node.dataset.chatChannel || null;
    if (cid !== channel) {
      keep();
      channel = cid; following = true; anchor = null;
      opening = cid === null ? null : { saved: saved.get(cid) || null };
    }
    if (opening) { if (place()) opening = null; else node.scrollTop = node.scrollHeight; }
    else if (following) node.scrollTop = node.scrollHeight;
    else hold();
    lastTop = node.scrollTop;
    lastHeight = node.scrollHeight;
    anchor = capture();
    report();
  };
  // Content shrinking clamps the scroller up too, and an image loading before
  // this event then reads as a reader far above: only a person leaves the bottom.
  const onScroll = () => {
    if (!alive || !node || !node.clientHeight) return;
    const top = node.scrollTop, height = node.scrollHeight;
    const gap = height - top - node.clientHeight;
    const meant = top < lastTop - 1
      && (dragging || Date.now() - intent < 400 || Math.abs(height - lastHeight) < 1);
    if (meant) opening = null;
    const was = following;
    following = gap <= 2 || (following && !meant);
    if (following && !meant && gap > 1) node.scrollTop = node.scrollHeight;
    else if (!was && !following) hold();
    lastTop = node.scrollTop;
    lastHeight = node.scrollHeight;
    anchor = capture();
    report();
  };
  const reach = () => { intent = Date.now(); };
  const inputs = {
    scroll: onScroll,
    wheel: e => { if (e.deltaY < 0) reach(); },
    touchmove: reach,
    keydown: e => { if (['PageUp', 'ArrowUp', 'Home'].includes(e.key) && !e.target.isContentEditable) reach(); },
    pointerdown: e => { if (e.target === node || e.button === 1) dragging = true; },
  };
  const release = () => { dragging = false; };
  const off = () => {
    keep();
    alive = false;
    if (wake) wake();
    if (frame !== null) cancelAnimationFrame(frame);
    if (resize) resize.disconnect();
    if (switched) switched.disconnect();
    if (node) for (const name in inputs) node.removeEventListener(name, inputs[name]);
    window.removeEventListener('pointerup', release);
    window.removeEventListener('pointercancel', release);
    window.__dxfChatScrollMeasure = null;
    window.__dxfChatScrollLeave = null;
    window.__dxfChatScrollFollow = null;
    window.__dxfChatScrollOff = null;
  };
  window.addEventListener('pointerup', release);
  window.addEventListener('pointercancel', release);
  window.__dxfChatScrollMeasure = settle;
  window.__dxfChatScrollLeave = () => { opening = null; following = false; reach(); };
  window.__dxfChatScrollFollow = () => { opening = null; following = true; settle(); };
  window.__dxfChatScrollOff = off;
  dioxus.send(true);
  settle();
  try {
    await new Promise(resolve => { wake = resolve; dioxus.recv().then(resolve, resolve); });
  } finally {
    if (window.__dxfChatScrollOff === off) off();
  }
})();
"#;

const PASTE_JS: &str = r#"
(function () {
  window.__dxfPasteSink = function () { try { dioxus.send({k: 'paste'}); } catch (_) {} };
  if (window.__dxfPasteWired) return;
  window.__dxfPasteWired = true;
  document.addEventListener('paste', function (e) {
    if (!e.target.closest || !e.target.closest('#dxf-chat-drop')) return;
    var items = (e.clipboardData && e.clipboardData.items) || [];
    for (var i = 0; i < items.length; i++) {
      if (items[i].kind === 'file' && items[i].type.indexOf('image/') === 0) {
        e.preventDefault();
        window.__dxfPasteSink();
        return;
      }
    }
  });
})();
"#;

#[derive(Clone)]
struct PendingImage {
    url: String,
    name: Option<String>,
}

/// Who reacted, for the pill's hover label: names resolved now (trap 8), you first.
fn reactors(state: &crate::state::AppState, users: &[String], me: Option<&str>) -> String {
    const SHOWN: usize = 12;
    let mut names = Vec::new();
    if me.is_some_and(|me| users.iter().any(|u| u == me)) {
        names.push(crate::i18n::text("You", &[]));
    }
    let others = users.iter().filter(|u| Some(u.as_str()) != me);
    names.extend(
        others
            .take(SHOWN.saturating_sub(names.len()))
            .map(|u| state.display_name(u)),
    );
    let rest = users.len().saturating_sub(names.len());
    let list = names.join(", ");
    if rest == 0 {
        list
    } else {
        crate::i18n::text("{0} and {1} others", &[list, rest.to_string()])
    }
}

fn upload_limit(state: &crate::state::AppState, channel_id: Id) -> usize {
    if state.dm_of(channel_id).is_some() {
        return crate::chat_image::MAX_DM_BYTES;
    }
    state
        .channels
        .iter()
        .find(|c| c.id == channel_id)
        .map(|c| state.file_policy(c.guild_id))
        .unwrap_or_default()
        .max_bytes
        .min(crate::protocol::MAX_GUILD_UPLOAD_BYTES as u64) as usize
}

/// A dropped file: its path, and its bytes if they could be read during the drop.
type Dropped = (std::path::PathBuf, Option<std::sync::Arc<Vec<u8>>>);

fn load_attachment(
    dropped: Option<Dropped>,
    max_bytes: usize,
    mut pending: Signal<Option<PendingImage>>,
    mut error: Signal<Option<String>>,
    mut generation: Signal<u64>,
    mut loading: Signal<bool>,
) {
    // A held Ctrl+V asks thirty times a second, and each read holds the picture twice over.
    if *loading.peek() {
        return;
    }
    loading.set(true);
    let request = generation.peek().wrapping_add(1);
    generation.set(request);
    spawn(async move {
        let name = dropped
            .as_ref()
            .and_then(|(p, _)| p.file_name())
            .map(|name| name.to_string_lossy().into_owned());
        let result = tokio::task::spawn_blocking(move || match dropped {
            Some((_, Some(bytes))) => crate::chat_image::attach_dropped(&bytes, max_bytes),
            Some((path, None)) => crate::chat_image::attach_file(&path, max_bytes),
            None => crate::chat_image::read_clipboard(max_bytes),
        })
        .await;
        loading.set(false);
        if *generation.peek() != request {
            return;
        }
        match result.unwrap_or_else(|e| Err(format!("Couldn't load that image: {e}"))) {
            Ok(url) => {
                error.set(None);
                pending.set(Some(PendingImage { url, name }));
            }
            Err(message) => error.set(Some(message)),
        }
    });
}

fn pick_image(
    max_bytes: usize,
    mut pending: Signal<Option<PendingImage>>,
    mut pending_file: Signal<Option<(String, String)>>,
    mut error: Signal<Option<String>>,
    mut generation: Signal<u64>,
    mut loading: Signal<bool>,
) {
    let request = generation.peek().wrapping_add(1);
    generation.set(request);
    spawn(async move {
        let file = match crate::file_dialog::pick_file(&[(
            crate::i18n::label("Image"),
            crate::file_dialog::IMAGE_EXTENSIONS,
        )])
        .await
        {
            Ok(Some(file)) => file,
            Ok(None) => return,
            Err(message) => {
                if *generation.peek() == request {
                    error.set(Some(message));
                }
                return;
            }
        };
        let name = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        loading.set(true);
        let result =
            tokio::task::spawn_blocking(move || crate::chat_image::attach_file(&file, max_bytes))
                .await;
        loading.set(false);
        if *generation.peek() != request {
            return;
        }
        match result.unwrap_or_else(|error| Err(error.to_string())) {
            Ok(url) => {
                error.set(None);
                pending_file.set(None);
                pending.set(Some(PendingImage { url, name }));
            }
            Err(message) => error.set(Some(message)),
        }
    });
}

fn pick_file(
    max_bytes: usize,
    mut pending: Signal<Option<(String, String)>>,
    mut image: Signal<Option<PendingImage>>,
    mut error: Signal<Option<String>>,
    mut generation: Signal<u64>,
) {
    spawn(async move {
        let path = match crate::file_dialog::pick_file(&[]).await {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(message) => {
                error.set(Some(message));
                return;
            }
        };
        let read =
            tokio::task::spawn_blocking(move || super::chat_tools::read_file(&path, max_bytes))
                .await;
        match read.unwrap_or_else(|e| Err(e.to_string())) {
            Ok(file) => {
                generation.with_mut(|n| *n = n.wrapping_add(1));
                image.set(None);
                error.set(None);
                pending.set(Some(file));
            }
            Err(message) => error.set(Some(message)),
        }
    });
}

fn file_kb(data_url: &str) -> usize {
    let encoded = data_url.split_once(',').map_or(0, |(_, b64)| b64.len());
    (encoded / 4 * 3).div_ceil(1000).max(1)
}

const DEFER_CHANNEL_SWITCH: bool = cfg!(target_os = "android");

#[component]
pub fn ChatView() -> Element {
    let mut state = use_app_state();
    let gateway = use_gateway();
    let mut drag_over = use_signal(|| false);
    let mut dropped_file = use_signal::<Option<Dropped>>(|| None);

    let snapshot = state.read();
    let actual_channel = snapshot.selected_channel;
    // Android keeps this page mounted off-screen beside the channel list. Building
    // the new conversation one update later lets the tap's own change paint first.
    let mut shown_channel = use_signal(|| actual_channel);
    let selected_channel = if DEFER_CHANNEL_SWITCH {
        let shown = shown_channel();
        if shown != actual_channel {
            spawn(async move {
                tokio::task::yield_now().await;
                if *shown_channel.peek() != actual_channel {
                    shown_channel.set(actual_channel);
                }
            });
        }
        shown
    } else {
        actual_channel
    };
    let dm = selected_channel.and_then(|cid| snapshot.dm_of(cid).cloned());
    let channel_meta =
        selected_channel.and_then(|cid| snapshot.channels.iter().find(|c| c.id == cid).cloned());
    let typers = selected_channel
        .map(|cid| snapshot.typers_in(cid))
        .unwrap_or_default();
    let drop_id = match selected_channel {
        Some(cid) if !composer_locked(&snapshot, cid) => "dxf-chat-drop",
        _ => "dxf-chat-none",
    };
    let dm_name = dm
        .as_ref()
        .map(|d| snapshot.display_name(&d.other_pubkey))
        .unwrap_or_default();
    drop(snapshot);

    use_effect(move || {
        let s = state.read();
        let channel = s
            .selected_channel
            .filter(|cid| s.app_foreground && !s.dm_mode && s.channel_unread.contains(cid));
        drop(s);
        if let Some(channel) = channel {
            state.write().mark_channel_read(channel);
        }
    });

    let mut prev_channel = use_signal(|| None::<Id>);
    use_effect(move || {
        let channel = state.read().selected_channel;
        if *prev_channel.peek() != channel {
            prev_channel.set(channel);
            state.write().evict_inactive_dm_images(channel);
        }
    });

    let (is_dm, header_name, composer_label) = match &dm {
        Some(_) => (true, dm_name.clone(), format!("@{dm_name}")),
        None => {
            let name = channel_meta
                .as_ref()
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "no-channel".into());
            let label = format!("#{name}");
            (false, name, label)
        }
    };
    let channel_topic = channel_meta.as_ref().and_then(|c| c.topic.clone());
    let channel_guild = channel_meta.as_ref().map(|c| c.guild_id);
    let typing_label = typing_label(&typers);

    let selected_memo = use_memo(move || {
        if DEFER_CHANNEL_SWITCH {
            shown_channel()
        } else {
            state.read().selected_channel
        }
    });
    // Read in the render that opens the conversation, before anything marks it.
    let unread_from = use_memo(move || {
        let cid = selected_memo();
        state
            .peek()
            .unread_from
            .filter(|(id, _)| Some(*id) == cid)
            .map(|(_, mark)| mark)
    });
    let mut page_states =
        use_signal(std::collections::HashMap::<Id, super::chat_scroll::PageState>::new);
    let mut scroll_ready = use_signal(|| false);
    let mut virtual_enabled = use_signal(|| true);
    let mut scroll_mounted = use_signal(|| 0_u64);
    use_hook(|| {
        if cfg!(target_os = "android") {
            let _ = document::eval(include_str!("../../assets/swipe-reply.js"));
        }
    });
    use_future(move || async move {
        let mut eval = document::eval(SCROLL_JS);
        if eval.recv::<bool>().await.is_err() {
            virtual_enabled.set(false);
            return;
        }
        scroll_ready.set(true);
        while let Ok(sample) = eval.recv::<super::chat_scroll::ScrollSample>().await {
            if sample.channel != *selected_memo.peek() {
                continue;
            }
            let next_pages = super::chat_scroll::page_states(&sample.pages, sample.viewport);
            if *page_states.peek() != next_pages {
                page_states.set(next_pages);
            }
        }
        virtual_enabled.set(false);
    });
    use_drop(move || {
        let _ = document::eval("window.__dxfChatScrollOff && window.__dxfChatScrollOff();");
        if cfg!(target_os = "android") {
            let _ = document::eval("window.__dxfSwipeReplyOff && window.__dxfSwipeReplyOff();");
        }
        if let Ok(mut s) = state.try_write() {
            s.evict_inactive_dm_images(None);
        }
    });
    // The page follows on its own; this rebinds a remounted scroller.
    use_effect(move || {
        let _ = (selected_memo(), scroll_mounted());
        if scroll_ready() {
            let _ =
                document::eval("window.__dxfChatScrollMeasure && window.__dxfChatScrollMeasure();");
        }
    });
    let mut dm_reveal = use_signal(std::collections::HashMap::<Id, Reveal>::new);
    let nostr = use_context::<crate::nostr::service::NostrTx>();
    let jump = use_memo(move || state.read().message_jump);
    let mut jump_fetched = use_signal(|| None::<i64>);
    let jump_gateway = gateway.clone();
    use_effect(move || {
        let Some((channel_id, target, at)) = jump() else {
            return;
        };
        let selected = selected_memo();
        let s = state.peek();
        let held = s
            .messages
            .get(&channel_id)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let found = held.iter().position(|m| m.id == target);
        let oldest = held.first().map(|m| m.created_at.timestamp_millis());
        let page = found.map(|i| held[i - i % PAGE_SIZE].id);
        let is_dm = s.dm_of(channel_id).is_some();
        drop(s);
        // A DM's history is the relays', never the gateway's (trap 7).
        if selected != Some(channel_id)
            || (page.is_none() && (is_dm || oldest.is_some_and(|o| o < at)))
        {
            state.write().message_jump = None;
            return;
        }
        if let Some(page) = page {
            if is_dm && !matches!(dm_reveal.peek().get(&channel_id), Some(Reveal::All)) {
                dm_reveal.write().insert(channel_id, Reveal::From(page));
            }
            state.write().message_jump = None;
            let id = |id: Id| serde_json::to_string(&id).unwrap_or_default();
            let _ = document::eval(&format!("({JUMP_JS})({}, {});", id(page), id(target)));
            return;
        }
        // Contiguous pages back from the oldest held, so no gap opens above it.
        if let Some(oldest) = oldest
            && *jump_fetched.peek() != Some(oldest)
        {
            jump_fetched.set(Some(oldest));
            jump_gateway.send(ClientMessage::FetchMessages {
                channel_id,
                limit: JUMP_PAGE,
                before_ms: Some(oldest),
            });
        }
    });

    // A refused fetch is answered with an `Error` that names no channel.
    let mut stalled = use_signal(|| None::<Id>);
    let mut stall_timer = use_signal(|| None::<dioxus::core::Task>);
    use_effect(move || {
        let channel = selected_memo();
        if let Some(task) = stall_timer.write().take() {
            task.cancel();
        }
        if stalled.peek().is_some() {
            stalled.set(None);
        }
        let Some(channel) = channel else { return };
        stall_timer.set(Some(spawn(async move {
            tokio::time::sleep(HISTORY_PATIENCE).await;
            stalled.set(Some(channel));
        })));
    });

    let history = state.read();
    let messages = selected_channel
        .and_then(|cid| history.messages.get(&cid))
        .map(Vec::as_slice)
        .unwrap_or_default();
    let loading = selected_channel.is_some_and(|cid| {
        !is_dm
            && messages.is_empty()
            && !history.history_loaded.contains(&cid)
            && stalled() != Some(cid)
    });
    let pages = page_states.read();
    let me = Some(use_context::<crate::identity::Identity>().pubkey);
    let first_unread = unread_from().and_then(|mark| {
        messages
            .iter()
            .find(|m| {
                m.created_at.timestamp_millis() > mark && Some(&m.author.pubkey) != me.as_ref()
            })
            .map(|m| m.id)
    });
    let dm_older = history.dm_older;
    let drawn_from = if is_dm {
        let at = |id: Id| messages.iter().position(|m| m.id == id);
        let reveal = selected_channel.and_then(|cid| dm_reveal.read().get(&cid).copied());
        let jump_at = history
            .message_jump
            .filter(|(cid, ..)| Some(*cid) == selected_channel)
            .and_then(|(_, target, _)| at(target));
        let reveal_at = match reveal {
            Some(Reveal::All) => Some(0),
            Some(Reveal::From(id)) => at(id),
            None => None,
        };
        window_start(
            messages.len(),
            reveal_at,
            [jump_at, first_unread.and_then(at)].into_iter().flatten(),
        )
    } else {
        0
    };
    rsx! {
        div { id: "{drop_id}", class: "relative flex flex-col h-full min-h-0",
            ondragover: move |event: DragEvent| {
                event.prevent_default();
                if drop_id == "dxf-chat-drop" { drag_over.set(true); }
            },
            ondragleave: move |_| drag_over.set(false),
            ondrop: move |event: DragEvent| {
                event.prevent_default();
                drag_over.set(false);
                if drop_id == "dxf-chat-drop"
                    && let Some(file) = event.files().into_iter().next() {
                    let path = file.path();
                    let bytes = crate::chat_image::read_dropped(&path);
                    dropped_file.set(Some((path, bytes)));
                }
            },

            if drag_over() {
                div {
                    class: "dxf-fade pointer-events-none absolute inset-0 z-30 flex items-center justify-center rounded-lg border-2 border-dashed border-[var(--accent)] bg-[var(--accent-soft)]",
                    style: "margin: 0.5rem;",
                    span { class: "text-sm font-medium text-[var(--accent)]", {crate::i18n::text("Drop an image to attach it", &[])} }
                }
            }

            header { class: "h-12 px-3.5 flex items-center gap-3 border-b border-[var(--border)] shrink-0",
                span { class: "shrink-0 font-mono text-base text-[var(--text-dim)]", if is_dm { "@" } else { "#" } }
                // The name yields first: a wrapped badge costs a line, a
                // wrapped key costs nothing you could not read from the list.
                span { class: "dxf-display min-w-0 truncate text-[16px] font-bold tracking-tight text-[var(--text)]", "{header_name}" }
                if is_dm {
                    if let Some(dm) = &dm {
                        crate::features::dm_call::CallButton { peer: dm.other_pubkey.clone() }
                    }
                    span {
                        class: "shrink-0 whitespace-nowrap text-[10px] px-1.5 py-0.5 rounded border border-[var(--border)] text-[var(--text-dim)]",
                        title: crate::i18n::text("End-to-end encrypted and sent over Nostr relays, not through this server. The relays cannot read it and cannot see who sent it. Your conversation follows your key to any server.", &[]),
                        {crate::i18n::text("🔒 private · relays", &[])}
                    }
                }
                if let Some(topic) = channel_topic {
                    span {
                        class: "min-w-0 truncate pl-3 text-[12.5px] text-[var(--text-dim)] border-l border-[var(--border-strong)]",
                        EmojiText { text: topic, guild_id: channel_guild, compact: true }
                    }
                }
                if !is_dm {
                    div { class: "flex-1" }
                    crate::features::agents::AgentNotice {}
                    crate::features::activities::OpenActivities {}
                    crate::features::activities::ActivityButton {}
                    if let Some(guild_id) = channel_guild {
                        super::events::EventsButton { guild_id }
                    }
                }
                if !is_dm && state.read().server_chat_tools {
                    for channel_id in selected_channel.into_iter() {
                        super::chat_tools::ChatTools { key: "{channel_id}", channel_id }
                    }
                }
                super::bookmarks::BookmarksButton {}
            }

            NoDrag {
                div { id: "dxf-chat-scroll",
                "data-chat-channel": selected_channel.map(|c| c.to_string()).unwrap_or_default(),
                // Hidden until the bridge has pinned it: the first render paints before any eval runs.
                // `visible` is spelled out: a property left out of a new style is restored (trap 31).
                style: if scroll_ready() || !virtual_enabled() { "overflow-anchor: none; visibility: visible;" } else { "overflow-anchor: none; visibility: hidden;" },
                onmounted: move |_| scroll_mounted += 1, class: "flex-1 overflow-y-auto px-4 py-4 min-h-0",
                    if loading {
                        HistorySkeleton {}
                    } else if messages.is_empty() && selected_channel.is_some() {
                        div { class: "h-full flex items-center justify-center text-[var(--text-dim)] text-xs",
                            if is_dm { {crate::i18n::text("No messages yet. Say hi 👋", &[])} } else { {crate::i18n::text("No messages yet.", &[])} }
                        }
                    }
                    div { id: "dxf-chat-content", style: "display: flow-root;",
                        if !messages.is_empty() {
                            if is_dm && (drawn_from > 0 || !dm_older.exhausted) {
                                if let Some(channel_id) = selected_channel {
                                    {
                                        let fetching = drawn_from == 0 && dm_older.loading;
                                        let earlier = drawn_from.checked_sub(PAGE_SIZE).map(|at| messages[at].id);
                                        let nostr = nostr.clone();
                                        rsx! {
                                            div { class: "flex justify-center pb-3",
                                                button {
                                                    class: "text-[11px] uppercase tracking-wider text-[var(--text-muted)] border border-[var(--border)] rounded px-3 py-1 hover:text-[var(--accent)] hover:border-[var(--accent)] transition-colors disabled:opacity-60",
                                                    disabled: fetching,
                                                    onclick: move |_| match earlier {
                                                        Some(id) => {
                                                            dm_reveal.write().insert(channel_id, Reveal::From(id));
                                                        }
                                                        None => {
                                                            dm_reveal.write().insert(channel_id, Reveal::All);
                                                            nostr.send(crate::nostr::service::NostrCmd::LoadEarlier { channel_id });
                                                        }
                                                    },
                                                    if fetching {
                                                        {crate::i18n::text("Loading earlier messages…", &[])}
                                                    } else {
                                                        {crate::i18n::text("Load earlier messages", &[])}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            } else if !is_dm && messages.len() >= PAGE_SIZE {
                                if let (Some(channel_id), Some(oldest)) =
                                    (selected_channel, messages.first())
                                {
                                    {
                                        let before_ms = oldest.created_at.timestamp_millis();
                                        let gw = gateway.clone();
                                        rsx! {
                                            div { class: "flex justify-center pb-3",
                                                button {
                                                    class: "text-[11px] uppercase tracking-wider text-[var(--text-muted)] border border-[var(--border)] rounded px-3 py-1 hover:text-[var(--accent)] hover:border-[var(--accent)] transition-colors",
                                                    onclick: move |_| {
                                                        gw.send(ClientMessage::FetchMessages {
                                                            channel_id,
                                                            limit: PAGE_SIZE as u32,
                                                            before_ms: Some(before_ms),
                                                        });
                                                    },
                                                    {crate::i18n::text("Load earlier messages", &[])}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            for start in (drawn_from..messages.len()).step_by(PAGE_SIZE) {
                                {
                                    let end = (start + PAGE_SIZE).min(messages.len());
                                    let id = messages[start].id;
                                    let page = pages.get(&id);
                                    let opens_here = first_unread.is_some_and(|id| messages[start..end].iter().any(|m| m.id == id));
                                    let active = !virtual_enabled() || page.map(|p| p.active).unwrap_or(end + PAGE_SIZE >= messages.len() || opens_here);
                                    let height = page.map(|p| p.height).unwrap_or((end - start) as f64 * 80.0);
                                    rsx! {
                                        MessagePage { key: "{id}", id, channel_id: messages[start].channel_id, start, end, active, height, is_dm, first_unread }
                                    }
                                }
                            }
                        }
                        if let Some(channel_id) = selected_channel {
                            crate::features::bot_commands::CommandNotes { channel_id }
                        }
                    }
                }

                if let Some(label) = typing_label {
                    div { class: "px-4 pb-1 h-4 text-[11px] text-[var(--text-dim)] italic dxf-fade",
                        "{label}"
                    }
                }

                for channel_id in selected_channel {
                    Composer { key: "{channel_id}", channel_id, composer_label: composer_label.clone(), dropped_file }
                }
            }
        }
    }
}

const HISTORY_PATIENCE: std::time::Duration = std::time::Duration::from_secs(10);

/// Name and body widths, in percent, so the rows do not read as a table.
const SKELETON_ROWS: [(u8, u8); 6] = [(22, 64), (16, 82), (28, 46), (18, 72), (24, 58), (14, 38)];

#[component]
fn HistorySkeleton() -> Element {
    rsx! {
        div {
            class: "dxf-skeleton",
            role: "status",
            aria_busy: "true",
            aria_label: crate::i18n::text("Loading messages…", &[]),
            for (i, (name, body)) in SKELETON_ROWS.into_iter().enumerate() {
                div { key: "{i}", class: "dxf-skeleton-row",
                    div { class: "dxf-skeleton-bar dxf-skeleton-avatar" }
                    div { class: "dxf-skeleton-lines",
                        div { class: "dxf-skeleton-bar dxf-skeleton-line", style: "width: {name}%;" }
                        div { class: "dxf-skeleton-bar dxf-skeleton-line", style: "width: {body}%;" }
                    }
                }
            }
        }
    }
}

#[component]
fn MessagePage(
    id: Id,
    channel_id: Id,
    start: usize,
    end: usize,
    active: bool,
    height: f64,
    is_dm: bool,
    first_unread: Option<Id>,
) -> Element {
    let state = use_app_state();
    if !active {
        return rsx! {
            div { "data-chat-page": "{id}", style: "display: flow-root; height: {height}px;" }
        };
    }
    let snapshot = state.read();
    let messages = snapshot
        .messages
        .get(&channel_id)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let start = start.min(messages.len());
    let end = end.min(messages.len()).max(start);
    let style = if active {
        "display: flow-root; height: auto;".to_string()
    } else {
        format!("display: flow-root; height: {height}px;")
    };
    rsx! {
        div { "data-chat-page": "{id}", style,
            if active {
                for i in start..end {
                    {
                        let msg = &messages[i];
                        let new_day = i == 0 || day_of(&messages[i - 1]) != day_of(msg);
                        let grouped = !new_day && i > 0 && !snapshot.dm_call_history.contains_key(&messages[i - 1].id) && groups_with(&messages[i - 1], msg);
                        let day = new_day.then(|| day_label(day_of(msg)));
                        let mut message = msg.clone();
                        if is_dm { message.author.username = snapshot.display_name(&message.author.pubkey); }
                        rsx! {
                            div { key: "{msg.id}", "data-chat-row": "{msg.id}", style: "display: flow-root;",
                                if first_unread == Some(msg.id) {
                                    div { "data-chat-unread": "true", class: "flex items-center gap-2", style: "margin: 0.6rem 0 0.35rem;",
                                        div { class: "flex-1", style: "height:1px; background-color: var(--danger);" }
                                        span { class: "text-[10px] font-semibold uppercase tracking-wider text-[var(--danger)]", {crate::i18n::text("New messages", &[])} }
                                    }
                                }
                                if let Some(day) = day {
                                    div { class: "flex items-center gap-3", style: "margin: 0.85rem 0 0.6rem;",
                                        div { class: "flex-1", style: "height:1px; background: var(--border);" }
                                        span { class: "text-[10px] uppercase tracking-wider text-[var(--text-dim)]", "{day}" }
                                        div { class: "flex-1", style: "height:1px; background: var(--border);" }
                                    }
                                }
                                if is_dm && snapshot.dm_call_history.get(&msg.id).is_some_and(|entry| entry.confirmed) {
                                    super::dm_call::CallHistoryRow { message }
                                } else {
                                    MessageRow { message, grouped }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Whoever sends a message is taken to the bottom to see it, from anywhere.
fn follow_bottom() {
    let _ = document::eval("window.__dxfChatScrollFollow && window.__dxfChatScrollFollow();");
}

const PAGE_SIZE: usize = 50;

/// How far back a DM is drawn: everything once someone fetched from the relays,
/// else from the page holding the message revealed down to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reveal {
    All,
    From(Id),
}

/// The first message a DM draws: its newest two pages, or back to the page
/// `revealed` (an index) sits in, and never past a message in `keep`. Aligned to
/// pages counted from the oldest held, so a page keeps its id as the window moves.
fn window_start(
    len: usize,
    revealed: Option<usize>,
    keep: impl IntoIterator<Item = usize>,
) -> usize {
    let Some(last) = len.checked_sub(1) else {
        return 0;
    };
    let page = |i: usize| i - i % PAGE_SIZE;
    let newest = page(last).saturating_sub(PAGE_SIZE);
    keep.into_iter()
        .chain(revealed)
        .map(page)
        .fold(newest, usize::min)
}
const JUMP_PAGE: u32 = 200;

/// A page off screen is a placeholder until the scroll policy activates it, so
/// the page comes into view first and the row is looked for until it mounts.
const JUMP_JS: &str = r#"function (page, row) {
  let tries = 0;
  const step = () => {
    const el = document.querySelector('[data-chat-row="' + row + '"]');
    if (window.__dxfChatScrollLeave) window.__dxfChatScrollLeave();
    if (el) {
      el.scrollIntoView({ block: 'center' });
      const glow = getComputedStyle(el).getPropertyValue('--accent-soft').trim();
      if (el.animate && glow) el.animate([{ backgroundColor: glow }, { backgroundColor: 'transparent' }], { duration: 1600, easing: 'ease-out' });
      return;
    }
    const placeholder = document.querySelector('[data-chat-page="' + page + '"]');
    if (placeholder) placeholder.scrollIntoView({ block: 'start' });
    if (++tries < 40) setTimeout(step, 50);
  };
  step();
}"#;

fn composer_locked(s: &crate::state::AppState, channel_id: Id) -> bool {
    s.channels
        .iter()
        .find(|c| c.id == channel_id)
        .filter(|c| c.read_only)
        .map(|c| {
            !(s.can(c.guild_id, crate::protocol::Permission::ManageMessages)
                || s.can(c.guild_id, crate::protocol::Permission::ManageChannels))
        })
        .unwrap_or(false)
}

fn shown_quote(message: &Message) -> Option<&crate::protocol::ReplyRef> {
    message
        .reply_to
        .as_ref()
        .filter(|q| !crate::nostr::replies::waiting(q))
}

/// A reply always heads its own group: the connector to the quote starts at its avatar.
fn groups_with(prev: &Message, cur: &Message) -> bool {
    shown_quote(cur).is_none()
        && prev.author.pubkey == cur.author.pubkey
        && (cur.created_at - prev.created_at).num_seconds().abs() < GROUP_WINDOW_SECS
}

/// Local, not UTC: a divider that says "Today" against a clock nobody is
/// reading puts the evening's messages under tomorrow.
fn day_of(m: &Message) -> chrono::NaiveDate {
    m.created_at.with_timezone(&chrono::Local).date_naive()
}

fn day_label(day: chrono::NaiveDate) -> String {
    let today = chrono::Local::now().date_naive();
    if day == today {
        crate::i18n::text("Today", &[])
    } else if Some(day) == today.pred_opt() {
        crate::i18n::text("Yesterday", &[])
    } else {
        if crate::i18n::current() == crate::i18n::Language::English {
            day.format("%a, %b %-d, %Y").to_string()
        } else {
            day.format("%d/%m/%Y").to_string()
        }
    }
}

/// Names a mention in `content` could spell with a space, which only knowing
/// the people here can tell apart from a mention followed by a word.
fn spaced_mentions(s: &crate::state::AppState, content: &str, channel_id: Id) -> Vec<String> {
    let lower = content.to_lowercase();
    if !lower.contains('@') {
        return Vec::new();
    }
    let mut names: Vec<String> = match s.channels.iter().find(|c| c.id == channel_id) {
        Some(ch) => s
            .members
            .iter()
            .filter(|m| m.guild_id == ch.guild_id)
            .map(|m| m.user.username.clone())
            .collect(),
        None => s
            .members
            .iter()
            .map(|m| m.user.username.clone())
            .chain(
                s.dm_of(channel_id)
                    .map(|dm| s.display_name(&dm.other_pubkey)),
            )
            .collect(),
    };
    names.extend(s.self_user.as_ref().map(|u| u.username.clone()));
    names.retain(|n| {
        n.contains(char::is_whitespace) && lower.contains(&format!("@{}", n.to_lowercase()))
    });
    names.sort();
    names.dedup();
    names
}

fn typing_label(typers: &[String]) -> Option<String> {
    match typers.len() {
        0 => None,
        1 => Some(crate::i18n::text("{0} is typing…", &[typers[0].clone()])),
        2 => Some(crate::i18n::text(
            "{0} and {1} are typing…",
            &[typers[0].clone(), typers[1].clone()],
        )),
        _ => Some(crate::i18n::text("several people are typing…", &[])),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeliveryMark {
    None,
    Clock,
    Check,
    Failed,
}

/// What an outgoing DM shows of its delivery: the mark at the row's end, and whether its
/// text is dimmed. A phone dims in place of the clock and the check; a failure always shows.
fn delivery_look(
    delivery: Option<crate::nostr::delivery::Delivery>,
    phone: bool,
) -> (DeliveryMark, bool) {
    use crate::nostr::delivery::Delivery;
    match (delivery, phone) {
        (None, _) | (Some(Delivery::Accepted), true) => (DeliveryMark::None, false),
        (Some(Delivery::Pending), true) => (DeliveryMark::None, true),
        (Some(Delivery::Pending), false) => (DeliveryMark::Clock, false),
        (Some(Delivery::Accepted), false) => (DeliveryMark::Check, false),
        (Some(Delivery::Failed), _) => (DeliveryMark::Failed, false),
    }
}

#[component]
pub(super) fn MessageRow(
    message: Message,
    grouped: bool,
    #[props(default)] on_jump: Option<EventHandler<()>>,
) -> Element {
    let mut state = use_app_state();
    let gateway = use_gateway();
    let nostr = use_context::<crate::nostr::service::NostrTx>();
    let delivery = state.read().dm_delivery.get(&message.id).copied();
    let mut show_react = use_signal(|| false);
    let mut confirm_delete = use_signal(|| false);
    let expires_at = super::voice_invite::message_expiry(&message);
    // Only a message arriving now slides in: history mounting on open, or a page
    // remounting on the way back up, is already there.
    let arriving = use_hook(|| {
        (chrono::Utc::now() - message.created_at)
            .num_seconds()
            .abs()
            < 10
    });
    let expiry_channel = message.channel_id;
    let expiry_id = message.id;
    use_future(move || async move {
        if let Some(expires) = expires_at {
            let delay = expires
                .saturating_sub(chrono::Utc::now().timestamp())
                .clamp(0, super::voice_invite::INVITE_LIFETIME_SECS as i64)
                as u64;
            tokio::time::sleep(std::time::Duration::from_secs(delay)).await;
            if let Some(messages) = state.write().messages.get_mut(&expiry_channel) {
                messages.retain(|m| {
                    m.id != expiry_id
                        || !super::voice_invite::is_expired_message(
                            m,
                            chrono::Utc::now().timestamp(),
                        )
                });
            }
        }
    });

    let self_pubkey = state.read().self_user.as_ref().map(|u| u.pubkey.clone());
    let mentions_me = state
        .read()
        .self_user
        .as_ref()
        .is_some_and(|u| crate::protocol::mentions_name(&message.content, &u.username));
    let mention_style = if mentions_me {
        "background: color-mix(in srgb, var(--accent) 6%, transparent); box-shadow: inset 2px 0 0 var(--accent);"
    } else {
        ""
    };
    let timestamp = message
        .created_at
        .with_timezone(&chrono::Local)
        .format("%H:%M")
        .to_string();
    let voice_invite =
        super::voice_invite::parse_voice_invite(&message.content).map(|mut invite| {
            invite.expires_at = expires_at;
            invite
        });
    let display_content = if voice_invite.is_some() {
        super::voice_invite::strip_voice_invite(&message.content)
    } else {
        message.content.clone()
    };
    let has_text = !display_content.is_empty() && !state.read().dm_images.contains_key(&message.id);
    let author_pubkey = message.author.pubkey.clone();
    let channel_id = message.channel_id;
    let message_id = message.id;
    let author_name = state
        .read()
        .display_name_or(&message.author.pubkey, &message.author.username);
    let content_for_reply = {
        let flat = display_content
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if flat.is_empty() && message.image.is_some() {
            "[image]".to_string()
        } else if flat.chars().count() > crate::protocol::REPLY_EXCERPT_CHARS {
            let cut: String = flat
                .chars()
                .take(crate::protocol::REPLY_EXCERPT_CHARS)
                .collect();
            format!("{cut}…")
        } else {
            flat
        }
    };
    let quoted = shown_quote(&message).cloned();

    let guild_id = state
        .read()
        .channels
        .iter()
        .find(|c| c.id == channel_id)
        .map(|c| c.guild_id);
    let reaction_gateway = gateway.clone();
    let reaction_nostr = nostr.clone();
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let reaction_secret = try_use_context::<crate::identity::Identity>().map(|i| i.secret_key());
    let react = use_callback(move |emoji: String| {
        if state.peek().dm_of(channel_id).is_some() {
            react_in_dm(
                state,
                settings,
                reaction_nostr.clone(),
                reaction_secret,
                channel_id,
                message_id,
                emoji,
            );
        } else {
            reaction_gateway.send(ClientMessage::React {
                channel_id,
                message_id,
                emoji,
            });
        }
    });
    let react_picked = use_callback(move |emoji: String| {
        note_emoji_used(settings, &emoji);
        show_react.set(false);
        react.call(emoji);
    });
    let quick = {
        let s = state.read();
        let saved;
        let customs = match guild_id {
            Some(g) => s.emojis_of(g),
            None => {
                saved = guild_emojis_of(&s, channel_id).0;
                &saved[..]
            }
        };
        quick_reactions(&settings.read().recent_emoji, customs, |e| {
            crate::image_assets::cached_uri(&s.emoji_images, &e.image).unwrap_or_default()
        })
    };
    let reaction_pictures = if guild_id.is_none() {
        state
            .read()
            .dm_reactions
            .pictures_of(channel_id, message_id)
    } else {
        Vec::new()
    };
    let react_popover = use_hook(|| format!("react-picker-{}", uuid::Uuid::new_v4()));

    let rank = guild_id.and_then(|gid| rank_of(&state.read(), gid, &message.author.pubkey));
    let name_color = rank
        .as_ref()
        .and_then(|r| r.color.clone())
        .unwrap_or_else(|| crate::identity::signature_accent(&message.author.pubkey));
    let quoted_color = quoted.as_ref().map(|q| {
        guild_id
            .and_then(|gid| rank_of(&state.read(), gid, &q.author_pubkey))
            .and_then(|r| r.color)
            .unwrap_or_else(|| crate::identity::signature_accent(&q.author_pubkey))
    });
    let replied_at = message.created_at.timestamp_millis();
    let can_pin = state.read().server_chat_tools
        && guild_id.is_some_and(|gid| {
            state
                .read()
                .can(gid, crate::protocol::Permission::ManageMessages)
        });
    let pinned = message.pinned;
    let is_author = self_pubkey.as_deref() == Some(message.author.pubkey.as_str());
    let can_delete = is_author
        || guild_id.is_some_and(|gid| {
            state
                .read()
                .can(gid, crate::protocol::Permission::ManageMessages)
        });
    let can_edit =
        is_author && message.poll.is_none() && !state.read().dm_images.contains_key(&message_id);
    let bookmarks = try_consume_context::<crate::bookmarks::Bookmarks>();
    let bookmark_key = crate::bookmarks::Conversation::of(&state.read(), channel_id);
    let bookmarked = bookmarks
        .as_ref()
        .zip(bookmark_key.as_ref())
        .is_some_and(|(store, key)| store.contains(key, message_id));
    let bookmark_message = message.clone();
    let mut editing = use_signal(|| None::<String>);
    let has_media = message.image.is_some()
        || message.attachment.is_some()
        || state.read().dm_images.contains_key(&message_id);
    let edit_pending = state.read().pending_edits.contains(&message_id);
    let edited = message.edited_at.map(|t| {
        t.with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M")
            .to_string()
    });
    let save_edit = {
        let original = message.content.clone();
        let gateway = gateway.clone();
        let nostr = nostr.clone();
        use_callback(move |_: ()| {
            let Some(draft) = editing() else { return };
            let text = draft.trim().to_string();
            if text == original.trim() {
                editing.set(None);
                return;
            }
            if text.is_empty() && !has_media {
                return;
            }
            if guild_id.is_some() {
                state
                    .write()
                    .edit_locally(channel_id, message_id, text.clone());
                gateway.send(ClientMessage::EditMessage {
                    channel_id,
                    message_id,
                    content: text,
                });
            } else {
                let emoji = {
                    let s = state.read();
                    let (list, urls) = guild_emojis_of(&s, channel_id);
                    crate::emoji::dm_emoji_tags(&text, |code| {
                        let e = list.iter().find(|e| e.shortcode == code)?;
                        s.saved_emoji_of(&e.image)
                            .and_then(|saved| saved.blossom_url.clone())
                            .or_else(|| urls.get(&e.image).cloned())
                    })
                    .0
                };
                nostr.send(crate::nostr::service::NostrCmd::Edit {
                    channel_id,
                    message_id,
                    text,
                    emoji,
                });
            }
            editing.set(None);
        })
    };

    let nostr_retry = nostr.clone();
    let (mark, sending_dim) = delivery_look(delivery, cfg!(target_os = "android"));
    let delivery_mark = (mark != DeliveryMark::None).then(move || {
        let icon = "inline-block w-3 h-3 align-[-1px] text-[var(--text-dim)]";
        match mark {
            DeliveryMark::None => rsx! {},
            DeliveryMark::Clock => rsx! {
                span { class: icon, title: crate::i18n::text("Sending…", &[]), dangerous_inner_html: crate::features::icons::CLOCK }
            },
            DeliveryMark::Check => rsx! {
                span {
                    class: icon,
                    title: crate::i18n::text("Accepted by relay. Not a delivery or read receipt.", &[]),
                    dangerous_inner_html: crate::features::icons::CHECK,
                }
            },
            DeliveryMark::Failed => rsx! {
                span { class: "text-[10px] text-[var(--danger)]",
                    {crate::i18n::text("Not accepted · ", &[])}
                    button { class: "underline", onclick: move |_| nostr_retry.send(crate::nostr::service::NostrCmd::Retry { message_id }), {crate::i18n::text("Retry", &[])} }
                }
            },
        }
    });
    let text_row = if delivery.is_some() { "flex gap-2" } else { "" };
    let text_dim = if sending_dim { "opacity-60" } else { "" };

    let menu_open = show_react() || confirm_delete();
    // A phone has no hover: the bar stays out of the DOM there (`mobile.css`) and
    // the long-press menu (`text-menu.js`) clicks its buttons by data-context-action.
    let bar_visibility = if menu_open {
        "dxf-msg-bar dxf-msg-bar-open opacity-100"
    } else {
        "dxf-msg-bar opacity-0 group-hover:opacity-100"
    };

    let row_state = match (arriving, menu_open) {
        (true, true) => "dxf-msg-in dxf-msg-active",
        (true, false) => "dxf-msg-in",
        (false, true) => "dxf-msg-active",
        (false, false) => "",
    };

    if expires_at.is_some_and(|expires| chrono::Utc::now().timestamp() >= expires) {
        return rsx! {};
    }

    rsx! {
        if let Some(q) = quoted {
            div { class: "flex gap-3 -mx-4 px-4 pt-1",
                div { class: "dxf-reply-gutter w-9 shrink-0", span { class: "dxf-reply-spine" } }
                button {
                    r#type: "button",
                    class: "dxf-reply-quote min-w-0 flex items-center gap-1 text-[12px] text-left",
                    title: crate::i18n::text("Jump to message", &[]),
                    // The original is older than the reply, so one not held is not looked for.
                    onclick: {
                        let target = q.message_id;
                        move |_| state.write().message_jump = Some((channel_id, target, replied_at))
                    },
                    crate::features::profiles::Avatar {
                        pubkey: q.author_pubkey.clone(),
                        name: state.read().display_name_or(&q.author_pubkey, &q.author_username),
                        size: "w-4 h-4",
                        text: "text-[8px]",
                    }
                    span { class: "shrink-0 font-semibold", style: "color: {quoted_color.clone().unwrap_or_default()};",
                        "@"
                        {state.read().display_name_or(&q.author_pubkey, &q.author_username)}
                    }
                    span { class: "dxf-reply-excerpt truncate text-[var(--text-muted)]", {super::markup::plain(&q.excerpt)} }
                }
            }
        }
        div {
            class: "group relative flex gap-3 -mx-4 px-4 py-0.5 hover:bg-white/[0.02] {row_state}",
            style: "{mention_style}",
            "data-context-message": "{message.content}",

            if grouped {
                div { class: "w-9 shrink-0 font-mono text-[9.5px] text-[var(--text-dim)] text-right pt-1.5 opacity-0 group-hover:opacity-100 transition-opacity",
                    "{timestamp}"
                }
            } else {
                div {
                    class: "cursor-pointer mt-0.5",
                    onclick: move |_| state.write().profile_card = Some(author_pubkey.clone()),
                    crate::features::profiles::Avatar {
                        pubkey: message.author.pubkey.clone(),
                        name: author_name.clone(),
                        size: "w-9 h-9",
                    }
                }
            }

            div { class: "flex-1 min-w-0",
                if !grouped {
                    div { class: "flex items-baseline gap-2",
                        span {
                            class: "text-sm font-semibold",
                            style: "color: {name_color};",
                            title: "{message.author.pubkey}",
                            "{author_name}"
                            span { class: "text-[var(--text-dim)] font-mono text-[10px] ml-0.5 font-normal",
                                "#{discriminator(&message.author.pubkey)}"
                            }
                        }
                        if message.author_bot {
                            span {
                                class: "self-center px-1 py-px rounded bg-[var(--accent-soft)] text-[var(--accent)] text-[8px] font-bold uppercase tracking-wider",
                                title: crate::i18n::text("Installed bot", &[]),
                                {crate::i18n::text("Bot", &[])}
                            }
                        }
                        if let Some(rank) = rank.clone() {
                            span { class: "self-center text-[12px]",
                                super::tooltip::Tooltip { text: rank.name.clone(),
                                    EmojiText { text: rank.emoji, guild_id, compact: true, untitled: true }
                                }
                            }
                        }
                        if let Some(on_jump) = on_jump {
                            button {
                                r#type: "button",
                                class: "text-[10px] text-[var(--text-dim)] underline-offset-2 hover:underline hover:text-[var(--accent)]",
                                title: crate::i18n::text("Jump to message", &[]),
                                onclick: move |_| on_jump.call(()),
                                "{timestamp}"
                            }
                        } else {
                            span { class: "text-[10px] text-[var(--text-dim)]", "{timestamp}" }
                        }
                    }
                }
                if let Some(draft) = editing() {
                    div { class: "mt-0.5 flex flex-col gap-1",
                        textarea {
                            class: "w-full resize-none bg-[var(--panel2)] border border-[var(--border-strong)] focus:border-[var(--accent)] rounded-lg px-2.5 py-1.5 text-sm text-[var(--text)] outline-none leading-relaxed",
                            rows: "{draft.lines().count().clamp(1, 8)}",
                            maxlength: 2000,
                            value: "{draft}",
                            aria_label: crate::i18n::text("Edit message", &[]),
                            oninput: move |e| editing.set(Some(e.value())),
                            onkeydown: move |e| {
                                if e.key() == Key::Enter && !e.modifiers().shift() {
                                    e.prevent_default();
                                    save_edit.call(());
                                } else if e.key() == Key::Escape {
                                    e.prevent_default();
                                    editing.set(None);
                                }
                            },
                            onmounted: move |e| async move {
                                let _ = e.set_focus(true).await;
                            },
                        }
                        div { class: "flex items-center gap-2 text-[10px] text-[var(--text-dim)]",
                            span { class: "flex-1", {crate::i18n::text("Enter save · Shift+Enter new line · Esc cancel", &[])} }
                            button {
                                class: "px-2 h-6 rounded text-[10px] uppercase tracking-wider text-[var(--text-dim)] hover:text-[var(--text-muted)] transition-colors",
                                onclick: move |_| editing.set(None),
                                {crate::i18n::text("Cancel", &[])}
                            }
                            button {
                                class: "px-2 h-6 rounded text-[10px] uppercase tracking-wider text-[var(--accent)] border border-[var(--border)] hover:border-[var(--accent)] transition-colors",
                                onclick: move |_| save_edit.call(()),
                                {crate::i18n::text("Save", &[])}
                            }
                        }
                    }
                } else if has_text && message.poll.is_none() && message.event_notice.is_none() {
                    div { class: "{text_row}",
                        div { class: "min-w-0 flex-1 text-sm text-[var(--text)] break-words whitespace-pre-wrap leading-relaxed transition-opacity {text_dim}",
                            MessageContent { content: display_content.clone(), channel_id, message_id }
                            if let Some(when) = edited.clone() {
                                span {
                                    class: "ml-1 text-[10px] text-[var(--text-dim)] select-none",
                                    title: crate::i18n::text("Edited {0}", std::slice::from_ref(&when)),
                                    {crate::i18n::text("(edited)", &[])}
                                }
                            }
                            if edit_pending {
                                span {
                                    class: "ml-1 inline-block w-3 h-3 align-[-1px] text-[var(--text-dim)]",
                                    title: crate::i18n::text("Saving…", &[]),
                                    dangerous_inner_html: crate::features::icons::CLOCK,
                                }
                            }
                        }
                        if let Some(mark) = delivery_mark.clone() {
                            span { class: "shrink-0 mt-auto whitespace-nowrap", {mark} }
                        }
                    }
                } else if let Some(mark) = delivery_mark.clone() {
                    div { class: "mt-0.5 flex justify-end", {mark} }
                }
                if let Some(notice) = message.event_notice.as_ref() {
                    super::events::EventNoticeCard { name: message.content.clone(), channel_id: notice.channel_id }
                }
                if let Some(poll) = message.poll.clone() {
                    super::polls::PollCard {
                        channel_id,
                        message_id,
                        question: message.content.clone(),
                        poll,
                        author: message.author.pubkey.clone(),
                    }
                }
                if pinned { div { class: "text-xs text-[var(--text-dim)]", {crate::i18n::text("📌 Pinned", &[])} } }
                if let Some(attachment) = message.attachment.clone() {
                    super::chat_tools::FileAttachment { attachment }
                }
                if let Some(address) = message.image.as_ref() {
                    ChatImage {
                        address: address.clone(),
                        size: message.image_metadata.as_ref().and_then(|metadata| metadata.width.zip(metadata.height)),
                        preview: message.image_metadata.as_ref().and_then(|metadata| metadata.preview.clone()),
                        upload_pending: message.image_metadata.as_ref().is_some_and(|metadata| metadata.upload_pending),
                        sticker: message.image_metadata.as_ref().is_some_and(|metadata| metadata.sticker),
                    }
                }
                match state.read().dm_images.get(&message_id).map(|image| image.descriptor.view_once) {
                    Some(true) => rsx! { super::dm_images::ViewOnce { channel_id, message_id } },
                    Some(false) => rsx! { super::dm_images::EncryptedImage { channel_id, message_id } },
                    None => rsx! {},
                }
                if let Some(caption) = state.read().dm_images.get(&message_id).and_then(|image| image.pending_caption().map(str::to_owned)) {
                    div { class: "mt-1 text-sm text-[var(--text)] break-words whitespace-pre-wrap leading-relaxed opacity-60",
                        MessageContent { content: caption, channel_id, message_id }
                    }
                }
                if let Some(name) = message.image_metadata.as_ref().and_then(|metadata| metadata.name.as_ref()) {
                    div {
                        class: "mt-1 text-[10px] text-[var(--text-dim)]",
                        style: "max-width:20rem;overflow-wrap:anywhere;",
                        "{name}"
                    }
                }
                if let Some(invite) = voice_invite.clone() {
                    super::voice_invite::VoiceInviteCardRow { invite }
                }
                if !message.reactions.is_empty() {
                    div { class: "flex flex-wrap gap-1 mt-1",
                        for r in message.reactions.iter().cloned() {
                            {
                                let mine = self_pubkey.as_deref().map(|pk| r.users.iter().any(|u| u == pk)).unwrap_or(false);
                                let cls = if mine {
                                    "border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)]"
                                } else {
                                    "border-[var(--border)] bg-[var(--panel2)] text-[var(--text-muted)] hover:border-[var(--border-strong)]"
                                };
                                let emoji = r.emoji.clone();
                                let count = r.users.len();
                                let who = reactors(&state.read(), &r.users, self_pubkey.as_deref());
                                rsx! {
                                    button {
                                        key: "{r.emoji}",
                                        class: "dxf-pop relative flex items-center gap-1 px-1.5 min-h-6 py-0.5 rounded-lg border text-xs leading-none transition-colors {cls}",
                                        "data-tip": "{who}",
                                        "data-tip-side": "top",
                                        "data-tip-wrap": "true",
                                        aria_label: "{r.emoji} {count}: {who}",
                                        onclick: move |_| react.call(emoji.clone()),
                                        span { class: "flex items-center", EmojiText { text: r.emoji.clone(), guild_id, reaction: true, extra: reaction_pictures.clone() } }
                                        span { class: "text-[10px]", "{count}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "absolute -top-2 right-3 {bar_visibility} transition-opacity",
                div { class: "relative flex gap-1",
                    if menu_open {
                        div {
                            class: "fixed inset-0 z-20",
                            onclick: move |_| {
                                show_react.set(false);
                                confirm_delete.set(false);
                            },
                        }
                    }
                    button {
                        class: "w-7 h-7 rounded-md border border-[var(--border)] bg-[var(--panel-solid)] text-[var(--text-muted)] hover:text-[var(--accent)] hover:border-[var(--accent)] text-sm leading-none transition-colors",
                        title: crate::i18n::text("Reply", &[]),
                        "data-context-action": "reply",
                        onclick: {
                            let author = author_name.clone();
                            let pubkey = message.author.pubkey.clone();
                            let body = content_for_reply.clone();
                            move |_| {
                                let mut s = state.write();
                                s.replying_to = Some(crate::state::ReplyDraft {
                                    message_id,
                                    channel_id,
                                    author_pubkey: pubkey.clone(),
                                    author_username: author.clone(),
                                    excerpt: body.clone(),
                                });
                                s.request_composer_focus(channel_id);
                            }
                        },
                        "↩"
                    }
                    if can_edit {
                        button {
                            class: "w-7 h-7 rounded-md border border-[var(--border)] bg-[var(--panel-solid)] text-[var(--text-muted)] hover:text-[var(--accent)] hover:border-[var(--accent)] text-sm leading-none transition-colors",
                            title: crate::i18n::text("Edit message", &[]),
                            "data-context-action": "edit",
                            onclick: {
                                let body = message.content.clone();
                                move |_| {
                                    show_react.set(false);
                                    confirm_delete.set(false);
                                    editing.set(Some(body.clone()));
                                }
                            },
                            "✎"
                        }
                    }
                    if let Some(store) = bookmarks.clone().filter(|_| bookmark_key.is_some()) {
                        button {
                            r#type: "button",
                            class: "dxf-message-bookmark rounded-md border border-[var(--border)] bg-[var(--panel-solid)]",
                            title: if bookmarked { crate::i18n::text("Remove bookmark", &[]) } else { crate::i18n::text("Save message", &[]) },
                            aria_label: if bookmarked { crate::i18n::text("Remove bookmark", &[]) } else { crate::i18n::text("Save message", &[]) },
                            "data-context-action": "bookmark",
                            aria_pressed: bookmarked.to_string(),
                            disabled: store.state.read().busy || !store.state.read().loaded,
                            onpointerdown: move |e: PointerEvent| e.stop_propagation(),
                            onmousedown: move |e: MouseEvent| e.stop_propagation(),
                            onclick: move |e: MouseEvent| {
                                e.stop_propagation();
                                if let Some(message) = crate::bookmarks::SavedMessage::capture(&state.peek(), &bookmark_message) {
                                    store.toggle(message);
                                }
                            },
                            span { dangerous_inner_html: super::icons::BOOKMARK }
                        }
                    }
                    div { class: "relative",
                        button {
                            class: "w-7 h-7 rounded-md border border-[var(--border)] bg-[var(--panel-solid)] text-[var(--text-muted)] hover:text-[var(--accent)] hover:border-[var(--accent)] text-sm leading-none transition-colors",
                            title: crate::i18n::text("Add reaction", &[]),
                            "data-context-action": "react",
                            onclick: move |_| show_react.set(!show_react()),
                            "☺"
                        }
                        if show_react() {
                            ReactionPicker { id: react_popover.clone(), channel_id, guild_id, on_pick: react_picked, on_close: move |_| show_react.set(false) }
                        }
                    }
                    if can_pin {
                        button {
                            class: "w-7 h-7 rounded-md border border-[var(--border)] bg-[var(--panel-solid)] text-[var(--text-muted)] hover:text-[var(--accent)] hover:border-[var(--accent)] flex items-center justify-center transition-colors",
                            title: if pinned { crate::i18n::text("Unpin message", &[]) } else { crate::i18n::text("Pin message", &[]) },
                            aria_pressed: pinned.to_string(),
                            "data-context-action": "pin",
                            onclick: { let g = gateway.clone(); move |_| g.send(ClientMessage::PinMessage { channel_id, message_id, pinned: !pinned }) },
                            span { dangerous_inner_html: if pinned { super::icons::PIN_FILLED } else { super::icons::PIN } }
                        }
                    }
                    if can_delete {
                        button {
                            class: "w-7 h-7 rounded-md border border-[var(--border)] bg-[var(--panel-solid)] text-[var(--text-muted)] hover:text-[var(--danger)] hover:border-[var(--danger)] text-sm leading-none transition-colors",
                            title: crate::i18n::text("Delete message", &[]),
                            "data-context-action": "delete",
                            onclick: move |_| confirm_delete.set(!confirm_delete()),
                            "🗑"
                        }
                    }
                    div { hidden: true,
                        for (emoji, image) in quick.into_iter() {
                            button {
                                key: "{emoji}",
                                "data-context-emoji": "{emoji}",
                                "data-context-image": "{image}",
                                onclick: move |_| react_picked.call(emoji.clone()),
                            }
                        }
                    }
                    if confirm_delete() {
                        div { class: "dxf-pop-in absolute right-0 bottom-full mb-1 z-30 flex items-center gap-1 p-1 bg-[var(--panel-solid)] border border-[var(--border)] rounded-md shadow-lg",
                            span { class: "text-[10px] text-[var(--text-muted)] px-1", {crate::i18n::text("Delete?", &[])} }
                            button {
                                class: "px-2 h-6 rounded text-[10px] uppercase tracking-wider text-[var(--danger)] border border-[var(--danger)]/40 hover:bg-[var(--danger)]/10 transition-colors",
                                onclick: {
                                    let g = gateway.clone();
                                    let nostr = nostr.clone();
                                    move |_| {
                                        if guild_id.is_some() {
                                            g.send(ClientMessage::DeleteMessage { channel_id, message_id });
                                        } else {
                                            nostr.send(crate::nostr::service::NostrCmd::Delete { channel_id, message_id });
                                        }
                                        confirm_delete.set(false);
                                    }
                                },
                                {crate::i18n::text("Yes", &[])}
                            }
                            button {
                                class: "px-2 h-6 rounded text-[10px] uppercase tracking-wider text-[var(--text-dim)] hover:text-[var(--text-muted)] transition-colors",
                                onclick: move |_| confirm_delete.set(false),
                                {crate::i18n::text("No", &[])}
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A DM reaction with a saved emoji carries its picture (NIP-30): the one
/// already drawn on the message, else the blob server's copy, uploaded on
/// first use like a message's, else the picture inline if it is small enough.
fn react_in_dm(
    mut state: Signal<crate::state::AppState>,
    settings: Signal<crate::settings::ClientSettings>,
    nostr: crate::nostr::service::NostrTx,
    secret: Option<secp256k1::SecretKey>,
    channel_id: Id,
    message_id: Id,
    emoji: String,
) {
    let send = move |nostr: &crate::nostr::service::NostrTx, emoji: String, picture| {
        nostr.send(crate::nostr::service::NostrCmd::React {
            channel_id,
            message_id,
            emoji,
            picture,
        });
    };
    let Some(code) = crate::nostr::reactions::custom_code(&emoji).map(str::to_owned) else {
        return send(&nostr, emoji, None);
    };
    let (held, saved) = {
        let s = state.peek();
        let held = s
            .dm_reactions
            .picture(channel_id, message_id, &emoji)
            .map(str::to_owned);
        let saved = s.saved_emoji.iter().find(|e| e.shortcode == code).map(|e| {
            let data = s
                .emoji_images
                .get(&e.image)
                .filter(|d| d.starts_with("data:"))
                .cloned();
            (e.image.clone(), e.blossom_url.clone(), data)
        });
        (held, saved)
    };
    let (image, data) = match (held, saved) {
        (Some(url), _) | (None, Some((_, Some(url), _))) => return send(&nostr, emoji, Some(url)),
        (None, Some((image, None, Some(data)))) => (image, data),
        _ => return send(&nostr, emoji, None),
    };
    let inline = (data.len() <= crate::emoji::DM_INLINE_MAX).then(|| data.clone());
    let server = settings.peek().emoji_blob_server.clone();
    let (Some(server), Some(secret)) = (server, secret) else {
        if inline.is_none() {
            state.write().error_toast = Some(format!(
                ":{code}: is too large to react with in a DM without a blob server."
            ));
        }
        return send(&nostr, emoji, inline);
    };
    dioxus::core::spawn_forever(async move {
        let now = chrono::Utc::now().timestamp();
        let picture = match crate::nostr::blossom::upload(&server, &secret, &data, now).await {
            Ok(url) => {
                let mut s = state.write();
                if let Some(e) = s.saved_emoji.iter_mut().find(|e| e.image == image) {
                    e.blossom_url = Some(url.clone());
                }
                Some(url)
            }
            Err(why) => {
                state.write().error_toast = Some(format!("Couldn't upload :{code}: — {why}."));
                inline
            }
        };
        send(&nostr, emoji, picture);
    });
}

/// The full picker for a reaction, in the browser's top layer: the chat
/// scroller would clip it above the first visible line (trap 22).
#[component]
fn ReactionPicker(
    id: String,
    channel_id: Id,
    guild_id: Option<Id>,
    on_pick: EventHandler<String>,
    on_close: EventHandler<()>,
) -> Element {
    let state = use_app_state();
    // A guild reacts with its own emoji; a DM with the person's saved ones.
    let (emojis, urls) = guild_emoji_uris_of(&state.read(), channel_id);
    let focus = if cfg!(target_os = "android") {
        ""
    } else {
        "?.querySelector('input')?.focus({ preventScroll: true })"
    };
    rsx! {
        div {
            id: "{id}",
            "popover": "manual",
            // No display class here: it would beat the hidden state of a closed popover.
            class: "rounded-md bg-[var(--panel-solid)] border border-[var(--border)] shadow-lg p-2 text-[var(--text)]",
            style: "position:fixed;inset:auto;margin:0;max-width:calc(100vw - 16px);",
            onmounted: move |_| {
                let _ = document::eval(&format!(
                    "({})({id:?}, false); document.getElementById({id:?}){focus};",
                    include_str!("../../assets/voice-tooltip.js")
                ));
            },
            div { class: "dxf-emoji-popover",
                EmojiPicker {
                    guild_emojis: emojis,
                    emoji_urls: urls,
                    is_dm: guild_id.is_none(),
                    on_pick: move |pick: ComposerPick| {
                        if let Some(emoji) = pick_emoji(&pick) {
                            on_pick.call(emoji);
                        }
                    },
                    on_escape: move |_| on_close.call(()),
                }
            }
        }
    }
}

/// A soundboard sound's emoji: a glyph or the guild's own, never a saved one
/// from elsewhere — its members could not fetch the picture.
#[component]
pub(crate) fn SoundEmojiPicker(
    id: String,
    guild_id: Id,
    clearable: bool,
    on_pick: EventHandler<Option<String>>,
    on_close: EventHandler<()>,
) -> Element {
    let state = use_app_state();
    let (emojis, urls) = {
        let s = state.read();
        let list = s.emojis_of(guild_id).to_vec();
        let urls = list
            .iter()
            .filter_map(|e| {
                crate::image_assets::cached_uri(&s.emoji_images, &e.image)
                    .map(|u| (e.image.clone(), u))
            })
            .collect();
        (list, urls)
    };
    rsx! {
        div {
            id: "{id}",
            "popover": "manual",
            // No display class here: it would beat the hidden state of a closed popover.
            class: "rounded-md bg-[var(--panel-solid)] border border-[var(--border)] shadow-lg p-2 text-[var(--text)]",
            style: "position:fixed;inset:auto;margin:0;max-width:calc(100vw - 16px);",
            onmounted: move |_| {
                let _ = document::eval(&format!(
                    "({})({id:?}, false);",
                    include_str!("../../assets/voice-tooltip.js")
                ));
            },
            div { class: "dxf-emoji-popover",
                if clearable {
                    button {
                        r#type: "button",
                        class: "dxf-sound-emoji-clear",
                        onclick: move |_| on_pick.call(None),
                        {crate::i18n::text("No emoji", &[])}
                    }
                }
                EmojiPicker {
                    guild_emojis: emojis,
                    emoji_urls: urls,
                    is_dm: false,
                    on_pick: move |pick: ComposerPick| {
                        if let Some(emoji) = pick_emoji(&pick) {
                            on_pick.call(Some(emoji));
                        }
                    },
                    on_escape: move |_| on_close.call(()),
                }
            }
        }
    }
}

/// Loads saved emoji pictures off disk into the media cache, once each: a
/// DM has no gateway to ask, and a guild's picker shows them as saved.
pub fn use_saved_emoji_pictures() {
    let mut state = use_app_state();
    let mut warmed = use_signal(std::collections::HashSet::<String>::new);
    use_effect(move || {
        let s = state.read();
        let missing: Vec<String> = s
            .saved_emoji
            .iter()
            .map(|e| e.image.clone())
            .filter(|image| !s.emoji_images.contains_key(image) && !warmed.peek().contains(image))
            .collect();
        drop(s);
        if missing.is_empty() {
            return;
        }
        warmed.write().extend(missing.iter().cloned());
        spawn(async move {
            let loaded = tokio::task::spawn_blocking(move || {
                missing
                    .into_iter()
                    .filter_map(|image: String| {
                        crate::emoji::load_saved(&image).map(|d| (image, d))
                    })
                    .collect::<Vec<_>>()
            })
            .await
            .unwrap_or_default();
            if !loaded.is_empty() {
                let mut s = state.write();
                for (image, data) in loaded {
                    s.emoji_images.insert(image, data);
                }
            }
        });
    });
}

#[derive(Clone, PartialEq)]
struct EmojiMenuTarget {
    shortcode: String,
    image: String,
    guild_id: Id,
    url: String,
}

/// What a right-click on a custom emoji opens, in place of the picker's
/// grid: save it under a name of your own, or drop it from your saved ones.
#[component]
fn EmojiSaveForm(target: EmojiMenuTarget, on_done: EventHandler<()>) -> Element {
    let mut state = use_app_state();
    let saved = state.read().saved_emoji_of(&target.image).cloned();
    let guild_name = state
        .read()
        .guilds
        .iter()
        .find(|g| g.id == target.guild_id)
        .map(|g| g.name.clone())
        .or_else(|| saved.as_ref().map(|s| s.guild_name.clone()))
        .unwrap_or_default();
    let mut name = use_signal(|| target.shortcode.clone());
    let mut error = use_signal(|| None::<String>);
    let image = target.image.clone();
    let image_rm = target.image.clone();
    rsx! {
        div { class: "w-56 p-1",
            div { class: "flex items-center gap-2 mb-2",
                if target.url.is_empty() {
                    span { class: "text-[8px] text-[var(--text-dim)]", "…" }
                } else {
                    img { src: "{target.url}", style: "height:1.6em;width:auto;" }
                }
                span { class: "font-mono text-xs text-[var(--text)] truncate", ":{target.shortcode}:" }
                span { class: "text-[10px] text-[var(--text-dim)] truncate", "{guild_name}" }
            }
            if let Some(s) = saved {
                div { class: "text-[10px] text-[var(--text-dim)] mb-1.5",
                    {crate::i18n::text("Saved as :{0}: — yours to use in DMs.", std::slice::from_ref(&(s . shortcode)))}
                }
                div { class: "flex gap-2",
                    button {
                        r#type: "button",
                        class: "text-[10px] uppercase tracking-wider text-[var(--danger)] border border-[var(--border)] rounded px-2 py-0.5 hover:border-[var(--danger)] transition-colors",
                        onclick: move |_| {
                            state.write().remove_saved_emoji(&image_rm);
                            on_done.call(());
                        },
                        {crate::i18n::text("Remove from my emoji", &[])}
                    }
                    button {
                        r#type: "button",
                        class: "text-[10px] uppercase tracking-wider text-[var(--text-dim)] hover:text-[var(--text)] transition-colors",
                        onclick: move |_| on_done.call(()),
                        {crate::i18n::text("Back", &[])}
                    }
                }
            } else {
                div { class: "text-[10px] text-[var(--text-dim)] mb-1.5",
                    {crate::i18n::text("Save it to use in DMs, under a name of your own:", &[])}
                }
                div { class: "flex items-center gap-0.5 font-mono text-xs",
                    span { class: "text-[var(--text-dim)]", ":" }
                    input {
                        class: "flex-1 min-w-0 bg-transparent border border-[var(--border)] rounded px-1.5 py-0.5 text-xs text-[var(--text)] focus:outline-none focus:border-[var(--accent)]",
                        maxlength: crate::protocol::MAX_SHORTCODE_LEN as i64,
                        value: "{name}",
                        oninput: move |e| name.set(e.value()),
                    }
                    span { class: "text-[var(--text-dim)]", ":" }
                }
                if let Some(e) = error() {
                    div { class: "text-[10px] text-[var(--danger)] mt-1", {crate::i18n::message(&(e).to_string())} }
                }
                div { class: "flex gap-2 mt-1.5",
                    button {
                        r#type: "button",
                        class: "text-[10px] uppercase tracking-wider text-[var(--accent)] border border-[var(--border)] rounded px-2 py-0.5 hover:border-[var(--accent)] transition-colors",
                        onclick: move |_| {
                            match state.write().save_emoji(&name(), &image, target.guild_id) {
                                Ok(()) => on_done.call(()),
                                Err(e) => error.set(Some(e)),
                            }
                        },
                        {crate::i18n::text("Save to my emoji", &[])}
                    }
                    button {
                        r#type: "button",
                        class: "text-[10px] uppercase tracking-wider text-[var(--text-dim)] hover:text-[var(--text)] transition-colors",
                        onclick: move |_| on_done.call(()),
                        {crate::i18n::text("Back", &[])}
                    }
                }
            }
        }
    }
}

#[component]
fn ChatImage(
    address: String,
    size: Option<(u32, u32)>,
    preview: Option<String>,
    upload_pending: bool,
    sticker: bool,
) -> Element {
    let mut state = use_app_state();
    let resolved = use_memo(use_reactive(
        (&address, &preview),
        move |(address, preview)| {
            let s = state.read();
            let previews = crate::image_assets::preview_density()?;
            let data = if previews {
                if let Some(preview) = preview.as_deref() {
                    s.media_src_shared(preview)
                } else if s.server_image_previews {
                    match address.strip_prefix("media:") {
                        Some(name) => s.emoji_images.get_shared(&format!("preview-v2:{name}")),
                        None => s.media_src_shared(&address),
                    }
                } else {
                    s.media_src_shared(&address)
                }
            } else {
                s.media_src_shared(&address)
            }
            .filter(|data| !data.is_empty())?;
            Some(crate::image_assets::chat_source(data))
        },
    ));
    rsx! {
        if let Some(src) = resolved() {
            super::image_attachment::ImageAttachment {
                source:src,
                size,
                framed: !sticker,
                zoomable: !upload_pending,
                onclick: move |_| {

                    if let Some(source)=resolved(){
                        let data=source.data();let s=state.read();
                        let original=address.strip_prefix("media:").is_some_and(|name|s.emoji_images.is_original(&format!("preview-v2:{name}")));
                        let target=(!original).then(||super::image_viewer::Original::Community(address.clone()));drop(s);
                        state.write().image_viewer=Some(super::image_viewer::ImageView::new(data,target));
                    }

                },
            }
        } else {
            div {
                class: if sticker { "mt-1" } else { "mt-1 rounded-lg border border-[var(--border-strong)] bg-[var(--panel2)] flex items-center justify-center text-[10px] text-[var(--text-dim)]" },
                style: "{super::image_attachment::frame(size)} overflow: hidden; min-height: 0;",
                if !sticker {
                    span { class: "dxf-late", {crate::i18n::text("Loading image…", &[])} }
                }
            }
        }
    }
}

#[cfg(test)]
mod author_name_tests {
    use super::*;
    use crate::render_check::Checked;
    use std::{cell::RefCell, rc::Rc};

    #[test]
    fn a_dm_quick_reaction_uses_nostr_without_a_gateway_connection() {
        dioxus::html::set_event_converter(Box::new(dioxus::html::SerializedHtmlEventConverter));
        crate::identity::test_config_dir();
        use dioxus::core::{AttributeValue, Mutation};
        use std::any::Any;
        use tokio::sync::mpsc::UnboundedReceiver;
        type Export = Rc<
            RefCell<
                Option<(
                    Signal<bool>,
                    UnboundedReceiver<crate::nostr::service::NostrCmd>,
                    UnboundedReceiver<ClientMessage>,
                )>,
            >,
        >;
        let export: Export = Rc::default();
        let mut dom = VirtualDom::new_with_props(
            |export: Export| {
                let show = use_signal(|| false);
                let state = use_signal(|| {
                    let mut state = crate::state::AppState::empty();
                    state.dms.push(crate::state::DmInfo {
                        channel_id: Id::nil(),
                        other_pubkey: "a".repeat(64),
                    });
                    state
                });
                provide_context(state);
                let (nostr, gateway) = use_hook(|| {
                    let (nostr, dm_rx) = crate::nostr::service::NostrTx::test_channel_pair();
                    let (gateway, gateway_rx) = tokio::sync::mpsc::unbounded_channel();
                    *export.borrow_mut() = Some((show, dm_rx, gateway_rx));
                    (nostr, crate::state::GatewayTx(gateway))
                });
                provide_context(nostr);
                provide_context(gateway);
                let settings = use_signal(crate::settings::ClientSettings::default);
                provide_context(settings);
                rsx! { if show() { MessageRow { message: historical_message(), grouped: false } } }
            },
            export.clone(),
        );
        dom.rebuild_checked();
        let (mut show, mut dm, mut gateway) = export.borrow_mut().take().unwrap();
        show.set(true);
        let edits = dom.render_checked();
        let button = edits
            .edits
            .iter()
            .find_map(|edit| match edit {
                Mutation::SetAttribute {
                    name: "data-context-emoji",
                    value: AttributeValue::Text(value),
                    id,
                    ..
                } if *value == "👍" => Some(*id),
                _ => None,
            })
            .expect("DM reactions must be available in the touch context menu");
        let click: Rc<dyn Any> = Rc::new(dioxus::html::PlatformEventData::new(Box::new(
            dioxus::html::SerializedMouseData::default(),
        )));
        dom.runtime()
            .handle_event("click", Event::new(click, true), button);
        assert!(
            matches!(dm.try_recv(), Ok(crate::nostr::service::NostrCmd::React { channel_id, message_id, emoji, picture: None }) if channel_id == Id::nil() && message_id == Id::nil() && emoji == "👍")
        );
        assert!(gateway.try_recv().is_err());
    }

    fn historical_message() -> Message {
        Message {
            event_notice: None,
            poll: None,
            id: Id::nil(),
            channel_id: Id::nil(),
            author: crate::protocol::User {
                pubkey: "a".repeat(64),
                username: "Before".into(),
            },
            author_bot: false,
            content: "Unchanged content".into(),
            image: None,
            image_metadata: None,
            attachment: None,
            pinned: false,
            reactions: vec![],
            reply_to: Some(crate::protocol::ReplyRef {
                message_id: Id::new_v4(),
                author_pubkey: "a".repeat(64),
                author_username: "Before".into(),
                excerpt: "Unchanged excerpt".into(),
            }),
            created_at: chrono::Utc::now(),
            edited_at: None,
        }
    }

    #[test]
    fn historical_message_and_quote_names_follow_live_metadata_with_recorded_fallback() {
        type Export = Rc<RefCell<Option<Signal<crate::state::AppState>>>>;
        let export: Export = Rc::default();
        let mut dom = VirtualDom::new_with_props(
            |export: Export| {
                let message = use_hook(historical_message);
                let state = use_signal(|| {
                    let mut state = crate::state::AppState::empty();
                    state.messages.insert(Id::nil(), vec![message.clone()]);
                    state
                });
                use_context_provider(|| state);
                use_context_provider(|| {
                    crate::state::GatewayTx(tokio::sync::mpsc::unbounded_channel().0)
                });
                use_context_provider(crate::nostr::service::NostrTx::test_channel);
                use_context_provider(|| Signal::new(crate::settings::ClientSettings::default()));
                *export.borrow_mut() = Some(state);
                rsx! { MessageRow { message, grouped: false } }
            },
            export.clone(),
        );
        let initial = dom.rebuild_to_vec();
        assert_eq!(
            initial
                .edits
                .iter()
                .filter(|edit| matches!(edit,
                    dioxus::core::Mutation::CreateTextNode { value, .. } if *value == "Before"
                ))
                .count(),
            2
        );
        let mut state = export.borrow().unwrap();
        let original = state.read().messages[&Id::nil()][0].clone();
        assert!(
            state
                .write()
                .note_name(&"a".repeat(64), "After".into(), 200)
        );
        let changed = dom.render_checked();
        assert_eq!(
            changed
                .edits
                .iter()
                .filter(|edit| matches!(edit,
                    dioxus::core::Mutation::SetText { value, .. } if *value == "After"
                ))
                .count(),
            2
        );
        state.write().nostr_names.clear();
        let fallback = dom.render_checked();
        assert_eq!(
            fallback
                .edits
                .iter()
                .filter(|edit| matches!(edit,
                    dioxus::core::Mutation::SetText { value, .. } if *value == "Before"
                ))
                .count(),
            2
        );
        assert_eq!(state.read().messages[&Id::nil()][0], original);
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;
    use crate::render_check::Checked;
    use std::{cell::RefCell, rc::Rc};

    #[test]
    fn missing_chat_images_keep_the_placeholder_and_can_resolve_later() {
        type Export = Rc<RefCell<Option<Signal<crate::state::AppState>>>>;
        let export: Export = Rc::default();
        let mut dom = VirtualDom::new_with_props(
            |export: Export| {
                let state = use_signal(|| {
                    let mut state = crate::state::AppState::empty();
                    state
                        .emoji_images
                        .insert("missing.png".into(), String::new());
                    state
                });
                use_context_provider(|| state);
                *export.borrow_mut() = Some(state);
                rsx! { ChatImage { address: "media:missing.png".to_owned(), preview: None, upload_pending: false, sticker: false } }
            },
            export.clone(),
        );
        let loading = crate::i18n::text("Loading image…", &[]);
        let placeholder = |edits: &[dioxus::core::Mutation]| {
            assert!(edits.iter().any(|edit| matches!(edit,
                dioxus::core::Mutation::CreateTextNode { value, .. } if *value == loading
            )));
            assert!(!edits.iter().any(|edit| matches!(edit,
                dioxus::core::Mutation::SetAttribute { name: "src", value: dioxus::core::AttributeValue::Text(value), .. }
                    if value.is_empty()
            )));
        };
        placeholder(&dom.rebuild_to_vec().edits);
        let mut state = export.borrow().unwrap();
        let image = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aXioAAAAASUVORK5CYII=";
        state
            .write()
            .emoji_images
            .insert("missing.png".into(), image.into());
        assert!(dom.render_checked().edits.iter().any(|edit| matches!(edit,
            dioxus::core::Mutation::SetAttribute { name: "src", value: dioxus::core::AttributeValue::Text(value), .. }
                if value == image
        )));
        state
            .write()
            .emoji_images
            .insert("missing.png".into(), String::new());
        placeholder(&dom.render_checked().edits);
        assert!(state.read().emoji_images.contains_key("missing.png"));
    }
}

pub use super::image_viewer::ImageViewer;

/// 22px and 48px against the 14px message text, so both follow the text size
/// setting; the chat emoji slider scales them. Inline stays inside one line.
const INLINE_EMOJI_EM: f64 = 22.0 / 14.0;
const JUMBO_EMOJI_EM: f64 = 48.0 / 14.0;
/// A message's emoji read their size from this, which `MessageContent` raises
/// for an emoji-only message instead of passing a flag through every node.
const EMOJI_EM_VAR: &str = "--dxf-emoji-em";
/// Reactions keep their size: emoji glyphs draw smaller than their box.
const REACTION_EMOJI_EM: f64 = 1.8;
/// A line of chrome, not a message: the emoji sliders size chat, and a topic
/// grown by them pushed the channel list apart.
const COMPACT_EMOJI_EM: f64 = 1.25;

/// `reaction`: sized by the reaction slider, not the chat one, so a big chat
/// emoji does not blow up every pill under a message.
/// `extra`: what a DM carried for its own shortcodes (NIP-30), consulted
/// after the guild.
#[component]
pub(crate) fn EmojiText(
    text: String,
    guild_id: Option<Id>,
    #[props(default)] reaction: bool,
    #[props(default)] extra: Vec<(String, String)>,
    #[props(default)] compact: bool,
    /// No `:code:` title on the pictures, for a holder that labels them itself.
    #[props(default)]
    untitled: bool,
) -> Element {
    let state = use_app_state();
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let percent = if reaction {
        settings.read().reaction_size_percent
    } else {
        settings.read().emoji_size_percent
    };
    let scale = f64::from(percent.clamp(50, 250)) / 100.0;
    let in_message = !compact && !reaction;
    let size = if compact {
        format!("{COMPACT_EMOJI_EM}em")
    } else if reaction {
        format!("{}em", REACTION_EMOJI_EM * scale)
    } else {
        format!("calc(var({EMOJI_EM_VAR}, {INLINE_EMOJI_EM}em) * {scale})")
    };
    // Centred on the text beside it; chrome keeps the old baseline offset.
    let align = if in_message { "middle" } else { "-0.3em" };
    let parts: Vec<(String, Option<String>)> = {
        let s = state.read();
        crate::emoji::split_shortcodes(&text)
            .into_iter()
            .map(|p| match p {
                crate::emoji::Piece::Text(t) => (t.to_string(), None),
                crate::emoji::Piece::Shortcode(code) => {
                    let url = guild_id.and_then(|g| s.emoji_uri(g, code)).or_else(|| {
                        extra
                            .iter()
                            .find(|(c, _)| c == code)
                            .map(|(_, u)| u.clone())
                    });
                    (code.to_string(), Some(url.unwrap_or_default()))
                }
            })
            .collect()
    };

    rsx! {
        for (body, emoji) in parts.into_iter() {
            match emoji {
                Some(url) if !url.is_empty() && in_message => rsx! {
                    EmojiHover { name: Some(body.clone()), picture: Some(url.clone()),
                        img {
                            src: "{url}",
                            alt: ":{body}:",
                            style: "height:{size};width:auto;display:inline-block;vertical-align:{align};",
                        }
                    }
                },
                Some(url) if !url.is_empty() => rsx! {
                    img {
                        src: "{url}",
                        alt: ":{body}:",
                        title: if untitled { String::new() } else { format!(":{body}:") },
                        style: "height:{size};width:auto;display:inline-block;vertical-align:{align};",
                    }
                },
                Some(_) => rsx! { ":{body}:" },
                None => rsx! { UnicodeEmojiText { text: body, size: size.clone(), hover: in_message } },
            }
        }
    }
}

#[component]
fn UnicodeEmojiText(text: String, size: String, hover: bool) -> Element {
    rsx! {
        for (part, emoji) in crate::emoji::unicode_parts(&text) {
            if emoji && hover {
                EmojiHover { name: unicode_name(part).map(str::to_owned), glyph: Some(part.to_owned()),
                    span {
                        style: "font-size:{size};line-height:1;display:inline-block;vertical-align:middle;",
                        "{part}"
                    }
                }
            } else if emoji {
                span { style: "font-size:{size};", "{part}" }
            } else {
                "{part}"
            }
        }
    }
}

fn unicode_name(glyph: &str) -> Option<&'static str> {
    let bare = |s: &str| s.replace('\u{fe0f}', "");
    let glyph = bare(glyph);
    EMOJIS
        .iter()
        .find(|(e, _)| bare(e) == glyph)
        .map(|(_, name)| *name)
}

/// The emoji at preview size with its name, in the browser's top layer:
/// the chat scroller would clip it above the first visible line (trap 22).
#[component]
fn EmojiHover(
    name: Option<String>,
    #[props(default)] picture: Option<String>,
    #[props(default)] glyph: Option<String>,
    children: Element,
) -> Element {
    let mut shown = use_signal(|| false);
    let id = use_hook(|| format!("emoji-tip-{}", uuid::Uuid::new_v4()));
    rsx! {
        span {
            onmouseenter: move |_| shown.set(true),
            onmouseleave: move |_| shown.set(false),
            {children}
            if shown() {
                span {
                    id: "{id}",
                    "popover": "manual",
                    role: "tooltip",
                    // No display class here: it would beat the hidden state of a closed popover.
                    class: "pointer-events-none select-none rounded-lg bg-[var(--panel-solid)] border border-[var(--border)] shadow-xl px-3 py-2 text-[var(--text)]",
                    style: "position:fixed;inset:auto;margin:0;width:max-content;max-width:calc(100vw - 16px);",
                    onmounted: move |_| {
                        let _ = document::eval(&format!("({})({id:?}, true)", include_str!("../../assets/voice-tooltip.js")));
                    },
                    span { class: "flex items-center gap-3",
                        if let Some(src) = picture.clone() {
                            img { src, alt: "", style: "height:48px;width:auto;max-width:96px;object-fit:contain;" }
                        } else if let Some(glyph) = glyph.clone() {
                            span { style: "font-size:40px;line-height:1.2;", "{glyph}" }
                        }
                        if let Some(name) = name.clone() {
                            span { class: "text-sm font-semibold whitespace-nowrap", ":{name}:" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn MessageContent(content: String, channel_id: Id, message_id: Id) -> Element {
    let state = use_app_state();
    let (guild_id, markdown) = state
        .read()
        .channels
        .iter()
        .find(|c| c.id == channel_id)
        .map(|c| (Some(c.guild_id), c.markdown))
        .unwrap_or_default();
    let extra: Vec<(String, String)> = state
        .read()
        .dm_emoji
        .get(&message_id)
        .cloned()
        .unwrap_or_default();
    let mentions = spaced_mentions(&state.read(), &content, channel_id);
    let gif = crate::giphy::message_gif(&content);
    let jumbo = {
        let s = state.read();
        crate::emoji::jumbo(&content, |code| {
            guild_id.is_some_and(|g| s.emoji_image(g, code).is_some())
                || extra.iter().any(|(c, url)| c == code && !url.is_empty())
        })
    };
    let link = rsx! {
        super::markup::Markup { content, markdown, guild_id, extra, mentions }
    };
    match gif {
        Some(id) => rsx! { super::gif_picker::GifEmbed { id, link } },
        None if jumbo => rsx! {
            span { style: "{EMOJI_EM_VAR}:{JUMBO_EMOJI_EM}em;", {link} }
        },
        None => link,
    }
}

// Document listeners survive a composer rebuilt when a channel locks or unlocks.
const COMPOSER_JS: &str = r#"
return (async function () {
  const id = '__ID__', mine = '__GEN__';
  window.__dxfComposers = window.__dxfComposers || {};
  if (window.__dxfComposers[id]) window.__dxfComposers[id].off();
  const find = () => document.getElementById(id);
  let suggesting = false, saved = null, alive = true;
  const serialize = (node, partial = false) => {
    let out = '';
    let previousBlock = false;
    node.childNodes.forEach((n, index) => {
      const block = n.nodeType === 1 && (n.tagName === 'DIV' || n.tagName === 'P');
      if (index && (block || previousBlock)) out += '\n';
      const last = index === node.childNodes.length - 1;
      if (n.nodeType === 3) out += n.nodeValue;
      else if (n.nodeType === 1) {
        if (n.tagName === 'IMG' && n.dataset.code) out += ':' + n.dataset.code + ':';
        // Browsers leave a final BR as a caret placeholder, not another line.
        else if (n.tagName === 'BR') { if (!last || partial) out += '\n'; }
        else out += serialize(n, partial && last);
      }
      previousBlock = block;
    });
    return out;
  };
  const caretIn = (el) => {
    const sel = window.getSelection();
    if (!sel || !sel.rangeCount) return null;
    const r = sel.getRangeAt(0);
    return el.contains(r.startContainer) ? r : null;
  };
  const beforeCaret = (el) => {
    const r = caretIn(el);
    if (!r) return null;
    const pre = document.createRange();
    pre.setStart(el, 0);
    pre.setEnd(r.startContainer, r.startOffset);
    return serialize(pre.cloneContents(), true);
  };
  const report = (kept) => {
    const el = find();
    if (!el || !alive) return;
    const text = serialize(el);
    if (text === '' && el.innerHTML !== '') el.innerHTML = '';
    const message = { k: 'input', text: text, before: beforeCaret(el) };
    if (kept === true) message.kept = true;
    dioxus.send(message);
  };
  let selecting = false;
  const remember = () => {
    const el = find();
    const r = el && caretIn(el);
    if (r) saved = r.cloneRange();
    const sel = window.getSelection();
    const now = !!(r && sel && !sel.isCollapsed);
    if (now === selecting || !alive) return;
    selecting = now;
    dioxus.send({ k: 'selection', on: now });
  };
  const restore = (el) => {
    el.focus();
    const sel = window.getSelection();
    sel.removeAllRanges();
    if (saved && el.contains(saved.startContainer)) sel.addRange(saved);
    else { const r = document.createRange(); r.selectNodeContents(el); r.collapse(false); sel.addRange(r); }
  };
  const tokenRange = (r) => {
    const n = r.startContainer;
    if (n.nodeType !== 3) return r;
    const m = /(^|\s)[@:]([\p{L}\p{N}_.-]*)$/u.exec(n.nodeValue.slice(0, r.startOffset));
    if (!m) return r;
    const t = document.createRange();
    t.setStart(n, r.startOffset - m[2].length - 1);
    const remaining = /^[\p{L}\p{N}_.-]*/u.exec(n.nodeValue.slice(r.startOffset))[0].length;
    t.setEnd(n, r.startOffset + remaining);
    return t;
  };
  const insert = (nodes, replaceToken) => {
    const el = find();
    if (!el) return;
    restore(el);
    const sel = window.getSelection();
    let r = sel.getRangeAt(0);
    if (!sel.isCollapsed) { r.deleteContents(); r.collapse(true); }
    if (replaceToken) { r = tokenRange(r); r.deleteContents(); }
    let last = null;
    for (const node of nodes) {
      if (last) r.setStartAfter(last); else r.collapse(true);
      r.insertNode(node);
      last = node;
    }
    if (last) { r.setStartAfter(last); r.collapse(true); }
    sel.removeAllRanges();
    sel.addRange(r);
    saved = r.cloneRange();
    report();
  };
  // Marks, not <b>: the browser's own bold is lost when the field is serialized.
  const wrap = (mark) => {
    const el = find();
    const r = el && caretIn(el);
    if (!r) return;
    const tail = document.createTextNode(mark), head = document.createTextNode(mark);
    const end = r.cloneRange(); end.collapse(false); end.insertNode(tail);
    const start = r.cloneRange(); start.collapse(true); start.insertNode(head);
    const inside = document.createRange();
    inside.setStartAfter(head); inside.setEndBefore(tail);
    const sel = window.getSelection();
    sel.removeAllRanges();
    sel.addRange(inside);
    saved = inside.cloneRange();
    report();
  };
  const MARKS = { b: '**', i: '*', u: '__' };
  const FORMATS = { ...MARKS, s: '~~', spoiler: '||' };
  const api = {
    insertText: (text, replaceToken) => insert([document.createTextNode(text)], replaceToken),
    insertEmoji: (code, url, replaceToken, space) => {
      const img = document.createElement('img');
      img.src = url;
      img.alt = ':' + code + ':';
      img.title = ':' + code + ':';
      img.dataset.code = code;
      img.draggable = false;
      img.contentEditable = 'false';
      insert(space ? [img, document.createTextNode(' ')] : [img], replaceToken);
    },
    clear: () => { const el = find(); if (el) { el.innerHTML = ''; saved = null; report(); } },
    suggest: (on) => { suggesting = !!on; },
    focus: () => { const el = find(); if (el) restore(el); },
    // A toolbar or a menu took the selection with the focus; `restore` puts back the last one here.
    format: (kind) => {
      const el = find();
      if (!el || !FORMATS[kind]) return;
      if (!caretIn(el)) restore(el);
      wrap(FORMATS[kind]);
    },
    off: (gen) => {
      if (gen && gen !== mine) return;
      alive = false;
      document.removeEventListener('input', onInput);
      document.removeEventListener('keydown', onKey);
      document.removeEventListener('paste', onPaste);
      document.removeEventListener('selectionchange', remember);
      if (window.__dxfComposers[id] === api) delete window.__dxfComposers[id];
    },
  };
  const within = (e) => { const el = find(); return el && e.target && el.contains(e.target) ? el : null; };
  const onInput = (e) => { if (within(e)) report(); };
  const onKey = (e) => {
    if (!within(e) || e.isComposing) return;
    const mark = (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && MARKS[e.key.toLowerCase()];
    if (mark) { e.preventDefault(); wrap(mark); return; }
    if (e.key === 'Enter') {
      e.preventDefault();
      if (e.shiftKey) document.execCommand('insertLineBreak');
      else dioxus.send({ k: suggesting ? 'pick' : 'submit' });
      return;
    }
    if (!suggesting) return;
    if (e.key === 'ArrowUp' || e.key === 'ArrowDown') { e.preventDefault(); dioxus.send({ k: 'move', down: e.key === 'ArrowDown' }); }
    else if (e.key === 'Tab') { e.preventDefault(); dioxus.send({ k: 'pick' }); }
    else if (e.key === 'Escape') { e.preventDefault(); dioxus.send({ k: 'dismiss' }); }
  };
  const onPaste = (e) => {
    if (!within(e) || !e.clipboardData) return;
    for (const it of e.clipboardData.items || []) if (it.kind === 'file') return;
    e.preventDefault();
    const text = (e.clipboardData.getData('text/plain') || '').replace(/\r\n?/g, '\n');
    if (text) document.execCommand('insertText', false, text);
  };
  document.addEventListener('input', onInput);
  document.addEventListener('keydown', onKey);
  document.addEventListener('paste', onPaste);
  document.addEventListener('selectionchange', remember);
  window.__dxfComposers[id] = api;
  const kept = __KEPT__;
  const field = kept && find();
  if (field && field.innerHTML === '') { field.textContent = kept; report(true); }
  try {
    while (alive) {
      const m = await new Promise(resolve => dioxus.recv().then(resolve, () => resolve(null)));
      if (m === null) break;
    }
  } finally {
    api.off();
  }
})();
"#;

fn composer_call(id: &str, method: &str, args: &[Value]) {
    let args: Vec<String> = args.iter().map(Value::to_string).collect();
    let _ = document::eval(&format!(
        "(window.__dxfComposers || {{}})[{}]?.{method}({});",
        Value::String(id.to_string()),
        args.join(",")
    ));
}

/// Cancels `mousedown`: a button that takes focus takes the selection it is meant to wrap.
#[component]
fn FormatButton(composer: String, kind: &'static str, title: String, children: Element) -> Element {
    rsx! {
        button {
            r#type: "button",
            title: "{title}",
            aria_label: "{title}",
            onmousedown: move |e| e.prevent_default(),
            onclick: move |_| composer_call(&composer, "format", &[Value::String(kind.into())]),
            {children}
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum ComposerPick {
    Unicode(&'static str),
    Custom { code: String, url: String },
    Mention { pubkey: String, username: String },
}

#[derive(Clone, PartialEq)]
struct ComposerSuggestion {
    name: String,
    pick: ComposerPick,
}

const MAX_SUGGESTIONS: usize = 8;

#[path = "chat_mentions.rs"]
mod mentions;

fn completion_token(before: &str) -> Option<String> {
    mentions::active_token(before).or_else(|| active_token(before))
}

/// The `:ab…` the caret sits at the end of: two or more name characters
/// after a colon that starts a word, so a URL or a time never opens the list.
fn active_token(before: &str) -> Option<String> {
    let colon = before.rfind(':')?;
    let token = &before[colon + 1..];
    if token.len() < 2 || !token.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    before[..colon]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace)
        .then(|| token.to_ascii_lowercase())
}

/// Prefix matches before substring ones, this guild's emoji before the
/// built-in set within each.
fn emoji_suggestions(
    token: &str,
    guild: &[GuildEmoji],
    urls: &std::collections::HashMap<String, String>,
) -> Vec<ComposerSuggestion> {
    let mut out = Vec::new();
    for prefix in [true, false] {
        let hit = |name: &str| {
            if prefix {
                name.starts_with(token)
            } else {
                !name.starts_with(token) && name.contains(token)
            }
        };
        out.extend(
            guild
                .iter()
                .filter(|e| hit(&e.shortcode))
                .map(|e| ComposerSuggestion {
                    name: e.shortcode.clone(),
                    pick: ComposerPick::Custom {
                        code: e.shortcode.clone(),
                        url: urls.get(&e.image).cloned().unwrap_or_default(),
                    },
                }),
        );
        // Shortest, then alphabetical: CLDR order put fist_raised before fire for `:fi`.
        let mut unicode: Vec<&(&'static str, &'static str)> =
            EMOJIS.iter().filter(|(_, name)| hit(name)).collect();
        unicode.sort_by_key(|(_, name)| (name.len(), *name));
        out.extend(unicode.into_iter().map(|(emoji, name)| ComposerSuggestion {
            name: (*name).to_string(),
            pick: ComposerPick::Unicode(emoji),
        }));
        if out.len() >= MAX_SUGGESTIONS {
            break;
        }
    }
    out.truncate(MAX_SUGGESTIONS);
    out
}

/// The emoji a composer may offer: the guild's in a guild channel, the
/// person's saved ones in a DM. The urls are whatever the media cache holds
/// right now.
fn guild_emojis_of(
    s: &crate::state::AppState,
    channel_id: Id,
) -> (Vec<GuildEmoji>, std::collections::HashMap<String, String>) {
    let gid = s
        .channels
        .iter()
        .find(|c| c.id == channel_id)
        .map(|c| c.guild_id);
    let list = match gid {
        Some(g) => s.emojis_of(g).to_vec(),
        None if s.dm_of(channel_id).is_some() => s
            .saved_emoji
            .iter()
            .map(|e| GuildEmoji {
                id: e.guild_id,
                guild_id: e.guild_id,
                shortcode: e.shortcode.clone(),
                image: e.image.clone(),
                added_by: String::new(),
                created_ms: 0,
            })
            .collect(),
        None => Vec::new(),
    };
    let urls = list
        .iter()
        .filter_map(|e| {
            s.emoji_images
                .get(&e.image)
                .map(|u| (e.image.clone(), u.clone()))
        })
        .collect();
    (list, urls)
}

/// `guild_emojis_of` for drawing: page paths, not the bytes a DM carries.
fn guild_emoji_uris_of(
    s: &crate::state::AppState,
    channel_id: Id,
) -> (Vec<GuildEmoji>, std::collections::HashMap<String, String>) {
    let (list, _) = guild_emojis_of(s, channel_id);
    let uris = list
        .iter()
        .filter_map(|e| {
            crate::image_assets::cached_uri(&s.emoji_images, &e.image).map(|u| (e.image.clone(), u))
        })
        .collect();
    (list, uris)
}

fn suggestions_now(
    s: &crate::state::AppState,
    channel_id: Id,
    token: &str,
) -> Vec<ComposerSuggestion> {
    if let Some(query) = token.strip_prefix('@') {
        return mentions::suggestions(s, channel_id, query);
    }
    let (list, urls) = guild_emoji_uris_of(s, channel_id);
    emoji_suggestions(token, &list, &urls)
}

fn note_recent_emoji(settings: Signal<crate::settings::ClientSettings>, pick: &ComposerPick) {
    if let Some(key) = pick_emoji(pick) {
        note_emoji_used(settings, &key);
    }
}

/// The text a pick sends: the glyph, or `:code:` for a picture.
fn pick_emoji(pick: &ComposerPick) -> Option<String> {
    match pick {
        ComposerPick::Unicode(e) => Some(e.to_string()),
        ComposerPick::Custom { code, .. } => Some(format!(":{code}:")),
        ComposerPick::Mention { .. } => None,
    }
}

fn note_emoji_used(mut settings: Signal<crate::settings::ClientSettings>, emoji: &str) {
    let mut next = settings.peek().clone();
    next.note_emoji_used(emoji);
    settings.set(next.clone());
    crate::settings::save(&next);
}

/// The four reactions a message's menu offers: the latest this conversation
/// accepts, topped up from `QUICK_REACTIONS`. Each is the emoji and its picture, if any.
fn quick_reactions(
    recent: &[String],
    customs: &[GuildEmoji],
    url: impl Fn(&GuildEmoji) -> String,
) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::with_capacity(4);
    for e in recent {
        let picked = match e.strip_prefix(':').and_then(|e| e.strip_suffix(':')) {
            Some(code) => customs
                .iter()
                .find(|g| g.shortcode == code)
                .map(|g| (e.clone(), url(g))),
            None => EMOJIS
                .iter()
                .any(|(u, _)| u == e)
                .then(|| (e.clone(), String::new())),
        };
        out.extend(picked);
        if out.len() == 4 {
            return out;
        }
    }
    for e in QUICK_REACTIONS {
        if out.len() == 4 {
            break;
        }
        if !out.iter().any(|(o, _)| o == e) {
            out.push((e.to_string(), String::new()));
        }
    }
    out
}

/// The recent picks this conversation can still send, with their titles: a
/// picture from another guild has no place here.
fn recent_picks(
    recent: &[String],
    list: &[GuildEmoji],
    urls: &std::collections::HashMap<String, String>,
) -> Vec<(ComposerPick, String)> {
    recent
        .iter()
        .filter_map(
            |e| match e.strip_prefix(':').and_then(|e| e.strip_suffix(':')) {
                Some(code) => list.iter().find(|g| g.shortcode == code).map(|g| {
                    let url = urls.get(&g.image).cloned().unwrap_or_default();
                    (
                        ComposerPick::Custom {
                            code: code.to_string(),
                            url,
                        },
                        e.clone(),
                    )
                }),
                None => EMOJIS
                    .iter()
                    .find(|(u, _)| u == e)
                    .map(|&(u, name)| (ComposerPick::Unicode(u), format!(":{name}:"))),
            },
        )
        .collect()
}

/// Whether `name` answers a picker search: `:fi` and `fi` both find `fire`.
fn emoji_matches(query: &str, name: &str) -> bool {
    let query = query.trim().trim_matches(':').to_lowercase();
    query.is_empty() || name.to_lowercase().contains(&query)
}

#[component]
fn ComposerEmojiPicker(
    composer_id: String,
    channel_id: Id,
    is_dm: bool,
    open: Signal<bool>,
    dismiss: String,
) -> Element {
    let state = use_app_state();
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let mut open = open;
    let pick_id = composer_id.clone();
    let escape_id = composer_id.clone();
    let (emojis, urls) = guild_emoji_uris_of(&state.read(), channel_id);
    rsx! {
        div { "data-dismiss": "{dismiss}", class: "dxf-emoji-popover dxf-pop-in absolute bottom-full right-3 mb-2 p-2 bg-[var(--panel-solid)] border border-[var(--border)] rounded-md shadow-lg z-30",
            EmojiPicker {
                guild_emojis: emojis,
                emoji_urls: urls,
                is_dm,
                on_pick: move |pick: ComposerPick| {
                    insert_pick(&pick_id, &pick, false, false);
                    note_recent_emoji(settings, &pick);
                    open.set(false);
                },
                on_escape: move |_| {
                    open.set(false);
                    composer_call(&escape_id, "focus", &[]);
                },
            }
        }
    }
}

/// Recent, then `guild_emojis` (in a DM, saved ones), then every
/// unicode emoji, under one search. Shared by the composer and reactions.
#[component]
fn EmojiPicker(
    guild_emojis: Vec<GuildEmoji>,
    emoji_urls: std::collections::HashMap<String, String>,
    is_dm: bool,
    on_pick: EventHandler<ComposerPick>,
    on_escape: EventHandler<()>,
) -> Element {
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let mut emoji_menu = use_signal(|| None::<EmojiMenuTarget>);
    let mut query = use_signal(String::new);
    let pid = use_hook(|| format!("dxf-emoji-{}", uuid::Uuid::new_v4().simple()));
    // ~1800 glyphs at once held the first open for seconds; one group per frame keeps it instant.
    let mut mounted = use_signal(|| 1_usize);
    use_future(move || async move {
        while mounted() < EMOJI_GROUPS.len() {
            tokio::time::sleep(std::time::Duration::from_millis(16)).await;
            mounted += 1;
        }
    });
    let q = query();
    let searching = !q.trim().trim_matches(':').is_empty();
    let recent = if searching {
        Vec::new()
    } else {
        recent_picks(&settings.read().recent_emoji, &guild_emojis, &emoji_urls)
    };
    let guild_shown: Vec<GuildEmoji> = guild_emojis
        .iter()
        .filter(|e| emoji_matches(&q, &e.shortcode))
        .cloned()
        .collect();
    let unicode_shown: Vec<(&'static str, &'static str)> = if searching {
        EMOJIS
            .iter()
            .copied()
            .filter(|(_, name)| emoji_matches(&q, name))
            .collect()
    } else {
        Vec::new()
    };
    let first = guild_shown
        .first()
        .map(|e| ComposerPick::Custom {
            code: e.shortcode.clone(),
            url: emoji_urls.get(&e.image).cloned().unwrap_or_default(),
        })
        .or_else(|| {
            unicode_shown
                .first()
                .map(|&(u, _)| ComposerPick::Unicode(u))
        });
    let nothing = searching && first.is_none();
    let custom_label = if is_dm {
        crate::i18n::text("Your emoji", &[])
    } else {
        crate::i18n::text("This guild", &[])
    };
    // The rail keeps every section a search hides, so a press there can clear it.
    let rail_recent = searching
        && !recent_picks(&settings.read().recent_emoji, &guild_emojis, &emoji_urls).is_empty()
        || !recent.is_empty();
    let rail_custom = !guild_emojis.is_empty();
    let custom_icon = guild_emojis
        .first()
        .and_then(|e| emoji_urls.get(&e.image).cloned());
    let has_recent = !recent.is_empty();
    let jump = {
        let pid = pid.clone();
        move |target: String| {
            let (mut query, mut mounted) = (query, mounted);
            query.set(String::new());
            mounted.set(EMOJI_GROUPS.len());
            let args = serde_json::json!([pid, target]);
            let _ = document::eval(&format!("({EMOJI_JUMP_JS}).apply(null, {args});"));
        }
    };

    rsx! {
        div { class: "contents",
            if let Some(target) = emoji_menu() {
                EmojiSaveForm { target, on_done: move |_| emoji_menu.set(None) }
            } else {
                input {
                    class: "w-full shrink-0 mb-2 bg-transparent border border-[var(--border)] rounded px-2 py-1 text-xs text-[var(--text)] focus:outline-none focus:border-[var(--accent)]",
                    aria_label: crate::i18n::text("Search emoji…", &[]),
                    placeholder: crate::i18n::text("Search emoji…", &[]),
                    value: "{query}",
                    // The soft keyboard would cover the grid the search is meant to narrow.
                    onmounted: move |e| async move {
                        if !cfg!(target_os = "android") {
                            let _ = e.set_focus(true).await;
                        }
                    },
                    oninput: move |e| query.set(e.value()),
                    onkeydown: move |e: KeyboardEvent| match e.key() {
                        Key::Enter => {
                            e.prevent_default();
                            if let Some(p) = first.clone() {
                                on_pick.call(p);
                            }
                        }
                        Key::Escape => {
                            e.prevent_default();
                            e.stop_propagation();
                            on_escape.call(());
                        }
                        _ => {}
                    },
                }
                div { class: "dxf-emoji-body",
                    onmousedown: move |e| e.prevent_default(),
                    nav { id: "{pid}-rail", class: "dxf-emoji-rail",
                        if rail_recent {
                            button {
                                r#type: "button",
                                class: "dxf-emoji-rail-btn",
                                "data-emoji-target": "recent",
                                title: crate::i18n::text("Recently used", &[]),
                                aria_label: crate::i18n::text("Recently used", &[]),
                                onclick: { let jump = jump.clone(); move |_| jump("recent".into()) },
                                span { class: "dxf-emoji-rail-icon", dangerous_inner_html: super::icons::CLOCK }
                            }
                        }
                        if rail_custom {
                            button {
                                r#type: "button",
                                class: "dxf-emoji-rail-btn",
                                "data-emoji-target": "custom",
                                title: "{custom_label}",
                                aria_label: "{custom_label}",
                                onclick: { let jump = jump.clone(); move |_| jump("custom".into()) },
                                if let Some(url) = custom_icon.clone() {
                                    img { src: "{url}", alt: "" }
                                } else {
                                    span { class: "dxf-emoji-rail-icon", dangerous_inner_html: super::icons::SMILE }
                                }
                            }
                        }
                        for (i, (group, _)) in EMOJI_GROUPS.iter().enumerate() {
                            button {
                                key: "g{i}",
                                r#type: "button",
                                class: "dxf-emoji-rail-btn",
                                "data-emoji-target": "g{i}",
                                title: crate::i18n::label(emoji_group_label(*group)).to_string(),
                                aria_label: crate::i18n::label(emoji_group_label(*group)).to_string(),
                                onclick: { let jump = jump.clone(); move |_| jump(format!("g{i}")) },
                                "{emoji_group_glyph(*group)}"
                            }
                        }
                    }
                    div {
                        id: "{pid}-scroll",
                        class: "dxf-emoji-scroll",
                        onmounted: {
                            let pid = pid.clone();
                            move |_| {
                                let args = serde_json::json!([pid]);
                                let _ = document::eval(&format!("({EMOJI_RAIL_JS}).apply(null, {args});"));
                            }
                        },
                        if has_recent {
                            section { "data-emoji-section": "recent",
                                div { class: "dxf-emoji-heading", {crate::i18n::text("Recently used", &[])} }
                                div { class: "dxf-emoji-grid dxf-emoji-cols grid grid-cols-8 gap-0.5 pb-1.5 mb-1.5 border-b border-[var(--border)]",
                                    for (p, title) in recent.into_iter() {
                                        button {
                                            key: "{title}",
                                            r#type: "button",
                                            class: "dxf-emoji-cell flex items-center justify-center rounded hover:bg-white/[0.06]",
                                            title: "{title}",
                                            onclick: {
                                                let p = p.clone();
                                                move |_| on_pick.call(p.clone())
                                            },
                                            match &p {
                                                ComposerPick::Custom { url, .. } if !url.is_empty() => rsx! { img { src: "{url}" } },
                                                ComposerPick::Unicode(e) => rsx! { "{e}" },
                                                _ => rsx! { span { class: "text-[8px] text-[var(--text-dim)]", "…" } },
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if !guild_shown.is_empty() {
                            section { "data-emoji-section": "custom",
                                div { class: "dxf-emoji-heading", "{custom_label}" }
                                div { class: "dxf-emoji-grid dxf-emoji-cols grid grid-cols-8 gap-0.5 pb-1.5 mb-1.5 border-b border-[var(--border)]",
                                    for e in guild_shown.into_iter() {
                                        {
                                            let code = e.shortcode.clone();
                                            let url = emoji_urls.get(&e.image).cloned().unwrap_or_default();
                                            let target = EmojiMenuTarget { shortcode: e.shortcode.clone(), image: e.image.clone(), guild_id: e.guild_id, url: url.clone() };
                                            let custom = ComposerPick::Custom { code: code.clone(), url: url.clone() };
                                            rsx! {
                                                button {
                                                    key: "{e.shortcode}",
                                                    r#type: "button",
                                                    class: "dxf-emoji-cell flex items-center justify-center rounded hover:bg-white/[0.06]",
                                                    title: crate::i18n::text(":{0}: — right-click to save or remove", std::slice::from_ref(&(code))),
                                                    onclick: move |_| on_pick.call(custom.clone()),
                                                    oncontextmenu: move |ev: MouseEvent| {
                                                        ev.prevent_default();
                                                        emoji_menu.set(Some(target.clone()));
                                                    },
                                                    if url.is_empty() {
                                                        span { class: "text-[8px] text-[var(--text-dim)]", "…" }
                                                    } else {
                                                        img { src: "{url}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if searching {
                            if !unicode_shown.is_empty() {
                                div { class: "dxf-emoji-grid dxf-emoji-cols grid grid-cols-8 gap-0.5",
                                    for (emoji, name) in unicode_shown.into_iter() {
                                        {unicode_cell(emoji, name, on_pick)}
                                    }
                                }
                            }
                        } else {
                            for index in 0..mounted().min(EMOJI_GROUPS.len()) {
                                UnicodeEmojiGroup { key: "g{index}", index, on_pick }
                            }
                        }
                        if nothing {
                            div { class: "dxf-emoji-grid dxf-emoji-cols grid grid-cols-8",
                                div { class: "px-1 py-2 text-[11px] text-[var(--text-dim)]", style: "grid-column: 1 / -1;",
                                    {crate::i18n::text("No emoji match your search.", &[])}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One `EMOJI_GROUPS` run. Its own component so mounting the next group leaves
/// this one undiffed, and `dxf-emoji-deferred` lets the page skip drawing it offscreen.
#[component]
fn UnicodeEmojiGroup(index: usize, on_pick: EventHandler<ComposerPick>) -> Element {
    let (group, range) = EMOJI_GROUPS[index].clone();
    let rows = |cols: usize, cell: usize, gap: usize| {
        let rows = range.len().div_ceil(cols);
        rows * cell + rows.saturating_sub(1) * gap
    };
    let style = format!(
        "--dxf-emoji-h:{}px;--dxf-emoji-h-touch:{}px;",
        rows(8, 40, 2),
        rows(6, 44, 4)
    );
    rsx! {
        section { "data-emoji-section": "g{index}",
            div { class: "dxf-emoji-heading", {crate::i18n::label(emoji_group_label(group))} }
            div { class: "dxf-emoji-grid dxf-emoji-cols dxf-emoji-deferred grid grid-cols-8 gap-0.5", style: "{style}",
                for &(emoji, name) in &EMOJIS[range] {
                    {unicode_cell(emoji, name, on_pick)}
                }
            }
        }
    }
}

fn unicode_cell(
    emoji: &'static str,
    name: &'static str,
    on_pick: EventHandler<ComposerPick>,
) -> Element {
    rsx! {
        button {
            key: "{name}",
            r#type: "button",
            class: "dxf-emoji-cell flex items-center justify-center rounded hover:bg-white/[0.06]",
            title: ":{name}:",
            onclick: move |_| on_pick.call(ComposerPick::Unicode(emoji)),
            "{emoji}"
        }
    }
}

fn insert_pick(id: &str, pick: &ComposerPick, replace_token: bool, space: bool) {
    let tail = if space { " " } else { "" };
    match pick {
        ComposerPick::Mention { username, .. } => composer_call(
            id,
            "insertText",
            &[
                Value::String(format!("@{username}{tail}")),
                Value::Bool(replace_token),
            ],
        ),
        ComposerPick::Unicode(e) => composer_call(
            id,
            "insertText",
            &[
                Value::String(format!("{e}{tail}")),
                Value::Bool(replace_token),
            ],
        ),
        ComposerPick::Custom { code, url } if url.is_empty() => composer_call(
            id,
            "insertText",
            &[
                Value::String(format!(":{code}:{tail}")),
                Value::Bool(replace_token),
            ],
        ),
        ComposerPick::Custom { code, url } => composer_call(
            id,
            "insertEmoji",
            &[
                Value::String(code.clone()),
                Value::String(url.clone()),
                Value::Bool(replace_token),
                Value::Bool(space),
            ],
        ),
    }
}

/// Saved emoji used in `content` whose picture has no blob url yet and is
/// loaded: `(code, image, data url)`, each once.
fn uploads_needed(
    s: &crate::state::AppState,
    channel_id: Id,
    content: &str,
) -> Vec<(String, String, String)> {
    let (list, urls) = guild_emojis_of(s, channel_id);
    let mut out: Vec<(String, String, String)> = Vec::new();
    for piece in crate::emoji::split_shortcodes(content) {
        let crate::emoji::Piece::Shortcode(code) = piece else {
            continue;
        };
        let Some(e) = list.iter().find(|e| e.shortcode == code) else {
            continue;
        };
        if out.iter().any(|(_, image, _)| image == &e.image) {
            continue;
        }
        let saved = s.saved_emoji_of(&e.image);
        if saved.is_some_and(|saved| saved.blossom_url.is_some()) {
            continue;
        }
        if let Some(data) = urls.get(&e.image).filter(|d| d.starts_with("data:")) {
            out.push((code.to_string(), e.image.clone(), data.clone()));
        }
    }
    out
}

/// The rank an author has reached here. Their name wears its colour and its
/// emoji follows the name; the key's own colour is for everyone unranked.
fn rank_of(
    s: &crate::state::AppState,
    guild_id: Id,
    pubkey: &str,
) -> Option<crate::protocol::LevelTier> {
    let rules = s.leveling_of(guild_id);
    let member = s
        .members
        .iter()
        .find(|m| m.guild_id == guild_id && m.user.pubkey == pubkey)?;
    rules
        .enabled
        .then(|| rules.tier_at(member.xp).cloned())
        .flatten()
}

/// What a held message draws its emoji with: the blob url once there is one,
/// else the local picture, whatever its size — it is never sent.
fn preview_emoji(
    s: &crate::state::AppState,
    channel_id: Id,
    content: &str,
) -> Vec<(String, String)> {
    let (list, urls) = guild_emojis_of(s, channel_id);
    let mut out: Vec<(String, String)> = Vec::new();
    for piece in crate::emoji::split_shortcodes(content) {
        let crate::emoji::Piece::Shortcode(code) = piece else {
            continue;
        };
        if out.iter().any(|(c, _)| c == code) {
            continue;
        }
        let Some(e) = list.iter().find(|e| e.shortcode == code) else {
            continue;
        };
        let url = s
            .saved_emoji_of(&e.image)
            .and_then(|saved| saved.blossom_url.clone())
            .or_else(|| urls.get(&e.image).cloned());
        if let Some(url) = url {
            out.push((code.to_string(), url));
        }
    }
    out
}

/// One per conversation, outliving the composer: a send waiting on an upload
/// still has to go first after the person switches chats.
fn dm_send_queue(channel_id: Id) -> std::sync::Arc<tokio::sync::Mutex<()>> {
    static QUEUES: std::sync::OnceLock<
        parking_lot::Mutex<std::collections::HashMap<Id, std::sync::Arc<tokio::sync::Mutex<()>>>>,
    > = std::sync::OnceLock::new();
    QUEUES
        .get_or_init(Default::default)
        .lock()
        .entry(channel_id)
        .or_default()
        .clone()
}

/// Builds the tags and hands the message to the Nostr service. True when it
/// went; the caller clears the composer.
fn send_dm(
    mut state: Signal<crate::state::AppState>,
    nostr: &crate::nostr::service::NostrTx,
    channel_id: Id,
    peer: String,
    content: String,
    reply_event: Option<String>,
    replaces: Option<String>,
) -> bool {
    let (emoji, skipped) = {
        let s = state.read();
        let (list, urls) = guild_emojis_of(&s, channel_id);
        crate::emoji::dm_emoji_tags(&content, |code| {
            let e = list.iter().find(|e| e.shortcode == code)?;
            s.saved_emoji_of(&e.image)
                .and_then(|saved| saved.blossom_url.clone())
                .or_else(|| urls.get(&e.image).cloned())
        })
    };
    if !skipped.is_empty() {
        let names: Vec<String> = skipped.iter().map(|c| format!(":{c}:")).collect();
        state.write().error_toast = Some(format!(
            "{} too large to send in a DM — sent as text.",
            names.join(", ")
        ));
    }
    if !nostr.try_send(crate::nostr::service::NostrCmd::Send {
        peer,
        text: content,
        reply_to: reply_event,
        emoji,
        replaces,
    }) {
        state.write().error_toast =
            Some("The message service is unavailable. Your draft has been kept.".into());
        return false;
    }
    true
}

fn composer_focus_key(state: &crate::state::AppState, channel_id: Id) -> (bool, Option<(Id, u64)>) {
    let open = if state.dm_mode {
        state.dm_of(channel_id).is_some()
    } else {
        state.channels.iter().any(|c| c.id == channel_id)
    };
    (
        open && state.selected_channel == Some(channel_id),
        state
            .composer_focus_request
            .filter(|(id, _)| *id == channel_id),
    )
}

#[component]
fn Composer(
    channel_id: Id,
    composer_label: String,
    mut dropped_file: Signal<Option<Dropped>>,
) -> Element {
    let mut state = use_app_state();
    let replying_to = use_memo(move || {
        state
            .read()
            .replying_to
            .clone()
            .filter(|r| r.channel_id == channel_id)
    });
    let mut draft = use_signal(String::new);
    let mut pending_image = use_signal::<Option<PendingImage>>(|| None);
    let mut attach_err = use_signal::<Option<String>>(|| None);
    let mut show_emoji = use_signal(|| false);
    let mut show_stickers = use_signal(|| false);
    let mut show_gif = use_signal(|| false);
    let mut show_attach = use_signal(|| false);
    let poll_target = try_use_context::<super::polls::PollTarget>();
    let emoji_dismiss = super::dismiss::use_dismiss(show_emoji);
    let attach_dismiss = super::dismiss::use_dismiss(show_attach);
    let mut pending_file = use_signal::<Option<(String, String)>>(|| None);
    let mut file_request = use_signal(|| None::<Id>);
    let mut caret_token = use_signal(|| None::<String>);
    let mut selected = use_signal(|| 0_usize);
    let mut last_typing = use_signal::<Option<std::time::Instant>>(|| None);
    let gateway = use_gateway();
    let gateway_submit = gateway.clone();
    let nostr_submit = use_context::<crate::nostr::service::NostrTx>();
    let nostr_gif = nostr_submit.clone();
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let identity = use_context::<crate::identity::Identity>();
    let composer_id = format!("dxf-composer-{channel_id}");
    let mut mounted_editor = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let focus_request = use_memo(move || composer_focus_key(&state.read(), channel_id));
    let focus_id = composer_id.clone();
    use_effect(move || {
        let (active, _revision) = focus_request();
        // Focus raises Android's soft keyboard over the messages just opened.
        if active
            && !cfg!(target_os = "android")
            && let Some(editor) = mounted_editor()
        {
            let id = focus_id.clone();
            spawn(async move {
                if let Err(error) = editor.set_focus(true).await {
                    tracing::debug!(%error, "Could not focus the composer");
                }
                composer_call(&id, "focus", &[]);
            });
        }
    });
    // Names this mount's script, so a drop that lands after the next mount's
    // script has started leaves that one alone.
    let instance = use_hook(|| uuid::Uuid::new_v4().to_string());
    {
        let id = composer_id.clone();
        let instance = instance.clone();
        use_drop(move || {
            composer_call(&id, "off", &[Value::String(instance)]);
            crate::left_off::note_draft(channel_id, "");
        });
    }

    let mut generation = use_signal(|| 0_u64);
    let loading_image = use_signal(|| false);
    let mut show_format = use_signal(|| false);
    let mut selecting = use_signal(|| false);
    let mut view_once = use_signal(|| false);
    // A phone's row has no room for another button, so there the bar comes with a selection.
    let format_bar =
        show_format() || (cfg!(any(target_os = "android", target_os = "ios")) && selecting());
    use_effect(move || {
        if let Some(dropped) = dropped_file() {
            dropped_file.set(None);
            load_attachment(
                Some(dropped),
                upload_limit(&state.peek(), channel_id),
                pending_image,
                attach_err,
                generation,
                loading_image,
            );
        }
    });
    use_future(move || async move {
        let mut eval = document::eval(PASTE_JS);
        while let Ok(msg) = eval.recv::<Value>().await {
            if msg.get("k").and_then(Value::as_str) == Some("paste") {
                load_attachment(
                    None,
                    upload_limit(&state.peek(), channel_id),
                    pending_image,
                    attach_err,
                    generation,
                    loading_image,
                );
            }
        }
    });

    let is_dm = state.read().dm_of(channel_id).is_some();
    let markdown = state
        .read()
        .channels
        .iter()
        .any(|c| c.id == channel_id && c.markdown);
    let shortcut = if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl+"
    };
    let file_guild = state
        .read()
        .channels
        .iter()
        .find(|channel| channel.id == channel_id)
        .map(|channel| channel.guild_id)
        .filter(|_| !is_dm && state.read().server_chat_tools);
    use_saved_emoji_pictures();
    let suggestions = caret_token()
        .as_deref()
        .map(|t| suggestions_now(&state.read(), channel_id, t))
        .unwrap_or_default();
    let has_suggestions = use_memo(move || {
        caret_token()
            .as_deref()
            .is_some_and(|t| !suggestions_now(&state.read(), channel_id, t).is_empty())
    });
    {
        let id = composer_id.clone();
        use_effect(move || composer_call(&id, "suggest", &[Value::Bool(has_suggestions())]));
    }
    use_effect(move || {
        let _ = caret_token();
        selected.set(0);
    });

    let locked = {
        let state = use_app_state();
        let s = state.read();
        composer_locked(&s, channel_id)
    };
    if locked {
        return rsx! {
            div { class: "px-3 pb-3 shrink-0",
                div { class: "flex items-center gap-2 border border-[var(--border)] rounded-lg px-3 py-2 text-xs text-[var(--text-dim)]",
                    span { "🔒" }
                    span { {crate::i18n::text("This channel is read-only.", &[])} }
                }
            }
        };
    }

    use_effect(move || {
        if pending_image().is_some() {
            pending_file.set(None);
        }
    });

    let finish_id = composer_id.clone();
    let mut finish = move || -> bool {
        let reply_to = replying_to.peek().as_ref().map(|r| r.message_id);
        follow_bottom();
        draft.set(String::new());
        caret_token.set(None);
        composer_call(&finish_id, "clear", &[]);
        generation.with_mut(|n| *n = n.wrapping_add(1));
        pending_image.set(None);
        pending_file.set(None);
        view_once.set(false);
        show_emoji.set(false);
        show_stickers.set(false);
        show_gif.set(false);
        if reply_to.is_some() {
            state.write().replying_to = None;
        }
        true
    };
    {
        let mut finish = finish.clone();
        use_effect(move || {
            let result = state.read().file_upload_result.clone();
            if let Some((id, why)) = result
                && Some(id) == *file_request.peek()
            {
                file_request.set(None);
                match why {
                    Some(why) => attach_err.set(Some(why)),
                    None => {
                        finish();
                    }
                }
            }
        });
    }
    let mut submit = move || -> bool {
        let content = draft().trim().to_string();
        let image_name = pending_image
            .peek()
            .as_ref()
            .and_then(|image| image.name.clone());
        let image = pending_image.peek().as_ref().map(|image| image.url.clone());
        let file = pending_file();
        if content.is_empty() && image.is_none() && file.is_none() {
            return false;
        }
        if file_request.peek().is_some() {
            return false;
        }
        tracing::debug!(%channel_id, chars = content.len(), "composer submit");
        let reply_to = replying_to().map(|r| r.message_id);
        let dm_peer = state
            .read()
            .dm_of(channel_id)
            .map(|d| d.other_pubkey.clone());
        if let Some(peer) = dm_peer {
            if !crate::nostr::outbox::has_room(state.peek().dm_pending, 1) {
                state.write().error_toast = Some("Too many messages await delivery. Your draft has been kept; retry a failed message first.".into());
                return false;
            }
            if let Some(data_url) = image {
                let Some(server) = settings.peek().dm_blob_server.clone() else {
                    attach_err.set(Some(
                        "Choose a file server in your account settings to send encrypted images."
                            .into(),
                    ));
                    return false;
                };
                let request = uuid::Uuid::new_v4();
                let permit = match crate::nostr::dm_image::prepare_permit() {
                    Ok(permit) => permit,
                    Err(error) => {
                        attach_err.set(Some(error));
                        return false;
                    }
                };
                let current_generation = *generation.peek();
                let sent_text = content.clone();
                let (queued, completion) = tokio::sync::oneshot::channel();
                let reply_to =
                    reply_to.and_then(|id| state.peek().nostr_event_ids.get(&id).cloned());
                if !nostr_submit.try_send(crate::nostr::service::NostrCmd::Image {
                    peer,
                    server,
                    data_url,
                    file_name: image_name,
                    text: content,
                    reply_to,
                    view_once: *view_once.peek(),
                    queued,
                    permit,
                }) {
                    attach_err.set(Some(
                        "The message service is unavailable. Your draft has been kept.".into(),
                    ));
                    return false;
                }
                file_request.set(Some(request));
                let mut finish_image = finish.clone();
                spawn(async move {
                    let result = completion.await.unwrap_or_else(|_| {
                        Err("Could not queue the image. Your draft was kept.".into())
                    });
                    if *file_request.peek() != Some(request) {
                        return;
                    }
                    file_request.set(None);
                    match result {
                        Ok(()) if *generation.peek() == current_generation => {
                            if *draft.peek() == sent_text {
                                finish_image();
                            } else {
                                pending_image.set(None);
                            }
                        }
                        Ok(()) => {}
                        Err(error) => attach_err.set(Some(error)),
                    }
                });
                return false;
            }
            let reply_event =
                reply_to.and_then(|id| state.read().nostr_event_ids.get(&id).cloned());
            // With a blob server, a saved emoji's picture goes up once, on
            // first use, and only then does the message go — the tag needs
            // the url. Without one, or if the upload fails, inline as before.
            let needed = settings
                .peek()
                .emoji_blob_server
                .clone()
                .map(|server| (server, uploads_needed(&state.peek(), channel_id, &content)))
                .filter(|(_, needed)| !needed.is_empty());
            let queue = dm_send_queue(channel_id);
            if needed.is_none()
                && let Ok(_turn) = queue.try_lock()
            {
                return send_dm(
                    state,
                    &nostr_submit,
                    channel_id,
                    peer,
                    content,
                    reply_event,
                    None,
                ) && finish();
            }
            // Shown now with the clock; anything typed meanwhile queues behind
            // it, since restamping it later would read as a skewed clock (trap 18).
            let key = uuid::Uuid::new_v4().to_string();
            if !nostr_submit.try_send(crate::nostr::service::NostrCmd::Hold {
                key: key.clone(),
                peer: peer.clone(),
                text: content.clone(),
                reply_to: reply_event.clone(),
                emoji: preview_emoji(&state.peek(), channel_id, &content),
            }) {
                state.write().error_toast =
                    Some("The message service is unavailable. Your draft has been kept.".into());
                return false;
            }
            let secret = identity.secret_key();
            let nostr = nostr_submit.clone();
            dioxus::core::spawn_forever(async move {
                let _turn = queue.lock().await;
                for (server, (code, image, data)) in
                    needed.into_iter().flat_map(|(server, needed)| {
                        needed.into_iter().map(move |n| (server.clone(), n))
                    })
                {
                    let now = chrono::Utc::now().timestamp();
                    match crate::nostr::blossom::upload(&server, &secret, &data, now).await {
                        Ok(url) => {
                            let mut s = state.write();
                            if let Some(e) = s.saved_emoji.iter_mut().find(|e| e.image == image) {
                                e.blossom_url = Some(url);
                            }
                        }
                        Err(why) => {
                            state.write().error_toast = Some(format!(
                                "Couldn't upload :{code}: — {why}. Sending it inside the message instead."
                            ));
                        }
                    }
                }
                send_dm(
                    state,
                    &nostr,
                    channel_id,
                    peer,
                    content,
                    reply_event,
                    Some(key),
                );
            });
            return finish();
        } else {
            if state.peek().status != crate::state::ConnectionStatus::Ready {
                state.write().error_toast =
                    Some("The server is reconnecting. Your draft has been kept.".into());
                return false;
            }
            // The draft stays until the server takes the file: a refusal
            // (too large, a lost frame) must not cost the person their message.
            if let Some((name, data_url)) = file {
                let request_id = uuid::Uuid::new_v4();
                file_request.set(Some(request_id));
                attach_err.set(None);
                gateway_submit.send(ClientMessage::SendFile {
                    request_id,
                    channel_id,
                    name,
                    data_url,
                    content,
                    reply_to,
                });
                spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                    if *file_request.peek() == Some(request_id) {
                        file_request.set(None);
                        attach_err.set(Some(
                            "No upload confirmation. Check the chat before sending again.".into(),
                        ));
                    }
                });
                return false;
            }
            // The preview is made here rather than on attach, holding the draft
            // meanwhile, so a later message cannot overtake the picture.
            if let Some(image) = image {
                let request = Id::new_v4();
                file_request.set(Some(request));
                attach_err.set(None);
                let current_generation = *generation.peek();
                let sent_text = content.clone();
                let gateway = gateway_submit.clone();
                let mut finish_image = finish.clone();
                spawn(async move {
                    let source = image.clone();
                    let preview = tokio::task::spawn_blocking(move || {
                        crate::chat_image::preview_data_url(&source).ok().flatten()
                    })
                    .await
                    .ok()
                    .flatten();
                    if *file_request.peek() != Some(request) {
                        return;
                    }
                    file_request.set(None);
                    if *generation.peek() != current_generation {
                        return;
                    }
                    if state.peek().status != crate::state::ConnectionStatus::Ready {
                        state.write().error_toast =
                            Some("The server is reconnecting. Your draft has been kept.".into());
                        return;
                    }
                    match preview {
                        Some(preview) if state.peek().server_progressive_image_uploads => {
                            let upload_id = crate::protocol::Id::new_v4();
                            gateway.send(ClientMessage::BeginImageUpload {
                                upload_id,
                                channel_id,
                                content,
                                preview,
                                image_name,
                                reply_to,
                            });
                            gateway.send(ClientMessage::CompleteImageUpload { upload_id, image });
                        }
                        image_preview => gateway.send(ClientMessage::SendMessage {
                            image_name,
                            channel_id,
                            content,
                            image: Some(image),
                            image_preview,
                            reply_to,
                        }),
                    }
                    if *draft.peek() == sent_text {
                        finish_image();
                    } else {
                        pending_image.set(None);
                    }
                });
                return false;
            }
            gateway_submit.send(ClientMessage::SendMessage {
                image_name,
                channel_id,
                content,
                image: None,
                image_preview: None,
                reply_to,
            });
        }
        finish()
    };

    // Sent on its own, so a half-written draft stays where it is.
    let send_gif = {
        let gateway = gateway.clone();
        let nostr = nostr_gif;
        move |url: String| {
            let reply_to = replying_to.peek().as_ref().map(|r| r.message_id);
            let dm_peer = state
                .read()
                .dm_of(channel_id)
                .map(|d| d.other_pubkey.clone());
            if let Some(peer) = dm_peer {
                let reply_event =
                    reply_to.and_then(|id| state.read().nostr_event_ids.get(&id).cloned());
                let queue = dm_send_queue(channel_id);
                let nostr = nostr.clone();
                dioxus::core::spawn_forever(async move {
                    let _turn = queue.lock().await;
                    send_dm(state, &nostr, channel_id, peer, url, reply_event, None);
                });
            } else {
                if state.peek().status != crate::state::ConnectionStatus::Ready {
                    state.write().error_toast =
                        Some("The server is reconnecting. Try the GIF again.".into());
                    return;
                }
                gateway.send(ClientMessage::SendMessage {
                    image_name: None,
                    channel_id,
                    content: url,
                    image: None,
                    image_preview: None,
                    reply_to,
                });
            }
            follow_bottom();
            if reply_to.is_some() {
                state.write().replying_to = None;
            }
        }
    };

    let gateway_typing = gateway.clone();
    let notify_typing = move || {
        let now = std::time::Instant::now();
        let send = match *last_typing.peek() {
            Some(t) => now.duration_since(t).as_secs() >= 2,
            None => true,
        };
        if send {
            last_typing.set(Some(now));
            gateway_typing.send(ClientMessage::Typing { channel_id });
        }
    };

    let pick = {
        let id = composer_id.clone();
        move |i: usize| {
            let Some(token) = caret_token.peek().clone() else {
                return;
            };
            let list = suggestions_now(&state.peek(), channel_id, &token);
            if let Some(s) = list.get(i) {
                insert_pick(&id, &s.pick, true, true);
                note_recent_emoji(settings, &s.pick);
            }
            caret_token.set(None);
        }
    };
    {
        let id = composer_id.clone();
        let instance = instance.clone();
        let submit = submit.clone();
        let notify_typing = notify_typing.clone();
        let pick = pick.clone();
        use_future(move || {
            let kept = Value::from(crate::left_off::take_draft(channel_id)).to_string();
            let js = COMPOSER_JS
                .replace("__ID__", &id)
                .replace("__GEN__", &instance)
                // Last: a kept draft may itself spell a placeholder.
                .replace("__KEPT__", &kept);
            let mut submit = submit.clone();
            let mut notify_typing = notify_typing.clone();
            let mut pick = pick.clone();
            async move {
                let mut eval = document::eval(&js);
                while let Ok(msg) = eval.recv::<Value>().await {
                    match msg.get("k").and_then(Value::as_str) {
                        Some("input") => {
                            let text = msg.get("text").and_then(Value::as_str).unwrap_or_default();
                            let token = msg
                                .get("before")
                                .and_then(Value::as_str)
                                .and_then(completion_token);
                            // A draft put back after a restart is not someone typing.
                            let kept = msg.get("kept").and_then(Value::as_bool).unwrap_or(false);
                            crate::left_off::note_draft(channel_id, text);
                            if *draft.peek() != text {
                                draft.set(text.to_string());
                                if !text.is_empty() && !kept {
                                    notify_typing();
                                }
                            }
                            if *caret_token.peek() != token {
                                caret_token.set(token);
                            }
                        }
                        Some("submit") => {
                            submit();
                        }
                        Some("pick") => pick(*selected.peek()),
                        Some("move") => {
                            let down = msg.get("down").and_then(Value::as_bool).unwrap_or(true);
                            let n = caret_token
                                .peek()
                                .as_deref()
                                .map(|t| suggestions_now(&state.peek(), channel_id, t).len())
                                .unwrap_or(0);
                            if n > 0 {
                                let cur = *selected.peek() % n;
                                selected.set(if down {
                                    (cur + 1) % n
                                } else {
                                    (cur + n - 1) % n
                                });
                            }
                        }
                        Some("dismiss") => caret_token.set(None),
                        Some("selection") => {
                            selecting.set(msg.get("on").and_then(Value::as_bool).unwrap_or(false));
                        }
                        _ => {}
                    }
                }
            }
        });
    }

    rsx! {
        div { class: "dxf-composer-shell px-3 pb-3 shrink-0 relative",

            if let Some(r) = replying_to() {
                div { class: "flex items-center gap-2 mb-1 px-2 py-1 rounded-t-md bg-[var(--panel-solid)] border border-b-0 border-[var(--border)] text-[11px]",
                    span { class: "shrink-0 text-[var(--text-dim)] opacity-60", "↩" }
                    span { class: "shrink-0 text-[var(--text-muted)]", {crate::i18n::text("Replying to", &[])} }
                    span { class: "shrink-0 font-medium text-[var(--accent)]", {state.read().display_name_or(&r.author_pubkey, &r.author_username)} }
                    span { class: "truncate text-[var(--text-dim)]", {super::markup::plain(&r.excerpt)} }
                    button {
                        class: "ml-auto shrink-0 w-5 h-5 rounded text-[var(--text-dim)] hover:text-[var(--danger)] leading-none transition-colors",
                        title: crate::i18n::text("Cancel reply", &[]),
                        onclick: move |_| state.write().replying_to = None,
                        "✕"
                    }
                }
            }

            if show_emoji() {
                ComposerEmojiPicker { composer_id: composer_id.clone(), channel_id, is_dm, open: show_emoji, dismiss: emoji_dismiss.clone() }
            }

            if !suggestions.is_empty() {
                div {
                    class: "dxf-composer-suggestions dxf-pop-in absolute bottom-full left-3 right-3 mb-2 p-1 bg-[var(--panel-solid)] border border-[var(--border)] rounded-md shadow-lg z-30",
                    id: "dxf-suggestions-{channel_id}",
                    role: "listbox",
                    div { class: "text-[9px] uppercase tracking-wider text-[var(--text-dim)] px-2 pb-1",
                        if caret_token().as_deref().is_some_and(|t| t.starts_with('@')) {
                            {crate::i18n::text("Mention a user", &[])}
                        } else {
                            {crate::i18n::text("Emoji — ↑↓ to choose, Enter or Tab to insert", &[])}
                        }
                    }
                    for (i, s) in suggestions.iter().cloned().enumerate() {
                        {
                            let is_selected = i == selected() % suggestions.len().max(1);
                            let mut pick = pick.clone();
                            rsx! {
                                button {
                                    key: "{i}-{s.name}",
                                    id: "dxf-suggestion-{channel_id}-{i}",
                                    role: "option",
                                    aria_selected: is_selected,
                                    r#type: "button",
                                    class: if is_selected {
                                        "w-full flex items-center gap-2 px-2 h-7 rounded bg-white/[0.08] text-xs text-[var(--text)] text-left"
                                    } else {
                                        "w-full flex items-center gap-2 px-2 h-7 rounded text-xs text-[var(--text-muted)] text-left hover:bg-white/[0.04]"
                                    },
                                    onmouseenter: move |_| selected.set(i),
                                    onmousedown: move |e| e.prevent_default(),
                                    onclick: move |_| pick(i),
                                    span { class: "w-6 flex items-center justify-center text-base leading-none shrink-0",
                                        match &s.pick {
                                            ComposerPick::Mention { pubkey, .. } => rsx! {
                                                crate::features::profiles::Avatar {
                                                    pubkey: pubkey.clone(), name: s.name.clone(), size: "w-6 h-6", text: "text-[10px]"
                                                }
                                            },
                                            ComposerPick::Unicode(e) => rsx! { "{e}" },
                                            ComposerPick::Custom { url, .. } if !url.is_empty() => rsx! {
                                                img { src: "{url}", style: "height:1.2em;width:auto;" }
                                            },
                                            ComposerPick::Custom { .. } => rsx! { span { class: "text-[8px] text-[var(--text-dim)]", "…" } },
                                        }
                                    }
                                    span { class: "truncate",
                                        if let ComposerPick::Mention { username, pubkey } = &s.pick {
                                            "{s.name}"
                                            span { class: "ml-2 text-[var(--text-dim)]", "@{username} · #{crate::identity::discriminator(pubkey)}" }
                                        } else { ":{s.name}:" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if format_bar {
                div { class: "dxf-format-bar", role: "toolbar", aria_label: crate::i18n::text("Text formatting", &[]),
                    FormatButton { composer: composer_id.clone(), kind: "b", title: crate::i18n::text("Bold", &[]), b { "B" } }
                    FormatButton { composer: composer_id.clone(), kind: "i", title: crate::i18n::text("Italic", &[]), i { "I" } }
                    FormatButton { composer: composer_id.clone(), kind: "u", title: crate::i18n::text("Underline", &[]), u { "U" } }
                    FormatButton { composer: composer_id.clone(), kind: "s", title: crate::i18n::text("Strikethrough", &[]), s { "S" } }
                    FormatButton { composer: composer_id.clone(), kind: "spoiler", title: crate::i18n::text("Spoiler: hidden until pressed", &[]), {crate::i18n::text("Spoiler", &[])} }
                }
            }
            if loading_image() {
                div { class: "mb-2 flex items-center text-[11px] text-[var(--text-dim)]", role: "status",
                    span { class: "dx-spinner" }
                    {crate::i18n::text("Reading the picture…", &[])}
                }
            } else if file_request().is_some() && pending_image().is_some() {
                div { class: "mb-2 flex items-center text-[11px] text-[var(--text-dim)]", role: "status",
                    span { class: "dx-spinner" }
                    {crate::i18n::text("Preparing the picture…", &[])}
                }
            }
            if let Some(img) = pending_image() {
                div { class: "mb-2 flex items-center gap-2",
                    button {
                        r#type: "button",
                        title: crate::i18n::text("Enlarge image preview", &[]),
                        aria_label: crate::i18n::text("Enlarge image preview", &[]),
                        style: "cursor:zoom-in;",
                        onclick: { let full = img.url.clone(); move |_| state.write().image_viewer = Some(full.clone().into()) },
                        img {
                            class: "h-16 w-16 object-cover rounded border border-[var(--border-strong)] bg-[var(--panel2)]",
                            src: "{img.url}",
                            alt: crate::i18n::text("pending attachment", &[]),
                        }
                    }
                    button {
                        r#type: "button",
                        class: "text-[10px] uppercase tracking-wider text-[var(--text-dim)] hover:text-[var(--danger)] transition-colors",
                        onclick: move |_| { generation.with_mut(|n| *n = n.wrapping_add(1)); pending_image.set(None); view_once.set(false); },
                        {crate::i18n::text("Remove", &[])}
                    }
                    if is_dm {
                        button {
                            r#type: "button",
                            class: if view_once() { "dxf-view-once-toggle dxf-view-once-on" } else { "dxf-view-once-toggle" },
                            title: crate::i18n::text("They can open it one time, then it is deleted for both of you", &[]),
                            aria_pressed: view_once(),
                            onclick: move |_| view_once.toggle(),
                            {crate::i18n::text("View once", &[])}
                        }
                    }
                }
            }
            if let Some(err) = attach_err() {
                div { class: "mb-2 text-[10px] text-[var(--danger)]", {crate::i18n::message(&(err).to_string())} }
            }

            if let Some((name, data_url)) = pending_file() {
                div { class: "mb-2 flex items-center gap-2",
                    div { class: "h-10 max-w-xs min-w-0 flex items-center gap-2 px-3 rounded border border-[var(--border-strong)] bg-[var(--panel2)] text-xs text-[var(--text)]",
                        span { class: "block w-4 h-4 shrink-0 text-[var(--text-dim)]", dangerous_inner_html: super::icons::FILE }
                        span { class: "truncate", "{name}" }
                        span { class: "shrink-0 text-[var(--text-dim)]", {crate::i18n::text("{0} KB", &[(file_kb (& data_url)).to_string()])} }
                    }
                    button {
                        r#type: "button",
                        class: "text-[10px] uppercase tracking-wider text-[var(--text-dim)] hover:text-[var(--danger)] transition-colors",
                        disabled: file_request().is_some(),
                        onclick: move |_| pending_file.set(None),
                        {crate::i18n::text("Remove", &[])}
                    }
                }
            }

            form {
                onsubmit: move |e| { e.prevent_default(); submit(); },
                // A minimum, not a height: lines past the first must push the row up, not spill over the messages.
                div {
                    class: "border border-[var(--border-strong)] rounded-xl bg-[var(--panel)] flex pl-2 pr-2.5 gap-2 focus-within:border-[var(--accent)] transition-colors",
                    // One line of the field is 32px like the buttons, so at 3rem every
                    // item is centred, and as it grows they stay level with its last line.
                    style: "min-height: 3rem; align-items: flex-end; padding-top: 7px; padding-bottom: 7px;",

                    div { class: "relative shrink-0",
                        button {
                            r#type: "button",
                            class: if show_attach() {
                                "w-8 h-8 flex items-center justify-center rounded-lg border border-[var(--accent)] bg-[var(--panel2)] text-[var(--accent)] transition-colors"
                            } else {
                                "w-8 h-8 shrink-0 flex items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--panel2)] text-[var(--text-muted)] hover:text-[var(--accent)] hover:border-[var(--accent)] transition-colors"
                            },
                            title: crate::i18n::text("Attach", &[]),
                            aria_expanded: show_attach(),
                            "data-dismiss": "{attach_dismiss}",
                            onclick: move |_| { show_stickers.set(false); show_gif.set(false); show_attach.toggle(); },
                            span { class: "block w-4 h-4", dangerous_inner_html: super::icons::PLUS }
                        }
                        if show_attach() {
                            div { style: "width: 9rem;", "data-dismiss": "{attach_dismiss}", class: "dxf-pop-in absolute bottom-full left-0 mb-2 p-1 bg-[var(--panel-solid)] border border-[var(--border)] rounded-md shadow-lg z-30 text-xs",
                                button {
                                    r#type: "button",
                                    class: "w-full flex items-center gap-2 px-2 h-8 rounded text-left text-[var(--text-muted)] hover:bg-white/[0.04] hover:text-[var(--text)] cursor-pointer",
                                    onclick: move |_| {
                                        show_attach.set(false);
                                        pick_image(upload_limit(&state.peek(), channel_id), pending_image, pending_file, attach_err, generation, loading_image);
                                    },
                                    span { class: "block w-4 h-4 shrink-0", dangerous_inner_html: super::icons::IMAGE }
                                    {crate::i18n::text("Image", &[])}
                                }
                                if file_guild.is_some() {
                                    button {
                                        r#type: "button",
                                        class: "w-full flex items-center gap-2 px-2 h-8 rounded text-left text-[var(--text-muted)] hover:bg-white/[0.04] hover:text-[var(--text)]",
                                        onclick: move |_| {
                                            show_attach.set(false);
                                            pick_file(upload_limit(&state.peek(), channel_id), pending_file, pending_image, attach_err, generation);
                                        },
                                        span { class: "block w-4 h-4 shrink-0", dangerous_inner_html: super::icons::PAPERCLIP }
                                        {crate::i18n::text("File", &[])}
                                    }
                                }
                                if let Some(super::polls::PollTarget(mut target)) = poll_target.filter(|_| !is_dm && state.read().server_polls) {
                                    button {
                                        r#type: "button",
                                        class: "w-full flex items-center gap-2 px-2 h-8 rounded text-left text-[var(--text-muted)] hover:bg-white/[0.04] hover:text-[var(--text)]",
                                        onclick: move |_| {
                                            show_attach.set(false);
                                            target.set(Some(channel_id));
                                        },
                                        span { class: "block w-4 h-4 shrink-0", dangerous_inner_html: super::icons::POLL }
                                        {crate::i18n::text("Poll", &[])}
                                    }
                                }
                            }
                        }
                    }

                    // `min-w-0`: the field's intrinsic width is not zero, so
                    // without it a narrow composer pushes Send off the row.
                    // Its children are the webview's (COMPOSER_JS); nothing
                    // here renders into it.
                    div {
                        id: "{composer_id}",
                        onmounted: move |event| mounted_editor.set(Some(event.data())),
                        class: "dxf-composer flex-1 min-w-0 text-[14px] text-[var(--text)]",
                        style: "padding-top: 5.5px; padding-bottom: 5.5px;",
                        contenteditable: "true",
                        "data-placeholder": crate::i18n::text("Message {0}", &[composer_label.clone()]),
                        role: "textbox",
                        aria_autocomplete: "list",
                        aria_controls: has_suggestions().then(|| format!("dxf-suggestions-{channel_id}")),
                        aria_activedescendant: has_suggestions().then(|| format!("dxf-suggestion-{channel_id}-{}", selected() % suggestions.len().max(1))),
                        aria_multiline: "true",
                        aria_label: crate::i18n::text("Message {0}", &[(composer_label).to_string()]),
                    }

                    if !cfg!(any(target_os = "android", target_os = "ios")) {
                        button {
                            r#type: "button",
                            class: if show_format() {
                                "w-8 h-8 shrink-0 flex items-center justify-center rounded-lg border border-[var(--accent)] bg-[var(--panel2)] text-[var(--accent)] transition-colors"
                            } else {
                                "w-8 h-8 shrink-0 flex items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--panel2)] text-[var(--text-muted)] hover:text-[var(--accent)] hover:border-[var(--accent)] transition-colors"
                            },
                            title: crate::i18n::text("Text formatting", &[]),
                            aria_label: crate::i18n::text("Text formatting", &[]),
                            aria_pressed: show_format(),
                            onmousedown: move |e| e.prevent_default(),
                            onclick: move |_| show_format.toggle(),
                            span { class: "block w-4 h-4", dangerous_inner_html: super::icons::TYPE }
                        }
                    }

                    button {
                        r#type: "button",
                        class: if show_emoji() {
                            "w-8 h-8 shrink-0 flex items-center justify-center rounded-lg border border-[var(--accent)] bg-[var(--panel2)] text-[var(--accent)] transition-colors"
                        } else {
                            "w-8 h-8 shrink-0 flex items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--panel2)] text-[var(--text-muted)] hover:text-[var(--accent)] hover:border-[var(--accent)] transition-colors"
                        },
                        title: crate::i18n::text("Emoji", &[]),
                        "data-dismiss": "{emoji_dismiss}",
                        // As with the suggestions: a button that takes focus takes the caret's place with it.
                        onmousedown: move |e| e.prevent_default(),
                        onclick: move |_| { show_stickers.set(false); show_gif.set(false); show_emoji.toggle(); },
                        span { class: "block w-4 h-4", dangerous_inner_html: super::icons::SMILE }
                    }

                    if crate::giphy::available() {
                        super::gif_picker::GifPicker {
                            open: show_gif,
                            on_open: move |_| { show_emoji.set(false); show_stickers.set(false); show_attach.set(false); },
                            on_pick: send_gif.clone(),
                        }
                    }

                    if !is_dm && state.read().server_chat_tools {
                        if let Some(guild_id) = state.read().channels.iter().find(|channel| channel.id == channel_id).map(|channel| channel.guild_id) {
                            super::chat_tools::StickerPicker {
                                channel_id,
                                guild_id,
                                open: show_stickers,
                                on_open: move |_| { show_emoji.set(false); show_gif.set(false); show_attach.set(false); },
                            }
                        }
                    }

                    // Enter already sends; the button is for the pointer, and a
                    // permanently greyed one is a control that never does anything.
                    // Neither button takes focus: that would blur the field and drop the soft keyboard.
                    if !draft().trim().is_empty() || pending_image().is_some() || pending_file().is_some() {
                        if cfg!(any(target_os = "android", target_os = "ios")) {
                            button {
                                class: "dxf-cta shrink-0 h-8 w-8 flex items-center justify-center rounded-lg transition-all",
                                r#type: "submit",
                                title: crate::i18n::text("Send", &[]),
                                aria_label: crate::i18n::text("Send", &[]),
                                onmousedown: move |e| e.prevent_default(),
                                span { class: "block w-4 h-4", dangerous_inner_html: super::icons::SEND }
                            }
                        } else {
                            button {
                                class: "dxf-cta shrink-0 h-8 text-xs font-semibold uppercase tracking-wider px-4 rounded-lg transition-all",
                                r#type: "submit",
                                onmousedown: move |e| e.prevent_default(),
                                {crate::i18n::text("Send", &[])}
                            }
                        }
                    }
                }
                // A phone has no keyboard shortcuts to show, and the row would cost a line of chat.
                if !cfg!(any(target_os = "android", target_os = "ios")) || file_request().is_some() {
                div {
                    class: "flex flex-wrap pt-1.5 px-1 font-mono text-[10px] text-[var(--text-dim)]",
                    style: "column-gap: 0.875rem; row-gap: 0.125rem;",
                    span { class: "dxf-desktop-hint", {crate::i18n::text("Enter send", &[])} }
                    span { class: "dxf-desktop-hint", {crate::i18n::text("Shift+Enter new line", &[])} }
                    span { class: "dxf-desktop-hint", {crate::i18n::text(":name for emoji", &[])} }
                    span {
                        class: "dxf-desktop-hint",
                        title: crate::i18n::text("Or type **bold**, *italic* and __underline__", &[]),
                        {crate::i18n::text("{0}B bold · {0}I italic · {0}U underline", &[shortcut.to_string()])}
                    }
                    if markdown && !cfg!(any(target_os = "android", target_os = "ios")) {
                        span {
                            class: "text-[var(--accent)]",
                            title: crate::i18n::text("Headings, lists, quotes, code and links render here", &[]),
                            {crate::i18n::text("Markdown on", &[])}
                        }
                    }
                    if file_request().is_some() {
                        span { class: "text-[var(--accent)]", {crate::i18n::text("Uploading file…", &[])} }
                    }
                }
                }
            }
        }
    }
}

#[cfg(test)]
mod composer_tests {
    use super::*;

    #[test]
    fn selecting_or_reselecting_a_dm_requests_focus_but_incoming_messages_do_not() {
        let mut state = crate::state::AppState::empty();
        let channel = Id::new_v4();
        state.dms.push(crate::state::DmInfo {
            channel_id: channel,
            other_pubkey: "peer".into(),
        });
        state.dm_mode = true;
        state.selected_channel = Some(channel);
        state.request_composer_focus(channel);
        let first = composer_focus_key(&state, channel);
        assert!(first.0);
        state.notify_tick += 1;
        state.dm_notify_tick += 1;
        assert_eq!(composer_focus_key(&state, channel), first);
        state.request_composer_focus(channel);
        assert_ne!(composer_focus_key(&state, channel), first);
        state.selected_channel = Some(Id::new_v4());
        assert!(!composer_focus_key(&state, channel).0);
    }

    #[test]
    fn opening_a_text_channel_requests_focus_only_outside_dm_mode() {
        let mut state = crate::state::AppState::empty();
        let channel = Id::new_v4();
        state.channels.push(crate::protocol::Channel {
            divider: Default::default(),
            id: channel,
            guild_id: Id::new_v4(),
            name: "general".into(),
            kind: crate::protocol::ChannelKind::Text,
            topic: None,
            read_only: false,
            slowmode_secs: 0,
            markdown: false,
            position: 0,
            access: None,
        });
        state.selected_channel = Some(channel);
        state.request_composer_focus(channel);
        assert!(composer_focus_key(&state, channel).0);
        state.dm_mode = true;
        assert!(!composer_focus_key(&state, channel).0);
    }

    fn custom(code: &str) -> GuildEmoji {
        GuildEmoji {
            id: uuid::Uuid::new_v4(),
            guild_id: uuid::Uuid::new_v4(),
            shortcode: code.into(),
            image: format!("{code}.png"),
            added_by: String::new(),
            created_ms: 0,
        }
    }

    #[test]
    fn recent_emoji_offer_only_what_this_conversation_can_send() {
        let urls = std::collections::HashMap::from([("lp.png".to_string(), "blob:lp".to_string())]);
        let (unicode, name) = EMOJIS[0];
        let recent = [
            ":lp:".to_string(),
            ":elsewhere:".to_string(),
            unicode.to_string(),
            "not an emoji".to_string(),
        ];
        let picks = recent_picks(&recent, &[custom("lp")], &urls);
        assert_eq!(
            picks,
            [
                (
                    ComposerPick::Custom {
                        code: "lp".into(),
                        url: "blob:lp".into()
                    },
                    ":lp:".to_string()
                ),
                (ComposerPick::Unicode(unicode), format!(":{name}:")),
            ]
        );
    }

    #[test]
    fn quick_reactions_are_the_latest_usable_then_the_defaults() {
        let url = |e: &GuildEmoji| format!("blob:{}", e.shortcode);
        let recent = [
            "🚀".to_string(),
            ":lp:".to_string(),
            ":elsewhere:".to_string(),
            QUICK_REACTIONS[1].to_string(),
        ];
        assert_eq!(
            quick_reactions(&recent, &[custom("lp")], url),
            [
                ("🚀".to_string(), String::new()),
                (":lp:".to_string(), "blob:lp".to_string()),
                (QUICK_REACTIONS[1].to_string(), String::new()),
                (QUICK_REACTIONS[0].to_string(), String::new()),
            ]
        );
        // A DM reacts in unicode only, so its pictures fall to the defaults.
        let dm = quick_reactions(&recent, &[], url);
        assert_eq!(dm.len(), 4);
        assert!(
            dm.iter()
                .all(|(e, image)| !e.starts_with(':') && image.is_empty())
        );
    }

    #[test]
    fn a_picker_search_ignores_colons_and_case() {
        assert!(emoji_matches("", "fire"));
        assert!(emoji_matches(" :Fi", "fire"));
        assert!(emoji_matches("ire:", "fire"));
        assert!(emoji_matches("lp", "LPcoin"));
        assert!(!emoji_matches("rocket", "fire"));
    }

    #[test]
    fn a_token_needs_two_name_characters_after_a_word_initial_colon() {
        assert_eq!(active_token("hi :lp"), Some("lp".into()));
        assert_eq!(active_token(":LP"), Some("lp".into()));
        assert_eq!(active_token("a :fire_"), Some("fire_".into()));
        assert_eq!(active_token("hi :l"), None, "one character is too eager");
        assert_eq!(active_token("http://x"), None, "no space before the colon");
        assert_eq!(active_token("at 10:30"), None);
        assert_eq!(
            active_token("done :tada: "),
            None,
            "a closed code is finished"
        );
        assert_eq!(active_token("x :a-b"), None);
    }

    #[test]
    fn the_emoji_table_is_whole_unique_and_grouped() {
        for (glyph, name) in [
            ("🍑", "peach"),
            ("🍆", "eggplant"),
            ("🦁", "lion"),
            ("👍", "thumbsup"),
            ("❤️", "heart"),
        ] {
            assert!(EMOJIS.contains(&(glyph, name)), "{glyph} {name}");
        }
        assert!(EMOJIS.len() > 1500);
        let names: std::collections::HashSet<_> = EMOJIS.iter().map(|(_, n)| n).collect();
        assert_eq!(names.len(), EMOJIS.len());
        assert_eq!(
            EMOJI_GROUPS.iter().map(|(_, r)| r.len()).sum::<usize>(),
            EMOJIS.len()
        );
        assert_eq!(EMOJI_GROUPS.len(), 9, "each group is one run");
    }

    #[test]
    fn suggestions_rank_this_guild_and_prefixes_first_and_stay_bounded() {
        let guild = vec![custom("fireball"), custom("campfire")];
        let urls =
            std::collections::HashMap::from([("fireball.png".to_string(), "data:x".to_string())]);
        let got = emoji_suggestions("fir", &guild, &urls);
        let names: Vec<&str> = got.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names[..2], ["fireball", "fire"]);
        assert_eq!(
            got.len(),
            MAX_SUGGESTIONS,
            "every built-in prefix ranks above a substring"
        );
        assert!(matches!(&got[0].pick, ComposerPick::Custom { url, .. } if url == "data:x"));
        assert!(matches!(got[1].pick, ComposerPick::Unicode("🔥")));
        let inside = emoji_suggestions("mpfi", &guild, &urls);
        assert!(
            matches!(&inside[..], [s] if s.name == "campfire" && matches!(&s.pick, ComposerPick::Custom { url, .. } if url.is_empty()))
        );
        assert!(emoji_suggestions("zzzz", &guild, &urls).is_empty());
        assert_eq!(emoji_suggestions("_", &guild, &urls).len(), MAX_SUGGESTIONS);
    }
}

#[cfg(test)]
mod reactor_tests {
    use super::*;

    #[test]
    fn a_phone_dims_what_a_wider_screen_marks_and_a_failure_always_shows() {
        use crate::nostr::delivery::Delivery;
        for (delivery, phone, expected) in [
            (None, false, (DeliveryMark::None, false)),
            (None, true, (DeliveryMark::None, false)),
            (Some(Delivery::Pending), false, (DeliveryMark::Clock, false)),
            (Some(Delivery::Pending), true, (DeliveryMark::None, true)),
            (
                Some(Delivery::Accepted),
                false,
                (DeliveryMark::Check, false),
            ),
            (Some(Delivery::Accepted), true, (DeliveryMark::None, false)),
            (Some(Delivery::Failed), false, (DeliveryMark::Failed, false)),
            (Some(Delivery::Failed), true, (DeliveryMark::Failed, false)),
        ] {
            assert_eq!(
                delivery_look(delivery, phone),
                expected,
                "{delivery:?} phone={phone}"
            );
        }
    }

    #[test]
    fn you_come_first_and_a_long_list_is_counted() {
        let state = crate::state::AppState::empty();
        let you = crate::i18n::text("You", &[]);
        let me = "a".repeat(64);
        let others: Vec<String> = (0..14).map(|i| format!("{i:0>64}")).collect();

        let two = vec![others[0].clone(), me.clone()];
        assert_eq!(
            reactors(&state, &two, Some(&me)),
            format!("{you}, {}", state.display_name(&others[0]))
        );

        let mut many = others.clone();
        many.push(me.clone());
        let shown: Vec<String> = std::iter::once(you.clone())
            .chain(others[..11].iter().map(|u| state.display_name(u)))
            .collect();
        assert_eq!(
            reactors(&state, &many, Some(&me)),
            crate::i18n::text("{0} and {1} others", &[shown.join(", "), "3".into()])
        );
        assert_eq!(
            reactors(&state, &others[..1], None),
            state.display_name(&others[0])
        );
    }
}

#[cfg(test)]
mod dm_window_tests {
    use super::*;

    #[test]
    fn a_dm_draws_its_newest_two_pages_and_reaches_back_only_when_asked() {
        assert_eq!(window_start(0, None, []), 0);
        assert_eq!(window_start(30, None, []), 0);
        assert_eq!(
            window_start(120, None, []),
            50,
            "pages 50..100 and 100..120"
        );
        assert_eq!(
            window_start(120, None, [10]),
            0,
            "the unread line stays drawn"
        );
        assert_eq!(
            window_start(220, Some(60), []),
            50,
            "revealed down to a page start"
        );
        assert_eq!(window_start(220, Some(0), []), 0);
        assert_eq!(
            window_start(220, Some(199), []),
            150,
            "never later than the newest two"
        );
    }
}
