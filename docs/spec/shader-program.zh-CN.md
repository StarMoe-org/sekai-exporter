# 着色器程序

[English](shader-program.md)

`shader-program` 形式是游戏的一个着色器在构建中为 OpenGL ES 保存的样子——它的属性、关键字、每个通道的状态以及每个程序的 GLSL ES 文本——写成一个 JSON 文档。转换器：`sekai-convert` 中的 `shader-program`（feature `shader`）。形式版本：1。

## 1. 运行时

在引擎之外用游戏自己的程序绘制游戏材质的渲染器：Moesekai 的音乐视频播放器用 WebGL 2 编译这些程序，按材质启用的关键字选择通道的程序，设置通道的状态，并把游戏脚本赋给 uniform 的值赋给它们。程序的输入就是[模型文件](model.zh-CN.md)为每个材质写出的内容：其着色器的名称、关键字与属性。

本形式把着色器作为数据给出。它不选择程序，不跟随指向另一着色器通道的通道，也不说明某个 uniform 的含义。

## 2. 内容

一个成员：

| 角色 | 内容 |
|---|---|
| `shader` | 一个 JSON 文档，扩展名 `json` |

```json
{
  "format": "shader-program",
  "version": 1,
  "name": "Hidden/Sekai/Live/Character/Toon-v3",
  "fallback": "",
  "properties": [
    { "name": "_MainTex", "type": 4, "flags": 0, "default": [0, 0, 0, 0], "texture": { "name": "white", "dimension": 2 } },
    { "name": "_Stencil", "type": 2, "flags": 0, "default": [1, 0, 0, 0] }
  ],
  "keywords": ["FOG_LINEAR", "_LAMBERT"],
  "keyword_flags": [0, 1],
  "sub_shaders": [
    { "lod": 0, "tags": { "RenderType": "Opaque" }, "passes": [
      { "kind": "pass", "name": "Base", "lod": 0, "tags": { "LIGHTMODE": "SRPDEFAULTUNLIT" },
        "state": {
          "cull": 2, "z_test": 4, "z_write": 1, "z_clip": 1, "conservative": 0,
          "offset_factor": 0, "offset_units": 0, "alpha_to_mask": 0,
          "blend": [{ "src": 1, "dst": 0, "src_alpha": 1, "dst_alpha": 0, "op": 0, "op_alpha": 0, "color_mask": 15 }],
          "stencil": {
            "ref": { "property": "_Stencil", "value": 0 }, "read_mask": 255, "write_mask": 255,
            "both": { "comp": 8, "pass": 2, "fail": 0, "z_fail": 0 },
            "front": { "comp": 8, "pass": 0, "fail": 0, "z_fail": 0 },
            "back": { "comp": 8, "pass": 0, "fail": 0, "z_fail": 0 }
          }
        },
        "programs": [
          { "keywords": [], "type": 4, "requirements": 33, "vertex": 0, "fragment": 1 },
          { "keywords": [1], "type": 4, "requirements": 33, "vertex": 0, "fragment": 2 }
        ] },
      { "kind": "use", "use": "Hidden/Sekai/Live/Reflection/Character-Caster" },
      { "kind": "grab", "texture": "_GrabTexture", "tags": { "LIGHTMODE": "ALWAYS" } }
    ] }
  ],
  "sources": ["#version 300 es\n…", "#version 300 es\n…", "#version 300 es\n…"]
}
```

| 键 | 值 |
|---|---|
| `format`、`version` | `"shader-program"` 与本文档格式的版本 1 |
| `name` | `m_ParsedForm.m_Name`，材质指明其着色器所用的名称。一个版本中的两个着色器可以同名 |
| `fallback` | `m_FallbackName`：引擎回退到的着色器的名称，或空字符串 |
| `properties` | 着色器声明的属性（`m_PropInfo.m_Props`），按存储顺序 |
| `keywords` | `m_KeywordNames`：着色器的关键字。程序按位置指明它们 |
| `keyword_flags` | `m_KeywordFlags`：每个关键字一个数。在游戏的着色器中，着色器声明为局部的关键字为 1，它只由材质启用；其余为 0，游戏还会对全部着色器一并启用它们 |
| `sub_shaders` | 子着色器（`m_SubShaders`），按存储顺序 |
| `sources` | 每个程序每个阶段的文本，不同的文本各一次，按程序首次指明它们的顺序，同一程序的顶点阶段在片元阶段之前 |

每个属性：

| 键 | 值 |
|---|---|
| `name` | `m_Name` |
| `type` | `m_Type`：0 颜色，1 向量，2 浮点数，3 带范围的浮点数，4 贴图 |
| `flags` | `m_Flags`：引擎存储的属性标志，例如标了 `[HDR]` 的颜色为 16 |
| `default` | `m_DefValue[0]` 至 `m_DefValue[3]`：颜色或向量的四个分量；浮点数取第一个；带范围的浮点数依次为取值、最小值与最大值 |
| `texture` | 贴图属性才有。`name`：其默认贴图的名称（`m_DefaultName`，例如 `white`、`black`、`gray` 或 `bump`）；`dimension`：`m_TexDim`，二维贴图为 2。其他属性没有此键 |

每个子着色器有 `lod`（`m_LOD`）、`tags`（`m_Tags`：从标签名到值的对象，按存储顺序）与 `passes`（按存储顺序）。通道有三种：

| `kind` | 键 |
|---|---|
| `"pass"` | 带程序的通道。`name`、`lod` 与 `tags`：其状态的 `m_Name`、`m_LOD` 与 `m_Tags`。`state`：见下。`programs`：它的 OpenGL ES 程序，按存储顺序；构建中没有时为空列表 |
| `"use"` | 代表另一着色器某个通道的通道（`UsePass`）。`use`：`m_UseName`，即那个着色器的名称、一个 `/` 和通道的名称。通道名称比较时不区分大小写 |
| `"grab"` | 把屏幕复制到一张贴图的通道（`GrabPass`）。`texture`：`m_TextureName`，复制结果所绑定的属性。`tags`：该通道的 `m_Tags` |

标签名按存储的样子写出；引擎把其中一些存成大写。

### 状态

`state` 的每个值要么是一个数，要么是 `{ "property": "<名称>", "value": n }`：这时状态取该名称的属性的值，先取材质的，否则取对全部着色器设置的属性；`value` 是存在名称旁边的数，在游戏的着色器中为 0。材质没有存储该属性时，它的值是着色器声明的值，即 `default` 的第一个分量。

| 键 | 存储为 | 值 |
|---|---|---|
| `cull` | `culling` | 不绘制的面：0 无，1 正面，2 背面 |
| `z_test` | `zTest` | 深度比较（见下） |
| `z_write` | `zWrite` | 通道写入深度时为 1，否则为 0 |
| `z_clip` | `zClip` | 深度按近平面与远平面裁剪时为 1，被钳制时为 0 |
| `conservative` | `conservative` | 保守光栅化为 1，否则为 0 |
| `offset_factor`、`offset_units` | `offsetFactor`、`offsetUnits` | 深度偏移 |
| `alpha_to_mask` | `alphaToMask` | alpha-to-coverage 为 1，否则为 0 |
| `blend` | `rtBlend0` 至 `rtBlend7` | 一项，用于每个渲染目标；`rtSeparateBlend` 为真时为八项，每个渲染目标一项 |
| `stencil` | | `ref`、`read_mask` 与 `write_mask`（`stencilRef`、`stencilReadMask`、`stencilWriteMask`），以及操作 `both`、`front` 与 `back`（`stencilOp`、`stencilOpFront`、`stencilOpBack`）：着色器为所有面、为正面、为背面写明的内容。在游戏的着色器中，`front` 与 `back` 从未写明，其比较为 8，各操作为 0 |

`blend` 的一项有 `src` 与 `dst`（`srcBlend`、`destBlend`：源与目标的因子）、`src_alpha` 与 `dst_alpha`（`srcBlendAlpha`、`destBlendAlpha`：alpha 的同样两项）、`op` 与 `op_alpha`（`blendOp`、`blendOpAlpha`）以及 `color_mask`（`colMask`）。因子为 1 和 0、操作为 0 时源保持原样：该通道不混合。模板操作的一项有 `comp`（比较）以及 `pass`、`fail` 与 `z_fail`（`zFail`）：两项测试都通过时、模板测试失败时、深度测试失败时的操作。

这些数即引擎各枚举的数值：

| 值 | 数值 |
|---|---|
| 比较 | 0 禁用，1 从不，2 小于，3 等于，4 小于等于，5 大于，6 不等于，7 大于等于，8 总是 |
| 混合因子 | 0 零，1 一，2 目标颜色，3 源颜色，4 一减目标颜色，5 源 alpha，6 一减源颜色，7 目标 alpha，8 一减目标 alpha，9 源 alpha 饱和，10 一减源 alpha |
| 混合操作 | 0 加，1 减，2 反向减，3 最小值，4 最大值 |
| 颜色掩码 | 各项之和：alpha 为 1，蓝为 2，绿为 4，红为 8 |
| 模板操作 | 0 保持，1 置零，2 替换，3 递增并钳制，4 递减并钳制，5 取反，6 递增并回绕，7 递减并回绕 |

### 程序

`programs` 的每一项：

| 键 | 值 |
|---|---|
| `keywords` | `m_KeywordIndices`：编译该程序时所带的关键字，以 `keywords` 中的位置表示 |
| `type` | `m_GpuProgramType`：4 为 OpenGL ES 3.0，其文本以 `#version 300 es` 开头；3 为 OpenGL ES 3.1（`#version 310 es`）；2 为带 Android 扩展包的 OpenGL ES 3.1 |
| `requirements` | `m_ShaderRequirements`：程序所需的特性，即引擎的位掩码 |
| `vertex`、`fragment` | 顶点阶段与片元阶段的文本，以 `sources` 中的位置表示 |

绘制一个通道所用的程序，是其关键字恰为「该通道各程序所指明的关键字当中已启用的那些」的程序。材质启用它存储的关键字（模型文件中材质的 `keywords.valid`）。在游戏的着色器中，一个通道对一组关键字至多有一个程序。

`sources` 的每个文本是某一阶段的一份完整的 GLSL ES 着色器，各行以换行符分隔，`#version` 行在最前。文本即存储的文本。其中大多数把 uniform 的位置与 uniform 块的绑定声明在宏 `UNITY_SUPPORTS_UNIFORM_LOCATION` 之后，文本把该宏定义为 1；OpenGL ES 3.0 与 WebGL 2 没有这类布局限定符，面向它们的读取者把该定义改为 0，文本为此留有相应的分支。程序以语义为其顶点输入命名，例如 `in_POSITION0`、`in_NORMAL0` 与 `in_TEXCOORD0`，以属性和引擎变量的名称为其 uniform 命名；读取者从链接后的程序中找到二者。

## 3. 来源

**根对象：**容器列出的每个 `Shader`（类 48）。本形式不读游戏数据表。

容器没有列出的着色器（例如音乐视频特效的资源包自己携带的着色器）不是根对象。当 [`music-video-effect`](music-video-effect.zh-CN.md#模型文件) 形式的模型文件中有材质使用这样的着色器时，该形式把它的文档写成自己资产的成员 `shader/<n>`，字节与本形式相同，并由材质指明这个成员。特效单元的身份只含该形式的版本，因此本形式文档的任何改动，都需要本形式与 `music-video-effect` 同时换新版本。

**读取的字段。** 取自 `m_ParsedForm`：`m_Name`、`m_FallbackName`、`m_PropInfo` 的属性、`m_KeywordNames`、`m_KeywordFlags` 与 `m_SubShaders`。取自每个通道：`m_Type`、`m_UseName`、`m_TextureName`、`m_Name`、`m_Tags`、状态 `m_State` 与程序 `progVertex.m_PlayerSubPrograms`。取自着色器：`platforms`、`offsets`、`compressedLengths`、`decompressedLengths` 与 `compressedBlob`，它们保存程序文本。

带程序的通道，其名称与标签是其状态的名称与标签；复制屏幕的通道，其标签在通道上；代表另一通道的通道二者皆无。

**程序。** 构建把一个通道的 OpenGL ES 程序放在 `progVertex` 中，顶点阶段与片元阶段在一起，其他图形接口的程序与它们并列。`m_PlayerSubPrograms` 是列表的列表；其中不为空的各个列表保存相同的程序，本形式读取第一个。本形式写出类型为 2、3 与 4 的程序，略去其他程序，例如 Vulkan 的程序。

**程序文本。** `platforms` 列出着色器为之构建的图形接口；OpenGL ES 3 为 9。对该项的位置 `p`，`compressedBlob` 保存一个或多个段：第 `i` 段是位于 `offsets[p][i]` 的 `compressedLengths[p][i]` 个字节，为一个解压后 `decompressedLengths[p][i]` 字节的 LZ4 块。任何两段都不共用字节，LZ4 块解压后至多增长 255 倍。下文所有整数均为 32 位小端。第 0 段以一张表开头：条目数，然后每个条目依次为其偏移、长度与所在的段。一个程序的条目是位于其 `m_BlobIndex` 的条目：

| 内容 | 大小 |
|---|---|
| 条目的版本 202012090 | 4 |
| 程序的类型，等于其 `m_GpuProgramType` | 4 |
| 本形式不读的四个数 | 16 |
| 关键字的个数，然后每个关键字：其长度、其 UTF-8 字节，以及补到 4 字节倍数的填充 | |
| 程序文本的长度，然后是其 UTF-8 字节 | |
| 本形式不读的内容 | |

条目的关键字按名称即 `m_KeywordIndices` 的那些，顺序不一定相同。程序文本依次保存两个阶段：`#ifdef VERTEX` 与闭合它的 `#endif` 之间的行是顶点阶段，`#ifdef FRAGMENT` 与其 `#endif` 之间的行是片元阶段，写出时都不含这两行。比较一行时先去掉两端的空白；闭合某一阶段的 `#endif`，通过数它内部打开的条件编译来确定。

**不读取：**属性的说明与特性标注以及自定义编辑器的名称，它们供编辑器使用；固定管线的雾与光照状态；构建为每个程序记录的参数，读取者可从链接后的程序中得到；以及着色器对其通道和回退所指着色器的引用。

**文档以外的结果：**

| 情况 | 结果 |
|---|---|
| 某个通道的类型不是带程序的通道、代表另一通道的通道或复制屏幕的通道 | 错误 `unsupported` |
| 着色器带有材质不能替换的贴图（`m_NonModifiableTextures`），或其解析形式中有 `m_Dependencies` | 错误 `unsupported` |
| 某个通道有 OpenGL ES 程序，而 `platforms` 没有列出 OpenGL ES 3 | 错误 `unsupported` |
| 某个通道在 `progVertex` 之外有程序，在 `m_SubPrograms` 中有程序，或 `m_PlayerSubPrograms` 中有两个不同的列表 | 错误 `unsupported` |
| 某个通道在其种类不应有名称或标签之处（见上）有名称或标签 | 错误 `unsupported` |
| 某个 blob 条目是其他版本，无论版本之后是什么 | 错误 `unsupported` |
| 某个程序文本含有回车符、在两个阶段之外有文本、某个阶段出现两次，或缺少某个阶段或其结尾 | 错误 `unsupported` |
| `m_ShaderRequirements` 为负或超出 2^53 | 错误 `unsupported` |
| `m_KeywordFlags` 与 `m_KeywordNames` 长度不同，或某个程序指明不存在的关键字 | 错误 `malformed` |
| 某个段、那张表或某个条目超出保存它的字节，两段共用字节，某个段声称的长度超过其存储字节的 256 倍或解压后不是其应有的长度，或某个条目在内容结束之前就结束 | 错误 `malformed` |
| blob 条目的类型或关键字与其程序的不同，或某个文本不是 UTF-8 | 错误 `malformed` |
| 某个子着色器或通道有重复的标签 | 错误 `malformed` |
| `default` 的某一项或 `state` 的某个值是非有限的浮点数 | 错误 `malformed` |

## 4. 容器

文档是不含无意义空白的 UTF-8 JSON，键按上文顺序排列。值的写法同 [`scenario`](scenario.zh-CN.md#2-内容) 形式：字符串中 `"`、`\` 与控制字符转义，其他每个字符按其在 UTF-8 中的原样写出；整数写出全部数字。引擎以 32 位浮点数存储的数，即 `default` 的各项与 `state` 的各个值（无论是数，还是属性名旁的 `value`），写成能读回同一个 32 位浮点数的最短十进制形式，可能带指数。其他的数都是整数。没有编码参数，同一个着色器总是给出相同的字节。

## 5. 正确性

文档保存每个程序存储的状态与存储的文本，因此按引擎的方式设置状态并运行程序的渲染器，画出的内容与游戏相同。把文本拆成两个阶段不改变编译器看到的任何内容：文本在两个阶段之外没有任何内容，而一个阶段就是只定义该阶段的宏时文本所剩下的部分。

在真实资源包上，转换一个版本的着色器资源包（`shader/…` 与 `mysekai/shader`）中的每个着色器之后：

- 类型为 4 的每个程序，在按 §2 对 uniform 位置做了改动之后，在 WebGL 2 上下文中编译并链接，除 `Mysekai/Fixture/Road` 带关键字 `INSTANCING_ON` 的程序外全部链接成功：这些程序的顶点阶段声明了存储缓冲（`layout(std430) buffer`），OpenGL ES 3.0 与 WebGL 2 都没有；类型为 3 的程序需要 OpenGL ES 3.1，WebGL 2 不提供；
- 每个 `use` 按其着色器的名称、以及不区分大小写的通道名称在这些文档中查找，都恰好找到一个通道；
- 每个文档与本规格的一个独立实现所给出的文档比较。

游戏的一个版本中有一对同名的着色器，由内容相同的两个文件构建；按名称查找着色器的读取者任取其一。

`crates/sekai-convert` 的测试（`tests/shader.rs`）用内存中构造的着色器检查：

- 根规则：容器列出的着色器是根，没有容器路径的着色器不是；
- 一个着色器的文档，它带两个子着色器、三种通道、各种类型的属性、为数以及指明属性的状态值、分开的混合状态，以及共用某个阶段的程序；
- blob：多个段、与那张表不在同一段的条目，以及顺序与程序不同的关键字；
- 其他类型的程序被略去，没有 OpenGL ES 程序的通道有一个空列表；
- §3 的各种情况；
- 同一个着色器两次给出相同的字节，估计的内存计入 blob 解压出的各段。

原生构建与 WebAssembly 构建给出相同的字节，这一点在真实的资源包上用 WebAssembly 运行器（`tools/wasm-runner`）检查；持续集成中的比较尚在计划中。

## 6. 版本

| 版本 | 变更 |
|---|---|
| 1 | 第一版 |
