# Music video camera decorations

[中文](music-video-camera-decoration.zh-CN.md)

The decorations the game's 3D music videos put in front of the camera: frames, overlays and other models that stay on the picture while the camera moves. Converter: `music-video-camera-decoration` in `sekai-moesekai` (feature `music-video`).

## 1. Runtime

Moesekai's music video player, which plays the 3D music video of a song in a browser as the game does. When the [data of a video](music-video.md#music-video-data) says it has a camera decoration (`cameraInfo.hasCameraDecoration`), the game loads the prefab `decoration` of the bundle `live_pv/model/camera_decoration/<video id>`, the ID written with at least four digits and with six for a cut-in, and instantiates it as `CameraDecoration` (`Sekai.Core.Setup3DUtility.CameraFactory`, `Sekai.Live.CameraNodeBase`). It adds the script `Sekai.CameraDecoration` to the instance, which:

- makes it a child of the main camera, 0.15 in front of it, without rotation;
- at every frame scales it by `0.15 · tan(f / 2)` on each axis, where `f` is the vertical field of view of the camera, narrowed back to that of a 16:9 picture when the screen is narrower (`Sekai.Core.SekaiCameraAspect.CalculateInvertVerticalFov`). From −1 to 1 on its `y` axis, the decoration then covers the height of a 16:9 picture.

The game puts every game object of the decoration on the layer of camera props, which the passes of the main camera leave out. The decoration is drawn after the post-processing of the picture, on a cleared depth, its opaque renderers (render queues up to 2500) before the transparent ones, with the passes of its shaders that name no light mode, and the fade of the picture is drawn over it (`Sekai.Rendering.SekaiAfterPostProcessRenderPass`). During a clip of an `EnablePostEffectToCameraDecorationTrack` it is drawn with the scene instead, before the post-processing. The tracks named `CameraDecoration`, which the video's `stage` [timeline](music-video.md#music-video-timeline) holds, bind to the root of the instance.

The player does the same with the assets of this form. As with a [stage](music-video-stage.md#1-runtime), it draws every renderer with the shader each of its materials names, binds the tracks of the timeline and runs the scripts of the model (section 2) at every frame.

The form gives one camera decoration as the game stores it. It does not resolve which video uses it, place it in front of a camera, or play a timeline.

## 2. Contents

The members are those of a [stage](music-video-stage.md#2-contents): `model`, the prefab as a [model file](model.md); `components`, its scripts that the player runs or reads, as a [component document](component-documents.md), absent when the prefab has none of them; and `texture/<n>`, the images of the model file.

The component document lists the `MonoBehaviour` components with the scripts the [stage form](music-video-stage.md#2-contents) lists, and with this one:

| Script | What it does in the game |
|---|---|
| `Assembly-CSharp/Sekai.CameraDecoration` | Places its node in front of the main camera and scales it, as section 1 describes. It stores no fields: the camera it follows is not serialized. The game adds one to the root of every camera decoration it loads, so the player does so too; one decoration of the game also stores one on its root, which scales it the same way |

As in a stage, `TMPro.TextMeshPro` is not listed, because its font and material are objects of other bundles, which a component document cannot hold. The game binds the texts named `TextOverwrite<n>` to the tracks of the timeline by name; showing them needs a later version of the form. Neither is an `Animator`, which the key `animator` stands for.

The other components of the game's camera decorations are a `ParticleSystem` with its `ParticleSystemRenderer` in two decorations, a legacy `Animation` without clips in one, a `MeshCollider`, which draws nothing, and the `RectTransform` of a text. The form carries none of them: the particles need the particle systems of the video's effects, which are not part of this form.

The model file is written with the choices of a stage: a renderer whose mesh stores no vertices draws no mesh, and a renderer of a mesh of the engine names its materials. The vertex channels that glTF's attribute of their kind cannot hold are written as attributes of the application, as [model files](model.md) describe for a form that chooses so. Each node has the keys of a [stage](music-video-stage.md#2-contents) (`animator`, `sortingLayer`, `sortingOrder` and `bounds`) in its `extras`, and this one:

| Key | Value |
|---|---|
| `animatorController` | `true` when the game object's `Animator` names a controller (`m_Controller`). Absent otherwise |

The form does not carry the controller. Two decorations of the game have one, which plays a clip of its own on its nodes; the key lets the player know what it leaves out, while the decoration is still drawn and moved by the tracks of the timeline.

In the decoration of video 0344, no renderer names a mesh: the mesh filters of its four `MeshRenderer` components name none, and its bundle holds none. The engine draws nothing for them, so its model file has nodes alone, without meshes or materials (see [model files](model.md)). A few other decorations have such a renderer beside those that draw.

## 3. Sources

The root is a `GameObject` with a container path, compared without regard to case, of the form `…/live_pv/model/camera_decoration/<bundle>/decoration.prefab`, with `<bundle>` one path segment. This is the prefab the game loads by name from the bundle. The other prefabs of the bundles are not roots, such as `dessolve_024.prefab`, `text_024.prefab` and `decoration_sub.prefab`, nor are those in subdirectories or the imported model files (`.fbx`). The game sets the layer of every game object of the decoration after it instantiates it, so the stored layers are not part of the asset.

The model file and the component document are read from the root as their pages describe, and their outcomes other than an asset are those of the two pages. In particular a listed script that refers to an object outside the prefab gives the error `unsupported`. The keys of a stage give the errors of the [stage form](music-video-stage.md#3-sources), except that an `Animator` that names a controller gives the key `animatorController` rather than an error.

## 4. Container

As the model file, the component document and the texture form describe, with the keys of a stage written as the [stage form](music-video-stage.md#4-container) writes them.

## 5. Correctness

The model file holds every game object, renderer, mesh and material of the prefab the game instantiates, with the values it stores, and the component document holds the fields of the scripts as stored, so a player that interprets them as the engine and the scripts do draws what the game draws, except for the particles, the texts and the clips of the two controllers, which section 2 names.

In the tests of `crates/sekai-moesekai` (`tests/music_video_stage.rs`), objects built in memory check:

- the root rule: the prefab by path and class, and neither the other prefabs of the same bundles, a prefab of the same name in a subdirectory, nor the decorations of stages;
- that the scripts of a stage and `Sekai.CameraDecoration` are listed in the order of the nodes, and that a stage does not list the latter;
- that the nodes have the keys of a stage, and that an animator with a controller gives `animatorController` where a stage fails with `unsupported`;
- that a mesh whose normals are not of unit length writes them as `_NORMAL`, where a stage writes the same mesh as before.

On real bundles, the form is run on every camera decoration of a version together with the bundles they depend on, and every asset that is not produced is explained. The model files pass the Khronos glTF Validator without errors. The components of every prefab are counted by class and script from the object documents of the same bundles, with the references that leave the prefab and the animators that name a controller, to check section 2.

## 6. Version

| Version | Change |
|---|---|
| 1 | First version, for version 2 of [model files](model.md) |

A change to any of the above, or to a format the form uses, changes the version.
