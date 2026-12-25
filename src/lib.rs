use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use wox_plugin::{
    export_wox_plugin, AudioControlAction, Context, ControlAudioOption, InitParams, LogLevel,
    MatchStringsOption, PlayAudioOption, PluginResult, Query, QueryResponse, QueryResult,
    QueryResultAction, QueryResultRestore, QueryResultTail, ReadCacheOption, RefreshQueryParam,
    RestoreQueryResultRequest, ShowToastMsgOption, UpdatableResult, WoxApi, WoxImage, WoxPlugin,
    WriteCacheOption,
};

mod mixes;

const PLAY_ICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--wox-theme-icon-color)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M8 5v14l11-7z"/></svg>"#;
const STOP_ICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--wox-theme-icon-color)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="5" width="14" height="14" rx="2"/></svg>"#;
const STOP_ALL_ICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--wox-theme-icon-color)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="8" y="4" width="12" height="12" rx="2"/><path d="M4 8v10a2 2 0 0 0 2 2h10"/></svg>"#;
const VOL_UP_ICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--wox-theme-icon-color)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9h4l5-4v14l-5-4H4z"/><path d="M16 8.5a5 5 0 0 1 0 7M19 10v4M17 12h4"/></svg>"#;
const VOL_DOWN_ICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--wox-theme-icon-color)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9h4l5-4v14l-5-4H4z"/><path d="M16 12h5"/></svg>"#;

const CACHE_KEY_PLAY_COUNTS: &str = "play_counts";
const DEFAULT_VOLUME: i32 = 100;
const VOLUME_STEP: i32 = 20;
const MIN_VOLUME: i32 = 10;
const MAX_VOLUME: i32 = 100;

#[derive(Debug, Clone, Copy)]
pub struct SoundDef {
    pub id: &'static str,
    pub name: &'static str,
    pub name_i18n: &'static str,
    pub group: &'static str,
    pub group_i18n: &'static str,
    pub path: &'static str,
    pub icon_path: &'static str,
}

macro_rules! sound {
    ($group:expr, $id:expr, $key:expr, $name:expr, $ext:expr) => {
        SoundDef {
            id: $id,
            name: $name,
            name_i18n: concat!("i18n:sound_", $key),
            group: $group,
            group_i18n: concat!("i18n:group_", $group),
            path: concat!("sounds/", $group, "/", $id, ".", $ext),
            icon_path: concat!("images/sounds/", $group, "/", $id, ".svg"),
        }
    };
}

pub const SOUNDS: &[SoundDef] = &[
    // animals (11)
    sound!("animals", "birds", "birds", "Birds", "mp3"),
    sound!("animals", "cat-purring", "cat_purring", "Cat Purring", "mp3"),
    sound!("animals", "crickets", "crickets", "Crickets", "mp3"),
    sound!("animals", "crows", "crows", "Crows", "mp3"),
    sound!("animals", "dog-barking", "dog_barking", "Dog Barking", "mp3"),
    sound!("animals", "frog", "frog", "Frog", "mp3"),
    sound!("animals", "horse-galopp", "horse_galopp", "Horse Galopp", "mp3"),
    sound!("animals", "owl", "owl", "Owl", "mp3"),
    sound!("animals", "seagulls", "seagulls", "Seagulls", "mp3"),
    sound!("animals", "whale", "whale", "Whale", "mp3"),
    sound!("animals", "wolf", "wolf", "Wolf", "mp3"),
    // binaural (5)
    sound!("binaural", "binaural-alpha", "binaural_alpha", "Binaural Alpha", "wav"),
    sound!("binaural", "binaural-beta", "binaural_beta", "Binaural Beta", "wav"),
    sound!("binaural", "binaural-delta", "binaural_delta", "Binaural Delta", "wav"),
    sound!("binaural", "binaural-gamma", "binaural_gamma", "Binaural Gamma", "wav"),
    sound!("binaural", "binaural-theta", "binaural_theta", "Binaural Theta", "wav"),
    // nature (10)
    sound!("nature", "campfire", "campfire", "Campfire", "mp3"),
    sound!("nature", "droplets", "droplets", "Droplets", "mp3"),
    sound!("nature", "howling-wind", "howling_wind", "Howling Wind", "mp3"),
    sound!("nature", "river", "river", "River", "mp3"),
    sound!("nature", "walk-in-snow", "walk_in_snow", "Walk in Snow", "mp3"),
    sound!("nature", "walk-on-leaves", "walk_on_leaves", "Walk on Leaves", "mp3"),
    sound!("nature", "waterfall", "waterfall", "Waterfall", "mp3"),
    sound!("nature", "waves", "waves", "Waves", "mp3"),
    sound!("nature", "wind", "wind", "Wind", "mp3"),
    sound!("nature", "wind-in-trees", "wind_in_trees", "Wind in Trees", "mp3"),
    // noise (3)
    sound!("noise", "brown-noise", "brown_noise", "Brown Noise", "wav"),
    sound!("noise", "pink-noise", "pink_noise", "Pink Noise", "wav"),
    sound!("noise", "white-noise", "white_noise", "White Noise", "wav"),
    // places (13)
    sound!("places", "airport", "airport", "Airport", "mp3"),
    sound!("places", "cafe", "cafe", "Cafe", "mp3"),
    sound!("places", "carousel", "carousel", "Carousel", "mp3"),
    sound!("places", "church", "church", "Church", "mp3"),
    sound!("places", "construction-site", "construction_site", "Construction Site", "mp3"),
    sound!("places", "crowded-bar", "crowded_bar", "Crowded Bar", "mp3"),
    sound!("places", "laboratory", "laboratory", "Laboratory", "mp3"),
    sound!("places", "night-village", "night_village", "Night Village", "mp3"),
    sound!("places", "office", "office", "Office", "mp3"),
    sound!("places", "subway-station", "subway_station", "Subway Station", "mp3"),
    sound!("places", "supermarket", "supermarket", "Supermarket", "mp3"),
    sound!("places", "temple", "temple", "Temple", "mp3"),
    sound!("places", "underwater", "underwater", "Underwater", "mp3"),
    // rain (7)
    sound!("rain", "heavy-rain", "heavy_rain", "Heavy Rain", "mp3"),
    sound!("rain", "light-rain", "light_rain", "Light Rain", "mp3"),
    sound!("rain", "rain-on-leaves", "rain_on_leaves", "Rain on Leaves", "mp3"),
    sound!("rain", "rain-on-tent", "rain_on_tent", "Rain on Tent", "mp3"),
    sound!("rain", "rain-on-umbrella", "rain_on_umbrella", "Rain on Umbrella", "mp3"),
    sound!("rain", "rain-on-window", "rain_on_window", "Rain on Window", "mp3"),
    sound!("rain", "thunder", "thunder", "Thunder", "mp3"),
    // things (13)
    sound!("things", "boiling-water", "boiling_water", "Boiling Water", "mp3"),
    sound!("things", "bubbles", "bubbles", "Bubbles", "mp3"),
    sound!("things", "ceiling-fan", "ceiling_fan", "Ceiling Fan", "mp3"),
    sound!("things", "clock", "clock", "Clock", "mp3"),
    sound!("things", "dryer", "dryer", "Dryer", "mp3"),
    sound!("things", "keyboard", "keyboard", "Keyboard", "mp3"),
    sound!("things", "morse-code", "morse_code", "Morse Code", "mp3"),
    sound!("things", "paper", "paper", "Paper", "mp3"),
    sound!("things", "singing-bowl", "singing_bowl", "Singing Bowl", "mp3"),
    sound!("things", "slide-projector", "slide_projector", "Slide Projector", "mp3"),
    sound!("things", "tuning-radio", "tuning_radio", "Tuning Radio", "mp3"),
    sound!("things", "typewriter", "typewriter", "Typewriter", "mp3"),
    sound!("things", "wind-chimes", "wind_chimes", "Wind Chimes", "mp3"),
    // transport (6)
    sound!("transport", "airplane", "airplane", "Airplane", "mp3"),
    sound!("transport", "inside-a-train", "inside_a_train", "Inside a Train", "mp3"),
    sound!("transport", "rowing-boat", "rowing_boat", "Rowing Boat", "mp3"),
    sound!("transport", "sailboat", "sailboat", "Sailboat", "mp3"),
    sound!("transport", "submarine", "submarine", "Submarine", "mp3"),
    sound!("transport", "train", "train", "Train", "mp3"),
    // urban (7)
    sound!("urban", "ambulance-siren", "ambulance_siren", "Ambulance Siren", "mp3"),
    sound!("urban", "busy-street", "busy_street", "Busy Street", "mp3"),
    sound!("urban", "crowd", "crowd", "Crowd", "mp3"),
    sound!("urban", "fireworks", "fireworks", "Fireworks", "mp3"),
    sound!("urban", "highway", "highway", "Highway", "mp3"),
    sound!("urban", "road", "road", "Road", "mp3"),
    sound!("urban", "traffic", "traffic", "Traffic", "mp3"),
];

#[derive(Debug, Clone)]
struct SoundSession {
    session_id: String,
    volume: i32,
    paused: bool,
}

#[derive(Debug, Default)]
struct MoodistState {
    sessions: HashMap<String, SoundSession>,
    play_counts: HashMap<String, u64>,
}

impl MoodistState {
    fn playing(&self) -> impl Iterator<Item = (&String, &SoundSession)> {
        self.sessions.iter().filter(|(_, track)| !track.paused)
    }

    fn playing_snapshot(&self) -> HashMap<String, SoundSession> {
        self.playing()
            .map(|(id, track)| (id.clone(), track.clone()))
            .collect()
    }
}

#[derive(Default)]
pub struct MoodistPlugin {
    state: Arc<Mutex<MoodistState>>,
}

fn clamp_volume(v: i32) -> i32 {
    v.clamp(MIN_VOLUME, MAX_VOLUME)
}

fn forget_session(state: &Mutex<MoodistState>, sound_id: &str, session_id: &str) {
    let mut guard = state.lock().unwrap();
    if guard
        .sessions
        .get(sound_id)
        .is_some_and(|track| track.session_id == session_id)
    {
        guard.sessions.remove(sound_id);
    }
}

fn start_sound(
    ctx: &Context,
    api: &WoxApi,
    state: &Arc<Mutex<MoodistState>>,
    sound: &SoundDef,
    volume: i32,
) -> Result<SoundSession, String> {
    let sound_id = sound.id;
    let event_state = Arc::clone(state);
    let res = api.play_audio(
        ctx,
        PlayAudioOption::ambient_path(sound.path)
            .with_loop(true)
            .volume(volume),
        Some(Box::new(move |_, _, event| {
            if event.event_type.is_terminal() {
                forget_session(&event_state, sound_id, &event.session_id);
            }
        })),
    );
    if !res.success {
        return Err(res.err_msg);
    }
    let track = SoundSession {
        session_id: res.session_id,
        volume,
        paused: false,
    };
    state
        .lock()
        .unwrap()
        .sessions
        .insert(sound_id.to_string(), track.clone());
    Ok(track)
}

fn stop_sound(
    ctx: &Context,
    api: &WoxApi,
    state: &Mutex<MoodistState>,
    sound_id: &str,
    session_id: &str,
) -> bool {
    let res = api.control_audio(
        ctx,
        ControlAudioOption::new(session_id, AudioControlAction::Stop),
    );
    if res.success {
        forget_session(state, sound_id, session_id);
    }
    res.success
}

// Update the matching session only after the audio backend accepts the command.
fn set_sound_paused(
    ctx: &Context,
    api: &WoxApi,
    state: &Mutex<MoodistState>,
    sound_id: &str,
    track: &SoundSession,
    paused: bool,
) -> Result<(), String> {
    let action = if paused {
        AudioControlAction::Pause
    } else {
        AudioControlAction::Resume
    };
    let result = api.control_audio(ctx, ControlAudioOption::new(&track.session_id, action));
    if !result.success {
        return Err(format!(
            "Could not {action:?} {sound_id}: {}",
            result.err_msg
        ));
    }
    if let Some(current) = state
        .lock()
        .unwrap()
        .sessions
        .get_mut(sound_id)
        .filter(|current| current.session_id == track.session_id)
    {
        current.paused = paused;
    }
    Ok(())
}

fn set_sound_volume(
    ctx: &Context,
    api: &WoxApi,
    state: &Mutex<MoodistState>,
    sound_id: &str,
    session_id: &str,
    volume: i32,
) -> bool {
    let res = api.control_audio(ctx, ControlAudioOption::set_volume(session_id, volume));
    if res.success {
        let mut guard = state.lock().unwrap();
        if let Some(track) = guard
            .sessions
            .get_mut(sound_id)
            .filter(|track| track.session_id == session_id)
        {
            track.volume = volume;
        }
    }
    res.success
}

fn stop_all_sessions(ctx: &Context, api: &WoxApi, state: &Mutex<MoodistState>) {
    let sessions = state.lock().unwrap().sessions.clone();
    for (sound_id, track) in sessions {
        stop_sound(ctx, api, state, &sound_id, &track.session_id);
    }
}

fn persist_play_counts(ctx: &Context, api: &WoxApi, counts: &HashMap<String, u64>) {
    if let Ok(encoded) = serde_json::to_string(counts) {
        let _ = api.write_cache(ctx, WriteCacheOption::new(CACHE_KEY_PLAY_COUNTS, encoded));
    }
}

fn load_play_counts(ctx: &Context, api: &WoxApi) -> HashMap<String, u64> {
    let cached = api.read_cache(ctx, ReadCacheOption::new(CACHE_KEY_PLAY_COUNTS));
    if cached.success && cached.found {
        if let Ok(map) = serde_json::from_str::<HashMap<String, u64>>(&cached.data) {
            return map;
        }
    }
    let legacy = api.get_setting(ctx, "playingCount");
    if !legacy.trim().is_empty() {
        if let Ok(map) = serde_json::from_str::<HashMap<String, u64>>(&legacy) {
            return map;
        }
    }
    HashMap::new()
}

fn sort_indices(
    indices: &mut [(usize, i64)],
    playing: &HashMap<String, SoundSession>,
    play_counts: &HashMap<String, u64>,
    has_search: bool,
) {
    indices.sort_by(|&(ia, score_a), &(ib, score_b)| {
        let sa = &SOUNDS[ia];
        let sb = &SOUNDS[ib];
        let play_a = playing.contains_key(sa.id);
        let play_b = playing.contains_key(sb.id);
        play_b
            .cmp(&play_a)
            .then_with(|| {
                if has_search {
                    score_b.cmp(&score_a)
                } else {
                    let cnt_a = play_counts.get(sa.id).copied().unwrap_or(0);
                    let cnt_b = play_counts.get(sb.id).copied().unwrap_or(0);
                    cnt_b.cmp(&cnt_a)
                }
            })
            .then_with(|| sa.name.cmp(sb.name))
    });
}

fn group_score_for(group: &str) -> i64 {
    match group {
        "rain" => 900,
        "nature" => 800,
        "places" => 700,
        "noise" => 600,
        "binaural" => 500,
        "animals" => 400,
        "things" => 300,
        "transport" => 200,
        "urban" => 100,
        _ => 50,
    }
}

fn build_playing_status_tail(ctx: &Context, api: &WoxApi) -> QueryResultTail {
    let mut status_tail = QueryResultTail::text(api.get_translation(ctx, "i18n:playing_status"));
    status_tail.text_category = "success".to_string();
    status_tail
}

fn build_playing_tails(ctx: &Context, api: &WoxApi, volume: i32) -> Vec<QueryResultTail> {
    let vol_template = api.get_translation(ctx, "i18n:volume_tag");
    let vol_text = if vol_template.contains("%d") {
        vol_template.replacen("%d", &volume.to_string(), 1)
    } else {
        format!("{vol_template} {volume}%")
    };
    let vol_tail = QueryResultTail::text(vol_text);

    vec![build_playing_status_tail(ctx, api), vol_tail]
}

fn build_sound_actions(
    ctx: &Context,
    api: &WoxApi,
    sound: &'static SoundDef,
    track: Option<&SoundSession>,
    playing_count: usize,
    state: &Arc<Mutex<MoodistState>>,
) -> Vec<QueryResultAction> {
    let mut actions = Vec::new();

    if let Some(active) = track {
        let state_for_stop = Arc::clone(state);
        let session_id = active.session_id.clone();
        let stop_action = api.action(ctx, "i18n:action_stop", move |cb_ctx, cb_api, _| {
            cb_api.log(cb_ctx, LogLevel::Info, format!("Stopping {}", sound.name));
            stop_sound(cb_ctx, cb_api, &state_for_stop, sound.id, &session_id);
            cb_api.refresh_query(cb_ctx, RefreshQueryParam::default());
        });
        actions.push(
            stop_action
                .with_default(true)
                .with_prevent_hide(true)
                .with_icon(WoxImage::svg(STOP_ICON_SVG)),
        );

        for (step, name, icon) in [
            (VOLUME_STEP, "i18n:action_volume_up", VOL_UP_ICON_SVG),
            (-VOLUME_STEP, "i18n:action_volume_down", VOL_DOWN_ICON_SVG),
        ] {
            let next_volume = clamp_volume(active.volume + step);
            if next_volume == active.volume {
                continue;
            }

            let volume_state = Arc::clone(state);
            let session_id = active.session_id.clone();
            let action = api.action(ctx, name, move |cb_ctx, cb_api, act_ctx| {
                if !set_sound_volume(
                    cb_ctx,
                    cb_api,
                    &volume_state,
                    sound.id,
                    &session_id,
                    next_volume,
                ) {
                    return;
                }
                let (updated_track, playing_count) = {
                    let guard = volume_state.lock().unwrap();
                    (
                        guard
                            .sessions
                            .get(sound.id)
                            .filter(|track| !track.paused)
                            .cloned(),
                        guard.playing().count(),
                    )
                };
                if let Some(track) = updated_track {
                    let tails = build_playing_tails(cb_ctx, cb_api, track.volume);
                    let new_actions = build_sound_actions(
                        cb_ctx,
                        cb_api,
                        sound,
                        Some(&track),
                        playing_count,
                        &volume_state,
                    );
                    cb_api.update_result(
                        cb_ctx,
                        UpdatableResult::new(act_ctx.result_id)
                            .with_tails(tails)
                            .with_actions(new_actions),
                    );
                }
            });
            actions.push(
                action
                    .with_prevent_hide(true)
                    .with_icon(WoxImage::svg(icon)),
            );
        }

        if playing_count >= mixes::MIN_MIX_TRACKS {
            actions.push(mixes::create_action(ctx, api, state));
        }
    } else {
        let state_for_play = Arc::clone(state);
        let play_action = api.action(ctx, "i18n:action_play", move |cb_ctx, cb_api, _| {
            let existing = state_for_play
                .lock()
                .unwrap()
                .sessions
                .get(sound.id)
                .cloned();
            let result = match existing {
                Some(track) if track.paused => {
                    set_sound_paused(cb_ctx, cb_api, &state_for_play, sound.id, &track, false)
                }
                Some(_) => return,
                None => {
                    cb_api.log(cb_ctx, LogLevel::Info, format!("Playing {}", sound.name));
                    start_sound(cb_ctx, cb_api, &state_for_play, sound, DEFAULT_VOLUME).map(|_| ())
                }
            };
            if let Err(err) = result {
                if !err.is_empty() {
                    cb_api.show_toast_msg(cb_ctx, ShowToastMsgOption::new(err));
                }
                return;
            }
            let counts_snapshot = {
                let mut guard = state_for_play.lock().unwrap();
                *guard.play_counts.entry(sound.id.to_string()).or_insert(0) += 1;
                guard.play_counts.clone()
            };
            persist_play_counts(cb_ctx, cb_api, &counts_snapshot);
            cb_api.refresh_query(cb_ctx, RefreshQueryParam::default());
        });
        actions.push(
            play_action
                .with_default(true)
                .with_prevent_hide(true)
                .with_icon(WoxImage::svg(PLAY_ICON_SVG)),
        );
    }

    if playing_count > 0 {
        let state_for_stop_all = Arc::clone(state);
        let stop_all_action = api.action(ctx, "i18n:action_stop_all", move |cb_ctx, cb_api, _| {
            stop_all_sessions(cb_ctx, cb_api, &state_for_stop_all);
            cb_api.refresh_query(cb_ctx, RefreshQueryParam::default());
        });
        actions.push(
            stop_all_action
                .with_prevent_hide(true)
                .with_icon(WoxImage::svg(STOP_ALL_ICON_SVG)),
        );
    }

    actions
}

fn build_sound_result(
    ctx: &Context,
    api: &WoxApi,
    sound: &'static SoundDef,
    idx: usize,
    match_score: i64,
    has_search: bool,
    track: Option<&SoundSession>,
    play_count: u64,
    playing_count: usize,
    state: &Arc<Mutex<MoodistState>>,
) -> QueryResult {
    let actions = build_sound_actions(ctx, api, sound, track, playing_count, state);

    let (subtitle, tails, group, group_score, score) = if let Some(active) = track {
        (
            sound.group_i18n,
            build_playing_tails(ctx, api, active.volume),
            "i18n:group_playing",
            1000,
            10_000 + play_count as i64,
        )
    } else {
        let row_score = if has_search {
            match_score
        } else {
            (play_count as i64) * 100 + (SOUNDS.len() - idx) as i64
        };
        (
            "",
            Vec::new(),
            sound.group_i18n,
            group_score_for(sound.group),
            row_score,
        )
    };

    let mut result = QueryResult::new(sound.name_i18n)
        .with_subtitle(subtitle)
        .with_icon(WoxImage::relative_path(sound.icon_path))
        .with_identity_key(format!("moodist:{}", sound.id))
        .with_restore(QueryResultRestore::new().with_data(HashMap::from([
            ("kind".to_string(), "sound".to_string()),
            ("id".to_string(), sound.id.to_string()),
        ])))
        .with_score(score)
        .with_tails(tails)
        .with_actions(actions);
    result.group = group.to_string();
    result.group_score = group_score;
    result
}

fn build_stop_all_result(
    ctx: &Context,
    api: &WoxApi,
    state: &Arc<Mutex<MoodistState>>,
) -> QueryResult {
    let active_count = state.lock().unwrap().playing().count();
    let subtitle = if active_count > 0 {
        api.get_translation(ctx, "i18n:stop_all_subtitle")
            .replacen("%d", &active_count.to_string(), 1)
    } else {
        api.get_translation(ctx, "i18n:stop_all_empty_subtitle")
    };
    let state_clone = Arc::clone(state);
    let mut action = api.action(ctx, "i18n:action_stop_all", move |cb_ctx, cb_api, _| {
        stop_all_sessions(cb_ctx, cb_api, &state_clone);
        cb_api.refresh_query(cb_ctx, RefreshQueryParam::default());
    });
    action.is_default = true;
    action.prevent_hide_after_action = true;
    action.icon = WoxImage::svg(STOP_ALL_ICON_SVG);

    QueryResult::new("i18n:stop_all_title")
        .with_subtitle(subtitle)
        .with_icon(WoxImage::relative_path("images/app.svg"))
        .with_identity_key("moodist:command:stop")
        .with_restore(
            QueryResultRestore::new()
                .with_data(HashMap::from([("kind".to_string(), "stop".to_string())]))
                .with_exclude_from_homepage(true),
        )
        .with_actions(vec![action])
}

impl WoxPlugin for MoodistPlugin {
    fn get_widget_snapshots(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        option: wox_plugin::GetWidgetSnapshotsOption,
    ) -> PluginResult<wox_plugin::GetWidgetSnapshotsResult> {
        let playing = self.state.lock().unwrap().playing_snapshot();
        mixes::snapshots(ctx, api, option, &playing)
    }

    fn run_widget_action(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        option: wox_plugin::RunWidgetActionOption,
    ) -> PluginResult<wox_plugin::RunWidgetActionResult> {
        mixes::widget_action(self, ctx, api, option)
    }

    fn init(&mut self, ctx: &Context, api: &WoxApi, _params: InitParams) -> PluginResult<()> {
        let counts = load_play_counts(ctx, api);
        self.state.lock().unwrap().play_counts = counts;

        let state_for_unload = Arc::clone(&self.state);
        api.on_unload(ctx, move |cb_ctx, cb_api| {
            stop_all_sessions(cb_ctx, cb_api, &state_for_unload);
        });

        api.log(
            ctx,
            LogLevel::Info,
            format!("Loaded {} Moodist ambient sounds", SOUNDS.len()),
        );
        Ok(())
    }

    fn query(&mut self, ctx: &Context, api: &WoxApi, query: Query) -> PluginResult<QueryResponse> {
        if query.command == "stop" {
            return Ok(QueryResponse::from_results(vec![build_stop_all_result(
                ctx,
                api,
                &self.state,
            )]));
        }

        let search = query.search.trim();
        let has_search = !search.is_empty();
        let mut matched_indices: Vec<(usize, i64)> = if !has_search {
            (0..SOUNDS.len()).map(|i| (i, 0)).collect()
        } else {
            let mut group_labels: HashMap<&'static str, String> = HashMap::new();
            for s in SOUNDS {
                group_labels
                    .entry(s.group_i18n)
                    .or_insert_with(|| api.get_translation(ctx, s.group_i18n));
            }
            let candidates: Vec<String> = SOUNDS
                .iter()
                .map(|s| {
                    let tr_name = api.get_translation(ctx, s.name_i18n);
                    let tr_group = group_labels.get(s.group_i18n).map(String::as_str).unwrap_or("");
                    format!("{tr_name} {tr_group} {} {} {}", s.name, s.group, s.id)
                })
                .collect();
            let mut opt = MatchStringsOption::default();
            opt.query = search.to_string();
            opt.candidates = candidates;
            let res = api.match_strings(ctx, opt);
            res.matches
                .into_iter()
                .enumerate()
                .filter(|(_, m)| m.matched)
                .map(|(i, m)| (i, m.score))
                .collect()
        };

        let (playing_snapshot, counts_snapshot) = {
            let guard = self.state.lock().unwrap();
            (guard.playing_snapshot(), guard.play_counts.clone())
        };

        sort_indices(
            &mut matched_indices,
            &playing_snapshot,
            &counts_snapshot,
            has_search,
        );

        let playing_count = playing_snapshot.len();
        let mut results: Vec<_> = matched_indices
            .into_iter()
            .map(|(idx, match_score)| {
                let sound = &SOUNDS[idx];
                let play_count = counts_snapshot.get(sound.id).copied().unwrap_or(0);
                build_sound_result(
                    ctx,
                    api,
                    sound,
                    idx,
                    match_score,
                    has_search,
                    playing_snapshot.get(sound.id),
                    play_count,
                    playing_count,
                    &self.state,
                )
            })
            .collect();

        results.extend(mixes::query_results(
            ctx,
            api,
            search,
            &playing_snapshot,
            &self.state,
        ));

        Ok(QueryResponse::from_results(results))
    }

    fn restore_query_result(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        request: RestoreQueryResultRequest,
    ) -> PluginResult<Option<QueryResult>> {
        let kind = request.data.get("kind").map(String::as_str).unwrap_or("");
        if kind == "stop" || request.identity_key == "moodist:command:stop" {
            return Ok(Some(build_stop_all_result(ctx, api, &self.state)));
        }
        if kind == "mix" || request.identity_key.starts_with("moodist:mix:") {
            let name = request
                .data
                .get("name")
                .map(String::as_str)
                .filter(|s| !s.is_empty())
                .or_else(|| request.identity_key.strip_prefix("moodist:mix:"))
                .unwrap_or("");
            if name.is_empty() {
                return Ok(None);
            }
            let playing_snapshot = self
                .state
                .lock()
                .map(|guard| guard.playing_snapshot())
                .unwrap_or_default();
            return mixes::restore_result(ctx, api, name, &playing_snapshot, &self.state);
        }

        let sound_id = request
            .data
            .get("id")
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .or_else(|| request.identity_key.strip_prefix("moodist:"))
            .unwrap_or("");
        let Some((idx, sound)) = SOUNDS
            .iter()
            .enumerate()
            .find(|(_, s)| s.id == sound_id)
        else {
            return Ok(None);
        };
        let (playing_snapshot, counts_snapshot) = {
            let guard = self.state.lock().unwrap();
            (guard.playing_snapshot(), guard.play_counts.clone())
        };
        let play_count = counts_snapshot.get(sound.id).copied().unwrap_or(0);
        Ok(Some(build_sound_result(
            ctx,
            api,
            sound,
            idx,
            0,
            false,
            playing_snapshot.get(sound.id),
            play_count,
            playing_snapshot.len(),
            &self.state,
        )))
    }
}

export_wox_plugin!(MoodistPlugin);

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    #[test]
    fn catalog_matches_all_files_in_sounds_directory() {
        let sounds_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("sounds");
        let mut disk_files = BTreeSet::new();
        for group_entry in std::fs::read_dir(&sounds_root).unwrap() {
            let group_entry = group_entry.unwrap();
            if !group_entry.file_type().unwrap().is_dir() {
                continue;
            }
            let group_name = group_entry.file_name().to_string_lossy().to_string();
            for file_entry in std::fs::read_dir(group_entry.path()).unwrap() {
                let file_entry = file_entry.unwrap();
                if file_entry.file_type().unwrap().is_file() {
                    let file_name = file_entry.file_name().to_string_lossy().to_string();
                    if file_name.ends_with(".mp3") || file_name.ends_with(".wav") {
                        disk_files.insert(format!("sounds/{group_name}/{file_name}"));
                    }
                }
            }
        }

        let catalog_files: BTreeSet<String> = SOUNDS.iter().map(|s| s.path.to_string()).collect();
        assert_eq!(catalog_files, disk_files);
        assert_eq!(SOUNDS.len(), 75);
    }

    #[test]
    fn each_sound_has_its_own_svg_asset() {
        let plugin_root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut icons = BTreeSet::new();
        for sound in SOUNDS {
            let svg = std::fs::read_to_string(plugin_root.join(sound.icon_path))
                .unwrap_or_else(|err| panic!("failed to read {}: {err}", sound.icon_path));
            assert!(svg.starts_with("<svg "), "invalid SVG: {}", sound.icon_path);
            assert!(icons.insert(svg), "duplicate SVG: {}", sound.icon_path);
        }
    }

    #[test]
    fn volume_clamping_stays_within_bounds() {
        assert_eq!(clamp_volume(0), MIN_VOLUME);
        assert_eq!(clamp_volume(100 + 20), MAX_VOLUME);
        assert_eq!(clamp_volume(80), 80);
    }

    #[test]
    fn mix_form_requires_two_playing_sounds_and_a_playing_result() {
        let ctx = Context::new("mix-form-test", "query");
        let api = WoxApi;
        let state = Arc::new(Mutex::new(MoodistState::default()));
        let sound = &SOUNDS[0];
        let track = SoundSession {
            session_id: "s1".into(),
            volume: 80,
            paused: false,
        };

        for (track, playing_count, expected) in [
            (Some(&track), 1, false),
            (None, 2, false),
            (Some(&track), 2, true),
        ] {
            let actions = build_sound_actions(&ctx, &api, sound, track, playing_count, &state);
            let form = actions
                .iter()
                .find(|action| action.name == "i18n:action_create_mix");
            assert_eq!(form.is_some(), expected);
            if let Some(form) = form {
                assert_eq!(form.action_type, wox_plugin::QueryResultActionType::Form);
                assert_eq!(form.form[0]["Value"]["Key"], "name");
            }
        }
        wox_plugin::callback::release_query_results(&ctx.session_id, &ctx.query_id);
    }

    #[test]
    fn sorting_prioritizes_playing_then_play_counts() {
        let idx_campfire = SOUNDS.iter().position(|s| s.id == "campfire").unwrap();
        let idx_rain = SOUNDS.iter().position(|s| s.id == "heavy-rain").unwrap();
        let idx_birds = SOUNDS.iter().position(|s| s.id == "birds").unwrap();

        let mut playing = HashMap::new();
        playing.insert(
            "heavy-rain".to_string(),
            SoundSession {
                session_id: "s1".to_string(),
                volume: 100,
                paused: false,
            },
        );
        let mut counts = HashMap::new();
        counts.insert("campfire".to_string(), 5);

        let mut items = vec![(idx_birds, 0), (idx_campfire, 0), (idx_rain, 0)];
        sort_indices(&mut items, &playing, &counts, false);
        assert_eq!(
            items.into_iter().map(|(i, _)| SOUNDS[i].id).collect::<Vec<_>>(),
            vec!["heavy-rain", "campfire", "birds"]
        );
    }

    #[test]
    fn all_sounds_have_en_and_zh_i18n_entries() {
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("plugin.json");
        let raw = std::fs::read_to_string(&manifest_path).unwrap();
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let en = json["I18n"]["en_US"].as_object().unwrap();
        let zh = json["I18n"]["zh_CN"].as_object().unwrap();

        for sound in SOUNDS {
            let name_key = sound.name_i18n.strip_prefix("i18n:").unwrap();
            let group_key = sound.group_i18n.strip_prefix("i18n:").unwrap();
            assert!(!en[name_key].as_str().unwrap().trim().is_empty(), "missing en_US {name_key}");
            assert!(!zh[name_key].as_str().unwrap().trim().is_empty(), "missing zh_CN {name_key}");
            assert!(!en[group_key].as_str().unwrap().trim().is_empty(), "missing en_US {group_key}");
            assert!(!zh[group_key].as_str().unwrap().trim().is_empty(), "missing zh_CN {group_key}");
        }
    }
}
