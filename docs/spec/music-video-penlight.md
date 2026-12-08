# Music video penlights

[中文](music-video-penlight.zh-CN.md)

The penlights of the audience in the game's 3D music videos: thousands of sticks of light in one mesh, which wave and change colour with the song. Converter: `music-video-penlight` in `sekai-moesekai` (feature `music-video`).

## 1. Runtime

Moesekai's music video player, which plays the 3D music video of a song in a browser as the game does. The [data of a video](music-video.md#music-video-data) names its penlights (`stageInfo.penlightInfo.id`), and the game loads the prefab `penlight` of the bundle `live_pv/model/penlight/<id>`, the ID written with at least four digits, and instantiates it below the node `Penlight` as `penlight` (`Sekai.Core.StageFactory.CreatePenlight`, `Sekai.Live.PenlightNode`). Then:

- the script `Sekai.Live.PenlightParameter` of the root, when it has one, replaces every child game object of the instance with `Color_00` to `Color_07`, each with a `Sekai.Live.PenlightColor` and an `Animator`, and `Anim_00` to `Anim_07`, each with a `Sekai.Live.PenlightAnimationKey` and an `Animator`, all with the default values of their fields;
- the tracks of the video's `penlight` [timeline](music-video.md#music-video-timeline) bind to the game objects of the instance by name: an animation track to the `Animator` of the game object, as for a [stage](music-video-stage.md#2-contents), and its curves set the fields of these scripts;
- at every frame `PenlightParameter` gives the material of its renderer the colours and animation keys of those game objects (`_ColorArray`, `_AnimationKey`) and its own fields (`_ViewThreshold`, `_ConsolidationRateY`, `_Intensity`, `_BloomSat`, the properties of the pattern and the keyword `_USE_PATTERN_TEXTURE`), and, once, the box of its renderer in the scene (`_Bounds`).

The shader of the material, `Sekai/Live/Brightness/FixedPenlight`, draws every stick from the vertices of the mesh alone: a vertex holds in its normal channel its offset from the base of its stick, not a direction, and in its colour a random number of its stick, its threshold of visibility and two indices into the values the script gives. It reads no time: the timeline decides every movement.

The player does the same with the assets of this form. As with a [stage](music-video-stage.md#1-runtime), it draws the renderer with the shader its material names, binds the tracks of the timeline and runs the script of the model (section 2) at every frame.

The form gives the penlights as the game stores them. It does not resolve which video uses them or play a timeline.

## 2. Contents

The members are those of a [stage](music-video-stage.md#2-contents): `model`, the prefab as a [model file](model.md); `components`, its scripts that the player runs or reads, as a [component document](component-documents.md), absent when the prefab has none of them; and `texture/<n>`, the images of the model file.

The component document lists the `MonoBehaviour` components with this script:

| Script | What it does in the game |
|---|---|
| `Assembly-CSharp/Sekai.Live.PenlightParameter` | Replaces the children of its game object and gives its material their values and its own at every frame, as section 1 describes |

The scripts of the stored children, `PenlightColor` and `PenlightAnimationKey`, are not listed: the game replaces them before it runs them, with the default values of their fields. The references of `PenlightParameter` to them (`penlightColors`, `animationKeys`) are written as references to unlisted components. An `Animator` is not listed either: the key `animator` says which game objects have one.

The model file is written with the choices of a [stage](music-video-stage.md#2-contents): a renderer whose mesh stores no vertices draws no mesh, and a renderer of a mesh of the engine names its materials. The vertex channels that glTF's attribute of their kind cannot hold are written as attributes of the application, as [model files](model.md) describe for a form that chooses so: the normals of the penlights, which are offsets, are written as `_NORMAL`, and a mesh may store a set of texture coordinates of four components, which the shader does not read. Each node has the keys of a stage and of a [camera decoration](music-video-camera-decoration.md#2-contents) (`animator`, `animatorController`, `sortingLayer`, `sortingOrder` and `bounds`) in its `extras`.

The game's penlights draw one mesh with one material. A prefab that holds nothing but its root, as the game stores for the videos without penlights, gives a model file of one node without a mesh, the asset's only member.

## 3. Sources

The root is a `GameObject` with a container path, compared without regard to case, of the form `…/live_pv/model/penlight/<bundle>/penlight.prefab`, with `<bundle>` one path segment. This is the prefab the game loads by name from the bundle. The other prefabs of the bundles are not roots, such as `penlight_00.prefab`, nor are the imported model files (`.fbx`). The game sets the layer of every game object of the penlights after it instantiates them, so the stored layers are not part of the asset.

The model file and the component document are read from the root as their pages describe, and their outcomes other than an asset are those of the two pages. The keys of the nodes give the errors of a [camera decoration](music-video-camera-decoration.md#3-sources).

## 4. Container

As the model file, the component document and the texture form describe, with the keys of the nodes written as the [stage form](music-video-stage.md#4-container) writes them.

## 5. Correctness

The model file holds every game object, renderer, mesh and material of the prefab the game instantiates, with the values it stores, including every channel of the mesh, and the component document holds the fields of the script as stored, so a player that interprets them as the engine, the shader and the script do draws what the game draws.

In the tests of `crates/sekai-moesekai` (`tests/music_video_stage.rs`), objects built in memory check:

- the root rule: the prefab by path and class, and neither the other prefabs nor the model files of the same bundles;
- that `PenlightParameter` alone is listed, with its references to the scripts of the children;
- that a mesh whose normals are not of unit length writes them as `_NORMAL`, and one whose normals are writes them as `NORMAL`;
- that an animator with a controller gives `animatorController`;
- that a prefab of its root alone gives one node and no other member;
- that the same prefab gives the same bytes.

On real bundles, the form is run on the penlights of every video of a version together with the bundles they depend on, and every asset that is not produced is explained. The model files pass the Khronos glTF Validator without errors. The components of every prefab are counted by class and script from the object documents of the same bundles, and the length of every normal and the channels of every mesh are measured, to check sections 1 and 2.

## 6. Version

| Version | Change |
|---|---|
| 1 | First version, for version 2 of [model files](model.md) |

A change to any of the above, or to a format the form uses, changes the version.
