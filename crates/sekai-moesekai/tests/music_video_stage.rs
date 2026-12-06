//! The `music-video-stage` form on objects built in memory.

#![cfg(feature = "music-video")]

use sekai_convert::{
    Asset, Chunk, Content, Context, ConvertError, Converter, EngineObject, Object, ObjectId,
    ObjectIndex, PPtr, Value,
};
use sekai_moesekai::music_video_stage::MusicVideoStage;
use sekai_moesekai::roots;
use serde_json::{Value as Json, json};

/// The file of the engine's own resources among those a reference may name, and its name.
const ENGINE: i32 = 9;
const ENGINE_FILE: &str = "Library/unity default resources";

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
            file: ENGINE_FILE.to_owned(),
            path_id: reference.path_id,
        }))
    }
}

impl Bundle {
    /// Changes the field `name` of object `path_id`.
    fn set(&mut self, path_id: i64, name: &str, to: Value) {
        let object = self
            .0
            .iter_mut()
            .find(|o| o.id.path_id == path_id)
            .expect("the object exists");
        let Value::Struct(fields) = &mut object.fields else {
            panic!("not a structure")
        };
        fields
            .iter_mut()
            .find(|(n, _)| n == name)
            .expect("the field exists")
            .1 = to;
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

fn xyz(x: f32, y: f32, z: f32) -> Value {
    s(vec![("x", f(x)), ("y", f(y)), ("z", f(z))])
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> Value {
    s(vec![("r", f(r)), ("g", f(g)), ("b", f(b)), ("a", f(a))])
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

fn game_object(path_id: i64, name: &str, components: &[i64]) -> Object {
    let components = components
        .iter()
        .map(|&c| s(vec![("component", r(c))]))
        .collect();
    object(
        path_id,
        1,
        "GameObject",
        None,
        s(vec![
            ("m_Component", list(components)),
            ("m_Name", text(name)),
            ("m_IsActive", Value::Bool(true)),
        ]),
    )
}

fn transform(path_id: i64, owner: i64, position: [f32; 3], children: &[i64]) -> Object {
    let [x, y, z] = position;
    object(
        path_id,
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
            ("m_LocalPosition", xyz(x, y, z)),
            ("m_LocalScale", xyz(1.0, 1.0, 1.0)),
            ("m_Children", list(children.iter().map(|&c| r(c)).collect())),
            ("m_Father", r(0)),
        ]),
    )
}

fn behaviour(path_id: i64, owner: i64, script: &str, fields: Vec<(&str, Value)>) -> Object {
    let mut all = vec![
        ("m_GameObject", r(owner)),
        ("m_Enabled", u(1)),
        ("m_Script", r(0)),
        ("m_Name", text("")),
    ];
    all.extend(fields);
    object(path_id, 114, "MonoBehaviour", Some(script), s(all))
}

/// The fields every renderer stores that the form reads.
fn renderer_fields(owner: i64, materials: &[i64]) -> Vec<(&'static str, Value)> {
    vec![
        ("m_GameObject", r(owner)),
        ("m_Enabled", Value::Bool(true)),
        (
            "m_Materials",
            list(materials.iter().map(|&m| r(m)).collect()),
        ),
        ("m_SortingLayer", i(0)),
        ("m_SortingOrder", i(0)),
    ]
}

fn mesh_renderer(path_id: i64, owner: i64, materials: &[i64]) -> Object {
    object(
        path_id,
        23,
        "MeshRenderer",
        None,
        s(renderer_fields(owner, materials)),
    )
}

fn mesh_filter(path_id: i64, owner: i64, mesh: i64) -> Object {
    object(
        path_id,
        33,
        "MeshFilter",
        None,
        s(vec![("m_GameObject", r(owner)), ("m_Mesh", r(mesh))]),
    )
}

/// A skinned renderer without bones, which draws `mesh` where its game object stands, with the
/// stored box of centre `(1, 2, 3)` and extent `(4, 5, 6)`.
fn skinned_renderer(path_id: i64, owner: i64, mesh: i64, materials: &[i64]) -> Object {
    let mut fields = renderer_fields(owner, materials);
    fields.extend([
        ("m_Mesh", r(mesh)),
        ("m_Bones", list(Vec::new())),
        ("m_BlendShapeWeights", list(Vec::new())),
        ("m_RootBone", r(0)),
        ("m_UpdateWhenOffscreen", Value::Bool(false)),
        (
            "m_AABB",
            s(vec![
                ("m_Center", xyz(1.0, 2.0, 3.0)),
                ("m_Extent", xyz(4.0, 5.0, 6.0)),
            ]),
        ),
    ]);
    object(path_id, 137, "SkinnedMeshRenderer", None, s(fields))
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

/// `count` vertices at `(k, k + 1, k + 2)` with the normal `+y`, the tangent `+z` and the texture
/// coordinates `(k, 0)`, in one stream of 48 bytes each. No vertices have no channels either, as
/// the engine stores a mesh that was emptied.
fn vertex_data(count: u8) -> Value {
    let mut channels = Vec::new();
    if count > 0 {
        channels.extend([
            channel(0, 0, 3),
            channel(12, 0, 3),
            channel(24, 0, 4),
            channel(0, 0, 0),
            channel(40, 0, 2),
        ]);
        channels.extend((5..14).map(|_| channel(0, 0, 0)));
    }
    let mut bytes = Vec::new();
    for k in 0..count {
        let k = f32::from(k);
        let floats = [
            k,
            k + 1.0,
            k + 2.0,
            0.0,
            1.0,
            0.0,
            0.0,
            0.0,
            1.0,
            1.0,
            k,
            0.0,
        ];
        bytes.extend(floats.into_iter().flat_map(f32::to_le_bytes));
    }
    s(vec![
        ("m_VertexCount", u(u64::from(count))),
        ("m_Channels", list(channels)),
        ("m_DataSize", Value::Bytes(bytes)),
    ])
}

/// A mesh of one submesh: a triangle of three vertices, or nothing when `vertices` is 0.
fn mesh(path_id: i64, name: &str, vertices: u8) -> Object {
    let indices: Vec<u8> = (0..u16::from(vertices))
        .flat_map(|v| v.to_le_bytes())
        .collect();
    object(
        path_id,
        43,
        "Mesh",
        None,
        s(vec![
            ("m_Name", text(name)),
            (
                "m_SubMeshes",
                list(vec![s(vec![
                    ("firstByte", u(0)),
                    ("indexCount", u(u64::from(vertices))),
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
            ("m_IndexBuffer", Value::Bytes(indices)),
            ("m_VertexData", vertex_data(vertices)),
            (
                "m_CompressedMesh",
                s(vec![("m_Vertices", s(vec![("m_NumItems", u(0))]))]),
            ),
        ]),
    )
}

fn material(path_id: i64, name: &str, texture: i64) -> Object {
    object(
        path_id,
        21,
        "Material",
        None,
        s(vec![
            ("m_Name", text(name)),
            ("m_Shader", r(32)),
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

fn texture(path_id: i64, name: &str) -> Object {
    object(
        path_id,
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

const SHADER_PROPERTY: &str = "Assembly-CSharp/Sekai.Core.ShaderProperty";
const SHADER_PROPERTY_GROUP: &str = "Assembly-CSharp/Sekai.Core.ShaderPropertyGroup";
const LENS_FLARE: &str =
    "Unity.RenderPipelines.Universal.Runtime/Sekai.Rendering.LensFlareSettings";

/// A stage: `stage` › (`floor`, `beam`, `flare`). The root has an animator and a group of shader
/// properties. `floor` draws a mesh and has a shader property, `beam` draws the same mesh through
/// a skinned renderer without bones, and `flare` has a lens flare whose atlas is an object outside
/// the prefab.
fn stage() -> Bundle {
    Bundle(vec![
        game_object(1, "stage", &[2, 40, 41]),
        transform(2, 1, [0.0; 3], &[4, 6, 8]),
        game_object(3, "floor", &[4, 10, 11, 42]),
        transform(4, 3, [1.0, 2.0, 3.0], &[]),
        game_object(5, "beam", &[6, 12]),
        transform(6, 5, [0.0, 4.0, 0.0], &[]),
        game_object(7, "flare", &[8, 43]),
        transform(8, 7, [0.0; 3], &[]),
        mesh_filter(10, 3, 30),
        mesh_renderer(11, 3, &[31]),
        skinned_renderer(12, 5, 30, &[31]),
        mesh(30, "floor_mesh", 3),
        material(31, "floor_mat", 33),
        object(
            32,
            48,
            "Shader",
            None,
            s(vec![(
                "m_ParsedForm",
                s(vec![("m_Name", text("Sekai/Live/Stage/LightMap"))]),
            )]),
        ),
        texture(33, "tex_BG_N_stage_01"),
        object(
            40,
            95,
            "Animator",
            None,
            s(vec![
                ("m_GameObject", r(1)),
                ("m_Enabled", u(1)),
                ("m_Avatar", r(60)),
                ("m_Controller", r(0)),
            ]),
        ),
        behaviour(
            41,
            1,
            SHADER_PROPERTY_GROUP,
            vec![
                ("properties", list(vec![r(42)])),
                ("color", rgba(1.0, 1.0, 1.0, 1.0)),
                ("overrideColor", u(0)),
                ("intensity", f(1.0)),
                ("overrideIntensity", u(0)),
            ],
        ),
        behaviour(
            42,
            3,
            SHADER_PROPERTY,
            vec![
                ("color", rgba(1.0, 0.5, 0.0, 1.0)),
                ("intensity", f(2.0)),
                ("autoDisableRenderer", u(1)),
            ],
        ),
        behaviour(
            43,
            7,
            LENS_FLARE,
            vec![("flareAtlas", r(61)), ("globalScale", f(1.0))],
        ),
        // Outside the prefab: the avatar of the animator and the atlas of the lens flare.
        object(60, 90, "Avatar", None, s(vec![("m_Name", text("stage"))])),
        behaviour(
            61,
            0,
            "Unity.RenderPipelines.Universal.Runtime/Sekai.Rendering.ProFlareAtlas",
            vec![],
        ),
    ])
}

fn convert(bundle: &Bundle) -> Result<Asset, ConvertError> {
    Ok(MusicVideoStage.convert(id(1), bundle)?.expect("an asset"))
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

/// The JSON of the model file of `asset`.
fn model(asset: &Asset) -> Json {
    let bytes = file(asset, "model");
    assert_eq!(&bytes[..4], b"glTF");
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    assert_eq!(&bytes[16..20], b"JSON");
    serde_json::from_slice(&bytes[20..20 + length]).unwrap()
}

/// The node named `name` of a model file.
fn node<'a>(model: &'a Json, name: &str) -> &'a Json {
    model["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["name"] == name)
        .expect("the node exists")
}

#[test]
fn a_stage_has_its_model_then_its_components_then_its_textures() {
    let asset = convert(&stage()).unwrap();
    let roles: Vec<&str> = asset.members.iter().map(|m| m.role.as_str()).collect();
    assert_eq!(roles, ["model", "components", "texture/0"]);
    let Content::Image(image) = &asset.members[2].content else {
        panic!("the texture is an image")
    };
    assert_eq!((image.width(), image.height()), (2, 2));
    let model = model(&asset);
    assert_eq!(model["images"][0]["name"], "tex_BG_N_stage_01");
    assert_eq!(
        model["materials"][0]["extras"]["unity"]["shader"],
        "Sekai/Live/Stage/LightMap"
    );
}

#[test]
fn a_node_with_an_animator_says_so() {
    let model = model(&convert(&stage()).unwrap());
    assert_eq!(node(&model, "stage")["extras"], json!({ "animator": true }));
    assert_eq!(node(&model, "floor").get("extras"), None);
}

#[test]
fn an_animator_with_a_controller_is_unsupported() {
    let mut bundle = stage();
    bundle.set(40, "m_Controller", r(60));
    assert_eq!(convert(&bundle).expect_err("an error").code, "unsupported");
}

#[test]
fn a_skinned_renderer_with_a_mesh_gives_its_stored_box_mirrored() {
    let model = model(&convert(&stage()).unwrap());
    assert_eq!(
        node(&model, "beam")["extras"],
        json!({ "bounds": { "center": [-1.0, 2.0, 3.0], "extent": [4.0, 5.0, 6.0] } })
    );
}

#[test]
fn a_box_the_engine_does_not_use_is_not_written() {
    // The engine measures the posed mesh at every frame.
    let mut measured = stage();
    measured.set(12, "m_UpdateWhenOffscreen", Value::Bool(true));
    assert_eq!(
        node(&model(&convert(&measured).unwrap()), "beam").get("extras"),
        None
    );
    // The renderer draws nothing.
    let mut empty = stage();
    empty.set(12, "m_Mesh", r(0));
    assert_eq!(
        node(&model(&convert(&empty).unwrap()), "beam").get("extras"),
        None
    );
}

#[test]
fn a_box_is_written_only_in_a_frame_the_model_file_names() {
    // Without bones, the renderer's own game object as its root bone is the frame of its node.
    let mut own = stage();
    own.set(12, "m_RootBone", r(6));
    assert_eq!(
        node(&model(&convert(&own).unwrap()), "beam")["extras"]["bounds"]["center"],
        json!([-1.0, 2.0, 3.0])
    );
    // Without bones the node has no skin to name another root bone.
    let mut other = stage();
    other.set(12, "m_RootBone", r(2));
    assert_eq!(convert(&other).expect_err("an error").code, "unsupported");
    // A root bone outside the prefab is no node of the file.
    let mut outside = stage();
    outside.set(12, "m_RootBone", r(60));
    assert_eq!(convert(&outside).expect_err("an error").code, "unsupported");
}

#[test]
fn the_sorting_of_a_renderer_is_written_when_it_is_not_zero() {
    let mut bundle = stage();
    bundle.set(11, "m_SortingOrder", i(-3));
    bundle.set(11, "m_SortingLayer", i(2));
    let model = model(&convert(&bundle).unwrap());
    assert_eq!(
        node(&model, "floor")["extras"],
        json!({ "sortingLayer": 2, "sortingOrder": -3 })
    );
}

#[test]
fn the_scripts_of_a_stage_are_listed_and_refer_to_each_other() {
    let asset = convert(&stage()).unwrap();
    let doc: Json = serde_json::from_slice(&file(&asset, "components")).unwrap();
    assert_eq!(
        doc,
        json!({
            "format": "components",
            "version": 1,
            "components": [
                {
                    "class": "MonoBehaviour",
                    "script": SHADER_PROPERTY_GROUP,
                    "node": "",
                    "enabled": true,
                    "fields": {
                        "properties": [{ "$ref": { "component": 1 } }],
                        "color": { "r": 1.0, "g": 1.0, "b": 1.0, "a": 1.0 },
                        "overrideColor": 0,
                        "intensity": 1.0,
                        "overrideIntensity": 0
                    }
                },
                {
                    "class": "MonoBehaviour",
                    "script": SHADER_PROPERTY,
                    "node": "floor",
                    "enabled": true,
                    "fields": {
                        "color": { "r": 1.0, "g": 0.5, "b": 0.0, "a": 1.0 },
                        "intensity": 2.0,
                        "autoDisableRenderer": 1
                    }
                }
            ]
        })
    );
}

#[test]
fn a_stage_without_listed_scripts_has_no_component_document() {
    let mut bundle = stage();
    bundle.set(1, "m_Component", list(vec![s(vec![("component", r(2))])]));
    bundle.set(
        3,
        "m_Component",
        list([4, 10, 11].map(|c| s(vec![("component", r(c))])).into()),
    );
    let asset = convert(&bundle).unwrap();
    let roles: Vec<&str> = asset.members.iter().map(|m| m.role.as_str()).collect();
    assert_eq!(roles, ["model", "texture/0"]);
}

#[test]
fn a_listed_script_that_refers_outside_the_prefab_is_unsupported() {
    let mut bundle = stage();
    bundle.set(41, "properties", list(vec![r(61)]));
    assert_eq!(convert(&bundle).expect_err("an error").code, "unsupported");
}

#[test]
fn a_mesh_without_vertices_is_not_drawn() {
    let mut bundle = stage();
    bundle.0.push(mesh(34, "emptied", 0));
    bundle.set(10, "m_Mesh", r(34));
    bundle.set(12, "m_Mesh", r(34));
    let asset = convert(&bundle).unwrap();
    let roles: Vec<&str> = asset.members.iter().map(|m| m.role.as_str()).collect();
    assert_eq!(roles, ["model", "components"]);
    let model = model(&asset);
    let floor = node(&model, "floor");
    assert_eq!(floor["extras"], json!({ "emptyMesh": true }));
    assert_eq!(floor.get("mesh"), None);
    assert_eq!(model.get("meshes"), None);
    assert_eq!(model.get("materials"), None);
}

#[test]
fn a_renderer_of_a_mesh_of_the_engine_names_its_materials() {
    let mut bundle = stage();
    let plane = Value::PPtr(PPtr {
        file_id: ENGINE,
        path_id: 10209,
    });
    bundle.set(10, "m_Mesh", plane);
    // The other renderer draws without a material: the material is in the file for the plane alone.
    bundle.set(12, "m_Materials", list(vec![r(0)]));
    let asset = convert(&bundle).unwrap();
    let roles: Vec<&str> = asset.members.iter().map(|m| m.role.as_str()).collect();
    assert_eq!(roles, ["model", "components", "texture/0"]);
    let model = model(&asset);
    let floor = node(&model, "floor");
    assert_eq!(
        floor["extras"],
        json!({ "engineMesh": { "file": ENGINE_FILE, "pathId": "10209", "materials": [0] } })
    );
    assert_eq!(floor.get("mesh"), None);
    assert_eq!(model["materials"].as_array().map(Vec::len), Some(1));
    assert_eq!(model["materials"][0]["name"], "floor_mat");
    assert_eq!(model["images"][0]["name"], "tex_BG_N_stage_01");
    // A slot without a material is null.
    bundle.set(11, "m_Materials", list(vec![r(0), r(31)]));
    let model = self::model(&convert(&bundle).unwrap());
    assert_eq!(
        node(&model, "floor")["extras"]["engineMesh"]["materials"],
        json!([null, 0])
    );
}

#[test]
fn the_same_stage_gives_the_same_bytes() {
    let first = convert(&stage()).unwrap();
    let second = convert(&stage()).unwrap();
    assert_eq!(file(&first, "model"), file(&second, "model"));
    assert_eq!(file(&first, "components"), file(&second, "components"));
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
fn roots_are_the_prefabs_the_game_loads_of_a_stage_and_of_a_decoration() {
    let root = |path: &str| roots::music_video_stage(&index(1), None, &[path.to_owned()]);
    let base = "assets/sekai/assetbundle/resources/ondemand/live_pv/model";
    assert!(root(&format!("{base}/stage/0001/stage.prefab")));
    assert!(root(&format!(
        "{base}/stage_decoration/0600/Decoration.prefab"
    )));
    assert!(root(&format!(
        "{base}/stage_decoration/104740/decoration.prefab"
    )));
    // The other prefabs and the imported models of the same bundles.
    assert!(!root(&format!("{base}/stage/0001/stage_vr.prefab")));
    assert!(!root(&format!("{base}/stage/0001/fbx/stage_07.fbx")));
    assert!(!root(&format!(
        "{base}/stage_decoration/0600/decoration_for_debug.prefab"
    )));
    assert!(!root(&format!(
        "{base}/stage_decoration/0600/prefab/decoration.prefab"
    )));
    // A stage's prefab is not `decoration`, and a decoration's is not `stage`.
    assert!(!root(&format!("{base}/stage/0001/decoration.prefab")));
    assert!(!root(&format!("{base}/stage_decoration/0600/stage.prefab")));
    // Other bundles that hold a prefab of the same name.
    assert!(!root(&format!(
        "{base}/camera_decoration/0008/decoration.prefab"
    )));
    assert!(!roots::music_video_stage(
        &index(4),
        None,
        &[format!("{base}/stage/0001/stage.prefab")]
    ));
}
