# 音乐视频

[English](music-video.md)

游戏的 3D 音乐视频：每个视频有一份数据，说明由谁在哪个舞台上表演；还有若干时间轴，说明表演者、相机与灯光在每一时刻做什么。转换器：`sekai-moesekai` 中的 `music-video-data` 与 `music-video-timeline`（feature `music-video`）。

## 1. 运行时

Moesekai 的音乐视频播放器，它在浏览器中按游戏的方式播放一首歌的 3D 音乐视频。对一个视频，它读取数据，加载表演者的模型（[服装模型](costume.zh-CN.md)）、舞台及其布景的模型（[音乐视频舞台](music-video-stage.zh-CN.md)）、相机前面的装饰（[镜头装饰](music-video-camera-decoration.zh-CN.md)）、荧光棒（[荧光棒](music-video-penlight.zh-CN.md)）、表演者手持的乐器与道具（[道具](music-video-item.zh-CN.md)）与特效（[特效](music-video-effect.zh-CN.md)），以及这些模型的材质的着色器（[着色器程序](shader-program.zh-CN.md)），并跟着歌曲的音频播放各时间轴：每一帧在播放位置求值每条轨道，并按引擎的方式应用动画 clip 的曲线。

游戏把一个视频放在若干资源包里，各按名称加载（`Sekai.AssetBundleNames`）。视频 `id` 的数据是资源包 `live_pv/mv_data/<id>` 中的资产 `data`，它的每条时间轴是某个资源包 `live_pv/timeline/<id>/<part>` 中的资产 `timeline`。part 有 `character`、`camera`、`light`、`stage`、`effect` 与 `penlight`；cut-in（游戏在另一个视频播放期间显示的视频）还有 `cutin`。ID 写成四位数字，cut-in 写成六位；一首歌的主视频以这首歌的 ID 为 ID。某个 part 没有资源包的视频，播放视频 `0001` 的那个 part。

这两种形式按游戏存储的样子给出数据与时间轴。它们不播放时间轴，不把数据中的名称解析为模型，也不把视频与列出歌曲的游戏数据表关联。

## 2. 内容

### music-video-data

一个成员：

| 角色 | 内容 |
|---|---|
| `data` | 一个 JSON 文档，扩展名 `json` |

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

文档是一个对象，按存储顺序保存 `MusicVideoData` 对象的每个序列化字段，但不含每个 `MonoBehaviour` 都有的四个字段：`m_GameObject`、`m_Enabled`、`m_Script` 与 `m_Name`。字段名与值的写法同 [`scenario`](scenario.zh-CN.md#2-内容) 形式，每个值按文件为其字段存储的类型写出。引擎把脚本的 `bool` 字段存为 8 位整数，因此开关是数 0 或 1，而不是 `true` 或 `false`。

| 键 | 值 |
|---|---|
| `id` | 视频的 ID |
| `name` | 制作者给视频起的名称 |
| `characterInfos` | 表演者，舞台上每个站位一项（见下） |
| `stageInfo` | 舞台：其 `id`、观众的应援棒（`penlightInfo.id`）、装饰物（`stageDecorationInfos`，各为一个 `id`），以及舞台显示内容的各个开关 |
| `cameraInfo` | 相机的设置，例如视频是否使用第二台相机（`useSubCamera`） |
| `postEffectInfo` | 后处理效果的设置 |
| `cutinInfo` | `ChildIds`：该视频各 cut-in 的 ID。`ParentId`：对 cut-in 而言，是显示它的那个视频的 ID；有些 cut-in 的数据里为 0 |

`characterInfos` 的一项：

| 键 | 值 |
|---|---|
| `id` | 游戏角色：1 至 26 是游戏的各个角色，27 至 31 是初音未来在其余五个单元中各自的形象（`Sekai.DeckUtility`） |
| `body`、`face`、`headOptional` | 表演者在这个视频中穿戴的身体、脸部与头部饰品，各为其资源包在该类目录之下的名称，例如 `01/9001`。空字符串表示这一部件由游戏给该游戏角色穿的服装决定 |
| `colorVariation`、`headOptionalColorVariation` | 身体与头部饰品的颜色变体的名称，或空字符串 |
| `prefabType` | 视频使用的身体模型（`ModelPrefabType`）：0 默认，1 坐姿，2 持吉他 |
| `motionInfo` | `motionType`（`MotionType`：0 单一，1 按性别，2 专属，3 按性别专属）与 `uniqueCharacterIds`。`motionType` 为 1 时，表演者的轨道按实际表演的游戏角色的体型命名：`Character<n>_Male` 或 `Character<n>_Female` |
| `musicItemInfos` | 表演者手持的物件，例如乐器：每项为一个 `id` 与 `useNonDefaultShader`，即[道具](music-video-item.zh-CN.md) |
| `isInsertCharacter` | 视频在主要表演者之外加入的表演者为 1，主要表演者为 0。加入的表演者，其轨道名为 `Character<n>_insert`，`n` 在加入的表演者当中计数 |
| `isHeelOffset`、`defaultHeelOffset`、`useHairShadow`、`disinheritCharacterInfo`、`isLoadInActive`、`isUseSpringBoneController` | 游戏加载表演者时读取的值 |

本形式不解释这些值。给表演者穿戴服装的读取者按游戏的方式拼出资源包名（`Sekai.AssetBundleNames`）：某个游戏角色的身体 `<body>` 是资源包 `live_pv/model/characterv2/body/<body>/<figure>`，`<figure>` 为该游戏角色的体型，其胸围尺寸不为 `none` 时后接 `_` 与胸围尺寸；脸部 `<face>` 是 `live_pv/model/characterv2/face/<face>`；头部饰品 `<headOptional>` 是 `live_pv/model/characterv2/head_optional/<headOptional>`，它不存在时为 `live_pv/model/character/` 之下的同名资源包。这些资源包中的模型即[服装模型](costume.zh-CN.md#costume-model)。

### music-video-timeline

| 角色 | 内容 |
|---|---|
| `timeline` | 文档（见下），扩展名 `json` |
| `texture/<n>` | 文档中第 `n` 个对象这张贴图的图像，同 [`texture`](texture.zh-CN.md) 形式 |
| `clip/<n>` | 第 `n` 个对象这个动画 clip，写成 [clip 二进制](clip-binaries.zh-CN.md)，扩展名 `bin` |
| `bytes/<sha256>` | 大于 4096 字节的字节载荷，扩展名 `bin`，同 [`scenario-prefab`](scenario-prefab.zh-CN.md#2-内容) 形式 |

`timeline` 成员在最前，其后是按对象顺序排列的贴图与 clip，最后是按文档首次指明顺序排列的载荷。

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

文档的写法与 `scenario-prefab` 文档相同，键与字段值都一样，`format` 为 `"music-video-timeline"`，版本 1：`objects` 先列时间轴，再按遍历（§3）到达的顺序列出它到达的每个对象；指向文档中对象的引用写作 `{"$ref": n}`，`n` 为其在 `objects` 中的位置，空引用写作 `null`。与数据一样，每个值按文件存储的类型写出：脚本的 `bool` 字段（例如 `m_Muted`）与 `m_Enabled` 是 8 位整数，写作 0 或 1；引擎存为 `bool` 的字段（例如 `m_HasGenericRootTransform`）写作 `true` 或 `false`。一个对象在文档中有什么，取决于它的类：

| 类 | 在文档中 |
|---|---|
| `MonoBehaviour`（114） | 全部存储字段。时间轴、它的轨道以及保存片段内容的对象都属于这个类 |
| `AnimationClip`（74） | `member`，即 `clip/<n>`，以及成员所保存的字段以外的存储字段；成员保存的是 `m_MuscleClip`、`m_ClipBindingConstant`、`m_MuscleClipSize`、`m_Events` 与旧式表示的各曲线列表 |
| `Texture2D`（28） | 持有图像时有 `member`，即 `texture/<n>`；以及除 `image data` 与 `m_StreamData` 之外的存储字段 |
| `Texture3D`（117） | 全部存储字段。`image data` 是一个字节载荷：引擎存储的体素，其尺寸为 `m_Width`、`m_Height` 与 `m_Depth`，格式为 `m_Format`，即引擎 `GraphicsFormat` 的一个值，而不是二维贴图的 `TextureFormat`。体素先沿 x，再沿 y，最后沿 z 排列。游戏时间轴中的查找表只有一级（`m_MipCount` 为 1），格式有两种：8，即 `R8G8B8A8_UNorm`，每个体素四个 8 位分量；48，即 `R16G16B16A16_SFloat`，四个 16 位浮点分量 |
| `Material`（21） | 全部存储字段 |
| `MonoScript`（115）、`Shader`（48） | 只列名称，没有 `fields` |

对象里存的就是引擎与游戏存储的内容，本形式不加解释：

- 时间轴在 `m_Tracks` 中保存顶层轨道。轨道在 `m_Clips` 中保存片段，在 `m_Children` 中保存它之下的轨道，在 `m_Parent` 中指向包含它的轨道或时间轴，并由 `m_Muted` 关闭。
- `m_Clips` 的每个片段给出以秒计的开始时刻与时长（`m_Start`、`m_Duration`）；它从内容的何处开始、内容以多快的速度运行（`m_ClipIn`、`m_TimeScale`）；它如何与相邻片段混合、轨道在它之前和之后保持什么（`m_EaseInDuration`、`m_BlendInDuration`、`m_PreExtrapolationMode`、`m_PostExtrapolationMode` 等）；并在 `m_Asset` 中指向保存其内容的对象。
- `AnimationTrack` 播放动画 clip：它每个片段的内容是一个 `AnimationPlayableAsset`，后者的 `m_Clip` 即 `AnimationClip`。`ActivationTrack` 在它的某个片段播放期间显示一个对象。其他轨道及其片段的对象是游戏的脚本，例如 `Sekai.Core.Live.WaterEyeTrack` 及其 `WaterEyeClip`，保存游戏所应用的值。
- 时间轴不保存它的轨道驱动什么。游戏按轨道的名称（`Sekai.Core.Setup3DUtility.TimelineTrackNames`）把每条轨道绑定到场景中的一个对象，例如第一名表演者是 `Character0`；没有对象与之对应的轨道，绑定到场景的根（`Sekai.Live.TimelineNode`）。动画 clip 用其绑定的哈希指明它在该对象之下驱动什么。
- 游戏把一个视频的各时间轴一起播放，与歌曲的音频同步。

## 3. 来源

### music-video-data

**根对象：**脚本为 `Assembly-CSharp/Sekai.Core.MusicVideoData`、且容器把它列在包含 `/live_pv/mv_data/` 的路径下（不区分大小写比较）的每个 `MonoBehaviour`（类 114）。本形式不读游戏数据表。

**读取的字段：**根对象的全部序列化字段。

**文档以外的结果：**

| 情况 | 结果 |
|---|---|
| 某个字段保存引用、map、字节数组或不是 UTF-8 的字符串 | 错误 `unsupported` |
| 某个浮点字段不是有限数 | 错误 `malformed` |

### music-video-timeline

**根对象：**脚本为 `Unity.Timeline/UnityEngine.Timeline.TimelineAsset`、且容器把它列在包含 `/live_pv/timeline/<id>/<part>/` 的路径下、其中 `<part>` 不是 `effect`（不区分大小写比较）的每个 `MonoBehaviour`（类 114）。本形式不读游戏数据表。

`effect` 这个 part 的时间轴不是本形式的资产：它引用粒子系统、网格与游戏对象，这些属于另一种形式 [`music-video-effect`](music-video-effect.zh-CN.md)。

**遍历：**同 [`scenario-prefab`](scenario-prefab.zh-CN.md#3-来源) 形式。从时间轴开始，遍历按引用首次出现的顺序访问每个对象一次：对象的字段按存储顺序读取，每个能解析为某个资源包中对象的引用把该对象加到末尾，已列出的除外。遍历读取每个存储字段，包括成员保存、文档略去的那些，例如动画 clip 的绑定，它们指明所驱动的脚本。遍历不跟随着色器与脚本的引用。时间轴可以到达其他资源包的对象：材质指明它的着色器，后者在着色器的资源包里。

**读取的字段：**遍历到达的每个对象的全部存储字段；着色器与脚本只读名称。

**文档以外的结果：**

| 情况 | 结果 |
|---|---|
| 引用指向该版本中不存在的对象 | 解析它时的错误 `missing_object` |
| 遍历到达的某个对象不属于 §2 所列的类 | 错误 `unsupported` |
| 某个动画 clip 是 clip 二进制不能保存的，或格式错误 | 该错误，同 [clip 二进制](clip-binaries.zh-CN.md#3-来源)。该资产没有文档：缺了任何一个 clip 的时间轴都不写出 |
| 贴图无法解码 | 该错误，同 `texture` 形式 |
| `m_StreamData` 或 `m_Resource` 指明的字节超出其资源文件 | 错误 `malformed` |

## 4. 容器

`data` 成员是成品字节，即第 2 节所述的 UTF-8 JSON 文件。`timeline` 文档是不含无意义空白的 UTF-8 JSON，键的顺序同 `scenario-prefab` 文档；遍历按固定顺序访问对象，因此同一时间轴总是给出相同的字节。图像的编码同 `texture` 形式，clip 的写法见 [clip 二进制](clip-binaries.zh-CN.md#4-容器)。没有编码参数。

## 5. 正确性

文档保存对象的存储值而不加解释，因此相对于游戏所读的内容是完整的；动画 clip 保留引擎求值的每一个字。clip 二进制、贴图与对象图的文档，分别即 [clip 二进制](clip-binaries.zh-CN.md#5-正确性)、`texture` 形式与 `scenario-prefab` 形式的结果，它们各有自己的检查。

资源包构建时为每个容器条目记录加载它会加载的对象：条目的 `preloadIndex` 与 `preloadSize` 在资源包 `m_PreloadTable` 中选出的一段。遍历给出的就是这一段，但这一段中没有被段内任何对象的存储字段引用的对象除外；时间轴可以带有这样的对象：构建中没有其脚本的轨道，其字段没有存下来，它的片段就属于这种情况；还有只被那张表指到的动画 clip。游戏同样到达不了它们。这一段中由另一个资源包持有的对象，会带上那个资源包里它的容器条目所列的对象：`character` part 的时间轴可以播放同一视频 `camera` part 的动画 clip，而这个 clip 的绑定指向那个资源包里的脚本。对一个版本的每条时间轴比较这两个集合，可以用构建结果检查遍历。

在真实资源包上，转换一个版本的每个视频之后，每个文档与每个 clip 二进制都与本规格的一个独立实现所给出的结果比较，该实现从同一批资源包的[对象文档](object-documents.zh-CN.md)出发：文档逐值比较，二进制逐字比较。

`crates/sekai-moesekai` 的测试（`tests/music_video.rs`）用内存中构造的对象检查：

- 根规则：`/live_pv/mv_data/` 下按脚本认定的数据；任意大小写的 `/live_pv/timeline/<id>/<part>/` 下按脚本认定的时间轴，而不是 `effect` 这个 part 的时间轴、其他位置的时间轴、其他脚本或其他类；
- 数据的文档：按存储顺序的字段，不含每个 `MonoBehaviour` 都有的四个字段，以及 §3 的各种结果；
- 一条时间轴的文档，它带一条动画轨道、其片段及片段所指的动画 clip、游戏脚本的一条轨道与一个片段、一个材质及其着色器、一张二维贴图与一张三维贴图：遍历与成员的顺序、各类保留的字段，以及 clip 的二进制；
- 其他类的对象给出 `unsupported`，clip 二进制不能保存的 clip 使资产以该错误失败，指向缺失对象的引用给出 `missing_object`；
- 同一时间轴两次给出相同的字节。

原生构建与 WebAssembly 构建给出相同的字节，这一点在真实的资源包上用 WebAssembly 运行器（`tools/wasm-runner`）检查；持续集成中的比较尚在计划中。

## 6. 版本

`music-video-data` 与 `music-video-timeline`：版本 1。上述任何内容的改动，或它们所用格式的改动，都会改变版本。
