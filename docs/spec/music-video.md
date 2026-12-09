# Music videos

[中文](music-video.zh-CN.md)

The game's 3D music videos: for each video, the data that says who performs it and on which stage, and the timelines that say what the performers, the cameras and the lights do at each moment. Converters: `music-video-data` and `music-video-timeline` in `sekai-moesekai` (feature `music-video`).

## 1. Runtime

Moesekai's music video player, which plays the 3D music video of a song in a browser as the game does. For a video it reads the data, loads the models of the performers (the [costume models](costume.md)), of the stage and its decorations (the [music video stages](music-video-stage.md)), of the decoration in front of the camera (the [camera decorations](music-video-camera-decoration.md)), of the penlights (the [penlights](music-video-penlight.md)), of the instruments and props the performers hold (the [items](music-video-item.md)) and of the effects (the [effects](music-video-effect.md)) and the shaders of their materials (the [shader programs](shader-program.md)), and plays the timelines against the audio of the song: at each frame it evaluates every track at the playback position and applies the curves of the animation clips as the engine does.

The game keeps a video in several bundles and loads each by name (`Sekai.AssetBundleNames`). The data of video `id` is the asset `data` of the bundle `live_pv/mv_data/<id>`, and each of its timelines is the asset `timeline` of a bundle `live_pv/timeline/<id>/<part>`. The parts are `character`, `camera`, `light`, `stage`, `effect` and `penlight`, and a cut-in, a video the game shows during another, also has `cutin`. The ID is written with four digits, and with six for a cut-in; the main video of a song has the ID of the song. A video without a bundle for a part plays that part of video `0001`.

The forms give the data and the timelines as the game stores them. They do not play a timeline, resolve the names the data holds into models, or join a video with the game data tables that list the songs.

## 2. Contents

### music-video-data

One member:

| Role | Content |
|---|---|
| `data` | A JSON document, extension `json` |

```json
{
  "id": 1,
  "name": "…",
  "characterInfos": [
    { "id": 21, "headOptional": "", "face": "", "body": "", "colorVariation": "", "headOptionalColorVariation": "",
      "prefabType": 0, "isHeelOffset": 1, "defaultHeelOffset": 0,
      "motionInfo": { "motionType": 0, "uniqueCharacterIds": [] },
      "musicItemInfos": [], "useHairShadow": 0, "disinheritCharacterInfo": 0,
      "isLoadInActive": 0, "isInsertCharacter": 0, "isUseSpringBoneController": 0 }
  ],
  "stageInfo": { "id": 1, "penlightInfo": { "id": 1 }, "stageDecorationInfos": [], "…": "…" },
  "cameraInfo": { "useSubCamera": 0, "…": "…" },
  "postEffectInfo": { "…": "…" },
  "cutinInfo": { "ChildIds": [], "ParentId": 0 }
}
```

The document is one object holding every serialized field of the `MusicVideoData` object, in stored order, except the four fields every `MonoBehaviour` has: `m_GameObject`, `m_Enabled`, `m_Script` and `m_Name`. Field names and values are written as in the [`scenario`](scenario.md#2-contents) form, each value by the type the file stores for its field. The engine stores a `bool` field of a script as an 8-bit integer, so a switch is the number 0 or 1, not `true` or `false`.

| Key | Value |
|---|---|
| `id` | The ID of the video |
| `name` | The name its makers gave the video |
| `characterInfos` | The performers, one entry for each position on the stage (below) |
| `stageInfo` | The stage: its `id`, the penlights of the audience (`penlightInfo.id`), the decorations (`stageDecorationInfos`, each an `id`) and switches for what the stage shows |
| `cameraInfo` | Settings of the cameras, such as whether the video uses a second camera (`useSubCamera`) |
| `postEffectInfo` | Settings of the post effects |
| `cutinInfo` | `ChildIds`: the IDs of the cut-ins of the video. `ParentId`: for a cut-in, the ID of the video it is shown in; the data of some cut-ins holds 0 |

An entry of `characterInfos`:

| Key | Value |
|---|---|
| `id` | The character: 1 to 26 are the game's characters, and 27 to 31 are Hatsune Miku as she appears in each of the other five units (`Sekai.DeckUtility`) |
| `body`, `face`, `headOptional` | The body, the face and the head accessory the performer wears in this video, each the name of its bundle below the directory of its kind, such as `01/9001`. An empty string leaves the part to the costume the game dresses the character in |
| `colorVariation`, `headOptionalColorVariation` | The names of the colour variations of the body and of the head accessory, or empty strings |
| `prefabType` | The body model the video uses (`ModelPrefabType`): 0 the default, 1 seated, 2 with a guitar |
| `motionInfo` | `motionType` (`MotionType`: 0 single, 1 by gender, 2 unique, 3 unique by gender) and `uniqueCharacterIds`. With `motionType` 1 the performer's track is named for the figure of the character who performs: `Character<n>_Male` or `Character<n>_Female` |
| `musicItemInfos` | The objects the performer holds, such as an instrument: each an `id` and `useNonDefaultShader`, the [music items](music-video-item.md) |
| `isInsertCharacter` | 1 for a performer the video adds to its main performers, 0 for a main performer. The tracks of an added performer are named `Character<n>_insert`, with `n` counted among the added performers |
| `isHeelOffset`, `defaultHeelOffset`, `useHairShadow`, `disinheritCharacterInfo`, `isLoadInActive`, `isUseSpringBoneController` | Values the game reads when it loads the performer |

The form does not interpret the values. A reader that dresses the performers names the bundles as the game does (`Sekai.AssetBundleNames`): the body `<body>` of a character is the bundle `live_pv/model/characterv2/body/<body>/<figure>`, with `<figure>` the character's figure, followed by `_` and its breast size unless that is `none`; the face `<face>` is `live_pv/model/characterv2/face/<face>`; and the head accessory `<headOptional>` is `live_pv/model/characterv2/head_optional/<headOptional>`, or the same below `live_pv/model/character/` when the first does not exist. The models of these bundles are [costume models](costume.md#costume-model).

### music-video-timeline

| Role | Content |
|---|---|
| `timeline` | The document (below), extension `json` |
| `texture/<n>` | The image of the texture that is object `n` of the document, as in the [`texture`](texture.md) form |
| `clip/<n>` | The animation clip that is object `n`, as a [clip binary](clip-binaries.md), extension `bin` |
| `bytes/<sha256>` | A byte payload larger than 4096 bytes, extension `bin`, as in the [`scenario-prefab`](scenario-prefab.md#2-contents) form |

The `timeline` member comes first, then the textures and the clips in object order, then the payloads in the order the document first names them.

```json
{ "format": "music-video-timeline", "version": 1, "objects": [
  { "file": "CAB-…", "id": "-2681436713498104297", "class": "MonoBehaviour", "class_id": 114,
    "script": "Unity.Timeline/UnityEngine.Timeline.TimelineAsset", "name": "timeline",
    "fields": { "m_GameObject": null, "m_Enabled": 1, "m_Script": { "$ref": 1 }, "m_Name": "timeline",
                "m_Tracks": [{ "$ref": 2 }, { "$ref": 5 }], "…": "…" } },
  { "file": "CAB-…", "id": "-657477701292886207", "class": "MonoScript", "class_id": 115,
    "name": "Unity.Timeline/UnityEngine.Timeline.TimelineAsset" },
  { "…": "…", "script": "Unity.Timeline/UnityEngine.Timeline.AnimationTrack", "name": "Character0",
    "fields": { "…": "…", "m_Muted": 0, "m_Parent": { "$ref": 0 }, "m_Children": [],
                "m_Clips": [{ "m_Start": 0, "m_ClipIn": 0, "m_Asset": { "$ref": 3 }, "m_Duration": 119.65, "m_TimeScale": 1, "…": "…" }] } },
  { "…": "…", "script": "Unity.Timeline/UnityEngine.Timeline.AnimationPlayableAsset",
    "fields": { "…": "…", "m_Clip": { "$ref": 4 } } },
  { "…": "…", "class": "AnimationClip", "class_id": 74, "name": "motion_0001", "member": "clip/4",
    "fields": { "m_Name": "motion_0001", "m_SampleRate": 60, "m_HasGenericRootTransform": false, "…": "…" } },
  { "…": "…", "script": "Assembly-CSharp/Sekai.Core.Live.WaterEyeTrack", "name": "Water Eye Track 0",
    "fields": { "…": "…", "m_Clips": [{ "m_Start": 0, "m_Asset": { "$ref": 6 }, "…": "…" }] } },
  { "…": "…", "script": "Assembly-CSharp/Sekai.Core.Live.WaterEyeClip",
    "fields": { "…": "…", "presetId": "0001" } }
] }
```

The document is written as the `scenario-prefab` document is, keys and field values alike, with `format` `"music-video-timeline"` and version 1: `objects` lists the timeline first, then every object the walk (§3) reaches, in the order it reaches them; a reference to an object of the document is `{"$ref": n}`, `n` its position in `objects`, and a null reference is `null`. As in the data, each value is written by the type the file stores: a `bool` field of a script, such as `m_Muted`, and `m_Enabled` are 8-bit integers, written 0 or 1, while a field the engine stores as `bool`, such as `m_HasGenericRootTransform`, is `true` or `false`. What an object has in the document depends on its class:

| Class | In the document |
|---|---|
| `MonoBehaviour` (114) | All stored fields. The timeline, its tracks and the objects that hold the content of their clips are of this class |
| `AnimationClip` (74) | `member`, `clip/<n>`, and the stored fields other than those the member holds: `m_MuscleClip`, `m_ClipBindingConstant`, `m_MuscleClipSize`, `m_Events` and the curve lists of the legacy representation |
| `Texture2D` (28) | `member`, `texture/<n>`, when it holds an image, and the stored fields but `image data` and `m_StreamData` |
| `Texture3D` (117) | All stored fields. `image data` is a byte payload: the voxels as the engine stores them, for the size `m_Width`, `m_Height` and `m_Depth` and the format `m_Format`, a value of the engine's `GraphicsFormat`, not the `TextureFormat` of a two-dimensional texture. The voxels run along x first, then y, then z. The lookup tables of the game's timelines have one level (`m_MipCount` 1) and the formats 8, `R8G8B8A8_UNorm`, four 8-bit components for each voxel, and 48, `R16G16B16A16_SFloat`, four 16-bit floating-point components |
| `Material` (21) | All stored fields |
| `MonoScript` (115), `Shader` (48) | Listed by name only, without `fields` |

What the objects hold is what the engine and the game store; the form does not interpret it:

- The timeline holds its top tracks in `m_Tracks`. A track holds its clips in `m_Clips` and the tracks below it in `m_Children`, names the track or timeline that holds it in `m_Parent`, and is switched off by `m_Muted`.
- Each clip of `m_Clips` gives when it starts and how long it lasts, in seconds (`m_Start`, `m_Duration`); where in its content it starts and how fast the content runs (`m_ClipIn`, `m_TimeScale`); how it blends with its neighbours and what the track holds before and after it (`m_EaseInDuration`, `m_BlendInDuration`, `m_PreExtrapolationMode`, `m_PostExtrapolationMode` and the like); and names the object that holds its content in `m_Asset`.
- An `AnimationTrack` plays animation clips: the content of each of its clips is an `AnimationPlayableAsset`, whose `m_Clip` is the `AnimationClip`. An `ActivationTrack` shows an object while one of its clips plays. The other tracks and the objects of their clips are scripts of the game, such as `Sekai.Core.Live.WaterEyeTrack` and its `WaterEyeClip`, and hold the values the game applies.
- A timeline does not store what its tracks drive. The game binds each track to an object of the scene by the name of the track (`Sekai.Core.Setup3DUtility.TimelineTrackNames`), such as `Character0` for the first performer, and binds a track that no object answers to the root of the scene (`Sekai.Live.TimelineNode`). An animation clip names what it drives below that object by the hashes of its bindings.
- The game plays the timelines of a video together, in step with the audio of the song.

## 3. Sources

### music-video-data

**Root objects:** every `MonoBehaviour` (class 114) whose script is `Assembly-CSharp/Sekai.Core.MusicVideoData` and that a container lists under a path that contains `/live_pv/mv_data/`, compared without regard to case. The form does not read game data tables.

**Fields read:** all serialized fields of the root object.

**Outcomes other than a document:**

| Case | Result |
|---|---|
| A field holds a reference, a map, a byte array or a string that is not UTF-8 | Error `unsupported` |
| A floating-point field is not finite | Error `malformed` |

### music-video-timeline

**Root objects:** every `MonoBehaviour` (class 114) whose script is `Unity.Timeline/UnityEngine.Timeline.TimelineAsset` and that a container lists under a path that contains `/live_pv/timeline/<id>/<part>/`, with `<part>` other than `effect`, compared without regard to case. The form does not read game data tables.

The timeline of the `effect` part is not an asset of this form: it refers to particle systems, meshes and game objects, which belong to a form of their own, [`music-video-effect`](music-video-effect.md).

**Walk:** as in the [`scenario-prefab`](scenario-prefab.md#3-sources) form. Starting at the timeline, the walk visits each object once, in the order references are first met: the fields of an object are read in stored order, and every reference that resolves to an object of a bundle adds that object at the end, unless it is listed already. The walk reads every stored field, also those that a member holds and the document leaves out, such as the bindings of an animation clip, which name the scripts they drive. It does not follow the references of a shader or a script. A timeline can reach objects of other bundles: a material names its shader, which the bundle of the shader holds.

**Fields read:** all stored fields of every object the walk reaches, except those of shaders and scripts beyond their names.

**Outcomes other than a document:**

| Case | Result |
|---|---|
| A reference names an object that the version does not hold | The error of resolving it, `missing_object` |
| The walk reaches an object of a class other than those of §2 | Error `unsupported` |
| An animation clip is one that clip binaries do not hold, or is malformed | That error, as in [clip binaries](clip-binaries.md#3-sources). The asset has no document: a timeline is not written without one of its clips |
| A texture cannot be decoded | That error, as in the `texture` form |
| An `m_StreamData` or `m_Resource` names bytes outside its resource file | Error `malformed` |

## 4. Container

The `data` member is finished bytes, a UTF-8 JSON file as described in section 2. The `timeline` document is UTF-8 JSON without insignificant whitespace, with the keys in the order of the `scenario-prefab` document; the walk visits objects in a fixed order, so the same timeline always gives the same bytes. Images are encoded as in the `texture` form, and clips as [clip binaries](clip-binaries.md#4-container) state. There are no encoding parameters.

## 5. Correctness

The documents hold the stored values of the objects without interpretation, so they are complete with respect to what the game reads, and an animation clip keeps every word the engine evaluates. Clip binaries, textures and the document of an object graph are those of [clip binaries](clip-binaries.md#5-correctness), of the `texture` form and of the `scenario-prefab` form, which have their own checks.

The build of a bundle records, for each container entry, the objects that loading it loads: the slice of the bundle's `m_PreloadTable` that the entry's `preloadIndex` and `preloadSize` select. The walk gives that slice, except for objects of the slice that no stored field of an object of the slice refers to, which a timeline can hold: the clips of a track whose script the build does not hold, so that the track is stored without its fields, and an animation clip that only the table names. The game does not reach them either. An object of the slice that another bundle holds brings the objects that the entry of that bundle for it lists: a timeline of the `character` part can play an animation clip of the `camera` part of its video, whose bindings name scripts of that bundle. Comparing the two sets for every timeline of a version checks the walk against the build.

On real bundles, with every video of a version converted, every document and every clip binary is compared with that of an independent implementation of this specification, which works from the [object documents](object-documents.md) of the same bundles: the documents value by value and the binaries word by word.

In the tests of `crates/sekai-moesekai` (`tests/music_video.rs`), objects built in memory check:

- the root rules: the data by script under `/live_pv/mv_data/`; timelines by script under `/live_pv/timeline/<id>/<part>/` in any case, and neither the timeline of an `effect` part, timelines elsewhere, other scripts nor other classes;
- the document of the data: the fields in stored order without the four fields of every `MonoBehaviour`, and the outcomes of §3;
- the document of a timeline with an animation track, its clip and the animation clip the clip names, a track and a clip of game scripts, a material with its shader, a two-dimensional texture and a three-dimensional texture: the order of the walk and of the members, the fields each class keeps, and the binary of the clip;
- that an object of another class gives `unsupported`, that a clip which clip binaries do not hold fails the asset with its error, and that a reference to a missing object gives `missing_object`;
- that the same timeline gives the same bytes twice.

That the native build and the WebAssembly build give the same bytes is checked on real bundles with the WebAssembly runner (`tools/wasm-runner`); a comparison in continuous integration is planned.

## 6. Version

`music-video-data` and `music-video-timeline`: version 1. A change to any of the above, or to a format they use, changes the version.
