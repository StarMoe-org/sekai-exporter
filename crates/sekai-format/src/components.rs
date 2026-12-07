//! Component documents, specified in `docs/spec/component-documents.md`.

use serde::{Serialize, Serializer};

use crate::number::serialize_stored;

/// The value of the `format` key.
pub const FORMAT: &str = "components";
/// The version of a document whose references stay inside its prefab.
pub const VERSION: u32 = 1;
/// The version of a document whose references may also name other scenes of the model file, its
/// meshes and materials, objects of the engine's own resources and objects of another document of
/// the asset, and whose fields may hold bytes.
pub const VERSION_2: u32 = 2;

/// Components of a prefab with their stored fields, referring to the prefab's nodes by path.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComponentDocument {
    /// Always [`FORMAT`].
    pub format: &'static str,
    /// Always [`VERSION`].
    pub version: u32,
    /// The components.
    pub components: Vec<Component>,
}

impl ComponentDocument {
    /// The document of `components`.
    pub fn new(components: Vec<Component>) -> Self {
        Self {
            format: FORMAT,
            version: VERSION,
            components,
        }
    }

    /// The document of `components` in version 2, whose references may name objects outside
    /// the prefab and whose fields may hold bytes.
    pub fn version_2(components: Vec<Component>) -> Self {
        Self {
            format: FORMAT,
            version: VERSION_2,
            components,
        }
    }

    /// The bytes of the document.
    pub fn to_bytes(&self) -> serde_json::Result<Vec<u8>> {
        serde_json::to_vec(self)
    }
}

/// One component.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Component {
    /// The class name.
    pub class: String,
    /// For a script component, `"<assembly>/<namespace>.<class>"`.
    pub script: Option<String>,
    /// The path of its game object.
    pub node: String,
    /// Whether it is enabled.
    pub enabled: bool,
    /// Its stored fields.
    pub fields: Fields,
}

/// The fields of a structure, in stored order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fields(pub Vec<(String, Field)>);

impl Serialize for Fields {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(name, value)| (name, value)))
    }
}

/// A stored value.
#[derive(Debug, Clone, PartialEq)]
pub enum Field {
    /// A null reference.
    Null,
    /// A boolean.
    Bool(bool),
    /// A signed integer.
    Int(i64),
    /// An unsigned integer.
    UInt(u64),
    /// A `float` or `double`.
    Float(f64),
    /// A string.
    String(String),
    /// An array.
    Array(Vec<Field>),
    /// A map, as its pairs in stored order.
    Map(Vec<(Field, Field)>),
    /// A structure.
    Struct(Fields),
    /// A reference to an object of the prefab.
    Ref(Reference),
    /// Bytes (version 2).
    Bytes(Bytes),
}

/// Bytes a field holds: inline when short, else named by the member that holds them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bytes {
    /// The number of bytes.
    pub size: usize,
    /// Their SHA-256, in lower-case hexadecimal.
    pub sha256: String,
    /// The bytes in Base64, when they are written inline.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base64: Option<String>,
    /// The role of the member that holds them, when they are not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub member: Option<String>,
}

/// What a reference names.
#[derive(Debug, Clone, PartialEq)]
pub enum Reference {
    /// A game object, or its transform, by path.
    Node(String),
    /// A component of the document, by index.
    Component(usize),
    /// A component the document does not list, by the path of its game object and its class.
    Unlisted {
        /// The path of its game object.
        node: String,
        /// Its class name.
        class: String,
    },
    /// Version 2: a game object, or its transform, of another scene of the model file, by the
    /// scene's index and the path below its root.
    SceneNode {
        /// The index of the scene.
        scene: usize,
        /// The path of the game object.
        node: String,
    },
    /// Version 2: a listed component of the document of another scene, by the scene's index and
    /// the component's index in that document.
    SceneComponent {
        /// The index of the scene.
        scene: usize,
        /// The index of the component.
        component: usize,
    },
    /// Version 2: a component of another scene that its document does not list.
    SceneUnlisted {
        /// The index of the scene.
        scene: usize,
        /// The path of its game object.
        node: String,
        /// Its class name.
        class: String,
    },
    /// Version 2: a mesh of the model file, by its index among the file's meshes.
    Mesh(usize),
    /// Version 2: a material of the model file, by its index among the file's materials.
    Material(usize),
    /// Version 2: an object of the engine's own resources, by its file and path ID.
    External {
        /// The file, such as `Library/unity default resources`.
        file: String,
        /// The path ID.
        id: i64,
    },
    /// Version 2: an object of the document of the asset that the form names, by its position.
    Object(usize),
}

impl Serialize for Field {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => serializer.serialize_unit(),
            Self::Bool(v) => serializer.serialize_bool(*v),
            Self::Int(v) => serializer.serialize_i64(*v),
            Self::UInt(v) => serializer.serialize_u64(*v),
            Self::Float(v) => serialize_stored(*v, serializer),
            Self::String(v) => serializer.serialize_str(v),
            Self::Array(items) => serializer.collect_seq(items),
            Self::Map(pairs) => serializer.collect_seq(pairs.iter().map(|(k, v)| [k, v])),
            Self::Struct(fields) => fields.serialize(serializer),
            Self::Ref(target) => RefJson {
                target: target.into(),
            }
            .serialize(serializer),
            Self::Bytes(bytes) => BytesJson { bytes }.serialize(serializer),
        }
    }
}

/// `{ "$ref": { … } }`.
#[derive(Serialize)]
struct RefJson<'a> {
    #[serde(rename = "$ref")]
    target: Target<'a>,
}

/// `{ "$bytes": { … } }`.
#[derive(Serialize)]
struct BytesJson<'a> {
    #[serde(rename = "$bytes")]
    bytes: &'a Bytes,
}

#[derive(Serialize, Default)]
struct Target<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    scene: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    node: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    component: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    class: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mesh: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    material: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    external: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    object: Option<usize>,
}

impl<'a> From<&'a Reference> for Target<'a> {
    fn from(reference: &'a Reference) -> Self {
        match reference {
            Reference::Node(node) => Self {
                node: Some(node),
                ..Self::default()
            },
            Reference::Component(index) => Self {
                component: Some(*index),
                ..Self::default()
            },
            Reference::Unlisted { node, class } => Self {
                node: Some(node),
                class: Some(class),
                ..Self::default()
            },
            Reference::SceneNode { scene, node } => Self {
                scene: Some(*scene),
                node: Some(node),
                ..Self::default()
            },
            Reference::SceneComponent { scene, component } => Self {
                scene: Some(*scene),
                component: Some(*component),
                ..Self::default()
            },
            Reference::SceneUnlisted { scene, node, class } => Self {
                scene: Some(*scene),
                node: Some(node),
                class: Some(class),
                ..Self::default()
            },
            Reference::Mesh(index) => Self {
                mesh: Some(*index),
                ..Self::default()
            },
            Reference::Material(index) => Self {
                material: Some(*index),
                ..Self::default()
            },
            Reference::External { file, id } => Self {
                external: Some(file),
                id: Some(id.to_string()),
                ..Self::default()
            },
            Reference::Object(index) => Self {
                object: Some(*index),
                ..Self::default()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bytes_are_pinned() {
        let fields = |items: Vec<(&str, Field)>| {
            Fields(items.into_iter().map(|(n, v)| (n.to_owned(), v)).collect())
        };
        let doc = ComponentDocument::new(vec![
            Component {
                class: "MonoBehaviour".into(),
                script: Some("A/B.SpringManager".into()),
                node: String::new(),
                enabled: true,
                fields: fields(vec![
                    (
                        "springBones",
                        Field::Array(vec![Field::Ref(Reference::Component(1))]),
                    ),
                    ("dynamicRatio", Field::Float(f64::from(0.1f32))),
                    ("bad", Field::Float(f64::NAN)),
                ]),
            },
            Component {
                class: "AimConstraint".into(),
                script: None,
                node: "Hip/Skirt".into(),
                enabled: false,
                fields: fields(vec![
                    ("m_WorldUpObject", Field::Null),
                    (
                        "m_Sources",
                        Field::Array(vec![Field::Struct(fields(vec![
                            ("sourceTransform", Field::Ref(Reference::Node("Hip".into()))),
                            ("weight", Field::Float(1.0)),
                        ]))]),
                    ),
                    (
                        "renderer",
                        Field::Ref(Reference::Unlisted {
                            node: "Hip".into(),
                            class: "SkinnedMeshRenderer".into(),
                        }),
                    ),
                    (
                        "table",
                        Field::Map(vec![(Field::String("k".into()), Field::UInt(2))]),
                    ),
                ]),
            },
        ]);
        assert_eq!(
            std::str::from_utf8(&doc.to_bytes().unwrap()).unwrap(),
            r#"{"format":"components","version":1,"components":[{"class":"MonoBehaviour","script":"A/B.SpringManager","node":"","enabled":true,"fields":{"springBones":[{"$ref":{"component":1}}],"dynamicRatio":0.1,"bad":"NaN"}},{"class":"AimConstraint","script":null,"node":"Hip/Skirt","enabled":false,"fields":{"m_WorldUpObject":null,"m_Sources":[{"sourceTransform":{"$ref":{"node":"Hip"}},"weight":1.0}],"renderer":{"$ref":{"node":"Hip","class":"SkinnedMeshRenderer"}},"table":[["k",2]]}}]}"#
        );
    }

    #[test]
    fn the_references_of_version_2_are_pinned() {
        let reference = |target: Reference| Field::Ref(target);
        let doc = ComponentDocument::version_2(vec![Component {
            class: "ParticleSystemRenderer".into(),
            script: None,
            node: "Particle".into(),
            enabled: true,
            fields: Fields(
                [
                    ("own", reference(Reference::Node("Particle".into()))),
                    (
                        "node",
                        reference(Reference::SceneNode {
                            scene: 2,
                            node: String::new(),
                        }),
                    ),
                    (
                        "listed",
                        reference(Reference::SceneComponent {
                            scene: 1,
                            component: 3,
                        }),
                    ),
                    (
                        "unlisted",
                        reference(Reference::SceneUnlisted {
                            scene: 0,
                            node: "A".into(),
                            class: "BoxCollider".into(),
                        }),
                    ),
                    ("m_Mesh", reference(Reference::Mesh(4))),
                    (
                        "m_Materials",
                        Field::Array(vec![reference(Reference::Material(5))]),
                    ),
                    (
                        "engine",
                        reference(Reference::External {
                            file: "Library/unity default resources".into(),
                            id: 10202,
                        }),
                    ),
                    ("sprite", reference(Reference::Object(7))),
                    (
                        "m_VertexStreams",
                        Field::Bytes(Bytes {
                            size: 1,
                            sha256: "ab".into(),
                            base64: Some("AA==".into()),
                            member: None,
                        }),
                    ),
                    (
                        "large",
                        Field::Bytes(Bytes {
                            size: 5000,
                            sha256: "cd".into(),
                            base64: None,
                            member: Some("bytes/cd".into()),
                        }),
                    ),
                ]
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect(),
            ),
        }]);
        assert_eq!(
            std::str::from_utf8(&doc.to_bytes().unwrap()).unwrap(),
            r#"{"format":"components","version":2,"components":[{"class":"ParticleSystemRenderer","script":null,"node":"Particle","enabled":true,"fields":{"own":{"$ref":{"node":"Particle"}},"node":{"$ref":{"scene":2,"node":""}},"listed":{"$ref":{"scene":1,"component":3}},"unlisted":{"$ref":{"scene":0,"node":"A","class":"BoxCollider"}},"m_Mesh":{"$ref":{"mesh":4}},"m_Materials":[{"$ref":{"material":5}}],"engine":{"$ref":{"external":"Library/unity default resources","id":"10202"}},"sprite":{"$ref":{"object":7}},"m_VertexStreams":{"$bytes":{"size":1,"sha256":"ab","base64":"AA=="}},"large":{"$bytes":{"size":5000,"sha256":"cd","member":"bytes/cd"}}}}]}"#
        );
    }
}
