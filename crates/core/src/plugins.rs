use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SidebarItemContribution {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub section: String,
    pub shortcut_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewContribution {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsSectionContribution {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextMenuActionContribution {
    pub id: String,
    pub label: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NowPlayingBadgeContribution {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PluginContributions {
    pub sidebar_items: Vec<SidebarItemContribution>,
    pub views: Vec<ViewContribution>,
    pub settings_sections: Vec<SettingsSectionContribution>,
    pub context_menu_actions: Vec<ContextMenuActionContribution>,
    pub now_playing_badges: Vec<NowPlayingBadgeContribution>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginDescriptor {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub builtin: bool,
    pub enabled: bool,
    pub default_allowed_hosts: Vec<String>,
    pub contributions: PluginContributions,
}

pub const ONLINE_RADIO_PLUGIN_ID: &str = "online-radio";
pub const GOOGLE_DRIVE_PLUGIN_ID: &str = "google-drive";

pub fn default_plugin_allowlists() -> HashMap<String, Vec<String>> {
    let mut map = HashMap::new();
    map.insert(
        ONLINE_RADIO_PLUGIN_ID.to_string(),
        vec![
            "all.api.radio-browser.info".to_string(),
            "*.api.radio-browser.info".to_string(),
            "*".to_string(),
        ],
    );
    map.insert(
        GOOGLE_DRIVE_PLUGIN_ID.to_string(),
        vec![
            "www.googleapis.com".to_string(),
            "oauth2.googleapis.com".to_string(),
        ],
    );
    map
}

/// Returns built-in plugin descriptors. All optional plugins default to `enabled: false`.
pub fn builtin_plugins(enabled_map: &HashMap<String, bool>) -> Vec<PluginDescriptor> {
    vec![PluginDescriptor {
        id: ONLINE_RADIO_PLUGIN_ID.to_string(),
        name: "Online Radio".to_string(),
        version: "1.3.0".to_string(),
        author: "tonedeaf".to_string(),
        description: "Browse and stream live internet radio stations via Radio-Browser.info with live ICY metadata, favourites, and isolated history.".to_string(),
        builtin: true,
        enabled: *enabled_map.get(ONLINE_RADIO_PLUGIN_ID).unwrap_or(&false),
        default_allowed_hosts: vec![
            "all.api.radio-browser.info".to_string(),
            "*.api.radio-browser.info".to_string(),
            "*".to_string(),
        ],
        contributions: PluginContributions {
            sidebar_items: vec![SidebarItemContribution {
                id: "radio-nav".to_string(),
                label: "Radio".to_string(),
                icon: "radio".to_string(),
                section: "radio".to_string(),
                shortcut_hint: Some("7".to_string()),
            }],
            views: vec![ViewContribution {
                id: "radio".to_string(),
                title: "Online Radio".to_string(),
            }],
            settings_sections: vec![],
            context_menu_actions: vec![],
            now_playing_badges: vec![NowPlayingBadgeContribution {
                id: "radio-live-badge".to_string(),
                label: "LIVE".to_string(),
            }],
        },
    },
    PluginDescriptor {
        id: GOOGLE_DRIVE_PLUGIN_ID.to_string(),
        name: "Google Drive Cloud Library".to_string(),
        version: "1.4.0".to_string(),
        author: "tonedeaf".to_string(),
        description: "Connect your personal Google Drive (read-only) to index, stream, and cache lossless music alongside local folders with zero external server.".to_string(),
        builtin: true,
        enabled: *enabled_map.get(GOOGLE_DRIVE_PLUGIN_ID).unwrap_or(&false),
        default_allowed_hosts: vec![
            "www.googleapis.com".to_string(),
            "oauth2.googleapis.com".to_string(),
        ],
        contributions: PluginContributions {
            sidebar_items: vec![SidebarItemContribution {
                id: "gdrive-nav".to_string(),
                label: "Google Drive".to_string(),
                icon: "cloud".to_string(),
                section: "gdrive".to_string(),
                shortcut_hint: Some("8".to_string()),
            }],
            views: vec![ViewContribution {
                id: "gdrive".to_string(),
                title: "Google Drive".to_string(),
            }],
            settings_sections: vec![SettingsSectionContribution {
                id: "gdrive".to_string(),
                label: "Google Drive".to_string(),
            }],
            context_menu_actions: vec![],
            now_playing_badges: vec![],
        },
    }]
}
