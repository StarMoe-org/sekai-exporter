//! The stages of the music videos.
//!
//! [`MusicVideoStage`] produces the `music-video-stage` form, specified in `docs/spec/music-video-stage.md`.

use std::collections::BTreeMap;

use sekai_convert::model::{ModelConfig, Node, NodeKeys, Prefab, component_document, model_file};
use sekai_convert::{
    Asset, Content, Context, ConvertError, Converter, Cost, CostClass, Member, Object, ObjectId,
    ObjectIndex, PPtr, Value,
};
use serde_json::{Value as Json, json};

use crate::roots;

/// The class ID of `MeshRenderer`.
const MESH_RENDERER: i32 = 23;
/// The class ID of `Animator`.
const ANIMATOR: i32 = 95;
/// The class ID of `SkinnedMeshRenderer`.
const SKINNED_MESH_RENDERER: i32 = 137;

/// The scripts of a stage that the music video player runs or reads.
const STAGE_SCRIPTS: &[&str] = &[
    "Assembly-CSharp/Sekai.Core.ShaderProperty",
    "Assembly-CSharp/Sekai.Core.ShaderPropertyGroup",
    "Assembly-CSharp/Sekai.Core.ShaderPropertyControlGroup",
    "Assembly-CSharp/Sekai.Core.LookAtAxis",
    "Assembly-CSharp/Sekai.Core.LiveMonitor",
    "Assembly-CSharp/Sekai.Core.CharacterAdjuster",
    "Assembly-CSharp/Sekai.Core.Live.CopyTransform",
    "Assembly-CSharp/Sekai.Core.Live.StageObjDrawCameraSelectController",
    "Assembly-CSharp/Sekai.Rendering.PlanarReflection",
    "Assembly-CSharp/Sekai.Rendering.WaterSurfaceController",
];
/// The keys of a node that say where its renderer stands among the transparent renderers, each
/// with the field of the renderer it holds. A key is written when its value is not 0.
const SORTING_KEYS: [(&str, &str); 2] = [
    ("sortingLayer", "m_SortingLayer"),
    ("sortingOrder", "m_SortingOrder"),
];
/// The memory of converting a stage and encoding its textures, which is known only once its
/// objects are read: a few dozen textures of up to 2048 × 2048 with their working copies.
const STAGE_MEMORY: u64 = 768 << 20;

/// A stage of the music videos, or a decoration of one.
#[derive(Debug, Clone, Copy, Default)]
pub struct MusicVideoStage;

impl Converter for MusicVideoStage {
    fn name(&self) -> &'static str {
        "music-video-stage"
    }

    fn version(&self) -> u32 {
        1
    }

    fn encoders(&self) -> sekai_convert::Encoders {
        sekai_convert::Encoders::IMAGE
    }

    fn is_root(
        &self,
        object: &ObjectIndex,
        script: Option<&str>,
        container_paths: &[String],
    ) -> bool {
        roots::music_video_stage(object, script, container_paths)
    }

    fn convert(&self, root: ObjectId, cx: &dyn Context) -> Result<Option<Asset>, ConvertError> {
        let prefab = Prefab::read(root, cx)?;
        let nodes = StageNodes { prefab: &prefab };
        let config = ModelConfig {
            node_keys: Some(&nodes),
            material_keys: None,
            // A decoration may hold a mesh the artists emptied, which the engine draws nothing
            // for.
            skip_empty_meshes: true,
            engine_mesh_materials: true,
            custom_attributes: false,
        };
        let model = model_file(&prefab, &config, cx)?;
        let components = component_document(&prefab, is_listed, cx)?
            .map(|document| {
                document
                    .to_bytes()
                    .map_err(|e| malformed(format!("the components cannot be written: {e}")))
            })
            .transpose()?;
        let mut members = vec![file("model", "glb", model.glb)];
        members.extend(components.map(|bytes| file("components", "json", bytes)));
        members.extend(model.images);
        Ok(Some(Asset { members }))
    }

    fn cost(&self, _root: ObjectId, _object: &ObjectIndex, _cx: &dyn Context) -> Cost {
        Cost {
            class: CostClass::Heavy,
            memory: STAGE_MEMORY,
        }
    }
}

/// Whether the component document of a stage lists `component`.
fn is_listed(component: &Object) -> bool {
    component
        .script
        .as_deref()
        .is_some_and(|script| STAGE_SCRIPTS.contains(&script))
}

/// The keys of the nodes of a stage: what the player reads of a game object and its renderer
/// that a model file does not say.
struct StageNodes<'a> {
    prefab: &'a Prefab,
}

impl NodeKeys for StageNodes<'_> {
    fn keys(
        &self,
        object: ObjectId,
        cx: &dyn Context,
    ) -> Result<BTreeMap<String, Json>, ConvertError> {
        let node = self
            .prefab
            .node(object)
            .ok_or_else(|| malformed("a node is not a game object of the prefab"))?;
        let mut keys = BTreeMap::new();
        let components = node.components();
        if let Some(animator) = components.iter().find(|c| c.class_id == ANIMATOR) {
            if reference(&animator.fields, "m_Controller")?.path_id != 0 {
                return Err(unsupported(
                    "an animator has a controller, which the form does not carry",
                ));
            }
            keys.insert("animator".to_owned(), json!(true));
        }
        let renderer = components
            .iter()
            .find(|c| matches!(c.class_id, MESH_RENDERER | SKINNED_MESH_RENDERER));
        if let Some(renderer) = renderer {
            for (key, stored) in SORTING_KEYS {
                let value = integer(&renderer.fields, stored)?;
                if value != 0 {
                    keys.insert(key.to_owned(), json!(value));
                }
            }
            if let Some(bounds) = stored_bounds(renderer, node, self.prefab, cx)? {
                keys.insert("bounds".to_owned(), bounds);
            }
        }
        Ok(keys)
    }
}

/// The box a skinned renderer of `node` stores for its posed mesh, in the frame of the model
/// file, or `None` when `renderer` is not a skinned renderer with a mesh, or when the engine
/// does not use the stored box because it measures the posed mesh at every frame
/// (`m_UpdateWhenOffscreen`).
///
/// The box is in the frame of the renderer's root bone, or of `node` without one. The model
/// file names that bone only for the skin of a renderer with bones, so a root bone it cannot
/// name is unsupported.
fn stored_bounds(
    renderer: &Object,
    node: &Node,
    prefab: &Prefab,
    cx: &dyn Context,
) -> Result<Option<Json>, ConvertError> {
    let fields = &renderer.fields;
    if renderer.class_id != SKINNED_MESH_RENDERER
        || reference(fields, "m_Mesh")?.path_id == 0
        || flag(fields, "m_UpdateWhenOffscreen")?
    {
        return Ok(None);
    }
    if let Some(root) = cx.resolve(renderer.id, reference(fields, "m_RootBone")?)? {
        let root = prefab.node(root).ok_or_else(|| {
            unsupported("the root bone of a skinned renderer is not a game object of the prefab")
        })?;
        let bones = field(fields, "m_Bones")?
            .as_array()
            .ok_or_else(|| malformed("m_Bones is not an array"))?;
        if bones.is_empty() && !std::ptr::eq(root, node) {
            return Err(unsupported(
                "a skinned renderer without bones has a root bone other than its game object",
            ));
        }
    }
    let bounds = field(fields, "m_AABB")?;
    let [x, y, z] = vector(bounds, "m_Center")?;
    let extent = vector(bounds, "m_Extent")?;
    Ok(Some(json!({ "center": [-x, y, z], "extent": extent })))
}

fn malformed(message: impl Into<String>) -> ConvertError {
    ConvertError::new("malformed", message)
}

fn unsupported(message: impl Into<String>) -> ConvertError {
    ConvertError::new("unsupported", message)
}

fn reference(value: &Value, name: &str) -> Result<PPtr, ConvertError> {
    field(value, name)?
        .as_pptr()
        .ok_or_else(|| malformed(format!("{name} is not a reference")))
}

fn field<'a>(value: &'a Value, name: &str) -> Result<&'a Value, ConvertError> {
    value
        .get(name)
        .ok_or_else(|| malformed(format!("{name} is missing")))
}

/// A boolean stored as `bool` or as a byte.
fn flag(value: &Value, name: &str) -> Result<bool, ConvertError> {
    let stored = field(value, name)?;
    stored
        .as_bool()
        .or_else(|| stored.as_u64().map(|v| v != 0))
        .ok_or_else(|| malformed(format!("{name} is not a boolean")))
}

fn integer(value: &Value, name: &str) -> Result<i64, ConvertError> {
    field(value, name)?
        .as_i64()
        .ok_or_else(|| malformed(format!("{name} is not an integer")))
}

/// A stored vector of three finite 32-bit floats.
fn vector(value: &Value, name: &str) -> Result<[f32; 3], ConvertError> {
    let stored = field(value, name)?;
    let mut out = [0.0; 3];
    for (slot, component) in out.iter_mut().zip(["x", "y", "z"]) {
        *slot = field(stored, component)?
            .as_f64()
            .map(|v| v as f32)
            .filter(|v| v.is_finite())
            .ok_or_else(|| malformed(format!("{name} is not a finite vector")))?;
    }
    Ok(out)
}

fn file(role: &str, extension: &str, bytes: Vec<u8>) -> Member {
    Member {
        role: role.into(),
        content: Content::File {
            extension: extension.into(),
            bytes,
        },
    }
}
