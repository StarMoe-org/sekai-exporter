//! The objects each asset form of this crate starts from, compiled into every build so that a
//! build without a converter can still name the assets it would have produced.

use sekai_convert::ObjectIndex;

const GAME_OBJECT: i32 = 1;
const ANIMATION_CLIP: i32 = 74;
const MONO_BEHAVIOUR: i32 = 114;
/// The script of the scene data of a story.
const SCENE_DATA: &str = "Assembly-CSharp/Sekai.ScenarioSceneData";
/// The script of the master of ceremonies of a virtual live.
const MASTER_OF_CEREMONY_DATA: &str = "Assembly-CSharp/Sekai.Core.VirtualLive.MasterOfCeremonyData";
/// The script of a timeline.
const TIMELINE_ASSET: &str = "Unity.Timeline/UnityEngine.Timeline.TimelineAsset";
/// The directory of the timelines of the masters of ceremonies of virtual lives, in container
/// paths.
const VIRTUAL_LIVE_TIMELINES: &str = "/virtual_live/mc/timeline/";
/// The script of the data of an action set.
const ACTION_SET_DATA: &str = "Assembly-CSharp/Sekai.ActionSetData";
/// The script of the build data of a scenario background.
const SCENARIO_BACKGROUND_DATA: &str = "Assembly-CSharp/Sekai.ScenarioBackgroundBuildData";

/// The roots of the `scenario` form.
pub fn scenario(object: &ObjectIndex, script: Option<&str>, _paths: &[String]) -> bool {
    object.class_id == MONO_BEHAVIOUR && script == Some(SCENE_DATA)
}

/// The roots of the `virtual-live-script` form.
pub fn virtual_live_script(object: &ObjectIndex, script: Option<&str>, _paths: &[String]) -> bool {
    object.class_id == MONO_BEHAVIOUR && script == Some(MASTER_OF_CEREMONY_DATA)
}

/// The roots of the `virtual-live-timeline` form: the timelines that the container lists in the
/// directory of the timelines of virtual lives.
pub fn virtual_live_timeline(object: &ObjectIndex, script: Option<&str>, paths: &[String]) -> bool {
    object.class_id == MONO_BEHAVIOUR
        && script == Some(TIMELINE_ASSET)
        && paths
            .iter()
            .any(|path| path.to_ascii_lowercase().contains(VIRTUAL_LIVE_TIMELINES))
}

/// The roots of the `action-set` form.
pub fn action_set(object: &ObjectIndex, script: Option<&str>, _paths: &[String]) -> bool {
    object.class_id == MONO_BEHAVIOUR && script == Some(ACTION_SET_DATA)
}

/// The roots of the `scenario-background` form.
pub fn scenario_background(object: &ObjectIndex, script: Option<&str>, _paths: &[String]) -> bool {
    object.class_id == MONO_BEHAVIOUR && script == Some(SCENARIO_BACKGROUND_DATA)
}

/// The directory of the effect bundles of stories, `scenario/effect/<name>`, in container paths.
const EFFECT_DIRECTORY: &str = "/scenario/effect/";

/// The load paths of the prefabs a story shows around its scenes, which the client loads from its
/// player data: the SEKAI transition (`Sekai.ScenarioPlayer.sekaiTransitionPrefab`), its
/// third-anniversary variant (`sekaiTransitionPrefab3anv`) and the dialog of a choice, which the
/// client loads by its path.
const STORY_UI_PREFABS: &[&str] = &[
    "area/prefabs/sekaitransition/default/prefab/fx_transition_scenario",
    "effects/transition/prefab/fx_live_transition_v2_03_b",
    "dialog/answerchoicedialog",
];

/// The roots of the `scenario-prefab` form: what the game loads to show a prefab background (its
/// build data), an effect (a prefab of an effect bundle, which an episode names by bundle and
/// name) or the interface of a story (a prefab of the player data).
pub fn scenario_prefab(object: &ObjectIndex, script: Option<&str>, paths: &[String]) -> bool {
    scenario_background(object, script, paths)
        || (object.class_id == GAME_OBJECT && paths.iter().any(|path| is_loaded_prefab(path)))
}

/// Whether the game loads the prefab at `path` to show it in a story.
fn is_loaded_prefab(path: &str) -> bool {
    is_effect_prefab(path) || is_story_ui_prefab(path)
}

fn is_effect_prefab(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    path.contains(EFFECT_DIRECTORY) && path.ends_with(".prefab")
}

/// Whether `path` is exactly one of [`STORY_UI_PREFABS`], without regard to case.
fn is_story_ui_prefab(path: &str) -> bool {
    STORY_UI_PREFABS
        .iter()
        .any(|prefab| path.eq_ignore_ascii_case(prefab))
}

/// The directories of the character models of the 3D screens.
const CHARACTER_MODELS: &[&str] = &["/live_pv/model/character/", "/live_pv/model/characterv2/"];
/// Each part of a costume: its directory below a character model directory, and its file name.
const COSTUME_PARTS: &[(&str, &str)] = &[
    ("body/", "/body.prefab"),
    ("face/", "/face.prefab"),
    ("head_optional/", "/optional.prefab"),
];
/// The directory of the motions of the costume screen.
const COSTUME_MOTIONS: &str = "/character/motion/costume_setting/";

/// The roots of the `costume-model` form: the prefabs of the parts of a costume.
pub fn costume_model(object: &ObjectIndex, _script: Option<&str>, paths: &[String]) -> bool {
    object.class_id == GAME_OBJECT && paths.iter().any(|path| is_costume_part(path))
}

/// The roots of the `costume-optional-transform` form: the prefabs of head accessories.
pub fn costume_optional_transform(
    object: &ObjectIndex,
    _script: Option<&str>,
    paths: &[String],
) -> bool {
    object.class_id == GAME_OBJECT && paths.iter().any(|path| is_costume_optional(path))
}

fn is_costume_part(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    CHARACTER_MODELS.iter().any(|models| {
        path.split_once(models).is_some_and(|(_, part)| {
            COSTUME_PARTS
                .iter()
                .any(|(directory, file)| part.starts_with(directory) && part.ends_with(file))
        })
    })
}

fn is_costume_optional(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    CHARACTER_MODELS.iter().any(|models| {
        path.split_once(models).is_some_and(|(_, part)| {
            part.starts_with("head_optional/") && part.ends_with("/optional.prefab")
        })
    })
}

/// The roots of the `costume-motion` form: the motions of the costume screen.
pub fn costume_motion(object: &ObjectIndex, _script: Option<&str>, paths: &[String]) -> bool {
    object.class_id == ANIMATION_CLIP
        && paths.iter().any(|path| {
            let path = path.to_ascii_lowercase();
            path.contains(COSTUME_MOTIONS) && path.ends_with(".anim")
        })
}

/// The prefab the game loads from each bundle of a stage of the music videos: the directory of
/// the bundles in container paths, and the file name of the prefab in the directory of its bundle.
const STAGE_PREFABS: &[(&str, &str)] = &[
    ("/live_pv/model/stage/", "stage.prefab"),
    ("/live_pv/model/stage_decoration/", "decoration.prefab"),
];

/// The prefab the game loads from each bundle of a camera decoration of the music videos, as in
/// [`STAGE_PREFABS`].
const CAMERA_DECORATION_PREFABS: &[(&str, &str)] =
    &[("/live_pv/model/camera_decoration/", "decoration.prefab")];
/// The prefab the game loads from each bundle of the penlights of the music videos, as in
/// [`STAGE_PREFABS`].
const PENLIGHT_PREFABS: &[(&str, &str)] = &[("/live_pv/model/penlight/", "penlight.prefab")];
/// The prefab the game loads from each bundle of a music item of the music videos, an instrument
/// or a prop a performer holds, as in [`STAGE_PREFABS`].
const MUSIC_ITEM_PREFABS: &[(&str, &str)] = &[("/live_pv/model/music_item/", "item.prefab")];

/// The roots of the `music-video-stage` form: the prefabs of the stages and the stage decorations of
/// the music videos.
pub fn music_video_stage(object: &ObjectIndex, _script: Option<&str>, paths: &[String]) -> bool {
    is_bundle_prefab(object, paths, STAGE_PREFABS)
}

/// The roots of the `music-video-camera-decoration` form: the prefabs of the camera decorations of
/// the music videos.
pub fn music_video_camera_decoration(
    object: &ObjectIndex,
    _script: Option<&str>,
    paths: &[String],
) -> bool {
    is_bundle_prefab(object, paths, CAMERA_DECORATION_PREFABS)
}

/// The roots of the `music-video-penlight` form: the prefabs of the penlights of the music videos.
pub fn music_video_penlight(object: &ObjectIndex, _script: Option<&str>, paths: &[String]) -> bool {
    is_bundle_prefab(object, paths, PENLIGHT_PREFABS)
}

/// The roots of the `music-video-item` form: the prefabs of the music items of the music videos.
pub fn music_video_item(object: &ObjectIndex, _script: Option<&str>, paths: &[String]) -> bool {
    is_bundle_prefab(object, paths, MUSIC_ITEM_PREFABS)
}

/// Whether `object` is a game object whose container path is `…/<directory><bundle>/<file>`, without
/// regard to case, for one of `prefabs`, with `<bundle>` one path segment.
fn is_bundle_prefab(object: &ObjectIndex, paths: &[String], prefabs: &[(&str, &str)]) -> bool {
    object.class_id == GAME_OBJECT
        && paths.iter().any(|path| {
            let path = path.to_ascii_lowercase();
            prefabs.iter().any(|(directory, file)| {
                path.split_once(directory)
                    .and_then(|(_, below)| below.split_once('/'))
                    .is_some_and(|(bundle, prefab)| !bundle.is_empty() && prefab == *file)
            })
        })
}

/// The script of the data of a music video.
const MUSIC_VIDEO_DATA: &str = "Assembly-CSharp/Sekai.Core.MusicVideoData";
/// The directory of the bundles of the data of the music videos, in container paths.
const MUSIC_VIDEO_DATA_DIRECTORY: &str = "/live_pv/mv_data/";
/// The directory of the bundles of the timelines of the music videos, `<id>/<part>` below it, in
/// container paths.
const MUSIC_VIDEO_TIMELINES: &str = "/live_pv/timeline/";
/// The part of a music video whose timeline belongs to a form of its own, `music-video-effect`.
const EFFECT_PART: &str = "effect";

/// The roots of the `music-video-data` form: the data of each music video.
pub fn music_video_data(object: &ObjectIndex, script: Option<&str>, paths: &[String]) -> bool {
    object.class_id == MONO_BEHAVIOUR
        && script == Some(MUSIC_VIDEO_DATA)
        && paths.iter().any(|path| {
            path.to_ascii_lowercase()
                .contains(MUSIC_VIDEO_DATA_DIRECTORY)
        })
}

/// The roots of the `music-video-timeline` form: the timeline of each part of a music video but
/// the effects.
pub fn music_video_timeline(object: &ObjectIndex, script: Option<&str>, paths: &[String]) -> bool {
    object.class_id == MONO_BEHAVIOUR
        && script == Some(TIMELINE_ASSET)
        && paths
            .iter()
            .any(|path| timeline_part(path).is_some_and(|part| part != EFFECT_PART))
}

/// The roots of the `music-video-effect` form: the timeline of the effects of each music video.
pub fn music_video_effect(object: &ObjectIndex, script: Option<&str>, paths: &[String]) -> bool {
    object.class_id == MONO_BEHAVIOUR
        && script == Some(TIMELINE_ASSET)
        && paths
            .iter()
            .any(|path| timeline_part(path).is_some_and(|part| part == EFFECT_PART))
}

/// The part of a music video whose bundle lists `path`, `<part>` in
/// `…/live_pv/timeline/<id>/<part>/…`, in lower case.
fn timeline_part(path: &str) -> Option<String> {
    let path = path.to_ascii_lowercase();
    let (_, below) = path.split_once(MUSIC_VIDEO_TIMELINES)?;
    let mut segments = below.split('/');
    let (id, part, _file) = (segments.next()?, segments.next()?, segments.next()?);
    (!id.is_empty() && !part.is_empty()).then(|| part.to_owned())
}
