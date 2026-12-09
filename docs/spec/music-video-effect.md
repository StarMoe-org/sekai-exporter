# Music video effects

[中文](music-video-effect.zh-CN.md)

The effects of the game's 3D music videos: particles, beams, flashes and the other objects a video shows for a moment, by the timeline of its `effect` part. Converter: `music-video-effect` in `sekai-moesekai` (feature `music-video`). Form version: 2.

## 1. Runtime

Moesekai's music video player, which plays the 3D music video of a song in a browser as the game does. The effects of video `id` are the timeline `timeline` of the bundle `live_pv/timeline/<id>/effect`, played with the other [timelines](music-video.md#music-video-timeline) of the video, and the prefabs its clips place, which the same bundle holds (`Sekai.Live.LiveEffectTimelineManager`, `Sekai.Live.TimelineNode`).

A track of effects is a `LiveEffectTrack`. The game binds it by its name, as the other timelines: a track named `MainCamera` to the root of the main camera, `Character<n>` and `Character<n>_insert` to a performer, the name of a decoration of the stage (`StageDecoration<n>`) to that decoration, `SubCamera` to the second camera, and any other track to the node `Effect` that the game makes below the root of the video. The clips of the track do not blend, and start their content at its beginning at their normal speed. The content of a clip, a `LiveEffectClip`, holds in `template` the prefab it places (`prefab`), the node below the bound object it places it under (`parentNodeName`) and an animation clip of its own (`clip`), which may be null. For each clip the game:

- when the timeline is built, instantiates the prefab, puts every game object of the instance on the layer that both the main and the second camera draw (`LiveMV`), sets the random seed of each of its particle systems to 0, turns its renderers off and activates its root, which nearly every prefab of the game stores inactive. The layers the prefab stores are therefore not part of the asset. An `Animator` of the prefab starts to play its controller then;
- when the timeline starts, makes the instance a child of the bound object, or of the node `parentNodeName` finds below it, keeping the position, rotation and scale the prefab stores for its root. The first segment of `parentNodeName`, split at `/`, names a node at any depth below the bound object, the first in depth-first order; each later segment names a child of the node before;
- when the clip starts, turns the renderers on, and simulates each particle system for the time since the clip started before it plays it;
- at every frame, samples `clip` at the time since the clip started, through the `Animator` of the root of the instance, or else the first one below it, which the game adds to the root when the prefab has none;
- when the clip ends, turns the renderers off: the effect vanishes at once.

The state of an effect at a time `t` into its clip is therefore that of its particle systems simulated for `t` seconds from their start with the seed 0, and of its clip at `t`. The other tracks of the timeline are group tracks, marker tracks, animation tracks, which the game binds to the node `Effect` and which move nothing there, since that node has no `Animator`, and tracks of game scripts, such as the water surface of a stage (`Sekai.Core.Live.WaterSurfaceTrack`) and the colour of the performers' reflections (`Sekai.Core.Live.CharacterReflectionColorBlendTrack`).

The player does the same with the assets of this form: it binds the tracks as the game does, places the scenes of the model file under their nodes, simulates and draws the particle systems of the component documents with the materials and meshes they name, draws the other renderers with the shader each of their materials names (a [shader program](shader-program.md)), and samples the clips. A material names a shader of the [shader programs](shader-program.md); or a shader that only the effects carry, whose shader-program document is then a member of the asset (§2); or one that no program carries, such as a shader of the engine, which the player replaces with one of its own.

The form gives the effects of a video as the game stores them. It does not simulate particles, resolve which object a track binds to, or play the timeline.

## 2. Contents

| Role | Content |
|---|---|
| `timeline` | The document (below), extension `json` |
| `model` | The hierarchies of game objects the effects place or name, each a scene of one [model file](model.md). Absent when there are none |
| `components/<k>` | The components of scene `k` that the player runs or reads, as a [component document](component-documents.md) of version 2. Absent for a scene that has none of them |
| `texture/<n>` | The `n`th image of the model file, counted from 0, in the form of the `image` member of the [texture form](texture.md) |
| `shader/<n>` | The `n`th shader that only the effects carry, counted from 0, as the `shader` member of the [`shader-program`](shader-program.md) form: a JSON document, extension `json` (below) |
| `clip/<n>` | The animation clip that is object `n` of the document, as a [clip binary](clip-binaries.md), extension `bin` |
| `image/<n>` | The image of the texture that is object `n` of the document, in the form of the `image` member of the texture form |
| `bytes/<sha256>` | A byte payload larger than 4096 bytes that the document or a component document names, extension `bin`, as in the [`scenario-prefab`](scenario-prefab.md#2-contents) form |

The `timeline` member comes first, then `model`, then the component documents in the order of their scenes, then the images of the model file in order of `n`, then the shaders in order of `n`, then the clips and images of the document in object order, then the payloads in the order the documents first name them, the timeline first.

### The document

```json
{ "format": "music-video-effect", "version": 1, "objects": [
  { "…": "…", "script": "Unity.Timeline/UnityEngine.Timeline.TimelineAsset", "name": "timeline",
    "fields": { "…": "…", "m_Tracks": [{ "$ref": 2 }] } },
  { "…": "…", "class": "MonoScript", "class_id": 115, "name": "Unity.Timeline/UnityEngine.Timeline.TimelineAsset" },
  { "…": "…", "script": "Assembly-CSharp/LiveEffectTrack", "name": "Effect Track",
    "fields": { "…": "…", "m_Clips": [{ "m_Start": 12.5, "m_Asset": { "$ref": 4 }, "m_Duration": 3, "…": "…" }] } },
  { "…": "…", "class": "MonoScript", "class_id": 115, "name": "Assembly-CSharp/LiveEffectTrack" },
  { "…": "…", "script": "Assembly-CSharp/LiveEffectClip",
    "fields": { "…": "…", "template": { "parentNodeName": "Hip", "prefab": { "$ref": { "scene": 0 } },
                                        "clip": { "$ref": 6 }, "trackBinding": null } } },
  { "…": "…", "class": "MonoScript", "class_id": 115, "name": "Assembly-CSharp/LiveEffectClip" },
  { "…": "…", "class": "AnimationClip", "class_id": 74, "name": "ani_eff_0001_01", "member": "clip/6",
    "fields": { "…": "…" } }
] }
```

The document is written as the [`music-video-timeline`](music-video.md#music-video-timeline) document is, with `format` `"music-video-effect"` and version 1, and with these differences:

- The walk (§3) does not enter the hierarchies of game objects: those are the scenes of the model file. A reference to a game object of the bundle of the timeline, or to a component of one, is written by its scene and its path below the root of the scene, as [component documents](component-documents.md) write paths:

  | Reference to | Written as |
  |---|---|
  | The root of scene `k`, or its `Transform` | `{"$ref": {"scene": k}}` |
  | Another game object of scene `k`, or its `Transform` | `{"$ref": {"scene": k, "node": "<path>"}}` |
  | Another component of a game object of scene `k` | `{"$ref": {"scene": k, "node": "<path>", "class": "<class name>"}}` |
  | A game object of another bundle | `{"$ref": {"container": "<container path>"}}`: the path under which the container of that bundle lists it, such as the `optional.prefab` of a head accessory, which is a [costume model](costume.md#costume-model) |

- The document also lists the objects that the scenes name outside the model file, after those the walk from the timeline reaches: the clip each animator of the scenes starts with (below), and the objects the listed components refer to that are neither game objects, components, meshes nor materials, such as the sprites of a particle system and their textures. They are taken scene by scene, the game objects of a scene in depth-first order and the components of one in the order of its `m_Component`, the references of a component in stored order, and the walk goes on from each of them.
- A `Texture2D` that holds an image has the member `image/<n>`, since the images of the model file are the members `texture/<n>`.
- A `Sprite` (213) has all its stored fields. The classes of the document are otherwise those of the `music-video-timeline` document.

### The model file

The scenes are the hierarchies of the game objects that the document refers to, in the order the walk reads them, followed by those that the components of the scenes refer to, as above; a hierarchy is the `Transform` subtree of the game object whose `Transform` has no parent. The prefabs that the clips place are hierarchies of their own, and a particle system may refer to the plane of a hierarchy that no clip places. Each scene is named after its root, and the first is shown first.

The file is written with the choices of a [stage](music-video-stage.md#2-contents), and with the attributes of the application as in a [camera decoration](music-video-camera-decoration.md#2-contents). It also chooses, as [model files](model.md) describe:

- that a material whose shader is an object of the engine's own resources names that object in `engineShader`;
- to hold the meshes and materials the listed components refer to, which no renderer of the file draws: the meshes of particles, drawn as such or emitted from, and the materials of particle renderers, trails, sprite masks and sprites. A component document refers to them by their place in the file.

The materials keep the shaders they name. Some shaders are the engine's own, such as that of `Sprites-Mask`: no bundle holds them, and a player replaces them. Others are carried by the bundle of the effects itself, or by another bundle that does not list them in its container, rather than by a bundle of shaders, such as `Universal Render Pipeline/Particles/Unlit`, `Mobile/Particles/Multiply` and `Particles/Standard Unlit`: the [`shader-program`](shader-program.md) form takes only the shaders a container lists, so the asset carries these itself. Each such shader that a material of the model file uses is the member `shader/<n>`, the document the `shader-program` form gives for it, and each material of it has this key in its `extras.unity`, beside those of every model file:

| Key | Value |
|---|---|
| `shaderProgram` | `n`, the member `shader/<n>` that holds the document of the material's shader. Absent for a material whose shader is the engine's own, is listed by a container, or has no document (below) |

The shaders are numbered from 0 in the order of the materials of the model file (`materials`): a shader takes the next number when the first material of it is written, and a later material of it names the same member. A shader for which the `shader-program` form gives an error, such as `unsupported` (its §3) or `malformed`, has no member, and its materials have no `shaderProgram`; the asset is produced all the same, as in version 1, which read only the shader's name. A shader whose build holds no programs for OpenGL ES at all, such as one built for Metal alone, is held: its passes have empty `programs`, as in the `shader-program` form. A shader of the effects of the game whose only pass draws no colour, such as `Universal Render Pipeline/Lit` with its pass `DepthOnly` alone, is written as any other: the document says what the pass is, and a player that draws the passes the game's renderer draws draws nothing with it.

Each node has these keys in its `extras`, beside those of every model file:

| Key | Value |
|---|---|
| `animator` | `true` when the game object has an `Animator`. Absent otherwise |
| `animatorEnabled` | `false` when that `Animator` is disabled. Absent otherwise |
| `animatorController` | `true` when that `Animator` names a controller (`m_Controller`). Absent otherwise |
| `animatorClip` | The position in the document of the animation clip the controller plays, whose clip binary is the member `clip/<n>`. Absent when the controller plays none |
| `animatorCulling` | The culling mode of that `Animator` (`m_CullingMode`, Unity's `AnimatorCullingMode`) when it is not 0: 1 (`CullUpdateTransforms`) or 2 (`CullCompletely`). Absent for 0 (`AlwaysAnimate`) |
| `sortingLayer`, `sortingOrder`, `bounds` | As in a [stage](music-video-stage.md#2-contents), for a `MeshRenderer` or `SkinnedMeshRenderer` |

The controllers of the game's effects have no parameters, one layer and a state that plays one clip and never leaves it, so the form gives only that clip: the `Animator` plays it from the time the game activates the instance, at its own speed, again from its start when the clip binary says it loops (`loop`). The state is the default state of the layer's state machine (`m_DefaultState`): the engine starts each layer in its default state and does not take the transitions of the entry then, which it takes only when a transition enters the state machine, and nothing enters it again. (Unity 6.4 added `AnimatorController.evaluateEntryTransitionsOnStart`, for controllers that take the entry's transitions at the start; the game's controllers come from an older engine and do not store it.) Some controllers of the game have an entry whose first transition leads to another state, without conditions; the animator does not play that state. A controller without a layer, or whose default state has no motion, plays nothing.

How far into its clip an `Animator` is depends on its culling mode (`animatorCulling`), because the game keeps the renderers of an instance off from the time it builds the timeline until the clip of the timeline starts, and turns them off again when that clip ends. With 0 (`AlwaysAnimate`) or 1 (`CullUpdateTransforms`, which stops writing the transforms while none of the renderers below the `Animator` is seen, but not its time), the `Animator` is at the time since the game activated the instance: the player samples the clip at the time of the video, taking the timeline to be built when the video starts. (The game builds it when it loads the video, some time before the music starts, which nothing records; the player leaves that time out.) With 2 (`CullCompletely`), the `Animator` stands still while none of the renderers below it is seen: it stays at the start of its clip until the clip of the timeline turns them on, so the player samples it at the time since that clip started; it also stands still while no camera sees any of those renderers. The game sets no culling mode of its own and does not update, rebind or disable the animators of an instance: the mode is the one the prefab stores. It only sets the speed of some of them: to 0 while the video is paused, and back when it plays on. Every `Animator` of the game's effects stores 0.

### The component documents

Each document lists, in the order of [component documents](component-documents.md), the components of its scene of these classes:

| Class | What it is in the game |
|---|---|
| `ParticleSystem` | A particle system, with its modules as stored, except those that are off (below) |
| `ParticleSystemRenderer` | How its particles are drawn: the mode, the materials, the meshes and the order among the transparent renderers |
| `TrailRenderer` | A trail behind a moving node |
| `SpriteRenderer`, `SpriteMask` | A sprite, and a mask the particles of a renderer may be drawn inside or outside of |
| `BoxCollider`, `MeshCollider` | Shapes particles may collide with or enter as triggers |

and the `MonoBehaviour` components with the scripts the [stage form](music-video-stage.md#2-contents) lists, and with these:

| Script | What it does in the game |
|---|---|
| `Assembly-CSharp/Sekai.Core.Live.ParticleShaderSettings` | Adds a stream of custom data to the vertices of its particle renderer, whose first value is 1 for additive blending and 0 for alpha blending, which the game's particle shaders read |
| `Assembly-CSharp/Sekai.Core.Live.EffectDrawCameraSelectController` | Chooses the cameras that draw its node and all below it. It notes `_displayCameraLayerKind` when it starts, and at every frame where the value differs from the one it noted, as a clip changes it, puts them all on the layer of the main camera (0), of the second camera (1) or of both (2), and notes the value. The value it stores alone changes nothing, the instance starting on the layer of both |
| `Assembly-CSharp/Sekai.Core.Live.MaterialController.BrightnessMaterial` | Gives the materials of its renderer its intensity and texture offset at every frame, fields that clips animate |

An instance placed below a game object of a stage whose cameras a track of the stage's timeline chooses (a `StageObjDrawCameraSelectController` of the [stage form](music-video-stage.md#2-contents)) is drawn by the cameras that track chooses, since the track sets the layer of that game object and of all below it at every frame. The game does so in one video (0680), whose effects place a prefab below three such game objects of its stage.

A module of a particle system is a field of the `ParticleSystem` that is a structure with a field `enabled`, such as `NoiseModule`. The engine does not run a module that is off (`enabled` false), and its other fields do not change what the system does until something turns it on. In the game's effects only the curves of animation clips do: a curve whose binding (`m_ClipBindingConstant.genericBindings`) has the class 198 and, as `attribute`, the CRC-32 of the property path `<module>.enabled`, such as `SizeModule.enabled` or `EmissionModule.enabled`. So the documents leave out a module that is off unless an animation clip of the document binds such a curve to its switch; the clip may play on any game object of the effects, so the module is written in every particle system of the asset. The clips of the document are those of the tracks (the `clip` of a `LiveEffectClip` and the clips of animation tracks) and those the controllers play. **A module the document does not hold is off.** The other fields are written as stored, a module that is on, `InitialModule` and the fields that are not modules alike. The walk and the model file still read every field, so what a module left out refers to, such as the mesh of its shape, stays in the asset.

A component that stores no switch, such as a particle system, is enabled. The documents are of version 2: a listed component may refer to a game object or component of another scene, to a mesh or a material of the model file, to an object of the engine's own resources, such as the cube a particle renderer draws, and to an object of the document, such as a sprite; and its fields may hold bytes, such as the vertex streams of a particle renderer.

## 3. Sources

**Root objects:** every `MonoBehaviour` (class 114) whose script is `Unity.Timeline/UnityEngine.Timeline.TimelineAsset` and that a container lists under a path that contains `/live_pv/timeline/<id>/effect/`, compared without regard to case: the timelines that the [`music-video-timeline`](music-video.md#music-video-timeline) form leaves out. The form does not read game data tables.

**Walk:** as in the `music-video-timeline` form, starting at the timeline, except that a game object, or a component of one, is not read: it is written as §2 says, and the walk does not follow its references. The hierarchy of a game object of the bundle of the timeline becomes a scene. Then, for each scene in order, the animators and the listed components of its game objects name what the walk goes on with (§2): a game object of the same bundle adds its hierarchy as a scene, a mesh or a material joins the model file, and any other object joins the walk.

**Fields read:** all stored fields of every object the walk reaches, except those of shaders and scripts beyond their names, among them the bindings of the animation clips; of each shader that a material of the model file uses and that only the effects carry, the fields the [`shader-program`](shader-program.md#3-sources) form reads, and whether the container of its bundle lists it; the hierarchies, renderers, meshes, materials and textures of the scenes, as model files read them; the stored fields of the listed components; and the controller of every `Animator` of the scenes.

**Outcomes other than an asset:**

| Case | Result |
|---|---|
| A reference names an object that the version does not hold | The error of resolving it, `missing_object` |
| The walk reaches an object of a class other than those of §2 | Error `unsupported` |
| The document refers to a component of a game object of another bundle, or to a game object of another bundle that the container of that bundle does not list | Error `unsupported` |
| A listed component refers to a game object, or a component of one, of another bundle | Error `unsupported` |
| A controller has parameters, state machine behaviours, more than one layer or transitions from any state; or its default state has transitions, plays a blend tree, changes the speed, the start or the side of its clip, turns on foot IK (`m_IKOnFeet`), or loops otherwise than its clip | Error `unsupported` |
| An `Animator` names an object that is not a controller | Error `unsupported` |
| A controller does not hold what its layer or state names, such as its default state | Error `malformed` |
| An animation clip is one that clip binaries do not hold, or is malformed; a texture cannot be decoded | That error, as in the `music-video-timeline` form |
| The model file or a component document cannot be written | The error its page gives |
| A material names an object that is not a shader | `malformed` |

## 4. Container

The document is written as the `music-video-timeline` document is: UTF-8 JSON without insignificant whitespace, its keys in the order of that document, a reference to a scene with its keys in the order of the table of §2. The model file, the component documents, the shader documents, the images and the clips are written as their pages describe, the key `shaderProgram` after the keys every model file writes in a material's `extras.unity`, with the keys of the nodes written as the [stage form](music-video-stage.md#4-container) writes them. The walk visits the objects and the scenes in a fixed order, so the same timeline always gives the same bytes. There are no encoding parameters.

## 5. Correctness

The document holds the stored values of the timeline and its clips, the model file every game object, renderer, mesh and material of the hierarchies the effects place, and the component documents the stored fields of the particle systems, but for modules that are off and that no clip turns on, of their renderers and of the scripts, so a player that interprets them as the engine and the game do shows what the game shows. It does not reproduce the random numbers of the engine's particle systems, which the engine does not publish.

In the tests of `crates/sekai-moesekai` (`tests/music_video_effect.rs`) and `crates/sekai-convert` (`tests/model.rs`), objects built in memory check:

- the root rule: timelines by script under `/live_pv/timeline/<id>/effect/` in any case, which `music-video-timeline` leaves out, and neither the timelines of other parts, other scripts nor other classes;
- the members and their order;
- that the document does not enter the prefabs its clips place, writes them by their scene, writes a prefab of another bundle by its container path, and lists the clips the animators start with, the sprites particle systems draw and their textures, with the member `image/<n>`;
- that a hierarchy no clip places but a particle system refers to is a scene;
- the keys of the nodes, among them the culling mode of an animator other than 0, and that an animator plays the default state of its layer, not the state the first transition of its entry leads to;
- that a controller without a layer plays nothing, and that controllers with parameters, behaviours, several layers or a blend tree give `unsupported`;
- that a material keeps a shader its bundle embeds and names a shader of the engine in `engineShader`, and that the meshes and materials of particles are in the model file without a node;
- that a shader only the effects carry is the member `shader/<n>`, with the bytes the `shader-program` form gives for it, and that its material names it in `shaderProgram`; that a shader a container lists is named only; that a shader of a bundle whose container does not list it is a member; that a shader the `shader-program` form gives `unsupported` or `malformed` for has no member and no key, and the asset is produced; that a shader built for Metal alone is a member whose pass has empty `programs`; that a material whose shader is not a shader fails as `malformed`; that the shaders are numbered in the order of the materials, each once, and that a shader without a member takes no number;
- each reference of a component document of version 2, and that a component that refers to a game object of another bundle gives `unsupported`;
- that a module that is off is left out of the document unless a clip of the document binds a curve to its switch, while a module that is on and the fields that are not modules are written, and that the model file does not change;
- that the same timeline gives the same bytes.

On real bundles, the effects of every video of a version with the bundles they depend on are converted, and every material of their model files names a shader that the `shader-program` form takes, a member `shader/<n>` of the same asset, or a shader of the engine. In the version of Japan of December 2026 the members are `Universal Render Pipeline/Particles/Unlit`, `Universal Render Pipeline/Lit`, `Standard`, `Particles/Standard Unlit`, `Sekai/RankLive/UI/AlphaClip`, `Mobile/Particles/Multiply` and `Unlit/Transparent Cutout`, each with programs for OpenGL ES 3, and the same shader in two bundles gives the same document.

On real bundles, the form is run on the effects of every video of a version together with the bundles they depend on, and every asset that is not produced is explained. The model files pass the Khronos glTF Validator without errors. The components of every prefab are counted by class and script, and the references that leave a prefab by class and bundle, from the object documents of the same bundles, to check the lists of section 2; the controllers of every animator are reduced by an independent script, to check that each reduces.

That the native build and the WebAssembly build give the same bytes is checked on real bundles with the WebAssembly runner (`tools/wasm-runner`).

## 6. Version

| Version | Change |
|---|---|
| 1 | First version, for version 2 of [model files](model.md) and version 2 of [component documents](component-documents.md) |
| 2 | The shaders that only the effects carry are members `shader/<n>`, shader-program documents of version 1, and their materials name them in `shaderProgram`. The document of the timeline is still of version 1 |

A change to any of the above, or to a format the form uses, changes the version.
