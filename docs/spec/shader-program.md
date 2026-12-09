# Shader program

[中文](shader-program.zh-CN.md)

The `shader-program` form is a shader of the game as the build holds it for OpenGL ES — its properties, its keywords, the state of every pass and the GLSL ES text of every program — as one JSON document. Converter: `shader-program` in `sekai-convert` (feature `shader`). Form version: 1.

## 1. Runtime

Renderers outside the engine that draw the game's materials with the game's own programs: Moesekai's music video player compiles the programs with WebGL 2, chooses the program of a pass by the keywords a material enables, sets the state of the pass, and gives the uniforms the values the game's scripts give them. The inputs of the programs are those a [model file](model.md) writes for each material: the name of its shader, its keywords and its properties.

The form gives a shader as data. It does not choose a program, follow a pass that names a pass of another shader, or say what a uniform means.

## 2. Contents

One member:

| Role | Content |
|---|---|
| `shader` | A JSON document, extension `json` |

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

| Key | Value |
|---|---|
| `format`, `version` | `"shader-program"` and the version of this document format, 1 |
| `name` | `m_ParsedForm.m_Name`, the name a material refers to its shader by. Two shaders of a version can have the same name |
| `fallback` | `m_FallbackName`: the name of the shader the engine falls back to, or an empty string |
| `properties` | The properties the shader declares (`m_PropInfo.m_Props`), in stored order |
| `keywords` | `m_KeywordNames`: the keywords of the shader. Programs name them by position |
| `keyword_flags` | `m_KeywordFlags`: one number for each keyword. In the shaders of the game it is 1 for a keyword the shader declares as local, which only a material enables, and 0 for the others, which the game also enables for all shaders at once |
| `sub_shaders` | The subshaders (`m_SubShaders`), in stored order |
| `sources` | The text of each stage of each program, each different text once, in the order the programs first name them, the vertex stage of a program before its fragment stage |

Each property:

| Key | Value |
|---|---|
| `name` | `m_Name` |
| `type` | `m_Type`: 0 a colour, 1 a vector, 2 a float, 3 a float with a range, 4 a texture |
| `flags` | `m_Flags`: the flags of the property as the engine stores them, such as 16 for a colour marked `[HDR]` |
| `default` | `m_DefValue[0]` to `m_DefValue[3]`: the four components of a colour or a vector; for a float the first; for a range the value, the minimum and the maximum |
| `texture` | For a texture, `name`: the name of its default texture (`m_DefaultName`, such as `white`, `black`, `gray` or `bump`), and `dimension`: `m_TexDim`, 2 for a two-dimensional texture. Absent otherwise |

Each subshader holds `lod` (`m_LOD`), `tags` (`m_Tags`: an object from tag name to value, in stored order) and `passes`, in stored order. A pass is one of three kinds:

| `kind` | Keys |
|---|---|
| `"pass"` | A pass with programs. `name`, `lod` and `tags`: the `m_Name`, `m_LOD` and `m_Tags` of its state. `state`: below. `programs`: its programs for OpenGL ES, in stored order; the list is empty when the build holds none |
| `"use"` | A pass that stands for a pass of another shader (`UsePass`). `use`: `m_UseName`, the name of that shader, a `/`, and the name of the pass. Pass names compare without regard to case |
| `"grab"` | A pass that copies the screen into a texture (`GrabPass`). `texture`: `m_TextureName`, the property the copy is bound to. `tags`: the `m_Tags` of the pass |

Tag names are written as stored; the engine stores some of them in upper case.

### State

Every value of `state` is either a number, or `{ "property": "<name>", "value": n }`: the state then takes the value of the property of that name, from the material and otherwise from the properties set for all shaders; `value` is the number stored beside the name, 0 in the shaders of the game. A material that does not store the property has the value the shader declares, the first component of `default`.

| Key | Stored as | Value |
|---|---|---|
| `cull` | `culling` | The faces not drawn: 0 none, 1 front, 2 back |
| `z_test` | `zTest` | The depth comparison (below) |
| `z_write` | `zWrite` | 1 when the pass writes depth, 0 otherwise |
| `z_clip` | `zClip` | 1 when depth is clipped to the near and far planes, 0 when it is clamped |
| `conservative` | `conservative` | 1 for conservative rasterization, 0 otherwise |
| `offset_factor`, `offset_units` | `offsetFactor`, `offsetUnits` | The depth offset |
| `alpha_to_mask` | `alphaToMask` | 1 for alpha-to-coverage, 0 otherwise |
| `blend` | `rtBlend0` to `rtBlend7` | One entry, for every render target; or eight entries, one for each render target, when `rtSeparateBlend` is set |
| `stencil` | | `ref`, `read_mask` and `write_mask` (`stencilRef`, `stencilReadMask`, `stencilWriteMask`), and the operations `both`, `front` and `back` (`stencilOp`, `stencilOpFront`, `stencilOpBack`): what the shader states for all faces, for front faces and for back faces. In the shaders of the game `front` and `back` are never stated and hold a comparison of 8 and operations of 0 |

An entry of `blend` holds `src` and `dst` (`srcBlend`, `destBlend`: the factors of the source and of the destination), `src_alpha` and `dst_alpha` (`srcBlendAlpha`, `destBlendAlpha`: the same for alpha), `op` and `op_alpha` (`blendOp`, `blendOpAlpha`) and `color_mask` (`colMask`). The factors 1 and 0 with operation 0 leave the source as it is: the pass does not blend. An entry of the stencil operations holds `comp` (the comparison), and `pass`, `fail` and `z_fail` (`zFail`): the operation when both tests pass, when the stencil test fails, and when the depth test fails.

The numbers are those of the engine's enumerations:

| Value | Numbers |
|---|---|
| Comparison | 0 disabled, 1 never, 2 less, 3 equal, 4 less or equal, 5 greater, 6 not equal, 7 greater or equal, 8 always |
| Blend factor | 0 zero, 1 one, 2 destination colour, 3 source colour, 4 one minus destination colour, 5 source alpha, 6 one minus source colour, 7 destination alpha, 8 one minus destination alpha, 9 source alpha saturated, 10 one minus source alpha |
| Blend operation | 0 add, 1 subtract, 2 reverse subtract, 3 minimum, 4 maximum |
| Colour mask | The sum of 1 for alpha, 2 for blue, 4 for green and 8 for red |
| Stencil operation | 0 keep, 1 zero, 2 replace, 3 increment and clamp, 4 decrement and clamp, 5 invert, 6 increment and wrap, 7 decrement and wrap |

### Programs

Each entry of `programs`:

| Key | Value |
|---|---|
| `keywords` | `m_KeywordIndices`: the keywords the program was compiled with, as positions in `keywords` |
| `type` | `m_GpuProgramType`: 4 for OpenGL ES 3.0, whose text starts with `#version 300 es`; 3 for OpenGL ES 3.1 (`#version 310 es`); 2 for OpenGL ES 3.1 with the Android extension pack |
| `requirements` | `m_ShaderRequirements`: the features the program needs, as the engine's bit mask |
| `vertex`, `fragment` | The texts of the vertex stage and of the fragment stage, as positions in `sources` |

A pass is drawn with the program whose keywords are the enabled ones among the keywords that the programs of the pass name. A material enables the keywords it stores (`keywords.valid` of a model file's material). In the shaders of the game, a pass has at most one program for a set of keywords.

Each text of `sources` is a complete GLSL ES shader of one stage, with its lines separated by a line feed and its `#version` line first. The texts are as stored. Most of them declare the locations of uniforms and the bindings of uniform blocks behind the macro `UNITY_SUPPORTS_UNIFORM_LOCATION`, which the text defines as 1; OpenGL ES 3.0 and WebGL 2 have no such layout qualifiers, and a reader for them changes that definition to 0, for which the text provides. A program names its vertex inputs after their semantics, such as `in_POSITION0`, `in_NORMAL0` and `in_TEXCOORD0`, and its uniforms after the properties and the engine's variables; a reader finds both in the linked program.

## 3. Sources

**Root objects:** every `Shader` (class 48) that a container lists. The form does not read game data tables.

A shader that no container lists, such as one that a bundle of the effects of the music videos carries itself, is not a root. The [`music-video-effect`](music-video-effect.md#the-model-file) form writes the document of such a shader, when a material of its model file uses it, as a member `shader/<n>` of its asset, with the same bytes as this form, and the material names that member. The identities of the effect units hold only the version of that form, so a change to the document of this form needs a new version of this form and of `music-video-effect` both.

**Fields read.** From `m_ParsedForm`: `m_Name`, `m_FallbackName`, the properties of `m_PropInfo`, `m_KeywordNames`, `m_KeywordFlags` and `m_SubShaders`. From each pass: `m_Type`, `m_UseName`, `m_TextureName`, `m_Name`, `m_Tags`, the state `m_State` and the programs `progVertex.m_PlayerSubPrograms`. From the shader: `platforms`, `offsets`, `compressedLengths`, `decompressedLengths` and `compressedBlob`, which hold the program texts.

The name and the tags of a pass with programs are those of its state; a pass that copies the screen has its tags on the pass, and a pass that stands for another has neither.

**Programs.** The build holds the programs of a pass for OpenGL ES in `progVertex`, vertex and fragment stages together, and those for other graphics interfaces beside them. `m_PlayerSubPrograms` is a list of lists; those that are not empty hold the same programs, and the form reads the first of them. The form writes those of type 2, 3 and 4 and leaves out the others, such as the programs for Vulkan.

**Program text.** `platforms` lists the graphics interfaces the shader was built for; OpenGL ES 3 is 9. For the position `p` of that entry, `compressedBlob` holds one or more segments: segment `i` is `compressedLengths[p][i]` bytes at `offsets[p][i]`, an LZ4 block of `decompressedLengths[p][i]` bytes. No two segments share bytes, and an LZ4 block grows at most 255 times. All integers below are 32-bit and little-endian. Segment 0 starts with a table: the number of entries, then for each entry its offset, its length and the segment that holds it. The entry of a program is the entry at its `m_BlobIndex`:

| Content | Size |
|---|---|
| The version of the entry, 202012090 | 4 |
| The type of the program, equal to its `m_GpuProgramType` | 4 |
| Four numbers the form does not read | 16 |
| The number of keywords, then each keyword: its length, its UTF-8 bytes, and padding up to a multiple of 4 bytes | |
| The length of the program text, then its UTF-8 bytes | |
| Content the form does not read | |

The keywords of an entry are those of `m_KeywordIndices` by name, not always in the same order. The program text holds the two stages one after the other: the lines between `#ifdef VERTEX` and the `#endif` that closes it are the vertex stage, and those between `#ifdef FRAGMENT` and its `#endif` the fragment stage, each written without those two lines. A line is compared after removing the white space at its ends, and the `#endif` that closes a stage is found by counting the conditionals that open inside it.

**Not read:** the descriptions and the attributes of properties and the name of the custom editor, which serve the editor; the fog and lighting state of the fixed-function pipeline; the parameters the build records for each program, which a reader finds in the linked program; and the references of the shader to the shaders its passes and its fallback name.

**Outcomes other than a document:**

| Case | Result |
|---|---|
| A pass has a type other than a pass with programs, a pass that stands for another and a pass that copies the screen | Error `unsupported` |
| The shader holds textures a material cannot replace (`m_NonModifiableTextures`), or `m_Dependencies` in its parsed form | Error `unsupported` |
| A pass has programs for OpenGL ES and `platforms` does not list OpenGL ES 3 | Error `unsupported` |
| A pass holds programs outside `progVertex`, programs in `m_SubPrograms`, or two lists of `m_PlayerSubPrograms` that differ | Error `unsupported` |
| A pass has a name or tags where its kind has none (above) | Error `unsupported` |
| A blob entry has another version, whatever follows its version | Error `unsupported` |
| A program text holds a carriage return, text outside its two stages, a stage twice, or lacks a stage or the end of one | Error `unsupported` |
| `m_ShaderRequirements` is negative or beyond 2^53 | Error `unsupported` |
| `m_KeywordFlags` and `m_KeywordNames` differ in length, or a program names a keyword that does not exist | Error `malformed` |
| A segment, the table or an entry lies outside the bytes that hold it, two segments share bytes, a segment claims a length beyond 256 times its stored bytes or does not decompress to its length, or an entry ends before its content | Error `malformed` |
| The type or the keywords of a blob entry differ from those of its program, or a text is not UTF-8 | Error `malformed` |
| A subshader or a pass has a tag twice | Error `malformed` |
| An entry of `default` or a value of `state` is a float that is not finite | Error `malformed` |

## 4. Container

The document is UTF-8 JSON without insignificant whitespace, with the keys in the order above. Values are written as in the [`scenario`](scenario.md#2-contents) form: strings with `"`, `\` and control characters escaped and every other character as it is in UTF-8, and integers with all their digits. The numbers the engine stores as 32-bit floats, the entries of `default` and the values of `state`, numbers and the `value` beside a property name alike, are written as the shortest decimal that reads back to the same 32-bit float, possibly with an exponent. Every other number is an integer. There are no encoding parameters, and the same shader always gives the same bytes.

## 5. Correctness

The document holds the stored state and the stored text of each program, so a renderer that sets the state and runs the programs as the engine does draws what the game draws. Splitting a text into its stages changes nothing a compiler sees: the text holds nothing outside the two stages, and a stage is what remains of the text when the macro of that stage alone is defined.

On real bundles, with every shader of the shader bundles of a version converted (`shader/…` and `mysekai/shader`):

- every program of type 4 is compiled and linked in a WebGL 2 context, after the change of §2 for the locations of uniforms, and all of them link but those of `Mysekai/Fixture/Road` with the keyword `INSTANCING_ON`, whose vertex stage declares a storage buffer (`layout(std430) buffer`), which neither OpenGL ES 3.0 nor WebGL 2 has; the programs of type 3 need OpenGL ES 3.1, which WebGL 2 does not offer;
- every `use` is looked up among the documents by the name of its shader and, without regard to case, of its pass, and finds exactly one pass;
- every document is compared with that of an independent implementation of this specification.

A version of the game holds one pair of shaders with the same name, built from two files with the same content; a reader that finds shaders by name takes either.

In the tests of `crates/sekai-convert` (`tests/shader.rs`), a shader built in memory checks:

- the root rule: shaders that a container lists, and no shader without a container path;
- the document of a shader with two subshaders, the three kinds of pass, properties of every type, state values that are numbers and that name properties, separate blend states, and programs that share a stage;
- the blob: several segments, entries in another segment than the table, and keywords in another order than the program's;
- that programs of other types are left out and that a pass without programs for OpenGL ES has an empty list;
- each of the cases of §3;
- that the same shader gives the same bytes twice, and that the estimated memory counts the segments the blob decompresses to.

That the native build and the WebAssembly build give the same bytes is checked on real bundles with the WebAssembly runner (`tools/wasm-runner`); a comparison in continuous integration is planned.

## 6. Version

| Version | Change |
|---|---|
| 1 | First version |
