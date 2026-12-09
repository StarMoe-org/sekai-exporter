//! The effects of the music videos.
//!
//! [`MusicVideoEffect`] produces the `music-video-effect` form, specified in
//! `docs/spec/music-video-effect.md`: the timeline of the effects of a video, the prefabs its
//! clips place as the scenes of one model file, and the particle systems and scripts of those
//! prefabs as component documents, with the shaders its materials use that only the effects
//! carry as shader-program documents.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, PoisonError};

use sekai_convert::clip_binary::{HELD_FIELDS as CLIP_FIELDS, clip_binary};
use sekai_convert::image::Texture;
use sekai_convert::model::{
    MaterialKeys, ModelConfig, NodeKeys, Outside, Prefab, Unattached, model_scenes_with,
    outside_references, scene_component_documents,
};
use sekai_convert::shader;
use sekai_convert::{
    Asset, Context, ConvertError, Converter, Cost, CostClass, Encoders, Member, Object, ObjectId,
    ObjectIndex, Value,
};
use sekai_format::components::Bytes;
use serde_json::{Value as Json, json};

use crate::graph::{GraphDocument, Medium, Payloads, Place, Walk, fields_only, file_member};
use crate::music_video_stage::{
    STAGE_SCRIPTS, field, file, flag, malformed, reference, renderer_keys, unsupported,
};
use crate::roots;

const GAME_OBJECT: i32 = 1;
const TRANSFORM: i32 = 4;
const MATERIAL: i32 = 21;
const TEXTURE_2D: i32 = 28;
const MESH: i32 = 43;
const SHADER: i32 = 48;
const MESH_COLLIDER: i32 = 64;
const BOX_COLLIDER: i32 = 65;
const ANIMATION_CLIP: i32 = 74;
const ANIMATOR_CONTROLLER: i32 = 91;
const ANIMATOR: i32 = 95;
const TRAIL_RENDERER: i32 = 96;
const MONO_BEHAVIOUR: i32 = 114;
const TEXTURE_3D: i32 = 117;
const PARTICLE_SYSTEM: i32 = 198;
const PARTICLE_SYSTEM_RENDERER: i32 = 199;
const SPRITE_RENDERER: i32 = 212;
const SPRITE: i32 = 213;
const RECT_TRANSFORM: i32 = 224;
const SPRITE_MASK: i32 = 331;

/// The classes of the components the documents list besides scripts: the particle systems and
/// what draws them, what draws a sprite or masks one, and the colliders particles meet.
const LISTED_CLASSES: &[i32] = &[
    PARTICLE_SYSTEM,
    PARTICLE_SYSTEM_RENDERER,
    TRAIL_RENDERER,
    SPRITE_RENDERER,
    SPRITE_MASK,
    BOX_COLLIDER,
    MESH_COLLIDER,
];
/// The scripts of effects that the music video player runs or reads, beside those of a stage.
const EFFECT_SCRIPTS: &[&str] = &[
    "Assembly-CSharp/Sekai.Core.Live.ParticleShaderSettings",
    "Assembly-CSharp/Sekai.Core.Live.EffectDrawCameraSelectController",
    "Assembly-CSharp/Sekai.Core.Live.MaterialController.BrightnessMaterial",
];
/// The fields of a texture whose image is its member.
const TEXTURE_IMAGE_FIELDS: &[&str] = &["image data", "m_StreamData"];
/// How many game objects a hierarchy may hold above one of them before the climb to its root is
/// taken for a loop.
const DEEPEST: usize = 1 << 16;
/// The memory of converting the effects of a video and encoding their textures: up to a few
/// hundred textures, a hundred of them 2048 × 2048, with the documents of some thousands of
/// particle systems.
const EFFECT_MEMORY: u64 = 1 << 30;

/// The document of the timeline, with the objects the effects name outside the model file.
const DOCUMENT: GraphDocument = GraphDocument {
    format: "music-video-effect",
    version: 1,
    role: "timeline",
    media,
};

/// The effects of one music video.
#[derive(Debug, Clone, Copy, Default)]
pub struct MusicVideoEffect;

impl Converter for MusicVideoEffect {
    fn name(&self) -> &'static str {
        "music-video-effect"
    }

    fn version(&self) -> u32 {
        2
    }

    fn encoders(&self) -> Encoders {
        Encoders::TEXTURE
    }

    fn is_root(
        &self,
        object: &ObjectIndex,
        script: Option<&str>,
        container_paths: &[String],
    ) -> bool {
        roots::music_video_effect(object, script, container_paths)
    }

    fn convert(&self, root: ObjectId, cx: &dyn Context) -> Result<Option<Asset>, ConvertError> {
        convert(root, cx).map(Some)
    }

    fn cost(&self, _root: ObjectId, _object: &ObjectIndex, _cx: &dyn Context) -> Cost {
        Cost {
            class: CostClass::Heavy,
            memory: EFFECT_MEMORY,
        }
    }
}

/// The asset of the timeline `root`.
fn convert(root: ObjectId, cx: &dyn Context) -> Result<Asset, ConvertError> {
    let mut scenes = Scenes::default();
    let mut walk = Walk::default();
    let mut unattached = Unattached::default();
    // The clip each animator of the scenes starts with, by its game object.
    let mut starts: Vec<(ObjectId, ObjectId)> = Vec::new();
    walk.add(root);
    walk.run(cx, &mut |object| scenes.bound(root, object, cx))?;
    let mut read = 0;
    while read < scenes.prefabs.len() {
        let mut named = Vec::new();
        for node in scenes.prefabs[read].nodes() {
            for component in node.components() {
                if component.class_id == ANIMATOR {
                    if let Some(clip) = start_clip(component, cx)? {
                        starts.push((node.object(), clip));
                        named.push(clip);
                    }
                } else if is_listed(component) {
                    named.extend(outside_references(component, &scenes.prefabs[read], cx)?);
                }
            }
        }
        for target in named {
            let object = cx.object(target)?;
            if let Some(game_object) = game_object_of(&object, cx)? {
                if game_object.bundle != root.bundle {
                    return Err(unsupported(
                        "a component refers to a game object of another bundle",
                    ));
                }
                scenes.place(game_object, cx)?;
                continue;
            }
            match object.class_id {
                MESH if !unattached.meshes.contains(&target) => unattached.meshes.push(target),
                MATERIAL if !unattached.materials.contains(&target) => {
                    unattached.materials.push(target)
                }
                MESH | MATERIAL => {}
                _ => walk.add(target),
            }
        }
        walk.run(cx, &mut |object| scenes.bound(root, object, cx))?;
        read += 1;
    }

    let mut payloads = Payloads::default();
    let (document, media) = DOCUMENT.write(&walk, &mut payloads, cx)?;
    let mut members = vec![document];
    let mut images = Vec::new();
    if !scenes.prefabs.is_empty() {
        let prefabs: Vec<&Prefab> = scenes.prefabs.iter().collect();
        let clips = starts
            .iter()
            .map(|&(node, clip)| {
                let position = walk
                    .position(clip)
                    .ok_or_else(|| malformed("the clip of an animator is not in the document"))?;
                Ok((node, position))
            })
            .collect::<Result<HashMap<_, _>, ConvertError>>()?;
        let nodes = EffectNodes {
            scenes: &prefabs,
            clips,
        };
        let shaders = EmbeddedShaders::default();
        let config = ModelConfig {
            node_keys: Some(&nodes),
            material_keys: Some(&shaders),
            skip_empty_meshes: true,
            engine_mesh_materials: true,
            custom_attributes: true,
            engine_shaders: true,
        };
        let (model, placed) = model_scenes_with(&prefabs, 0, &unattached, &config, cx)?;
        let outside = Outside {
            scenes: &prefabs,
            placed: &placed,
            objects: &|id| walk.position(id),
        };
        let mut bytes = |stored: &[u8]| {
            let payload = payloads.name(stored);
            let (base64, member) = match payload.place {
                Place::Inline(base64) => (Some(base64), None),
                Place::Member(role) => (None, Some(role)),
            };
            Bytes {
                size: payload.size,
                sha256: payload.sha256,
                base64,
                member,
            }
        };
        let switched = particle_curves(&walk)?;
        let written = |component: &Object, name: &str, value: &Value| {
            written(component, name, value, &switched)
        };
        let documents = scene_component_documents(&outside, is_listed, written, &mut bytes, cx)?;
        members.push(file("model", "glb", model.glb));
        for (scene, document) in documents.into_iter().enumerate() {
            if let Some(document) = document {
                let bytes = document
                    .to_bytes()
                    .map_err(|e| malformed(format!("the components cannot be written: {e}")))?;
                members.push(file(&format!("components/{scene}"), "json", bytes));
            }
        }
        images = model.images;
        images.extend(shaders.into_members());
    }
    members.extend(images);
    members.extend(media);
    members.extend(payloads.members);
    Ok(Asset { members })
}

/// The attributes of the curves that the animation clips of the document `walk` lists bind to
/// particle systems: the CRC-32 of the path of the property each drives, such as
/// `SizeModule.enabled`, whatever the game object.
fn particle_curves(walk: &Walk) -> Result<HashSet<u32>, ConvertError> {
    let mut attributes = HashSet::new();
    for clip in walk
        .objects()
        .iter()
        .filter(|o| o.class_id == ANIMATION_CLIP)
    {
        let constant = field(&clip.fields, "m_ClipBindingConstant")?;
        for binding in list(constant, "genericBindings")? {
            if field(binding, "typeID")?.as_i64() != Some(PARTICLE_SYSTEM.into()) {
                continue;
            }
            let attribute = field(binding, "attribute")?
                .as_u64()
                .and_then(|a| u32::try_from(a).ok())
                .ok_or_else(|| malformed("the attribute of a binding is not a 32-bit hash"))?;
            attributes.insert(attribute);
        }
    }
    Ok(attributes)
}

/// Whether the component documents write the stored field `name`, holding `value`, of
/// `component`: every field but a module of a particle system that is off and whose switch no
/// curve of `switched` drives (`<module>.enabled`). A module is a field that is a structure with
/// a field `enabled`.
fn written(component: &Object, name: &str, value: &Value, switched: &HashSet<u32>) -> bool {
    if component.class_id != PARTICLE_SYSTEM {
        return true;
    }
    let Some(enabled) = value.get("enabled") else {
        return true;
    };
    let on = enabled
        .as_bool()
        .or_else(|| enabled.as_u64().map(|v| v != 0))
        .unwrap_or(true);
    on || switched.contains(&crc32fast::hash(format!("{name}.enabled").as_bytes()))
}

/// Whether the component documents list `component`.
fn is_listed(component: &Object) -> bool {
    LISTED_CLASSES.contains(&component.class_id)
        || component.script.as_deref().is_some_and(|script| {
            STAGE_SCRIPTS.contains(&script) || EFFECT_SCRIPTS.contains(&script)
        })
}

/// The hierarchies of game objects that are the scenes of the model file, in order.
#[derive(Default)]
struct Scenes {
    prefabs: Vec<Prefab>,
    /// The scene of each root.
    by_root: HashMap<ObjectId, usize>,
}

impl Scenes {
    /// The scene of the hierarchy that holds the game object `game_object`, which joins the
    /// scenes when it is not one yet, and the path of the game object below its root.
    fn place(
        &mut self,
        game_object: ObjectId,
        cx: &dyn Context,
    ) -> Result<(usize, String), ConvertError> {
        let root = hierarchy_root(game_object, cx)?;
        let scene = match self.by_root.get(&root) {
            Some(&scene) => scene,
            None => {
                self.prefabs.push(Prefab::read(root, cx)?);
                self.by_root.insert(root, self.prefabs.len() - 1);
                self.prefabs.len() - 1
            }
        };
        let path = self.prefabs[scene]
            .node(game_object)
            .ok_or_else(|| malformed("a game object is not below the root it climbs to"))?
            .path()
            .to_owned();
        Ok((scene, path))
    }

    /// What the document makes of `object`, an object the walk from the timeline `root` reaches:
    /// `None` when it lists it, and otherwise the JSON a reference to it is written as. A game
    /// object, or a component of one, is not listed: its hierarchy is a scene of the model file,
    /// and a game object of another bundle is named by the path of its container.
    fn bound(
        &mut self,
        root: ObjectId,
        object: &Object,
        cx: &dyn Context,
    ) -> Result<Option<String>, ConvertError> {
        let Some(game_object) = game_object_of(object, cx)? else {
            return Ok(None);
        };
        if game_object.bundle != root.bundle {
            if object.class_id != GAME_OBJECT {
                return Err(unsupported(
                    "the timeline refers to a component of a game object of another bundle",
                ));
            }
            let entries = cx.container(game_object)?;
            let (path, _) = entries
                .iter()
                .find(|(_, id)| *id == game_object)
                .ok_or_else(|| {
                    unsupported(
                        "the timeline refers to a game object of another bundle that its \
                         container does not list",
                    )
                })?;
            return Ok(Some(json!({ "container": path }).to_string()));
        }
        let (scene, path) = self.place(game_object, cx)?;
        // Written by hand so that the keys keep the order of the spec: scene, node, class.
        let mut reference = format!(r#"{{"scene":{scene}"#);
        let node = !matches!(object.class_id, GAME_OBJECT | TRANSFORM | RECT_TRANSFORM);
        if node || !path.is_empty() {
            reference.push_str(&format!(r#","node":{}"#, serde_json::Value::from(path)));
        }
        if node {
            reference.push_str(&format!(
                r#","class":{}"#,
                serde_json::Value::from(object.class.as_str())
            ));
        }
        reference.push('}');
        Ok(Some(reference))
    }
}

/// The game object `object` is or is a component of, or `None` for an object of neither kind.
fn game_object_of(object: &Object, cx: &dyn Context) -> Result<Option<ObjectId>, ConvertError> {
    if object.class_id == GAME_OBJECT {
        return Ok(Some(object.id));
    }
    match object.fields.get("m_GameObject").and_then(Value::as_pptr) {
        Some(pointer) => cx.resolve(object.id, pointer),
        None => Ok(None),
    }
}

/// The root of the hierarchy that holds the game object `game_object`: the game object whose
/// transform has no parent, climbing from `game_object`.
fn hierarchy_root(game_object: ObjectId, cx: &dyn Context) -> Result<ObjectId, ConvertError> {
    let mut current = game_object;
    for _ in 0..DEEPEST {
        let transform = transform_of(current, cx)?;
        let Some(parent) = cx.resolve(transform.id, reference(&transform.fields, "m_Father")?)?
        else {
            return Ok(current);
        };
        let parent = cx.object(parent)?;
        current = cx
            .resolve(parent.id, reference(&parent.fields, "m_GameObject")?)?
            .ok_or_else(|| malformed("a transform has no game object"))?;
    }
    Err(malformed("a game object is its own ancestor"))
}

/// The transform of the game object `game_object`.
fn transform_of(game_object: ObjectId, cx: &dyn Context) -> Result<Object, ConvertError> {
    let object = cx.object(game_object)?;
    let entries = field(&object.fields, "m_Component")?
        .as_array()
        .ok_or_else(|| malformed("m_Component is not an array"))?;
    for entry in entries {
        let Some(component) = cx.resolve(game_object, reference(entry, "component")?)? else {
            continue;
        };
        let component = cx.object(component)?;
        if matches!(component.class_id, TRANSFORM | RECT_TRANSFORM) {
            return Ok(component);
        }
    }
    Err(malformed("a game object has no transform"))
}

/// The animation clip the animator `animator` starts with, when it names a controller whose state
/// machine reduces to one: no parameters, one layer, and a default state that plays one clip, at
/// its own speed, and never leaves. `None` for an animator without a controller,
/// and for one whose controller plays nothing.
fn start_clip(animator: &Object, cx: &dyn Context) -> Result<Option<ObjectId>, ConvertError> {
    let Some(controller) = cx.resolve(animator.id, reference(&animator.fields, "m_Controller")?)?
    else {
        return Ok(None);
    };
    let controller = cx.object(controller)?;
    if controller.class_id != ANIMATOR_CONTROLLER {
        return Err(unsupported(format!(
            "an animator's controller is a {}",
            controller.class
        )));
    }
    let fields = &controller.fields;
    let constant = field(fields, "m_Controller")?;
    if !list(data(field(constant, "m_Values")?)?, "m_ValueArray")?.is_empty() {
        return Err(unsupported("an animator controller has parameters"));
    }
    if !list(fields, "m_StateMachineBehaviours")?.is_empty() {
        return Err(unsupported(
            "an animator controller has state machine behaviours",
        ));
    }
    let layers = list(constant, "m_LayerArray")?;
    let layer = match layers {
        [] => return Ok(None),
        [layer] => data(layer)?,
        _ => return Err(unsupported("an animator controller has several layers")),
    };
    let machine = index(layer, "m_StateMachineIndex")?;
    let motion_set = index(layer, "m_StateMachineSynchronizedLayerIndex")?;
    let machine = data(
        list(constant, "m_StateMachineArray")?
            .get(machine)
            .ok_or_else(|| malformed("a layer names a state machine the controller lacks"))?,
    )?;
    if !list(machine, "m_AnyStateTransitionConstantArray")?.is_empty() {
        return Err(unsupported(
            "an animator controller has transitions from any state",
        ));
    }
    // The engine starts a layer in the default state of its state machine, without the
    // transitions of the entry, which it takes only when a transition enters the state machine
    // (before Unity 6.4 and its `AnimatorController.evaluateEntryTransitionsOnStart`). Nothing
    // enters it again: the state never leaves and no state of any state machine leads to it.
    let states = list(machine, "m_StateConstantArray")?;
    let state = data(
        states
            .get(index(machine, "m_DefaultState")?)
            .ok_or_else(|| {
                malformed("the default state of a state machine is not one of its states")
            })?,
    )?;
    if !list(state, "m_TransitionConstantArray")?.is_empty() {
        return Err(unsupported(
            "the state an animator starts in has transitions",
        ));
    }
    let plain = number(state, "m_Speed")? == 1.0
        && number(state, "m_CycleOffset")? == 0.0
        && !flag(state, "m_Mirror")?
        && !flag(state, "m_IKOnFeet")?
        && [
            "m_SpeedParamID",
            "m_MirrorParamID",
            "m_CycleOffsetParamID",
            "m_TimeParamID",
        ]
        .iter()
        .all(|name| state.get(name).and_then(Value::as_u64) == Some(0));
    if !plain {
        return Err(unsupported(
            "the state an animator starts in changes the speed, the start or the side of its clip, \
             or turns on foot IK",
        ));
    }
    let trees = list(state, "m_BlendTreeConstantIndexArray")?;
    let tree = trees
        .get(motion_set)
        .and_then(Value::as_i64)
        .ok_or_else(|| malformed("a state has no motion for its layer"))?;
    let Ok(tree) = usize::try_from(tree) else {
        // A state without a motion.
        return Ok(None);
    };
    let tree = data(
        list(state, "m_BlendTreeConstantArray")?
            .get(tree)
            .ok_or_else(|| malformed("a state names a blend tree it lacks"))?,
    )?;
    let node = match list(tree, "m_NodeArray")? {
        [node] => data(node)?,
        _ => {
            return Err(unsupported(
                "the state an animator starts in plays a blend tree",
            ));
        }
    };
    if !list(node, "m_ChildIndices")?.is_empty()
        || number(node, "m_CycleOffset")? != 0.0
        || flag(node, "m_Mirror")?
    {
        return Err(unsupported(
            "the state an animator starts in plays a blend tree",
        ));
    }
    let clip = list(fields, "m_AnimationClips")?
        .get(index(node, "m_ClipID")?)
        .and_then(Value::as_pptr)
        .ok_or_else(|| malformed("a state names a clip the controller lacks"))?;
    let clip = cx
        .resolve(controller.id, clip)?
        .ok_or_else(|| malformed("a state plays a clip that is null"))?;
    let looped = flag(
        field(&cx.object(clip)?.fields, "m_MuscleClip")?,
        "m_LoopTime",
    )?;
    if looped != flag(state, "m_Loop")? {
        return Err(unsupported(
            "the state an animator starts in loops otherwise than its clip",
        ));
    }
    Ok(Some(clip))
}

/// The `data` of a stored element.
fn data(value: &Value) -> Result<&Value, ConvertError> {
    field(value, "data")
}

/// The stored array `name`.
fn list<'a>(value: &'a Value, name: &str) -> Result<&'a [Value], ConvertError> {
    field(value, name)?
        .as_array()
        .ok_or_else(|| malformed(format!("{name} is not an array")))
}

/// The stored index `name`.
fn index(value: &Value, name: &str) -> Result<usize, ConvertError> {
    field(value, name)?
        .as_u64()
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| malformed(format!("{name} is not an index")))
}

/// The stored number `name`.
fn number(value: &Value, name: &str) -> Result<f64, ConvertError> {
    field(value, name)?
        .as_f64()
        .ok_or_else(|| malformed(format!("{name} is not a number")))
}

/// The keys of the nodes of the model file: those of a stage, and what the animator of a game
/// object starts with.
struct EffectNodes<'a> {
    scenes: &'a [&'a Prefab],
    /// The position in the document of the clip each animator starts with, by its game object.
    clips: HashMap<ObjectId, usize>,
}

impl NodeKeys for EffectNodes<'_> {
    fn keys(
        &self,
        object: ObjectId,
        cx: &dyn Context,
    ) -> Result<BTreeMap<String, Json>, ConvertError> {
        let (prefab, node) = self
            .scenes
            .iter()
            .find_map(|prefab| Some((*prefab, prefab.node(object)?)))
            .ok_or_else(|| malformed("a node is not a game object of the scenes"))?;
        let mut keys = BTreeMap::new();
        if let Some(animator) = node.components().iter().find(|c| c.class_id == ANIMATOR) {
            keys.insert("animator".to_owned(), json!(true));
            if !flag(&animator.fields, "m_Enabled")? {
                keys.insert("animatorEnabled".to_owned(), json!(false));
            }
            if reference(&animator.fields, "m_Controller")?.path_id != 0 {
                keys.insert("animatorController".to_owned(), json!(true));
            }
            let culling = field(&animator.fields, "m_CullingMode")?
                .as_u64()
                .ok_or_else(|| malformed("m_CullingMode is not a culling mode"))?;
            if culling != 0 {
                keys.insert("animatorCulling".to_owned(), json!(culling));
            }
            if let Some(clip) = self.clips.get(&object) {
                keys.insert("animatorClip".to_owned(), json!(clip));
            }
        }
        renderer_keys(node, prefab, cx, &mut keys)?;
        Ok(keys)
    }
}

/// The shaders that the materials of the model file use and that only the effects carry: those
/// that are neither the engine's own nor listed by the container of their bundle, which the
/// `shader-program` form takes. Each is the shader-program document `shader/<n>`, numbered from 0
/// in the order the model file first writes a material of it, and the material names it in the
/// key `shaderProgram`. A shader that form does not hold has no member.
#[derive(Default)]
struct EmbeddedShaders {
    state: Mutex<Embedded>,
}

#[derive(Default)]
struct Embedded {
    /// The member of each shader met, or `None` when it has none.
    by_shader: HashMap<ObjectId, Option<usize>>,
    members: Vec<Member>,
}

impl EmbeddedShaders {
    /// The members `shader/<n>`, in order of `n`.
    fn into_members(self) -> Vec<Member> {
        self.state
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner)
            .members
    }
}

impl MaterialKeys for EmbeddedShaders {
    fn keys(
        &self,
        material: ObjectId,
        cx: &dyn Context,
    ) -> Result<BTreeMap<String, Json>, ConvertError> {
        let object = cx.object(material)?;
        let stored = reference(&object.fields, "m_Shader")?;
        if cx.engine_object(material, stored)?.is_some() {
            return Ok(BTreeMap::new());
        }
        let Some(shader) = cx.resolve(material, stored)? else {
            return Ok(BTreeMap::new());
        };
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let n = match state.by_shader.get(&shader) {
            Some(&known) => known,
            None => {
                let n = match embedded_document(shader, cx)? {
                    Some(bytes) => {
                        let n = state.members.len();
                        state
                            .members
                            .push(file(&format!("shader/{n}"), "json", bytes));
                        Some(n)
                    }
                    None => None,
                };
                state.by_shader.insert(shader, n);
                n
            }
        };
        Ok(
            n.map(|n| BTreeMap::from([("shaderProgram".to_owned(), json!(n))]))
                .unwrap_or_default(),
        )
    }
}

/// The shader-program document of the shader `shader`, or `None` when the container of its
/// bundle lists it, so that the `shader-program` form takes it, or when that form gives an error
/// for it (`unsupported`, `malformed` or any other): a shader that cannot be written costs its
/// materials the key `shaderProgram` and the asset nothing else, as in version 1, which read only
/// its name.
fn embedded_document(shader: ObjectId, cx: &dyn Context) -> Result<Option<Vec<u8>>, ConvertError> {
    if cx.container(shader)?.iter().any(|(_, id)| *id == shader) {
        return Ok(None);
    }
    let object = cx.object(shader)?;
    if object.class_id != SHADER {
        return Err(malformed(format!(
            "a material's shader is a {}",
            object.class
        )));
    }
    Ok(shader::document(&object.fields).ok())
}

/// What object `n` of the document has beside its fields: the image of a texture or the binary
/// of a clip. An object of a class the document does not hold fails the asset.
fn media(n: usize, object: &Object, cx: &dyn Context) -> Result<Medium, ConvertError> {
    match object.class_id {
        TEXTURE_2D => {
            let image = Texture.convert(object.id, cx)?;
            let image = image.and_then(|asset| asset.members.into_iter().next());
            Ok(Medium {
                member: image.map(|image| Member {
                    role: format!("image/{n}"),
                    content: image.content,
                }),
                held: TEXTURE_IMAGE_FIELDS,
            })
        }
        ANIMATION_CLIP => Ok(Medium {
            member: Some(file_member(
                format!("clip/{n}"),
                "bin",
                clip_binary(object, cx)?,
            )),
            held: CLIP_FIELDS,
        }),
        MONO_BEHAVIOUR | MATERIAL | TEXTURE_3D | SPRITE => fields_only(n, object, cx),
        _ => Err(ConvertError::new(
            "unsupported",
            format!("a {} in the effects of a music video", object.class),
        )),
    }
}
