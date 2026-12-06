# Clip binaries

[中文](clip-binaries.zh-CN.md)

A clip binary holds the curve data of one Unity `AnimationClip` as the engine stores it: the 32-bit words of its streamed, dense and constant clips, unchanged, after a header that gives the bindings and the events. A program that evaluates it as described here gets the values the engine gets from the clip. Asset forms whose clips are long or many, such as the [music video forms](music-video.md), use it as a member. It is not an asset form of its own.

## 1. Runtime

Programs that play the game's animation clips with the game's semantics and read them in bulk: Moesekai's music video player, which binds each curve to a node, a blend shape or a field of a component by the hashes Unity binds it by, and evaluates it as Unity does.

A [clip document](clip-documents.md) holds the same curves as JSON, one entry per curve. The clips of one music video hold some seven million words for five performers, which JSON would write several times larger, and a clip may hold integers, which the engine stores as bit patterns in place of the 32-bit floats: a pattern that is not a number as a float has no JSON number. The binary keeps the words, so a reader takes them as they are stored and reads each as what its binding says it is.

## 2. Contents

All integers are little-endian.

| Offset | Size | Content |
|---|---|---|
| 0 | 4 | The bytes `53 4B 43 4C` (`SKCL`) |
| 4 | 4 | The version of this format, 1, as an unsigned 32-bit integer |
| 8 | 4 | `H`: the length of the header in bytes, a multiple of 4, as an unsigned 32-bit integer |
| 12 | 4 | `W`: the number of words, as an unsigned 32-bit integer |
| 16 | `H` | The header: UTF-8 JSON, followed by spaces (`20`) up to a multiple of 4 bytes |
| 16 + `H` | 4 · `W` | The words: those of the streamed clip, then of the dense clip, then of the constant clip |

The file ends after the last word.

### Header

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

| Key | Value |
|---|---|
| `name` | `m_Name` |
| `sample_rate` | `m_SampleRate`, in frames per second |
| `start_time`, `stop_time` | `m_MuscleClip.m_StartTime` and `m_StopTime`, in seconds |
| `loop` | `m_MuscleClip.m_LoopTime`: whether the clip starts again at its end |
| `root_transform` | `m_HasGenericRootTransform`: whether the clip drives the transform of the animated object itself, whose path is empty |
| `streamed` | `words`: the number of words of the streamed clip. `curves`: its `curveCount`, the number of its curves that are not discrete. `discrete_curves`: its `discreteCurveCount`, the number of its discrete curves. The streamed clip has `curves` + `discrete_curves` curves |
| `dense` | `words`: the number of words of the dense clip, `frames` · `curves`. `curves`, `frames`, `sample_rate` and `begin_time`: its `m_CurveCount`, `m_FrameCount`, `m_SampleRate` and `m_BeginTime` |
| `constant` | `words` and `curves`: the number of values of the constant clip, so the two are equal |
| `scripts` | The scripts the bindings name, each once, in the order the bindings first name them, as `"<assembly>/<namespace>.<class>"` |
| `bindings` | The bindings of `m_ClipBindingConstant.genericBindings`, in stored order, by column: entry `i` of every array belongs to binding `i` |
| `objects` | One entry per entry of `m_ClipBindingConstant.pptrCurveMapping`, the objects that curves of object references name by position. Every entry is `null`: a null reference (§3) |
| `events` | `m_Events`, in stored order |

The `words` of the three clips add up to `W`.

The columns of `bindings`:

| Key | Value |
|---|---|
| `path` | The binding's `path`: the CRC-32 of the path of the target below the animated object, and 0 for the animated object itself |
| `attribute` | The binding's `attribute`: for a `Transform`, the number of the property (below); for a blend shape, the CRC-32 of the channel name, such as `crc32("BS_eye.eye_close")`; otherwise the CRC-32 of the property name, such as `crc32("field of view")` or `crc32("rimColor.r")` |
| `class_id` | The binding's `typeID`: the class of the component the curve drives |
| `custom_type` | The binding's `customType`. For Euler angles (`Transform` attribute 4) it is the order of the rotations (below) |
| `script` | For a binding to a script component, the position of its script in `scripts`; otherwise −1 |
| `value_type` | 0: a 32-bit float. 1: a 32-bit signed integer, the binding's `isIntCurve`. 2: a reference to an object, the binding's `isPPtrCurve` |

Each entry of `events` has the keys `time` (seconds), `function` (`functionName`), `data` (the string parameter), `float` (`floatParameter`) and `int` (`intParameter`).

The orders of the rotations, the engine's `RotationOrder`:

| `custom_type` | The rotations, from the one applied first |
|---|---|
| 0 | About X, then Y, then Z |
| 1 | About X, then Z, then Y |
| 2 | About Y, then Z, then X |
| 3 | About Y, then X, then Z |
| 4 | About Z, then X, then Y: the order of [clip documents](clip-documents.md#2-contents) |
| 5 | About Z, then Y, then X |

### Curves

The curves are numbered as the engine numbers them: the streamed curves that are not discrete, then the discrete streamed curves, then the dense curves, then the constant curves. The bindings take the curves in this order: a `Transform` binding takes as many consecutive curves as its property has components (the table of [clip documents](clip-documents.md#2-contents): 3 for a position, a scale and Euler angles, 4 for a quaternion), and every other binding takes one.

The words of each clip are read as follows.

- **Streamed.** A sequence of frames. A frame is a time (a 32-bit float), a key count *n* (a 32-bit integer) and *n* keys. A key is five words: a curve index and the coefficients `a`, `b`, `c` and `d` (32-bit floats). A key starts a segment of its curve at the frame's time; the first frame is at −3.4028235 × 10³⁸, so every time has a segment. The sequence may end with a frame at +∞ that holds no keys.
- **Dense.** `frames` frames of `curves` values each, frame after frame. The samples of dense curve *i* are value *i* of each frame.
- **Constant.** Value *i* is constant curve *i*.

A curve of floats (`value_type` 0) has the value that the rules of [clip documents](clip-documents.md#2-contents) give, in 32-bit arithmetic, except that Euler angles are applied in the order their binding's `custom_type` names, where clip documents always apply them about Z, then X, then Y.

A curve of integers or of object references (`value_type` 1 or 2) is either a discrete streamed curve or a constant curve, and is not interpolated. Its value at a time is one word: the fourth coefficient, `d`, of the last key at or before that time, or the constant. For integers the word is read as a 32-bit signed integer, so its bits are the integer and not a float: 3 is the word `00000003`, and −1 is `FFFFFFFF`. For object references the word is a 32-bit float whose value is a position in `objects`. The first three coefficients of such a key mean nothing and are not always 0; a reader ignores them.

Values are in Unity's coordinates. A time is the clip time: the playback position plus `start_time`.

## 3. Sources

One `AnimationClip` (class 74). The words are those of `m_MuscleClip.m_Clip.data`: `m_StreamedClip.data`, then `m_DenseClip.m_SampleArray`, then `m_ConstantClip.data`. The streamed words are stored as integers. The dense samples and the constants are stored as 32-bit floats, and each word is the four bytes the file stores for one, whatever number they are as a float.

A binding's script is read from the `MonoScript` it refers to: `m_AssemblyName` without `.dll`, `m_Namespace` and `m_ClassName`. A binding whose script reference is null has no script.

The binary holds what evaluating the clip reads. It does not hold the values the engine derives from the curves and stores beside them, `m_ValueArrayDelta` and the average speeds, nor the settings below, of which it accepts one value each.

**Outcomes other than a binary:**

| Case | Result |
|---|---|
| `m_Legacy` or `m_Compressed` is set, a curve list of the legacy representation (`m_FloatCurves`, `m_PPtrCurves`, `m_PositionCurves` and the others) is not empty, or `m_WrapMode` is not 0 | Error `unsupported` |
| `m_HasMotionFloatCurves` is set, an entry of `m_IndexArray` is not −1, `m_ValueArrayReferencePose` is not empty, or `m_StartX` is not the identity: the clip is a humanoid clip | Error `unsupported` |
| A setting of `m_MuscleClip` differs from the value that clips made in the editor have: `m_LoopBlend`, `m_LoopBlendOrientation`, `m_LoopBlendPositionY`, `m_LoopBlendPositionXZ`, `m_KeepOriginalOrientation`, `m_KeepOriginalPositionXZ`, `m_HeightFromFeet` and `m_Mirror` false, `m_StartAtOrigin` and `m_KeepOriginalPositionY` true, `m_CycleOffset`, `m_OrientationOffsetY` and `m_Level` 0 | Error `unsupported` |
| A binding to a `Transform` has an attribute other than 1 to 4 or is not a curve of floats, a binding to Euler angles has a `custom_type` other than 0 to 5, a binding is a serialized-reference curve, or a binding is both an integer and an object-reference curve | Error `unsupported` |
| A curve of integers or of object references is neither a discrete streamed curve nor a constant curve, or a discrete streamed curve is a curve of floats | Error `unsupported` |
| An entry of `pptrCurveMapping` is not a null reference | Error `unsupported` |
| A binding names a script of the engine's own resources, which no bundle holds | Error `unsupported` |
| An event has an object parameter | Error `unsupported` |
| The number of curves differs from the number the bindings take, a frame is cut short, a key names a curve that does not exist, frame times do not increase, or the dense sample array does not hold `frames` · `curves` values | Error `malformed` |
| A frame time is not finite, other than +∞ for a last frame without keys; a coefficient, a dense sample or a constant of a curve of floats is not finite; or a number of the header is not finite | Error `malformed` |

## 4. Container

The header is JSON without insignificant whitespace before its padding, with the keys in the order of the tables above. Values are written as in the [`scenario`](scenario.md#2-contents) form: booleans as `true` or `false`, strings with `"`, `\` and control characters escaped and every other character as it is in UTF-8, and integers with all their digits. The numbers the engine stores as 32-bit floats, `sample_rate`, `start_time` and `stop_time`, the `sample_rate` and `begin_time` of `dense`, and the `time` and `float` of each event, are written as the shortest decimal that reads back to the same 32-bit float, possibly with an exponent. Every other number is an integer; the entries of `path` and `attribute` are unsigned 32-bit integers. The padding makes the words start at a multiple of 4 bytes, so a reader on a little-endian machine can take them in place. There are no encoding parameters, and the same clip always gives the same bytes.

As a member the binary has the extension `bin`.

## 5. Correctness

The words are the stored words and the header holds every other value that evaluation reads, so nothing is rounded or re-encoded, and the rules of §2 are those of Unity's streamed, dense and constant clips. In particular an integer keeps its bits. Besides small integers and −1 (`FFFFFFFF`), the integer curves of the game's data hold the word `7FC00000`, which as a float is not a number; as an integer it is 2143289344, and a reader takes it, like every word of an integer curve, as that integer, without treating any word apart.

Continuous integration builds clips from synthetic values and checks the bytes of a binary: the layout and the padding, the order of the curves with discrete curves, the columns of the bindings and the scripts they share, an integer constant of −1 and a float constant that is not a number, and each of the cases above. That the native build and the WebAssembly build give the same bytes is checked on real bundles with the WebAssembly runner (`tools/wasm-runner`); a comparison in continuous integration is planned.

On real bundles, every word of every binary is compared with an independent decoding of the same clip, and every curve is evaluated from the binary at both ends of the clip, outside them, at times between and at key times, with values equal bit for bit to those of the independent decoding.

## 6. Version

Format version: 1. A change to any of the above changes the version.
