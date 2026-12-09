//! The `music-video-effect` form on objects built in memory.

#![cfg(feature = "music-video")]

use sekai_convert::shader::ShaderProgram;
use sekai_convert::{
    Asset, Chunk, Content, Context, ConvertError, Converter, EngineObject, Object, ObjectId,
    ObjectIndex, PPtr, Value,
};
use sekai_moesekai::music_video_effect::MusicVideoEffect;
use sekai_moesekai::roots;
use serde_json::{Value as Json, json};

const TIMELINE_ASSET: &str = "Unity.Timeline/UnityEngine.Timeline.TimelineAsset";
const LOOK_AT_AXIS: &str = "Assembly-CSharp/Sekai.Core.LookAtAxis";
/// The file of the engine's own resources among those a reference may name, and its name.
const ENGINE: i32 = 9;
const ENGINE_FILE: &str = "Resources/unity_builtin_extra";
/// The file that names the other bundle.
const OTHER: i32 = 1;
/// The container path of the prefab of the other bundle.
const OPTIONAL: &str = "assets/sekai/assetbundle/resources/ondemand/live_pv/model/character/head_optional/0001/a01/optional.prefab";
/// The container path of the shader of the other bundle, object 200, which the `shader-program`
/// form takes.
const LISTED_SHADER: &str = "assets/sekai/assetbundle/resources/ondemand/shader/live/effect.shader";
/// The name of the shader the effects embed, object 42.
const EMBEDDED: &str = "Universal Render Pipeline/Particles/Unlit";

/// Two bundles: the effects of a video, bundle 0, and a bundle they depend on, bundle 1.
struct Bundles(Vec<Object>);

impl Context for Bundles {
    fn object(&self, id: ObjectId) -> Result<Object, ConvertError> {
        self.0
            .iter()
            .find(|o| o.id == id)
            .cloned()
            .ok_or_else(|| ConvertError::new("missing_object", "no such object"))
    }

    fn resolve(&self, from: ObjectId, reference: PPtr) -> Result<Option<ObjectId>, ConvertError> {
        if reference.path_id == 0 {
            return Ok(None);
        }
        let bundle = match reference.file_id {
            0 => from.bundle,
            OTHER => 1,
            _ => return Err(ConvertError::new("missing_object", "in no bundle")),
        };
        let id = ObjectId {
            bundle,
            file: 0,
            path_id: reference.path_id,
        };
        self.object(id).map(|o| Some(o.id))
    }

    fn resource(&self, _: ObjectId, path: &str, _: u64, _: u64) -> Result<Chunk<'_>, ConvertError> {
        Err(ConvertError::new("missing_resource", path))
    }

    fn container(&self, from: ObjectId) -> Result<Vec<(String, ObjectId)>, ConvertError> {
        Ok(match from.bundle {
            0 => vec![(
                "assets/sekai/assetbundle/resources/ondemand/live_pv/timeline/0001/effect/timeline.playable"
                    .to_owned(),
                id(1),
            )],
            _ => vec![
                (OPTIONAL.to_owned(), other(100)),
                (LISTED_SHADER.to_owned(), other(200)),
            ],
        })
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
            file: ENGINE_FILE.to_owned(),
            path_id: reference.path_id,
        }))
    }
}

impl Bundles {
    /// The field at `path` of object `path_id` of the effects.
    fn field(&mut self, path_id: i64, path: &[&str]) -> &mut Value {
        let object = self
            .0
            .iter_mut()
            .find(|o| o.id == id(path_id))
            .expect("the object exists");
        let mut value = &mut object.fields;
        for name in path {
            let Value::Struct(fields) = value else {
                panic!("not a structure")
            };
            value = &mut fields
                .iter_mut()
                .find(|(n, _)| n == name)
                .expect("the field exists")
                .1;
        }
        value
    }
}

fn id(path_id: i64) -> ObjectId {
    ObjectId {
        bundle: 0,
        file: 0,
        path_id,
    }
}

fn other(path_id: i64) -> ObjectId {
    ObjectId {
        bundle: 1,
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

fn flag(v: bool) -> Value {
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

/// A reference to object `path_id` of the other bundle.
fn r_other(path_id: i64) -> Value {
    Value::PPtr(PPtr {
        file_id: OTHER,
        path_id,
    })
}

/// A reference to object `path_id` of the engine's own resources.
fn engine(path_id: i64) -> Value {
    Value::PPtr(PPtr {
        file_id: ENGINE,
        path_id,
    })
}

fn xyz(x: f32, y: f32, z: f32) -> Value {
    s(vec![("x", f(x)), ("y", f(y)), ("z", f(z))])
}

fn object(id: ObjectId, class_id: i32, class: &str, script: Option<&str>, fields: Value) -> Object {
    Object {
        id,
        class_id,
        class: class.into(),
        script: script.map(str::to_owned),
        fields,
    }
}

fn game_object(id: ObjectId, name: &str, components: &[i64]) -> Object {
    let components = components
        .iter()
        .map(|&c| s(vec![("component", r(c))]))
        .collect();
    object(
        id,
        1,
        "GameObject",
        None,
        s(vec![
            ("m_Component", list(components)),
            ("m_Name", text(name)),
            ("m_IsActive", flag(false)),
        ]),
    )
}

fn transform(id: ObjectId, owner: i64, children: &[i64], father: i64) -> Object {
    object(
        id,
        4,
        "Transform",
        None,
        s(vec![
            ("m_GameObject", r(owner)),
            (
                "m_LocalRotation",
                s(vec![
                    ("x", f(0.0)),
                    ("y", f(0.0)),
                    ("z", f(0.0)),
                    ("w", f(1.0)),
                ]),
            ),
            ("m_LocalPosition", xyz(0.0, 1.0, 0.0)),
            ("m_LocalScale", xyz(1.0, 1.0, 1.0)),
            ("m_Children", list(children.iter().map(|&c| r(c)).collect())),
            ("m_Father", r(father)),
        ]),
    )
}

/// A script of the game or of the timeline package, with the fields of every behaviour first.
fn behaviour(path_id: i64, owner: i64, script: &str, fields: Vec<(&str, Value)>) -> Object {
    let mut all = vec![
        ("m_GameObject", r(owner)),
        ("m_Enabled", u(1)),
        ("m_Script", r(0)),
        ("m_Name", text("")),
    ];
    all.extend(fields);
    object(id(path_id), 114, "MonoBehaviour", Some(script), s(all))
}

/// A vertex channel of the stored layout.
fn channel(offset: u64, format: u64, dimension: u64) -> Value {
    s(vec![
        ("stream", u(0)),
        ("offset", u(offset)),
        ("format", u(format)),
        ("dimension", u(dimension)),
    ])
}

/// A mesh of one triangle, each vertex with a position, a normal and texture coordinates.
fn mesh(path_id: i64, name: &str) -> Object {
    let mut channels = vec![channel(0, 0, 3), channel(12, 0, 3), channel(0, 0, 0)];
    channels.push(channel(0, 0, 0));
    channels.push(channel(24, 0, 2));
    channels.extend((5..14).map(|_| channel(0, 0, 0)));
    let mut bytes = Vec::new();
    for k in 0..3u8 {
        let k = f32::from(k);
        let floats = [k, k + 1.0, k + 2.0, 0.0, 1.0, 0.0, k, 0.0];
        bytes.extend(floats.into_iter().flat_map(f32::to_le_bytes));
    }
    object(
        id(path_id),
        43,
        "Mesh",
        None,
        s(vec![
            ("m_Name", text(name)),
            (
                "m_SubMeshes",
                list(vec![s(vec![
                    ("firstByte", u(0)),
                    ("indexCount", u(3)),
                    ("topology", i(0)),
                    ("baseVertex", u(0)),
                ])]),
            ),
            (
                "m_Shapes",
                s(vec![
                    ("vertices", list(Vec::new())),
                    ("shapes", list(Vec::new())),
                    ("channels", list(Vec::new())),
                    ("fullWeights", list(Vec::new())),
                ]),
            ),
            ("m_BindPose", list(Vec::new())),
            (
                "m_VariableBoneCountWeights",
                s(vec![("m_Data", list(Vec::new()))]),
            ),
            ("m_IndexFormat", i(0)),
            ("m_IndexBuffer", Value::Bytes(vec![0, 0, 1, 0, 2, 0])),
            (
                "m_VertexData",
                s(vec![
                    ("m_VertexCount", u(3)),
                    ("m_Channels", list(channels)),
                    ("m_DataSize", Value::Bytes(bytes)),
                ]),
            ),
            (
                "m_CompressedMesh",
                s(vec![("m_Vertices", s(vec![("m_NumItems", u(0))]))]),
            ),
        ]),
    )
}

/// A material of the shader `shader`, whose `_MainTex` is the texture `texture` (0 for none).
fn material(path_id: i64, name: &str, shader: Value, texture: i64) -> Object {
    object(
        id(path_id),
        21,
        "Material",
        None,
        s(vec![
            ("m_Name", text(name)),
            ("m_Shader", shader),
            ("m_ValidKeywords", list(Vec::new())),
            ("m_InvalidKeywords", list(Vec::new())),
            ("m_CustomRenderQueue", i(-1)),
            (
                "m_SavedProperties",
                s(vec![
                    (
                        "m_TexEnvs",
                        Value::Map(vec![(
                            text("_MainTex"),
                            s(vec![
                                ("m_Texture", r(texture)),
                                ("m_Scale", s(vec![("x", f(1.0)), ("y", f(1.0))])),
                                ("m_Offset", s(vec![("x", f(0.0)), ("y", f(0.0))])),
                            ]),
                        )]),
                    ),
                    ("m_Ints", Value::Map(Vec::new())),
                    ("m_Floats", Value::Map(Vec::new())),
                    ("m_Colors", Value::Map(Vec::new())),
                ]),
            ),
        ]),
    )
}

/// A 2 × 2 RGBA32 texture.
fn texture(path_id: i64, name: &str) -> Object {
    object(
        id(path_id),
        28,
        "Texture2D",
        None,
        s(vec![
            ("m_Name", text(name)),
            ("m_Width", i(2)),
            ("m_Height", i(2)),
            ("m_TextureFormat", i(4)),
            ("m_MipCount", i(1)),
            (
                "m_TextureSettings",
                s(vec![
                    ("m_FilterMode", i(1)),
                    ("m_WrapU", i(0)),
                    ("m_WrapV", i(0)),
                ]),
            ),
            ("image data", Value::Bytes((0..16).collect())),
            (
                "m_StreamData",
                s(vec![("offset", u(0)), ("size", u(0)), ("path", text(""))]),
            ),
        ]),
    )
}

/// An animation clip of one constant position that loops when `looped` is set.
fn clip(path_id: i64, name: &str, looped: bool) -> Object {
    let empty = || list(Vec::new());
    let muscle = s(vec![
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
        ("m_StopTime", f(2.0)),
        ("m_OrientationOffsetY", f(0.0)),
        ("m_Level", f(0.0)),
        ("m_CycleOffset", f(0.0)),
        ("m_IndexArray", list(vec![i(-1)])),
        ("m_ValueArrayReferencePose", empty()),
        ("m_Mirror", flag(false)),
        ("m_LoopTime", flag(looped)),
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
                        s(vec![("data", list(vec![f(1.0), f(2.0), f(3.0)]))]),
                    ),
                ]),
            )]),
        ),
    ]);
    let binding = s(vec![
        ("path", u(0)),
        ("attribute", u(1)),
        ("script", r(0)),
        ("typeID", i(4)),
        ("customType", i(0)),
        ("isPPtrCurve", u(0)),
        ("isIntCurve", u(0)),
        ("isSerializeReferenceCurve", u(0)),
    ]);
    object(
        id(path_id),
        74,
        "AnimationClip",
        None,
        s(vec![
            ("m_Name", text(name)),
            ("m_Legacy", flag(false)),
            ("m_Compressed", flag(false)),
            ("m_RotationCurves", empty()),
            ("m_FloatCurves", empty()),
            ("m_SampleRate", f(60.0)),
            ("m_WrapMode", i(0)),
            ("m_MuscleClipSize", u(100)),
            ("m_MuscleClip", muscle),
            (
                "m_ClipBindingConstant",
                s(vec![
                    ("genericBindings", list(vec![binding])),
                    ("pptrCurveMapping", empty()),
                ]),
            ),
            ("m_HasGenericRootTransform", flag(false)),
            ("m_HasMotionFloatCurves", flag(false)),
            ("m_Events", empty()),
        ]),
    )
}

/// `{ "data": value }`, as the engine stores the elements of its constants.
fn data(value: Value) -> Value {
    s(vec![("data", value)])
}

/// A state of a controller that plays clip `clip` of the controller, looping when `looped` is
/// set, and leaves for no other.
fn state(clip: u64, looped: bool) -> Value {
    state_of(clip, looped, 1)
}

/// A state as [`state`] makes it whose blend tree has `nodes` nodes, each playing the clip.
fn state_of(clip: u64, looped: bool, nodes: usize) -> Value {
    let node = data(s(vec![
        ("m_BlendType", u(0)),
        ("m_ChildIndices", list(Vec::new())),
        ("m_ClipID", u(clip)),
        ("m_Duration", f(1.0)),
        ("m_CycleOffset", f(0.0)),
        ("m_Mirror", flag(false)),
    ]));
    data(s(vec![
        ("m_TransitionConstantArray", list(Vec::new())),
        ("m_BlendTreeConstantIndexArray", list(vec![i(0)])),
        (
            "m_BlendTreeConstantArray",
            list(vec![data(s(vec![(
                "m_NodeArray",
                list(vec![node; nodes]),
            )]))]),
        ),
        ("m_NameID", u(clip + 1)),
        ("m_SpeedParamID", u(0)),
        ("m_MirrorParamID", u(0)),
        ("m_CycleOffsetParamID", u(0)),
        ("m_TimeParamID", u(0)),
        ("m_Speed", f(1.0)),
        ("m_CycleOffset", f(0.0)),
        ("m_IKOnFeet", flag(false)),
        ("m_WriteDefaultValues", flag(true)),
        ("m_Loop", flag(looped)),
        ("m_Mirror", flag(false)),
    ]))
}

/// A transition to state `destination` without conditions.
fn transition(destination: u64) -> Value {
    data(s(vec![
        ("m_Destination", u(destination)),
        ("m_ConditionConstantArray", list(Vec::new())),
    ]))
}

/// A controller of two states, playing clips 52 and 53. Its default state is the first, which the
/// animator starts in, though the first transition of its entry leads to the second.
fn controller(path_id: i64) -> Object {
    controller_of(path_id, vec![state(0, false), state(1, true)])
}

/// The controller of [`controller`] with the states `states`.
fn controller_of(path_id: i64, states: Vec<Value>) -> Object {
    let machine = data(s(vec![
        ("m_StateConstantArray", list(states)),
        ("m_AnyStateTransitionConstantArray", list(Vec::new())),
        (
            "m_SelectorStateConstantArray",
            list(vec![
                data(s(vec![
                    (
                        "m_TransitionConstantArray",
                        list(vec![transition(1), transition(0)]),
                    ),
                    ("m_FullPathID", u(7)),
                    ("m_IsEntry", flag(true)),
                ])),
                data(s(vec![
                    ("m_TransitionConstantArray", list(vec![transition(30000)])),
                    ("m_FullPathID", u(7)),
                    ("m_IsEntry", flag(false)),
                ])),
            ]),
        ),
        ("m_DefaultState", u(0)),
        ("m_SynchronizedLayerCount", u(1)),
    ]));
    let layer = data(s(vec![
        ("m_StateMachineIndex", u(0)),
        ("m_StateMachineSynchronizedLayerIndex", u(0)),
        ("m_Binding", u(7)),
        ("m_DefaultWeight", f(0.0)),
    ]));
    object(
        id(path_id),
        91,
        "AnimatorController",
        None,
        s(vec![
            ("m_Name", text("spark_ac")),
            (
                "m_Controller",
                s(vec![
                    ("m_LayerArray", list(vec![layer])),
                    ("m_StateMachineArray", list(vec![machine])),
                    (
                        "m_Values",
                        data(s(vec![("m_ValueArray", list(Vec::new()))])),
                    ),
                ]),
            ),
            ("m_AnimationClips", list(vec![r(52), r(53)])),
            ("m_StateMachineBehaviours", list(Vec::new())),
        ]),
    )
}

/// The effects of a video. The timeline has a track of effects with two clips, one placing the
/// prefab `eff` with a clip of its own and one placing a prefab of the other bundle, and an
/// animation track. `eff` › `spark`: the root has an animator with a controller; `spark` draws a
/// mesh and has a particle system that meets the plane of the hierarchy `plane`, which no clip
/// places, and draws a sprite, with a renderer of two materials, one of a shader the bundle
/// embeds and one of a shader of the engine, and a script.
fn effects() -> Bundles {
    let live_effect_clip = |path_id: i64, prefab: Value, clip: i64, parent: &str| {
        let template = s(vec![
            ("parentNodeName", text(parent)),
            ("prefab", prefab),
            ("clip", r(clip)),
            ("trackBinding", r(0)),
        ]);
        behaviour(
            path_id,
            0,
            "Assembly-CSharp/LiveEffectClip",
            vec![("template", template)],
        )
    };
    let clip_of = |start: f32, asset: i64| {
        s(vec![
            ("m_Start", f(start)),
            ("m_ClipIn", f(0.0)),
            ("m_Asset", r(asset)),
            ("m_Duration", f(1.0)),
        ])
    };
    let track = |path_id: i64, script: &str, clips: Vec<Value>| {
        behaviour(
            path_id,
            0,
            script,
            vec![
                ("m_Parent", r(1)),
                ("m_Children", list(Vec::new())),
                ("m_Clips", list(clips)),
                ("m_Muted", u(0)),
            ],
        )
    };
    let particle_system = object(
        id(15),
        198,
        "ParticleSystem",
        None,
        s(vec![
            ("m_GameObject", r(13)),
            ("lengthInSec", f(5.0)),
            (
                "ShapeModule",
                s(vec![("enabled", flag(true)), ("m_Mesh", r(40))]),
            ),
            ("CollisionModule", s(vec![("m_Planes", list(vec![r(21)]))])),
            (
                "UVModule",
                s(vec![("sprites", list(vec![s(vec![("sprite", r(60))])]))]),
            ),
        ]),
    );
    let particle_renderer = object(
        id(16),
        199,
        "ParticleSystemRenderer",
        None,
        s(vec![
            ("m_GameObject", r(13)),
            ("m_Enabled", u(1)),
            ("m_Materials", list(vec![r(41), r(44)])),
            ("m_Mesh", engine(10202)),
            ("m_VertexStreams", Value::Bytes(vec![0, 1, 3, 4])),
        ]),
    );
    let animator = object(
        id(12),
        95,
        "Animator",
        None,
        s(vec![
            ("m_GameObject", r(10)),
            ("m_Enabled", u(1)),
            ("m_Avatar", r(0)),
            ("m_Controller", r(70)),
            ("m_CullingMode", i(0)),
        ]),
    );
    let mesh_filter = object(
        id(18),
        33,
        "MeshFilter",
        None,
        s(vec![("m_GameObject", r(13)), ("m_Mesh", r(40))]),
    );
    let mesh_renderer = object(
        id(19),
        23,
        "MeshRenderer",
        None,
        s(vec![
            ("m_GameObject", r(13)),
            ("m_Enabled", u(1)),
            ("m_Materials", list(vec![r(41)])),
            ("m_SortingLayer", i(0)),
            ("m_SortingOrder", i(2)),
        ]),
    );
    let shader = shader(id(42), EMBEDDED);
    let sprite = object(
        id(60),
        213,
        "Sprite",
        None,
        s(vec![
            ("m_Name", text("spark")),
            ("m_PixelsToUnits", f(100.0)),
            ("m_RD", s(vec![("texture", r(61))])),
        ]),
    );
    Bundles(vec![
        behaviour(
            1,
            0,
            TIMELINE_ASSET,
            vec![("m_Tracks", list(vec![r(2), r(5)]))],
        ),
        track(
            2,
            "Assembly-CSharp/LiveEffectTrack",
            vec![clip_of(0.0, 3), clip_of(1.0, 4)],
        ),
        live_effect_clip(3, r(10), 50, ""),
        live_effect_clip(4, r_other(100), 0, "Hip"),
        track(
            5,
            "Unity.Timeline/UnityEngine.Timeline.AnimationTrack",
            vec![clip_of(0.0, 6)],
        ),
        behaviour(
            6,
            0,
            "Unity.Timeline/UnityEngine.Timeline.AnimationPlayableAsset",
            vec![("m_Clip", r(51))],
        ),
        game_object(id(10), "eff", &[11, 12]),
        transform(id(11), 10, &[14], 0),
        animator,
        game_object(id(13), "spark", &[14, 15, 16, 17, 18, 19]),
        transform(id(14), 13, &[], 11),
        particle_system,
        particle_renderer,
        behaviour(17, 13, LOOK_AT_AXIS, vec![("target", r(13))]),
        mesh_filter,
        mesh_renderer,
        game_object(id(20), "plane", &[21]),
        transform(id(21), 20, &[], 0),
        mesh(40, "spark_mesh"),
        material(41, "spark_mat", r(42), 43),
        shader,
        texture(43, "spark_C"),
        material(44, "mask_mat", engine(10721), 0),
        clip(50, "eff_anim", false),
        clip(51, "track_anim", false),
        clip(52, "spark_idle", false),
        clip(53, "spark_burst", true),
        sprite,
        texture(61, "spark_sheet"),
        controller(70),
        game_object(other(100), "optional", &[101]),
        transform(other(101), 100, &[], 0),
    ])
}

/// A shader named `name` without subshaders, which the `shader-program` form holds.
fn shader(id: ObjectId, name: &str) -> Object {
    shader_with(id, name, Value::Bytes(Vec::new()), &[9], Vec::new())
}

/// A shader named `name` whose build has the platforms `platforms` and whose one pass lists
/// player programs of the types `kinds`.
fn shader_of_programs(id: ObjectId, name: &str, platforms: &[u64], kinds: &[i64]) -> Object {
    let programs = kinds
        .iter()
        .map(|&kind| {
            s(vec![
                ("m_BlobIndex", u(0)),
                ("m_KeywordIndices", list(Vec::new())),
                ("m_ShaderRequirements", i(33)),
                ("m_GpuProgramType", i(kind)),
            ])
        })
        .collect();
    let pass = s(vec![
        ("m_Type", i(0)),
        ("m_State", pass_state("ForwardLit")),
        (
            "progVertex",
            s(vec![
                ("m_SubPrograms", list(Vec::new())),
                ("m_PlayerSubPrograms", list(vec![list(programs)])),
            ]),
        ),
        ("m_UseName", text("")),
        ("m_Name", text("")),
        ("m_TextureName", text("")),
        ("m_Tags", s(Vec::new())),
    ]);
    let sub_shader = s(vec![
        ("m_LOD", i(0)),
        ("m_Tags", s(Vec::new())),
        ("m_Passes", list(vec![pass])),
    ]);
    shader_with(
        id,
        name,
        Value::Bytes(Vec::new()),
        platforms,
        vec![sub_shader],
    )
}

/// The state of a pass named `name` that draws opaque, without tags.
fn pass_state(name: &str) -> Value {
    // A state value that names no property.
    let value = |v: f32| s(vec![("val", f(v)), ("name", text("<noninit>"))]);
    let opaque = || {
        let names = [
            "srcBlend",
            "destBlend",
            "srcBlendAlpha",
            "destBlendAlpha",
            "blendOp",
            "blendOpAlpha",
            "colMask",
        ];
        let values = [1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 15.0];
        s(names
            .into_iter()
            .zip(values)
            .map(|(n, v)| (n, value(v)))
            .collect())
    };
    let faces = |comp: f32, pass: f32| {
        s(vec![
            ("pass", value(pass)),
            ("fail", value(0.0)),
            ("zFail", value(0.0)),
            ("comp", value(comp)),
        ])
    };
    let mut fields = vec![("m_Name", text(name))];
    for target in [
        "rtBlend0", "rtBlend1", "rtBlend2", "rtBlend3", "rtBlend4", "rtBlend5", "rtBlend6",
        "rtBlend7",
    ] {
        fields.push((target, opaque()));
    }
    fields.extend([
        ("rtSeparateBlend", Value::Bool(false)),
        ("zClip", value(1.0)),
        ("zTest", value(4.0)),
        ("zWrite", value(1.0)),
        ("culling", value(2.0)),
        ("conservative", value(0.0)),
        ("offsetFactor", value(0.0)),
        ("offsetUnits", value(0.0)),
        ("alphaToMask", value(0.0)),
        ("stencilOp", faces(8.0, 2.0)),
        ("stencilOpFront", faces(8.0, 0.0)),
        ("stencilOpBack", faces(8.0, 0.0)),
        ("stencilReadMask", value(255.0)),
        ("stencilWriteMask", value(255.0)),
        ("stencilRef", value(0.0)),
        ("fogStart", value(0.0)),
        ("m_Tags", s(Vec::new())),
        ("m_LOD", i(0)),
        ("lighting", Value::Bool(false)),
    ]);
    s(fields)
}

/// A shader named `name` with a program for OpenGL ES (type 4) in a build without OpenGL ES 3
/// (platform 14 alone), which the `shader-program` form does not hold (`unsupported`).
fn gles_program_without_gles3(id: ObjectId, name: &str) -> Object {
    shader_of_programs(id, name, &[14], &[4])
}

/// A shader named `name` built for Metal alone: platform 14, and one program of a Metal type
/// (23), which the `shader-program` form holds with empty `programs`.
fn metal_only_shader(id: ObjectId, name: &str) -> Object {
    shader_of_programs(id, name, &[14], &[23])
}

/// A shader named `name` with the keyword flags `flags`, the subshaders `sub_shaders` and a build
/// of the platforms `platforms`, without keywords or properties.
fn shader_with(
    id: ObjectId,
    name: &str,
    flags: Value,
    platforms: &[u64],
    sub_shaders: Vec<Value>,
) -> Object {
    object(
        id,
        48,
        "Shader",
        None,
        s(vec![
            (
                "m_ParsedForm",
                s(vec![
                    ("m_Name", text(name)),
                    ("m_FallbackName", text("")),
                    ("m_PropInfo", s(vec![("m_Props", list(Vec::new()))])),
                    ("m_KeywordNames", list(Vec::new())),
                    ("m_KeywordFlags", flags),
                    ("m_SubShaders", list(sub_shaders)),
                ]),
            ),
            ("platforms", list(platforms.iter().map(|&p| u(p)).collect())),
        ]),
    )
}

fn convert(bundles: &Bundles) -> Result<Asset, ConvertError> {
    Ok(MusicVideoEffect.convert(id(1), bundles)?.expect("an asset"))
}

fn roles(asset: &Asset) -> Vec<&str> {
    asset.members.iter().map(|m| m.role.as_str()).collect()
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

fn json_of(asset: &Asset, role: &str) -> Json {
    serde_json::from_slice(&file(asset, role)).unwrap()
}

/// The JSON of the model file of `asset`.
fn model(asset: &Asset) -> Json {
    let bytes = file(asset, "model");
    assert_eq!(&bytes[..4], b"glTF");
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&bytes[20..20 + length]).unwrap()
}

#[test]
fn the_members_are_the_timeline_the_model_the_components_and_their_media() {
    let asset = convert(&effects()).expect("an asset");
    // The second scene lists no component, so it has no document.
    assert_eq!(
        roles(&asset),
        [
            "timeline",
            "model",
            "components/0",
            "texture/0",
            "shader/0",
            "clip/6",
            "clip/7",
            "clip/8",
            "image/10"
        ]
    );
}

#[test]
fn the_timeline_does_not_enter_the_prefabs_its_clips_place() {
    let asset = convert(&effects()).expect("an asset");
    let document = json_of(&asset, "timeline");
    assert_eq!(document["format"], json!("music-video-effect"));
    assert_eq!(document["version"], json!(1));
    let objects = document["objects"].as_array().unwrap();
    let names: Vec<&str> = objects
        .iter()
        .map(|o| o["name"].as_str().unwrap_or(""))
        .collect();
    // The walk from the timeline, then the clip the animator starts with, the sprite its
    // particle system draws and the texture of the sprite.
    assert_eq!(
        names,
        [
            "",
            "",
            "",
            "",
            "",
            "",
            "eff_anim",
            "track_anim",
            "spark_idle",
            "spark",
            "spark_sheet"
        ]
    );
    assert_eq!(
        objects[3]["script"],
        json!("Assembly-CSharp/LiveEffectClip")
    );
    assert_eq!(
        objects[3]["fields"]["template"]["prefab"],
        json!({ "$ref": { "scene": 0 } })
    );
    assert_eq!(
        objects[3]["fields"]["template"]["clip"],
        json!({ "$ref": 6 })
    );
    // A prefab of another bundle is named by the path of its container.
    assert_eq!(
        objects[4]["fields"]["template"]["prefab"],
        json!({ "$ref": { "container": OPTIONAL } })
    );
    assert_eq!(objects[6]["member"], json!("clip/6"));
    assert_eq!(objects[8]["member"], json!("clip/8"));
    assert_eq!(objects[9]["class"], json!("Sprite"));
    assert_eq!(
        objects[9]["fields"]["m_RD"]["texture"],
        json!({ "$ref": 10 })
    );
    assert_eq!(objects[10]["member"], json!("image/10"));
    assert!(objects[10]["fields"].get("image data").is_none());
}

#[test]
fn each_hierarchy_the_effects_place_or_meet_is_a_scene() {
    let asset = convert(&effects()).expect("an asset");
    let model = model(&asset);
    assert_eq!(
        model["scenes"],
        json!([{ "name": "eff", "nodes": [0] }, { "name": "plane", "nodes": [2] }])
    );
    assert_eq!(model["scene"], json!(0));
    // The animator starts in the default state of its layer, not where its entry leads first.
    assert_eq!(
        model["nodes"][0]["extras"],
        json!({ "active": false, "animator": true, "animatorController": true, "animatorClip": 8 })
    );
    assert_eq!(model["nodes"][1]["extras"]["sortingOrder"], json!(2));
    // The renderer draws its mesh with its material; the particle system's mesh is drawn
    // without one.
    assert_eq!(model["nodes"][1]["mesh"], json!(0));
    assert_eq!(model["meshes"][0]["primitives"][0]["material"], json!(0));
    assert!(
        model["meshes"][1]["primitives"][0]
            .get("material")
            .is_none()
    );
    let unity = |m: usize| &model["materials"][m]["extras"]["unity"];
    // The shader a bundle embeds is named; a shader of the engine is named by its object.
    assert_eq!(
        unity(0)["shader"],
        json!("Universal Render Pipeline/Particles/Unlit")
    );
    assert_eq!(unity(1)["shader"], Json::Null);
    assert_eq!(
        unity(1)["engineShader"],
        json!({ "file": ENGINE_FILE, "pathId": "10721" })
    );
}

#[test]
fn the_components_of_a_scene_name_the_model_the_other_scenes_and_the_timeline() {
    let asset = convert(&effects()).expect("an asset");
    let document = json_of(&asset, "components/0");
    assert_eq!(document["version"], json!(2));
    let components = document["components"].as_array().unwrap();
    let classes: Vec<&str> = components
        .iter()
        .map(|c| c["class"].as_str().unwrap())
        .collect();
    assert_eq!(
        classes,
        ["ParticleSystem", "ParticleSystemRenderer", "MonoBehaviour"]
    );
    let system = &components[0]["fields"];
    assert_eq!(components[0]["enabled"], json!(true));
    assert_eq!(
        system["ShapeModule"]["m_Mesh"],
        json!({ "$ref": { "mesh": 1 } })
    );
    assert_eq!(
        system["CollisionModule"]["m_Planes"],
        json!([{ "$ref": { "scene": 1, "node": "" } }])
    );
    assert_eq!(
        system["UVModule"]["sprites"][0]["sprite"],
        json!({ "$ref": { "object": 9 } })
    );
    let renderer = &components[1]["fields"];
    assert_eq!(
        renderer["m_Materials"],
        json!([{ "$ref": { "material": 0 } }, { "$ref": { "material": 1 } }])
    );
    assert_eq!(
        renderer["m_Mesh"],
        json!({ "$ref": { "external": ENGINE_FILE, "id": "10202" } })
    );
    assert_eq!(
        renderer["m_VertexStreams"]["$bytes"]["base64"],
        json!("AAEDBA==")
    );
    assert_eq!(components[2]["script"], json!(LOOK_AT_AXIS));
    assert_eq!(
        components[2]["fields"]["target"],
        json!({ "$ref": { "node": "spark" } })
    );
}

/// CRC-32 of `SizeModule.enabled`, the attribute of a curve that switches that module.
const SIZE_MODULE_ENABLED: u64 = 3_593_144_917;

#[test]
fn a_module_that_is_off_is_written_only_when_a_clip_switches_it() {
    let mut bundles = effects();
    let Value::Struct(system) = bundles.field(15, &[]) else {
        panic!("not a structure")
    };
    let module = |enabled: bool| s(vec![("enabled", flag(enabled)), ("scalar", f(2.0))]);
    system.push(("SizeModule".into(), module(false)));
    system.push(("NoiseModule".into(), module(false)));
    system.push(("ColorModule".into(), module(true)));
    // The clip of the first clip of the track switches the size module of a particle system.
    let Value::Array(bindings) = bundles.field(50, &["m_ClipBindingConstant", "genericBindings"])
    else {
        panic!("not an array")
    };
    let mut binding = bindings[0].clone();
    let Value::Struct(fields) = &mut binding else {
        panic!("not a structure")
    };
    for (name, value) in fields.iter_mut() {
        match name.as_str() {
            "path" => *value = u(7),
            "attribute" => *value = u(SIZE_MODULE_ENABLED),
            "typeID" => *value = i(198),
            "customType" => *value = i(27),
            _ => {}
        }
    }
    bindings.push(binding);
    let constants = &["m_MuscleClip", "m_Clip", "data", "m_ConstantClip", "data"];
    *bundles.field(50, constants) = list(vec![f(1.0), f(2.0), f(3.0), f(1.0)]);
    let asset = convert(&bundles).expect("an asset");
    let system = &json_of(&asset, "components/0")["components"][0]["fields"];
    // Off and switched by a clip: written. Off and not switched: left out. On: written.
    assert_eq!(system["SizeModule"]["enabled"], json!(false));
    assert!(system.get("NoiseModule").is_none());
    assert_eq!(system["ColorModule"]["enabled"], json!(true));
    // The fixture's `CollisionModule` stores no switch, so it is written as any field that is
    // not a module.
    assert!(system.get("CollisionModule").is_some());
    // The model file is the same as without the modules.
    assert_eq!(
        file(&asset, "model"),
        file(&convert(&effects()).unwrap(), "model")
    );

    // Without the curve, the size module is left out too.
    let mut bundles = effects();
    let Value::Struct(system) = bundles.field(15, &[]) else {
        panic!("not a structure")
    };
    system.push(("SizeModule".into(), module(false)));
    let asset = convert(&bundles).expect("an asset");
    let system = &json_of(&asset, "components/0")["components"][0]["fields"];
    assert!(system.get("SizeModule").is_none());
}

#[test]
fn a_timeline_that_places_no_prefab_is_its_document_alone() {
    let mut bundles = effects();
    *bundles.field(2, &["m_Clips"]) = list(Vec::new());
    let asset = convert(&bundles).expect("an asset");
    assert_eq!(roles(&asset), ["timeline", "clip/4"]);
}

#[test]
fn an_animator_that_stops_while_unseen_says_so() {
    // Unity's `AnimatorCullingMode`: 0 animates always, 1 leaves the transforms alone while
    // nothing it animates is seen, 2 stops the animator then.
    for mode in [1, 2] {
        let mut bundles = effects();
        *bundles.field(12, &["m_CullingMode"]) = i(mode);
        let asset = convert(&bundles).expect("an asset");
        assert_eq!(
            model(&asset)["nodes"][0]["extras"]["animatorCulling"],
            json!(mode)
        );
    }
    // Mode 0 is left out (`each_hierarchy_the_effects_place_or_meet_is_a_scene`); a mode that
    // is not a number fails the asset.
    let mut bundles = effects();
    *bundles.field(12, &["m_CullingMode"]) = i(-1);
    assert_eq!(convert(&bundles).expect_err("malformed").code, "malformed");
}

#[test]
fn an_animator_whose_controller_plays_nothing_names_no_clip() {
    let mut bundles = effects();
    *bundles.field(70, &["m_Controller", "m_LayerArray"]) = list(Vec::new());
    let asset = convert(&bundles).expect("an asset");
    let extras = &model(&asset)["nodes"][0]["extras"];
    assert_eq!(extras["animatorController"], json!(true));
    assert!(extras.get("animatorClip").is_none());
    assert!(!roles(&asset).contains(&"clip/8"));
}

#[test]
fn a_controller_that_does_not_reduce_to_a_clip_is_unsupported() {
    let changes: [(&[&str], Value); 3] = [
        (
            &["m_Controller", "m_Values", "data", "m_ValueArray"],
            list(vec![s(vec![("m_ID", u(1))])]),
        ),
        (&["m_StateMachineBehaviours"], list(vec![r(1)])),
        (&["m_Controller", "m_LayerArray"], list(vec![u(0), u(0)])),
    ];
    for (path, value) in changes {
        let mut bundles = effects();
        *bundles.field(70, path) = value;
        let error = convert(&bundles).expect_err("unsupported");
        assert_eq!(error.code, "unsupported", "{path:?}");
    }
    // A state that blends two clips.
    let mut bundles = effects();
    let at = bundles.0.iter().position(|o| o.id == id(70)).unwrap();
    bundles.0[at] = controller_of(70, vec![state_of(0, false, 2), state(1, true)]);
    let error = convert(&bundles).expect_err("unsupported");
    assert_eq!(error.code, "unsupported");
}

#[test]
fn a_component_that_meets_a_game_object_of_another_bundle_is_unsupported() {
    let mut bundles = effects();
    *bundles.field(15, &["CollisionModule", "m_Planes"]) = list(vec![r_other(101)]);
    let error = convert(&bundles).expect_err("unsupported");
    assert_eq!(error.code, "unsupported");
}

#[test]
fn a_reference_to_a_scene_keeps_the_keys_in_the_order_of_the_spec() {
    let mut bundles = effects();
    *bundles.field(3, &["template", "trackBinding"]) = r(13);
    *bundles.field(4, &["template", "trackBinding"]) = r(15);
    let asset = convert(&bundles).expect("an asset");
    let document = String::from_utf8(file(&asset, "timeline")).unwrap();
    assert!(document.contains(r#"{"$ref":{"scene":0,"node":"spark"}}"#));
    assert!(document.contains(r#"{"$ref":{"scene":0,"node":"spark","class":"ParticleSystem"}}"#));
}

#[test]
fn a_disabled_animator_says_so() {
    let mut bundles = effects();
    *bundles.field(12, &["m_Enabled"]) = u(0);
    let asset = convert(&bundles).expect("an asset");
    assert_eq!(
        model(&asset)["nodes"][0]["extras"]["animatorEnabled"],
        json!(false)
    );
}

#[test]
fn an_animator_whose_controller_is_not_an_animator_controller_is_unsupported() {
    let mut bundles = effects();
    *bundles.field(12, &["m_Controller"]) = r(40);
    let error = convert(&bundles).expect_err("unsupported");
    assert_eq!(error.code, "unsupported");
    assert!(error.message.contains("controller"), "{}", error.message);
}

#[test]
fn a_timeline_that_refers_to_a_component_of_another_bundle_is_unsupported() {
    let mut bundles = effects();
    *bundles.field(4, &["template", "prefab"]) = r_other(101);
    let error = convert(&bundles).expect_err("unsupported");
    assert_eq!(error.code, "unsupported");
    assert!(error.message.contains("component"), "{}", error.message);
}

#[test]
fn a_timeline_that_refers_to_an_unlisted_game_object_of_another_bundle_is_unsupported() {
    let mut bundles = effects();
    bundles.0.push(game_object(other(102), "loose", &[103]));
    bundles.0.push(transform(other(103), 102, &[], 0));
    *bundles.field(4, &["template", "prefab"]) = r_other(102);
    let error = convert(&bundles).expect_err("unsupported");
    assert_eq!(error.code, "unsupported");
    assert!(error.message.contains("does not list"), "{}", error.message);
}

#[test]
fn the_same_effects_give_the_same_bytes() {
    let a = convert(&effects()).expect("an asset");
    let b = convert(&effects()).expect("an asset");
    assert_eq!(roles(&a), roles(&b));
    for role in ["timeline", "model", "components/0", "shader/0", "clip/8"] {
        assert_eq!(file(&a, role), file(&b, role), "{role}");
    }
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
fn roots_are_the_timelines_of_the_effects() {
    let base = "assets/sekai/assetbundle/resources/ondemand/live_pv/timeline";
    let effect = |class_id: i32, script: Option<&str>, path: &str| {
        roots::music_video_effect(&index(class_id), script, &[path.to_owned()])
    };
    let timeline = |path: &str| {
        roots::music_video_timeline(&index(114), Some(TIMELINE_ASSET), &[path.to_owned()])
    };
    for id in ["0001", "104230"] {
        let path = format!("{base}/{id}/effect/timeline.playable");
        assert!(effect(114, Some(TIMELINE_ASSET), &path));
        assert!(effect(114, Some(TIMELINE_ASSET), &path.to_uppercase()));
        assert!(!timeline(&path));
    }
    for part in ["character", "camera", "stage"] {
        let path = format!("{base}/0001/{part}/timeline.playable");
        assert!(!effect(114, Some(TIMELINE_ASSET), &path), "{part}");
        assert!(timeline(&path), "{part}");
    }
    let path = format!("{base}/0001/effect/timeline.playable");
    assert!(!effect(114, Some("Assembly-CSharp/Sekai.Other"), &path));
    assert!(!effect(1, Some(TIMELINE_ASSET), &path));
    assert!(!effect(
        114,
        Some(TIMELINE_ASSET),
        &format!("{base}/0001/effect")
    ));
}

/// The `unity` extras of material `m` of the model file of `asset`.
fn unity(asset: &Asset, m: usize) -> Json {
    model(asset)["materials"][m]["extras"]["unity"].clone()
}

#[test]
fn a_shader_only_the_effects_carry_is_a_shader_program_member() {
    let bundles = effects();
    let asset = convert(&bundles).expect("an asset");
    // The member is the document of the `shader-program` form, and the material names it.
    let program = ShaderProgram
        .convert(id(42), &bundles)
        .expect("a document")
        .expect("an asset");
    let Content::File { bytes, .. } = &program.members[0].content else {
        panic!("not a file")
    };
    assert_eq!(&file(&asset, "shader/0"), bytes);
    assert_eq!(json_of(&asset, "shader/0")["name"], json!(EMBEDDED));
    assert_eq!(unity(&asset, 0)["shader"], json!(EMBEDDED));
    assert_eq!(unity(&asset, 0)["shaderProgram"], json!(0));
    // A shader of the engine has none.
    assert!(unity(&asset, 1).get("shaderProgram").is_none());
}

#[test]
fn a_shader_a_container_lists_is_named_only() {
    let mut bundles = effects();
    bundles.0.push(shader(other(200), "Sekai/Live/Effect"));
    *bundles.field(41, &["m_Shader"]) = r_other(200);
    let asset = convert(&bundles).expect("an asset");
    assert!(!roles(&asset).iter().any(|role| role.starts_with("shader/")));
    assert_eq!(unity(&asset, 0)["shader"], json!("Sekai/Live/Effect"));
    assert!(unity(&asset, 0).get("shaderProgram").is_none());
}

#[test]
fn a_shader_the_shader_program_form_does_not_hold_has_no_member() {
    let mut bundles = effects();
    replace_shader(&mut bundles, gles_program_without_gles3(id(42), EMBEDDED));
    let error = ShaderProgram.convert(id(42), &bundles).unwrap_err();
    assert_eq!(error.code, "unsupported");
    assert!(
        error.message.contains("no programs for OpenGL ES 3"),
        "{error}"
    );
    let asset = convert(&bundles).expect("an asset");
    assert!(!roles(&asset).iter().any(|role| role.starts_with("shader/")));
    assert_eq!(unity(&asset, 0)["shader"], json!(EMBEDDED));
    assert!(unity(&asset, 0).get("shaderProgram").is_none());
}

#[test]
fn shader_programs_are_numbered_in_the_order_of_the_materials() {
    // The particle renderer draws four materials, after the one of the mesh renderer: one of a
    // shader the form does not hold, one of a second embedded shader, the first again, and one
    // of the second again.
    let mut bundles = effects();
    bundles.0.extend([
        gles_program_without_gles3(id(80), "Particles/Standard Unlit"),
        shader(id(81), "Mobile/Particles/Multiply"),
        material(82, "unheld_mat", r(80), 0),
        material(83, "multiply_mat", r(81), 0),
        material(84, "unlit_mat", r(42), 0),
        material(85, "multiply_mat_2", r(81), 0),
    ]);
    *bundles.field(16, &["m_Materials"]) = list(vec![r(41), r(82), r(83), r(84), r(85), r(44)]);
    let asset = convert(&bundles).expect("an asset");
    let shaders: Vec<&str> = roles(&asset)
        .into_iter()
        .filter(|role| role.starts_with("shader/"))
        .collect();
    assert_eq!(shaders, ["shader/0", "shader/1"]);
    assert_eq!(
        json_of(&asset, "shader/1")["name"],
        json!("Mobile/Particles/Multiply")
    );
    let model = model(&asset);
    let keys: Vec<(&str, &Json)> = model["materials"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["name"].as_str().unwrap(),
                &m["extras"]["unity"]["shaderProgram"],
            )
        })
        .collect();
    assert_eq!(
        keys,
        [
            ("spark_mat", &json!(0)),
            ("unheld_mat", &Json::Null),
            ("multiply_mat", &json!(1)),
            ("unlit_mat", &json!(0)),
            ("multiply_mat_2", &json!(1)),
            ("mask_mat", &Json::Null),
        ]
    );
    let again = convert(&bundles).expect("an asset");
    for role in ["model", "shader/0", "shader/1"] {
        assert_eq!(file(&asset, role), file(&again, role), "{role}");
    }
}

/// Replaces the object of `bundles` with the id of `shader` by `shader`.
fn replace_shader(bundles: &mut Bundles, shader: Object) {
    let at = bundles.0.iter().position(|o| o.id == shader.id).unwrap();
    bundles.0[at] = shader;
}

#[test]
fn a_shader_built_for_metal_alone_has_passes_without_programs() {
    let mut bundles = effects();
    replace_shader(&mut bundles, metal_only_shader(id(42), EMBEDDED));
    let program = ShaderProgram
        .convert(id(42), &bundles)
        .expect("a document")
        .expect("an asset");
    let asset = convert(&bundles).expect("an asset");
    let Content::File { bytes, .. } = &program.members[0].content else {
        panic!("not a file")
    };
    assert_eq!(&file(&asset, "shader/0"), bytes);
    let document = json_of(&asset, "shader/0");
    let passes = &document["sub_shaders"][0]["passes"];
    assert_eq!(passes.as_array().map(Vec::len), Some(1), "{document}");
    assert_eq!(passes[0]["programs"], json!([]), "{document}");
    assert_eq!(unity(&asset, 0)["shaderProgram"], json!(0));
}

#[test]
fn a_shader_the_shader_program_form_finds_malformed_has_no_member() {
    // One keyword flag for no keyword names.
    let mut bundles = effects();
    replace_shader(
        &mut bundles,
        shader_with(id(42), EMBEDDED, Value::Bytes(vec![0]), &[9], Vec::new()),
    );
    let error = ShaderProgram.convert(id(42), &bundles).unwrap_err();
    assert_eq!(error.code, "malformed");
    let asset = convert(&bundles).expect("an asset");
    assert!(!roles(&asset).iter().any(|role| role.starts_with("shader/")));
    assert_eq!(unity(&asset, 0)["shader"], json!(EMBEDDED));
    assert!(unity(&asset, 0).get("shaderProgram").is_none());
}

#[test]
fn a_shader_of_a_bundle_whose_container_does_not_list_it_is_a_member() {
    let mut bundles = effects();
    bundles
        .0
        .push(shader(other(201), "Mobile/Particles/Multiply"));
    *bundles.field(41, &["m_Shader"]) = r_other(201);
    let asset = convert(&bundles).expect("an asset");
    let shaders: Vec<&str> = roles(&asset)
        .into_iter()
        .filter(|role| role.starts_with("shader/"))
        .collect();
    assert_eq!(shaders, ["shader/0"]);
    assert_eq!(
        json_of(&asset, "shader/0")["name"],
        json!("Mobile/Particles/Multiply")
    );
    assert_eq!(unity(&asset, 0)["shaderProgram"], json!(0));
}

#[test]
fn a_material_whose_shader_is_not_a_shader_fails() {
    let mut bundles = effects();
    *bundles.field(41, &["m_Shader"]) = r(43);
    let error = convert(&bundles).unwrap_err();
    assert_eq!(error.code, "malformed", "{error}");
}

#[test]
fn the_shader_program_form_is_of_version_1() {
    // The effects carry the documents of that form: a new version of it needs one of this.
    assert_eq!(
        ShaderProgram.version(),
        1,
        "bump the version of music-video-effect too"
    );
    assert_eq!(MusicVideoEffect.version(), 2);
}
