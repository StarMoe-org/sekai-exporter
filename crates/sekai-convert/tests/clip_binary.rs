//! Clip binaries of animation clips built in memory.

#![cfg(feature = "animation")]

use sekai_convert::clip_binary::clip_binary;
use sekai_convert::{Chunk, Context, ConvertError, EngineObject, Object, ObjectId, PPtr, Value};

/// The file of the engine's own resources among those a reference may name.
const ENGINE: i32 = 9;

/// One bundle with one file, holding the given objects.
struct Bundle(Vec<Object>);

impl Context for Bundle {
    fn object(&self, id: ObjectId) -> Result<Object, ConvertError> {
        self.0
            .iter()
            .find(|o| o.id == id)
            .cloned()
            .ok_or_else(|| ConvertError::new("missing_object", "no such object"))
    }

    fn resolve(&self, _from: ObjectId, reference: PPtr) -> Result<Option<ObjectId>, ConvertError> {
        if reference.path_id == 0 {
            return Ok(None);
        }
        self.object(id(reference.path_id)).map(|o| Some(o.id))
    }

    fn resource(&self, _: ObjectId, path: &str, _: u64, _: u64) -> Result<Chunk<'_>, ConvertError> {
        Err(ConvertError::new("missing_resource", path))
    }

    fn container(&self, _from: ObjectId) -> Result<Vec<(String, ObjectId)>, ConvertError> {
        Ok(Vec::new())
    }

    fn file_name(&self, _from: ObjectId) -> Result<&str, ConvertError> {
        Ok("CAB-test")
    }

    fn engine_object(
        &self,
        _from: ObjectId,
        reference: PPtr,
    ) -> Result<Option<EngineObject>, ConvertError> {
        Ok((reference.file_id == ENGINE).then(|| EngineObject {
            file: "Library/unity default resources".to_owned(),
            path_id: reference.path_id,
        }))
    }
}

fn id(path_id: i64) -> ObjectId {
    ObjectId {
        bundle: 0,
        file: 0,
        path_id,
    }
}

fn s(fields: Vec<(&str, Value)>) -> Value {
    Value::Struct(fields.into_iter().map(|(n, v)| (n.into(), v)).collect())
}

fn f(v: f32) -> Value {
    Value::Float(v.into())
}

/// A stored 32-bit float with the bits `bits`, as the reader gives it: a value that is not a
/// number keeps its bits.
fn bits(bits: u32) -> Value {
    let v = f32::from_bits(bits);
    if !v.is_nan() {
        return f(v);
    }
    let sign = u64::from(bits >> 31) << 63;
    let fraction = u64::from(bits & 0x007F_FFFF) << 29;
    Value::Float(f64::from_bits(sign | 0x7FF0_0000_0000_0000 | fraction))
}

fn i(v: i64) -> Value {
    Value::Int(v)
}

fn u(v: u64) -> Value {
    Value::UInt(v)
}

fn b(v: bool) -> Value {
    Value::Bool(v)
}

fn text(v: &str) -> Value {
    Value::String(v.into())
}

fn list(items: Vec<Value>) -> Value {
    Value::Array(items)
}

fn r(path_id: i64) -> Value {
    Value::PPtr(PPtr {
        file_id: 0,
        path_id,
    })
}

fn words(values: &[u32]) -> Value {
    list(values.iter().map(|&w| u(w.into())).collect())
}

fn xyz(x: f32, y: f32, z: f32) -> Value {
    s(vec![("x", f(x)), ("y", f(y)), ("z", f(z))])
}

/// A binding of `genericBindings`.
fn binding(
    path: u64,
    attribute: u64,
    type_id: i64,
    custom_type: i64,
    script: i64,
    int: bool,
) -> Value {
    s(vec![
        ("path", u(path)),
        ("attribute", u(attribute)),
        ("script", r(script)),
        ("typeID", i(type_id)),
        ("customType", i(custom_type)),
        ("isPPtrCurve", u(0)),
        ("isIntCurve", u(int.into())),
        ("isSerializeReferenceCurve", u(0)),
    ])
}

const SCRIPT: i64 = 50;
const POSITION: u64 = 1;
const EULER: u64 = 4;
/// `crc32("m_Value")` and `crc32("m_Count")` stand for the attributes of fields of a script.
const VALUE: u64 = 0x4652_8BFC;
const COUNT: u64 = 0x91FF_9A2B;

/// `-3.4028235e38`, the time of the first frame of a streamed clip.
const FIRST: u32 = 0xFF7F_FFFF;

/// The streamed words: three position curves, then a discrete integer curve, with a frame at
/// the start, one at 1.0 and the closing frame at +∞.
const STREAMED: &[u32] = &[
    FIRST,
    4, //
    0,
    0,
    0,
    0x3F80_0000,
    0, // x: 0 + t
    1,
    0,
    0,
    0,
    0x4000_0000, // y: 2
    2,
    0,
    0,
    0,
    0, // z: 0
    3,
    0x1234_5678,
    0,
    0,
    3, // the integer 3; the first coefficients mean nothing
    0x3F80_0000,
    1, //
    3,
    0,
    0,
    0,
    0xFFFF_FFFF, // the integer -1 from 1.0
    0x7F80_0000,
    0,
];

/// A clip of a position on the streamed clip, a discrete integer, Euler angles on the dense clip
/// and three constants: a float field of a script, and two integers whose words are not numbers
/// as floats.
fn clip() -> Bundle {
    let empty = || list(Vec::new());
    let script = Object {
        id: id(SCRIPT),
        class_id: 115,
        class: "MonoScript".into(),
        script: None,
        fields: s(vec![
            ("m_Name", text("Thing")),
            ("m_ClassName", text("Thing")),
            ("m_Namespace", text("Sekai.Core")),
            ("m_AssemblyName", text("Assembly-CSharp.dll")),
        ]),
    };
    let bindings = vec![
        binding(111, POSITION, 4, 0, 0, false),
        binding(222, COUNT, 114, 0, SCRIPT, true),
        binding(111, EULER, 4, 2, 0, false),
        binding(333, VALUE, 114, 0, SCRIPT, false),
        binding(333, COUNT, 114, 0, SCRIPT, true),
        binding(444, COUNT, 114, 0, SCRIPT, true),
        binding(555, COUNT, 114, 0, SCRIPT, true),
    ];
    let clip = Object {
        id: id(40),
        class_id: 74,
        class: "AnimationClip".into(),
        script: None,
        fields: s(vec![
            ("m_Name", text("camera_0001")),
            ("m_Legacy", b(false)),
            ("m_Compressed", b(false)),
            ("m_UseHighQualityCurve", b(true)),
            ("m_RotationCurves", empty()),
            ("m_CompressedRotationCurves", empty()),
            ("m_EulerCurves", empty()),
            ("m_PositionCurves", empty()),
            ("m_ScaleCurves", empty()),
            ("m_FloatCurves", empty()),
            ("m_PPtrCurves", empty()),
            ("m_SampleRate", f(60.0)),
            ("m_WrapMode", i(0)),
            ("m_MuscleClipSize", u(1234)),
            (
                "m_MuscleClip",
                s(vec![
                    (
                        "m_StartX",
                        s(vec![
                            ("t", xyz(0.0, 0.0, 0.0)),
                            (
                                "q",
                                s(vec![
                                    ("x", f(0.0)),
                                    ("y", f(0.0)),
                                    ("z", f(0.0)),
                                    ("w", f(1.0)),
                                ]),
                            ),
                            ("s", xyz(1.0, 1.0, 1.0)),
                        ]),
                    ),
                    ("m_StartTime", f(0.0)),
                    ("m_StopTime", f(2.5)),
                    ("m_OrientationOffsetY", f(0.0)),
                    ("m_Level", f(0.0)),
                    ("m_CycleOffset", f(0.0)),
                    ("m_AverageAngularSpeed", f(0.0)),
                    ("m_IndexArray", list(vec![i(-1), i(-1)])),
                    ("m_ValueArrayDelta", empty()),
                    ("m_ValueArrayReferencePose", empty()),
                    ("m_Mirror", b(false)),
                    ("m_LoopTime", b(false)),
                    ("m_LoopBlend", b(false)),
                    ("m_LoopBlendOrientation", b(false)),
                    ("m_LoopBlendPositionY", b(false)),
                    ("m_LoopBlendPositionXZ", b(false)),
                    ("m_StartAtOrigin", b(true)),
                    ("m_KeepOriginalOrientation", b(false)),
                    ("m_KeepOriginalPositionY", b(true)),
                    ("m_KeepOriginalPositionXZ", b(false)),
                    ("m_HeightFromFeet", b(false)),
                    (
                        "m_Clip",
                        s(vec![(
                            "data",
                            s(vec![
                                (
                                    "m_StreamedClip",
                                    s(vec![
                                        ("data", words(STREAMED)),
                                        ("curveCount", u(3)),
                                        ("discreteCurveCount", u(1)),
                                    ]),
                                ),
                                (
                                    "m_DenseClip",
                                    s(vec![
                                        ("m_FrameCount", i(2)),
                                        ("m_CurveCount", u(3)),
                                        ("m_SampleRate", f(30.0)),
                                        ("m_BeginTime", f(0.5)),
                                        (
                                            "m_SampleArray",
                                            list(vec![
                                                f(10.0),
                                                f(20.0),
                                                f(30.0),
                                                f(11.0),
                                                f(21.0),
                                                f(31.0),
                                            ]),
                                        ),
                                    ]),
                                ),
                                (
                                    "m_ConstantClip",
                                    s(vec![(
                                        "data",
                                        list(vec![
                                            f(0.25),
                                            bits(0x7FC0_0000),
                                            bits(0xFFBF_FFFF),
                                            bits(0xFFFF_FFFF),
                                        ]),
                                    )]),
                                ),
                            ]),
                        )]),
                    ),
                ]),
            ),
            (
                "m_ClipBindingConstant",
                s(vec![
                    ("genericBindings", list(bindings)),
                    ("pptrCurveMapping", empty()),
                ]),
            ),
            ("m_HasGenericRootTransform", b(false)),
            ("m_HasMotionFloatCurves", b(false)),
            (
                "m_Events",
                list(vec![s(vec![
                    ("time", f(1.5)),
                    ("functionName", text("OnCue")),
                    ("data", text("a \"b\"\n")),
                    ("objectReferenceParameter", r(0)),
                    ("floatParameter", f(0.1)),
                    ("intParameter", i(-3)),
                    ("messageOptions", i(0)),
                ])]),
            ),
        ]),
    };
    Bundle(vec![clip, script])
}

impl Bundle {
    /// Changes the field at `path`, names separated by dots, of the clip.
    fn set(&mut self, path: &str, to: Value) -> &mut Self {
        let clip = self
            .0
            .iter_mut()
            .find(|o| o.class_id == 74)
            .expect("a clip");
        let mut value = &mut clip.fields;
        for name in path.split('.') {
            let Value::Struct(fields) = value else {
                panic!("{name} is not in a structure")
            };
            value = &mut fields
                .iter_mut()
                .find(|(n, _)| n == name)
                .unwrap_or_else(|| panic!("no field {name}"))
                .1;
        }
        *value = to;
        self
    }

    /// Removes the field at `path`, names separated by dots, of the clip.
    fn remove(&mut self, path: &str) -> &mut Self {
        let clip = self
            .0
            .iter_mut()
            .find(|o| o.class_id == 74)
            .expect("a clip");
        let (parent, name) = path.rsplit_once('.').unwrap_or(("", path));
        let mut value = &mut clip.fields;
        for part in parent.split('.').filter(|p| !p.is_empty()) {
            let Value::Struct(fields) = value else {
                panic!("{part} is not in a structure")
            };
            value = &mut fields.iter_mut().find(|(n, _)| n == part).unwrap().1;
        }
        let Value::Struct(fields) = value else {
            panic!("not a structure")
        };
        fields.retain(|(n, _)| n != name);
        self
    }

    /// Changes the field `name` of binding `n`.
    fn set_binding(&mut self, n: usize, name: &str, to: Value) -> &mut Self {
        let clip = self
            .0
            .iter_mut()
            .find(|o| o.class_id == 74)
            .expect("a clip");
        let Value::Struct(fields) = &mut clip.fields else {
            panic!()
        };
        let (_, constant) = fields
            .iter_mut()
            .find(|(n, _)| n == "m_ClipBindingConstant")
            .unwrap();
        let Value::Struct(constant) = constant else {
            panic!()
        };
        let Value::Array(bindings) = &mut constant[0].1 else {
            panic!()
        };
        let Value::Struct(binding) = &mut bindings[n] else {
            panic!()
        };
        binding.iter_mut().find(|(n, _)| n == name).unwrap().1 = to;
        self
    }

    fn binary(&self) -> Result<Vec<u8>, ConvertError> {
        let clip = self.0.iter().find(|o| o.class_id == 74).expect("a clip");
        clip_binary(clip, self)
    }

    fn code(&self) -> &'static str {
        self.binary().expect_err("the clip fails").code
    }
}

/// A change to the test clip.
type Change = Box<dyn Fn(&mut Bundle)>;

const DENSE: &str = "m_MuscleClip.m_Clip.data.m_DenseClip";
const STREAMED_CLIP: &str = "m_MuscleClip.m_Clip.data.m_StreamedClip";
const CONSTANT: &str = "m_MuscleClip.m_Clip.data.m_ConstantClip.data";

#[test]
fn a_clip_gives_its_header_and_its_words() {
    let binary = clip().binary().unwrap();
    let header = concat!(
        r#"{"name":"camera_0001","sample_rate":60,"start_time":0,"stop_time":2.5,"loop":false,"#,
        r#""root_transform":false,"streamed":{"words":31,"curves":3,"discrete_curves":1},"#,
        r#""dense":{"words":6,"curves":3,"frames":2,"sample_rate":30,"begin_time":0.5},"#,
        r#""constant":{"words":4,"curves":4},"scripts":["Assembly-CSharp/Sekai.Core.Thing"],"#,
        r#""bindings":{"path":[111,222,111,333,333,444,555],"#,
        r#""attribute":[1,2449447467,4,1179814908,2449447467,2449447467,2449447467],"#,
        r#""class_id":[4,114,4,114,114,114,114],"custom_type":[0,0,2,0,0,0,0],"#,
        r#""script":[-1,0,-1,0,0,0,0],"value_type":[0,1,0,0,1,1,1]},"objects":[],"#,
        r#""events":[{"time":1.5,"function":"OnCue","data":"a \"b\"\n","float":0.1,"int":-3}]}"#,
    );
    let padded = header.len().next_multiple_of(4);
    assert_eq!(&binary[..4], b"SKCL");
    assert_eq!(u32::from_le_bytes(binary[4..8].try_into().unwrap()), 1);
    assert_eq!(
        u32::from_le_bytes(binary[8..12].try_into().unwrap()) as usize,
        padded
    );
    assert_eq!(u32::from_le_bytes(binary[12..16].try_into().unwrap()), 41);
    assert_eq!(
        std::str::from_utf8(&binary[16..16 + header.len()]).unwrap(),
        header
    );
    assert!(
        binary[16 + header.len()..16 + padded]
            .iter()
            .all(|&c| c == b' ')
    );
    let words: Vec<u32> = binary[16 + padded..]
        .chunks(4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
        .collect();
    let dense = [10.0_f32, 20.0, 30.0, 11.0, 21.0, 31.0].map(f32::to_bits);
    // The integer -1 and two integers that are not numbers as floats, a signalling one among them.
    let constants = [0.25_f32.to_bits(), 0x7FC0_0000, 0xFFBF_FFFF, 0xFFFF_FFFF];
    let expected: Vec<u32> = STREAMED
        .iter()
        .chain(&dense)
        .chain(&constants)
        .copied()
        .collect();
    assert_eq!(words, expected);
}

#[test]
fn the_same_clip_gives_the_same_bytes() {
    assert_eq!(clip().binary().unwrap(), clip().binary().unwrap());
}

#[test]
fn a_root_transform_and_a_loop_are_written() {
    let binary = clip()
        .set("m_HasGenericRootTransform", b(true))
        .set("m_MuscleClip.m_LoopTime", b(true))
        .binary()
        .unwrap();
    let text = String::from_utf8_lossy(&binary);
    assert!(text.contains(r#""loop":true,"root_transform":true"#));
}

#[test]
fn null_object_references_are_listed() {
    let mut bundle = clip();
    bundle
        .set(
            "m_ClipBindingConstant.pptrCurveMapping",
            list(vec![r(0), r(0)]),
        )
        .set_binding(4, "isIntCurve", u(0))
        .set_binding(4, "isPPtrCurve", u(1));
    let text = String::from_utf8_lossy(&bundle.binary().unwrap()).into_owned();
    assert!(text.contains(r#""value_type":[0,1,0,0,2,1,1]},"objects":[null,null]"#));
}

#[test]
fn a_clip_of_another_representation_is_unsupported() {
    let cases: Vec<Change> = vec![
        Box::new(|c| {
            c.set("m_Legacy", b(true));
        }),
        Box::new(|c| {
            c.set("m_Compressed", b(true));
        }),
        Box::new(|c| {
            c.set("m_FloatCurves", list(vec![s(vec![])]));
        }),
        Box::new(|c| {
            c.set("m_WrapMode", i(2));
        }),
        Box::new(|c| {
            c.set("m_HasMotionFloatCurves", b(true));
        }),
        Box::new(|c| {
            c.set("m_MuscleClip.m_IndexArray", list(vec![i(-1), i(0)]));
        }),
        Box::new(|c| {
            c.set("m_MuscleClip.m_ValueArrayReferencePose", list(vec![f(1.0)]));
        }),
        Box::new(|c| {
            c.set("m_MuscleClip.m_StartX.t", xyz(0.0, 1.0, 0.0));
        }),
        Box::new(|c| {
            c.set("m_MuscleClip.m_Mirror", b(true));
        }),
        Box::new(|c| {
            c.set("m_MuscleClip.m_KeepOriginalPositionY", b(false));
        }),
        Box::new(|c| {
            c.set("m_MuscleClip.m_CycleOffset", f(0.5));
        }),
    ];
    for (n, change) in cases.iter().enumerate() {
        let mut bundle = clip();
        change(&mut bundle);
        assert_eq!(bundle.code(), "unsupported", "case {n}");
    }
}

#[test]
fn bindings_the_format_does_not_hold_are_unsupported() {
    let cases: Vec<Change> = vec![
        // A Transform property that does not exist.
        Box::new(|c| {
            c.set_binding(0, "attribute", u(5));
        }),
        // A Transform curve of integers.
        Box::new(|c| {
            c.set_binding(0, "isIntCurve", u(1));
        }),
        // Euler angles in an order the engine does not have.
        Box::new(|c| {
            c.set_binding(2, "customType", i(6));
        }),
        Box::new(|c| {
            c.set_binding(3, "isSerializeReferenceCurve", u(1));
        }),
        Box::new(|c| {
            c.set_binding(4, "isPPtrCurve", u(1));
        }),
        // An integer curve on the dense clip, and a float curve that is discrete.
        Box::new(|c| {
            c.set_binding(2, "typeID", i(114))
                .set_binding(2, "script", r(SCRIPT))
                .set_binding(2, "isIntCurve", u(1))
                .set(&format!("{DENSE}.m_CurveCount"), u(1))
                .set(
                    &format!("{DENSE}.m_SampleArray"),
                    list(vec![f(1.0), f(2.0)]),
                );
        }),
        Box::new(|c| {
            c.set_binding(1, "isIntCurve", u(0));
        }),
        // A reference curve that names an object.
        Box::new(|c| {
            c.set(
                "m_ClipBindingConstant.pptrCurveMapping",
                list(vec![r(SCRIPT)]),
            );
        }),
        // A script of the engine.
        Box::new(|c| {
            c.set_binding(
                3,
                "script",
                Value::PPtr(PPtr {
                    file_id: ENGINE,
                    path_id: 7,
                }),
            );
        }),
        Box::new(|c| {
            c.set(
                "m_Events",
                list(vec![s(vec![
                    ("time", f(1.5)),
                    ("functionName", text("OnCue")),
                    ("data", text("")),
                    ("objectReferenceParameter", r(SCRIPT)),
                    ("floatParameter", f(0.0)),
                    ("intParameter", i(0)),
                ])]),
            );
        }),
    ];
    for (n, change) in cases.iter().enumerate() {
        let mut bundle = clip();
        change(&mut bundle);
        assert_eq!(bundle.code(), "unsupported", "case {n}");
    }
}

#[test]
fn a_broken_clip_is_malformed() {
    let mut cut = STREAMED.to_vec();
    cut.pop();
    let mut stray = STREAMED.to_vec();
    stray[2] = 4; // a key of curve 4, which is not streamed
    let mut backwards = STREAMED.to_vec();
    backwards[22] = FIRST; // the second frame at the time of the first
    let mut infinite = STREAMED.to_vec();
    infinite[6] = 0x7F80_0000; // a coefficient of the curve of x
    let cases: Vec<Change> = vec![
        Box::new(move |c| {
            c.set(&format!("{STREAMED_CLIP}.data"), words(&cut));
        }),
        Box::new(move |c| {
            c.set(&format!("{STREAMED_CLIP}.data"), words(&stray));
        }),
        Box::new(move |c| {
            c.set(&format!("{STREAMED_CLIP}.data"), words(&backwards));
        }),
        Box::new(move |c| {
            c.set(&format!("{STREAMED_CLIP}.data"), words(&infinite));
        }),
        // A frame time that is not a number, and a frame at +inf that holds keys.
        Box::new(|c| {
            let mut words = STREAMED.to_vec();
            words[22] = 0x7FC0_0000;
            c.set(&format!("{STREAMED_CLIP}.data"), self::words(&words));
        }),
        Box::new(|c| {
            let mut words = STREAMED.to_vec();
            words[22] = 0x7F80_0000;
            c.set(&format!("{STREAMED_CLIP}.data"), self::words(&words));
        }),
        // Counts of curves whose sum a 32-bit `usize` does not hold.
        Box::new(|c| {
            c.set(&format!("{STREAMED_CLIP}.curveCount"), u(u32::MAX.into()))
                .set(&format!("{STREAMED_CLIP}.discreteCurveCount"), u(1));
        }),
        Box::new(|c| {
            c.set(&format!("{DENSE}.m_CurveCount"), u(u32::MAX.into()))
                .set(&format!("{DENSE}.m_FrameCount"), i(0))
                .set(&format!("{DENSE}.m_SampleArray"), list(vec![]));
        }),
        // A setting of the muscle clip that is missing.
        Box::new(|c| {
            c.remove("m_MuscleClip.m_Mirror");
        }),
        // More curves than the bindings take.
        Box::new(|c| {
            c.set(CONSTANT, list(vec![f(0.0); 5]));
        }),
        Box::new(|c| {
            c.set(&format!("{DENSE}.m_FrameCount"), i(3));
        }),
        // A float constant that is not a number.
        Box::new(|c| {
            c.set(
                CONSTANT,
                list(vec![bits(0x7FC0_0000), bits(0), bits(0), bits(0)]),
            );
        }),
        Box::new(|c| {
            c.set("m_SampleRate", f(f32::INFINITY));
        }),
        Box::new(|c| {
            c.set(&format!("{DENSE}.m_SampleArray"), {
                let mut samples = vec![f(0.0); 6];
                samples[4] = bits(0x7FC0_0000);
                list(samples)
            });
        }),
    ];
    for (n, change) in cases.iter().enumerate() {
        let mut bundle = clip();
        change(&mut bundle);
        assert_eq!(bundle.code(), "malformed", "case {n}");
    }
}

#[test]
fn an_integer_keeps_its_bits_in_a_discrete_key() {
    // The word of the integer is a signalling NaN as a float: no check of a float touches it.
    let mut streamed = STREAMED.to_vec();
    streamed[21] = 0x0BAD_F00D;
    streamed[28] = 0xFFBF_FFFF;
    let binary = clip()
        .set(&format!("{STREAMED_CLIP}.data"), words(&streamed))
        .binary()
        .unwrap();
    let header = u32::from_le_bytes(binary[8..12].try_into().unwrap()) as usize;
    let word = |n: usize| {
        let at = 16 + header + 4 * n;
        u32::from_le_bytes(binary[at..at + 4].try_into().unwrap())
    };
    assert_eq!((word(21), word(28)), (0x0BAD_F00D, 0xFFBF_FFFF));
}
