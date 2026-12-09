//! Shaders as the build holds them for OpenGL ES.
//!
//! [`ShaderProgram`] produces the `shader-program` form, specified in
//! `docs/spec/shader-program.md`: the properties, keywords and passes of a shader with the state
//! of every pass and the GLSL ES text of every program, as one JSON document.

use std::collections::{HashMap, HashSet};

use sekai_unity::Value;

use crate::fields::string;
use crate::roots;
use crate::{
    Asset, Content, Context, ConvertError, Converter, Cost, Member, ObjectId, ObjectIndex,
};

/// The entry of `platforms` for OpenGL ES 3.
const GLES3_PLATFORM: u64 = 9;
/// The program types of OpenGL ES: 2 for 3.1 with the Android extension pack, 3 for 3.1, 4 for
/// 3.0. Programs of other types belong to other graphics interfaces.
const GLES_PROGRAM_TYPES: [i64; 3] = [2, 3, 4];
/// The pass types: a pass with programs, a pass that stands for a pass of another shader, and a
/// pass that copies the screen into a texture.
const PASS_NORMAL: i64 = 0;
const PASS_USE: i64 = 1;
const PASS_GRAB: i64 = 2;
/// The property type of a texture.
const PROPERTY_TEXTURE: i64 = 4;
/// The version of the blob entries this form reads.
const BLOB_VERSION: i32 = 202_012_090;
/// The program lists of a pass other than `progVertex`, which holds the programs of OpenGL ES.
const OTHER_STAGES: &[&str] = &[
    "progFragment",
    "progGeometry",
    "progHull",
    "progDomain",
    "progRayTracing",
];
/// The name of a state value that names no property.
const NO_PROPERTY: &str = "<noninit>";
/// The largest integer a JSON reader holds exactly.
const EXACT_INTEGER: u64 = 1 << 53;
/// How many times its size an LZ4 block can decompress to, at most, with room for the end of a
/// block: a byte of a match length adds at most 255 bytes of output.
const LZ4_GROWTH: usize = 256;
const LZ4_SLACK: usize = 64;

/// A shader with its properties, keywords, passes and the texts of its programs for OpenGL ES.
#[derive(Debug, Clone, Copy, Default)]
pub struct ShaderProgram;

impl Converter for ShaderProgram {
    fn name(&self) -> &'static str {
        "shader-program"
    }

    // Bump the version of `music-video-effect` with this one: it carries the same documents.
    fn version(&self) -> u32 {
        1
    }

    fn is_root(
        &self,
        object: &ObjectIndex,
        script: Option<&str>,
        container_paths: &[String],
    ) -> bool {
        roots::shader_program(object, script, container_paths)
    }

    fn convert(&self, root: ObjectId, cx: &dyn Context) -> Result<Option<Asset>, ConvertError> {
        let object = cx.object(root)?;
        let bytes = document(&object.fields)?;
        Ok(Some(Asset {
            members: vec![Member {
                role: "shader".into(),
                content: Content::File {
                    extension: "json".into(),
                    bytes,
                },
            }],
        }))
    }

    /// The default estimate, with the segments of OpenGL ES 3 the blob decompresses to.
    fn cost(&self, root: ObjectId, object: &ObjectIndex, cx: &dyn Context) -> Cost {
        let base = Cost::light(u64::from(object.size));
        let segments = cx
            .object(root)
            .ok()
            .and_then(|object| decompressed_size(&object.fields))
            .unwrap_or(0);
        Cost {
            memory: base.memory.saturating_add(segments),
            ..base
        }
    }
}

/// The sum of the sizes the segments of OpenGL ES 3 of `shader` claim to decompress to.
fn decompressed_size(shader: &Value) -> Option<u64> {
    let position = shader
        .get("platforms")?
        .as_array()?
        .iter()
        .position(|platform| platform.as_u64() == Some(GLES3_PLATFORM))?;
    shader
        .get("decompressedLengths")?
        .as_array()?
        .get(position)?
        .as_array()?
        .iter()
        .try_fold(0u64, |sum, size| sum.checked_add(size.as_u64()?))
}

/// The document of the shader whose fields are `shader`, the one member of its asset.
///
/// The `music-video-effect` form writes this document too, as its members `shader/<n>`: a change
/// to its bytes needs a new version of both forms, since the identities of the effect units hold
/// only the version of their own form.
pub fn document(shader: &Value) -> Result<Vec<u8>, ConvertError> {
    let form = field(shader, "m_ParsedForm")?;
    let name = text(form, "m_Name")?;
    let mut writer = Writer {
        name,
        shader,
        keywords: Vec::new(),
        blob: None,
        sources: Vec::new(),
        positions: HashMap::new(),
    };
    if holds_any(shader, "m_NonModifiableTextures") {
        return Err(writer.unsupported("non-modifiable textures"));
    }
    if holds_any(form, "m_Dependencies") {
        return Err(writer.unsupported("dependencies in the parsed form"));
    }
    writer.keywords = array(form, "m_KeywordNames")?
        .iter()
        .map(|keyword| {
            keyword
                .as_str()
                .ok_or_else(|| malformed("a keyword name is not a string"))
        })
        .collect::<Result<_, _>>()?;
    let flags = small_integers(field(form, "m_KeywordFlags")?, "m_KeywordFlags")?;
    if flags.len() != writer.keywords.len() {
        return Err(writer.malformed("the keyword flags and the keyword names differ in number"));
    }

    let mut sub_shaders = String::from("[");
    for (s, sub) in array(form, "m_SubShaders")?.iter().enumerate() {
        if s > 0 {
            sub_shaders.push(',');
        }
        writer.sub_shader(&mut sub_shaders, s, sub)?;
    }
    sub_shaders.push(']');

    let mut out = String::from(r#"{"format":"shader-program","version":1,"name":"#);
    string(&mut out, name);
    out.push_str(r#","fallback":"#);
    string(&mut out, text(form, "m_FallbackName")?);
    out.push_str(r#","properties":["#);
    let properties = array(field(form, "m_PropInfo")?, "m_Props")?;
    for (i, property) in properties.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_property(&mut out, property)?;
    }
    out.push_str(r#"],"keywords":["#);
    for (i, keyword) in writer.keywords.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        string(&mut out, keyword);
    }
    out.push_str(r#"],"keyword_flags":["#);
    join_integers(&mut out, flags.iter());
    out.push_str(r#"],"sub_shaders":"#);
    out.push_str(&sub_shaders);
    out.push_str(r#","sources":["#);
    for (i, source) in writer.sources.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        string(&mut out, source);
    }
    out.push_str("]}");
    Ok(out.into_bytes())
}

/// Writes a property of `m_PropInfo.m_Props`.
fn write_property(out: &mut String, property: &Value) -> Result<(), ConvertError> {
    let kind = integer(property, "m_Type")?;
    out.push_str(r#"{"name":"#);
    string(out, text(property, "m_Name")?);
    out.push_str(&format!(
        r#","type":{kind},"flags":{},"default":["#,
        integer(property, "m_Flags")?
    ));
    for i in 0..4 {
        if i > 0 {
            out.push(',');
        }
        float(out, number(field(property, &format!("m_DefValue[{i}]"))?)?);
    }
    out.push(']');
    if kind == PROPERTY_TEXTURE {
        let texture = field(property, "m_DefTexture")?;
        out.push_str(r#","texture":{"name":"#);
        string(out, text(texture, "m_DefaultName")?);
        out.push_str(&format!(
            r#","dimension":{}}}"#,
            integer(texture, "m_TexDim")?
        ));
    }
    out.push('}');
    Ok(())
}

/// The document being written: the shader, and the texts its programs name so far.
struct Writer<'v> {
    name: &'v str,
    shader: &'v Value,
    keywords: Vec<&'v str>,
    /// The blob of OpenGL ES 3, read when a program first needs it.
    blob: Option<Blob>,
    /// The texts of the stages, in the order the programs first name them.
    sources: Vec<String>,
    /// The position of each text in `sources`.
    positions: HashMap<String, usize>,
}

impl Writer<'_> {
    fn unsupported(&self, message: impl std::fmt::Display) -> ConvertError {
        ConvertError::new("unsupported", format!("shader {}: {message}", self.name))
    }

    fn malformed(&self, message: impl std::fmt::Display) -> ConvertError {
        ConvertError::new("malformed", format!("shader {}: {message}", self.name))
    }

    /// Writes subshader `s`.
    fn sub_shader(&mut self, out: &mut String, s: usize, sub: &Value) -> Result<(), ConvertError> {
        out.push_str(&format!(r#"{{"lod":{},"tags":"#, integer(sub, "m_LOD")?));
        self.tags(out, field(sub, "m_Tags")?, &format!("subshader {s}"))?;
        out.push_str(r#","passes":["#);
        for (n, pass) in array(sub, "m_Passes")?.iter().enumerate() {
            if n > 0 {
                out.push(',');
            }
            self.pass(out, pass, &format!("subshader {s} pass {n}"))?;
        }
        out.push_str("]}");
        Ok(())
    }

    /// Writes a pass of one of the three kinds.
    fn pass(&mut self, out: &mut String, pass: &Value, at: &str) -> Result<(), ConvertError> {
        let state = field(pass, "m_State")?;
        // Where the name and the tags of a pass are stored depends on its kind: a pass with
        // programs has them in its state, a pass that copies the screen has its tags on the pass,
        // and a pass that stands for another has neither.
        let own = !text(pass, "m_Name")?.is_empty() || tag_count(pass)? > 0;
        let in_state = !text(state, "m_Name")?.is_empty() || tag_count(state)? > 0;
        match integer(pass, "m_Type")? {
            PASS_USE => {
                if own || in_state {
                    return Err(self.unsupported(format!(
                        "{at}: a pass that names another pass and has a name or tags"
                    )));
                }
                out.push_str(r#"{"kind":"use","use":"#);
                string(out, text(pass, "m_UseName")?);
                out.push('}');
            }
            PASS_GRAB => {
                if !text(pass, "m_Name")?.is_empty() || in_state {
                    return Err(self.unsupported(format!(
                        "{at}: a pass that grabs the screen and has a name or tags in its state"
                    )));
                }
                out.push_str(r#"{"kind":"grab","texture":"#);
                string(out, text(pass, "m_TextureName")?);
                out.push_str(r#","tags":"#);
                self.tags(out, field(pass, "m_Tags")?, at)?;
                out.push('}');
            }
            kind => {
                if own {
                    return Err(
                        self.unsupported(format!("{at}: a name or tags outside the pass state"))
                    );
                }
                if kind != PASS_NORMAL {
                    return Err(self.unsupported(format!("{at}: pass type {kind}")));
                }
                let mut programs = String::from("[");
                self.programs(&mut programs, pass, at)?;
                programs.push(']');
                out.push_str(r#"{"kind":"pass","name":"#);
                string(out, text(state, "m_Name")?);
                out.push_str(&format!(r#","lod":{},"tags":"#, integer(state, "m_LOD")?));
                self.tags(out, field(state, "m_Tags")?, at)?;
                out.push_str(r#","state":"#);
                write_state(out, state)?;
                out.push_str(r#","programs":"#);
                out.push_str(&programs);
                out.push('}');
            }
        }
        Ok(())
    }

    /// Writes the programs for OpenGL ES of a pass with programs, separated by commas.
    fn programs(&mut self, out: &mut String, pass: &Value, at: &str) -> Result<(), ConvertError> {
        for stage in OTHER_STAGES {
            if let Some(program) = pass.get(stage)
                && (holds_any(program, "m_SubPrograms") || player_lists(program)?.next().is_some())
            {
                return Err(self.unsupported(format!("{at}: programs in {stage}")));
            }
        }
        let vertex = field(pass, "progVertex")?;
        if holds_any(vertex, "m_SubPrograms") {
            return Err(self.unsupported(format!("{at}: programs that are not player programs")));
        }
        // The lists that are not empty hold the same programs; the form reads the first.
        let mut lists = player_lists(vertex)?;
        let first = lists.next();
        if let Some(first) = first
            && lists.any(|list| list != first)
        {
            return Err(self.unsupported(format!("{at}: program lists that differ")));
        }
        let mut written = 0;
        for program in first.unwrap_or_default() {
            let kind = integer(program, "m_GpuProgramType")?;
            if !GLES_PROGRAM_TYPES.contains(&kind) {
                continue;
            }
            if written > 0 {
                out.push(',');
            }
            self.program(out, program, kind, at)?;
            written += 1;
        }
        Ok(())
    }

    /// Writes a program of type `kind`, with the texts of its stages from the blob.
    fn program(
        &mut self,
        out: &mut String,
        program: &Value,
        kind: i64,
        at: &str,
    ) -> Result<(), ConvertError> {
        let index = integer(program, "m_BlobIndex")?;
        let entry = self.blob()?.entry(index).map_err(|error| match error {
            EntryError::Version(version) => {
                self.unsupported(format!("{at}: a blob entry of version {version}"))
            }
            EntryError::Malformed(message) => {
                self.malformed(format!("{at}: blob entry {index}: {message}"))
            }
        })?;
        if i64::from(entry.kind) != kind {
            return Err(self.malformed(format!(
                "{at}: a blob entry of type {} for a program of type {kind}",
                entry.kind
            )));
        }
        let indices = array(program, "m_KeywordIndices")?
            .iter()
            .map(|index| {
                index
                    .as_u64()
                    .and_then(|index| usize::try_from(index).ok())
                    .filter(|&index| index < self.keywords.len())
                    .ok_or_else(|| {
                        self.malformed(format!(
                            "{at}: keyword {} of {}",
                            shown(index),
                            self.keywords.len()
                        ))
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut named: Vec<&str> = indices.iter().map(|&i| self.keywords[i]).collect();
        named.sort_unstable();
        let mut stored: Vec<&str> = entry.keywords.iter().map(String::as_str).collect();
        stored.sort_unstable();
        if named != stored {
            return Err(self.malformed(format!(
                "{at}: the blob entry names other keywords than the program"
            )));
        }
        let requirements = field(program, "m_ShaderRequirements")?
            .as_u64()
            .filter(|&value| value <= EXACT_INTEGER)
            .ok_or_else(|| self.unsupported(format!("{at}: shader requirements out of range")))?;
        let (vertex, fragment) =
            stages(&entry.code).map_err(|message| self.unsupported(format!("{at}: {message}")))?;
        let vertex = self.source(vertex);
        let fragment = self.source(fragment);
        out.push_str(r#"{"keywords":["#);
        join_integers(out, indices.iter());
        out.push_str(&format!(
            r#"],"type":{kind},"requirements":{requirements},"vertex":{vertex},"fragment":{fragment}}}"#
        ));
        Ok(())
    }

    /// The position of `text` in `sources`, added at the end when it is not there.
    fn source(&mut self, text: String) -> usize {
        if let Some(&position) = self.positions.get(&text) {
            return position;
        }
        let position = self.sources.len();
        self.sources.push(text.clone());
        self.positions.insert(text, position);
        position
    }

    /// The blob of OpenGL ES 3, read on first use.
    fn blob(&mut self) -> Result<&Blob, ConvertError> {
        if self.blob.is_none() {
            let blob = self.read_blob()?;
            self.blob = Some(blob);
        }
        Ok(self.blob.as_ref().expect("the blob was just read"))
    }

    fn read_blob(&self) -> Result<Blob, ConvertError> {
        let platforms = array(self.shader, "platforms")?;
        let Some(position) = platforms
            .iter()
            .position(|platform| platform.as_u64() == Some(GLES3_PLATFORM))
        else {
            let listed: Vec<String> = platforms.iter().map(shown).collect();
            return Err(self.unsupported(format!(
                "no programs for OpenGL ES 3 (platforms {})",
                listed.join(", ")
            )));
        };
        let table = |name: &str| -> Result<Vec<usize>, ConvertError> {
            array(self.shader, name)?
                .get(position)
                .and_then(Value::as_array)
                .ok_or_else(|| malformed(format!("{name} has no list for OpenGL ES 3")))?
                .iter()
                .map(|value| {
                    value
                        .as_u64()
                        .and_then(|value| usize::try_from(value).ok())
                        .ok_or_else(|| malformed(format!("an entry of {name} is not a size")))
                })
                .collect()
        };
        let bytes = field(self.shader, "compressedBlob")?
            .as_bytes()
            .ok_or_else(|| malformed("compressedBlob is not bytes"))?;
        Blob::read(
            bytes,
            &table("offsets")?,
            &table("compressedLengths")?,
            &table("decompressedLengths")?,
        )
        .map_err(|message| self.malformed(format!("shader blob: {message}")))
    }

    /// Writes `m_Tags`, a map from tag name to value, as an object in stored order.
    fn tags(&self, out: &mut String, record: &Value, at: &str) -> Result<(), ConvertError> {
        let mut seen = HashSet::new();
        out.push('{');
        for (i, (key, value)) in tag_pairs(record)?.iter().enumerate() {
            let key = key
                .as_str()
                .ok_or_else(|| malformed("a tag name is not a string"))?;
            let value = value
                .as_str()
                .ok_or_else(|| malformed("a tag value is not a string"))?;
            if !seen.insert(key) {
                return Err(self.malformed(format!("{at}: the tag {key} twice")));
            }
            if i > 0 {
                out.push(',');
            }
            string(out, key);
            out.push(':');
            string(out, value);
        }
        out.push('}');
        Ok(())
    }
}

/// Writes the state of a pass with programs.
fn write_state(out: &mut String, state: &Value) -> Result<(), ConvertError> {
    let key = |out: &mut String, key: &str, name: &str, first: bool| {
        if !first {
            out.push(',');
        }
        out.push('"');
        out.push_str(key);
        out.push_str(r#"":"#);
        state_value(out, field(state, name)?)
    };
    out.push('{');
    key(out, "cull", "culling", true)?;
    key(out, "z_test", "zTest", false)?;
    key(out, "z_write", "zWrite", false)?;
    key(out, "z_clip", "zClip", false)?;
    key(out, "conservative", "conservative", false)?;
    key(out, "offset_factor", "offsetFactor", false)?;
    key(out, "offset_units", "offsetUnits", false)?;
    key(out, "alpha_to_mask", "alphaToMask", false)?;
    out.push_str(r#","blend":["#);
    let targets = if flag(field(state, "rtSeparateBlend")?)? {
        8
    } else {
        1
    };
    for target in 0..targets {
        if target > 0 {
            out.push(',');
        }
        let blend = field(state, &format!("rtBlend{target}"))?;
        let entry = |out: &mut String, key: &str, name: &str, first: bool| {
            if !first {
                out.push(',');
            }
            out.push('"');
            out.push_str(key);
            out.push_str(r#"":"#);
            state_value(out, field(blend, name)?)
        };
        out.push('{');
        entry(out, "src", "srcBlend", true)?;
        entry(out, "dst", "destBlend", false)?;
        entry(out, "src_alpha", "srcBlendAlpha", false)?;
        entry(out, "dst_alpha", "destBlendAlpha", false)?;
        entry(out, "op", "blendOp", false)?;
        entry(out, "op_alpha", "blendOpAlpha", false)?;
        entry(out, "color_mask", "colMask", false)?;
        out.push('}');
    }
    out.push_str(r#"],"stencil":{"ref":"#);
    state_value(out, field(state, "stencilRef")?)?;
    out.push_str(r#","read_mask":"#);
    state_value(out, field(state, "stencilReadMask")?)?;
    out.push_str(r#","write_mask":"#);
    state_value(out, field(state, "stencilWriteMask")?)?;
    for (key, name) in [
        ("both", "stencilOp"),
        ("front", "stencilOpFront"),
        ("back", "stencilOpBack"),
    ] {
        let faces = field(state, name)?;
        out.push_str(&format!(r#","{key}":{{"comp":"#));
        state_value(out, field(faces, "comp")?)?;
        out.push_str(r#","pass":"#);
        state_value(out, field(faces, "pass")?)?;
        out.push_str(r#","fail":"#);
        state_value(out, field(faces, "fail")?)?;
        out.push_str(r#","z_fail":"#);
        state_value(out, field(faces, "zFail")?)?;
        out.push('}');
    }
    out.push_str("}}");
    Ok(())
}

/// Writes a state value: its number, or the property it takes its value from with the number
/// stored beside the name.
fn state_value(out: &mut String, value: &Value) -> Result<(), ConvertError> {
    let name = text(value, "name")?;
    let number = number(field(value, "val")?)?;
    if name.is_empty() || name == NO_PROPERTY {
        float(out, number);
    } else {
        out.push_str(r#"{"property":"#);
        string(out, name);
        out.push_str(r#","value":"#);
        float(out, number);
        out.push('}');
    }
    Ok(())
}

/// The decompressed segments of the blob of one platform, and the entries of its table.
struct Blob {
    segments: Vec<Vec<u8>>,
    /// The offset, length and segment of each entry.
    entries: Vec<[i32; 3]>,
}

/// A program as its blob entry holds it.
struct Entry {
    kind: i32,
    keywords: Vec<String>,
    code: String,
}

impl Blob {
    /// Decompresses the segments at `offsets` of `bytes` and reads the table of segment 0.
    fn read(
        bytes: &[u8],
        offsets: &[usize],
        compressed: &[usize],
        decompressed: &[usize],
    ) -> Result<Self, String> {
        if offsets.is_empty()
            || offsets.len() != compressed.len()
            || offsets.len() != decompressed.len()
        {
            return Err("the segment tables differ in length".into());
        }
        // Each segment has bytes of its own, so the segments together decompress to at most
        // LZ4_GROWTH times the blob.
        let mut spans: Vec<(usize, usize)> = offsets
            .iter()
            .copied()
            .zip(compressed.iter().copied())
            .collect();
        spans.sort_unstable();
        if spans
            .windows(2)
            .any(|pair| pair[0].0.saturating_add(pair[0].1) > pair[1].0)
        {
            return Err("two segments overlap".into());
        }
        let segments = offsets
            .iter()
            .zip(compressed)
            .zip(decompressed)
            .map(|((&offset, &stored), &size)| {
                let block = offset
                    .checked_add(stored)
                    .and_then(|end| bytes.get(offset..end))
                    .ok_or("a segment runs past the blob")?;
                // An LZ4 block cannot grow more than 255 times, so a larger size is not allocated.
                if size > stored.saturating_mul(LZ4_GROWTH).saturating_add(LZ4_SLACK) {
                    return Err(format!(
                        "a segment of {stored} bytes claims to decompress to {size}"
                    ));
                }
                let mut out = Vec::new();
                out.try_reserve_exact(size)
                    .map_err(|_| format!("no memory for a segment of {size} bytes"))?;
                out.resize(size, 0);
                let written = lz4_flex::block::decompress_into(block, &mut out)
                    .map_err(|e| format!("a segment does not decompress: {e}"))?;
                if written != size {
                    return Err(format!(
                        "a segment decompresses to {written} of {size} bytes"
                    ));
                }
                Ok(out)
            })
            .collect::<Result<Vec<_>, String>>()?;
        let head = &segments[0];
        let count = read_i32(head, 0).ok_or("no entry table")?;
        let fits = usize::try_from(count)
            .ok()
            .and_then(|count| count.checked_mul(12)?.checked_add(4))
            .is_some_and(|end| end <= head.len());
        if !fits {
            return Err("the entry table runs past its segment".into());
        }
        let entries = (0..count as usize)
            .map(|i| {
                let at = 4 + i * 12;
                [at, at + 4, at + 8].map(|at| read_i32(head, at).expect("the table fits"))
            })
            .collect();
        Ok(Self { segments, entries })
    }

    /// Entry `index`, read when it is of [`BLOB_VERSION`].
    fn entry(&self, index: i64) -> Result<Entry, EntryError> {
        use EntryError::Malformed;
        let [offset, length, segment] = usize::try_from(index)
            .ok()
            .and_then(|index| self.entries.get(index))
            .copied()
            .ok_or(Malformed("no such entry"))?;
        let data = usize::try_from(segment)
            .ok()
            .and_then(|segment| self.segments.get(segment))
            .and_then(|segment| {
                let offset = usize::try_from(offset).ok()?;
                let end = offset.checked_add(usize::try_from(length).ok()?)?;
                segment.get(offset..end)
            })
            .ok_or(Malformed("outside its segment"))?;
        let mut reader = Reader { data, at: 0 };
        let version = reader.int().ok_or(Malformed("cut short"))?;
        // The layout of the rest belongs to the version.
        if version != BLOB_VERSION {
            return Err(EntryError::Version(version));
        }
        let kind = reader.int().ok_or(Malformed("cut short"))?;
        reader.at += 16;
        let count = reader.int().ok_or(Malformed("cut short"))?;
        let mut keywords = Vec::new();
        for _ in 0..count.max(0) {
            keywords.push(reader.text().map_err(Malformed)?);
        }
        let code = reader.text().map_err(Malformed)?;
        Ok(Entry {
            kind,
            keywords,
            code,
        })
    }
}

/// Why a blob entry could not be read.
enum EntryError {
    /// The entry is of another version, whose layout this form does not know.
    Version(i32),
    /// The entry does not hold what its version says.
    Malformed(&'static str),
}

/// Reads the integers and texts of a blob entry.
struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn int(&mut self) -> Option<i32> {
        let value = read_i32(self.data, self.at)?;
        self.at += 4;
        Some(value)
    }

    /// A length, then that many bytes of UTF-8, then padding up to a multiple of 4 bytes.
    fn text(&mut self) -> Result<String, &'static str> {
        let length = self.int().ok_or("cut short")?;
        let bytes = usize::try_from(length)
            .ok()
            .and_then(|length| self.data.get(self.at..self.at.checked_add(length)?))
            .ok_or("cut short")?;
        self.at = (self.at + bytes.len() + 3) & !3;
        String::from_utf8(bytes.to_vec()).map_err(|_| "text that is not UTF-8")
    }
}

fn read_i32(bytes: &[u8], at: usize) -> Option<i32> {
    let word = bytes.get(at..at.checked_add(4)?)?;
    Some(i32::from_le_bytes(word.try_into().ok()?))
}

/// Splits a program text into its vertex and its fragment stage: the lines between
/// `#ifdef VERTEX` and the `#endif` that closes it, and those between `#ifdef FRAGMENT` and its
/// `#endif`. Outside the two there may be only empty lines.
fn stages(code: &str) -> Result<(String, String), String> {
    if code.contains('\r') {
        return Err("a carriage return in the program text".into());
    }
    let mut vertex = None;
    let mut fragment = None;
    let mut open: Option<(&str, usize, Vec<&str>)> = None;
    for line in code.split('\n') {
        let trimmed = line.trim();
        let Some((stage, depth, lines)) = open.as_mut() else {
            let stage = match trimmed {
                "#ifdef VERTEX" => "vertex",
                "#ifdef FRAGMENT" => "fragment",
                "" => continue,
                _ => return Err("program text outside the vertex and fragment stages".into()),
            };
            let found = if stage == "vertex" {
                &vertex
            } else {
                &fragment
            };
            if found.is_some() {
                return Err(format!("two {stage} stages in one program"));
            }
            open = Some((stage, 0, Vec::new()));
            continue;
        };
        match directive(trimmed) {
            Some(Directive::If) => *depth += 1,
            Some(Directive::EndIf) if *depth == 0 => {
                let text = lines.join("\n");
                if *stage == "vertex" {
                    vertex = Some(text);
                } else {
                    fragment = Some(text);
                }
                open = None;
                continue;
            }
            Some(Directive::EndIf) => *depth -= 1,
            None => {}
        }
        lines.push(line);
    }
    if let Some((stage, ..)) = open {
        return Err(format!("the {stage} stage does not end"));
    }
    match (vertex, fragment) {
        (Some(vertex), Some(fragment)) => Ok((vertex, fragment)),
        _ => Err("a program without a vertex or a fragment stage".into()),
    }
}

/// A preprocessor line that opens or closes a conditional.
enum Directive {
    If,
    EndIf,
}

/// Whether a trimmed line opens a conditional (`#if`, `#ifdef`, `#ifndef`) or closes one.
fn directive(trimmed: &str) -> Option<Directive> {
    let rest = trimmed.strip_prefix('#')?.trim_start();
    if rest.starts_with("if") {
        Some(Directive::If)
    } else if rest.starts_with("endif") {
        Some(Directive::EndIf)
    } else {
        None
    }
}

/// The lists of `m_PlayerSubPrograms` of a program set that are not empty.
fn player_lists(programs: &Value) -> Result<impl Iterator<Item = &[Value]>, ConvertError> {
    let lists = match programs.get("m_PlayerSubPrograms") {
        None => &[][..],
        Some(lists) => lists
            .as_array()
            .ok_or_else(|| malformed("m_PlayerSubPrograms is not an array"))?,
    };
    let lists = lists
        .iter()
        .map(|list| {
            list.as_array()
                .ok_or_else(|| malformed("a list of m_PlayerSubPrograms is not an array"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(lists.into_iter().filter(|list| !list.is_empty()))
}

/// The pairs of the map `tags` of an `m_Tags`.
fn tag_pairs(record: &Value) -> Result<&[(Value, Value)], ConvertError> {
    match record.get("tags") {
        None => Ok(&[]),
        Some(tags) => tags
            .as_map()
            .ok_or_else(|| malformed("m_Tags.tags is not a map")),
    }
}

/// The number of tags in the `m_Tags` of `value`, 0 when it has none.
fn tag_count(value: &Value) -> Result<usize, ConvertError> {
    match value.get("m_Tags") {
        None => Ok(0),
        Some(record) => Ok(tag_pairs(record)?.len()),
    }
}

/// Whether the field `name` holds an array, a map or bytes that are not empty.
fn holds_any(value: &Value, name: &str) -> bool {
    match value.get(name) {
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Map(pairs)) => !pairs.is_empty(),
        Some(Value::Bytes(bytes)) => !bytes.is_empty(),
        _ => false,
    }
}

/// An array of 8-bit integers, which the reader gives as bytes.
fn small_integers(value: &Value, name: &str) -> Result<Vec<u8>, ConvertError> {
    match value {
        Value::Bytes(bytes) => Ok(bytes.clone()),
        Value::Array(items) => items
            .iter()
            .map(|item| item.as_u64().and_then(|v| u8::try_from(v).ok()))
            .collect::<Option<_>>()
            .ok_or_else(|| malformed(format!("{name} is not an array of bytes"))),
        _ => Err(malformed(format!("{name} is not an array of bytes"))),
    }
}

/// A stored value for a message: an integer as its digits.
fn shown(value: &Value) -> String {
    match value {
        Value::Int(v) => v.to_string(),
        Value::UInt(v) => v.to_string(),
        other => format!("{other:?}"),
    }
}

/// Writes integers separated by commas.
fn join_integers<T: std::fmt::Display>(out: &mut String, values: impl Iterator<Item = T>) {
    for (i, value) in values.enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&value.to_string());
    }
}

/// Writes a 32-bit float as the shortest decimal that reads back to it.
fn float(out: &mut String, value: f32) {
    out.push_str(&value.to_string());
}

/// A stored 32-bit float, which must be finite.
fn number(value: &Value) -> Result<f32, ConvertError> {
    let value = value
        .as_f64()
        .ok_or_else(|| malformed("a number is not a floating-point value"))? as f32;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(malformed("a floating-point value is not finite"))
    }
}

/// A stored boolean, or an integer read as one.
fn flag(value: &Value) -> Result<bool, ConvertError> {
    value
        .as_bool()
        .or_else(|| value.as_u64().map(|v| v != 0))
        .ok_or_else(|| malformed("a flag is not a boolean"))
}

fn field<'a>(value: &'a Value, name: &str) -> Result<&'a Value, ConvertError> {
    value
        .get(name)
        .ok_or_else(|| malformed(format!("the field {name} is missing")))
}

fn text<'a>(value: &'a Value, name: &str) -> Result<&'a str, ConvertError> {
    field(value, name)?
        .as_str()
        .ok_or_else(|| malformed(format!("{name} is not a string")))
}

fn integer(value: &Value, name: &str) -> Result<i64, ConvertError> {
    field(value, name)?
        .as_i64()
        .ok_or_else(|| malformed(format!("{name} is not an integer")))
}

fn array<'a>(value: &'a Value, name: &str) -> Result<&'a [Value], ConvertError> {
    field(value, name)?
        .as_array()
        .ok_or_else(|| malformed(format!("{name} is not an array")))
}

fn malformed(message: impl Into<String>) -> ConvertError {
    ConvertError::new("malformed", message)
}
