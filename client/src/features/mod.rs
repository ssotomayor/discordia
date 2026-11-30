mod accent_palette;
pub mod account;
pub mod activities;
pub mod agents;
pub mod app_notices;
pub mod appearance;
mod bookmarks;
pub mod bot_commands;
pub mod camera;
pub mod channel_access;
pub mod channels;
pub mod chat;
mod chat_scroll;
mod chat_tools;
pub mod connect;
mod date_picker;
pub mod discord_import;
mod dismiss;
pub mod dm_call;
mod dm_images;
pub(crate) mod dm_menu;
mod dm_requests;
mod events;
mod gif_picker;
pub mod globe;
mod globe_geometry;
pub mod google_backup;
mod guild_hub;
pub mod guild_leveling;
pub mod guild_settings;
pub mod guilds;
pub mod home;
mod host_connections;
pub mod icons;
pub mod identity_setup;
mod image_attachment;
pub mod image_editor;
pub(crate) mod image_viewer;
pub mod integrations;
mod invite;
pub mod leveling;
pub mod markup;
#[cfg(any(
    target_os = "android",
    target_os = "macos",
    target_os = "windows",
    test
))]
mod media_supervision;
pub mod members;
mod mobile_workspace;
#[cfg(test)]
mod native_teardown;
mod polls;
pub mod profiles;
pub(crate) mod push;
pub mod roles;
mod screen_stats;
pub mod screenshare;
pub mod server_rail;
pub mod server_settings;
mod settings_audio;
pub mod settings_dialog;
mod settings_mic_status;
mod settings_microphone;
mod settings_mobile;
mod social_window;
pub mod soundboard;
pub mod sounds;
mod stream_layout;
mod stream_viewer;
pub mod tooltip;
pub mod topology;
#[cfg(test)]
mod ui_update_bench;
mod video_lifecycle;
pub mod voice;
mod voice_drag;
mod voice_invite;
pub(crate) use voice_invite::{is_expired_message, parse_voice_invite, strip_voice_invite};
pub mod voice_menu;
pub mod workspace;
pub(crate) mod workspace_layout;
