//! The story view of a region: the assets of the bundles that hold its scenarios, with the
//! episodes built from them, which an update publishes before the other views of the version.
//!
//! The view is a selection of bundles with a state of its own, `<region>-story`, and the target
//! `<region>/story`. Its units are evaluated with every converter, so their records are those an
//! update of the whole version gives them, and the update of the assets that follows takes them
//! instead of fetching and converting their bundles again.

use sekai_game::cdn::Region;
use sha2::{Digest, Sha256};

/// The bundles of a story view whose configuration names none: the prefixes of the bundles in
/// which the `episode` form looks for the scenario of an episode (its specification, section 3),
/// with the bundles they depend on.
pub(super) const SCENARIO_BUNDLES: [&str; 7] = [
    "character/member/",
    "character/member_scenario/",
    "event_story/",
    "scenario/actionset/",
    "scenario/special/",
    "scenario/tutorial_story",
    "scenario/unitstory/",
];

/// The part of the identity of an evaluation that names the bundles of a story view.
pub(super) const PART: &str = "story";

/// The prefixes of the bundles of the story view of the region `name`, as `region` configures
/// it, or `None` when it has no story view. Fails when the configuration gives no prefix or an
/// empty one, either of which would select every bundle.
pub(super) fn prefixes(name: &str, region: &Region) -> Result<Option<Vec<String>>, String> {
    let Some(story) = &region.story else {
        return Ok(None);
    };
    let prefixes = match &story.only {
        Some(only) => only.clone(),
        None => SCENARIO_BUNDLES.map(str::to_owned).to_vec(),
    };
    if prefixes.is_empty() || prefixes.iter().any(String::is_empty) {
        return Err(format!(
            "{name}: the story view names no bundles; give it prefixes that are not empty"
        ));
    }
    Ok(Some(prefixes))
}

/// The identity of the story view of `prefixes`, as the part [`PART`] of the identity of its
/// evaluation: other prefixes publish the view again.
pub(super) fn identity(prefixes: &[String]) -> String {
    let mut text = String::from("story 1\n");
    for prefix in prefixes {
        text.push_str(prefix);
        text.push('\n');
    }
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(story: &str) -> Region {
        let config =
            format!(r#"{{"regions": {{"a": {{"kind": "dir", "directory": "d"{story}}}}}}}"#);
        Region::load("a", &config).unwrap()
    }

    #[test]
    fn a_story_view_holds_the_scenario_bundles_unless_it_names_others() {
        assert_eq!(prefixes("a", &region("")).unwrap(), None);
        let chosen = prefixes("a", &region(r#", "story": {}"#)).unwrap().unwrap();
        assert_eq!(chosen, SCENARIO_BUNDLES);
        let named = prefixes("a", &region(r#", "story": {"only": ["x/"]}"#));
        assert_eq!(named.unwrap().unwrap(), ["x/"]);
    }

    #[test]
    fn a_story_view_that_would_select_every_bundle_is_an_error() {
        for only in [r#"[]"#, r#"["x/", ""]"#] {
            let story = format!(r#", "story": {{"only": {only}}}"#);
            assert!(prefixes("a", &region(&story)).is_err(), "{only}");
        }
    }

    #[test]
    fn other_prefixes_give_another_identity() {
        let one = identity(&["a/".to_owned()]);
        assert_eq!(one, identity(&["a/".to_owned()]));
        assert_ne!(one, identity(&["b/".to_owned()]));
        assert_ne!(one, identity(&["a/".to_owned(), "b/".to_owned()]));
    }
}
