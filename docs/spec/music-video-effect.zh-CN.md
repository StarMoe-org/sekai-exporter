# 音乐视频特效

[English](music-video-effect.md)

游戏 3D 音乐视频的特效：粒子、光束、闪光，以及视频按其 `effect` 部分的时间轴短暂显示的其他对象。转换器：`sekai-moesekai` 中的 `music-video-effect`（feature `music-video`）。形式版本：2。

## 1. 运行时

Moesekai 的音乐视频播放器，它在浏览器中按游戏的方式播放一首歌的 3D 音乐视频。视频 `id` 的特效是资源包 `live_pv/timeline/<id>/effect` 的时间轴 `timeline`（与视频的其他[时间轴](music-video.zh-CN.md#music-video-timeline)一起播放），以及其片段所放置的预制体，它们在同一个资源包中（`Sekai.Live.LiveEffectTimelineManager`、`Sekai.Live.TimelineNode`）。

特效轨道是 `LiveEffectTrack`。游戏与其他时间轴一样按轨道名称绑定它：名为 `MainCamera` 的轨道绑定到主相机的根，`Character<n>` 与 `Character<n>_insert` 绑定到一名演出者，舞台布景的名称（`StageDecoration<n>`）绑定到该布景，`SubCamera` 绑定到第二台相机，其他轨道绑定到游戏在视频根下建立的节点 `Effect`。轨道的片段之间不混合，其内容从开头起、以正常速度播放。片段的内容是 `LiveEffectClip`，它在 `template` 中存有所放置的预制体（`prefab`）、放在绑定对象之下哪个节点下（`parentNodeName`），以及它自己的动画片段（`clip`，可以为空）。对每个片段，游戏：

- 建立时间轴时，实例化预制体，把实例的每个游戏对象放到主相机与第二台相机都绘制的层（`LiveMV`）上，把其中每个粒子系统的随机种子设为 0，关掉其渲染器，并激活其根（游戏几乎每个预制体存储时根都不活动）。因此预制体所存的层不是资产的一部分。预制体中的 `Animator` 此时开始播放其控制器；
- 时间轴开始时，把实例设为绑定对象的子节点，或者 `parentNodeName` 在绑定对象之下找到的节点的子节点，保持预制体为其根所存的位置、旋转与缩放。`parentNodeName` 按 `/` 拆开后，第一段在绑定对象之下任意深度找节点，取深度优先顺序中的第一个；之后每一段是前一个节点的子节点；
- 片段开始时，打开渲染器，并把每个粒子系统模拟到片段开始后经过的时间，再播放它；
- 每一帧，在片段开始后经过的时间上对 `clip` 采样，经由实例根上的 `Animator`，没有时用其下的第一个；预制体没有 `Animator` 时，游戏在根上加一个；
- 片段结束时，关掉渲染器：特效立即消失。

因此，一个特效在其片段开始后 `t` 时刻的状态，是其粒子系统以种子 0 从开始模拟 `t` 秒后的状态，以及其 `clip` 在 `t` 时的状态。时间轴的其他轨道有：组轨道、标记轨道；动画轨道（游戏把它们绑定到节点 `Effect`，该节点没有 `Animator`，所以它们在那里什么也不动）；以及游戏脚本的轨道，例如舞台的水面（`Sekai.Core.Live.WaterSurfaceTrack`）与演出者倒影的颜色（`Sekai.Core.Live.CharacterReflectionColorBlendTrack`）。

播放器用本形式的资产做同样的事：按游戏的方式绑定轨道，把模型文件的各个场景放在其节点下，用组件文档所指的材质与网格模拟并绘制其中的粒子系统，用其他渲染器每个材质所指明的着色器（[着色器程序](shader-program.zh-CN.md)）绘制它们，并对片段采样。材质指明的着色器，或是某个[着色器程序](shader-program.zh-CN.md)；或是只有特效携带的着色器，其着色器程序文档此时是资产的一个成员（第 2 节）；或是没有任何程序携带的着色器（例如引擎的着色器），后者由播放器换成自己的着色器。

本形式按游戏存储的样子给出一个视频的特效。它不模拟粒子，不解析轨道绑定到哪个对象，也不播放时间轴。

## 2. 内容

| 角色 | 内容 |
|---|---|
| `timeline` | 文档（见下文），扩展名 `json` |
| `model` | 特效所放置或指向的游戏对象层级，每个是同一个[模型文件](model.zh-CN.md)的一个场景。没有时不存在 |
| `components/<k>` | 场景 `k` 中由播放器运行或读取的组件，即版本 2 的[组件文档](component-documents.zh-CN.md)。场景没有这些组件时不存在 |
| `texture/<n>` | 模型文件的第 `n` 个图像（从 0 起计数），形式与[贴图形式](texture.zh-CN.md)的 `image` 成员相同 |
| `shader/<n>` | 只有特效携带的第 `n` 个着色器（从 0 起计数），形式与 [`shader-program`](shader-program.zh-CN.md) 形式的 `shader` 成员相同：一个 JSON 文档，扩展名 `json`（见下文） |
| `clip/<n>` | 文档第 `n` 个对象的动画片段，即[片段二进制](clip-binaries.zh-CN.md)，扩展名 `bin` |
| `image/<n>` | 文档第 `n` 个对象的贴图的图像，形式与贴图形式的 `image` 成员相同 |
| `bytes/<sha256>` | 文档或组件文档所指的、大于 4096 字节的字节数据，扩展名 `bin`，与 [`scenario-prefab`](scenario-prefab.zh-CN.md#2-内容) 形式相同 |

`timeline` 成员在最前，其后是 `model`，然后是按场景顺序排列的组件文档，然后是按 `n` 排列的模型文件图像，然后是按 `n` 排列的着色器，然后是按对象顺序排列的文档中的片段与图像，最后是各文档首次指到的顺序排列的字节数据，时间轴文档在先。

### 文档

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

文档的写法与 [`music-video-timeline`](music-video.zh-CN.md#music-video-timeline) 文档相同，`format` 为 `"music-video-effect"`，版本 1，区别如下：

- 遍历（第 3 节）不进入游戏对象的层级：它们是模型文件的场景。对时间轴所在资源包中游戏对象或其组件的引用，按其场景与它在场景根之下的路径写出，路径写法与[组件文档](component-documents.zh-CN.md)相同：

  | 引用的对象 | 写为 |
  |---|---|
  | 场景 `k` 的根或其 `Transform` | `{"$ref": {"scene": k}}` |
  | 场景 `k` 的其他游戏对象或其 `Transform` | `{"$ref": {"scene": k, "node": "<路径>"}}` |
  | 场景 `k` 中游戏对象上的其他组件 | `{"$ref": {"scene": k, "node": "<路径>", "class": "<类名>"}}` |
  | 另一个资源包的游戏对象 | `{"$ref": {"container": "<容器路径>"}}`：该资源包的容器列出它所用的路径，例如头部饰品的 `optional.prefab`，它是一个[服装模型](costume.zh-CN.md#costume-model) |

- 在从时间轴出发的遍历所到达的对象之后，文档还列出场景在模型文件之外指向的对象：场景中每个动画器开始时播放的片段（见下文），以及列出的组件所引用的、既非游戏对象、组件，也非网格、材质的对象，例如粒子系统的精灵及其贴图。它们逐个场景取出：场景中的游戏对象按深度优先顺序，同一游戏对象上的组件按其 `m_Component` 的顺序，组件的引用按存储顺序；遍历从其中每一个继续。
- 含有图像的 `Texture2D` 的成员是 `image/<n>`，因为模型文件的图像是成员 `texture/<n>`。
- `Sprite`（213）带有其全部所存字段。文档的其他类与 `music-video-timeline` 文档相同。

### 模型文件

场景是文档所引用的游戏对象的层级，按遍历读到它们的顺序排列，其后是场景中组件所引用的游戏对象的层级（如上所述）；层级是 `Transform` 没有父节点的那个游戏对象的 `Transform` 子树。片段所放置的预制体各是一个层级；粒子系统也可能引用没有片段放置的层级中的平面。每个场景以其根命名，先显示第一个场景。

文件按[舞台](music-video-stage.zh-CN.md#2-内容)的选择写出，并像[镜头装饰](music-video-camera-decoration.zh-CN.md#2-内容)一样写应用自定义的属性。它还作出[模型文件](model.zh-CN.md)所述的以下选择：

- 着色器是引擎自带资源中对象的材质，在 `engineShader` 中写出该对象；
- 把列出的组件所引用、文件中没有渲染器绘制的网格与材质放进文件：粒子所用的网格（作为粒子绘制的，或作为发射形状的），以及粒子渲染器、拖尾、精灵遮罩与精灵的材质。组件文档按它们在文件中的位置引用它们。

材质保留它们所指明的着色器。有些着色器是引擎自带的，例如 `Sprites-Mask` 的着色器：没有资源包含有它们，由播放器替换。另一些不在着色器资源包里，而由特效资源包本身、或由容器没有列出它们的其他资源包携带，例如 `Universal Render Pipeline/Particles/Unlit`、`Mobile/Particles/Multiply` 与 `Particles/Standard Unlit`：[`shader-program`](shader-program.zh-CN.md) 形式只取容器列出的着色器，所以资产自己携带这些着色器。模型文件中有材质使用的每个这样的着色器，是成员 `shader/<n>`，即 `shader-program` 形式为它给出的文档；使用它的每个材质，在其 `extras.unity` 中除每个模型文件都有的键之外，还有这个键：

| 键 | 值 |
|---|---|
| `shaderProgram` | `n`，即存有该材质着色器文档的成员 `shader/<n>`。材质的着色器是引擎自带的、被容器列出的，或没有文档（见下文）时不存在 |

着色器按模型文件中材质（`materials`）的顺序从 0 起编号：写出使用某个着色器的第一个材质时，该着色器取下一个编号；之后使用它的材质指向同一个成员。`shader-program` 形式为之给出错误（例如 `unsupported`，见其第 3 节，或 `malformed`）的着色器没有成员，使用它的材质也没有 `shaderProgram`；资产照样产出，与只读着色器名称的版本 1 相同。构建中完全没有 OpenGL ES 程序的着色器（例如只为 Metal 构建的）是支持的：与 `shader-program` 形式相同，其通道的 `programs` 为空。游戏特效中唯一的通道不绘制颜色的着色器，例如只有 `DepthOnly` 通道的 `Universal Render Pipeline/Lit`，与其他着色器一样写出：文档说明这个通道是什么，按游戏渲染器所绘制的通道来绘制的播放器用它什么也不画。

每个节点的 `extras` 中，除每个模型文件都有的键之外，还有这些键：

| 键 | 值 |
|---|---|
| `animator` | 游戏对象有 `Animator` 时为 `true`。否则不存在 |
| `animatorEnabled` | 该 `Animator` 被禁用时为 `false`。否则不存在 |
| `animatorController` | 该 `Animator` 指明一个控制器（`m_Controller`）时为 `true`。否则不存在 |
| `animatorClip` | 控制器所播放的动画片段在文档中的位置，其片段二进制是成员 `clip/<n>`。控制器不播放任何片段时不存在 |
| `animatorCulling` | 该 `Animator` 的剔除模式（`m_CullingMode`，即 Unity 的 `AnimatorCullingMode`）不为 0 时的值：1（`CullUpdateTransforms`）或 2（`CullCompletely`）。为 0（`AlwaysAnimate`）时不存在 |
| `sortingLayer`、`sortingOrder`、`bounds` | 与[舞台](music-video-stage.zh-CN.md#2-内容)相同，对应 `MeshRenderer` 或 `SkinnedMeshRenderer` |

游戏特效中的控制器都没有参数，只有一层，且有一个只播放一个片段、从不离开的状态，所以本形式只给出这个片段：`Animator` 从游戏激活实例时起，以片段自身的速度播放它，片段二进制表明循环时（`loop`）到结尾后从头再播。这个状态是该层状态机的默认状态（`m_DefaultState`）：引擎让每一层从其默认状态开始，此时不取入口的转移；入口的转移只在有转移进入该状态机时才取，而之后不会再进入它。（Unity 6.4 加入了 `AnimatorController.evaluateEntryTransitionsOnStart`，供开始时就取入口转移的控制器使用；游戏的控制器来自更早的引擎，不存这一项。）游戏中有些控制器的入口，第一个转移不带条件地通向另一个状态；动画器不播放那个状态。没有层的控制器，或其默认状态没有动作的控制器，不播放任何片段。

`Animator` 播到其片段的哪个时刻，取决于它的剔除模式（`animatorCulling`），因为游戏从建立时间轴起到时间轴的片段开始前，一直关着实例的渲染器，该片段结束时又把它们关掉。为 0（`AlwaysAnimate`）或 1（`CullUpdateTransforms`：`Animator` 之下的渲染器都看不见时不再写变换，但时间照走）时，`Animator` 处在游戏激活实例之后经过的时间上：播放器在视频的时间上对片段采样，把时间轴当作在视频开始时建立。（游戏在载入视频时建立时间轴，比音乐开始早一段时间，这段时间没有任何记录；播放器略去它。）为 2（`CullCompletely`）时，`Animator` 之下的渲染器都看不见时它就停住：直到时间轴的片段打开渲染器之前，它停在片段的开头，所以播放器在该片段开始后经过的时间上对它采样；没有摄像机看见这些渲染器中的任何一个时，它也停住。游戏自己不设剔除模式，也不更新、重新绑定或禁用实例的动画器：模式就是预制体所存的那个。游戏只设其中一些动画器的速度：视频暂停时设为 0，继续播放时恢复。游戏特效中的每个 `Animator` 存的都是 0。

### 组件文档

每份文档按[组件文档](component-documents.zh-CN.md)的顺序，列出其场景中以下各类的组件：

| 类 | 它在游戏中是什么 |
|---|---|
| `ParticleSystem` | 粒子系统，其模块按存储写出，关着的模块除外（见下文） |
| `ParticleSystemRenderer` | 其粒子如何绘制：模式、材质、网格，以及在透明渲染器之间的先后 |
| `TrailRenderer` | 移动节点身后的拖尾 |
| `SpriteRenderer`、`SpriteMask` | 精灵，以及渲染器的粒子可以画在其内或其外的遮罩 |
| `BoxCollider`、`MeshCollider` | 粒子可以与之碰撞或作为触发器进入的形状 |

以及带有[舞台形式](music-video-stage.zh-CN.md#2-内容)所列脚本和下面这些脚本的 `MonoBehaviour` 组件：

| 脚本 | 它在游戏中做什么 |
|---|---|
| `Assembly-CSharp/Sekai.Core.Live.ParticleShaderSettings` | 给所在粒子渲染器的顶点加一路自定义数据，其第一个值在叠加混合时为 1、在 alpha 混合时为 0，游戏的粒子着色器读取它 |
| `Assembly-CSharp/Sekai.Core.Live.EffectDrawCameraSelectController` | 选择由哪些相机绘制所在节点及其下的一切。它在开始时记下 `_displayCameraLayerKind`；之后每一帧，若该值（被片段改动）与记下的不同，就把它们全部放到主相机（0）、第二台相机（1）或二者（2）的层上，并记下新值。只存这个值本身不改变任何东西，实例开始时就在二者的层上 |
| `Assembly-CSharp/Sekai.Core.Live.MaterialController.BrightnessMaterial` | 每一帧把自己的亮度与贴图偏移交给所在渲染器的材质，这些字段由片段驱动 |

放在舞台某个游戏对象之下的实例，若该游戏对象的相机由舞台时间轴的轨道选择（[舞台形式](music-video-stage.zh-CN.md#2-内容)的 `StageObjDrawCameraSelectController`），则由该轨道所选的相机绘制，因为该轨道每一帧都设置该游戏对象及其下一切的层。游戏中只有一个视频（0680）如此：它的特效把一个预制体放在其舞台的三个这样的游戏对象之下。

粒子系统的模块，指 `ParticleSystem` 中带有 `enabled` 字段的结构字段，例如 `NoiseModule`。引擎不运行关着（`enabled` 为假）的模块，在有东西把它打开之前，它的其他字段不影响系统的行为。游戏的特效中，只有动画片段的曲线会打开模块：其绑定（`m_ClipBindingConstant.genericBindings`）的类为 198，`attribute` 为属性路径 `<模块>.enabled` 的 CRC-32，例如 `SizeModule.enabled` 或 `EmissionModule.enabled`。因此文档不写关着的模块，除非文档中有动画片段把这样的曲线绑定到它的开关上；片段可以作用在特效的任何游戏对象上，所以资产中每个粒子系统的这个模块都写出。文档中的片段，是各轨道的片段（`LiveEffectClip` 的 `clip` 与动画轨道的片段）以及控制器所播放的片段。**文档中没有的模块是关着的。**其他字段都按存储写出，包括开着的模块、`InitialModule` 与不是模块的字段。遍历与模型文件仍读取每个字段，因此被略去的模块所引用的对象（例如其形状所用的网格）仍在资产中。

不存开关的组件（例如粒子系统）是启用的。文档为版本 2：列出的组件可以引用另一个场景的游戏对象或组件、模型文件的网格或材质、引擎自带资源中的对象（例如粒子渲染器所画的立方体），以及文档中的对象（例如精灵）；其字段可以含有字节数据，例如粒子渲染器的顶点流。

## 3. 来源

**根对象：**每个脚本为 `Unity.Timeline/UnityEngine.Timeline.TimelineAsset`、且容器把它列在包含 `/live_pv/timeline/<id>/effect/` 的路径（比较时不区分大小写）下的 `MonoBehaviour`（类 114）：即 [`music-video-timeline`](music-video.zh-CN.md#music-video-timeline) 形式排除的那些时间轴。本形式不读取游戏数据表。

**遍历：**与 `music-video-timeline` 形式相同，从时间轴开始，只是不读取游戏对象及其组件：它们按第 2 节写出，遍历也不沿它们的引用前进。时间轴所在资源包中游戏对象的层级成为场景。之后，对每个场景按顺序，其游戏对象上的动画器与列出的组件指明遍历接着处理什么（第 2 节）：同一资源包的游戏对象把其层级加为场景，网格或材质进入模型文件，其他对象加入遍历。

**读取的字段：**遍历所到达的每个对象的全部所存字段（其中有动画片段的绑定），着色器与脚本只读名称；模型文件中有材质使用、且只有特效携带的每个着色器，读 [`shader-program`](shader-program.zh-CN.md#3-来源) 形式所读的字段，以及其资源包的容器是否列出它；场景的层级、渲染器、网格、材质与贴图，按模型文件的方式读取；列出的组件的所存字段；以及场景中每个 `Animator` 的控制器。

**资产以外的结果：**

| 情况 | 结果 |
|---|---|
| 引用指向版本中没有的对象 | 解析它的错误，即 `missing_object` |
| 遍历到达第 2 节所列以外的类的对象 | 错误 `unsupported` |
| 文档引用另一个资源包中游戏对象上的组件，或者引用另一个资源包的、其容器没有列出的游戏对象 | 错误 `unsupported` |
| 列出的组件引用另一个资源包的游戏对象或其组件 | 错误 `unsupported` |
| 控制器有参数、状态机行为、多于一层或来自任意状态的转移；或者其默认状态带有转移、播放混合树、改变片段的速度、起点或左右、打开脚部 IK（`m_IKOnFeet`），或者循环方式与片段不同 | 错误 `unsupported` |
| `Animator` 指向的对象不是控制器 | 错误 `unsupported` |
| 控制器中没有其层或状态所指的内容，例如其默认状态 | 错误 `malformed` |
| 动画片段是片段二进制不支持的，或格式错误；贴图无法解码 | 该错误，与 `music-video-timeline` 形式相同 |
| 模型文件或组件文档无法写出 | 其页面所给的错误 |
| 材质指向的对象不是着色器 | `malformed` |

## 4. 容器

文档的写法与 `music-video-timeline` 文档相同：UTF-8 JSON，无多余空白，键的顺序与该文档相同，对场景的引用中键的顺序与第 2 节的表相同。模型文件、组件文档、着色器文档、图像与片段按各自页面所述写出，键 `shaderProgram` 写在每个模型文件都写的材质 `extras.unity` 各键之后，节点的键按[舞台形式](music-video-stage.zh-CN.md#4-容器)的写法写出。遍历按固定顺序访问对象与场景，因此同一时间轴总是给出相同的字节。没有编码参数。

## 5. 正确性

文档含有时间轴及其片段所存的值，模型文件含有特效所放置层级的每个游戏对象、渲染器、网格与材质，组件文档含有粒子系统（关着且没有片段打开的模块除外）、其渲染器与脚本所存的字段。因此按引擎和游戏的方式解释它们的播放器，显示的就是游戏所显示的。它不重现引擎粒子系统的随机数，引擎没有公开这部分。

`crates/sekai-moesekai` 的测试（`tests/music_video_effect.rs`）与 `crates/sekai-convert` 的测试（`tests/model.rs`）用在内存中构建的对象检查：

- 根规则：按脚本选中 `/live_pv/timeline/<id>/effect/` 下的时间轴（大小写不限），即 `music-video-timeline` 排除的那些；不选其他部分的时间轴、其他脚本与其他类；
- 成员及其顺序；
- 文档不进入片段所放置的预制体，按场景写出它们，按容器路径写出另一个资源包的预制体，并列出动画器开始时播放的片段、粒子系统所画的精灵及其贴图（成员 `image/<n>`）；
- 没有片段放置、但粒子系统引用的层级是一个场景；
- 节点的键（其中有不为 0 的动画器剔除模式），以及动画器播放该层的默认状态，而不是入口第一个转移所通向的状态；
- 没有层的控制器不播放任何片段，带有参数、行为、多层或混合树的控制器给出 `unsupported`；
- 材质保留其资源包内嵌的着色器，并在 `engineShader` 中写出引擎的着色器；粒子的网格与材质在模型文件中，但不挂在节点上；
- 只有特效携带的着色器是成员 `shader/<n>`，字节与 `shader-program` 形式为它给出的相同，其材质在 `shaderProgram` 中指明它；容器列出的着色器只写名称；容器没有列出它的资源包中的着色器是成员；`shader-program` 形式给出 `unsupported` 或 `malformed` 的着色器没有成员也没有键，资产照样产出；只为 Metal 构建的着色器是成员，其通道的 `programs` 为空；材质的着色器不是着色器时以 `malformed` 失败；着色器按材质的顺序编号，每个只编一次，没有成员的着色器不占编号；
- 版本 2 组件文档的每种引用，以及引用另一个资源包游戏对象的组件给出 `unsupported`；
- 关着的模块不写进文档，除非文档中有片段把曲线绑定到它的开关上；开着的模块与不是模块的字段照写；模型文件不变；
- 同一时间轴给出相同的字节。

在真实资源包上，转换一个版本中每个视频的特效及其所依赖的资源包，其模型文件中的每个材质，所指明的着色器或由 `shader-program` 形式取得，或是同一资产的成员 `shader/<n>`，或是引擎的着色器。2026 年 12 月的日服版本中，这些成员是 `Universal Render Pipeline/Particles/Unlit`、`Universal Render Pipeline/Lit`、`Standard`、`Particles/Standard Unlit`、`Sekai/RankLive/UI/AlphaClip`、`Mobile/Particles/Multiply` 与 `Unlit/Transparent Cutout`，各有 OpenGL ES 3 的程序；两个资源包中的同一着色器给出相同的文档。

在真实资源包上，对一个版本中每个视频的特效，连同它们依赖的资源包一起运行本形式，并说明每一个没有产出的资产。模型文件通过 Khronos glTF Validator 检查且无错误。从同一批资源包的对象文档中，按类与脚本统计每个预制体的组件，按类与资源包统计离开预制体的引用，以核对第 2 节的列表；并用独立脚本化简每个动画器的控制器，以核对每个都能化简。

原生构建与 WebAssembly 构建给出相同的字节，在真实资源包上用 WebAssembly 运行器（`tools/wasm-runner`）检查。

## 6. 版本

| 版本 | 改动 |
|---|---|
| 1 | 第一个版本，对应[模型文件](model.zh-CN.md)的版本 2 与[组件文档](component-documents.zh-CN.md)的版本 2 |
| 2 | 只有特效携带的着色器是成员 `shader/<n>`，即版本 1 的着色器程序文档，其材质在 `shaderProgram` 中指明它们。时间轴文档仍为版本 1 |

上述任何内容的改动，或其所用格式的改动，都会改变版本。
