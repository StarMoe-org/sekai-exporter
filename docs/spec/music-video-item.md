# Music video items

[中文](music-video-item.zh-CN.md)

The music items of the game's 3D music videos: the instruments, microphones and props the performers hold, such as guitars, a drum kit with its chair, keyboards, fans and umbrellas, each a model of its own that the game places with a performer and moves by the performer's timeline. Converter: `music-video-item` in `sekai-moesekai` (feature `music-video`).

## 1. Runtime

Moesekai's music video player, which plays the 3D music video of a song in a browser as the game does. Each entry of `characterInfos` of the [data of a video](music-video.md#music-video-data) lists the items of its performer in `musicItemInfos`, each an `id` and `useNonDefaultShader`. For the item `j` of the entry `i`, `i` counted over every entry, added performers included, the game (`Sekai.Live.CharacterNode.SetupAndBindMusicItem`):

- does nothing when the performer has no model in the video (`RuntimeMusicVideoData.Members[i]` is null), or when no track of the video's `character` [timeline](music-video.md#music-video-timeline) is named `MusicItem<i>_<j>` or `MusicItem<i>_<j>_MV`, with `i` and `j` in decimal without leading zeros;
- otherwise loads the prefab `item` of the bundle `live_pv/model/music_item/<id>`, the ID written with four digits (`Sekai.Core.MVDataLoader.LoadMusicItemModel`, `Sekai.AssetBundleNames.GetLiveMusicItemModelName`), and instantiates it below the node of the performers (`CharacterNode.Transform`) with the transform the prefab stores, without attaching it to a bone, and adds the script `Sekai.Core.MusicItemModel` to the instance (`Sekai.Live.ModelUtility.CreateMusicItemModel`). Two entries with the same ID get an instance each;
- scales the first active game object named `Position` below the root, the root included, to `(h, h, h)`, with `h` the height of the performer in centimetres divided by 100, as the performer's own `Position` (`MusicItemModel.SetScaleAdjust`);
- for every active game object named `PositionOffset`: when no active game object below it, itself included, has a `Sekai.Core.KeyboardAdjuster`, sets the `y` of its local position to the heel offset of the performer, and otherwise calls each of those active adjusters with it (`MusicItemModel.SetPositionAdjust`). The heel offset is the `y` of the local position of the performer's own `OffsetValue` when its entry has `isHeelOffset`, and 0 otherwise (`Sekai.Core.CharacterModel.SetupHeelOffset`). An adjuster moves its game object in Unity's frame: by `0.03 / (1 + e^(−50·heel))` up when the name of the game object contains `bottom`, and by the heel offset along `x` otherwise (`KeyboardAdjuster.AdjustHeelOffset`). An item without a `PositionOffset` is not moved;
- binds the tracks by name. A track named `MusicItem<i>_<j>`, animation or activation, binds to the root of the instance, and so does one named `MusicItem<i>_<j>_Opacity`; one named `MusicItem<i>_<j>_UvScroll` or `MusicItem<i>_<j>_ScaleOverride` binds to its `MusicItemModel`. When the timeline has a track named `MusicItem<i>_<j>_MV`, that track and `MusicItem<i>_<j>_Opacity` bind to the root of the instance too. Several tracks of one name all bind to it. The clips of the animation tracks, named `prop_<video>_…` in the game, are clips of the timeline, and their curves name the game objects of the item by the CRC-32 of their path below the root, such as `Position/PositionOffset/Root/Guitar`, and the fields of `MusicItemModel` (`opacity`, `m_Enabled`);
- puts every game object of the instance on the layer of the music video and sets the item's formation ID to `i`.

At every frame `MusicItemModel` draws the renderers of the instance, inactive ones included, as follows (`MusicItemModel.UpdateMaterial`). While the performers are hidden for a cut-in (`CharacterNode.OnSuppressSpringBoneUpdate`), every renderer is off. Otherwise, with `opacity` its field, 1 unless a clip sets it:

- `opacity ≤ 0`: every renderer is off;
- `opacity ≥ 1`: every renderer draws a material of the shader `Sekai/Live/Character/Toon` that holds the properties of the material it drew before, its first material (`Material.CopyPropertiesFromMaterial`), with `_Transparency` 0, and is drawn as the performers are, by the opaque passes of that shader;
- otherwise: the same with the shader `Sekai/Live/MusicItem/Toon` and `_Transparency` set to `opacity`. Its passes come from `Hidden/Sekai/Live/MusicItem/Toon` and are drawn after the transparent objects of the scene, at the same render pass event (450), the pass with the light mode `SekaiTransparentBase` and then that with `SekaiTransparentOutline` (`Sekai.Rendering.SekaiMusicItemRendererFeature`).

Unless the entry has `useNonDefaultShader`, every material of the item has `_CharacterId` set to `i`, by which the shader reads the lighting of that performer, the material of each renderer has `_CharacterReflectionOff` set from whether a reflection-off track names `i` (`MusicItemModel.UpdateReflection`), and every material has the scale and offset of `_MainTex` set from a clip of the `_UvScroll` track, `(1, 1)` and `(0, 0)` outside one. Inside a clip of the `_ScaleOverride` track, `Position` is scaled to `p · s / max(p_x, 1.5)`, `p` its scale before the clip and `s` the clip's scale, and gets back `p` after it. When the entry has `useNonDefaultShader`, the materials are not replaced and `opacity` is not read: the renderers keep the materials the prefab stores, are on unless hidden for a cut-in, have only the `_MainTex` of the `_UvScroll` track set, and get neither `_CharacterId` nor `_CharacterReflectionOff`; a material whose shader is not `Sekai/Live/Character/Toon`, `Sekai/Live/MusicItem/Toon` or `Sekai/Live/Stage/LightMap` gets the engine's error shader (`MusicItemModel.ValidateNonDefaultShaders`). The shaders are [shader programs](shader-program.md) of the bundle `shader/live`.

The player does the same with the assets of this form: it places an asset as the game places the prefab, applies the scale and the heel offset to the nodes of those names, binds the tracks of the timeline to the root of the model, and replaces and draws the materials as above, reading from the model file the properties a material copies.

The form gives one item as the game stores it. It does not resolve which video or performer uses it, place it, replace its materials or play a timeline.

## 2. Contents

The members are those of a [stage](music-video-stage.md#2-contents): `model`, the prefab as a [model file](model.md); `components`, its scripts that the player runs or reads, as a [component document](component-documents.md), absent when the prefab has none of them; and `texture/<n>`, the images of the model file.

The model file holds every game object of the prefab with the name it stores, which the game and the timeline find items by: the root `item`, the renderers (`Item` or `item` in most items), `Position`, `OffsetValue`, `PositionOffset`, `Root` and the bones and parts below it. Each material holds, in `extras.unity`, the shader the prefab stores and every property, which the game copies into the material it draws with: the shader is `Sekai/Live/Character/Toon` for an item drawn with the default shaders, and `Sekai/Live/Stage/LightMap` for some of the items drawn with their own. The textures the materials name are in the file, including those of an item that the game reads from the bundle of another item.

The component document lists the `MonoBehaviour` components with this script:

| Script | What it does in the game |
|---|---|
| `Assembly-CSharp/Sekai.Core.KeyboardAdjuster` | Moves its game object by the heel offset of the performer, as section 1 describes, when it is below a `PositionOffset`. It stores no fields |

`MusicItemModel` is not listed: the prefab does not store it, the game adds it. Neither is an `Animator`, which the key `animator` stands for: the root of every item of the game has one, without a controller, that the tracks drive.

The model file is written with the choices of a [camera decoration](music-video-camera-decoration.md#2-contents): a renderer whose mesh stores no vertices draws no mesh, a renderer of a mesh of the engine names its materials, and the vertex channels that glTF's attribute of their kind cannot hold are written as attributes of the application, as [model files](model.md) describe for a form that chooses so. Each node has the keys of a camera decoration (`animator`, `animatorController`, `sortingLayer`, `sortingOrder` and `bounds`) in its `extras`.

## 3. Sources

The root is a `GameObject` with a container path, compared without regard to case, of the form `…/live_pv/model/music_item/<bundle>/item.prefab`, with `<bundle>` one path segment. This is the prefab the game loads by name from the bundle. The other prefabs of the bundles are not roots, such as `item_trial.prefab`, `item_objectadjust.prefab` and `item_objectadjust_trial.prefab`, nor are the imported model files (`fbx/mdl_itm_<n>.fbx`), whose game objects are not part of `item`. The items of the streaming lives (`streaming_live/model/music_item/<id>`), which the music videos do not load, are not roots either. The game sets the layer of every game object of an item after it instantiates it, so the stored layers are not part of the asset.

The model file and the component document are read from the root as their pages describe, and their outcomes other than an asset are those of the two pages. The keys of the nodes give the errors of a [camera decoration](music-video-camera-decoration.md#3-sources). A material may name a texture of the bundle of another item, which is then part of the asset's sources and an image of its model file, so the asset needs no other asset.

## 4. Container

As the model file, the component document and the texture form describe, with the keys of the nodes written as the [stage form](music-video-stage.md#4-container) writes them. The asset of the bundle `live_pv/model/music_item/<id>` is named `live_pv/model/music_item/<id>/item`.

## 5. Correctness

The model file holds every game object, renderer, mesh and material of the prefab the game instantiates, with the values it stores, including every channel of the mesh, its bones and blend shapes, and the component document holds the adjusters of the parts, so a player that places the model, interprets the tracks and replaces the materials as the game does draws what the game draws.

In the tests of `crates/sekai-moesekai` (`tests/music_video_stage.rs`), objects built in memory check:

- the root rule: the prefab by path and class, and neither the other prefabs nor the model files, materials and images of the same bundles, nor the items of the streaming lives, nor the roots of the other model forms;
- that the nodes keep the names and the order of the game objects, and the materials their shader;
- that `KeyboardAdjuster` alone is listed, with the path of its game object, and that an item without one has no component document;
- that an animator with a controller gives `animatorController`, and that normals not of unit length are written as `_NORMAL`;
- that the same prefab gives the same bytes.

On real bundles, the form is run on every item of a version together with the bundles they depend on, and every asset that is not produced is explained. The model files pass the Khronos glTF Validator without errors. The sources of every asset are checked to lie in its own bundle or in `shader/live`, or else are explained, and the hierarchies, materials and components are compared with the object documents of the same bundles. For version 7.1.0.100 of the Japanese game, the 55 items give 55 assets: the sources of 51 lie in their own bundle and `shader/live`, and four (0027, 0043, 0053, 0054) also read textures from the bundle of another item (0025, 0002, 0003, 0009), as their serialized files name it. The other bundles that the manifest says an item depends on hold nothing the item names. No mesh of those items has normals off unit length or texture coordinates of other than two components, so the choice to write the attributes of the application leaves their files as they would be without it.

## 6. Version

| Version | Change |
|---|---|
| 1 | First version, for version 2 of [model files](model.md) |

A change to any of the above, or to a format the form uses, changes the version.
