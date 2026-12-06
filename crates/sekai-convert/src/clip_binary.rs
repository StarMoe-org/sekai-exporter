//! Clip binaries.
//!
//! [`clip_binary`] writes an `AnimationClip` as a clip binary, specified in
//! `docs/spec/clip-binaries.md`: the 32-bit words of its streamed, dense and constant clips as
//! the engine stores them, after a header that gives the bindings and the events. Asset forms
//! whose clips are long or many use it for their members.

use crate::fields::string;
use crate::{Context, ConvertError, Object, Value};

/// The class ID of `AnimationClip`.
const ANIMATION_CLIP: i32 = 74;
/// The class ID of `Transform`, whose bindings take one curve per component of a property.
const TRANSFORM: i32 = 4;
/// The `Transform` attribute of Euler angles, whose `customType` is the order of the rotations.
const EULER: u32 = 4;
/// The largest `customType` of Euler angles: the six orders of the engine's `RotationOrder`.
const LAST_ROTATION_ORDER: i64 = 5;

/// The first bytes of a clip binary.
pub const MAGIC: &[u8; 4] = b"SKCL";
/// The version of the format.
pub const VERSION: u32 = 1;

/// The fields of an `AnimationClip` that its clip binary holds, or that the binary requires to be
/// empty: a document that has the binary beside the clip leaves them out.
pub const HELD_FIELDS: &[&str] = &[
    "m_MuscleClip",
    "m_ClipBindingConstant",
    "m_MuscleClipSize",
    "m_Events",
    "m_RotationCurves",
    "m_CompressedRotationCurves",
    "m_EulerCurves",
    "m_PositionCurves",
    "m_ScaleCurves",
    "m_FloatCurves",
    "m_PPtrCurves",
];
/// The curve lists of the legacy representation, which clips built for the animator leave empty.
const LEGACY_CURVES: &[&str] = &[
    "m_RotationCurves",
    "m_CompressedRotationCurves",
    "m_EulerCurves",
    "m_PositionCurves",
    "m_ScaleCurves",
    "m_FloatCurves",
    "m_PPtrCurves",
];

/// A setting of `m_MuscleClip` and the value that clips made in the editor have.
enum Setting {
    Flag(bool),
    Number(f32),
}

/// The settings of `m_MuscleClip` that only humanoid clips and root motion use, with the one
/// value each that a clip binary accepts.
const FIXED_SETTINGS: &[(&str, Setting)] = &[
    ("m_LoopBlend", Setting::Flag(false)),
    ("m_LoopBlendOrientation", Setting::Flag(false)),
    ("m_LoopBlendPositionY", Setting::Flag(false)),
    ("m_LoopBlendPositionXZ", Setting::Flag(false)),
    ("m_StartAtOrigin", Setting::Flag(true)),
    ("m_KeepOriginalOrientation", Setting::Flag(false)),
    ("m_KeepOriginalPositionY", Setting::Flag(true)),
    ("m_KeepOriginalPositionXZ", Setting::Flag(false)),
    ("m_HeightFromFeet", Setting::Flag(false)),
    ("m_Mirror", Setting::Flag(false)),
    ("m_CycleOffset", Setting::Number(0.0)),
    ("m_OrientationOffsetY", Setting::Number(0.0)),
    ("m_Level", Setting::Number(0.0)),
];

/// What the words of a curve are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValueType {
    /// 32-bit floats.
    Float = 0,
    /// 32-bit signed integers, as their bits.
    Integer = 1,
    /// Positions in `objects`, as 32-bit floats.
    Object = 2,
}

/// The bindings of a clip, by column, as the header writes them.
#[derive(Default)]
struct Bindings {
    path: Vec<u32>,
    attribute: Vec<u32>,
    class_id: Vec<i64>,
    custom_type: Vec<i64>,
    script: Vec<i64>,
    value_type: Vec<u8>,
}

/// The clip binary of the `AnimationClip` `object`.
pub fn clip_binary(object: &Object, cx: &dyn Context) -> Result<Vec<u8>, ConvertError> {
    if object.class_id != ANIMATION_CLIP {
        return Err(malformed(format!(
            "{} is not an AnimationClip",
            object.class
        )));
    }
    let fields = &object.fields;
    let name = field(fields, "m_Name")?
        .as_str()
        .ok_or_else(|| malformed("m_Name is not a string"))?;
    if flag(fields, "m_Legacy")? {
        return Err(unsupported("a legacy clip"));
    }
    if flag(fields, "m_Compressed")? {
        return Err(unsupported("a compressed clip"));
    }
    if flag(fields, "m_HasMotionFloatCurves")? {
        return Err(unsupported("a humanoid clip: it has motion float curves"));
    }
    let wrap_mode = integer(field(fields, "m_WrapMode")?, "m_WrapMode")?;
    if wrap_mode != 0 {
        return Err(unsupported(format!("the wrap mode {wrap_mode}")));
    }
    for list in LEGACY_CURVES {
        if fields
            .get(list)
            .and_then(Value::as_array)
            .is_some_and(|items| !items.is_empty())
        {
            return Err(unsupported(format!("{list} is not empty")));
        }
    }
    let binding_constant = field(fields, "m_ClipBindingConstant")?;
    let objects = match binding_constant.get("pptrCurveMapping") {
        None => 0,
        Some(mapping) => {
            let mapping = mapping
                .as_array()
                .ok_or_else(|| malformed("pptrCurveMapping is not an array"))?;
            for reference in mapping {
                let reference = reference.as_pptr().ok_or_else(|| {
                    malformed("pptrCurveMapping holds a value that is not a reference")
                })?;
                if reference.path_id != 0 {
                    return Err(unsupported(
                        "an object reference curve that refers to an object",
                    ));
                }
            }
            mapping.len()
        }
    };
    let muscle = field(fields, "m_MuscleClip")?;
    check_settings(muscle)?;

    let mut scripts: Vec<String> = Vec::new();
    let mut bindings = Bindings::default();
    let mut types = Vec::new();
    for binding in array(binding_constant, "genericBindings")? {
        let (value_type, width) = read_binding(object, binding, cx, &mut scripts, &mut bindings)?;
        types.extend(std::iter::repeat_n(value_type, width));
    }

    let data = field(field(muscle, "m_Clip")?, "data")?;
    let streamed = field(data, "m_StreamedClip")?;
    let dense = field(data, "m_DenseClip")?;
    let constant = array(field(data, "m_ConstantClip")?, "data")?;
    let continuous = count(field(streamed, "curveCount")?, "curveCount")?;
    let discrete = match streamed.get("discreteCurveCount") {
        None => 0,
        Some(value) => count(value, "discreteCurveCount")?,
    };
    let streamed_curves = continuous
        .checked_add(discrete)
        .ok_or_else(|| malformed("the streamed clip has too many curves"))?;
    let dense_curves = count(field(dense, "m_CurveCount")?, "m_CurveCount")?;
    let frames = count(field(dense, "m_FrameCount")?, "m_FrameCount")?;
    let samples = array(dense, "m_SampleArray")?;
    if frames.checked_mul(dense_curves) != Some(samples.len()) {
        return Err(malformed("the dense sample array has the wrong length"));
    }
    // The counts are stored as 32-bit integers, which a 32-bit `usize` cannot always add.
    let total = streamed_curves
        .checked_add(dense_curves)
        .and_then(|curves| curves.checked_add(constant.len()));
    if total != Some(types.len()) {
        return Err(malformed(format!(
            "{} curves for bindings that take {}",
            total.map_or_else(|| "too many".to_owned(), |total| total.to_string()),
            types.len()
        )));
    }
    for (curve, &value_type) in types.iter().enumerate() {
        let is_discrete = (continuous..streamed_curves).contains(&curve);
        let is_constant = curve >= streamed_curves + dense_curves;
        let allowed = if value_type == ValueType::Float {
            !is_discrete
        } else {
            is_discrete || is_constant
        };
        if !allowed {
            return Err(unsupported(format!(
                "curve {curve} of value type {} is {}",
                value_type as u8,
                if is_discrete {
                    "discrete"
                } else if curve < continuous {
                    "streamed"
                } else {
                    "dense"
                }
            )));
        }
    }

    let streamed_words = array(streamed, "data")?
        .iter()
        .map(|word| {
            word.as_u64()
                .and_then(|word| u32::try_from(word).ok())
                .ok_or_else(|| malformed("a streamed word is not a 32-bit unsigned integer"))
        })
        .collect::<Result<Vec<u32>, _>>()?;
    check_streamed(&streamed_words, &types, streamed_curves)?;
    let dense_words = float_words(
        samples,
        &types,
        streamed_curves,
        dense_curves,
        "dense sample",
    )?;
    let constant_words = float_words(
        constant,
        &types,
        streamed_curves + dense_curves,
        constant.len(),
        "constant",
    )?;

    let mut header = String::new();
    header.push_str(r#"{"name":"#);
    string(&mut header, name);
    header.push_str(r#","sample_rate":"#);
    float(
        &mut header,
        number(field(fields, "m_SampleRate")?, "m_SampleRate")?,
    );
    header.push_str(r#","start_time":"#);
    float(
        &mut header,
        number(field(muscle, "m_StartTime")?, "m_StartTime")?,
    );
    header.push_str(r#","stop_time":"#);
    float(
        &mut header,
        number(field(muscle, "m_StopTime")?, "m_StopTime")?,
    );
    header.push_str(r#","loop":"#);
    boolean(&mut header, flag(muscle, "m_LoopTime")?);
    header.push_str(r#","root_transform":"#);
    boolean(&mut header, flag(fields, "m_HasGenericRootTransform")?);
    header.push_str(&format!(
        r#","streamed":{{"words":{},"curves":{continuous},"discrete_curves":{discrete}}}"#,
        streamed_words.len()
    ));
    header.push_str(&format!(
        r#","dense":{{"words":{},"curves":{dense_curves},"frames":{frames},"sample_rate":"#,
        dense_words.len()
    ));
    float(
        &mut header,
        number(field(dense, "m_SampleRate")?, "the dense sample rate")?,
    );
    header.push_str(r#","begin_time":"#);
    float(
        &mut header,
        number(field(dense, "m_BeginTime")?, "the dense begin time")?,
    );
    let constants = constant_words.len();
    header.push_str(&format!(
        r#"}},"constant":{{"words":{constants},"curves":{constants}}},"scripts":["#
    ));
    for (i, script) in scripts.iter().enumerate() {
        if i > 0 {
            header.push(',');
        }
        string(&mut header, script);
    }
    header.push_str(r#"],"bindings":{"path":"#);
    list(&mut header, &bindings.path);
    header.push_str(r#","attribute":"#);
    list(&mut header, &bindings.attribute);
    header.push_str(r#","class_id":"#);
    list(&mut header, &bindings.class_id);
    header.push_str(r#","custom_type":"#);
    list(&mut header, &bindings.custom_type);
    header.push_str(r#","script":"#);
    list(&mut header, &bindings.script);
    header.push_str(r#","value_type":"#);
    list(&mut header, &bindings.value_type);
    header.push_str(r#"},"objects":["#);
    header.push_str(&vec!["null"; objects].join(","));
    header.push_str(r#"],"events":["#);
    if let Some(events) = fields.get("m_Events") {
        let events = events
            .as_array()
            .ok_or_else(|| malformed("m_Events is not an array"))?;
        for (i, event) in events.iter().enumerate() {
            if i > 0 {
                header.push(',');
            }
            write_event(&mut header, event)?;
        }
    }
    header.push_str("]}");

    let mut header = header.into_bytes();
    header.resize(header.len().next_multiple_of(4), b' ');
    let words = streamed_words.len() + dense_words.len() + constant_words.len();
    let length = |n: usize, what: &str| {
        u32::try_from(n).map_err(|_| malformed(format!("the {what} is too long")))
    };
    let mut out = Vec::with_capacity(16 + header.len() + 4 * words);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&length(header.len(), "header")?.to_le_bytes());
    out.extend_from_slice(&length(words, "clip")?.to_le_bytes());
    out.extend_from_slice(&header);
    for word in streamed_words
        .iter()
        .chain(&dense_words)
        .chain(&constant_words)
    {
        out.extend_from_slice(&word.to_le_bytes());
    }
    Ok(out)
}

/// Checks the settings of `m_MuscleClip` that only humanoid clips and root motion use.
fn check_settings(muscle: &Value) -> Result<(), ConvertError> {
    for (name, expected) in FIXED_SETTINGS {
        let value = muscle
            .get(name)
            .ok_or_else(|| malformed(format!("the field {name} is missing")))?;
        let same = match expected {
            Setting::Flag(expected) => stored_flag(value).is_some_and(|v| v == *expected),
            Setting::Number(expected) => value.as_f64().is_some_and(|v| v == f64::from(*expected)),
        };
        if !same {
            return Err(unsupported(format!(
                "{name} is not the value of an editor clip"
            )));
        }
    }
    if let Some(indices) = muscle.get("m_IndexArray") {
        let indices = indices
            .as_array()
            .ok_or_else(|| malformed("m_IndexArray is not an array"))?;
        if indices.iter().any(|index| index.as_i64() != Some(-1)) {
            return Err(unsupported("a humanoid clip: it has muscle curves"));
        }
    }
    if muscle
        .get("m_ValueArrayReferencePose")
        .and_then(|pose| {
            pose.as_array()
                .map(<[Value]>::len)
                .or(pose.as_bytes().map(<[u8]>::len))
        })
        .is_some_and(|len| len > 0)
    {
        return Err(unsupported("a humanoid clip: it has a reference pose"));
    }
    let start = field(muscle, "m_StartX")?;
    let component = |part: &str, axis: &str| -> Result<f64, ConvertError> {
        field(field(start, part)?, axis)?
            .as_f64()
            .ok_or_else(|| malformed("m_StartX holds a value that is not a number"))
    };
    let identity = [
        ("t", "x", 0.0),
        ("t", "y", 0.0),
        ("t", "z", 0.0),
        ("q", "x", 0.0),
        ("q", "y", 0.0),
        ("q", "z", 0.0),
        ("q", "w", 1.0),
        ("s", "x", 1.0),
        ("s", "y", 1.0),
        ("s", "z", 1.0),
    ];
    for (part, axis, expected) in identity {
        if component(part, axis)? != expected {
            return Err(unsupported("a start transform that is not the identity"));
        }
    }
    Ok(())
}

/// Reads one entry of `genericBindings` into `bindings`, adding its script to `scripts`, and gives
/// its value type and the number of curves it takes.
fn read_binding(
    clip: &Object,
    binding: &Value,
    cx: &dyn Context,
    scripts: &mut Vec<String>,
    bindings: &mut Bindings,
) -> Result<(ValueType, usize), ConvertError> {
    if optional_flag(binding, "isSerializeReferenceCurve")? {
        return Err(unsupported("a serialized-reference curve"));
    }
    let is_object = optional_flag(binding, "isPPtrCurve")?;
    let is_integer = optional_flag(binding, "isIntCurve")?;
    let value_type = match (is_object, is_integer) {
        (true, true) => {
            return Err(unsupported(
                "a curve that is both an integer and an object reference",
            ));
        }
        (true, false) => ValueType::Object,
        (false, true) => ValueType::Integer,
        (false, false) => ValueType::Float,
    };
    let class_id = integer(field(binding, "typeID")?, "typeID")?;
    let attribute = unsigned(field(binding, "attribute")?, "attribute")?;
    let custom_type = integer(field(binding, "customType")?, "customType")?;
    let width = if class_id == i64::from(TRANSFORM) {
        let width = match attribute {
            1 | 3 | EULER => 3,
            2 => 4,
            _ => {
                return Err(unsupported(format!(
                    "a Transform binding has the attribute {attribute}"
                )));
            }
        };
        if value_type != ValueType::Float {
            return Err(unsupported("a Transform curve that is not of floats"));
        }
        if attribute == EULER && !(0..=LAST_ROTATION_ORDER).contains(&custom_type) {
            return Err(unsupported(format!(
                "Euler angles in the rotation order {custom_type}"
            )));
        }
        width
    } else {
        1
    };
    let reference = field(binding, "script")?
        .as_pptr()
        .ok_or_else(|| malformed("a binding's script is not a reference"))?;
    let script = if cx.engine_object(clip.id, reference)?.is_some() {
        return Err(unsupported("a binding to a script of the engine"));
    } else {
        match cx.resolve(clip.id, reference)? {
            None => -1,
            Some(id) => {
                let name = script_name(&cx.object(id)?.fields)?;
                let index = match scripts.iter().position(|known| *known == name) {
                    Some(index) => index,
                    None => {
                        scripts.push(name);
                        scripts.len() - 1
                    }
                };
                i64::try_from(index).map_err(|_| malformed("too many scripts"))?
            }
        }
    };
    bindings
        .path
        .push(unsigned(field(binding, "path")?, "path")?);
    bindings.attribute.push(attribute);
    bindings.class_id.push(class_id);
    bindings.custom_type.push(custom_type);
    bindings.script.push(script);
    bindings.value_type.push(value_type as u8);
    Ok((value_type, width))
}

/// Checks the frames of the streamed clip: their structure, that their times increase, that
/// each key names a streamed curve, and that the coefficients of a curve of floats are finite.
fn check_streamed(
    words: &[u32],
    types: &[ValueType],
    streamed_curves: usize,
) -> Result<(), ConvertError> {
    let mut at = 0;
    let mut previous = f32::NEG_INFINITY;
    while at < words.len() {
        let [time, keys] = words
            .get(at..at + 2)
            .and_then(|header| <[u32; 2]>::try_from(header).ok())
            .ok_or_else(|| malformed("a streamed frame is cut short"))?;
        let time = f32::from_bits(time);
        at += 2;
        let end = usize::try_from(keys)
            .ok()
            .and_then(|keys| keys.checked_mul(5))
            .and_then(|length| at.checked_add(length))
            .filter(|&end| end <= words.len())
            .ok_or_else(|| malformed("a streamed frame is cut short"))?;
        if time == f32::INFINITY && keys == 0 && end == words.len() {
            break;
        }
        if !time.is_finite() || time <= previous {
            return Err(malformed("streamed frame times do not increase"));
        }
        previous = time;
        for &[curve, a, b, c, d] in words[at..end].as_chunks::<5>().0 {
            let curve = usize::try_from(curve)
                .ok()
                .filter(|&curve| curve < streamed_curves)
                .ok_or_else(|| malformed("a streamed key names a curve that does not exist"))?;
            if types[curve] == ValueType::Float
                && ![a, b, c, d].iter().all(|&c| f32::from_bits(c).is_finite())
            {
                return Err(malformed("a streamed coefficient is not finite"));
            }
        }
        at = end;
    }
    Ok(())
}

/// The words of the dense samples or the constants `values`, the stored bits of each 32-bit
/// float. Value `i` belongs to curve `first_curve + i % curves`; a value of a curve of floats must
/// be finite.
fn float_words(
    values: &[Value],
    types: &[ValueType],
    first_curve: usize,
    curves: usize,
    what: &str,
) -> Result<Vec<u32>, ConvertError> {
    values
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let bits = value
                .as_f32_bits()
                .ok_or_else(|| malformed(format!("{what} {i} is not a floating-point value")))?;
            let curve = first_curve + i % curves.max(1);
            if types[curve] == ValueType::Float && !f32::from_bits(bits).is_finite() {
                return Err(malformed(format!("{what} {i} is not finite")));
            }
            Ok(bits)
        })
        .collect()
}

/// Writes one entry of `m_Events`.
fn write_event(out: &mut String, event: &Value) -> Result<(), ConvertError> {
    if field(event, "objectReferenceParameter")?
        .as_pptr()
        .is_some_and(|reference| reference.path_id != 0)
    {
        return Err(unsupported("an event has an object parameter"));
    }
    let text = |name: &str| {
        field(event, name)?
            .as_str()
            .ok_or_else(|| malformed(format!("{name} is not a string")))
    };
    out.push_str(r#"{"time":"#);
    float(out, number(field(event, "time")?, "an event time")?);
    out.push_str(r#","function":"#);
    string(out, text("functionName")?);
    out.push_str(r#","data":"#);
    string(out, text("data")?);
    out.push_str(r#","float":"#);
    float(
        out,
        number(
            field(event, "floatParameter")?,
            "the float parameter of an event",
        )?,
    );
    let int = integer(field(event, "intParameter")?, "intParameter")?;
    out.push_str(&format!(r#","int":{int}}}"#));
    Ok(())
}

/// The full name of a `MonoScript`, as [`crate::script_name`] writes it.
fn script_name(script: &Value) -> Result<String, ConvertError> {
    let text = |name: &str| {
        field(script, name)?
            .as_str()
            .ok_or_else(|| malformed(format!("{name} is not a string")))
    };
    Ok(crate::script_name(
        text("m_AssemblyName")?,
        text("m_Namespace")?,
        text("m_ClassName")?,
    ))
}

/// Writes a finite 32-bit float as the shortest decimal that reads back to it.
fn float(out: &mut String, value: f32) {
    out.push_str(&value.to_string());
}

fn boolean(out: &mut String, value: bool) {
    out.push_str(if value { "true" } else { "false" });
}

/// Writes a list of integers.
fn list<T: ToString>(out: &mut String, values: &[T]) {
    out.push('[');
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&value.to_string());
    }
    out.push(']');
}

fn field<'a>(value: &'a Value, name: &str) -> Result<&'a Value, ConvertError> {
    value
        .get(name)
        .ok_or_else(|| malformed(format!("the field {name} is missing")))
}

fn array<'a>(value: &'a Value, name: &str) -> Result<&'a [Value], ConvertError> {
    field(value, name)?
        .as_array()
        .ok_or_else(|| malformed(format!("{name} is not an array")))
}

/// A stored boolean: a `bool`, or an integer 0 or 1.
fn stored_flag(value: &Value) -> Option<bool> {
    value.as_bool().or_else(|| match value.as_u64() {
        Some(0) => Some(false),
        Some(1) => Some(true),
        _ => None,
    })
}

/// A stored boolean that the clip must have.
fn flag(value: &Value, name: &str) -> Result<bool, ConvertError> {
    stored_flag(field(value, name)?).ok_or_else(|| malformed(format!("{name} is not a boolean")))
}

/// A stored boolean, or `false` when the field is absent.
fn optional_flag(value: &Value, name: &str) -> Result<bool, ConvertError> {
    match value.get(name) {
        None => Ok(false),
        Some(v) => stored_flag(v).ok_or_else(|| malformed(format!("{name} is not a boolean"))),
    }
}

/// A finite stored 32-bit float.
fn number(value: &Value, what: &str) -> Result<f32, ConvertError> {
    let bits = value
        .as_f32_bits()
        .ok_or_else(|| malformed(format!("{what} is not a floating-point value")))?;
    let value = f32::from_bits(bits);
    if value.is_finite() {
        Ok(value)
    } else {
        Err(malformed(format!("{what} is not finite")))
    }
}

fn integer(value: &Value, name: &str) -> Result<i64, ConvertError> {
    value
        .as_i64()
        .ok_or_else(|| malformed(format!("{name} is not an integer")))
}

fn unsigned(value: &Value, name: &str) -> Result<u32, ConvertError> {
    value
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| malformed(format!("{name} is not a 32-bit unsigned integer")))
}

/// A count stored as an integer.
fn count(value: &Value, name: &str) -> Result<usize, ConvertError> {
    value
        .as_u64()
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| malformed(format!("{name} is not a count")))
}

fn malformed(message: impl Into<String>) -> ConvertError {
    ConvertError::new("malformed", message)
}

fn unsupported(message: impl Into<String>) -> ConvertError {
    ConvertError::new("unsupported", message)
}
