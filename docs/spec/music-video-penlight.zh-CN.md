# 音乐视频荧光棒

[English](music-video-penlight.md)

游戏的 3D 音乐视频中观众的荧光棒：一个网格中的成千上万根光棒，随歌曲挥动、变色。转换器：`sekai-moesekai` 中的 `music-video-penlight`（feature `music-video`）。

## 1. 运行时

Moesekai 的音乐视频播放器，它在浏览器中按游戏的方式播放一首歌的 3D 音乐视频。[视频的数据](music-video.zh-CN.md#music-video-data)指明它的荧光棒（`stageInfo.penlightInfo.id`），游戏加载资源包 `live_pv/model/penlight/<id>` 的预制体 `penlight`（ID 至少写成四位数字），并把它实例化在节点 `Penlight` 之下，命名为 `penlight`（`Sekai.Core.StageFactory.CreatePenlight`、`Sekai.Live.PenlightNode`）。然后：

- 根上的脚本 `Sekai.Live.PenlightParameter`（如果有）把实例的每个子游戏对象换成 `Color_00` 到 `Color_07`（各带一个 `Sekai.Live.PenlightColor` 与一个 `Animator`）和 `Anim_00` 到 `Anim_07`（各带一个 `Sekai.Live.PenlightAnimationKey` 与一个 `Animator`），字段都取默认值；
- 视频的 `penlight` [时间轴](music-video.zh-CN.md#music-video-timeline)的轨道按名称绑定到实例的游戏对象上：动画轨道绑定到该游戏对象的 `Animator`，与[舞台](music-video-stage.zh-CN.md#2-内容)相同，其曲线设置这些脚本的字段；
- 每一帧，`PenlightParameter` 把这些游戏对象的颜色与动作键（`_ColorArray`、`_AnimationKey`）以及它自己的字段（`_ViewThreshold`、`_ConsolidationRateY`、`_Intensity`、`_BloomSat`、图案的各属性，以及关键字 `_USE_PATTERN_TEXTURE`）交给所在渲染器的材质，并且一次性交给它渲染器在场景中的包围盒（`_Bounds`）。

材质的着色器 `Sekai/Live/Brightness/FixedPenlight` 只凭网格的顶点画出每根光棒：顶点在法线通道中存的是它相对于所在光棒底座的偏移，而不是方向；在颜色中存的是所在光棒的随机数、它的可见阈值，以及指向脚本所给值的两个序号。着色器不读任何时间量：每个动作都由时间轴决定。

播放器用本形式的资产做同样的事。与[舞台](music-video-stage.zh-CN.md#1-运行时)一样，它用材质所指明的着色器绘制渲染器，绑定时间轴的轨道，并每一帧运行模型的脚本（第 2 节）。

本形式按游戏存储的样子给出荧光棒。它不解析哪个视频用它，也不播放时间轴。

## 2. 内容

成员与[舞台](music-video-stage.zh-CN.md#2-内容)的相同：`model`，预制体，即[模型文件](model.zh-CN.md)；`components`，其中由播放器运行或读取的脚本，即[组件文档](component-documents.zh-CN.md)，预制体没有这些脚本时不存在；`texture/<n>`，模型文件的图像。

组件文档列出带有下面这个脚本的 `MonoBehaviour` 组件：

| 脚本 | 它在游戏中做什么 |
|---|---|
| `Assembly-CSharp/Sekai.Live.PenlightParameter` | 如第 1 节所述，替换所在游戏对象的子对象，并每一帧把它们的值和自己的值交给材质 |

所存子对象上的脚本 `PenlightColor` 与 `PenlightAnimationKey` 没有列出：游戏在运行它们之前就把它们换成了字段取默认值的新脚本。`PenlightParameter` 对它们的引用（`penlightColors`、`animationKeys`）写成对未列出组件的引用。`Animator` 也没有列出：键 `animator` 说明哪些游戏对象带有它。

模型文件按[舞台](music-video-stage.zh-CN.md#2-内容)的选择写出：网格没有存任何顶点的渲染器不绘制网格，引擎网格的渲染器写出它的材质。glTF 中同类属性无法容纳的顶点通道写成应用自定义的属性，如[模型文件](model.zh-CN.md)对作此选择的形式所述：荧光棒的法线是偏移，写成 `_NORMAL`；网格可能存有一组四个分量的贴图坐标，着色器不读它。每个节点的 `extras` 中有舞台与[镜头装饰](music-video-camera-decoration.zh-CN.md#2-内容)的键（`animator`、`animatorController`、`sortingLayer`、`sortingOrder` 与 `bounds`）。

游戏的荧光棒用一个材质画一个网格。只有根的预制体（游戏为没有荧光棒的视频存的就是这样的预制体）给出一个只有一个节点、没有网格的模型文件，它是资产唯一的成员。

## 3. 来源

根是一个 `GameObject`，其容器路径（比较时不区分大小写）形式为 `…/live_pv/model/penlight/<bundle>/penlight.prefab`，`<bundle>` 是一段路径。这是游戏按名称从资源包中加载的预制体。资源包中的其他预制体都不是根，例如 `penlight_00.prefab`；导入的模型文件（`.fbx`）也不是。游戏在实例化荧光棒之后，会重设其中每个游戏对象的 layer，所以所存的 layer 不属于资产。

模型文件与组件文档依照各自页面所述从根读取，二者除资产以外的结果依照这两个页面。节点的键给出[镜头装饰](music-video-camera-decoration.zh-CN.md#3-来源)的错误。

## 4. 容器

依照模型文件、组件文档与贴图形式所述；节点的键按[舞台形式](music-video-stage.zh-CN.md#4-容器)的写法写出。

## 5. 正确性

模型文件含有游戏所实例化的预制体的每个游戏对象、渲染器、网格与材质，以及它们所存的值，包括网格的每个通道；组件文档含有脚本所存的字段。因此按引擎、着色器和脚本的方式解释它们的播放器，画出的就是游戏画出的。

`crates/sekai-moesekai` 的测试（`tests/music_video_stage.rs`）用在内存中构建的对象检查：

- 根规则：按路径与类选中该预制体，不选同一资源包中的其他预制体与模型文件；
- 只列出 `PenlightParameter`，连同它对子对象上脚本的引用；
- 法线不是单位长度的网格把法线写成 `_NORMAL`，法线是单位长度的网格写成 `NORMAL`；
- 带有控制器的 Animator 给出 `animatorController`；
- 只有根的预制体给出一个节点，没有别的成员；
- 同一个预制体给出相同的字节。

在真实资源包上，对一个版本中每个视频的荧光棒，连同它们依赖的资源包一起运行本形式，并说明每一个没有产出的资产。模型文件通过 Khronos glTF Validator 检查且无错误。从同一批资源包的对象文档中，按类与脚本统计每个预制体的组件，并测量每条法线的长度和每个网格的通道，以核对第 1、2 节。

## 6. 版本

| 版本 | 改动 |
|---|---|
| 1 | 第一个版本，对应[模型文件](model.zh-CN.md)的版本 2 |

上述任何内容的改动，或其所用格式的改动，都会改变版本。
