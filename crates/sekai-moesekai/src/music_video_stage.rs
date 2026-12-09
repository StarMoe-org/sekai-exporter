//! The models of the music videos: their stages and stage decorations, camera decorations,
//! penlights and music items, each a prefab the game loads by name.
//!
//! [`MusicVideoStage`] produces the `music-video-stage` form, specified in
//! `docs/spec/music-video-stage.md`, [`MusicVideoCameraDecoration`] the
//! `music-video-camera-decoration` form, specified in `docs/spec/music-video-camera-decoration.md`,
//! [`MusicVideoPenlight`] the `music-video-penlight` form, specified in
//! `docs/spec/music-video-penlight.md`, and [`MusicVideoItem`] the `music-video-item` form,
//! specified in `docs/spec/music-video-item.md`. The four write a prefab alike and differ in the
//! scripts they list and in the choices of their model files.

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
/// The class ID of `AnimatorController`.
const ANIMATOR_CONTROLLER: i32 = 91;
/// The class ID of `SkinnedMeshRenderer`.
const SKINNED_MESH_RENDERER: i32 = 137;

/// The scripts of a stage that the music video player runs or reads.
pub(crate) const STAGE_SCRIPTS: &[&str] = &[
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
/// The script a camera decoration of a music video has, besides those of a stage.
const CAMERA_DECORATION_SCRIPT: &str = "Assembly-CSharp/Sekai.CameraDecoration";
/// The script of the penlights that the music video player runs.
const PENLIGHT_SCRIPT: &str = "Assembly-CSharp/Sekai.Live.PenlightParameter";
/// The script of the parts of a keyboard among the music items, which the game moves by the heel
/// offset of the performer.
const KEYBOARD_ADJUSTER_SCRIPT: &str = "Assembly-CSharp/Sekai.Core.KeyboardAdjuster";
/// The keys of a node that say where its renderer stands among the transparent renderers, each
/// with the field of the renderer it holds. A key is written when its value is not 0.
const SORTING_KEYS: [(&str, &str); 2] = [
    ("sortingLayer", "m_SortingLayer"),
    ("sortingOrder", "m_SortingOrder"),
];
/// The memory of converting a model and encoding its textures, which is known only once its
/// objects are read: a few dozen textures of up to 2048 × 2048 with their working copies, or a
/// mesh of a few hundred thousand vertices.
const MODEL_MEMORY: u64 = 768 << 20;

/// How a form of this module writes the prefab of its root.
struct ModelForm {
    /// The scripts its component document lists.
    scripts: &'static [&'static [&'static str]],
    /// Whether an animator that names a controller is written with the key `animatorController`.
    /// Otherwise a controller that animates nothing is passed over, and any other fails the asset
    /// as unsupported.
    controllers: bool,
    /// Whether the vertex channels that glTF's attribute of their kind cannot hold are written as
    /// attributes of the application.
    custom_attributes: bool,
}

/// The stages and their decorations.
const STAGE: ModelForm = ModelForm {
    scripts: &[STAGE_SCRIPTS],
    controllers: false,
    custom_attributes: false,
};

/// The camera decorations: the scripts of a stage and their own, and the choices that keep
/// their model files valid glTF.
const CAMERA_DECORATION: ModelForm = ModelForm {
    scripts: &[STAGE_SCRIPTS, &[CAMERA_DECORATION_SCRIPT]],
    controllers: true,
    custom_attributes: true,
};

/// The penlights, whose normals are offsets and some of whose meshes store texture coordinates
/// of four components.
const PENLIGHT: ModelForm = ModelForm {
    scripts: &[&[PENLIGHT_SCRIPT]],
    controllers: true,
    custom_attributes: true,
};

/// The music items, the instruments and props of the performers, with the choices of the other
/// forms that keep their model files valid glTF.
const MUSIC_ITEM: ModelForm = ModelForm {
    scripts: &[&[KEYBOARD_ADJUSTER_SCRIPT]],
    controllers: true,
    custom_attributes: true,
};

impl ModelForm {
    /// The asset of the prefab `root`: its model file, its component document when it has listed
    /// scripts, and its images.
    fn convert(&self, root: ObjectId, cx: &dyn Context) -> Result<Option<Asset>, ConvertError> {
        let prefab = Prefab::read(root, cx)?;
        let nodes = ModelNodes {
            prefab: &prefab,
            controllers: self.controllers,
        };
        let config = ModelConfig {
            node_keys: Some(&nodes),
            material_keys: None,
            // A decoration may hold a mesh the artists emptied, which the engine draws nothing
            // for.
            skip_empty_meshes: true,
            engine_mesh_materials: true,
            custom_attributes: self.custom_attributes,
            engine_shaders: false,
        };
        let model = model_file(&prefab, &config, cx)?;
        let components = component_document(&prefab, |c| self.is_listed(c), cx)?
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

    /// Whether the component document lists `component`.
    fn is_listed(&self, component: &Object) -> bool {
        component
            .script
            .as_deref()
            .is_some_and(|script| self.scripts.iter().any(|scripts| scripts.contains(&script)))
    }
}

fn model_cost() -> Cost {
    Cost {
        class: CostClass::Heavy,
        memory: MODEL_MEMORY,
    }
}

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

    /// Revision 1 converts the stages whose animators name a controller that animates nothing,
    /// which revision 0 refused.
    fn revision(&self) -> u32 {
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
        STAGE.convert(root, cx)
    }

    fn cost(&self, _root: ObjectId, _object: &ObjectIndex, _cx: &dyn Context) -> Cost {
        model_cost()
    }
}

/// The camera decoration of a music video: the model the game puts in front of its main camera.
#[derive(Debug, Clone, Copy, Default)]
pub struct MusicVideoCameraDecoration;

impl Converter for MusicVideoCameraDecoration {
    fn name(&self) -> &'static str {
        "music-video-camera-decoration"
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
        roots::music_video_camera_decoration(object, script, container_paths)
    }

    fn convert(&self, root: ObjectId, cx: &dyn Context) -> Result<Option<Asset>, ConvertError> {
        CAMERA_DECORATION.convert(root, cx)
    }

    fn cost(&self, _root: ObjectId, _object: &ObjectIndex, _cx: &dyn Context) -> Cost {
        model_cost()
    }
}

/// The penlights of a music video: the audience's sticks of light, as one mesh.
#[derive(Debug, Clone, Copy, Default)]
pub struct MusicVideoPenlight;

impl Converter for MusicVideoPenlight {
    fn name(&self) -> &'static str {
        "music-video-penlight"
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
        roots::music_video_penlight(object, script, container_paths)
    }

    fn convert(&self, root: ObjectId, cx: &dyn Context) -> Result<Option<Asset>, ConvertError> {
        PENLIGHT.convert(root, cx)
    }

    fn cost(&self, _root: ObjectId, _object: &ObjectIndex, _cx: &dyn Context) -> Cost {
        model_cost()
    }
}

/// A music item of the music videos: an instrument, a microphone or a prop that a performer holds,
/// which the game places below the performers and moves by their timeline.
#[derive(Debug, Clone, Copy, Default)]
pub struct MusicVideoItem;

impl Converter for MusicVideoItem {
    fn name(&self) -> &'static str {
        "music-video-item"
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
        roots::music_video_item(object, script, container_paths)
    }

    fn convert(&self, root: ObjectId, cx: &dyn Context) -> Result<Option<Asset>, ConvertError> {
        MUSIC_ITEM.convert(root, cx)
    }

    fn cost(&self, _root: ObjectId, _object: &ObjectIndex, _cx: &dyn Context) -> Cost {
        model_cost()
    }
}

/// The keys of the nodes of a model: what the player reads of a game object and its renderer
/// that a model file does not say.
struct ModelNodes<'a> {
    prefab: &'a Prefab,
    /// Whether an animator that names a controller is written with `animatorController`, rather
    /// than failing the asset unless the controller animates nothing.
    controllers: bool,
}

impl NodeKeys for ModelNodes<'_> {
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
            let controller = reference(&animator.fields, "m_Controller")?;
            if controller.path_id != 0 {
                if self.controllers {
                    keys.insert("animatorController".to_owned(), json!(true));
                } else if !animates_nothing(animator.id, controller, cx)? {
                    return Err(unsupported(
                        "an animator has a controller that animates, which the form does not carry",
                    ));
                }
            }
            keys.insert("animator".to_owned(), json!(true));
        }
        renderer_keys(node, self.prefab, cx, &mut keys)?;
        Ok(keys)
    }
}

/// Whether the controller an animator `from` names is an `AnimatorController` that holds no clip
/// and no state machine behaviour: its states play no motion and run no script, so the animator
/// moves its nodes only by the tracks of the timeline, as one without a controller does.
fn animates_nothing(
    from: ObjectId,
    controller: PPtr,
    cx: &dyn Context,
) -> Result<bool, ConvertError> {
    let Some(controller) = cx.resolve(from, controller)? else {
        return Ok(true);
    };
    let controller = cx.object(controller)?;
    if controller.class_id != ANIMATOR_CONTROLLER {
        return Ok(false);
    }
    let empty = |name: &str| -> Result<bool, ConvertError> {
        field(&controller.fields, name)?
            .as_array()
            .map(|items| items.is_empty())
            .ok_or_else(|| malformed(format!("{name} is not an array")))
    };
    Ok(empty("m_AnimationClips")? && empty("m_StateMachineBehaviours")?)
}

/// Adds the keys of the renderer of `node`, a game object of `prefab`, to `keys`: where it stands
/// among the transparent renderers, and the box it stores for its posed mesh.
pub(crate) fn renderer_keys(
    node: &Node,
    prefab: &Prefab,
    cx: &dyn Context,
    keys: &mut BTreeMap<String, Json>,
) -> Result<(), ConvertError> {
    let renderer = node
        .components()
        .iter()
        .find(|c| matches!(c.class_id, MESH_RENDERER | SKINNED_MESH_RENDERER));
    if let Some(renderer) = renderer {
        for (key, stored) in SORTING_KEYS {
            let value = integer(&renderer.fields, stored)?;
            if value != 0 {
                keys.insert(key.to_owned(), json!(value));
            }
        }
        if let Some(bounds) = stored_bounds(renderer, node, prefab, cx)? {
            keys.insert("bounds".to_owned(), bounds);
        }
    }
    Ok(())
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

pub(crate) fn malformed(message: impl Into<String>) -> ConvertError {
    ConvertError::new("malformed", message)
}

pub(crate) fn unsupported(message: impl Into<String>) -> ConvertError {
    ConvertError::new("unsupported", message)
}

pub(crate) fn reference(value: &Value, name: &str) -> Result<PPtr, ConvertError> {
    field(value, name)?
        .as_pptr()
        .ok_or_else(|| malformed(format!("{name} is not a reference")))
}

pub(crate) fn field<'a>(value: &'a Value, name: &str) -> Result<&'a Value, ConvertError> {
    value
        .get(name)
        .ok_or_else(|| malformed(format!("{name} is missing")))
}

/// A boolean stored as `bool` or as a byte.
pub(crate) fn flag(value: &Value, name: &str) -> Result<bool, ConvertError> {
    let stored = field(value, name)?;
    stored
        .as_bool()
        .or_else(|| stored.as_u64().map(|v| v != 0))
        .ok_or_else(|| malformed(format!("{name} is not a boolean")))
}

pub(crate) fn integer(value: &Value, name: &str) -> Result<i64, ConvertError> {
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

pub(crate) fn file(role: &str, extension: &str, bytes: Vec<u8>) -> Member {
    Member {
        role: role.into(),
        content: Content::File {
            extension: extension.into(),
            bytes,
        },
    }
}
