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
