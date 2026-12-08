//! Component documents: components of a prefab, with references as node paths.

use std::collections::BTreeMap;

use sekai_format::components::{Bytes, Component, ComponentDocument, Field, Fields, Reference};

use super::file::Placed;
use super::prefab::Prefab;
use super::read::{flag, malformed, unsupported};
use crate::{Context, ConvertError, Object, ObjectId, PPtr, Value};

/// Fields that the keys of a component already say, or that name its script.
const ENGINE_FIELDS: &[&str] = &["m_GameObject", "m_Enabled", "m_Script", "m_Name"];

/// The component document of the components of `prefab` that `listed` selects, specified in
/// `docs/spec/component-documents.md`, or `None` when it selects none.
pub fn component_document(
    prefab: &Prefab,
    listed: impl Fn(&Object) -> bool,
    cx: &dyn Context,
) -> Result<Option<ComponentDocument>, ConvertError> {
    let chosen: Vec<(&str, &Object)> = prefab
        .nodes
        .iter()
        .flat_map(|node| {
            node.components
                .iter()
                .filter(|c| listed(c))
                .map(|c| (node.path.as_str(), c))
        })
        .collect();
    if chosen.is_empty() {
        return Ok(None);
    }
    let positions: BTreeMap<ObjectId, usize> = chosen
        .iter()
        .enumerate()
        .map(|(position, (_, c))| (c.id, position))
        .collect();
    let references = References {
        prefab,
        positions: &positions,
        cx,
    };
    let components = chosen
        .into_iter()
        .map(|(node, object)| {
            let Value::Struct(stored) = &object.fields else {
                return Err(malformed("the fields of a component are not a structure"));
            };
            let fields = stored
                .iter()
                .filter(|(name, _)| !ENGINE_FIELDS.contains(&name.as_str()))
                .map(|(name, value)| Ok((name.clone(), references.field(object.id, value)?)))
                .collect::<Result<_, ConvertError>>()?;
            Ok(Component {
                class: object.class.clone(),
                script: object.script.clone(),
                node: node.to_owned(),
                enabled: flag(&object.fields, "m_Enabled")?,
                fields: Fields(fields),
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(Some(ComponentDocument::new(components)))
}

/// How the references of the listed components are written.
struct References<'a> {
    prefab: &'a Prefab,
    /// The position of each listed component in the document.
    positions: &'a BTreeMap<ObjectId, usize>,
    cx: &'a dyn Context,
}

impl References<'_> {
    /// The field `value` of the component `from`.
    fn field(&self, from: ObjectId, value: &Value) -> Result<Field, ConvertError> {
        Ok(match value {
            Value::Bool(v) => Field::Bool(*v),
            Value::Int(v) => Field::Int(*v),
            Value::UInt(v) => Field::UInt(*v),
            Value::Float(v) => Field::Float(*v),
            Value::String(v) => Field::String(v.clone()),
            Value::Bytes(_) => return Err(unsupported("a component holds bytes")),
            Value::Array(items) => Field::Array(
                items
                    .iter()
                    .map(|item| self.field(from, item))
                    .collect::<Result<_, _>>()?,
            ),
            Value::Map(pairs) => Field::Map(
                pairs
                    .iter()
                    .map(|(k, v)| Ok((self.field(from, k)?, self.field(from, v)?)))
                    .collect::<Result<_, ConvertError>>()?,
            ),
            Value::Struct(fields) => Field::Struct(Fields(
                fields
                    .iter()
                    .map(|(name, v)| Ok((name.clone(), self.field(from, v)?)))
                    .collect::<Result<_, ConvertError>>()?,
            )),
            Value::PPtr(pointer) => match self.cx.resolve(from, *pointer)? {
                None => Field::Null,
                Some(target) => Field::Ref(self.reference(target)?),
            },
        })
    }

    /// What a reference to `target` names.
    fn reference(&self, target: ObjectId) -> Result<Reference, ConvertError> {
        if let Some(&position) = self.positions.get(&target) {
            return Ok(Reference::Component(position));
        }
        if let Some(node) = self.prefab.node_of(target) {
            return Ok(Reference::Node(self.prefab.nodes[node].path.clone()));
        }
        let (node, component) = self
            .prefab
            .component(target)
            .ok_or_else(|| unsupported("a component refers to an object outside the prefab"))?;
        Ok(Reference::Unlisted {
            node: self.prefab.nodes[node].path.clone(),
            class: component.class.clone(),
        })
    }
}

/// What the component documents of version 2 of the scenes of a model file name outside the scene
/// of a component.
pub struct Outside<'a> {
    /// The scenes of the model file, in order.
    pub scenes: &'a [&'a Prefab],
    /// Where the model file holds the meshes and materials the components name.
    pub placed: &'a Placed,
    /// The position of an object in the document of the asset that holds the other objects the
    /// components name, when it holds the object.
    pub objects: &'a dyn Fn(ObjectId) -> Option<usize>,
}

/// The component documents of version 2 of the scenes of a model file, specified in
/// `docs/spec/component-documents.md`: for each scene, the components of its game objects that
/// `listed` selects, or `None` when it selects none. `written` says whether a document writes a
/// stored field of a listed component, by its name and value: a form may leave out fields that
/// its page names. `bytes` writes the bytes a field holds.
pub fn scene_component_documents(
    outside: &Outside<'_>,
    listed: impl Fn(&Object) -> bool,
    written: impl Fn(&Object, &str, &Value) -> bool,
    bytes: &mut dyn FnMut(&[u8]) -> Bytes,
    cx: &dyn Context,
) -> Result<Vec<Option<ComponentDocument>>, ConvertError> {
    let chosen: Vec<Vec<(&str, &Object)>> = outside
        .scenes
        .iter()
        .map(|prefab| {
            prefab
                .nodes
                .iter()
                .flat_map(|node| {
                    node.components
                        .iter()
                        .filter(|c| listed(c))
                        .map(|c| (node.path.as_str(), c))
                })
                .collect()
        })
        .collect();
    let positions: BTreeMap<ObjectId, (usize, usize)> = chosen
        .iter()
        .enumerate()
        .flat_map(|(scene, components)| {
            components
                .iter()
                .enumerate()
                .map(move |(position, (_, c))| (c.id, (scene, position)))
        })
        .collect();
    let mut documents = Vec::with_capacity(chosen.len());
    for (scene, components) in chosen.into_iter().enumerate() {
        if components.is_empty() {
            documents.push(None);
            continue;
        }
        let mut writer = SceneReferences {
            outside,
            scene,
            positions: &positions,
            bytes: &mut *bytes,
            cx,
        };
        let components = components
            .into_iter()
            .map(|(node, object)| {
                let Value::Struct(stored) = &object.fields else {
                    return Err(malformed("the fields of a component are not a structure"));
                };
                let fields = stored
                    .iter()
                    .filter(|(name, value)| {
                        !ENGINE_FIELDS.contains(&name.as_str()) && written(object, name, value)
                    })
                    .map(|(name, value)| Ok((name.clone(), writer.field(object.id, value)?)))
                    .collect::<Result<_, ConvertError>>()?;
                // A component that is not a behaviour, such as a particle system, stores no
                // switch: it is always on.
                let enabled = match object.fields.get("m_Enabled") {
                    Some(_) => flag(&object.fields, "m_Enabled")?,
                    None => true,
                };
                Ok(Component {
                    class: object.class.clone(),
                    script: object.script.clone(),
                    node: node.to_owned(),
                    enabled,
                    fields: Fields(fields),
                })
            })
            .collect::<Result<_, ConvertError>>()?;
        documents.push(Some(ComponentDocument::version_2(components)));
    }
    Ok(documents)
}

/// The objects outside `prefab` that the stored fields of `component` refer to, in stored order
/// and each once: neither null references nor objects of the engine's own resources, and not the
/// game objects and components of `prefab`.
pub fn outside_references(
    component: &Object,
    prefab: &Prefab,
    cx: &dyn Context,
) -> Result<Vec<ObjectId>, ConvertError> {
    let Value::Struct(stored) = &component.fields else {
        return Err(malformed("the fields of a component are not a structure"));
    };
    let mut pointers = Vec::new();
    for (name, value) in stored {
        if !ENGINE_FIELDS.contains(&name.as_str()) {
            collect_pointers(value, &mut pointers);
        }
    }
    let mut outside = Vec::new();
    for pointer in pointers {
        if cx.engine_object(component.id, pointer)?.is_some() {
            continue;
        }
        let Some(target) = cx.resolve(component.id, pointer)? else {
            continue;
        };
        let inside = prefab.node_of(target).is_some() || prefab.component(target).is_some();
        if !inside && !outside.contains(&target) {
            outside.push(target);
        }
    }
    Ok(outside)
}

/// Appends every reference `value` holds to `pointers`, in stored order.
fn collect_pointers(value: &Value, pointers: &mut Vec<PPtr>) {
    match value {
        Value::PPtr(pointer) => pointers.push(*pointer),
        Value::Array(items) => items
            .iter()
            .for_each(|item| collect_pointers(item, pointers)),
        Value::Map(pairs) => pairs.iter().for_each(|(key, item)| {
            collect_pointers(key, pointers);
            collect_pointers(item, pointers);
        }),
        Value::Struct(fields) => fields
            .iter()
            .for_each(|(_, item)| collect_pointers(item, pointers)),
        _ => {}
    }
}

/// How the references of the listed components of one scene are written in version 2.
struct SceneReferences<'a, 'b> {
    outside: &'a Outside<'a>,
    /// The scene of the components.
    scene: usize,
    /// The scene of each listed component and its position in that scene's document.
    positions: &'a BTreeMap<ObjectId, (usize, usize)>,
    bytes: &'b mut dyn FnMut(&[u8]) -> Bytes,
    cx: &'a dyn Context,
}

impl SceneReferences<'_, '_> {
    /// The field `value` of the component `from`.
    fn field(&mut self, from: ObjectId, value: &Value) -> Result<Field, ConvertError> {
        Ok(match value {
            Value::Bool(v) => Field::Bool(*v),
            Value::Int(v) => Field::Int(*v),
            Value::UInt(v) => Field::UInt(*v),
            Value::Float(v) => Field::Float(*v),
            Value::String(v) => Field::String(v.clone()),
            Value::Bytes(v) => Field::Bytes((self.bytes)(v)),
            Value::Array(items) => Field::Array(
                items
                    .iter()
                    .map(|item| self.field(from, item))
                    .collect::<Result<_, _>>()?,
            ),
            Value::Map(pairs) => Field::Map(
                pairs
                    .iter()
                    .map(|(k, v)| Ok((self.field(from, k)?, self.field(from, v)?)))
                    .collect::<Result<_, ConvertError>>()?,
            ),
            Value::Struct(fields) => Field::Struct(Fields(
                fields
                    .iter()
                    .map(|(name, v)| Ok((name.clone(), self.field(from, v)?)))
                    .collect::<Result<_, ConvertError>>()?,
            )),
            Value::PPtr(pointer) => {
                if let Some(engine) = self.cx.engine_object(from, *pointer)? {
                    return Ok(Field::Ref(Reference::External {
                        file: engine.file,
                        id: engine.path_id,
                    }));
                }
                match self.cx.resolve(from, *pointer)? {
                    None => Field::Null,
                    Some(target) => Field::Ref(self.reference(target)?),
                }
            }
        })
    }

    /// What a reference to `target` names.
    fn reference(&self, target: ObjectId) -> Result<Reference, ConvertError> {
        if let Some(&(scene, component)) = self.positions.get(&target) {
            return Ok(if scene == self.scene {
                Reference::Component(component)
            } else {
                Reference::SceneComponent { scene, component }
            });
        }
        let own = self.outside.scenes[self.scene];
        let others = self.outside.scenes.iter().copied().enumerate();
        for (scene, prefab) in std::iter::once((self.scene, own)).chain(others) {
            if let Some(node) = prefab.node_of(target) {
                let node = prefab.nodes[node].path.clone();
                return Ok(if scene == self.scene {
                    Reference::Node(node)
                } else {
                    Reference::SceneNode { scene, node }
                });
            }
            if let Some((node, component)) = prefab.component(target) {
                let node = prefab.nodes[node].path.clone();
                let class = component.class.clone();
                return Ok(if scene == self.scene {
                    Reference::Unlisted { node, class }
                } else {
                    Reference::SceneUnlisted { scene, node, class }
                });
            }
        }
        if let Some(&mesh) = self.outside.placed.meshes.get(&target) {
            return Ok(Reference::Mesh(mesh));
        }
        if let Some(&material) = self.outside.placed.materials.get(&target) {
            return Ok(Reference::Material(material));
        }
        if let Some(object) = (self.outside.objects)(target) {
            return Ok(Reference::Object(object));
        }
        Err(unsupported(
            "a component refers to an object that neither the model file nor the asset holds",
        ))
    }
}
