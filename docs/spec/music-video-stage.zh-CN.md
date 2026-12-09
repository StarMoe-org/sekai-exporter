# 音乐视频舞台

[English](music-video-stage.md)

游戏的 3D 音乐视频所在的舞台，以及视频给舞台添加的布景。转换器：`sekai-moesekai` 中的 `music-video-stage`（feature `music-video`）。

## 1. 运行时

Moesekai 的音乐视频播放器，它在浏览器中按游戏的方式播放一首歌的 3D 音乐视频。[视频的数据](music-video.zh-CN.md#music-video-data)指明一个舞台和若干布景（`stageInfo.id`、`stageInfo.stageDecorationInfos`），游戏为其中每一个实例化一个预制体（`Sekai.Core.MVDataLoader`、`Sekai.Live.StageNode`）：

| 对象 | 资源包 | 预制体 | 命名为 |
|---|---|---|---|
| 舞台，视频跳过它（`skipBaseStageLoad`）时除外 | `live_pv/model/stage/<id>` | `stage` | `Stage` |
| 每个布景，按数据中的顺序 | `live_pv/model/stage_decoration/<id>` | `decoration` | `StageDecoration0`、`StageDecoration1`、… |

ID 至少写成四位数字。

播放器用本形式的资产做同样的事。对每个模型，它：

- 用每个材质所指明的着色器（一个[着色器程序](shader-program.zh-CN.md)）绘制每个渲染器，按渲染队列的顺序，并按引擎的方式给透明的渲染器排序；
- 按游戏的方式绑定视频 `stage` [时间轴](music-video.zh-CN.md#music-video-timeline)的轨道：以某个模型命名的动画轨道，经由该模型根上的 Animator 驱动根以下的节点；其余轨道绑定到模型的脚本上，控制组按其节点的名称绑定，其他的各有规则；
- 每一帧运行模型的脚本（§2）；
- 视频替换贴图（`stageInfo.overrideTexture`）时，把资源包 `live_pv/model/stage_override_texture/<视频 id>` 中的贴图交给材质的 `_MainTex`、`_ColorTex`、`_LightMapTex` 与 `_SubTex` 属性：该资源包中的一张贴图替换同名的贴图（`Sekai.Core.StageFactory.OverrideTexture`）。这些贴图是[贴图形式](texture.zh-CN.md)的资产，模型中一张贴图的名称就是它在模型文件中的图像的名称。

本形式按游戏存储的样子给出一个舞台或一个布景。它不解析视频用的是哪些，不替换贴图，也不播放时间轴。

## 2. 内容

| 角色 | 内容 |
|---|---|
| `model` | 预制体，即[模型文件](model.zh-CN.md) |
| `components` | 其中由播放器运行或读取的脚本，即[组件文档](component-documents.zh-CN.md)。预制体没有这些脚本时不存在 |
| `texture/<n>` | 模型文件的第 `n` 个图像，从 0 开始计数，形式与[贴图形式](texture.zh-CN.md)的 `image` 成员相同。成员按 `n` 的顺序出现 |

组件文档列出带有以下脚本的 `MonoBehaviour` 组件：

| 脚本 | 它在游戏中做什么 |
|---|---|
| `Assembly-CSharp/Sekai.Core.ShaderProperty` | 把颜色 `_Color`（其 `color` 乘以其 `intensity`）交给所在渲染器的材质，并把所在节点的上方向作为 `_YAxis` 交给它们。设了 `autoDisableRenderer` 时，在该颜色的 alpha 不超过 0.01 期间关闭渲染器 |
| `Assembly-CSharp/Sekai.Core.ShaderPropertyGroup` | 把自己的 `color` 与 `intensity`（各在其覆盖标志置位时）交给它列出的 ShaderProperty |
| `Assembly-CSharp/Sekai.Core.ShaderPropertyControlGroup` | 指明一组游戏对象（`groupTargets`），时间轴的颜色轨道或强度轨道设置它们的 ShaderProperty。轨道按其节点的名称找到它 |
| `Assembly-CSharp/Sekai.Core.LookAtAxis` | 让所在节点绕一个轴转向相机 |
| `Assembly-CSharp/Sekai.Core.LiveMonitor` | 让所在渲染器成为舞台上的一块屏幕：显示哪种画面，以及画面的平铺、亮度与淡出 |
| `Assembly-CSharp/Sekai.Core.CharacterAdjuster` | 按站位 `_formationId` 上表演者的身高缩放所在节点 |
| `Assembly-CSharp/Sekai.Core.Live.CopyTransform` | 让所在节点跟随另一个对象：`target`，或场景中名为 `parentNodeName` 的对象，例如主相机 |
| `Assembly-CSharp/Sekai.Core.Live.StageObjDrawCameraSelectController` | 标出一个游戏对象，由时间轴的轨道选择哪些相机绘制它 |
| `Assembly-CSharp/Sekai.Rendering.PlanarReflection` | 把所在节点以下的网格标为舞台镜面反射的镜面 |
| `Assembly-CSharp/Sekai.Rendering.WaterSurfaceController` | 标出由时间轴的轨道驱动的水面 |

舞台的两种脚本没有列出，因为它们的字段引用了预制体之外的对象，组件文档无法容纳：`Sekai.Rendering.LensFlareSettings`，其光斑图集是另一个资源包中的对象；`TMPro.TextMeshPro`，其字体与材质也是。显示镜头光斑与文字需要本形式以后的版本。`Animator` 也没有列出：播放器只需要知道哪些游戏对象带有它，这由 `animator` 键说明，而它的 Avatar 是预制体之外的对象。游戏中有一个布景，即 `0769` 的布景，其 Animator 指明了控制器；它是一个既不含 clip（`m_AnimationClips`）也不含状态机行为（`m_StateMachineBehaviours`）的 `AnimatorController`，因此它的状态不播放任何动作，也不运行任何脚本，Animator 只由时间轴的轨道驱动它的节点，与没有控制器的 Animator 一样。这样的控制器被略过：节点带有没有控制器的 Animator 的键。游戏舞台中没有其他 Animator 指明控制器。

游戏舞台的其他组件只有不绘制任何东西的 `MeshCollider` 与文字的 `RectTransform`，本形式两者都不携带。舞台中没有灯光、相机或粒子系统。

模型文件按以下选择写出：

- 网格没有存任何顶点的渲染器不绘制网格，如[模型文件](model.zh-CN.md)对作此选择的形式所述。布景中可能有这样的网格，引擎对它什么也不画。
- 网格是引擎自带网格的渲染器写出它的材质（`extras.engineMesh.materials`），如模型文件对作此选择的形式所述。布景可能用引擎的平面作背景或垫在屏幕后面，这个网格由播放器自己造出。
- 每个节点的 `extras` 中，除每个模型文件都有的键之外，还有以下键：

| 键 | 值 |
|---|---|
| `animator` | 游戏对象带有 `Animator` 时为 `true`。否则不存在 |
| `sortingLayer`、`sortingOrder` | 游戏对象的 `MeshRenderer` 或 `SkinnedMeshRenderer` 的 `m_SortingLayer` 与 `m_SortingOrder`。值为 0 时各自不存在 |
| `bounds` | `{ "center": [x, y, z], "extent": [x, y, z] }`：`SkinnedMeshRenderer` 为摆好姿势的网格所存的包围盒（`m_AABB`），`extent` 是它沿各轴尺寸的一半。它位于渲染器的 `m_RootBone` 所指游戏对象的坐标系中，即该节点的蒙皮的根骨骼（`skin.extras.rootBone`）；`m_RootBone` 为空时，位于节点自身的坐标系中。没有骨骼的渲染器没有蒙皮，其 `m_RootBone` 为空或为它自己的游戏对象（§3）。渲染器没有指明网格，或设了 `m_UpdateWhenOffscreen` 时不存在 |

引擎把动画轨道绑定到它所绑定的游戏对象的 `Animator` 上，因此绑定到根上没有 `Animator` 的模型的轨道什么也不驱动；`animator` 让播放器做到同样的事。引擎给透明渲染器排序时，渲染器的排序层与排序值先于其材质的渲染队列、以及相机到其包围盒中心的距离；包围盒不在相机视野内的渲染器，引擎不绘制。对 `MeshRenderer`，包围盒就是网格的包围盒，由 `POSITION` 访问器给出。对 `SkinnedMeshRenderer`，是它所存的包围盒，除非渲染器设了 `m_UpdateWhenOffscreen`：这时引擎每一帧都测量摆好姿势的网格，所存的包围盒不说明任何东西，所以本形式不写它。

## 3. 来源

根是一个 `GameObject`，其容器路径（比较时不区分大小写）形式如下：

| 模型 | 容器路径 |
|---|---|
| 舞台 | `…/live_pv/model/stage/<bundle>/stage.prefab` |
| 布景 | `…/live_pv/model/stage_decoration/<bundle>/decoration.prefab` |

`<bundle>` 是一段路径。这两个是游戏按名称从资源包中加载的预制体。资源包中的其他预制体都不是根：虚拟现实用的舞台（`stage_vr.prefab`）、调试用的布景（`decoration_for_debug.prefab`）、子目录中用来拼成这两者的预制体，以及导入的模型文件（`.fbx`）。游戏在实例化舞台和布景之后，会重设其中每个游戏对象的 layer，所以所存的 layer 不属于资产。

模型文件与组件文档依照各自页面所述从根读取，二者除资产以外的结果依照这两个页面。特别是，列出的脚本若引用了预制体之外的对象，结果是错误 `unsupported`。

| 情况 | 结果 |
|---|---|
| `Animator` 指明的 `AnimatorController` 没有把 `m_AnimationClips` 或 `m_StateMachineBehaviours` 存为数组，渲染器没有把 `m_SortingLayer` 或 `m_SortingOrder` 存为整数，`SkinnedMeshRenderer` 没有存 `m_Mesh` 或 `m_UpdateWhenOffscreen`，或者节点带有其包围盒（§2）的 `SkinnedMeshRenderer` 没有存 `m_RootBone`、`m_Bones` 或有限的 `m_AABB` | 错误 `malformed` |
| `Animator` 指明的控制器（`m_Controller`）不是没有 clip 与状态机行为的 `AnimatorController`（§2）；或者节点带有其包围盒的 `SkinnedMeshRenderer`，其 `m_RootBone` 不是预制体的游戏对象，或在渲染器没有骨骼时是它自己以外的游戏对象，以致模型文件没有指明包围盒的坐标系 | 错误 `unsupported` |

## 4. 容器

依照模型文件、组件文档与贴图形式所述。`bounds` 的中心按模型文件的坐标写出，即 `(-x, y, z)`；其 extent 按所存的值写出。

## 5. 正确性

模型文件含有游戏所实例化的预制体的每个游戏对象、渲染器、网格与材质，以及它们所存的值；组件文档含有脚本所存的字段。因此按引擎和脚本的方式解释它们的播放器，画出的就是游戏画出的。本形式添加的键是渲染器所存的字段，它们决定引擎画什么、按什么顺序画。

`crates/sekai-moesekai` 的测试（`tests/music_video_stage.rs`）用在内存中构建的对象检查：

- 根规则：按路径与类选中这两个预制体，不选同一资源包中的其他预制体和模型文件，也不选其他资源包中同名的预制体；
- 成员及其顺序，包括有和没有所列脚本的情形；
- `animator`、排序键在为 0 和不为 0 时的情形，以及 `bounds` 及其镜像后的中心，并且没有网格的渲染器和设了 `m_UpdateWhenOffscreen` 的渲染器没有它；
- 控制器没有 clip 与状态机行为的 Animator，给出与没有控制器时相同的模型文件与组件文档；控制器带有 clip、带有状态机行为或属于其他类时给出 `unsupported`，控制器没有存其列表时给出 `malformed`；没有骨骼的渲染器，根骨骼为它自己的游戏对象时保留包围盒，为其他游戏对象或预制体之外的对象时给出 `unsupported`；
- 所列脚本连同它们彼此之间的引用被写出，没有列出的脚本可以引用预制体之外的对象，而列出的脚本这样做时结果是 `unsupported`；
- 没有顶点的网格什么也不画，不加入网格、材质或图像；
- 绘制引擎网格的渲染器写出它的材质，这些材质连同其贴图在文件中；
- 同一个预制体给出相同的字节。

在真实资源包上，对一个版本的每个舞台与布景，连同它们依赖的资源包一起运行本形式，并说明每一个没有产出的资产。模型文件通过 Khronos glTF Validator 检查且无错误。从同一批资源包的对象文档中，按类与脚本统计每个预制体的组件及其指向预制体之外的引用，以核对第 2 节的列表包含了舞台中引用都留在预制体之内的每种脚本，并核对除了什么也不驱动的控制器以外，没有 Animator 带有控制器。把每个 `live_pv/model/stage_override_texture` 资源包中贴图的名称，与其视频的舞台和布景的图像名称比较，也与它们的容器路径中的文件名比较（贴图资产就以后者命名）。

## 6. 版本

| 版本 | 改动 |
|---|---|
| 1 | 第一个版本，对应[模型文件](model.zh-CN.md)的版本 2。修订 1 转换 Animator 指明了什么也不驱动的控制器（§2）的舞台，修订 0 曾拒绝它们 |

上述任何内容的改动，或其所用格式的改动，都会改变版本。
