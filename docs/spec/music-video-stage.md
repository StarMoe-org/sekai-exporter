# Music video stages

[中文](music-video-stage.zh-CN.md)

The stages the game's 3D music videos are performed on, and the decorations a video adds to its stage. Converter: `music-video-stage` in `sekai-moesekai` (feature `music-video`).

## 1. Runtime

Moesekai's music video player, which plays the 3D music video of a song in a browser as the game does. The [data of a video](music-video.md#music-video-data) names a stage and decorations (`stageInfo.id`, `stageInfo.stageDecorationInfos`), and the game instantiates one prefab for each (`Sekai.Core.MVDataLoader`, `Sekai.Live.StageNode`):

| What | Bundle | Prefab | Named |
|---|---|---|---|
| The stage, unless the video skips it (`skipBaseStageLoad`) | `live_pv/model/stage/<id>` | `stage` | `Stage` |
| Each decoration, in the order of the data | `live_pv/model/stage_decoration/<id>` | `decoration` | `StageDecoration0`, `StageDecoration1`, … |

An ID is written with at least four digits.

The player does the same with the assets of this form. With each model it:

- draws every renderer with the shader each of its materials names (a [shader program](shader-program.md)), in the order of the render queues, and orders the transparent ones as the engine does;
- binds the tracks of the video's `stage` [timeline](music-video.md#music-video-timeline) as the game does: an animation track named after a model moves the nodes below that model's root, through the animator of the root, and the other tracks bind to scripts of the models, a control group by the name of its node and the others by rules of their own;
- runs the scripts of the model at every frame (section 2);
- when the video replaces textures (`stageInfo.overrideTexture`), gives the properties `_MainTex`, `_ColorTex`, `_LightMapTex` and `_SubTex` of the materials the textures of the bundle `live_pv/model/stage_override_texture/<video id>`: a texture of that bundle replaces the texture of the same name (`Sekai.Core.StageFactory.OverrideTexture`). Those textures are assets of the [texture form](texture.md), and the name of a texture of a model is the name of its image in the model file.

The form gives one stage or one decoration as the game stores it. It does not resolve which of them a video uses, replace textures, or play a timeline.

## 2. Contents

| Role | Content |
|---|---|
| `model` | The prefab as a [model file](model.md) |
| `components` | Its scripts that the player runs or reads, as a [component document](component-documents.md). Absent when the prefab has none of them |
| `texture/<n>` | The `n`th image of the model file, counted from 0, in the form of the `image` member of the [texture form](texture.md). Roles appear in order of `n` |

The component document lists the `MonoBehaviour` components with these scripts:

| Script | What it does in the game |
|---|---|
| `Assembly-CSharp/Sekai.Core.ShaderProperty` | Gives the materials of its renderer the colour `_Color`, its `color` multiplied by its `intensity`, and the up axis of its node as `_YAxis`. With `autoDisableRenderer`, turns the renderer off while the alpha of that colour is at most 0.01 |
| `Assembly-CSharp/Sekai.Core.ShaderPropertyGroup` | Gives its `color` and its `intensity`, each when its override flag is set, to the shader properties it lists |
| `Assembly-CSharp/Sekai.Core.ShaderPropertyControlGroup` | Names the game objects (`groupTargets`) whose shader properties a colour or intensity track of the timeline sets. The track finds it by the name of its node |
| `Assembly-CSharp/Sekai.Core.LookAtAxis` | Turns its node towards the camera about one axis |
| `Assembly-CSharp/Sekai.Core.LiveMonitor` | Makes its renderer a screen of the stage: which picture it shows, and its tiling, brightness and fade |
| `Assembly-CSharp/Sekai.Core.CharacterAdjuster` | Scales its node by the height of the performer at the position `_formationId` |
| `Assembly-CSharp/Sekai.Core.Live.CopyTransform` | Moves its node with another: `target`, or the object of the scene named `parentNodeName`, such as the main camera |
| `Assembly-CSharp/Sekai.Core.Live.StageObjDrawCameraSelectController` | Marks the game object whose cameras a track of the timeline chooses |
| `Assembly-CSharp/Sekai.Rendering.PlanarReflection` | Marks the meshes below its node as the mirror of the stage's reflection |
| `Assembly-CSharp/Sekai.Rendering.WaterSurfaceController` | Marks the water surface a track of the timeline drives |

Two scripts of stages are not listed, because their fields refer to objects outside the prefab, which a component document cannot hold: `Sekai.Rendering.LensFlareSettings`, whose flare atlas is an object of another bundle, and `TMPro.TextMeshPro`, whose font and material are. Showing lens flares and text needs a later version of the form. An `Animator` is not listed either: the player needs to know only which game objects have one, which the key `animator` says, and its avatar is an object outside the prefab. One decoration of the game, that of `0769`, has animators that name a controller; it is an `AnimatorController` that holds no clip (`m_AnimationClips`) and no state machine behaviour (`m_StateMachineBehaviours`), so its states play no motion and run no script, and the animator moves its nodes only by the tracks of the timeline, as one without a controller does. Such a controller is passed over: the node has the keys of an animator without one. No other animator of the game's stages names a controller.

The other components of the game's stages are a `MeshCollider`, which draws nothing, and the `RectTransform` of a text, and the form carries neither. The stages hold no lights, cameras or particle systems.

The model file is written with these choices:

- A renderer whose mesh stores no vertices draws no mesh, as [model files](model.md) describe for a form that chooses so. A decoration may hold such a mesh, and the engine draws nothing for it.
- A renderer whose mesh is one of the engine's own names its materials (`extras.engineMesh.materials`), as model files describe for a form that chooses so. A decoration may draw the engine's plane, as a backdrop or behind a screen, and the player makes that mesh itself.
- Each node has these keys in its `extras`, beside those of every model file:

| Key | Value |
|---|---|
| `animator` | `true` when the game object has an `Animator`. Absent otherwise |
| `sortingLayer`, `sortingOrder` | `m_SortingLayer` and `m_SortingOrder` of the game object's `MeshRenderer` or `SkinnedMeshRenderer`. Each is absent when it is 0 |
| `bounds` | `{ "center": [x, y, z], "extent": [x, y, z] }`: the box a `SkinnedMeshRenderer` stores for its posed mesh (`m_AABB`), half its size along each axis in `extent`. It is in the frame of the game object the renderer's `m_RootBone` names, which is the root bone of the node's skin (`skin.extras.rootBone`), or of the node itself when `m_RootBone` is null. A renderer without bones has no skin, and its `m_RootBone` is null or its own game object (§3). Absent when the renderer names no mesh, or sets `m_UpdateWhenOffscreen` |

The engine binds an animation track to the `Animator` of the game object the track is bound to, so a track bound to a model whose root has none moves nothing; `animator` lets the player do the same. The engine's order of transparent renderers puts the sorting layer and the sorting order of a renderer before the render queue of its material and the distance from the camera to the centre of its box, and the engine leaves out a renderer whose box the camera does not see. For a `MeshRenderer` the box is that of the mesh, which the `POSITION` accessor gives. For a `SkinnedMeshRenderer` it is the stored box, unless the renderer sets `m_UpdateWhenOffscreen`: the engine then measures the posed mesh at every frame and the stored box says nothing, so the form leaves it out.

## 3. Sources

The root is a `GameObject` with a container path, compared without regard to case, of the form:

| Model | Container path |
|---|---|
| Stage | `…/live_pv/model/stage/<bundle>/stage.prefab` |
| Decoration | `…/live_pv/model/stage_decoration/<bundle>/decoration.prefab` |

`<bundle>` is one path segment. These are the prefabs the game loads by name from the bundles. The other prefabs of the bundles are not roots: the stage for virtual reality (`stage_vr.prefab`), a decoration for debugging (`decoration_for_debug.prefab`), the prefabs in subdirectories that the two are made of, and the imported model files (`.fbx`). The game sets the layer of every game object of a stage and of a decoration after it instantiates them, so the stored layers are not part of the asset.

The model file and the component document are read from the root as their pages describe, and their outcomes other than an asset are those of the two pages. In particular a listed script that refers to an object outside the prefab gives the error `unsupported`.

| Case | Result |
|---|---|
| An `AnimatorController` that an `Animator` names does not store `m_AnimationClips` or `m_StateMachineBehaviours` as arrays, a renderer does not store `m_SortingLayer` or `m_SortingOrder` as integers, a `SkinnedMeshRenderer` does not store `m_Mesh` or `m_UpdateWhenOffscreen`, or one whose box the node has (§2) does not store `m_RootBone`, `m_Bones` or a finite `m_AABB` | Error `malformed` |
| An `Animator` names a controller (`m_Controller`) that is not an `AnimatorController` without clips and state machine behaviours (§2), or the `m_RootBone` of a `SkinnedMeshRenderer` whose box the node has is not a game object of the prefab, or is another game object than its own while the renderer has no bones, so that the model file does not name the frame of the box | Error `unsupported` |

## 4. Container

As the model file, the component document and the texture form describe. The centre of `bounds` is written in the coordinates of model files, `(-x, y, z)`; its extent is as stored.

## 5. Correctness

The model file holds every game object, renderer, mesh and material of the prefab the game instantiates, with the values it stores, and the component document holds the fields of the scripts as stored, so a player that interprets them as the engine and the scripts do draws what the game draws. The keys of this form are fields of the renderers, as stored, that decide what the engine draws and in which order.

In the tests of `crates/sekai-moesekai` (`tests/music_video_stage.rs`), objects built in memory check:

- the root rule: the two prefabs by path and class, and neither the other prefabs and model files of the same bundles nor prefabs of the same name in other bundles;
- the members and their order, with and without listed scripts;
- `animator`, the sorting keys when they are and are not 0, and `bounds` with its mirrored centre, absent for a renderer without a mesh and for one that sets `m_UpdateWhenOffscreen`;
- that an animator whose controller has no clips and no state machine behaviours gives the same model file and component document as one without a controller, that a controller with a clip, with a state machine behaviour or of another class gives `unsupported`, and one that does not store its lists `malformed`, and that a renderer without bones keeps its box when its root bone is its own game object and gives `unsupported` when it is another game object or an object outside the prefab;
- that the listed scripts are written with their references to each other, that a script that is not listed may refer outside the prefab, and that a listed one that does gives `unsupported`;
- that a mesh without vertices draws nothing and adds no mesh, material or image;
- that a renderer of a mesh of the engine names its materials, which are in the file with their textures;
- that the same prefab gives the same bytes.

On real bundles, the form is run on every stage and decoration of a version together with the bundles they depend on, and every asset that is not produced is explained. The model files pass the Khronos glTF Validator without errors. The components of every prefab are counted by class and script from the object documents of the same bundles, with the references that leave the prefab, to check that the list of section 2 holds every script of a stage whose references stay inside it and that no animator has a controller other than one that animates nothing. The names of the textures of every `live_pv/model/stage_override_texture` bundle are compared with the image names of the stage and the decorations of its video, and with the file names of their container paths, which name their texture assets.

## 6. Version

| Version | Change |
|---|---|
| 1 | First version, for version 2 of [model files](model.md). Revision 1 converts the stages whose animators name a controller that animates nothing (§2), which revision 0 refused |

A change to any of the above, or to a format the form uses, changes the version.
