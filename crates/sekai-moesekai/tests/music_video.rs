//! The `music-video-data` and `music-video-timeline` forms on objects built in memory.

#![cfg(feature = "music-video")]

use sekai_convert::clip_binary::clip_binary;
use sekai_convert::{
    Asset, Chunk, Content, Context, ConvertError, Converter, EngineObject, Object, ObjectId,
    ObjectIndex, PPtr, Value,
};
use sekai_moesekai::music_video::{MusicVideoData, MusicVideoTimeline};
use sekai_moesekai::roots;
use serde_json::{Value as Json, json};

const TIMELINE_ASSET: &str = "Unity.Timeline/UnityEngine.Timeline.TimelineAsset";
const MUSIC_VIDEO_DATA: &str = "Assembly-CSharp/Sekai.Core.MusicVideoData";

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
        Err(ConvertError::new("malformed", path))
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
        _reference: PPtr,
    ) -> Result<Option<EngineObject>, ConvertError> {
        Ok(None)
    }
}

impl Bundle {
    /// Changes the field `name` of object `path_id`.
    fn set(&mut self, path_id: i64, name: &str, to: Value) -> &mut Self {
        let object = self
            .0
            .iter_mut()
            .find(|o| o.id.path_id == path_id)
            .expect("the object exists");
        let Value::Struct(fields) = &mut object.fields else {
            panic!("not a structure")
        };
        match fields.iter_mut().find(|(n, _)| n == name) {
            Some((_, value)) => *value = to,
            None => fields.push((name.into(), to)),
        }
        self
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

fn i(v: i64) -> Value {
    Value::Int(v)
}

fn u(v: u64) -> Value {
    Value::UInt(v)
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

fn object(path_id: i64, class_id: i32, class: &str, script: Option<&str>, fields: Value) -> Object {
    Object {
        id: id(path_id),
        class_id,
        class: class.into(),
        script: script.map(str::to_owned),
        fields,
    }
}

/// A `MonoScript` of `<assembly>/<namespace>.<class>`.
fn script(path_id: i64, assembly: &str, namespace: &str, class: &str) -> Object {
    object(
        path_id,
        115,
        "MonoScript",
        None,
        s(vec![
            ("m_Name", text(class)),
            ("m_ClassName", text(class)),
            ("m_Namespace", text(namespace)),
            ("m_AssemblyName", text(&format!("{assembly}.dll"))),
        ]),
    )
}

/// A `MonoBehaviour` of the script `script` (a `MonoScript` at `script_id`) with `fields` after
/// the four fields every `MonoBehaviour` has.
fn behaviour(
    path_id: i64,
    script: &str,
    script_id: i64,
    name: &str,
    fields: Vec<(&str, Value)>,
) -> Object {
    let mut all = vec![
        ("m_GameObject", r(0)),
        ("m_Enabled", u(1)),
        ("m_Script", r(script_id)),
        ("m_Name", text(name)),
    ];
    all.extend(fields);
    object(path_id, 114, "MonoBehaviour", Some(script), s(all))
}

fn data() -> Bundle {
    Bundle(vec![
        behaviour(
            1,
            MUSIC_VIDEO_DATA,
            2,
            "",
            vec![
                ("id", i(1)),
                ("name", text("セカイ \"1\"")),
                (
                    "characterInfos",
                    list(vec![s(vec![
                        ("id", i(21)),
                        ("body", text("01/9001")),
                        ("prefabType", i(0)),
                        ("isHeelOffset", u(1)),
                        (
                            "motionInfo",
                            s(vec![
                                ("motionType", i(1)),
                                ("uniqueCharacterIds", list(vec![])),
                            ]),
                        ),
                    ])]),
                ),
                (
                    "stageInfo",
                    s(vec![("id", i(1)), ("stageDecorationInfos", list(vec![]))]),
                ),
                ("cameraInfo", s(vec![("fieldOfView", f(0.1))])),
                (
                    "cutinInfo",
                    s(vec![
                        ("ChildIds", list(vec![i(100101)])),
                        ("ParentId", i(0)),
                    ]),
                ),
            ],
        ),
        script(2, "Assembly-CSharp", "Sekai.Core", "MusicVideoData"),
    ])
}

fn file(asset: &Asset, role: &str) -> Vec<u8> {
    let member = asset
        .members
        .iter()
        .find(|m| m.role == role)
        .expect("the member exists");
    let Content::File { bytes, .. } = &member.content else {
        panic!("not a file")
    };
    bytes.clone()
}

fn roles(asset: &Asset) -> Vec<&str> {
    asset.members.iter().map(|m| m.role.as_str()).collect()
}

fn convert(converter: &dyn Converter, root: i64, bundle: &Bundle) -> Result<Asset, ConvertError> {
    Ok(converter.convert(id(root), bundle)?.expect("an asset"))
}

#[test]
fn the_data_is_its_fields_without_those_of_every_behaviour() {
    let asset = convert(&MusicVideoData, 1, &data()).unwrap();
    assert_eq!(roles(&asset), ["data"]);
    assert_eq!(
        String::from_utf8(file(&asset, "data")).unwrap(),
        concat!(
            r#"{"id":1,"name":"セカイ \"1\"","characterInfos":[{"id":21,"body":"01/9001","#,
            r#""prefabType":0,"isHeelOffset":1,"motionInfo":{"motionType":1,"uniqueCharacterIds":[]}}],"#,
            r#""stageInfo":{"id":1,"stageDecorationInfos":[]},"cameraInfo":{"fieldOfView":0.1},"#,
            r#""cutinInfo":{"ChildIds":[100101],"ParentId":0}}"#
        )
    );
}

#[test]
fn data_the_document_cannot_hold_fails() {
    let cases = [
        ("unsupported", r(2)),
        ("unsupported", Value::Map(vec![(i(1), i(2))])),
        ("unsupported", Value::Bytes(vec![0xFF])),
        ("malformed", f(f32::NAN)),
        ("malformed", s(vec![("x", f(f32::INFINITY))])),
    ];
    for (code, value) in cases {
        let mut bundle = data();
        bundle.set(1, "cameraInfo", value);
        let error = convert(&MusicVideoData, 1, &bundle).unwrap_err();
        assert_eq!(error.code, code, "{}", error.message);
    }
}

/// A clip that holds one position as three constants.
fn clip(path_id: i64) -> Object {
    let empty = || list(Vec::new());
    let xyz = |x: f32, y: f32, z: f32| s(vec![("x", f(x)), ("y", f(y)), ("z", f(z))]);
    let flag = |v: bool| Value::Bool(v);
    object(
        path_id,
        74,
        "AnimationClip",
        None,
        s(vec![
            ("m_Name", text("motion_0001")),
            ("m_Legacy", flag(false)),
            ("m_Compressed", flag(false)),
            ("m_RotationCurves", empty()),
            ("m_FloatCurves", empty()),
            ("m_SampleRate", f(60.0)),
            ("m_WrapMode", i(0)),
            ("m_MuscleClipSize", u(100)),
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
                    ("m_IndexArray", list(vec![i(-1)])),
                    ("m_ValueArrayReferencePose", empty()),
                    ("m_Mirror", flag(false)),
                    ("m_LoopTime", flag(false)),
                    ("m_LoopBlend", flag(false)),
                    ("m_LoopBlendOrientation", flag(false)),
                    ("m_LoopBlendPositionY", flag(false)),
                    ("m_LoopBlendPositionXZ", flag(false)),
                    ("m_StartAtOrigin", flag(true)),
                    ("m_KeepOriginalOrientation", flag(false)),
                    ("m_KeepOriginalPositionY", flag(true)),
                    ("m_KeepOriginalPositionXZ", flag(false)),
                    ("m_HeightFromFeet", flag(false)),
                    (
                        "m_Clip",
                        s(vec![(
                            "data",
                            s(vec![
                                (
                                    "m_StreamedClip",
                                    s(vec![
                                        ("data", empty()),
                                        ("curveCount", u(0)),
                                        ("discreteCurveCount", u(0)),
                                    ]),
                                ),
                                (
                                    "m_DenseClip",
                                    s(vec![
                                        ("m_FrameCount", i(0)),
                                        ("m_CurveCount", u(0)),
                                        ("m_SampleRate", f(60.0)),
                                        ("m_BeginTime", f(0.0)),
                                        ("m_SampleArray", empty()),
                                    ]),
                                ),
                                (
                                    "m_ConstantClip",
                                    s(vec![("data", list(vec![f(1.0), f(2.0), f(3.0), f(0.5)]))]),
                                ),
                            ]),
                        )]),
                    ),
                ]),
            ),
            (
                "m_ClipBindingConstant",
                s(vec![
                    (
                        "genericBindings",
                        list(vec![
                            s(vec![
                                ("path", u(0)),
                                ("attribute", u(1)),
                                ("script", r(0)),
                                ("typeID", i(4)),
                                ("customType", i(0)),
                                ("isPPtrCurve", u(0)),
                                ("isIntCurve", u(0)),
                                ("isSerializeReferenceCurve", u(0)),
                            ]),
                            s(vec![
                                ("path", u(0)),
                                ("attribute", u(0x4652_8BFC)),
                                ("script", r(41)),
                                ("typeID", i(114)),
                                ("customType", i(0)),
                                ("isPPtrCurve", u(0)),
                                ("isIntCurve", u(0)),
                                ("isSerializeReferenceCurve", u(0)),
                            ]),
                        ]),
                    ),
                    ("pptrCurveMapping", empty()),
                ]),
            ),
            ("m_HasGenericRootTransform", flag(true)),
            ("m_HasMotionFloatCurves", flag(false)),
            ("m_Events", empty()),
        ]),
    )
}

/// The size of the lookup table: more voxels than a document holds inline.
const LUT: [i64; 3] = [8, 8, 17];

/// A timeline of a performer's track with its clip, and of a track of the game whose clip names
/// a material with its shader and texture, and a lookup table.
fn timeline() -> Bundle {
    let timeline = |class: &str| format!("Unity.Timeline/UnityEngine.Timeline.{class}");
    let lut_bytes = (LUT.iter().product::<i64>() * 4) as usize;
    Bundle(vec![
        behaviour(
            1,
            TIMELINE_ASSET,
            2,
            "timeline",
            vec![
                ("m_Tracks", list(vec![r(3), r(7)])),
                ("m_FixedDuration", f(0.0)),
            ],
        ),
        script(2, "Unity.Timeline", "UnityEngine.Timeline", "TimelineAsset"),
        behaviour(
            3,
            &timeline("AnimationTrack"),
            4,
            "Character0",
            vec![
                ("m_Muted", u(0)),
                ("m_Parent", r(1)),
                ("m_Children", list(vec![])),
                (
                    "m_Clips",
                    list(vec![s(vec![
                        ("m_Start", f(0.0)),
                        ("m_ClipIn", f(0.0)),
                        ("m_Asset", r(5)),
                        ("m_Duration", f(119.65)),
                        ("m_TimeScale", f(1.0)),
                    ])]),
                ),
            ],
        ),
        script(
            4,
            "Unity.Timeline",
            "UnityEngine.Timeline",
            "AnimationTrack",
        ),
        behaviour(
            5,
            &timeline("AnimationPlayableAsset"),
            6,
            "",
            vec![("m_Clip", r(40))],
        ),
        script(
            6,
            "Unity.Timeline",
            "UnityEngine.Timeline",
            "AnimationPlayableAsset",
        ),
        behaviour(
            7,
            "Assembly-CSharp/Sekai.Core.Live.WaterEyeTrack",
            8,
            "Water Eye Track 0",
            vec![
                ("m_Muted", u(0)),
                ("m_Parent", r(1)),
                ("m_Children", list(vec![])),
                (
                    "m_Clips",
                    list(vec![s(vec![("m_Start", f(0.0)), ("m_Asset", r(9))])]),
                ),
            ],
        ),
        script(8, "Assembly-CSharp", "Sekai.Core.Live", "WaterEyeTrack"),
        behaviour(
            9,
            "Assembly-CSharp/Sekai.Core.Live.WaterEyeClip",
            10,
            "",
            vec![
                ("presetId", text("0001")),
                ("material", r(11)),
                ("lut", r(13)),
            ],
        ),
        script(10, "Assembly-CSharp", "Sekai.Core.Live", "WaterEyeClip"),
        object(
            11,
            21,
            "Material",
            None,
            s(vec![
                ("m_Name", text("water_eye")),
                ("m_Shader", r(14)),
                (
                    "m_SavedProperties",
                    s(vec![(
                        "m_TexEnvs",
                        Value::Map(vec![(text("_MainTex"), s(vec![("m_Texture", r(12))]))]),
                    )]),
                ),
            ]),
        ),
        object(
            12,
            28,
            "Texture2D",
            None,
            s(vec![
                ("m_Name", text("tex_water")),
                ("m_Width", i(2)),
                ("m_Height", i(2)),
                ("m_TextureFormat", i(4)),
                ("m_MipCount", i(1)),
                ("image data", Value::Bytes((0..16).collect())),
                (
                    "m_StreamData",
                    s(vec![("offset", u(0)), ("size", u(0)), ("path", text(""))]),
                ),
            ]),
        ),
        object(
            13,
            117,
            "Texture3D",
            None,
            s(vec![
                ("m_Name", text("lut")),
                ("m_Width", i(LUT[0])),
                ("m_Height", i(LUT[1])),
                ("m_Depth", i(LUT[2])),
                ("m_Format", i(8)),
                ("m_MipCount", i(1)),
                (
                    "image data",
                    Value::Bytes((0..lut_bytes).map(|b| b as u8).collect()),
                ),
                (
                    "m_StreamData",
                    s(vec![("offset", u(0)), ("size", u(0)), ("path", text(""))]),
                ),
            ]),
        ),
        object(
            14,
            48,
            "Shader",
            None,
            s(vec![
                (
                    "m_ParsedForm",
                    s(vec![("m_Name", text("Sekai/Live/WaterEye"))]),
                ),
                // A shader's references are not followed: this one names no object of the bundle.
                ("m_Dependencies", list(vec![r(999)])),
            ]),
        ),
        clip(40),
        script(41, "Assembly-CSharp", "Sekai.Core", "CharacterEye"),
    ])
}

fn document(asset: &Asset) -> Json {
    serde_json::from_slice(&file(asset, "timeline")).unwrap()
}

#[test]
fn a_timeline_lists_what_it_reaches_in_first_reference_order() {
    let bundle = timeline();
    let asset = convert(&MusicVideoTimeline, 1, &bundle).unwrap();
    let document = document(&asset);
    assert_eq!(document["format"], "music-video-timeline");
    assert_eq!(document["version"], 1);
    let objects = document["objects"].as_array().unwrap();
    let ids: Vec<&str> = objects.iter().map(|o| o["id"].as_str().unwrap()).collect();
    assert_eq!(
        ids,
        [
            "1", "2", "3", "7", "4", "5", "8", "9", "6", "40", "10", "11", "13", "41", "14", "12"
        ]
    );
    let lut = &objects[12]["fields"]["image data"]["$bytes"];
    let payload = format!("bytes/{}", lut["sha256"].as_str().unwrap());
    assert_eq!(lut["member"], payload.as_str());
    assert_eq!(
        roles(&asset),
        ["timeline", "clip/9", "texture/15", payload.as_str()]
    );

    // The timeline and its tracks keep every field, references as positions.
    assert_eq!(objects[0]["script"], TIMELINE_ASSET);
    assert_eq!(objects[0]["name"], "timeline");
    assert_eq!(objects[0]["fields"]["m_Enabled"], 1);
    assert_eq!(objects[0]["fields"]["m_Script"], json!({ "$ref": 1 }));
    assert_eq!(
        objects[0]["fields"]["m_Tracks"],
        json!([{ "$ref": 2 }, { "$ref": 3 }])
    );
    assert_eq!(
        objects[2]["fields"]["m_Clips"][0]["m_Asset"],
        json!({ "$ref": 5 })
    );
    assert_eq!(
        objects[2]["fields"]["m_Clips"][0]["m_Duration"],
        json!(119.65)
    );
    assert_eq!(objects[5]["fields"]["m_Clip"], json!({ "$ref": 9 }));
    assert_eq!(objects[7]["fields"]["presetId"], "0001");
    // Scripts and shaders by name only.
    assert_eq!(
        objects[1],
        json!({ "file": "CAB-test", "id": "2", "class": "MonoScript", "class_id": 115,
                "name": "Unity.Timeline/UnityEngine.Timeline.TimelineAsset" })
    );
    // The script a binding of the clip names, which only the fields the binary holds refer to.
    assert_eq!(
        objects[13],
        json!({ "file": "CAB-test", "id": "41", "class": "MonoScript", "class_id": 115,
                "name": "Assembly-CSharp/Sekai.Core.CharacterEye" })
    );
    assert_eq!(
        objects[14],
        json!({ "file": "CAB-test", "id": "14", "class": "Shader", "class_id": 48,
                "name": "Sekai/Live/WaterEye" })
    );
    // The material keeps its fields and names its shader and texture.
    assert_eq!(objects[11]["fields"]["m_Shader"], json!({ "$ref": 14 }));
    assert_eq!(
        objects[11]["fields"]["m_SavedProperties"]["m_TexEnvs"],
        json!([["_MainTex", { "m_Texture": { "$ref": 15 } }]])
    );
    // The clip is its binary beside the fields the binary does not hold.
    let clip = &objects[9];
    assert_eq!(clip["member"], "clip/9");
    let mut kept: Vec<&str> = clip["fields"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    kept.sort_unstable();
    assert_eq!(
        kept,
        [
            "m_Compressed",
            "m_HasGenericRootTransform",
            "m_HasMotionFloatCurves",
            "m_Legacy",
            "m_Name",
            "m_SampleRate",
            "m_WrapMode"
        ]
    );
    assert_eq!(clip["fields"]["m_HasGenericRootTransform"], true);
    let expected = clip_binary(&bundle.object(id(40)).unwrap(), &bundle).unwrap();
    assert_eq!(file(&asset, "clip/9"), expected);
    // The two-dimensional texture is its image; the three-dimensional one keeps its voxels.
    let texture = &objects[15];
    assert_eq!(texture["member"], "texture/15");
    assert!(texture["fields"].get("image data").is_none());
    assert!(texture["fields"].get("m_StreamData").is_none());
    assert_eq!(lut["size"], LUT.iter().product::<i64>() * 4);
    assert_eq!(objects[12]["fields"]["m_Format"], 8);
    assert!(objects[12].get("member").is_none());
    let voxels = file(&asset, &payload);
    assert_eq!(voxels.len() as i64, LUT.iter().product::<i64>() * 4);
    assert_eq!(&voxels[..4], [0, 1, 2, 3]);
}

#[test]
fn the_same_timeline_gives_the_same_bytes() {
    let a = convert(&MusicVideoTimeline, 1, &timeline()).unwrap();
    let b = convert(&MusicVideoTimeline, 1, &timeline()).unwrap();
    assert_eq!(roles(&a), roles(&b));
    // The members, the image of the texture among them, as the evaluator receives them.
    assert_eq!(format!("{:?}", a.members), format!("{:?}", b.members));
}

#[test]
fn an_object_of_another_class_is_unsupported() {
    let mut bundle = timeline();
    bundle.0.push(object(
        50,
        1,
        "GameObject",
        None,
        s(vec![("m_Name", text("fx"))]),
    ));
    bundle.set(9, "particles", r(50));
    assert_eq!(
        convert(&MusicVideoTimeline, 1, &bundle).unwrap_err().code,
        "unsupported"
    );
}

#[test]
fn a_clip_that_clip_binaries_do_not_hold_fails_the_timeline() {
    let mut bundle = timeline();
    bundle.set(40, "m_Legacy", Value::Bool(true));
    assert_eq!(
        convert(&MusicVideoTimeline, 1, &bundle).unwrap_err().code,
        "unsupported"
    );
}

#[test]
fn a_reference_to_a_missing_object_is_an_error() {
    let mut bundle = timeline();
    bundle.set(5, "m_Clip", r(999));
    assert_eq!(
        convert(&MusicVideoTimeline, 1, &bundle).unwrap_err().code,
        "missing_object"
    );
}

fn index(class_id: i32) -> ObjectIndex {
    ObjectIndex {
        path_id: 1,
        class_id,
        class: String::new(),
        name: None,
        script: None,
        script_name: None,
        references: Vec::new(),
        size: 0,
        sha256: [0; 32],
        error: None,
    }
}

#[test]
fn roots_are_the_data_and_the_timelines_but_the_effects() {
    let base = "assets/sekai/assetbundle/resources/ondemand/live_pv";
    let data = |class_id: i32, script: Option<&str>, path: &str| {
        roots::music_video_data(&index(class_id), script, &[path.to_owned()])
    };
    let data_path = format!("{base}/mv_data/0001/data.asset");
    assert!(data(114, Some(MUSIC_VIDEO_DATA), &data_path));
    assert!(data(114, Some(MUSIC_VIDEO_DATA), &data_path.to_uppercase()));
    assert!(!data(114, Some("Assembly-CSharp/Sekai.Other"), &data_path));
    assert!(!data(
        114,
        Some(MUSIC_VIDEO_DATA),
        &format!("{base}/other/0001/data.asset")
    ));
    assert!(!data(1, Some(MUSIC_VIDEO_DATA), &data_path));

    let timeline = |class_id: i32, script: Option<&str>, path: &str| {
        roots::music_video_timeline(&index(class_id), script, &[path.to_owned()])
    };
    for part in ["character", "camera", "light", "stage", "penlight", "cutin"] {
        let path = format!("{base}/timeline/0001/{part}/timeline.playable");
        assert!(timeline(114, Some(TIMELINE_ASSET), &path), "{part}");
        assert!(
            timeline(114, Some(TIMELINE_ASSET), &path.to_uppercase()),
            "{part}"
        );
    }
    let effect = format!("{base}/timeline/0001/effect/timeline.playable");
    assert!(!timeline(114, Some(TIMELINE_ASSET), &effect));
    assert!(!timeline(114, Some(TIMELINE_ASSET), &effect.to_uppercase()));
    let camera = format!("{base}/timeline/0001/camera/timeline.playable");
    assert!(!timeline(114, Some("Assembly-CSharp/Sekai.Other"), &camera));
    assert!(!timeline(74, Some(TIMELINE_ASSET), &camera));
    assert!(!timeline(
        114,
        Some(TIMELINE_ASSET),
        "assets/sekai/virtual_live/mc/timeline/0001/timeline.playable"
    ));
    assert!(!timeline(
        114,
        Some(TIMELINE_ASSET),
        &format!("{base}/timeline/0001/camera")
    ));
}
