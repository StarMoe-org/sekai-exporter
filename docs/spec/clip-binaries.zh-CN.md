# Clip 二进制

[English](clip-binaries.md)

Clip 二进制按引擎的存储方式保存一个 Unity `AnimationClip` 的曲线数据：streamed、dense 与 constant 三种 clip 的 32 位字原样照搬，前面是一个给出绑定与事件的头。按本文的规则求值，得到的值与引擎从 clip 得到的值相同。clip 很长或很多的资产形式（例如[音乐视频的两种形式](music-video.zh-CN.md)）把它作为成员使用，它本身不是一种资产形式。

## 1. 运行时

按游戏语义播放游戏动画 clip、并且成批读取它们的程序：Moesekai 的音乐视频播放器，它以 Unity 绑定所用的哈希把每条曲线绑定到节点、混合形状或组件的字段，并按 Unity 的方式求值。

[Clip 文档](clip-documents.zh-CN.md)把同样的曲线写成 JSON，每条曲线一项。一个音乐视频的 clip，五名表演者合计约七百万个字，写成 JSON 会大上数倍；而且 clip 可以含有整数，引擎把它们的位模式存在 32 位浮点数的位置上：按浮点数读不是数的位模式，没有对应的 JSON 数字。二进制保留这些字，读取者按存储的样子取用，再按绑定所说的类型去读每一个。

## 2. 内容

所有整数均为小端。

| 偏移 | 大小 | 内容 |
|---|---|---|
| 0 | 4 | 字节 `53 4B 43 4C`（`SKCL`） |
| 4 | 4 | 本格式的版本 1，无符号 32 位整数 |
| 8 | 4 | `H`：头的字节数，4 的倍数，无符号 32 位整数 |
| 12 | 4 | `W`：字的个数，无符号 32 位整数 |
| 16 | `H` | 头：UTF-8 JSON，其后以空格（`20`）补到 4 字节的倍数 |
| 16 + `H` | 4 · `W` | 字：先是 streamed clip 的，然后是 dense clip 的，最后是 constant clip 的 |

文件在最后一个字之后结束。

### 头

```json
{
  "name": "camera_0001",
  "sample_rate": 60,
  "start_time": 0,
  "stop_time": 119.65,
  "loop": false,
  "root_transform": false,
  "streamed": { "words": 3726, "curves": 6, "discrete_curves": 1 },
  "dense": { "words": 0, "curves": 0, "frames": 0, "sample_rate": 60, "begin_time": 0 },
  "constant": { "words": 2, "curves": 2 },
  "scripts": ["Assembly-CSharp/Sekai.Core.CameraAdjustment"],
  "bindings": {
    "path": [0, 0, 0, 0, 0],
    "attribute": [1, 4, 1181691900, 2449430699, 1911382037],
    "class_id": [4, 4, 114, 114, 114],
    "custom_type": [0, 4, 0, 0, 0],
    "script": [-1, -1, 0, 0, 0],
    "value_type": [0, 0, 1, 0, 0]
  },
  "objects": [],
  "events": []
}
```

| 键 | 值 |
|---|---|
| `name` | `m_Name` |
| `sample_rate` | `m_SampleRate`，单位为帧每秒 |
| `start_time`、`stop_time` | `m_MuscleClip.m_StartTime` 与 `m_StopTime`，单位为秒 |
| `loop` | `m_MuscleClip.m_LoopTime`：clip 播到末尾后是否重新开始 |
| `root_transform` | `m_HasGenericRootTransform`：clip 是否驱动动画对象自身的变换，其路径为空 |
| `streamed` | `words`：streamed clip 的字数。`curves`：它的 `curveCount`，即其中非离散曲线的条数。`discrete_curves`：它的 `discreteCurveCount`，即其中离散曲线的条数。streamed clip 共有 `curves` + `discrete_curves` 条曲线 |
| `dense` | `words`：dense clip 的字数，即 `frames` · `curves`。`curves`、`frames`、`sample_rate` 与 `begin_time`：它的 `m_CurveCount`、`m_FrameCount`、`m_SampleRate` 与 `m_BeginTime` |
| `constant` | `words` 与 `curves`：constant clip 的值的个数，因此二者相等 |
| `scripts` | 绑定所指的脚本，每个一次，按绑定首次指到它们的顺序，写作 `"<程序集>/<命名空间>.<类>"` |
| `bindings` | `m_ClipBindingConstant.genericBindings` 的绑定，按存储顺序，按列存放：每个数组的第 `i` 项属于第 `i` 个绑定 |
| `objects` | `m_ClipBindingConstant.pptrCurveMapping` 的每一项对应一项，即对象引用曲线按位置指到的对象。每一项都是 `null`：空引用（§3） |
| `events` | `m_Events`，按存储顺序 |

三种 clip 的 `words` 之和等于 `W`。

`bindings` 的各列：

| 键 | 值 |
|---|---|
| `path` | 绑定的 `path`：目标在动画对象之下的路径的 CRC-32，动画对象自身为 0 |
| `attribute` | 绑定的 `attribute`：对于 `Transform`，为属性的编号（见下）；对于混合形状，为通道名称的 CRC-32，例如 `crc32("BS_eye.eye_close")`；其他情况为属性名的 CRC-32，例如 `crc32("field of view")` 或 `crc32("rimColor.r")` |
| `class_id` | 绑定的 `typeID`：曲线所驱动组件的类 |
| `custom_type` | 绑定的 `customType`。对于欧拉角（`Transform` 的属性 4），它是旋转的顺序（见下） |
| `script` | 绑定到脚本组件时，为其脚本在 `scripts` 中的位置；否则为 −1 |
| `value_type` | 0：32 位浮点数。1：32 位有符号整数，即绑定的 `isIntCurve`。2：对象引用，即绑定的 `isPPtrCurve` |

`events` 的每一项有以下键：`time`（秒）、`function`（`functionName`）、`data`（字符串参数）、`float`（`floatParameter`）与 `int`（`intParameter`）。

旋转的顺序，即引擎的 `RotationOrder`：

| `custom_type` | 各次旋转，从最先施加的算起 |
|---|---|
| 0 | 依次绕 X、Y、Z |
| 1 | 依次绕 X、Z、Y |
| 2 | 依次绕 Y、Z、X |
| 3 | 依次绕 Y、X、Z |
| 4 | 依次绕 Z、X、Y：即 [clip 文档](clip-documents.zh-CN.md#2-内容)的顺序 |
| 5 | 依次绕 Z、Y、X |

### 曲线

曲线按引擎的编号方式编号：先是非离散的 streamed 曲线，然后是离散的 streamed 曲线，然后是 dense 曲线，最后是 constant 曲线。绑定依此顺序取用曲线：`Transform` 绑定取其属性分量数个相连的曲线（见 [clip 文档](clip-documents.zh-CN.md#2-内容)的表：位置、缩放与欧拉角为 3，四元数为 4），其他绑定各取一条。

各 clip 的字读法如下。

- **Streamed。** 一串帧。一帧依次为时间（32 位浮点数）、键数 *n*（32 位整数）与 *n* 个键。一个键为五个字：曲线序号与系数 `a`、`b`、`c`、`d`（32 位浮点数）。一个键在该帧的时间开始其曲线的一段；第一帧位于 −3.4028235 × 10³⁸，因此每个时刻都有对应的段。这一串可以以一个时间为 +∞、不含键的帧结束。
- **Dense。** `frames` 帧，每帧 `curves` 个值，逐帧排列。第 *i* 条 dense 曲线的采样是每帧的第 *i* 个值。
- **Constant。** 第 *i* 个值即第 *i* 条 constant 曲线。

浮点曲线（`value_type` 0）的值由 [clip 文档](clip-documents.zh-CN.md#2-内容)的规则给出，以 32 位运算进行；只有欧拉角例外：它按绑定的 `custom_type` 所指的顺序施加，而 clip 文档总是依次绕 Z、X、Y 施加。

整数曲线与对象引用曲线（`value_type` 1 或 2）要么是离散的 streamed 曲线，要么是 constant 曲线，不做插值。它在某一时刻的值是一个字：不晚于该时刻的最后一个键的第四个系数 `d`，或者那个常数。对于整数，这个字按 32 位有符号整数读，所以它的各位就是这个整数，而不是一个浮点数：3 是字 `00000003`，−1 是 `FFFFFFFF`。对于对象引用，这个字是一个 32 位浮点数，其值为 `objects` 中的位置。这类键的前三个系数没有意义，也不总是 0，读取者忽略它们。

数值以 Unity 坐标表示。时刻指 clip 时间，即播放位置加上 `start_time`。

## 3. 来源

一个 `AnimationClip`（类 74）。字取自 `m_MuscleClip.m_Clip.data`：先是 `m_StreamedClip.data`，然后是 `m_DenseClip.m_SampleArray`，最后是 `m_ConstantClip.data`。streamed 的字以整数存储。dense 采样与常数以 32 位浮点数存储，每个字就是文件为它存的那四个字节，不论它们按浮点数读是什么数。

绑定的脚本取自它所引用的 `MonoScript`：去掉 `.dll` 的 `m_AssemblyName`、`m_Namespace` 与 `m_ClassName`。脚本引用为空的绑定没有脚本。

二进制保存求值 clip 时所读的内容。它不保存引擎由曲线推算并存在一旁的值（`m_ValueArrayDelta` 与各平均速度），也不保存下列设置，对它们各只接受一个取值。

**二进制以外的结果：**

| 情况 | 结果 |
|---|---|
| `m_Legacy` 或 `m_Compressed` 为真，旧式表示的某个曲线列表（`m_FloatCurves`、`m_PPtrCurves`、`m_PositionCurves` 等）不为空，或 `m_WrapMode` 不为 0 | 错误 `unsupported` |
| `m_HasMotionFloatCurves` 为真，`m_IndexArray` 有不为 −1 的项，`m_ValueArrayReferencePose` 不为空，或 `m_StartX` 不是单位变换：该 clip 是人形 clip | 错误 `unsupported` |
| `m_MuscleClip` 的某项设置不同于在编辑器中制作的 clip 所具有的值：`m_LoopBlend`、`m_LoopBlendOrientation`、`m_LoopBlendPositionY`、`m_LoopBlendPositionXZ`、`m_KeepOriginalOrientation`、`m_KeepOriginalPositionXZ`、`m_HeightFromFeet` 与 `m_Mirror` 为假，`m_StartAtOrigin` 与 `m_KeepOriginalPositionY` 为真，`m_CycleOffset`、`m_OrientationOffsetY` 与 `m_Level` 为 0 | 错误 `unsupported` |
| 指向 `Transform` 的绑定，其属性不在 1 至 4 之内或不是浮点曲线；欧拉角绑定的 `custom_type` 不在 0 至 5 之内；某个绑定是序列化引用曲线；或某个绑定既是整数曲线又是对象引用曲线 | 错误 `unsupported` |
| 整数曲线或对象引用曲线既不是离散的 streamed 曲线也不是 constant 曲线，或某条离散的 streamed 曲线是浮点曲线 | 错误 `unsupported` |
| `pptrCurveMapping` 的某一项不是空引用 | 错误 `unsupported` |
| 某个绑定指向引擎自带资源中的脚本，任何资源包都不持有它 | 错误 `unsupported` |
| 某个事件带有对象参数 | 错误 `unsupported` |
| 曲线数与绑定取用的数目不同，某一帧被截断，某个键指向不存在的曲线，帧时间不递增，或 dense 采样数组不是 `frames` · `curves` 个值 | 错误 `malformed` |
| 某个帧时间不是有限数（没有键的最后一帧为 +∞ 除外）；浮点曲线的某个系数、dense 采样或常数不是有限数；或头里的某个数不是有限数 | 错误 `malformed` |

## 4. 容器

头是 JSON，补齐之前无多余空白，键的顺序与上表相同。值的写法同 [`scenario`](scenario.zh-CN.md#2-内容) 形式：布尔值写 `true` 或 `false`；字符串中 `"`、`\` 与控制字符转义，其他每个字符按其在 UTF-8 中的原样写出；整数写出全部数字。引擎以 32 位浮点数存储的数，即 `sample_rate`、`start_time` 与 `stop_time`，`dense` 的 `sample_rate` 与 `begin_time`，以及每个事件的 `time` 与 `float`，写成能读回同一个 32 位浮点数的最短十进制形式，可能带指数。其他的数都是整数；`path` 与 `attribute` 的各项是无符号 32 位整数。补齐使字从 4 字节的倍数处开始，小端机器上的读取者可以就地取用。没有编码参数，同一个 clip 总是给出相同的字节。

作为成员，二进制的扩展名为 `bin`。

## 5. 正确性

字就是存储的字，头保存求值所读的其余每个值，所以没有任何舍入或重新编码；§2 的规则即 Unity 的 streamed、dense 与 constant clip 的规则。特别是整数保留它的各位。游戏数据的整数曲线里，除了小的整数与 −1（`FFFFFFFF`），还有字 `7FC00000`：按浮点数读它不是数，按整数读它是 2143289344；读取者像对待整数曲线的每个字一样，把它当作这个整数，不对任何字作特殊处理。

持续集成用合成数值构造 clip，检查二进制的字节：布局与补齐，带离散曲线时的曲线顺序，绑定的各列及其共用的脚本，一个值为 −1 的整数常数和一个不是数的浮点常数，以及上述各种情况。原生构建与 WebAssembly 构建给出相同的字节，这一点在真实的资源包上用 WebAssembly 运行器（`tools/wasm-runner`）检查；持续集成中的比较尚在计划中。

在真实资源包上，每个二进制的每个字与对同一 clip 的独立解码比较；每条曲线由二进制在 clip 的两端、两端之外、其间的时刻以及键的时刻求值，所得值与独立解码逐位相等。

## 6. 版本

格式版本：1。上述任何内容的改动都会改变版本。
