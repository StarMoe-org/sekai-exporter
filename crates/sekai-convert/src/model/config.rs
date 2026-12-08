//! The choices a form makes when it writes a model file.

use std::collections::BTreeMap;

use serde_json::Value as Json;

use crate::{Context, ConvertError, ObjectId};

/// The choices a form makes in [`model_file`](super::model_file).
#[derive(Clone, Copy)]
pub struct ModelConfig<'a> {
    /// The keys the form adds to the extras of each node, when it adds any.
    pub node_keys: Option<&'a dyn NodeKeys>,
    /// The keys the form adds to the extras of each material, when it adds any.
    pub material_keys: Option<&'a dyn MaterialKeys>,
    /// Whether a renderer whose mesh stores no vertices draws no mesh in the file, as the engine
    /// draws nothing for it. Without it such a mesh fails the file.
    pub skip_empty_meshes: bool,
    /// Whether a renderer that draws a mesh of the engine's own resources names its materials,
    /// which then join the file though no mesh of the file is drawn with them. Without it the
    /// node says which mesh of the engine it draws and nothing of its materials.
    pub engine_mesh_materials: bool,
    /// Whether the vertex channels that glTF's attribute of their kind cannot hold are written
    /// as attributes of the application: the normals of a mesh of which one is not of unit
    /// length as `_NORMAL`, and the texture coordinates from the first set that does not have
    /// two components on as `_TEXCOORD_<n>`. Without it such normals are written as `NORMAL`,
    /// and such texture coordinates fail the file.
    pub custom_attributes: bool,
    /// Whether a material whose shader is an object of the engine's own resources, which no
    /// bundle holds, is written with that shader's file and path ID in `engineShader` and no
    /// shader name. Without it such a shader fails the file as a missing object.
    pub engine_shaders: bool,
}

/// The keys a form adds to the extras of each node, such as the identity of its source object.
pub trait NodeKeys: Sync {
    /// The keys of the node that writes the game object `object`.
    fn keys(
        &self,
        object: ObjectId,
        cx: &dyn Context,
    ) -> Result<BTreeMap<String, Json>, ConvertError>;
}

/// The keys a form adds to the extras of each material, beside the keys that say what the
/// material stores.
pub trait MaterialKeys: Sync {
    /// The keys of the material `material`.
    fn keys(
        &self,
        material: ObjectId,
        cx: &dyn Context,
    ) -> Result<BTreeMap<String, Json>, ConvertError>;
}
