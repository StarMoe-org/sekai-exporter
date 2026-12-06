//! The data and the timelines of the music videos.
//!
//! [`MusicVideoData`] produces the `music-video-data` form and [`MusicVideoTimeline`] the
//! `music-video-timeline` form, specified in `docs/spec/music-video.md`.

use sekai_convert::clip_binary::{HELD_FIELDS as CLIP_FIELDS, clip_binary};
use sekai_convert::fields::fields_document;
use sekai_convert::image::Texture;
use sekai_convert::{
    Asset, Context, ConvertError, Converter, Cost, CostClass, Encoders, Member, Object, ObjectId,
    ObjectIndex,
};

use crate::graph::{GraphDocument, Medium, fields_only, file_member};
use crate::roots;

const MATERIAL: i32 = 21;
const TEXTURE_2D: i32 = 28;
const ANIMATION_CLIP: i32 = 74;
const MONO_BEHAVIOUR: i32 = 114;
const TEXTURE_3D: i32 = 117;

/// The fields of a texture whose image is its member.
const TEXTURE_IMAGE_FIELDS: &[&str] = &["image data", "m_StreamData"];
/// The part of a music video whose timeline holds the motions of the performers, which are far
/// the largest.
const CHARACTER_PART: &str = "/character/";
/// The memory of converting the timeline of the performers: the value trees of their clips, some
/// seven million words for five performers and up to eleven performers, with the binaries.
const CHARACTER_TIMELINE_MEMORY: u64 = 1 << 30;
/// The memory of converting the timeline of another part.
const TIMELINE_MEMORY: u64 = 256 << 20;

/// The document of a timeline, with the images of its textures and the binaries of its clips.
const TIMELINE: GraphDocument = GraphDocument {
    format: "music-video-timeline",
    version: 1,
    role: "timeline",
    media,
};

/// The data of a music video: who performs, on what stage, and how it is filmed.
#[derive(Debug, Clone, Copy, Default)]
pub struct MusicVideoData;

impl Converter for MusicVideoData {
    fn name(&self) -> &'static str {
        "music-video-data"
    }

    fn version(&self) -> u32 {
        1
    }

    fn is_root(
        &self,
        object: &ObjectIndex,
        script: Option<&str>,
        container_paths: &[String],
    ) -> bool {
        roots::music_video_data(object, script, container_paths)
    }

    fn convert(&self, root: ObjectId, cx: &dyn Context) -> Result<Option<Asset>, ConvertError> {
        fields_document(root, cx, "data").map(Some)
    }
}

/// The timeline of one part of a music video with every object it reaches.
#[derive(Debug, Clone, Copy, Default)]
pub struct MusicVideoTimeline;

impl Converter for MusicVideoTimeline {
    fn name(&self) -> &'static str {
        "music-video-timeline"
    }

    fn version(&self) -> u32 {
        1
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
        roots::music_video_timeline(object, script, container_paths)
    }

    fn convert(&self, root: ObjectId, cx: &dyn Context) -> Result<Option<Asset>, ConvertError> {
        TIMELINE.asset(root, cx).map(Some)
    }

    fn cost(&self, root: ObjectId, _object: &ObjectIndex, cx: &dyn Context) -> Cost {
        let performers = cx.container(root).is_ok_and(|entries| {
            entries
                .iter()
                .any(|(path, id)| *id == root && path.to_ascii_lowercase().contains(CHARACTER_PART))
        });
        Cost {
            class: CostClass::Heavy,
            memory: if performers {
                CHARACTER_TIMELINE_MEMORY
            } else {
                TIMELINE_MEMORY
            },
        }
    }
}

/// What object `n` of a timeline document has beside its fields: the image of a texture or the
/// binary of a clip. An object of a class the document does not hold fails the asset.
fn media(n: usize, object: &Object, cx: &dyn Context) -> Result<Medium, ConvertError> {
    match object.class_id {
        TEXTURE_2D => {
            let image = Texture.convert(object.id, cx)?;
            let image = image.and_then(|asset| asset.members.into_iter().next());
            Ok(Medium {
                member: image.map(|image| Member {
                    role: format!("texture/{n}"),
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
        MONO_BEHAVIOUR | MATERIAL | TEXTURE_3D => fields_only(n, object, cx),
        _ => Err(ConvertError::new(
            "unsupported",
            format!("a {} in a music video timeline", object.class),
        )),
    }
}
