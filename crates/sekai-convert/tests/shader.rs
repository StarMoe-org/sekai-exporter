//! The `shader-program` form on shaders built in memory.

#![cfg(feature = "shader")]

use sekai_convert::shader::ShaderProgram;
use sekai_convert::{
    Chunk, Content, Context, ConvertError, Converter, Object, ObjectId, ObjectIndex, PPtr, Value,
};

/// One bundle with one file, holding one shader.
struct Bundle {
    shader: Value,
}

impl Context for Bundle {
    fn object(&self, id: ObjectId) -> Result<Object, ConvertError> {
        if id != root() {
            return Err(ConvertError::new("missing_object", "no such object"));
        }
        Ok(Object {
            id,
            class_id: 48,
            class: "Shader".into(),
            script: None,
            fields: self.shader.clone(),
        })
    }

    fn resolve(&self, _from: ObjectId, _reference: PPtr) -> Result<Option<ObjectId>, ConvertError> {
        Ok(None)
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
}

fn root() -> ObjectId {
    ObjectId {
        bundle: 0,
        file: 0,
        path_id: 1,
    }
}

fn convert(shader: Value) -> Result<String, ConvertError> {
    let asset = ShaderProgram
        .convert(root(), &Bundle { shader })?
        .expect("a shader always gives an asset");
    assert_eq!(asset.members.len(), 1);
    assert_eq!(asset.members[0].role, "shader");
    match &asset.members[0].content {
        Content::File { extension, bytes } => {
            assert_eq!(extension, "json");
            Ok(String::from_utf8(bytes.clone()).unwrap())
        }
        other => panic!("not a file: {other:?}"),
    }
}

fn error(shader: Value) -> ConvertError {
    convert(shader).expect_err("the shader converts")
}

fn st(fields: Vec<(&str, Value)>) -> Value {
    Value::Struct(fields.into_iter().map(|(n, v)| (n.into(), v)).collect())
}

fn int(v: i64) -> Value {
    Value::Int(v)
}

fn uint(v: u64) -> Value {
    Value::UInt(v)
}

fn float(v: f32) -> Value {
    Value::Float(v.into())
}

fn text(v: &str) -> Value {
    Value::String(v.into())
}

fn list(items: Vec<Value>) -> Value {
    Value::Array(items)
}

fn tags(pairs: &[(&str, &str)]) -> Value {
    st(vec![(
        "tags",
        Value::Map(pairs.iter().map(|(k, v)| (text(k), text(v))).collect()),
    )])
}

/// A state value that names no property.
fn sv(val: f32) -> Value {
    st(vec![("val", float(val)), ("name", text("<noninit>"))])
}

/// A state value that takes the value of a property.
fn property(name: &str, val: f32) -> Value {
    st(vec![("val", float(val)), ("name", text(name))])
}

fn blend(values: [f32; 7]) -> Value {
    let names = [
        "srcBlend",
        "destBlend",
        "srcBlendAlpha",
        "destBlendAlpha",
        "blendOp",
        "blendOpAlpha",
        "colMask",
    ];
    st(names.iter().zip(values).map(|(n, v)| (*n, sv(v))).collect())
}

fn faces(comp: f32, pass: f32) -> Value {
    st(vec![
        ("pass", sv(pass)),
        ("fail", sv(0.0)),
        ("zFail", sv(0.0)),
        ("comp", sv(comp)),
    ])
}

const OPAQUE: [f32; 7] = [1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 15.0];

fn state(name: &str, lod: i64, pass_tags: &[(&str, &str)]) -> Value {
    let mut fields = vec![("m_Name", text(name))];
    let blends = [
        "rtBlend0", "rtBlend1", "rtBlend2", "rtBlend3", "rtBlend4", "rtBlend5", "rtBlend6",
        "rtBlend7",
    ];
    for target in blends {
        fields.push((target, blend(OPAQUE)));
    }
    fields.extend([
        ("rtSeparateBlend", Value::Bool(false)),
        ("zClip", sv(1.0)),
        ("zTest", sv(4.0)),
        ("zWrite", sv(1.0)),
        ("culling", sv(2.0)),
        ("conservative", sv(0.0)),
        ("offsetFactor", sv(0.0)),
        ("offsetUnits", sv(0.0)),
        ("alphaToMask", sv(0.0)),
        ("stencilOp", faces(8.0, 2.0)),
        ("stencilOpFront", faces(8.0, 0.0)),
        ("stencilOpBack", faces(8.0, 0.0)),
        ("stencilReadMask", sv(255.0)),
        ("stencilWriteMask", sv(255.0)),
        ("stencilRef", property("_Stencil", 0.0)),
        ("fogStart", sv(0.0)),
        ("m_Tags", tags(pass_tags)),
        ("m_LOD", int(lod)),
        ("lighting", Value::Bool(false)),
    ]);
    st(fields)
}

fn sub_program(blob: u64, keywords: &[u64], kind: i64) -> Value {
    st(vec![
        ("m_BlobIndex", uint(blob)),
        (
            "m_KeywordIndices",
            list(keywords.iter().map(|&k| uint(k)).collect()),
        ),
        ("m_ShaderRequirements", int(33)),
        ("m_GpuProgramType", int(kind)),
    ])
}

/// A program set whose player lists are `lists`.
fn programs(lists: Vec<Vec<Value>>) -> Value {
    st(vec![
        ("m_SubPrograms", list(vec![])),
        (
            "m_PlayerSubPrograms",
            list(lists.into_iter().map(list).collect()),
        ),
    ])
}

fn pass(kind: i64, state: Value, vertex: Value) -> Value {
    st(vec![
        ("m_Type", int(kind)),
        ("m_State", state),
        ("progVertex", vertex),
        ("progFragment", programs(vec![vec![]])),
        ("progGeometry", programs(vec![])),
        ("m_UseName", text("")),
        ("m_Name", text("")),
        ("m_TextureName", text("")),
        ("m_Tags", tags(&[])),
    ])
}

fn set(value: &mut Value, path: &[&str], new: Value) {
    *at(value, path) = new;
}

fn at<'a>(value: &'a mut Value, path: &[&str]) -> &'a mut Value {
    let mut value = value;
    for key in path {
        value = match value {
            Value::Struct(fields) => {
                &mut fields
                    .iter_mut()
                    .find(|(name, _)| name == key)
                    .unwrap_or_else(|| panic!("no field {key}"))
                    .1
            }
            Value::Array(items) => &mut items[key.parse::<usize>().unwrap()],
            other => panic!("{key} in {other:?}"),
        };
    }
    value
}

/// A literal-only LZ4 block of `bytes`.
fn lz4(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if bytes.len() < 15 {
        out.push((bytes.len() as u8) << 4);
    } else {
        out.push(0xf0);
        let mut rest = bytes.len() - 15;
        while rest >= 255 {
            out.push(255);
            rest -= 255;
        }
        out.push(rest as u8);
    }
    out.extend_from_slice(bytes);
    out
}

fn padded(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as i32).to_le_bytes());
    out.extend_from_slice(bytes);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

/// A blob entry.
fn entry(version: i32, kind: i32, keywords: &[&str], code: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for v in [version, kind, 7, 7, 7, 7] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&(keywords.len() as i32).to_le_bytes());
    for keyword in keywords {
        padded(&mut out, keyword.as_bytes());
    }
    padded(&mut out, code);
    out.extend_from_slice(&[9, 9, 9, 9]);
    out
}

/// The blob and its tables: segment 0 holds the table and `segments[0]`, the other segments
/// the other entries, numbered in that order.
struct Blob {
    bytes: Vec<u8>,
    offsets: Vec<u64>,
    compressed: Vec<u64>,
    decompressed: Vec<u64>,
}

fn blob(segments: &[Vec<Vec<u8>>]) -> Blob {
    let count: usize = segments.iter().map(Vec::len).sum();
    let mut raw: Vec<Vec<u8>> = vec![Vec::new(); segments.len()];
    let mut table = Vec::new();
    table.extend_from_slice(&(count as i32).to_le_bytes());
    let head = 4 + 12 * count;
    for (s, entries) in segments.iter().enumerate() {
        let mut at = if s == 0 { head } else { 0 };
        for entry in entries {
            for v in [at, entry.len(), s] {
                table.extend_from_slice(&(v as i32).to_le_bytes());
            }
            at += entry.len();
            raw[s].extend_from_slice(entry);
        }
    }
    raw[0].splice(0..0, table);
    let mut blob = Blob {
        bytes: vec![0xee; 3],
        offsets: Vec::new(),
        compressed: Vec::new(),
        decompressed: Vec::new(),
    };
    for segment in raw {
        let block = lz4(&segment);
        blob.offsets.push(blob.bytes.len() as u64);
        blob.compressed.push(block.len() as u64);
        blob.decompressed.push(segment.len() as u64);
        blob.bytes.extend_from_slice(&block);
    }
    blob
}

const VERTEX_A: &str = "#version 300 es\n#if defined(X)\nuniform vec4 x;\n#endif\nvoid main() { gl_Position = vec4(0); }";
const FRAGMENT_A: &str =
    "#version 300 es\nprecision highp float;\nout vec4 c;\nvoid main() { c = vec4(1); }";
const FRAGMENT_B: &str =
    "#version 300 es\nprecision highp float;\nout vec4 c;\nvoid main() { c = vec4(0.5); }";
const VERTEX_C: &str = "#version 310 es\nvoid main() { gl_Position = vec4(1); }";

fn program_text(vertex: &str, fragment: &str) -> String {
    format!("#ifdef VERTEX\n{vertex}\n#endif\n\n#ifdef FRAGMENT\n{fragment}\n  #endif  \n")
}

/// The blob of the sample shader: entries 0 and 1 in segment 0 after the table, 2 and 3 in
/// segment 1.
fn sample_blob(entries: [Vec<u8>; 4]) -> Blob {
    let [a, b, c, d] = entries;
    blob(&[vec![a, b], vec![c, d]])
}

fn sample_entries() -> [Vec<u8>; 4] {
    [
        entry(
            202_012_090,
            4,
            &[],
            program_text(VERTEX_A, FRAGMENT_A).as_bytes(),
        ),
        // The keywords in another order than the program names them.
        entry(
            202_012_090,
            4,
            &["_SHADOW", "_LAMBERT"],
            program_text(VERTEX_A, FRAGMENT_B).as_bytes(),
        ),
        entry(
            202_012_090,
            3,
            &["FOG_LINEAR"],
            program_text(VERTEX_C, FRAGMENT_A).as_bytes(),
        ),
        entry(1, 21, &[], b"SPIR-V"),
    ]
}

fn shader_with(blob: &Blob) -> Value {
    let property = |name: &str, kind: i64, flags: u64, default: [f32; 4]| {
        st(vec![
            ("m_Name", text(name)),
            ("m_Description", text("for the editor")),
            ("m_Attributes", list(vec![])),
            ("m_Type", int(kind)),
            ("m_Flags", uint(flags)),
            ("m_DefValue[0]", float(default[0])),
            ("m_DefValue[1]", float(default[1])),
            ("m_DefValue[2]", float(default[2])),
            ("m_DefValue[3]", float(default[3])),
            (
                "m_DefTexture",
                st(vec![("m_DefaultName", text("white")), ("m_TexDim", int(2))]),
            ),
        ])
    };
    let base = pass(
        0,
        state("Base", 0, &[("LIGHTMODE", "SRPDEFAULTUNLIT")]),
        programs(vec![
            vec![],
            vec![
                sub_program(0, &[], 4),
                sub_program(1, &[1, 2], 4),
                sub_program(2, &[0], 3),
                sub_program(3, &[], 21),
            ],
            vec![],
            vec![
                sub_program(0, &[], 4),
                sub_program(1, &[1, 2], 4),
                sub_program(2, &[0], 3),
                sub_program(3, &[], 21),
            ],
        ]),
    );
    let mut use_pass = pass(1, state("", 0, &[]), programs(vec![]));
    set(&mut use_pass, &["m_UseName"], text("Test/Other/CASTER"));
    let mut grab = pass(2, state("", 0, &[]), programs(vec![]));
    set(&mut grab, &["m_TextureName"], text("_GrabTexture"));
    set(&mut grab, &["m_Tags"], tags(&[("LIGHTMODE", "ALWAYS")]));

    let mut separate = state("Separate", 200, &[]);
    set(&mut separate, &["rtSeparateBlend"], Value::Bool(true));
    for target in 0..8 {
        let mask = 15.0 - target as f32;
        set(
            &mut separate,
            &[&format!("rtBlend{target}")],
            blend([5.0, 10.0, 1.0, 0.0, 0.0, 0.0, mask]),
        );
    }
    set(&mut separate, &["offsetFactor"], sv(-1.0));
    set(&mut separate, &["offsetUnits"], sv(-1.5));
    let without_programs = pass(0, separate, programs(vec![vec![sub_program(3, &[], 21)]]));

    let sub = |lod: i64, sub_tags: &[(&str, &str)], passes: Vec<Value>| {
        st(vec![
            ("m_Passes", list(passes)),
            ("m_Tags", tags(sub_tags)),
            ("m_LOD", int(lod)),
        ])
    };
    let nested = |values: &[u64]| {
        list(vec![
            list(vec![uint(0)]),
            list(values.iter().map(|&v| uint(v)).collect()),
        ])
    };
    st(vec![
        ("m_Name", text("")),
        (
            "m_ParsedForm",
            st(vec![
                (
                    "m_PropInfo",
                    st(vec![(
                        "m_Props",
                        list(vec![
                            property("_Color", 0, 16, [1.0, 0.5, 0.25, 1.0]),
                            property("_Vector", 1, 0, [1.0, 2.0, 3.0, 4.0]),
                            property("_Float", 2, 0, [0.1, 0.0, 0.0, 0.0]),
                            property("_Range", 3, 0, [0.5, 0.0, 1.0, 0.0]),
                            property("_MainTex", 4, 0, [0.0, 0.0, 0.0, 0.0]),
                        ]),
                    )]),
                ),
                (
                    "m_SubShaders",
                    list(vec![
                        sub(
                            100,
                            &[("RenderType", "Opaque"), ("QUEUE", "Geometry")],
                            vec![base, use_pass, grab],
                        ),
                        sub(0, &[], vec![without_programs]),
                    ]),
                ),
                (
                    "m_KeywordNames",
                    list(vec![text("FOG_LINEAR"), text("_LAMBERT"), text("_SHADOW")]),
                ),
                ("m_KeywordFlags", Value::Bytes(vec![0, 1, 1])),
                ("m_Name", text("Test/Main \"quoted\"")),
                ("m_CustomEditorName", text("Editor")),
                ("m_FallbackName", text("Test/Fallback")),
                ("m_Dependencies", list(vec![])),
                ("m_DisableNoSubshadersMessage", Value::Bool(false)),
            ]),
        ),
        ("platforms", list(vec![uint(18), uint(9)])),
        ("offsets", nested(&blob.offsets)),
        ("compressedLengths", nested(&blob.compressed)),
        ("decompressedLengths", nested(&blob.decompressed)),
        ("compressedBlob", Value::Bytes(blob.bytes.clone())),
        ("m_Dependencies", list(vec![])),
        ("m_NonModifiableTextures", Value::Map(vec![])),
        ("m_ShaderIsBaked", Value::Bool(true)),
    ])
}

fn sample() -> Value {
    shader_with(&sample_blob(sample_entries()))
}

const OPAQUE_BLEND: &str =
    r#"{"src":1,"dst":0,"src_alpha":1,"dst_alpha":0,"op":0,"op_alpha":0,"color_mask":15}"#;
const STENCIL: &str = r#"{"ref":{"property":"_Stencil","value":0},"read_mask":255,"write_mask":255,"both":{"comp":8,"pass":2,"fail":0,"z_fail":0},"front":{"comp":8,"pass":0,"fail":0,"z_fail":0},"back":{"comp":8,"pass":0,"fail":0,"z_fail":0}}"#;

fn expected() -> String {
    let mut out = String::new();
    out.push_str(r#"{"format":"shader-program","version":1,"name":"Test/Main \"quoted\"","fallback":"Test/Fallback","properties":["#);
    out.push_str(r#"{"name":"_Color","type":0,"flags":16,"default":[1,0.5,0.25,1]},"#);
    out.push_str(r#"{"name":"_Vector","type":1,"flags":0,"default":[1,2,3,4]},"#);
    out.push_str(r#"{"name":"_Float","type":2,"flags":0,"default":[0.1,0,0,0]},"#);
    out.push_str(r#"{"name":"_Range","type":3,"flags":0,"default":[0.5,0,1,0]},"#);
    out.push_str(r#"{"name":"_MainTex","type":4,"flags":0,"default":[0,0,0,0],"texture":{"name":"white","dimension":2}}"#);
    out.push_str(r#"],"keywords":["FOG_LINEAR","_LAMBERT","_SHADOW"],"keyword_flags":[0,1,1],"sub_shaders":["#);
    out.push_str(r#"{"lod":100,"tags":{"RenderType":"Opaque","QUEUE":"Geometry"},"passes":["#);
    out.push_str(
        r#"{"kind":"pass","name":"Base","lod":0,"tags":{"LIGHTMODE":"SRPDEFAULTUNLIT"},"state":"#,
    );
    out.push_str(r#"{"cull":2,"z_test":4,"z_write":1,"z_clip":1,"conservative":0,"offset_factor":0,"offset_units":0,"alpha_to_mask":0,"blend":["#);
    out.push_str(OPAQUE_BLEND);
    out.push_str(r#"],"stencil":"#);
    out.push_str(STENCIL);
    out.push_str(r#"},"programs":["#);
    out.push_str(r#"{"keywords":[],"type":4,"requirements":33,"vertex":0,"fragment":1},"#);
    out.push_str(r#"{"keywords":[1,2],"type":4,"requirements":33,"vertex":0,"fragment":2},"#);
    out.push_str(r#"{"keywords":[0],"type":3,"requirements":33,"vertex":3,"fragment":1}"#);
    out.push_str(r#"]},"#);
    out.push_str(r#"{"kind":"use","use":"Test/Other/CASTER"},"#);
    out.push_str(r#"{"kind":"grab","texture":"_GrabTexture","tags":{"LIGHTMODE":"ALWAYS"}}"#);
    out.push_str(r#"]},{"lod":0,"tags":{},"passes":["#);
    out.push_str(r#"{"kind":"pass","name":"Separate","lod":200,"tags":{},"state":"#);
    out.push_str(r#"{"cull":2,"z_test":4,"z_write":1,"z_clip":1,"conservative":0,"offset_factor":-1,"offset_units":-1.5,"alpha_to_mask":0,"blend":["#);
    for target in 0..8 {
        if target > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            r#"{{"src":5,"dst":10,"src_alpha":1,"dst_alpha":0,"op":0,"op_alpha":0,"color_mask":{}}}"#,
            15 - target
        ));
    }
    out.push_str(r#"],"stencil":"#);
    out.push_str(STENCIL);
    out.push_str(r#"},"programs":[]}]}],"sources":["#);
    let sources: Vec<String> = [VERTEX_A, FRAGMENT_A, FRAGMENT_B, VERTEX_C]
        .iter()
        .map(|s| serde_json::to_string(s).unwrap())
        .collect();
    out.push_str(&sources.join(","));
    out.push_str("]}");
    out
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
fn shaders_a_container_lists_are_roots() {
    let path = vec!["assets/sekai/assetbundle/resources/ondemand/shader/live/a.shader".to_owned()];
    assert!(ShaderProgram.is_root(&index(48), None, &path));
    assert!(!ShaderProgram.is_root(&index(48), None, &[]));
    assert!(!ShaderProgram.is_root(&index(21), None, &path));
}

#[test]
fn a_shader_is_its_properties_keywords_passes_and_stage_texts() {
    let document = convert(sample()).unwrap();
    assert_eq!(document, expected());
    let parsed: serde_json::Value = serde_json::from_str(&document).unwrap();
    assert_eq!(parsed["sources"].as_array().unwrap().len(), 4);
}

#[test]
fn the_cost_counts_the_segments_the_blob_decompresses_to() {
    let mut shader = sample();
    let light = ShaderProgram
        .cost(
            root(),
            &index(48),
            &Bundle {
                shader: shader.clone(),
            },
        )
        .memory;
    set(
        &mut shader,
        &["decompressedLengths", "1", "1"],
        uint(1 << 30),
    );
    let claimed = ShaderProgram
        .cost(root(), &index(48), &Bundle { shader })
        .memory;
    assert!(claimed >= light + (1 << 30) - 4096, "{light} {claimed}");
}

#[test]
fn the_same_shader_gives_the_same_bytes() {
    assert_eq!(convert(sample()).unwrap(), convert(sample()).unwrap());
}

#[test]
fn a_pass_with_programs_of_other_types_only_has_an_empty_list() {
    // The second subshader's pass holds only a program for Vulkan: covered by the sample. A
    // shader whose passes hold no program for OpenGL ES needs no blob for it either.
    let mut shader = sample();
    set(
        &mut shader,
        &["m_ParsedForm", "m_SubShaders"],
        list(vec![
            at(&mut sample(), &["m_ParsedForm", "m_SubShaders", "1"]).clone(),
        ]),
    );
    set(&mut shader, &["platforms"], list(vec![uint(18)]));
    let document = convert(shader).unwrap();
    assert!(
        document.contains(r#""programs":[]}]}],"sources":[]}"#),
        "{document}"
    );
}

/// Checks that `shader` fails with `code` and a message that contains `part`.
fn expect(shader: Value, code: &str, part: &str) {
    let error = error(shader);
    assert_eq!(error.code, code, "{}", error.message);
    assert!(error.message.contains(part), "{}", error.message);
}

#[test]
fn the_cases_the_form_does_not_hold_are_unsupported() {
    let unsupported = |shader: Value, part: &str| expect(shader, "unsupported", part);
    let base = ["m_ParsedForm", "m_SubShaders", "0", "m_Passes", "0"];
    let with = |path: &[&str], value: Value| {
        let mut shader = sample();
        set(&mut shader, path, value);
        shader
    };
    let pass_path =
        |rest: &[&'static str]| -> Vec<&'static str> { base.iter().chain(rest).copied().collect() };

    unsupported(with(&pass_path(&["m_Type"]), int(3)), "pass type 3");
    unsupported(
        with(
            &["m_NonModifiableTextures"],
            Value::Map(vec![(
                text("_Tex"),
                Value::PPtr(PPtr {
                    file_id: 0,
                    path_id: 2,
                }),
            )]),
        ),
        "non-modifiable textures",
    );
    unsupported(
        with(
            &["m_ParsedForm", "m_Dependencies"],
            list(vec![Value::PPtr(PPtr {
                file_id: 0,
                path_id: 2,
            })]),
        ),
        "dependencies in the parsed form",
    );
    unsupported(
        with(&["platforms"], list(vec![uint(18), uint(5)])),
        "no programs for OpenGL ES 3 (platforms 18, 5)",
    );
    unsupported(
        with(
            &pass_path(&["progFragment"]),
            programs(vec![vec![sub_program(0, &[], 4)]]),
        ),
        "programs in progFragment",
    );
    let mut not_player = programs(vec![]);
    set(&mut not_player, &["m_SubPrograms"], list(vec![st(vec![])]));
    unsupported(
        with(&pass_path(&["progVertex"]), not_player),
        "programs that are not player programs",
    );
    unsupported(
        with(
            &pass_path(&["progVertex", "m_PlayerSubPrograms", "1", "0"]),
            sub_program(0, &[0], 4),
        ),
        "program lists that differ",
    );
    // A pass that stands for another, with a name; one that copies the screen, with tags in its
    // state; one with programs, with tags on the pass.
    let use_pass = ["m_ParsedForm", "m_SubShaders", "0", "m_Passes", "1"];
    let grab = ["m_ParsedForm", "m_SubShaders", "0", "m_Passes", "2"];
    unsupported(
        with(&[&use_pass[..], &["m_Name"][..]].concat(), text("X")),
        "pass 1: a pass that names another pass",
    );
    unsupported(
        with(
            &[&grab[..], &["m_State", "m_Tags"][..]].concat(),
            tags(&[("A", "B")]),
        ),
        "pass 2: a pass that grabs the screen",
    );
    unsupported(
        with(&pass_path(&["m_Tags"]), tags(&[("A", "B")])),
        "a name or tags outside the pass state",
    );

    let program_text_case = |text: &[u8]| {
        let mut entries = sample_entries();
        entries[0] = entry(202_012_090, 4, &[], text);
        shader_with(&sample_blob(entries))
    };
    let mut other_version = sample_entries();
    other_version[0] = entry(
        202_012_091,
        4,
        &[],
        program_text(VERTEX_A, FRAGMENT_A).as_bytes(),
    );
    unsupported(
        shader_with(&sample_blob(other_version)),
        "a blob entry of version 202012091",
    );
    // Another version has its own layout, which is not read: here only the version and the type.
    let mut other_layout = sample_entries();
    other_layout[0] = [202_308_010_i32, 4]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    unsupported(
        shader_with(&sample_blob(other_layout)),
        "a blob entry of version 202308010",
    );
    unsupported(
        program_text_case(
            program_text(VERTEX_A, FRAGMENT_A)
                .replace('\n', "\r\n")
                .as_bytes(),
        ),
        "a carriage return",
    );
    unsupported(
        program_text_case(
            format!("// a comment\n{}", program_text(VERTEX_A, FRAGMENT_A)).as_bytes(),
        ),
        "program text outside the vertex and fragment stages",
    );
    unsupported(
        program_text_case(
            format!(
                "{}#ifdef VERTEX\nx\n#endif\n",
                program_text(VERTEX_A, FRAGMENT_A)
            )
            .as_bytes(),
        ),
        "two vertex stages",
    );
    unsupported(
        program_text_case(b"#ifdef VERTEX\nx\n#endif\n"),
        "a program without a vertex or a fragment stage",
    );
    unsupported(
        program_text_case(b"#ifdef VERTEX\nx\n#endif\n#ifdef FRAGMENT\ny\n"),
        "the fragment stage does not end",
    );

    // The two identical program lists of the sample change together.
    let requirements = |value: i64| {
        let mut shader = sample();
        for n in ["1", "3"] {
            let path = pass_path(&["progVertex", "m_PlayerSubPrograms", n, "0"]);
            set(
                &mut shader,
                &[&path[..], &["m_ShaderRequirements"][..]].concat(),
                int(value),
            );
        }
        shader
    };
    unsupported(requirements(-1), "shader requirements out of range");
    unsupported(
        requirements((1 << 53) + 1),
        "shader requirements out of range",
    );
    // Within the range, the largest exact integer is written.
    assert!(
        convert(requirements(1 << 53))
            .unwrap()
            .contains(r#""requirements":9007199254740992"#)
    );
}

#[test]
fn inconsistent_shaders_are_malformed() {
    let malformed = |shader: Value, part: &str| expect(shader, "malformed", part);
    let base = ["m_ParsedForm", "m_SubShaders", "0", "m_Passes", "0"];
    let with = |path: &[&str], value: Value| {
        let mut shader = sample();
        set(&mut shader, path, value);
        shader
    };
    let program = |n: &'static str, rest: &[&'static str]| -> Vec<&'static str> {
        base.iter()
            .chain(&["progVertex", "m_PlayerSubPrograms", n, "1"])
            .chain(rest)
            .copied()
            .collect()
    };
    let both = |rest: &[&'static str], value: Value| {
        let mut shader = with(&program("1", rest), value.clone());
        set(&mut shader, &program("3", rest), value);
        shader
    };

    malformed(
        with(
            &["m_ParsedForm", "m_KeywordFlags"],
            Value::Bytes(vec![0, 1]),
        ),
        "the keyword flags and the keyword names differ in number",
    );
    malformed(
        both(&["m_KeywordIndices"], list(vec![uint(1), uint(3)])),
        "keyword 3 of 3",
    );
    // The type or the keywords of a blob entry differ from those of its program.
    malformed(
        both(&["m_GpuProgramType"], int(3)),
        "a blob entry of type 4 for a program of type 3",
    );
    malformed(
        both(&["m_KeywordIndices"], list(vec![uint(1)])),
        "the blob entry names other keywords than the program",
    );
    // A subshader or a pass with a tag twice.
    malformed(
        with(
            &["m_ParsedForm", "m_SubShaders", "0", "m_Tags"],
            tags(&[("A", "1"), ("A", "2")]),
        ),
        "subshader 0: the tag A twice",
    );
    malformed(
        with(
            &[&base[..], &["m_State", "m_Tags"][..]].concat(),
            tags(&[("A", "1"), ("A", "2")]),
        ),
        "pass 0: the tag A twice",
    );

    let entries_case = |entries: [Vec<u8>; 4]| shader_with(&sample_blob(entries));
    let mut not_utf8 = sample_entries();
    not_utf8[1] = entry(
        202_012_090,
        4,
        &["_SHADOW", "_LAMBERT"],
        b"#ifdef VERTEX\n\xff\n#endif\n",
    );
    malformed(
        entries_case(not_utf8),
        "blob entry 1: text that is not UTF-8",
    );
    let mut cut = sample_entries();
    cut[1].truncate(30);
    malformed(entries_case(cut), "blob entry 1: cut short");

    // A segment outside the blob, one that does not decompress to its length, a table that runs
    // past its segment, and an entry outside its segment.
    let good = sample_blob(sample_entries());
    let mut shader = shader_with(&good);
    set(
        &mut shader,
        &["compressedLengths", "1", "1"],
        uint(good.compressed[1] + 1),
    );
    malformed(shader, "a segment runs past the blob");
    let mut shader = shader_with(&good);
    set(
        &mut shader,
        &["decompressedLengths", "1", "0"],
        uint(good.decompressed[0] + 4),
    );
    malformed(shader, "a segment decompresses to");
    // A size no LZ4 block reaches is refused before it is allocated.
    let mut shader = shader_with(&good);
    set(
        &mut shader,
        &["decompressedLengths", "1", "0"],
        uint(u64::from(u32::MAX)),
    );
    malformed(shader, "claims to decompress to");
    // Two segments that share bytes could make one block decompress many times.
    let mut shader = shader_with(&good);
    set(
        &mut shader,
        &["offsets", "1", "1"],
        uint(good.offsets[0] + 1),
    );
    malformed(shader, "two segments overlap");
    let mut shader = shader_with(&good);
    set(
        &mut shader,
        &["offsets", "1"],
        list(vec![uint(good.offsets[0])]),
    );
    malformed(shader, "the segment tables differ in length");

    let mut table = Vec::new();
    table.extend_from_slice(&9_i32.to_le_bytes());
    let short = blob_of_raw(&[table]);
    malformed(shader_with(&short), "the entry table runs past its segment");
    let mut table = Vec::new();
    for v in [1_i32, 4 + 12, 400, 0] {
        table.extend_from_slice(&v.to_le_bytes());
    }
    malformed(
        shader_with(&blob_of_raw(&[table])),
        "blob entry 0: outside its segment",
    );
}

/// A blob of raw segments, each compressed as it is.
fn blob_of_raw(segments: &[Vec<u8>]) -> Blob {
    let mut blob = Blob {
        bytes: Vec::new(),
        offsets: Vec::new(),
        compressed: Vec::new(),
        decompressed: Vec::new(),
    };
    for segment in segments {
        let block = lz4(segment);
        blob.offsets.push(blob.bytes.len() as u64);
        blob.compressed.push(block.len() as u64);
        blob.decompressed.push(segment.len() as u64);
        blob.bytes.extend_from_slice(&block);
    }
    blob
}

#[test]
fn identical_program_lists_are_read_once() {
    // The sample has two identical lists; a third identical one changes nothing.
    let mut shader = sample();
    let path = [
        "m_ParsedForm",
        "m_SubShaders",
        "0",
        "m_Passes",
        "0",
        "progVertex",
        "m_PlayerSubPrograms",
    ];
    let lists = at(&mut shader, &path);
    let Value::Array(items) = lists else { panic!() };
    items.push(items[1].clone());
    assert_eq!(convert(shader).unwrap(), expected());
}
