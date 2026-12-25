use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::json;
use wox_plugin::{
    Context, LogLevel, MatchStringsOption, PluginResult, QueryResult, QueryResultAction,
    QueryResultRestore, RefreshQueryParam, SetSettingOption, ShowToastMsgOption, WoxApi, WoxImage,
};

use super::{
    build_playing_status_tail, clamp_volume, set_sound_paused, set_sound_volume, start_sound,
    stop_sound, MoodistState, SoundSession, PLAY_ICON_SVG, SOUNDS,
};

pub(super) const MIN_MIX_TRACKS: usize = 2;
const MIXES_SETTING: &str = "sound_mixes";
const NAME_FIELD: &str = "name";
const MIX_ICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--wox-theme-icon-color)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m12 3 9 5-9 5-9-5zM3 12l9 5 9-5M3 16l9 5 9-5"/></svg>"#;
const RENAME_ICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--wox-theme-icon-color)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M13.5 6.5l4 4M4 20h4l10.5-10.5a2.83 2.83 0 1 0-4-4L4 16v4z"/></svg>"#;
const DELETE_ICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--wox-theme-icon-color)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/></svg>"#;

#[derive(PartialEq, Serialize, Deserialize)]
struct SoundMix {
    name: String,
    tracks: BTreeMap<String, i32>,
}

impl SoundMix {
    // Presets can use the same sounds at different volumes.
    fn is_playing(&self, playing: &HashMap<String, SoundSession>) -> bool {
        self.tracks.len() >= MIN_MIX_TRACKS
            && self.tracks.len() == playing.len()
            && self.tracks.iter().all(|(id, volume)| {
                playing
                    .get(id)
                    .is_some_and(|track| track.volume == clamp_volume(*volume))
            })
    }
}

fn load_mixes(ctx: &Context, api: &WoxApi) -> serde_json::Result<Vec<SoundMix>> {
    let value = api.get_setting(ctx, MIXES_SETTING);
    if value.is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(&value)
}

fn notify(ctx: &Context, api: &WoxApi, key: &str) {
    api.show_toast_msg(ctx, ShowToastMsgOption::new(api.get_translation(ctx, key)));
}

fn update_mixes(
    ctx: &Context,
    api: &WoxApi,
    success_key: &str,
    update: impl FnOnce(&mut Vec<SoundMix>) -> Result<(), &'static str>,
) {
    let result = (|| {
        let mut mixes = load_mixes(ctx, api).map_err(|_| "i18n:mix_save_failed")?;
        update(&mut mixes)?;
        let value = serde_json::to_string(&mixes).map_err(|_| "i18n:mix_save_failed")?;
        let saved = api.set_setting(ctx, SetSettingOption::new(MIXES_SETTING, value));
        if !saved.success {
            api.log(
                ctx,
                LogLevel::Error,
                format!("Failed to update Moodist mixes: {}", saved.err_msg),
            );
            return Err("i18n:mix_save_failed");
        }
        Ok(())
    })();
    match result {
        Ok(()) => {
            notify(ctx, api, success_key);
            api.refresh_query(
                ctx,
                RefreshQueryParam::default().preserve_selected_index(true),
            );
        }
        Err(key) => notify(ctx, api, key),
    }
}

fn validate_name(
    name: &str,
    mixes: &[SoundMix],
    except: Option<usize>,
) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("i18n:mix_name_required");
    }
    let name_key = name.to_lowercase();
    if mixes
        .iter()
        .enumerate()
        .any(|(index, mix)| Some(index) != except && mix.name.to_lowercase() == name_key)
    {
        return Err("i18n:mix_name_exists");
    }
    Ok(())
}

fn name_form(default_name: &str) -> Vec<serde_json::Value> {
    vec![json!({
        "Type": "textbox",
        "Value": {
            "Key": NAME_FIELD,
            "Label": "i18n:mix_name",
            "DefaultValue": default_name,
            "Validators": [{ "Type": "not_empty", "Value": {} }]
        }
    })]
}

pub(super) fn create_action(
    ctx: &Context,
    api: &WoxApi,
    state: &Arc<Mutex<MoodistState>>,
) -> QueryResultAction {
    let state = Arc::clone(state);
    api.form_action(
        ctx,
        "i18n:action_create_mix",
        move |cb_ctx, cb_api, form| {
            let name = form
                .values
                .get(NAME_FIELD)
                .map(|name| name.trim())
                .unwrap_or_default();
            update_mixes(cb_ctx, cb_api, "i18n:mix_saved", |mixes| {
                validate_name(name, mixes, None)?;
                let tracks: BTreeMap<_, _> = state
                    .lock()
                    .unwrap()
                    .playing()
                    .map(|(sound_id, track)| (sound_id.clone(), track.volume))
                    .collect();
                if tracks.len() < MIN_MIX_TRACKS {
                    return Err("i18n:mix_needs_two_sounds");
                }
                mixes.push(SoundMix {
                    name: name.to_string(),
                    tracks,
                });
                Ok(())
            });
        },
    )
    .with_form(name_form(""))
    .with_icon(WoxImage::svg(MIX_ICON_SVG))
    .with_prevent_hide(true)
}

fn saved_mix_index(mixes: &[SoundMix], original: &SoundMix) -> Result<usize, &'static str> {
    mixes
        .iter()
        .position(|mix| mix == original)
        .ok_or("i18n:mix_changed")
}

fn management_actions(ctx: &Context, api: &WoxApi, mix: Arc<SoundMix>) -> [QueryResultAction; 2] {
    let rename_form = name_form(&mix.name);
    let rename_mix = Arc::clone(&mix);
    let rename = api
        .form_action(
            ctx,
            "i18n:action_rename_mix",
            move |cb_ctx, cb_api, form| {
                let name = form
                    .values
                    .get(NAME_FIELD)
                    .map(|name| name.trim())
                    .unwrap_or_default();
                if name == rename_mix.name {
                    return;
                }
                update_mixes(cb_ctx, cb_api, "i18n:mix_renamed", |mixes| {
                    let index = saved_mix_index(mixes, &rename_mix)?;
                    validate_name(name, mixes, Some(index))?;
                    mixes[index].name = name.to_string();
                    Ok(())
                });
            },
        )
        .with_form(rename_form)
        .with_icon(WoxImage::svg(RENAME_ICON_SVG))
        .with_prevent_hide(true);

    let delete = api
        .action(ctx, "i18n:action_delete_mix", move |cb_ctx, cb_api, _| {
            update_mixes(cb_ctx, cb_api, "i18n:mix_deleted", |mixes| {
                let index = saved_mix_index(mixes, &mix)?;
                mixes.remove(index);
                Ok(())
            });
        })
        .with_icon(WoxImage::svg(DELETE_ICON_SVG))
        .with_prevent_hide(true);

    [rename, delete]
}

fn play_mix(
    ctx: &Context,
    api: &WoxApi,
    state: &Arc<Mutex<MoodistState>>,
    mix: &SoundMix,
) -> Result<(), String> {
    if mix.tracks.len() < MIN_MIX_TRACKS {
        return Err("A saved mix requires at least two sounds".to_string());
    }
    let targets: Vec<_> = mix
        .tracks
        .iter()
        .map(|(id, volume)| {
            let sound = SOUNDS
                .iter()
                .find(|sound| sound.id == id)
                .ok_or_else(|| format!("Sound {id} is no longer available"))?;
            Ok((sound, clamp_volume(*volume)))
        })
        .collect::<Result<_, String>>()?;

    let previous = state.lock().unwrap().sessions.clone();
    let mut started = Vec::new();
    let mut adjusted = Vec::new();
    // Prepare the requested tracks before stopping the sounds they replace.
    let prepared = (|| {
        for &(sound, volume) in &targets {
            if !previous.contains_key(sound.id) {
                let track = start_sound(ctx, api, state, sound, volume)?;
                started.push((sound.id, track));
            }
        }
        for &(sound, volume) in &targets {
            if let Some(track) = previous
                .get(sound.id)
                .filter(|track| track.volume != volume)
            {
                if !set_sound_volume(ctx, api, state, sound.id, &track.session_id, volume) {
                    return Err(format!("Could not restore the volume of {}", sound.id));
                }
                adjusted.push((sound.id, track));
            }
        }
        let paused = targets.iter().filter_map(|(sound, _)| {
            previous
                .get(sound.id)
                .filter(|track| track.paused)
                .map(|track| (sound.id, track))
        });
        set_mix_paused(ctx, api, state, paused, false)
    })();
    if prepared.is_err() {
        for (sound_id, track) in adjusted {
            set_sound_volume(ctx, api, state, sound_id, &track.session_id, track.volume);
        }
        for (sound_id, track) in started {
            stop_sound(ctx, api, state, sound_id, &track.session_id);
        }
        return prepared;
    }

    let mut stopped_all = true;
    for (sound_id, track) in &previous {
        if !mix.tracks.contains_key(sound_id) {
            stopped_all &= stop_sound(ctx, api, state, sound_id, &track.session_id);
        }
    }
    if !stopped_all {
        return Err("Could not stop one or more sounds outside the mix".to_string());
    }
    Ok(())
}

// Undo a partial pause or resume so a failed command doesn't leave half the mix audible.
fn set_mix_paused<'a>(
    ctx: &Context,
    api: &WoxApi,
    state: &Mutex<MoodistState>,
    tracks: impl Iterator<Item = (&'a str, &'a SoundSession)>,
    paused: bool,
) -> Result<(), String> {
    let mut changed = Vec::new();
    for (id, track) in tracks {
        if let Err(err) = set_sound_paused(ctx, api, state, id, track, paused) {
            for (id, track) in changed {
                if let Err(rollback_err) = set_sound_paused(ctx, api, state, id, track, !paused) {
                    api.log(ctx, LogLevel::Error, rollback_err);
                }
            }
            return Err(err);
        }
        changed.push((id, track));
    }
    Ok(())
}

fn build_mix_result(
    ctx: &Context,
    api: &WoxApi,
    mix: SoundMix,
    score: i64,
    playing: &HashMap<String, SoundSession>,
    state: &Arc<Mutex<MoodistState>>,
) -> QueryResult {
    let subtitle = mix
        .tracks
        .keys()
        .filter_map(|id| SOUNDS.iter().find(|sound| sound.id == id))
        .map(|sound| api.get_translation(ctx, sound.name_i18n))
        .collect::<Vec<_>>()
        .join(" · ");
    let is_playing = mix.is_playing(playing);
    let identity_key = format!("moodist:mix:{}", mix.name);
    let restore_data = HashMap::from([
        ("kind".to_string(), "mix".to_string()),
        ("name".to_string(), mix.name.clone()),
    ]);
    let title = if mix.name.starts_with("i18n:") {
        // Wox interprets this prefix as a translation key.
        format!("\u{200b}{}", mix.name)
    } else {
        mix.name.clone()
    };
    let mix = Arc::new(mix);
    let [rename_action, delete_action] = management_actions(ctx, api, Arc::clone(&mix));
    let play_state = Arc::clone(state);
    let play_action = api
        .action(ctx, "i18n:action_play_mix", move |cb_ctx, cb_api, _| {
            if let Err(err) = play_mix(cb_ctx, cb_api, &play_state, &mix) {
                cb_api.log(
                    cb_ctx,
                    LogLevel::Error,
                    format!("Failed to play Moodist mix: {err}"),
                );
                notify(cb_ctx, cb_api, "i18n:mix_play_failed");
            }
            cb_api.refresh_query(cb_ctx, RefreshQueryParam::default());
        })
        .with_icon(WoxImage::svg(PLAY_ICON_SVG))
        .with_default(true)
        .with_prevent_hide(true);
    let mut result = QueryResult::new(title)
        .with_subtitle(subtitle)
        .with_identity_key(identity_key)
        .with_restore(QueryResultRestore::new().with_data(restore_data))
        .with_icon(WoxImage::svg(MIX_ICON_SVG))
        .with_score(score)
        .with_actions(vec![play_action, rename_action, delete_action]);
    result.group = "i18n:group_mixes".to_string();
    result.group_score = 950;
    if is_playing {
        result.tails.push(build_playing_status_tail(ctx, api));
    }
    result
}

pub(super) fn restore_result(
    ctx: &Context,
    api: &WoxApi,
    name: &str,
    playing: &HashMap<String, SoundSession>,
    state: &Arc<Mutex<MoodistState>>,
) -> PluginResult<Option<QueryResult>> {
    let mixes = load_mixes(ctx, api).map_err(|err| format!("Failed to load Moodist mixes: {err}"))?;
    let Some(mix) = mixes.into_iter().find(|mix| mix.name == name) else {
        return Ok(None);
    };
    Ok(Some(build_mix_result(ctx, api, mix, 0, playing, state)))
}

pub(super) fn query_results(
    ctx: &Context,
    api: &WoxApi,
    search: &str,
    playing: &HashMap<String, SoundSession>,
    state: &Arc<Mutex<MoodistState>>,
) -> Vec<QueryResult> {
    let mut mixes = load_mixes(ctx, api).unwrap_or_default();
    if mixes.is_empty() {
        return Vec::new();
    }
    mixes.sort_by(|a, b| a.name.cmp(&b.name));
    let matched: Vec<_> = if search.is_empty() {
        mixes.into_iter().map(|mix| (mix, 0)).collect()
    } else {
        let candidates = mixes.iter().map(|mix| mix.name.clone()).collect();
        let result = api.match_strings(ctx, MatchStringsOption::new(search, candidates));
        mixes
            .into_iter()
            .zip(result.matches)
            .filter(|(_, matched)| matched.matched)
            .map(|(mix, matched)| (mix, matched.score))
            .collect()
    };

    matched
        .into_iter()
        .map(|(mix, score)| build_mix_result(ctx, api, mix, score, playing, state))
        .collect()
}

const WIDGET_ID: &str = "saved-mixes";

pub(super) fn snapshots(
    ctx: &Context,
    api: &WoxApi,
    option: wox_plugin::GetWidgetSnapshotsOption,
    playing: &HashMap<String, SoundSession>,
) -> PluginResult<wox_plugin::GetWidgetSnapshotsResult> {
    use wox_plugin::{
        WidgetAction, WidgetEmptyState, WidgetItem, WidgetSnapshot, WidgetTextSpan, WidgetTextTone,
    };
    let mut items = Vec::new();
    let mut actions = Vec::new();
    let mut mixes = load_mixes(ctx, api).map_err(|e| e.to_string())?;
    mixes.sort_by(|a, b| a.name.cmp(&b.name));
    let play = api.get_translation(ctx, "widget_play_mix");
    let pause = api.get_translation(ctx, "widget_pause_mix");
    for mix in mixes.into_iter().take(12) {
        let action = format!("play/{}", mix.name);
        let title = if mix.name.starts_with("i18n:") {
            format!("\u{200b}{}", mix.name)
        } else {
            mix.name.clone()
        };
        let is_playing = mix.is_playing(playing);
        let (label, toolbar, verb) = if is_playing {
            (&pause, "i18n:action_pause_mix", "Pause")
        } else {
            (&play, "i18n:action_play_mix", "Play")
        };
        let action_title = label.replace("{title}", &mix.name);
        let english_title = format!("{verb} {}", mix.name);
        items.push(WidgetItem {
            id: mix.name,
            title,
            accessories: is_playing.then(|| {
                vec![WidgetTextSpan {
                    icon: Some("relative:images/play.svg".into()),
                    text: "i18n:playing_status".into(),
                    tone: Some(WidgetTextTone::Positive),
                    ..Default::default()
                }]
            }),
            action_id: Some(action.clone()),
            ..Default::default()
        });
        actions.push(WidgetAction {
            id: action,
            title: action_title,
            toolbar_title: Some(toolbar.into()),
            search_aliases: Some(vec![english_title]),
            ..Default::default()
        });
    }
    let card = WidgetSnapshot {
        items: Some(items),
        actions: Some(actions),
        card_action_ids: Some(vec![]),
        empty_state: Some(WidgetEmptyState {
            title: "i18n:widget_empty".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    Ok(wox_plugin::GetWidgetSnapshotsResult {
        snapshots: option
            .instances
            .into_iter()
            .filter(|r| r.widget_id == WIDGET_ID)
            .map(|r| WidgetSnapshot {
                instance_id: r.instance_id,
                ..card.clone()
            })
            .collect(),
    })
}

pub(super) fn widget_action(
    plugin: &super::MoodistPlugin,
    ctx: &Context,
    api: &WoxApi,
    option: wox_plugin::RunWidgetActionOption,
) -> PluginResult<wox_plugin::RunWidgetActionResult> {
    let Some(name) = option.action_id.strip_prefix("play/") else {
        return Ok(Default::default());
    };
    if option.widget_id != WIDGET_ID {
        return Ok(Default::default());
    }
    let Some(mix) = load_mixes(ctx, api)
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|m| m.name == name)
    else {
        return Ok(Default::default());
    };
    // The visible snapshot may predate a query action or another double-click.
    let playing = plugin.state.lock().unwrap().playing_snapshot();
    if mix.is_playing(&playing) {
        let tracks = playing.iter().map(|(id, track)| (id.as_str(), track));
        set_mix_paused(ctx, api, &plugin.state, tracks, true)?;
    } else {
        play_mix(ctx, api, &plugin.state, &mix)?;
    }
    Ok(wox_plugin::RunWidgetActionResult { success: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_pauses_only_the_fully_playing_preset() {
        let mix = SoundMix {
            name: "Rain".into(),
            tracks: BTreeMap::from([("frog".into(), 40), ("heavy-rain".into(), 80)]),
        };
        let mut state = MoodistState::default();
        for (id, volume) in &mix.tracks {
            state.sessions.insert(
                id.clone(),
                SoundSession {
                    session_id: id.clone(),
                    volume: *volume,
                    paused: false,
                },
            );
        }
        assert!(mix.is_playing(&state.playing_snapshot()));
        state.sessions.get_mut("frog").unwrap().paused = true;
        assert!(!mix.is_playing(&state.playing_snapshot()));
        let frog = state.sessions.get_mut("frog").unwrap();
        frog.paused = false;
        frog.volume = 60;
        assert!(!mix.is_playing(&state.playing_snapshot()));
    }
}
