//! Per-face local transform overrides of a head accessory (`head_optional`).
//!
//! [`CostumeOptionalTransform`] produces the `costume-optional-transform` form, specified in
//! `docs/spec/costume.md`.

use std::collections::{BTreeMap, HashSet};

use sekai_convert::{
    Asset, Content, Context, ConvertError, Converter, Member, Object, ObjectId, ObjectIndex, PPtr,
    Value,
};
use sekai_format::costume::{
    AccessoryTransform, AccessoryTransformController, OPTIONAL_TRANSFORM_FORMAT,
    OptionalTransformDocument, VERSION,
};

use crate::roots;

const GAME_OBJECT: i32 = 1;
const TRANSFORM: i32 = 4;
const MONO_BEHAVIOUR: i32 = 114;
const RECT_TRANSFORM: i32 = 224;

/// The controller script attached to a `head_optional` prefab node.
const ACCESSORY_TRANSFORM_CONTROLLER: &str =
    "Assembly-CSharp/Sekai.Core.CharacterAccessoryTransformController";

/// The per-face local transform overrides of a head accessory (`head_optional`).
#[derive(Debug, Clone, Copy, Default)]
pub struct CostumeOptionalTransform;

impl Converter for CostumeOptionalTransform {
    fn name(&self) -> &'static str {
        OPTIONAL_TRANSFORM_FORMAT
    }

    fn version(&self) -> u32 {
        VERSION
    }

    fn is_root(
        &self,
        object: &ObjectIndex,
        script: Option<&str>,
        container_paths: &[String],
    ) -> bool {
        roots::costume_optional_transform(object, script, container_paths)
    }

    fn convert(&self, root: ObjectId, cx: &dyn Context) -> Result<Option<Asset>, ConvertError> {
        let controllers = collect_controllers(root, cx)?;
        if controllers.is_empty() {
            return Ok(None);
        }
        let document = OptionalTransformDocument {
            format: OPTIONAL_TRANSFORM_FORMAT.to_owned(),
            version: VERSION,
            controllers,
        };
        let bytes = document.to_bytes().map_err(|e| {
            ConvertError::new(
                "malformed",
                format!("the optional transform document cannot be written: {e}"),
            )
        })?;
        Ok(Some(Asset {
            members: vec![Member {
                role: OPTIONAL_TRANSFORM_FORMAT.into(),
                content: Content::File {
                    extension: "json".into(),
                    bytes,
                },
            }],
        }))
    }
}

/// Walks the prefab starting at `root` depth first and reads every
/// `CharacterAccessoryTransformController` whose transform table is non-empty.
fn collect_controllers(
    root: ObjectId,
    cx: &dyn Context,
) -> Result<Vec<AccessoryTransformController>, ConvertError> {
    let mut controllers = Vec::new();
    let mut visited = HashSet::new();
    let mut stack = vec![(root, String::new(), true)];
    while let Some((id, parent_path, is_root)) = stack.pop() {
        if !visited.insert(id) {
            continue;
        }
        let object = cx.object(id)?;
        if object.class_id != GAME_OBJECT {
            continue;
        }
        let path = if is_root {
            String::new()
        } else {
            let name = optional_string(&object.fields, "m_Name")?;
            if parent_path.is_empty() {
                name.to_owned()
            } else {
                format!("{parent_path}/{name}")
            }
        };
        let mut children = Vec::new();
        for (i, entry) in list(&object.fields, "m_Component")?.iter().enumerate() {
            let Some(reference) = entry_reference(entry, &format!("m_Component[{i}]"))? else {
                continue;
            };
            let Some(target) = cx.resolve(id, reference)? else {
                continue;
            };
            let component = cx.object(target)?;
            match component.class_id {
                TRANSFORM | RECT_TRANSFORM => {
                    transform_children(&component, cx, &mut children)?;
                }
                MONO_BEHAVIOUR
                    if component.script.as_deref() == Some(ACCESSORY_TRANSFORM_CONTROLLER) =>
                {
                    if let Some(controller) = read_controller(&component, &path, cx)? {
                        controllers.push(controller);
                    }
                }
                _ => {}
            }
        }
        for child in children.into_iter().rev() {
            stack.push((child, path.clone(), false));
        }
    }
    Ok(controllers)
}

/// Reads one `CharacterAccessoryTransformController` and its referenced
/// `CharacterAccessoryTransformData`, returning `None` when no data or no entries are present.
fn read_controller(
    component: &Object,
    node: &str,
    cx: &dyn Context,
) -> Result<Option<AccessoryTransformController>, ConvertError> {
    let Some(reference) =
        optional_reference(&component.fields, "_characterAccessoryTransformData")?
    else {
        return Ok(None);
    };
    let Some(data_id) = cx.resolve(component.id, reference)? else {
        return Ok(None);
    };
    let data = cx.object(data_id)?;
    let Some(dict) = data.fields.get("_faceIdAccessoryTransformDict") else {
        return Ok(None);
    };
    let transforms = read_transform_dict(dict)?;
    if transforms.is_empty() {
        return Ok(None);
    }
    Ok(Some(AccessoryTransformController {
        node: node.to_owned(),
        enabled: enabled(&component.fields)?,
        transforms,
    }))
}

/// Reads `_faceIdAccessoryTransformDict`, accepting Unity's `SerializedDictionary`
/// (`{ m_Keys, m_Values }`) as well as a TypeTree `Map` of `(string, AccessoryTransform)` pairs.
fn read_transform_dict(
    value: &Value,
) -> Result<BTreeMap<String, AccessoryTransform>, ConvertError> {
    let mut transforms = BTreeMap::new();
    match value {
        Value::Struct(_) => {
            let keys = array_or_wrapped(value, "m_Keys")?;
            let values = array_or_wrapped(value, "m_Values")?;
            if keys.len() != values.len() {
                return Err(ConvertError::new(
                    "malformed",
                    format!(
                        "_faceIdAccessoryTransformDict has {} keys and {} values",
                        keys.len(),
                        values.len()
                    ),
                ));
            }
            for (i, (key, entry)) in keys.iter().zip(values.iter()).enumerate() {
                let face_id = key.as_str().ok_or_else(|| {
                    malformed(&format!("_faceIdAccessoryTransformDict.m_Keys[{i}]"))
                })?;
                let transform = read_accessory_transform(
                    entry,
                    &format!("_faceIdAccessoryTransformDict.m_Values[{i}]"),
                )?;
                transforms.insert(face_id.to_owned(), transform);
            }
        }
        Value::Map(pairs) => {
            for (i, (key, entry)) in pairs.iter().enumerate() {
                let face_id = key
                    .as_str()
                    .ok_or_else(|| malformed(&format!("_faceIdAccessoryTransformDict[{i}].key")))?;
                let transform = read_accessory_transform(
                    entry,
                    &format!("_faceIdAccessoryTransformDict[{i}].value"),
                )?;
                transforms.insert(face_id.to_owned(), transform);
            }
        }
        _ => return Err(malformed("_faceIdAccessoryTransformDict")),
    }
    Ok(transforms)
}

/// Reads a `List<T>` field of a `SerializedDictionary`, accepting either a direct `Value::Array`
/// or a single-field wrapper `{ Array: [...] }`, and treating an absent field as empty.
fn array_or_wrapped<'v>(fields: &'v Value, name: &str) -> Result<&'v [Value], ConvertError> {
    match fields.get(name) {
        None => Ok(&[]),
        Some(Value::Array(items)) => Ok(items),
        Some(Value::Struct(_)) => match fields.get(name).and_then(|v| v.get("Array")) {
            Some(Value::Array(items)) => Ok(items),
            _ => Err(malformed(name)),
        },
        Some(_) => Err(malformed(name)),
    }
}

/// Reads one `Sekai.Core.AccessoryTransform` (`pos`, `rot`, `scale`).
fn read_accessory_transform(value: &Value, path: &str) -> Result<AccessoryTransform, ConvertError> {
    let Value::Struct(_) = value else {
        return Err(malformed(path));
    };
    Ok(AccessoryTransform {
        pos: read_vec3(value, "pos", path)?,
        rot: read_vec3(value, "rot", path)?,
        scale: read_vec3(value, "scale", path)?,
    })
}

/// Reads a finite `Vector3` field `name` of `struct_value`.
fn read_vec3(struct_value: &Value, name: &str, path: &str) -> Result<[f32; 3], ConvertError> {
    let field_path = format!("{path}.{name}");
    let vec = struct_value
        .get(name)
        .ok_or_else(|| ConvertError::new("malformed", format!("{field_path} is absent")))?;
    let x = read_f32(vec, "x", &field_path)?;
    let y = read_f32(vec, "y", &field_path)?;
    let z = read_f32(vec, "z", &field_path)?;
    Ok([x, y, z])
}

fn read_f32(vec: &Value, axis: &str, path: &str) -> Result<f32, ConvertError> {
    let full = format!("{path}.{axis}");
    let value = vec
        .get(axis)
        .ok_or_else(|| ConvertError::new("malformed", format!("{full} is absent")))?;
    let number = match *value {
        Value::Float(v) => v as f32,
        Value::Int(v) => v as f32,
        Value::UInt(v) => v as f32,
        _ => return Err(malformed(&full)),
    };
    if !number.is_finite() {
        return Err(ConvertError::new(
            "malformed",
            format!("{full} is not a finite number"),
        ));
    }
    Ok(number)
}

/// Appends the child `GameObject` IDs of `transform` in sibling order.
fn transform_children(
    transform: &Object,
    cx: &dyn Context,
    children: &mut Vec<ObjectId>,
) -> Result<(), ConvertError> {
    for (i, item) in list(&transform.fields, "m_Children")?.iter().enumerate() {
        let Some(reference) = entry_reference(item, &format!("m_Children[{i}]"))? else {
            continue;
        };
        let Some(target) = cx.resolve(transform.id, reference)? else {
            continue;
        };
        let child = cx.object(target)?;
        let Some(game_object) = optional_reference(&child.fields, "m_GameObject")? else {
            continue;
        };
        let Some(game_object) = cx.resolve(child.id, game_object)? else {
            continue;
        };
        children.push(game_object);
    }
    Ok(())
}

/// Whether `m_Enabled` is nonzero, defaulting to `true` when absent.
fn enabled(fields: &Value) -> Result<bool, ConvertError> {
    match fields.get("m_Enabled") {
        None => Ok(true),
        Some(Value::Bool(v)) => Ok(*v),
        Some(Value::Int(v)) => Ok(*v != 0),
        Some(Value::UInt(v)) => Ok(*v != 0),
        Some(_) => Err(malformed("m_Enabled")),
    }
}

fn entry_reference(value: &Value, path: &str) -> Result<Option<PPtr>, ConvertError> {
    match value {
        Value::PPtr(reference) if reference.path_id == 0 => Ok(None),
        Value::PPtr(reference) => Ok(Some(*reference)),
        Value::Struct(_) => optional_reference(value, "component"),
        _ => Err(malformed(path)),
    }
}

fn optional_reference(fields: &Value, name: &str) -> Result<Option<PPtr>, ConvertError> {
    match fields.get(name) {
        None => Ok(None),
        Some(Value::PPtr(reference)) if reference.path_id == 0 => Ok(None),
        Some(Value::PPtr(reference)) => Ok(Some(*reference)),
        Some(_) => Err(malformed(name)),
    }
}

fn list<'v>(fields: &'v Value, name: &str) -> Result<&'v [Value], ConvertError> {
    match fields.get(name) {
        None => Ok(&[]),
        Some(Value::Array(items)) => Ok(items),
        Some(_) => Err(malformed(name)),
    }
}

fn optional_string<'v>(fields: &'v Value, name: &str) -> Result<&'v str, ConvertError> {
    match fields.get(name) {
        None => Ok(""),
        Some(Value::String(s)) => Ok(s),
        Some(_) => Err(malformed(name)),
    }
}

fn malformed(name: &str) -> ConvertError {
    ConvertError::new("malformed", format!("{name} is not of the expected type"))
}
