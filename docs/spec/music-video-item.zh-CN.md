# 音乐视频道具

[English](music-video-item.md)

游戏的 3D 音乐视频中的道具（music item）：表演者手持的乐器、麦克风与小道具，例如吉他、连同凳子的一套鼓、键盘、扇子与伞。每个道具都是一个独立的模型，游戏把它放在表演者身边，并由表演者的时间轴驱动。转换器：`sekai-moesekai` 中的 `music-video-item`（feature `music-video`）。

## 1. 运行时

Moesekai 的音乐视频播放器，它在浏览器中按游戏的方式播放一首歌的 3D 音乐视频。[视频的数据](music-video.zh-CN.md#music-video-data)中 `characterInfos` 的每一项在 `musicItemInfos` 中列出其表演者的道具，每个道具是一个 `id` 和 `useNonDefaultShader`。对第 `i` 项的第 `j` 个道具（`i` 在所有项中计数，包括追加的表演者），游戏（`Sekai.Live.CharacterNode.SetupAndBindMusicItem`）：

- 当表演者在视频中没有模型（`RuntimeMusicVideoData.Members[i]` 为 null），或者视频的 `character` [时间轴](music-video.zh-CN.md#music-video-timeline)中没有名为 `MusicItem<i>_<j>` 或 `MusicItem<i>_<j>_MV` 的轨道时（`i` 与 `j` 写成不带前导零的十进制数），什么都不做；
- 否则加载资源包 `live_pv/model/music_item/<id>` 的预制体 `item`（ID 写成四位数字；`Sekai.Core.MVDataLoader.LoadMusicItemModel`、`Sekai.AssetBundleNames.GetLiveMusicItemModelName`），以预制体所存的变换把它实例化在表演者的节点（`CharacterNode.Transform`）之下，不挂到任何骨骼上，并给实例加上脚本 `Sekai.Core.MusicItemModel`（`Sekai.Live.ModelUtility.CreateMusicItemModel`）。两项的 ID 相同时各得一个实例；
- 把根之下（含根）第一个处于激活状态、名为 `Position` 的游戏对象缩放为 `(h, h, h)`，`h` 是表演者以厘米计的身高除以 100，与表演者自己的 `Position` 相同（`MusicItemModel.SetScaleAdjust`）；
- 对每个处于激活状态、名为 `PositionOffset` 的游戏对象：如果它之下（含它自己）没有处于激活状态的游戏对象带有 `Sekai.Core.KeyboardAdjuster`，就把它局部位置的 `y` 设为表演者的鞋跟偏移，否则对其中每个处于激活状态的调整器调用一次（`MusicItemModel.SetPositionAdjust`）。鞋跟偏移是表演者自己的 `OffsetValue` 局部位置的 `y`（该项有 `isHeelOffset` 时），否则为 0（`Sekai.Core.CharacterModel.SetupHeelOffset`）。调整器在 Unity 的坐标系中移动所在游戏对象：名字含有 `bottom` 时向上移动 `0.03 / (1 + e^(−50·heel))`，否则沿 `x` 移动鞋跟偏移（`KeyboardAdjuster.AdjustHeelOffset`）。没有 `PositionOffset` 的道具不移动；
- 按名称绑定轨道。名为 `MusicItem<i>_<j>` 的轨道（动画轨道或激活轨道）绑定到实例的根上，名为 `MusicItem<i>_<j>_Opacity` 的也是；名为 `MusicItem<i>_<j>_UvScroll` 或 `MusicItem<i>_<j>_ScaleOverride` 的绑定到它的 `MusicItemModel`。时间轴有名为 `MusicItem<i>_<j>_MV` 的轨道时，该轨道与 `MusicItem<i>_<j>_Opacity` 也绑定到实例的根上。同名的多条轨道都绑定到它。动画轨道的 clip（游戏中名为 `prop_<视频>_…`）是时间轴的 clip，其曲线以游戏对象在根之下路径的 CRC-32 指明道具的游戏对象，例如 `Position/PositionOffset/Root/Guitar`，并指明 `MusicItemModel` 的字段（`opacity`、`m_Enabled`）；
- 把实例的每个游戏对象放到音乐视频的 layer 上，并把道具的队形 ID 设为 `i`。

每一帧，`MusicItemModel` 按下面的方式绘制实例的渲染器（包括未激活的；`MusicItemModel.UpdateMaterial`）。在表演者因 cut-in 而被隐藏期间（`CharacterNode.OnSuppressSpringBoneUpdate`），所有渲染器都关闭。否则，以它的字段 `opacity`（没有 clip 设置时为 1）：

- `opacity ≤ 0`：所有渲染器关闭；
- `opacity ≥ 1`：每个渲染器改画一个着色器为 `Sekai/Live/Character/Toon` 的材质，它含有渲染器此前所画材质（第一个材质）的属性（`Material.CopyPropertiesFromMaterial`），`_Transparency` 为 0，与表演者一样由该着色器的不透明 pass 绘制；
- 否则：同上，但着色器为 `Sekai/Live/MusicItem/Toon`，`_Transparency` 设为 `opacity`。它的 pass 来自 `Hidden/Sekai/Live/MusicItem/Toon`，在场景的透明物体之后、同一个渲染事件（450）中绘制，先画光照模式为 `SekaiTransparentBase` 的 pass，再画 `SekaiTransparentOutline` 的（`Sekai.Rendering.SekaiMusicItemRendererFeature`）。

除非该项有 `useNonDefaultShader`，道具的每个材质的 `_CharacterId` 设为 `i`，着色器凭它读取该表演者的光照；每个渲染器的材质的 `_CharacterReflectionOff` 按是否有关闭反射的轨道指明 `i` 来设置（`MusicItemModel.UpdateReflection`）；每个材质的 `_MainTex` 的缩放与偏移由 `_UvScroll` 轨道的 clip 设置，clip 之外为 `(1, 1)` 与 `(0, 0)`。在 `_ScaleOverride` 轨道的 clip 内，`Position` 缩放为 `p · s / max(p_x, 1.5)`（`p` 是 clip 之前的缩放，`s` 是 clip 的缩放），clip 之后恢复为 `p`。该项有 `useNonDefaultShader` 时，材质不被替换，也不读 `opacity`：渲染器保留预制体所存的材质，除非因 cut-in 被隐藏都处于开启状态，只设置 `_UvScroll` 轨道的 `_MainTex`，不设置 `_CharacterId` 与 `_CharacterReflectionOff`；着色器不是 `Sekai/Live/Character/Toon`、`Sekai/Live/MusicItem/Toon` 或 `Sekai/Live/Stage/LightMap` 的材质改用引擎的错误着色器（`MusicItemModel.ValidateNonDefaultShaders`）。这些着色器是资源包 `shader/live` 中的[着色器程序](shader-program.zh-CN.md)。

播放器用本形式的资产做同样的事：它按游戏放置预制体的方式放置资产，对这些名字的节点施加缩放与鞋跟偏移，把时间轴的轨道绑定到模型的根上，并按上面的方式替换和绘制材质，从模型文件中读取材质所复制的属性。

本形式按游戏存储的样子给出一个道具。它不解析哪个视频或哪个表演者用它，不放置它，不替换它的材质，也不播放时间轴。

## 2. 内容

成员与[舞台](music-video-stage.zh-CN.md#2-内容)的相同：`model`，预制体，即[模型文件](model.zh-CN.md)；`components`，其中由播放器运行或读取的脚本，即[组件文档](component-documents.zh-CN.md)，预制体没有这些脚本时不存在；`texture/<n>`，模型文件的图像。

模型文件以预制体所存的名字含有它的每个游戏对象，游戏与时间轴凭这些名字找到道具的各部分：根 `item`，渲染器（多数道具中为 `Item` 或 `item`），`Position`、`OffsetValue`、`PositionOffset`、`Root`，以及其下的骨骼与部件。每个材质在 `extras.unity` 中含有预制体所存的着色器和每个属性，游戏把这些属性复制到它用来绘制的材质中：用默认着色器绘制的道具，着色器为 `Sekai/Live/Character/Toon`；用自身着色器绘制的道具中，有些为 `Sekai/Live/Stage/LightMap`。材质所指明的贴图都在文件中，包括游戏从另一个道具的资源包中读取的贴图。

组件文档列出带有下面这个脚本的 `MonoBehaviour` 组件：

| 脚本 | 它在游戏中做什么 |
|---|---|
| `Assembly-CSharp/Sekai.Core.KeyboardAdjuster` | 位于某个 `PositionOffset` 之下时，如第 1 节所述按表演者的鞋跟偏移移动所在游戏对象。它不存任何字段 |

`MusicItemModel` 没有列出：预制体不存它，是游戏加上的。`Animator` 也没有列出，由键 `animator` 代表：游戏中每个道具的根都有一个，没有控制器，由轨道驱动。

模型文件按[镜头装饰](music-video-camera-decoration.zh-CN.md#2-内容)的选择写出：网格没有存任何顶点的渲染器不绘制网格，引擎网格的渲染器写出它的材质，glTF 中同类属性无法容纳的顶点通道写成应用自定义的属性，如[模型文件](model.zh-CN.md)对作此选择的形式所述。每个节点的 `extras` 中有镜头装饰的键（`animator`、`animatorController`、`sortingLayer`、`sortingOrder` 与 `bounds`）。

## 3. 来源

根是一个 `GameObject`，其容器路径（比较时不区分大小写）形式为 `…/live_pv/model/music_item/<bundle>/item.prefab`，`<bundle>` 是一段路径。这是游戏按名称从资源包中加载的预制体。资源包中的其他预制体都不是根，例如 `item_trial.prefab`、`item_objectadjust.prefab` 与 `item_objectadjust_trial.prefab`；导入的模型文件（`fbx/mdl_itm_<n>.fbx`）也不是，它们的游戏对象不属于 `item`。音乐视频不加载的 streaming live 道具（`streaming_live/model/music_item/<id>`）也不是根。游戏在实例化道具之后，会重设其中每个游戏对象的 layer，所以所存的 layer 不属于资产。

模型文件与组件文档依照各自页面所述从根读取，二者除资产以外的结果依照这两个页面。节点的键给出[镜头装饰](music-video-camera-decoration.zh-CN.md#3-来源)的错误。材质可能指明另一个道具资源包中的贴图，这张贴图于是属于资产的来源，也是其模型文件的一个图像，所以资产不需要别的资产。

## 4. 容器

依照模型文件、组件文档与贴图形式所述；节点的键按[舞台形式](music-video-stage.zh-CN.md#4-容器)的写法写出。资源包 `live_pv/model/music_item/<id>` 的资产名为 `live_pv/model/music_item/<id>/item`。

## 5. 正确性

模型文件含有游戏所实例化的预制体的每个游戏对象、渲染器、网格与材质，以及它们所存的值，包括网格的每个通道、骨骼与 blend shape；组件文档含有各部件的调整器。因此按游戏的方式放置模型、解释轨道并替换材质的播放器，画出的就是游戏画出的。

`crates/sekai-moesekai` 的测试（`tests/music_video_stage.rs`）用在内存中构建的对象检查：

- 根规则：按路径与类选中该预制体，不选同一资源包中的其他预制体、模型文件、材质与图像，不选 streaming live 的道具，也不选其他模型形式的根；
- 节点保留游戏对象的名字与顺序，材质保留其着色器；
- 只列出 `KeyboardAdjuster`，连同其游戏对象的路径；没有调整器的道具没有组件文档；
- 带有控制器的 Animator 给出 `animatorController`，法线不是单位长度时写成 `_NORMAL`；
- 同一个预制体给出相同的字节。

在真实资源包上，对一个版本的每个道具，连同它们依赖的资源包一起运行本形式，并说明每一个没有产出的资产。模型文件通过 Khronos glTF Validator 检查且无错误。检查每个资产的来源都在它自己的资源包或 `shader/live` 中，否则加以说明；并把层级、材质与组件同这些资源包的对象文档比对。日服 7.1.0.100 版的 55 个道具给出 55 个资产：其中 51 个的来源都在自己的资源包与 `shader/live` 中，另外 4 个（0027、0043、0053、0054）还从另一个道具的资源包（0025、0002、0003、0009）读取贴图，与它们的序列化文件所指明的一致。清单所说的道具依赖的其他资源包中，没有道具所指明的东西。这些道具的网格中没有法线不是单位长度、也没有贴图坐标不是两个分量的，所以写出应用自定义属性的选择不改变它们的文件。

## 6. 版本

| 版本 | 改动 |
|---|---|
| 1 | 第一个版本，对应[模型文件](model.zh-CN.md)的版本 2 |

上述任何内容的改动，或其所用格式的改动，都会改变版本。
