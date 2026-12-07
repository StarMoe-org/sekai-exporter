# 音乐视频镜头装饰

[English](music-video-camera-decoration.md)

游戏的 3D 音乐视频放在相机前面的装饰：相机移动时一直留在画面上的边框、叠加画面等模型。转换器：`sekai-moesekai` 中的 `music-video-camera-decoration`（feature `music-video`）。

## 1. 运行时

Moesekai 的音乐视频播放器，它在浏览器中按游戏的方式播放一首歌的 3D 音乐视频。[视频的数据](music-video.zh-CN.md#music-video-data)表明它有镜头装饰（`cameraInfo.hasCameraDecoration`）时，游戏加载资源包 `live_pv/model/camera_decoration/<视频 id>` 的预制体 `decoration`（ID 至少写成四位数字，cut-in 写成六位），并把它实例化为 `CameraDecoration`（`Sekai.Core.Setup3DUtility.CameraFactory`、`Sekai.Live.CameraNodeBase`）。游戏给实例加上脚本 `Sekai.CameraDecoration`，它：

- 把实例设为主相机的子对象，位于相机前方 0.15 处，不旋转；
- 每一帧把实例在各轴上缩放 `0.15 · tan(f / 2)`，其中 `f` 是相机的垂直视野，屏幕比 16:9 窄时还原为 16:9 画面的垂直视野（`Sekai.Core.SekaiCameraAspect.CalculateInvertVerticalFov`）。这样装饰在其 `y` 轴上从 −1 到 1 正好覆盖 16:9 画面的高度。

游戏把装饰的每个游戏对象都放到镜头道具的 layer 上，主相机自己的各 pass 不画这一层。装饰在画面的后处理之后绘制：先清除深度，不透明的渲染器（渲染队列不超过 2500）先于透明的，只用其着色器中没有指明光照模式的 pass，画面的淡出画在它上面（`Sekai.Rendering.SekaiAfterPostProcessRenderPass`）。在 `EnablePostEffectToCameraDecorationTrack` 的 clip 期间，它改为与场景一起、在后处理之前绘制。视频的 `stage` [时间轴](music-video.zh-CN.md#music-video-timeline)中名为 `CameraDecoration` 的轨道绑定到实例的根上。

播放器用本形式的资产做同样的事。与[舞台](music-video-stage.zh-CN.md#1-运行时)一样，它用每个材质所指明的着色器绘制每个渲染器，绑定时间轴的轨道，并每一帧运行模型的脚本（第 2 节）。

本形式按游戏存储的样子给出一个镜头装饰。它不解析哪个视频用它，不把它放到相机前面，也不播放时间轴。

## 2. 内容

成员与[舞台](music-video-stage.zh-CN.md#2-内容)的相同：`model`，预制体，即[模型文件](model.zh-CN.md)；`components`，其中由播放器运行或读取的脚本，即[组件文档](component-documents.zh-CN.md)，预制体没有这些脚本时不存在；`texture/<n>`，模型文件的图像。

组件文档列出带有[舞台形式](music-video-stage.zh-CN.md#2-内容)所列脚本的 `MonoBehaviour` 组件，以及带有下面这个脚本的：

| 脚本 | 它在游戏中做什么 |
|---|---|
| `Assembly-CSharp/Sekai.CameraDecoration` | 如第 1 节所述，把所在节点放到主相机前面并缩放它。它不存任何字段：它跟随的相机不被序列化。游戏给它加载的每个镜头装饰的根都加上一个，所以播放器也这样做；游戏中有一个装饰还在根上存了一个，缩放方式相同 |

与舞台一样，`TMPro.TextMeshPro` 没有列出，因为它的字体与材质是其他资源包中的对象，组件文档无法容纳。游戏把名为 `TextOverwrite<n>` 的文字按名称绑定到时间轴的轨道上；显示它们需要本形式以后的版本。`Animator` 也没有列出，由键 `animator` 代表。

游戏镜头装饰的其他组件是：两个装饰中的 `ParticleSystem` 及其 `ParticleSystemRenderer`，一个装饰中没有 clip 的旧式 `Animation`，不绘制任何东西的 `MeshCollider`，以及文字的 `RectTransform`。本形式都不携带：粒子需要视频特效的粒子系统，那不属于本形式。

模型文件按舞台的选择写出：网格没有存任何顶点的渲染器不绘制网格，引擎网格的渲染器写出它的材质。glTF 中同类属性无法容纳的顶点通道写成应用自定义的属性，如[模型文件](model.zh-CN.md)对作此选择的形式所述。每个节点的 `extras` 中有[舞台](music-video-stage.zh-CN.md#2-内容)的键（`animator`、`sortingLayer`、`sortingOrder` 与 `bounds`），以及下面这个键：

| 键 | 值 |
|---|---|
| `animatorController` | 游戏对象的 `Animator` 指明了控制器（`m_Controller`）时为 `true`。否则不存在 |

本形式不携带控制器。游戏中有两个装饰带有控制器，它在自己的节点上播放自己的 clip；这个键让播放器知道缺了什么，而装饰照样绘制，照样由时间轴的轨道驱动。

视频 0344 的装饰中，没有一个渲染器指明网格：它的四个 `MeshRenderer` 的网格过滤器都没有指明网格，其资源包也不含网格。引擎对它们什么也不画，所以它的模型文件只有节点，没有网格和材质（见[模型文件](model.zh-CN.md)）。另有几个装饰也有这样的渲染器，与会绘制的渲染器并存。

## 3. 来源

根是一个 `GameObject`，其容器路径（比较时不区分大小写）形式为 `…/live_pv/model/camera_decoration/<bundle>/decoration.prefab`，`<bundle>` 是一段路径。这是游戏按名称从资源包中加载的预制体。资源包中的其他预制体都不是根，例如 `dessolve_024.prefab`、`text_024.prefab` 与 `decoration_sub.prefab`；子目录中的预制体与导入的模型文件（`.fbx`）也不是。游戏在实例化装饰之后，会重设其中每个游戏对象的 layer，所以所存的 layer 不属于资产。

模型文件与组件文档依照各自页面所述从根读取，二者除资产以外的结果依照这两个页面。特别是，列出的脚本若引用了预制体之外的对象，结果是错误 `unsupported`。舞台的键给出[舞台形式](music-video-stage.zh-CN.md#3-来源)的错误，只是指明了控制器的 `Animator` 给出键 `animatorController` 而不是错误。

## 4. 容器

依照模型文件、组件文档与贴图形式所述；舞台的键按[舞台形式](music-video-stage.zh-CN.md#4-容器)的写法写出。

## 5. 正确性

模型文件含有游戏所实例化的预制体的每个游戏对象、渲染器、网格与材质，以及它们所存的值；组件文档含有脚本所存的字段。因此按引擎和脚本的方式解释它们的播放器，画出的就是游戏画出的，第 2 节所说的粒子、文字与两个控制器的 clip 除外。

`crates/sekai-moesekai` 的测试（`tests/music_video_stage.rs`）用在内存中构建的对象检查：

- 根规则：按路径与类选中该预制体，不选同一资源包中的其他预制体、子目录中的同名预制体，也不选舞台的布景；
- 舞台的脚本与 `Sekai.CameraDecoration` 按节点的顺序列出，而舞台不列出后者；
- 节点带有舞台的键；带有控制器的 Animator 给出 `animatorController`，而舞台对它给出 `unsupported`；
- 法线不是单位长度的网格把法线写成 `_NORMAL`，而舞台把同一网格照旧写出。

在真实资源包上，对一个版本的每个镜头装饰，连同它们依赖的资源包一起运行本形式，并说明每一个没有产出的资产。模型文件通过 Khronos glTF Validator 检查且无错误。从同一批资源包的对象文档中，按类与脚本统计每个预制体的组件，以及指向预制体之外的引用和指明了控制器的 Animator，以核对第 2 节。

## 6. 版本

| 版本 | 改动 |
|---|---|
| 1 | 第一个版本，对应[模型文件](model.zh-CN.md)的版本 2 |

上述任何内容的改动，或其所用格式的改动，都会改变版本。
