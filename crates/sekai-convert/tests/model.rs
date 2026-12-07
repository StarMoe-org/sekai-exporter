//! Model files on objects built in memory: the choices a form makes in `ModelConfig`, files of
//! several scenes, the shaders a material names and the triangles of a mesh that no renderer need
//! draw.

#![cfg(feature = "model")]

use std::collections::BTreeMap;

use sekai_convert::model::{
    MaterialKeys, MeshTriangles, ModelConfig, NodeKeys, Outside, ParsedShader, Prefab, StateValue,
    Unattached, mesh_triangles, model_file, model_scenes, model_scenes_with,
    scene_component_documents,
};
use sekai_convert::{Chunk, Context, ConvertError, EngineObject, Object, ObjectId, PPtr, Value};
use sekai_format::components::Bytes;
use serde_json::{Value as Json, json};

/// The file of the engine's own resources among those a reference may name, and its name.
const ENGINE: i32 = 9;
const ENGINE_FILE: &str = "Resources/unity_builtin_extra";

/// One file of one bundle, holding the given objects.
struct File(Vec<Object>);

fn id(path_id: i64) -> ObjectId {
    ObjectId {
        bundle: 0,
        file: 0,
        path_id,
    }
}

impl Context for File {
    fn object(&self, id: ObjectId) -> Result<Object, ConvertError> {
        self.0
            .iter()
            .find(|o| o.id == id)
            .cloned()
            .ok_or_else(|| ConvertError::new("missing_object", "no such object"))
    }

    fn resolve(&self, _: ObjectId, reference: PPtr) -> Result<Option<ObjectId>, ConvertError> {
        if reference.file_id == ENGINE {
            return Err(ConvertError::new(
                "missing_object",
                "an object of the engine, which no bundle holds",
            ));
        }
        assert_eq!(reference.file_id, 0);
        Ok((reference.path_id != 0).then(|| id(reference.path_id)))
    }

    fn engine_object(
        &self,
        _: ObjectId,
        reference: PPtr,
    ) -> Result<Option<EngineObject>, ConvertError> {
        Ok((reference.file_id == ENGINE).then(|| EngineObject {
            file: ENGINE_FILE.to_owned(),
            path_id: reference.path_id,
        }))
    }

    fn resource(&self, _: ObjectId, path: &str, _: u64, _: u64) -> Result<Chunk<'_>, ConvertError> {
        Err(ConvertError::new("missing_resource", path))
    }

    fn container(&self, _: ObjectId) -> Result<Vec<(String, ObjectId)>, ConvertError> {
        Ok(Vec::new())
    }

    fn file_name(&self, _: ObjectId) -> Result<&str, ConvertError> {
        Ok("CAB-test")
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

fn map(entries: Vec<(Value, Value)>) -> Value {
    Value::Map(entries)
}

/// The map of the string keys `entries`.
fn string_map(entries: &[(&str, &str)]) -> Value {
    let entries = entries
        .iter()
        .map(|&(key, value)| (text(key), text(value)))
        .collect();
    map(entries)
}

/// A reference to the object with the path ID `path_id`, or a null reference for 0.
fn r(path_id: i64) -> Value {
    Value::PPtr(PPtr {
        file_id: 0,
        path_id,
    })
}

fn xyz(x: f32, y: f32, z: f32) -> Value {
    s(vec![("x", f(x)), ("y", f(y)), ("z", f(z))])
}

fn xy(x: f32, y: f32) -> Value {
    s(vec![("x", f(x)), ("y", f(y))])
}

fn object(path_id: i64, class_id: i32, fields: Value) -> Object {
    Object {
        id: id(path_id),
        class_id,
        class: String::new(),
        script: None,
        fields,
    }
}

/// A game object with the objects `components`, the transform first among them, and active when
/// `active` is set.
fn game_object(path_id: i64, name: &str, components: &[i64], active: bool) -> Object {
    let entries = components
        .iter()
        .map(|&component| s(vec![("component", r(component))]))
        .collect();
    object(
        path_id,
        1,
        s(vec![
            ("m_Name", text(name)),
            ("m_IsActive", Value::Bool(active)),
            ("m_Component", list(entries)),
        ]),
    )
}

fn transform(path_id: i64, owner: i64, position: [f32; 3]) -> Object {
    let [x, y, z] = position;
    object(
        path_id,
        4,
        s(vec![
            ("m_GameObject", r(owner)),
            ("m_LocalPosition", xyz(x, y, z)),
            (
                "m_LocalRotation",
                s(vec![
                    ("x", f(0.0)),
                    ("y", f(0.0)),
                    ("z", f(0.0)),
                    ("w", f(1.0)),
                ]),
            ),
            ("m_LocalScale", xyz(1.0, 1.0, 1.0)),
            ("m_Children", list(Vec::new())),
            ("m_Father", r(0)),
        ]),
    )
}

fn mesh_renderer(path_id: i64, owner: i64, materials: &[i64]) -> Object {
    object(
        path_id,
        23,
        s(vec![
            ("m_GameObject", r(owner)),
            ("m_Enabled", u(1)),
            (
                "m_Materials",
                list(materials.iter().map(|&m| r(m)).collect()),
            ),
        ]),
    )
}

fn mesh_filter(path_id: i64, owner: i64, mesh: i64) -> Object {
    object(
        path_id,
        33,
        s(vec![("m_GameObject", r(owner)), ("m_Mesh", r(mesh))]),
    )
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

/// Three vertices at `(k, k + 1, k + 2)` with the normal `+y`, the tangent `+z` and the texture
/// coordinates `uvs`, in one stream of 48 bytes each.
fn vertex_data(uvs: [[f32; 2]; 3]) -> Value {
    stored_vertices(uvs, false)
}

/// The vertices of [`vertex_data`], and when `skinned` is set, each bound to bone slot 0 with
/// weight 1, which makes them 56 bytes each.
fn stored_vertices(uvs: [[f32; 2]; 3], skinned: bool) -> Value {
    let mut channels = vec![
        channel(0, 0, 3),
        channel(12, 0, 3),
        channel(24, 0, 4),
        channel(0, 0, 0),
        channel(40, 0, 2),
    ];
    channels.extend((5..12).map(|_| channel(0, 0, 0)));
    if skinned {
        channels.extend([channel(48, 0, 1), channel(52, 10, 1)]);
    }
    let mut bytes = Vec::new();
    for (k, uv) in (0..3).zip(uvs) {
        let position = [k as f32, k as f32 + 1.0, k as f32 + 2.0];
        let floats = position
            .into_iter()
            .chain([0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0]);
        bytes.extend(floats.flat_map(f32::to_le_bytes));
        bytes.extend(uv.into_iter().flat_map(f32::to_le_bytes));
        if skinned {
            bytes.extend(1.0f32.to_le_bytes());
            bytes.extend(0u32.to_le_bytes());
        }
    }
    s(vec![
        ("m_VertexCount", u(3)),
        ("m_Channels", list(channels)),
        ("m_DataSize", Value::Bytes(bytes)),
    ])
}

/// A mesh of one submesh with the three vertices `0, 1, 2`.
fn mesh(path_id: i64, name: &str, uvs: [[f32; 2]; 3]) -> Object {
    let indices: Vec<u8> = [0u16, 1, 2].iter().flat_map(|v| v.to_le_bytes()).collect();
    object(
        path_id,
        43,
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
            ("m_BindPose", list(Vec::new())),
            (
                "m_Shapes",
                s(vec![
                    ("vertices", list(Vec::new())),
                    ("shapes", list(Vec::new())),
                    ("channels", list(Vec::new())),
                    ("fullWeights", list(Vec::new())),
                ]),
            ),
            (
                "m_VariableBoneCountWeights",
                s(vec![("m_Data", list(Vec::new()))]),
            ),
            ("m_IndexFormat", i(0)),
            ("m_IndexBuffer", Value::Bytes(indices)),
            ("m_VertexData", vertex_data(uvs)),
            (
                "m_CompressedMesh",
                s(vec![("m_Vertices", s(vec![("m_NumItems", u(0))]))]),
            ),
        ]),
    )
}

/// A material whose texture properties `textures` bind to textures, or leave without one for 0.
fn material(path_id: i64, name: &str, textures: &[(&str, i64)]) -> Object {
    let entries = textures
        .iter()
        .map(|&(name, texture)| {
            let env = s(vec![
                ("m_Texture", r(texture)),
                ("m_Scale", xy(1.0, 1.0)),
                ("m_Offset", xy(0.0, 0.0)),
            ]);
            (text(name), env)
        })
        .collect();
    object(
        path_id,
        21,
        s(vec![
            ("m_Name", text(name)),
            ("m_Shader", r(0)),
            ("m_ValidKeywords", list(Vec::new())),
            ("m_InvalidKeywords", list(Vec::new())),
            ("m_CustomRenderQueue", i(-1)),
            (
                "m_SavedProperties",
                s(vec![
                    ("m_TexEnvs", map(entries)),
                    ("m_Ints", map(Vec::new())),
                    ("m_Floats", map(Vec::new())),
                    ("m_Colors", map(Vec::new())),
                ]),
            ),
        ]),
    )
}

/// A 2 x 2 RGBA32 texture.
fn texture(path_id: i64, name: &str) -> Object {
    object(
        path_id,
        28,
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

/// The texture coordinates of a mesh, with `v` beyond the image.
const UVS: [[f32; 2]; 3] = [[0.25, 0.75], [0.0, 1.0], [1.5, -0.25]];

/// An inactive game object `body` that draws the mesh, with one material that binds `_MainTex` to
/// a texture and leaves `_DetailTex` without one.
fn part() -> File {
    File(vec![
        game_object(1, "body", &[2, 9, 10], false),
        transform(2, 1, [0.0, 1.0, 0.0]),
        mesh(5, "body_mesh", UVS),
        material(6, "body_mat", &[("_MainTex", 7), ("_DetailTex", 0)]),
        texture(7, "body_C"),
        mesh_renderer(9, 3, &[6]),
        mesh_filter(10, 3, 5),
    ])
}

fn base_config() -> ModelConfig<'static> {
    ModelConfig {
        node_keys: None,
        material_keys: None,
        skip_empty_meshes: false,
        engine_mesh_materials: false,
        custom_attributes: false,
        engine_shaders: false,
    }
}

/// The part's model file, as a GLB file.
fn part_glb(config: &ModelConfig<'_>) -> Vec<u8> {
    let file = part();
    let prefab = Prefab::read(id(1), &file).expect("a prefab");
    model_file(&prefab, config, &file)
        .expect("a model file")
        .glb
}

/// A GLB file read back: its JSON and its binary chunk.
struct Glb {
    json: Json,
    bin: Vec<u8>,
}

impl Glb {
    fn read(bytes: &[u8]) -> Self {
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!(&bytes[..4], b"glTF");
        assert_eq!(word(4), 2);
        assert_eq!(word(8), bytes.len());
        let json_length = word(12);
        assert_eq!(&bytes[16..20], b"JSON");
        assert_eq!(json_length % 4, 0);
        let json = serde_json::from_slice(&bytes[20..20 + json_length]).unwrap();
        let at = 20 + json_length;
        let bin = if at == bytes.len() {
            Vec::new()
        } else {
            assert_eq!(&bytes[at + 4..at + 8], b"BIN\0");
            bytes[at + 8..at + 8 + word(at)].to_vec()
        };
        Self { json, bin }
    }

    /// The values of the accessor `index`, which reads 32-bit floats from the binary chunk:
    /// `width` for each of its elements.
    fn floats(&self, index: usize, width: usize) -> Vec<Vec<f32>> {
        let accessor = &self.json["accessors"][index];
        assert_eq!(accessor["componentType"], json!(5126));
        let view = &self.json["bufferViews"][accessor["bufferView"].as_u64().unwrap() as usize];
        let start = view["byteOffset"].as_u64().unwrap() as usize;
        let length = view["byteLength"].as_u64().unwrap() as usize;
        let values: Vec<f32> = self.bin[start..start + length]
            .chunks(4)
            .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
            .collect();
        let elements: Vec<Vec<f32>> = values.chunks(width).map(<[f32]>::to_vec).collect();
        assert_eq!(elements.len() as u64, accessor["count"].as_u64().unwrap());
        elements
    }

    /// The accessor of the attribute `name` of the first primitive of the mesh `mesh`.
    fn attribute(&self, mesh: usize, name: &str) -> usize {
        self.json["meshes"][mesh]["primitives"][0]["attributes"][name]
            .as_u64()
            .unwrap() as usize
    }

    /// The node extras of `node`.
    fn extras(&self, node: usize) -> &Json {
        &self.json["nodes"][node]["extras"]
    }
}

/// The texture coordinates the first mesh is drawn with.
fn part_uvs(config: &ModelConfig<'_>) -> Vec<[f32; 2]> {
    let glb = Glb::read(&part_glb(config));
    let uv = glb.attribute(0, "TEXCOORD_0");
    glb.floats(uv, 2)
        .into_iter()
        .map(|pair| [pair[0], pair[1]])
        .collect()
}

/// The texture properties of the part's material.
fn texture_properties(config: &ModelConfig<'_>) -> Json {
    let glb = Glb::read(&part_glb(config));
    glb.json["materials"][0]["extras"]["unity"]["textures"].clone()
}

#[test]
fn texture_coordinates_are_flipped() {
    assert_eq!(
        part_uvs(&base_config()),
        [[0.25, 0.25], [0.0, 0.0], [1.5, 1.25]]
    );
}

#[test]
fn textures_name_their_png_images_directly() {
    let glb = Glb::read(&part_glb(&base_config()));
    assert!(glb.json.get("extensionsUsed").is_none());
    assert!(glb.json.get("extensionsRequired").is_none());
    assert_eq!(glb.json["textures"], json!([{ "sampler": 0, "source": 0 }]));
    assert_eq!(
        glb.json["images"],
        json!([{ "name": "body_C", "uri": "texture/0.png" }])
    );
}

#[test]
fn a_texture_property_without_a_texture_is_written_with_a_null_texture() {
    assert_eq!(
        texture_properties(&base_config()),
        json!({
            "_MainTex": { "texture": 0, "scale": [1.0, 1.0], "offset": [0.0, 0.0] },
            "_DetailTex": { "texture": null, "scale": [1.0, 1.0], "offset": [0.0, 0.0] }
        })
    );
}

/// The node keys of a source that gives each node the path ID of its game object as
/// `sourceObject`.
struct SourceObjects;

impl NodeKeys for SourceObjects {
    fn keys(
        &self,
        object: ObjectId,
        cx: &dyn Context,
    ) -> Result<BTreeMap<String, Json>, ConvertError> {
        let game_object = cx.object(object)?;
        let name = game_object.fields.get("m_Name").and_then(Value::as_str);
        let source = json!({
            "file": cx.file_name(object)?,
            "pathId": object.path_id.to_string(),
            "name": name,
        });
        Ok(BTreeMap::from([("sourceObject".to_owned(), source)]))
    }
}

#[test]
fn node_extras_hold_only_the_state_that_differs_from_the_default() {
    let glb = Glb::read(&part_glb(&base_config()));
    assert_eq!(glb.extras(0), &json!({ "active": false }));
}

#[test]
fn every_node_has_the_keys_of_the_form_and_of_its_source() {
    let config = ModelConfig {
        node_keys: Some(&SourceObjects),
        ..base_config()
    };
    let glb = Glb::read(&part_glb(&config));
    assert_eq!(
        glb.extras(0),
        &json!({
            "active": false,
            "sourceObject": { "file": "CAB-test", "pathId": "1", "name": "body" },
        })
    );
}

/// Material keys that add `usage`, and the key `clash` under the given name when it is given.
struct MaterialUsage {
    clash: Option<&'static str>,
}

impl MaterialKeys for MaterialUsage {
    fn keys(
        &self,
        material: ObjectId,
        cx: &dyn Context,
    ) -> Result<BTreeMap<String, Json>, ConvertError> {
        let material = cx.object(material)?;
        let name = material.fields.get("m_Name").and_then(Value::as_str);
        let mut keys = BTreeMap::from([
            ("usage".to_owned(), json!(name)),
            (
                "furniture".to_owned(),
                json!({ "tiers": ["base", "detail"] }),
            ),
        ]);
        if let Some(clash) = self.clash {
            keys.insert(clash.to_owned(), Json::Null);
        }
        Ok(keys)
    }
}

/// The material extras of the part's material, written with `keys` as its material keys.
fn part_material_keys(keys: &MaterialUsage) -> Json {
    let config = ModelConfig {
        material_keys: Some(keys),
        ..base_config()
    };
    let glb = Glb::read(&part_glb(&config));
    glb.json["materials"][0]["extras"]["unity"].clone()
}

#[test]
fn the_material_keys_of_the_form_follow_the_keys_of_the_material() {
    let unity = part_material_keys(&MaterialUsage { clash: None });
    assert_eq!(
        unity,
        json!({
            "shader": null,
            "renderQueue": -1,
            "keywords": { "valid": [], "invalid": [] },
            "textures": {
                "_MainTex": { "texture": 0, "scale": [1.0, 1.0], "offset": [0.0, 0.0] },
                "_DetailTex": { "texture": null, "scale": [1.0, 1.0], "offset": [0.0, 0.0] }
            },
            "floats": {},
            "ints": {},
            "colors": {},
            "furniture": { "tiers": ["base", "detail"] },
            "usage": "body_mat"
        })
    );
}

#[test]
fn a_material_key_may_not_take_the_name_of_a_key_of_the_material() {
    let stored = [
        "shader",
        "renderQueue",
        "keywords",
        "textures",
        "floats",
        "ints",
        "colors",
    ];
    for clash in stored {
        let config = ModelConfig {
            material_keys: Some(&MaterialUsage { clash: Some(clash) }),
            ..base_config()
        };
        let file = part();
        let prefab = Prefab::read(id(1), &file).expect("a prefab");
        let error = model_file(&prefab, &config, &file).expect_err("a key of the form is taken");
        assert_eq!(error.code, "malformed");
        assert!(error.message.contains(clash), "{error}");
    }
}

/// The part with a mesh that stores no vertices and no channels, as the engine stores a mesh that
/// was emptied.
fn emptied_part() -> File {
    let mut file = part();
    let mesh = file
        .0
        .iter_mut()
        .find(|o| o.id.path_id == 5)
        .expect("the part has a mesh");
    *get_mut(&mut mesh.fields, "m_VertexData") = s(vec![
        ("m_VertexCount", u(0)),
        ("m_Channels", list(Vec::new())),
        ("m_DataSize", Value::Bytes(Vec::new())),
    ]);
    file
}

#[test]
fn a_mesh_without_vertices_fails_the_file() {
    let file = emptied_part();
    let prefab = Prefab::read(id(1), &file).expect("a prefab");
    let error = model_file(&prefab, &base_config(), &file).expect_err("an error");
    assert_eq!(error.code, "malformed");
}

#[test]
fn a_form_may_draw_nothing_for_a_mesh_without_vertices() {
    let config = ModelConfig {
        skip_empty_meshes: true,
        ..base_config()
    };
    let file = emptied_part();
    let prefab = Prefab::read(id(1), &file).expect("a prefab");
    let model = model_file(&prefab, &config, &file).expect("a model file");
    let glb = Glb::read(&model.glb);
    assert_eq!(
        glb.extras(0),
        &json!({ "active": false, "emptyMesh": true })
    );
    assert_eq!(glb.json["nodes"][0].get("mesh"), None);
    // The renderer adds nothing to the file: no mesh, no material and no image.
    assert_eq!(glb.json.get("meshes"), None);
    assert_eq!(glb.json.get("materials"), None);
    assert!(model.images.is_empty());
    // A mesh with vertices is written as without the choice.
    assert_eq!(part_glb(&config), part_glb(&base_config()));
}

fn custom_config() -> ModelConfig<'static> {
    ModelConfig {
        custom_attributes: true,
        engine_shaders: false,
        ..base_config()
    }
}

/// The part with a mesh of three vertices at `(k, k + 1, k + 2)` with the normals `normals`, then
/// one set of texture coordinates for each entry of `sets`, with that many components: component
/// `c` of set `n` at vertex `k` is `10 n + k + c / 4`. Vertex 2 has a blend shape that moves it by
/// `(1, 0, 0)` and turns its normal by `(0, 1, 0)`.
fn channel_part(normals: [[f32; 3]; 3], sets: &[u64]) -> File {
    let mut channels = vec![channel(0, 0, 3), channel(12, 0, 3)];
    channels.extend([channel(0, 0, 0), channel(0, 0, 0)]);
    let mut offset = 24;
    for &components in sets {
        channels.push(channel(offset, 0, components));
        offset += 4 * components;
    }
    channels.extend((channels.len()..14).map(|_| channel(0, 0, 0)));
    let mut bytes = Vec::new();
    for (k, normal) in (0..3u8).zip(normals) {
        let k = f32::from(k);
        let floats = [k, k + 1.0, k + 2.0].into_iter().chain(normal);
        bytes.extend(floats.flat_map(f32::to_le_bytes));
        for (n, &components) in (0..u8::MAX).zip(sets) {
            for c in 0..components {
                let value = 10.0 * f32::from(n) + k + c as f32 / 4.0;
                bytes.extend(value.to_le_bytes());
            }
        }
    }
    let mut file = part();
    let mesh = file
        .0
        .iter_mut()
        .find(|o| o.id.path_id == 5)
        .expect("the part has a mesh");
    *get_mut(&mut mesh.fields, "m_VertexData") = s(vec![
        ("m_VertexCount", u(3)),
        ("m_Channels", list(channels)),
        ("m_DataSize", Value::Bytes(bytes)),
    ]);
    *get_mut(&mut mesh.fields, "m_Shapes") = s(vec![
        (
            "vertices",
            list(vec![s(vec![
                ("vertex", xyz(1.0, 0.0, 0.0)),
                ("normal", xyz(0.0, 1.0, 0.0)),
                ("tangent", xyz(0.0, 0.0, 0.0)),
                ("index", u(2)),
            ])]),
        ),
        (
            "shapes",
            list(vec![s(vec![
                ("firstVertex", u(0)),
                ("vertexCount", u(1)),
                ("hasNormals", Value::Bool(true)),
                ("hasTangents", Value::Bool(false)),
            ])]),
        ),
        (
            "channels",
            list(vec![s(vec![
                ("name", text("open")),
                ("nameHash", u(0)),
                ("frameIndex", i(0)),
                ("frameCount", i(1)),
            ])]),
        ),
        ("fullWeights", list(vec![f(100.0)])),
    ]);
    file
}

/// The model file of `file`, or its error.
fn file_glb(file: &File, config: &ModelConfig<'_>) -> Result<Glb, ConvertError> {
    let prefab = Prefab::read(id(1), file).expect("a prefab");
    model_file(&prefab, config, file).map(|model| Glb::read(&model.glb))
}

/// The names of the attributes of the first primitive of the first mesh, and of its morph target.
fn attribute_names(glb: &Glb) -> (Vec<String>, Vec<String>) {
    let primitive = &glb.json["meshes"][0]["primitives"][0];
    let names = |value: &Json| value.as_object().unwrap().keys().cloned().collect();
    (
        names(&primitive["attributes"]),
        names(&primitive["targets"][0]),
    )
}

/// Normals of which one is half as long as a unit.
const SHORT_NORMALS: [[f32; 3]; 3] = [[0.0, 1.0, 0.0], [0.3, 0.0, 0.4], [0.0, 0.0, 1.0]];

#[test]
fn a_form_may_write_normals_that_are_not_of_unit_length_as_an_attribute_of_its_own() {
    let file = channel_part(SHORT_NORMALS, &[2]);
    let glb = file_glb(&file, &custom_config()).expect("a model file");
    let (attributes, target) = attribute_names(&glb);
    assert_eq!(attributes, ["POSITION", "TEXCOORD_0", "_NORMAL"]);
    // The normal offsets of the morph target go with the normals.
    assert_eq!(target, ["POSITION", "_NORMAL"]);
    // The normals are mirrored as any normal is.
    assert_eq!(
        glb.floats(glb.attribute(0, "_NORMAL"), 3),
        [[-0.0, 1.0, 0.0], [-0.3, 0.0, 0.4], [-0.0, 0.0, 1.0]]
    );
    // Without the choice they are `NORMAL`, with the same values.
    let plain = file_glb(&file, &base_config()).expect("a model file");
    let (attributes, target) = attribute_names(&plain);
    assert_eq!(attributes, ["NORMAL", "POSITION", "TEXCOORD_0"]);
    assert_eq!(target, ["NORMAL", "POSITION"]);
    assert_eq!(
        plain.floats(plain.attribute(0, "NORMAL"), 3),
        glb.floats(glb.attribute(0, "_NORMAL"), 3)
    );
}

#[test]
fn a_normal_within_the_tolerance_of_a_unit_is_of_unit_length() {
    let names = |normals: [[f32; 3]; 3]| {
        let glb = file_glb(&channel_part(normals, &[2]), &custom_config()).expect("a model file");
        attribute_names(&glb).0
    };
    let within = [[0.0, 1.004, 0.0], [0.0, 0.996, 0.0], [1.0, 0.0, 0.0]];
    assert_eq!(names(within), ["NORMAL", "POSITION", "TEXCOORD_0"]);
    let beyond = [[0.0, 1.006, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
    assert_eq!(names(beyond), ["POSITION", "TEXCOORD_0", "_NORMAL"]);
    let not_finite = [[0.0, f32::NAN, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
    assert_eq!(names(not_finite), ["POSITION", "TEXCOORD_0", "_NORMAL"]);
    // A mesh whose channels glTF holds is written as without the choice.
    assert_eq!(part_glb(&custom_config()), part_glb(&base_config()));
}

#[test]
fn a_form_may_write_texture_coordinates_of_other_than_two_components_as_attributes_of_its_own() {
    let file = channel_part(SHORT_NORMALS, &[2, 4, 2]);
    let glb = file_glb(&file, &custom_config()).expect("a model file");
    assert_eq!(
        attribute_names(&glb).0,
        [
            "POSITION",
            "TEXCOORD_0",
            "_NORMAL",
            "_TEXCOORD_1",
            "_TEXCOORD_2"
        ]
    );
    // Each `v` is flipped, the other components are as stored.
    assert_eq!(
        glb.floats(glb.attribute(0, "TEXCOORD_0"), 2),
        [[0.0, 0.75], [1.0, -0.25], [2.0, -1.25]]
    );
    let wide = glb.attribute(0, "_TEXCOORD_1");
    assert_eq!(glb.json["accessors"][wide]["type"], "VEC4");
    assert_eq!(
        glb.floats(wide, 4),
        [
            [10.0, -9.25, 10.5, 10.75],
            [11.0, -10.25, 11.5, 11.75],
            [12.0, -11.25, 12.5, 12.75]
        ]
    );
    // A set of two components after it is an attribute of the application too, so that the sets
    // named `TEXCOORD` have no gap.
    assert_eq!(
        glb.floats(glb.attribute(0, "_TEXCOORD_2"), 2),
        [[20.0, -19.25], [21.0, -20.25], [22.0, -21.25]]
    );
    // One component has no `v`, and three keep their third.
    let glb = file_glb(&channel_part(SHORT_NORMALS, &[1]), &custom_config()).unwrap();
    let scalar = glb.attribute(0, "_TEXCOORD_0");
    assert_eq!(glb.json["accessors"][scalar]["type"], "SCALAR");
    assert_eq!(glb.floats(scalar, 1), [[0.0], [1.0], [2.0]]);
    let glb = file_glb(&channel_part(SHORT_NORMALS, &[3]), &custom_config()).unwrap();
    assert_eq!(
        glb.floats(glb.attribute(0, "_TEXCOORD_0"), 3),
        [[0.0, 0.75, 0.5], [1.0, -0.25, 1.5], [2.0, -1.25, 2.5]]
    );
}

#[test]
fn texture_coordinates_of_other_than_two_components_fail_the_file_without_the_choice() {
    let file = channel_part(SHORT_NORMALS, &[2, 4]);
    let error = file_glb(&file, &base_config()).err().expect("an error");
    assert_eq!(error.code, "unsupported");
    // The triangles of such a mesh are read as before.
    let mesh = file.0.into_iter().find(|o| o.id.path_id == 5).unwrap();
    assert_eq!(
        triangles_of(mesh).expect_err("an error").code,
        "unsupported"
    );
}

#[test]
fn texture_coordinates_that_are_not_floats_of_up_to_four_components_fail_the_file_with_the_choice()
{
    let error = |file: &File| {
        let error = file_glb(file, &custom_config()).err().expect("an error");
        assert_eq!(error.code, "unsupported");
        error.message
    };
    // Five components.
    let message = error(&channel_part(SHORT_NORMALS, &[2, 5]));
    assert!(message.contains("format 0 and 5 components"), "{message}");
    // Half floats.
    let mut file = channel_part(SHORT_NORMALS, &[2, 4]);
    let mesh = file.0.iter_mut().find(|o| o.id.path_id == 5).unwrap();
    let Value::Array(channels) = get_mut(get_mut(&mut mesh.fields, "m_VertexData"), "m_Channels")
    else {
        panic!("the channels are not a list")
    };
    *get_mut(&mut channels[5], "format") = u(1);
    let message = error(&file);
    assert!(message.contains("format 1 and 4 components"), "{message}");
    // A set after a missing set.
    let message = error(&channel_part(SHORT_NORMALS, &[2, 0, 4]));
    assert!(message.contains("follows a missing set"), "{message}");
}

/// The structure `value` without its field `name`.
fn remove(value: &mut Value, name: &str) {
    let Value::Struct(fields) = value else {
        panic!("the value is not a structure")
    };
    fields.retain(|(field, _)| field != name);
}

/// The value of the field `name` of a structure, to replace.
fn get_mut<'v>(value: &'v mut Value, name: &str) -> &'v mut Value {
    let Value::Struct(fields) = value else {
        panic!("the value is not a structure")
    };
    fields
        .iter_mut()
        .find(|(field, _)| field == name)
        .map(|(_, value)| value)
        .unwrap_or_else(|| panic!("{name} is missing"))
}

/// A `SerializedTagMap` of the tags `tags`.
fn tag_map(tags: &[(&str, &str)]) -> Value {
    s(vec![("tags", string_map(tags))])
}

/// A render state value (`SerializedShaderFloatValue`): the property `property` it binds, or
/// `<noninit>` for a value that binds none, and the value compiled into the pass.
fn state_value(property: &str, compiled: f32) -> Value {
    s(vec![("val", f(compiled)), ("name", text(property))])
}

/// The blend state of render target 0 that binds `_ColorMask`, `_SrcBlend` and `_DstBlend`,
/// draws with its blend operators as `fixed`, and blends the alpha channel with `<noninit>`.
fn shader_blend(fixed: f32) -> Value {
    s(vec![
        ("colMask", state_value("_ColorMask", 15.0)),
        ("srcBlend", state_value("_SrcBlend", 1.0)),
        ("destBlend", state_value("_DstBlend", 10.0)),
        ("srcBlendAlpha", state_value("<noninit>", 0.0)),
        ("destBlendAlpha", state_value("<noninit>", 0.0)),
        ("blendOp", state_value("<noninit>", fixed)),
        ("blendOpAlpha", state_value("<noninit>", 0.0)),
    ])
}

/// The state of a pass named `name` with the tags `tags`: it draws with `_Cull`, `_ZTest` and
/// `_ZWrite` and the blend state of `shader_blend(0)`.
fn shader_state(name: &str, tags: &[(&str, &str)]) -> Value {
    s(vec![
        ("m_Name", text(name)),
        ("m_Tags", tag_map(tags)),
        ("culling", state_value("_Cull", 2.0)),
        ("zTest", state_value("_ZTest", 4.0)),
        ("zWrite", state_value("_ZWrite", 0.0)),
        ("rtBlend0", shader_blend(0.0)),
    ])
}

/// A pass as its subshader stores it: its state only.
fn shader_pass(state: Value) -> Value {
    s(vec![("m_State", state)])
}

/// A shader property named `name` of type `kind` whose number default is `default`, and whose
/// default texture, for a texture property, is `texture`.
fn shader_property(name: &str, kind: i64, default: f32, texture: &str) -> Value {
    s(vec![
        ("m_Name", text(name)),
        ("m_Type", i(kind)),
        ("m_DefValue[0]", f(default)),
        ("m_DefValue[1]", f(0.0)),
        ("m_DefValue[2]", f(0.0)),
        ("m_DefValue[3]", f(0.0)),
        (
            "m_DefTexture",
            s(vec![("m_DefaultName", text(texture)), ("m_TexDim", i(2))]),
        ),
    ])
}

/// The properties `Test/Material` declares: two textures with defaults, then each render state
/// property with a default of its own, distinct from the value its passes compile in.
fn shader_properties() -> Vec<Value> {
    vec![
        shader_property("_MainTex", 4, 0.0, "white"),
        shader_property("_Ramp", 4, 0.0, "grey"),
        shader_property("_Cull", 5, 0.0, ""),
        shader_property("_ZTest", 5, 8.0, ""),
        shader_property("_ZWrite", 5, 9.0, ""),
        shader_property("_ColorMask", 5, 7.0, ""),
        shader_property("_SrcBlend", 5, 5.0, ""),
        shader_property("_DstBlend", 5, 3.0, ""),
    ]
}

/// Three subshaders: one of two passes, one whose LightMode only its subshader's tags give, and
/// one without passes.
fn test_sub_shaders() -> Vec<Value> {
    vec![
        s(vec![
            (
                "m_Passes",
                list(vec![
                    shader_pass(shader_state(
                        "Main",
                        &[("LightMode", "ForwardBase"), ("Queue", "Geometry")],
                    )),
                    shader_pass(shader_state("Overlay", &[])),
                ]),
            ),
            ("m_Tags", tag_map(&[("RenderType", "Opaque")])),
            ("m_LOD", i(200)),
        ]),
        s(vec![
            (
                "m_Passes",
                list(vec![shader_pass(shader_state("Shadow", &[]))]),
            ),
            (
                "m_Tags",
                tag_map(&[("LightMode", "ShadowCaster"), ("RenderType", "Transparent")]),
            ),
            ("m_LOD", i(100)),
        ]),
        s(vec![
            ("m_Passes", list(Vec::new())),
            ("m_Tags", tag_map(&[])),
            ("m_LOD", i(0)),
        ]),
    ]
}

/// A shader object named `Test/Material` with the properties `properties` and the subshaders
/// `sub_shaders`.
fn shader_object(properties: Vec<Value>, sub_shaders: Vec<Value>) -> Object {
    object(
        1,
        48,
        s(vec![
            ("m_Name", text("Test/Material")),
            (
                "m_ParsedForm",
                s(vec![
                    ("m_PropInfo", s(vec![("m_Props", list(properties))])),
                    ("m_SubShaders", list(sub_shaders)),
                    ("m_Name", text("Test/Material")),
                    ("m_FallbackName", text("")),
                ]),
            ),
        ]),
    )
}

/// The shader `Test/Material`.
fn test_shader() -> Object {
    shader_object(shader_properties(), test_sub_shaders())
}

fn parse(shader: Object) -> Result<ParsedShader, ConvertError> {
    ParsedShader::read(id(1), &File(vec![shader]))
}

#[test]
fn a_shader_is_read_with_its_name_texture_defaults_and_subshaders() {
    let parsed = parse(test_shader()).expect("a shader");
    assert_eq!(parsed.name, "Test/Material");
    assert_eq!(
        parsed.texture_defaults_json(),
        json!({ "_MainTex": "white", "_Ramp": "grey" })
    );
    let tag = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    let opaque = [tag("RenderType", "Opaque")];
    let transparent = [
        tag("LightMode", "ShadowCaster"),
        tag("RenderType", "Transparent"),
    ];
    let forward = [tag("LightMode", "ForwardBase"), tag("Queue", "Geometry")];
    let sub_shaders: Vec<_> = parsed
        .sub_shaders
        .iter()
        .map(|sub_shader| {
            let passes: Vec<_> = sub_shader
                .passes
                .iter()
                .map(|pass| (pass.name.as_str(), pass.tags.as_slice()))
                .collect();
            (sub_shader.tags.as_slice(), passes)
        })
        .collect();
    assert_eq!(
        sub_shaders,
        [
            (
                &opaque[..],
                vec![("Main", &forward[..]), ("Overlay", &[][..])]
            ),
            (&transparent[..], vec![("Shadow", &[][..])]),
            (&[][..], Vec::new()),
        ]
    );
}

#[test]
fn a_pass_reads_the_values_its_state_binds_and_the_values_it_carries() {
    let parsed = parse(test_shader()).expect("a shader");
    let main = &parsed.sub_shaders[0].passes[0];
    assert_eq!(
        main.culling,
        StateValue::Property {
            name: "_Cull".to_owned(),
            default: Some(0.0),
            compiled: 2.0,
        }
    );
    assert_eq!(
        main.z_test,
        StateValue::Property {
            name: "_ZTest".to_owned(),
            default: Some(8.0),
            compiled: 4.0,
        }
    );
    assert_eq!(
        main.z_write,
        StateValue::Property {
            name: "_ZWrite".to_owned(),
            default: Some(9.0),
            compiled: 0.0,
        }
    );
    assert_eq!(
        main.blend.dest_blend,
        StateValue::Property {
            name: "_DstBlend".to_owned(),
            default: Some(3.0),
            compiled: 10.0,
        }
    );
    assert_eq!(main.blend.src_blend_alpha, StateValue::Fixed(0.0));
    assert_eq!(main.blend.blend_op, StateValue::Fixed(0.0));
}

#[test]
fn a_light_mode_tag_of_a_subshader_is_not_the_light_mode_of_its_passes() {
    let parsed = parse(test_shader()).expect("a shader");
    let light_modes: Vec<_> = parsed
        .passes_json()
        .iter()
        .map(|row| row["lightMode"].clone())
        .collect();
    assert_eq!(
        light_modes,
        [json!("ForwardBase"), json!(null), json!(null)]
    );
}

#[test]
fn passes_json_names_each_pass_with_its_shader_defaults_and_fixed_values() {
    let parsed = parse(test_shader()).expect("a shader");
    let rows = parsed.passes_json();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows[0],
        json!({
            "name": "Main",
            "lightMode": "ForwardBase",
            "subShaderIndex": 0,
            "passIndex": 0,
            "subShaderTags": { "RenderType": "Opaque" },
            "tags": { "LightMode": "ForwardBase", "Queue": "Geometry" },
            "renderState": {
                "culling": { "name": "_Cull", "default": 0.0, "val": 2.0 },
                "zTest": { "name": "_ZTest", "default": 8.0, "val": 4.0 },
                "zWrite": { "name": "_ZWrite", "default": 9.0, "val": 0.0 },
                "blend": {
                    "colMask": { "name": "_ColorMask", "default": 7.0, "val": 15.0 },
                    "srcBlend": { "name": "_SrcBlend", "default": 5.0, "val": 1.0 },
                    "destBlend": { "name": "_DstBlend", "default": 3.0, "val": 10.0 },
                    "srcBlendAlpha": { "name": "<noninit>", "val": 0.0 },
                    "destBlendAlpha": { "name": "<noninit>", "val": 0.0 },
                    "blendOp": { "name": "<noninit>", "val": 0.0 },
                    "blendOpAlpha": { "name": "<noninit>", "val": 0.0 }
                }
            }
        })
    );
    assert_eq!(rows[1]["subShaderIndex"], json!(0));
    assert_eq!(rows[1]["passIndex"], json!(1));
    assert_eq!(rows[1]["tags"], json!({}));
    assert_eq!(rows[2]["name"], json!("Shadow"));
    assert_eq!(rows[2]["subShaderIndex"], json!(1));
    assert_eq!(
        rows[2]["subShaderTags"],
        json!({ "LightMode": "ShadowCaster", "RenderType": "Transparent" })
    );
}

/// A shader named `Test/Material` with a single subshader through the pass `pass`.
fn shader_with_pass(pass: Value) -> Object {
    let sub_shaders = vec![s(vec![
        ("m_Passes", list(vec![pass])),
        ("m_Tags", tag_map(&[])),
        ("m_LOD", i(0)),
    ])];
    shader_object(shader_properties(), sub_shaders)
}

/// The error of reading the shader `shader`.
fn malformed(shader: Object) -> ConvertError {
    parse(shader).expect_err("the shader is malformed")
}

#[test]
fn a_state_that_binds_a_property_the_shader_does_not_declare_has_no_default() {
    let mut state = shader_state("Main", &[]);
    *get_mut(&mut state, "culling") = state_value("_CullFront", 1.0);
    let parsed = parse(shader_with_pass(shader_pass(state))).expect("a shader");
    assert_eq!(
        parsed.passes_json()[0]["renderState"]["culling"],
        json!({ "name": "_CullFront", "val": 1.0 })
    );
}

#[test]
fn a_pass_without_a_z_test_is_malformed() {
    let mut state = shader_state("Main", &[]);
    remove(&mut state, "zTest");
    assert_eq!(
        malformed(shader_with_pass(shader_pass(state))).code,
        "malformed"
    );
}

#[test]
fn a_pass_without_the_blend_state_of_render_target_0_is_malformed() {
    let mut state = shader_state("Main", &[]);
    remove(&mut state, "rtBlend0");
    assert_eq!(
        malformed(shader_with_pass(shader_pass(state))).code,
        "malformed"
    );
}

#[test]
fn an_object_that_is_not_a_shader_is_malformed() {
    let material = object(1, 21, s(vec![("m_Name", text("Test/Material"))]));
    assert_eq!(malformed(material).code, "malformed");
}

/// One submesh of the index buffer: `count` 16-bit indices from `first`, drawn from the vertex
/// `base_vertex` on.
fn submesh(first: u64, count: u64, base_vertex: u64) -> Value {
    s(vec![
        ("firstByte", u(first)),
        ("indexCount", u(count)),
        ("topology", i(0)),
        ("baseVertex", u(base_vertex)),
    ])
}

/// The three-vertex mesh of the part with its submeshes `submeshes` and its 16-bit `indices`.
fn mesh_with_submeshes(submeshes: Vec<Value>, indices: &[u16]) -> Object {
    let mut mesh = mesh(5, "collider", UVS);
    *get_mut(&mut mesh.fields, "m_SubMeshes") = list(submeshes);
    *get_mut(&mut mesh.fields, "m_IndexBuffer") =
        Value::Bytes(indices.iter().flat_map(|i| i.to_le_bytes()).collect());
    mesh
}

/// The triangles of the mesh `mesh`.
fn triangles_of(mesh: Object) -> Result<MeshTriangles, ConvertError> {
    mesh_triangles(mesh.id, &File(vec![mesh]))
}

#[test]
fn mesh_triangles_reflect_the_positions_and_reverse_the_triangles() {
    let mesh = mesh_with_submeshes(
        vec![submesh(0, 3, 0), submesh(6, 3, 0)],
        &[0, 1, 2, 2, 1, 0],
    );
    assert_eq!(
        triangles_of(mesh).expect("a collider mesh"),
        MeshTriangles {
            positions: vec![[0.0, 1.0, 2.0], [-1.0, 2.0, 3.0], [-2.0, 3.0, 4.0]],
            triangles: vec![[0, 2, 1], [2, 0, 1]],
        }
    );
}

#[test]
fn mesh_triangles_apply_the_base_vertex_of_each_submesh() {
    let mesh = mesh_with_submeshes(
        vec![submesh(0, 3, 0), submesh(6, 3, 1)],
        &[0, 2, 1, 1, 0, 0],
    );
    let triangles = triangles_of(mesh).expect("a collider mesh");
    assert_eq!(triangles.triangles, [[0, 1, 2], [2, 1, 1]]);
}

#[test]
fn a_mesh_without_triangles_is_malformed() {
    let mesh = mesh_with_submeshes(vec![submesh(0, 0, 0)], &[]);
    assert_eq!(
        triangles_of(mesh).expect_err("no triangles").code,
        "malformed"
    );
}

#[test]
fn a_triangle_index_outside_the_positions_is_malformed() {
    let mesh = mesh_with_submeshes(
        vec![submesh(0, 3, 0), submesh(6, 3, 1)],
        &[0, 1, 2, 0, 1, 2],
    );
    assert_eq!(
        triangles_of(mesh).expect_err("the second submesh starts at vertex 3"),
        ConvertError::new("malformed", "an index lies outside the vertices"),
    );
}

#[test]
fn a_position_that_is_not_finite_is_malformed() {
    let mut mesh = mesh(5, "collider", UVS);
    let vertex_data = get_mut(&mut mesh.fields, "m_VertexData");
    let Value::Bytes(bytes) = get_mut(vertex_data, "m_DataSize") else {
        panic!("vertex data holds bytes")
    };
    bytes[0..4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert_eq!(
        triangles_of(mesh).expect_err("a vertex is NaN").code,
        "malformed"
    );
}

/// A transform with the children `children`.
fn parent_transform(path_id: i64, owner: i64, position: [f32; 3], children: &[i64]) -> Object {
    let mut transform = transform(path_id, owner, position);
    *get_mut(&mut transform.fields, "m_Children") =
        list(children.iter().map(|&child| r(child)).collect());
    transform
}

/// A transform without children, below the transform `father`.
fn child_transform(path_id: i64, owner: i64, position: [f32; 3], father: i64) -> Object {
    let mut transform = transform(path_id, owner, position);
    *get_mut(&mut transform.fields, "m_Father") = r(father);
    transform
}

/// The mesh of `mesh` with each vertex bound to bone slot 0, and one bind pose that moves by
/// `(2, 0, 0)`.
fn skinned_mesh(path_id: i64) -> Object {
    let mut skinned = mesh(path_id, "skinned_mesh", UVS);
    let mut pose = Vec::new();
    for row in 0..4 {
        for column in 0..4 {
            let value = match (row, column) {
                (0, 3) => 2.0,
                (r, c) if r == c => 1.0,
                _ => 0.0,
            };
            pose.push((format!("e{row}{column}"), f(value)));
        }
    }
    *get_mut(&mut skinned.fields, "m_BindPose") = list(vec![Value::Struct(pose)]);
    *get_mut(&mut skinned.fields, "m_VertexData") = stored_vertices(UVS, true);
    skinned
}

/// Two prefabs: `ground`, which draws the part's mesh and has the child `prop` that draws it too,
/// and `rank1`, with a child `bone` and a skinned renderer bound to it.
fn site() -> File {
    File(vec![
        game_object(1, "ground", &[2, 3, 4], true),
        parent_transform(2, 1, [1.0, 0.0, 0.0], &[12]),
        mesh_renderer(3, 1, &[6]),
        mesh_filter(4, 1, 5),
        mesh(5, "ground", UVS),
        material(6, "ground_mat", &[("_MainTex", 7)]),
        texture(7, "ground_C"),
        game_object(11, "prop", &[12, 13, 14], true),
        child_transform(12, 11, [0.0, 1.0, 0.0], 2),
        mesh_renderer(13, 11, &[6]),
        mesh_filter(14, 11, 5),
        game_object(21, "rank1", &[22, 25], true),
        parent_transform(22, 21, [0.0, 0.0, 3.0], &[24]),
        game_object(23, "bone", &[24], true),
        child_transform(24, 23, [0.0, 2.0, 0.0], 22),
        object(
            25,
            137,
            s(vec![
                ("m_GameObject", r(21)),
                ("m_Enabled", u(1)),
                ("m_Materials", list(vec![r(6)])),
                ("m_Mesh", r(26)),
                ("m_Bones", list(vec![r(24)])),
                ("m_BlendShapeWeights", list(Vec::new())),
                ("m_RootBone", r(24)),
            ]),
        ),
        skinned_mesh(26),
    ])
}

fn site_glb(roots: &[i64], shown: usize) -> Result<Glb, ConvertError> {
    let file = site();
    let prefabs: Vec<Prefab> = roots
        .iter()
        .map(|&root| Prefab::read(id(root), &file).expect("a prefab"))
        .collect();
    let prefabs: Vec<&Prefab> = prefabs.iter().collect();
    let model = model_scenes(&prefabs, shown, &base_config(), &file)?;
    Ok(Glb::read(&model.glb))
}

#[test]
fn each_prefab_is_a_scene_named_after_its_root() {
    let glb = site_glb(&[1, 21], 1).expect("a model file");
    assert_eq!(
        glb.json["scenes"],
        json!([
            { "name": "ground", "nodes": [0] },
            { "name": "rank1", "nodes": [2] },
        ])
    );
    assert_eq!(glb.json["scene"], json!(1));
    let names: Vec<&str> = glb.json["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| node["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["ground", "prop", "rank1", "bone"]);
    assert_eq!(glb.json["nodes"][0]["children"], json!([1]));
    assert_eq!(glb.json["nodes"][2]["children"], json!([3]));
}

#[test]
fn scenes_share_meshes_materials_and_images() {
    let glb = site_glb(&[1, 21], 0).expect("a model file");
    assert_eq!(glb.json["nodes"][0]["mesh"], glb.json["nodes"][1]["mesh"]);
    assert_eq!(glb.json["materials"].as_array().unwrap().len(), 1);
    assert_eq!(glb.json["images"].as_array().unwrap().len(), 1);
    let skinned = glb.json["nodes"][2]["mesh"].as_u64().unwrap() as usize;
    assert_eq!(
        glb.json["meshes"][skinned]["primitives"][0]["material"],
        json!(0)
    );
}

#[test]
fn the_joints_of_a_later_scene_are_its_own_nodes() {
    let glb = site_glb(&[1, 21], 0).expect("a model file");
    assert_eq!(glb.json["nodes"][2]["skin"], json!(0));
    assert_eq!(glb.json["skins"][0]["joints"], json!([3]));
    assert_eq!(glb.json["skins"][0]["extras"]["rootBone"], json!(3));
}

#[test]
fn a_file_of_one_prefab_has_one_unnamed_scene() {
    let file = site();
    let prefab = Prefab::read(id(1), &file).expect("a prefab");
    let single = model_file(&prefab, &base_config(), &file).expect("a model file");
    let glb = Glb::read(&single.glb);
    assert_eq!(glb.json["scenes"], json!([{ "nodes": [0] }]));
    assert_eq!(glb.json["scene"], json!(0));
}

#[test]
fn the_scene_shown_first_is_one_of_the_scenes() {
    let error = site_glb(&[1, 21], 2).err().expect("an error");
    assert_eq!(error.code, "malformed");
}

#[test]
fn a_game_object_is_in_one_scene_only() {
    let error = site_glb(&[1, 11], 0).err().expect("an error");
    assert_eq!(error.code, "malformed");
}

/// A reference to object `path_id` of the engine's own resources.
fn engine(path_id: i64) -> Value {
    Value::PPtr(PPtr {
        file_id: ENGINE,
        path_id,
    })
}

/// The part, its material drawn with a shader of the engine.
fn part_of_engine_shader() -> File {
    let mut file = part();
    let material = file.0.iter_mut().find(|o| o.id == id(6)).unwrap();
    *get_mut(&mut material.fields, "m_Shader") = engine(10721);
    file
}

#[test]
fn a_form_may_write_a_material_whose_shader_is_of_the_engine() {
    let file = part_of_engine_shader();
    let prefab = Prefab::read(id(1), &file).expect("a prefab");
    let config = ModelConfig {
        engine_shaders: true,
        ..base_config()
    };
    let bytes = model_file(&prefab, &config, &file)
        .expect("a model file")
        .glb;
    let glb = Glb::read(&bytes);
    let unity = &glb.json["materials"][0]["extras"]["unity"];
    assert_eq!(unity["shader"], Json::Null);
    assert_eq!(
        unity["engineShader"],
        json!({ "file": ENGINE_FILE, "pathId": "10721" })
    );
    // The key comes right after the name of the shader.
    let written = String::from_utf8_lossy(&bytes);
    let expected = format!(
        r#""shader":null,"engineShader":{{"file":"{ENGINE_FILE}","pathId":"10721"}},"renderQueue""#
    );
    assert!(written.contains(&expected));
    // A material of a shader of a bundle has no such key.
    let glb = Glb::read(&part_glb(&config));
    assert!(
        glb.json["materials"][0]["extras"]["unity"]
            .get("engineShader")
            .is_none()
    );
}

#[test]
fn a_shader_of_the_engine_fails_the_file_without_the_choice() {
    let file = part_of_engine_shader();
    let prefab = Prefab::read(id(1), &file).expect("a prefab");
    let error = model_file(&prefab, &base_config(), &file).expect_err("a missing object");
    assert_eq!(error.code, "missing_object");
}

/// The part, with a second mesh and a second material that no renderer draws.
fn part_with_more() -> File {
    let mut file = part();
    file.0.push(mesh(11, "spark_mesh", UVS));
    file.0.push(material(12, "spark_mat", &[("_MainTex", 7)]));
    file
}

#[test]
fn a_form_may_add_meshes_and_materials_that_no_renderer_draws() {
    let file = part_with_more();
    let prefab = Prefab::read(id(1), &file).expect("a prefab");
    let unattached = Unattached {
        meshes: vec![id(11), id(5), id(11)],
        materials: vec![id(12), id(6)],
    };
    let (model, placed) =
        model_scenes_with(&[&prefab], 0, &unattached, &base_config(), &file).expect("a model file");
    let glb = Glb::read(&model.glb);
    // The meshes the renderers draw come first; a mesh drawn without materials is a mesh of its
    // own.
    assert_eq!(glb.json["nodes"][0]["mesh"], json!(0));
    assert_eq!(placed.meshes, BTreeMap::from([(id(11), 1), (id(5), 2)]));
    assert_eq!(glb.json["meshes"][1]["name"], json!("spark_mesh"));
    assert!(
        glb.json["meshes"][1]["primitives"][0]
            .get("material")
            .is_none()
    );
    assert_eq!(glb.json["meshes"][0]["primitives"][0]["material"], json!(0));
    assert_eq!(placed.materials, BTreeMap::from([(id(12), 1), (id(6), 0)]));
    assert_eq!(glb.json["materials"][1]["name"], json!("spark_mat"));
    // The texture both materials use is one image.
    assert_eq!(model.images.len(), 1);
    assert_eq!(
        glb.json["scenes"],
        json!([{ "name": "body", "nodes": [0] }])
    );
}

/// Two hierarchies: `emitter` › `spark`, whose particle system and renderer refer to the other
/// hierarchy `wall`, to a mesh and a material, to an object of the engine and to a texture; and
/// `wall`, whose collider is listed.
fn emitters() -> File {
    let mut wall = transform(22, 21, [0.0; 3]);
    let mut spark_transform = transform(4, 3, [0.0; 3]);
    *get_mut(&mut spark_transform.fields, "m_Father") = r(2);
    let mut emitter_transform = transform(2, 1, [0.0; 3]);
    *get_mut(&mut emitter_transform.fields, "m_Children") = list(vec![r(4)]);
    *get_mut(&mut wall.fields, "m_LocalPosition") = xyz(0.0, 5.0, 0.0);
    let particle_system = Object {
        class: "ParticleSystem".into(),
        ..object(
            30,
            198,
            s(vec![
                ("m_GameObject", r(3)),
                ("lengthInSec", f(5.0)),
                ("ShapeModule", s(vec![("m_Mesh", r(11))])),
                (
                    "CollisionModule",
                    s(vec![("m_Planes", list(vec![r(22), r(0)]))]),
                ),
                ("SubModule", s(vec![("subEmitter", r(23))])),
                ("TriggerModule", s(vec![("collider", r(24))])),
                ("UVModule", s(vec![("sprite", r(7))])),
            ]),
        )
    };
    let renderer = Object {
        class: "ParticleSystemRenderer".into(),
        ..object(
            31,
            199,
            s(vec![
                ("m_GameObject", r(3)),
                ("m_Enabled", u(0)),
                ("m_Materials", list(vec![r(12), r(0)])),
                ("m_Mesh", engine(10202)),
                ("m_Mesh1", r(11)),
                ("m_VertexStreams", Value::Bytes(vec![0, 1, 3, 4])),
                ("m_Large", Value::Bytes(vec![7; 5000])),
                ("m_Self", r(30)),
                ("m_Node", r(3)),
            ]),
        )
    };
    let collider = Object {
        class: "BoxCollider".into(),
        ..object(
            23,
            65,
            s(vec![("m_GameObject", r(21)), ("m_Enabled", u(1))]),
        )
    };
    let rigidbody = Object {
        class: "Rigidbody".into(),
        ..object(24, 54, s(vec![("m_GameObject", r(21))]))
    };
    File(vec![
        game_object(1, "emitter", &[2], true),
        emitter_transform,
        game_object(3, "spark", &[4, 30, 31], true),
        spark_transform,
        particle_system,
        renderer,
        game_object(21, "wall", &[22, 23, 24], true),
        wall,
        collider,
        rigidbody,
        mesh(11, "spark_mesh", UVS),
        material(12, "spark_mat", &[]),
        texture(7, "spark_C"),
    ])
}

/// The component documents of the scenes of [`emitters`], with the bytes each document holds
/// apart.
fn emitter_documents(
    objects: &dyn Fn(ObjectId) -> Option<usize>,
    written: &dyn Fn(&Object, &str, &Value) -> bool,
) -> Result<Vec<Json>, ConvertError> {
    let file = emitters();
    let prefabs: Vec<Prefab> = [1, 21]
        .iter()
        .map(|&root| Prefab::read(id(root), &file).expect("a prefab"))
        .collect();
    let prefabs: Vec<&Prefab> = prefabs.iter().collect();
    let unattached = Unattached {
        meshes: vec![id(11)],
        materials: vec![id(12)],
    };
    let (_, placed) = model_scenes_with(&prefabs, 0, &unattached, &base_config(), &file)?;
    let outside = Outside {
        scenes: &prefabs,
        placed: &placed,
        objects,
    };
    let mut bytes = |stored: &[u8]| Bytes {
        size: stored.len(),
        sha256: format!("{}", stored.len()),
        base64: (stored.len() <= 4096).then(|| "inline".to_owned()),
        member: (stored.len() > 4096).then(|| "bytes/large".to_owned()),
    };
    let listed = |c: &Object| matches!(c.class_id, 198 | 199 | 65);
    let documents = scene_component_documents(&outside, listed, written, &mut bytes, &file)?;
    Ok(documents
        .into_iter()
        .map(|document| match document {
            Some(document) => serde_json::from_slice(&document.to_bytes().unwrap()).unwrap(),
            None => Json::Null,
        })
        .collect())
}

#[test]
fn component_documents_of_version_2_name_what_lies_outside_a_scene() {
    let objects = |target: ObjectId| (target == id(7)).then_some(5);
    let documents = emitter_documents(&objects, &|_, _, _| true).expect("documents");
    let emitter = &documents[0];
    assert_eq!(emitter["format"], json!("components"));
    assert_eq!(emitter["version"], json!(2));
    let components = emitter["components"].as_array().unwrap();
    assert_eq!(components.len(), 2);
    // A particle system stores no switch: it is on.
    assert_eq!(components[0]["class"], json!("ParticleSystem"));
    assert_eq!(components[0]["node"], json!("spark"));
    assert_eq!(components[0]["enabled"], json!(true));
    assert_eq!(components[1]["enabled"], json!(false));
    let system = &components[0]["fields"];
    assert_eq!(
        system["ShapeModule"]["m_Mesh"],
        json!({ "$ref": { "mesh": 0 } })
    );
    assert_eq!(
        system["CollisionModule"]["m_Planes"],
        json!([{ "$ref": { "scene": 1, "node": "" } }, null])
    );
    assert_eq!(
        system["SubModule"]["subEmitter"],
        json!({ "$ref": { "scene": 1, "component": 0 } })
    );
    assert_eq!(
        system["TriggerModule"]["collider"],
        json!({ "$ref": { "scene": 1, "node": "", "class": "Rigidbody" } })
    );
    assert_eq!(
        system["UVModule"]["sprite"],
        json!({ "$ref": { "object": 5 } })
    );
    let renderer = &components[1]["fields"];
    assert_eq!(
        renderer["m_Materials"],
        json!([{ "$ref": { "material": 0 } }, null])
    );
    assert_eq!(
        renderer["m_Mesh"],
        json!({ "$ref": { "external": ENGINE_FILE, "id": "10202" } })
    );
    assert_eq!(renderer["m_Mesh1"], json!({ "$ref": { "mesh": 0 } }));
    assert_eq!(
        renderer["m_VertexStreams"],
        json!({ "$bytes": { "size": 4, "sha256": "4", "base64": "inline" } })
    );
    assert_eq!(
        renderer["m_Large"],
        json!({ "$bytes": { "size": 5000, "sha256": "5000", "member": "bytes/large" } })
    );
    assert_eq!(renderer["m_Self"], json!({ "$ref": { "component": 0 } }));
    assert_eq!(renderer["m_Node"], json!({ "$ref": { "node": "spark" } }));
    // The wall lists its collider alone, at the root.
    let wall = documents[1]["components"].as_array().unwrap();
    assert_eq!(wall.len(), 1);
    assert_eq!(wall[0]["class"], json!("BoxCollider"));
    assert_eq!(wall[0]["node"], json!(""));
}

#[test]
fn a_component_that_names_an_object_neither_the_file_nor_the_asset_holds_is_unsupported() {
    let error = emitter_documents(&|_| None, &|_, _, _| true).expect_err("an object outside");
    assert_eq!(error.code, "unsupported");
}

#[test]
fn a_form_may_leave_out_fields_of_a_listed_component() {
    let objects = |target: ObjectId| (target == id(7)).then_some(5);
    // The particle system without its trigger and the renderer without its streams.
    let written = |component: &Object, name: &str, _: &Value| {
        !matches!(
            (component.class_id, name),
            (198, "TriggerModule") | (199, "m_VertexStreams")
        )
    };
    let documents = emitter_documents(&objects, &written).expect("documents");
    let components = documents[0]["components"].as_array().unwrap();
    let has = |c: &Json, name: &str| c["fields"].get(name).is_some();
    assert!(!has(&components[0], "TriggerModule"));
    for name in [
        "lengthInSec",
        "ShapeModule",
        "CollisionModule",
        "SubModule",
        "UVModule",
    ] {
        assert!(has(&components[0], name), "{name}");
    }
    assert!(!has(&components[1], "m_VertexStreams"));
    assert!(has(&components[1], "m_Materials"));
    // What a left-out field names is still named by the others.
    assert_eq!(
        components[0]["fields"]["SubModule"]["subEmitter"],
        json!({ "$ref": { "scene": 1, "component": 0 } })
    );
}
