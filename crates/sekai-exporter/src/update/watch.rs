//! Keeping the sites of regions up to date: `update --watch`.

use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};
use std::{fs, io};

use sekai_catalog::MemoryHoldings;

use super::journal::journaled;
use super::site::Site;
use super::{Options, Run, configuration, export_version, look_all, region_of, update_story};
use crate::bucket::Bucket;
use crate::monitor::Monitor;

/// The longest a region waits after updates that failed in a row.
const LONGEST_WAIT: Duration = Duration::from_secs(86_400);

/// Looks at each region of `options` every `interval`, and updates the ones whose version
/// changed, one after another. Returns only when the configuration or its bucket cannot be
/// opened; a region that fails is looked at again later, as [`Watched::after`] says, and a
/// story view that fails is updated again later, as [`Watched::after_story`] says.
pub(super) fn watch(options: &Options, interval: Duration) -> Result<bool, lexopt::Error> {
    let config = configuration(options)?;
    let bucket = Bucket::open(&config, options.secrets.as_deref())?;
    let site = bucket
        .as_ref()
        .map_or_else(|| Site::local(&options.output), Site::Bucket);
    let mut regions: Vec<Watched<'_>> = options
        .regions
        .iter()
        .map(|region| Watched::new(region))
        .collect();
    // An update that a stopped process left behind leaves its downloads now, not at the next
    // change of its region.
    if bucket.is_some() {
        for region in &options.regions {
            let work = options.output.join(region);
            empty(&work, options.client).map_err(|e| format!("{}: {e}", work.display()))?;
        }
    }
    let every = interval.as_secs();
    println!("watching {} every {every} s", options.regions.join(" "));
    loop {
        let round = Instant::now();
        for watched in regions.iter_mut().filter(|watched| watched.due <= round) {
            let story_due = watched.story_due <= round;
            let kept = keep(options, watched.region, &config, &site, story_due);
            let now = Instant::now();
            watched.after(kept.region, interval, now);
            watched.after_story(kept.story, interval, now);
        }
        thread::sleep(interval.saturating_sub(round.elapsed()));
    }
}

/// Why keeping a region up to date failed.
#[derive(Debug)]
enum Failure {
    /// Its current version could not be looked up, as while the game is down for maintenance
    /// (HTTP 503) or when the app version that the configuration and its feed give is too old
    /// (HTTP 426). Nothing was downloaded, so looking again costs only another lookup.
    Look(String),
    /// Its update to the current version failed or did not complete. Trying again downloads again
    /// what the update needs, which can be tens of gigabytes.
    Update(String),
}

/// What keeping a region up to date gave.
struct Kept {
    /// What became of the region: of the update of its assets, or of the lookup of its version.
    region: Result<(), Failure>,
    /// Whether the update of its story view completed, when there was one.
    story: Option<bool>,
}

/// Brings `region` up to its current version at `site` when it changed, and its story view
/// when it has one and `story_due`: the current version is looked up once and compared with the
/// last one of each.
///
/// With a bucket, the update works in `<output>/<region>`, which is emptied before and after it
/// but for what [`KEPT`] names, so that nothing else builds up from one update to the next, and
/// each bundle leaves it as soon as the evaluation is done with it. The metrics of the last
/// update of the region are kept in `<output>/<region>.metrics.jsonl`.
fn keep(options: &Options, region: &str, config: &str, site: &Site<'_>, story_due: bool) -> Kept {
    let scratch = matches!(site, Site::Bucket(_));
    let work = if scratch {
        options.output.join(region)
    } else {
        options.output.clone()
    };
    let run = Run {
        options,
        region,
        work: &work,
        scratch,
        story: None,
    };
    let looked_up = |failure| Kept {
        region: Err(Failure::Look(failure)),
        story: None,
    };
    let configured = region_of(&run, config).and_then(|region| run.story_of(&region));
    let prefixes = match configured {
        Ok(prefixes) => prefixes.filter(|_| story_due),
        Err(e) => return looked_up(e),
    };
    let story_view = prefixes.as_deref().map(|prefixes| run.of_story(prefixes));
    let runs: Vec<&Run<'_>> = std::iter::once(&run).chain(story_view.as_ref()).collect();
    let looked = match look_all(&runs, config, site) {
        Ok(looked) => looked,
        Err(e) => return looked_up(e),
    };
    let mut assets = false;
    let mut story = None;
    for (changed, looked) in runs.iter().zip(looked) {
        let Some(change) = looked.change else {
            continue;
        };
        println!("{} {} {change}", changed.state_key(), looked.version);
        if changed.story.is_some() {
            story = Some(*changed);
        } else {
            assets = true;
        }
    }
    if !assets && story.is_none() {
        return Kept {
            region: Ok(()),
            story: None,
        };
    }
    let incomplete = || Failure::Update("the update did not complete".to_owned());
    match update(&run, story, assets, config, site) {
        Ok(updated) => Kept {
            region: match updated.assets {
                Some(false) => Err(incomplete()),
                Some(true) | None => Ok(()),
            },
            story: updated.story,
        },
        // The failure is the region's when its assets were to be updated, else the story view's.
        Err(e) if assets => Kept {
            region: Err(Failure::Update(e)),
            story: None,
        },
        Err(e) => {
            eprintln!("{}: {e}", story.map_or_else(String::new, Run::state_key));
            Kept {
                region: Ok(()),
                story: Some(false),
            }
        }
    }
}

/// What an update of a region did: whether the update of its assets, and that of its story view,
/// completed, when there was one.
#[derive(Debug, Default)]
struct Updated {
    assets: Option<bool>,
    story: Option<bool>,
}

/// Updates at `site` the story view of `story` when it is given and then, when `assets`, the
/// assets of the region of `run`, as [`keep`] says, both while the site is held once. A failure
/// of the story view does not stop the update of the assets.
fn update(
    run: &Run<'_>,
    story: Option<&Run<'_>>,
    assets: bool,
    config: &str,
    site: &Site<'_>,
) -> Result<Updated, String> {
    let (options, region, work, scratch) = (run.options, run.region, run.work, run.scratch);
    let emptied = |e: io::Error| format!("{}: {e}", work.display());
    if scratch {
        empty(work, options.client).map_err(emptied)?;
    } else {
        fs::create_dir_all(work).map_err(emptied)?;
    }
    let metrics = options.output.join(format!("{region}.metrics.jsonl"));
    let mut updated = Updated::default();
    let held = site.while_held(&format!("watch {region}"), || {
        Monitor::watch(&metrics, |monitor| {
            let requests = site.requests(options.threads);
            // The journal is closed only once both are at their current version.
            journaled(site, MemoryHoldings::default(), requests, |journal| {
                if let Some(story) = story {
                    let region = region_of(story, config)?;
                    let completed = update_story(story, region, site, journal, monitor);
                    updated.story = Some(completed);
                }
                if assets {
                    let region = region_of(run, config)?;
                    let outcome = export_version(run, region, site, journal, monitor)?;
                    updated.assets = Some(outcome.succeeded());
                }
                let completed = updated.assets != Some(false) && updated.story != Some(false);
                Ok::<_, lexopt::Error>(completed)
            })
        })
    });
    if scratch {
        empty(work, options.client).map_err(emptied)?;
    }
    let held = held?.map_err(|e| format!("{}: {e}", metrics.display()))?;
    held.map_err(|e| e.to_string())?;
    Ok(updated)
}

/// What the work directory of a watching update with a bucket keeps from one update to the next:
/// the catalog, which knows the SHA-256 of each bundle the updates fetched under its declared
/// hash, and the indexes of those bundles, by that SHA-256. With both, a new form evaluates again
/// only the units that have its roots, instead of every unit. Each is a cache that the update
/// checks as it opens it, and removing them costs only one update that evaluates every unit.
///
/// An index depends only on the bytes of its bundle when the run has no class layouts, as an
/// update of assets has none. An update of a client package reads its bundles with the layouts
/// of the app, which can change while the bundles do not, so it keeps only the catalog
/// ([`CLIENT_KEPT`]).
const KEPT: [&str; 2] = ["catalog.redb", "indexes.redb"];

/// What the work directory of a watching update of a client package keeps.
const CLIENT_KEPT: [&str; 1] = ["catalog.redb"];

/// The file of the work directory that names the layout of what it keeps, [`LAYOUT`].
const LAYOUT_FILE: &str = "kept";

/// The layout of what the work directory of an update of assets keeps. A work directory that
/// names another one, or none, keeps nothing, so that a new layout never takes what an earlier
/// one left for its own.
///
/// Raise it, and [`CLIENT_LAYOUT`] with it, whenever what a kept file means changes even where
/// its tables do not: what the catalog records for a bundle (its SHA-256 after deobfuscation, or
/// the files it holds) or what an index holds without a new `index_record::FORMAT`.
const LAYOUT: &str = "1";

/// The layout of what the work directory of an update of a client package keeps. It differs
/// from [`LAYOUT`], so that neither kind of update takes what the other left.
const CLIENT_LAYOUT: &str = "1 client";

/// Empties the work directory `work` of a watching update, of a client package when `client`,
/// which it creates when there is none, but for the files that [`KEPT`] or [`CLIENT_KEPT`] names,
/// while it names the current [`LAYOUT`] or [`CLIENT_LAYOUT`]. Afterwards it names that layout.
fn empty(work: &Path, client: bool) -> io::Result<()> {
    let (layout, kept): (&str, &[&str]) = if client {
        (CLIENT_LAYOUT, &CLIENT_KEPT)
    } else {
        (LAYOUT, &KEPT)
    };
    fs::create_dir_all(work)?;
    let named = work.join(LAYOUT_FILE);
    let current = fs::read(&named).is_ok_and(|named| named == layout.as_bytes());
    for entry in fs::read_dir(work)? {
        let entry = entry?;
        let name = entry.file_name();
        let file = entry.file_type()?.is_file();
        let keeps = current && file && (name == LAYOUT_FILE || kept.iter().any(|k| name == *k));
        if keeps {
            continue;
        }
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    if !current {
        fs::write(&named, layout)?;
    }
    Ok(())
}

/// A region that `update --watch` keeps up to date, and when it is looked at next.
struct Watched<'o> {
    region: &'o str,
    /// How many updates of the region failed since it was last at its current version. A lookup
    /// that fails in between neither counts nor resets it.
    failures: u32,
    due: Instant,
    /// How many updates of the story view of the region failed since one last completed.
    story_failures: u32,
    /// When the story view is updated next, if it changed.
    story_due: Instant,
}

impl<'o> Watched<'o> {
    fn new(region: &'o str) -> Self {
        let now = Instant::now();
        Self {
            region,
            failures: 0,
            due: now,
            story_failures: 0,
            story_due: now,
        }
    }

    /// Takes what keeping the region up to date gave at `now`.
    ///
    /// A region at its current version is looked at again in the next round, and so is one whose
    /// current version could not be looked up: a lookup downloads nothing, so the watch looks
    /// again at its own pace until the game is back or the version is out. After updates that
    /// failed in a row, the region waits the interval doubled once for each of them, up to a day,
    /// since each update downloads again what it needs.
    fn after(&mut self, kept: Result<(), Failure>, interval: Duration, now: Instant) {
        match kept {
            Ok(()) => {
                self.failures = 0;
                self.due = now;
            }
            Err(Failure::Look(failure)) => {
                self.due = now;
                eprintln!(
                    "{}: {failure}; looking again in the next round",
                    self.region
                );
            }
            Err(Failure::Update(failure)) => {
                self.failures += 1;
                let wait = doubled(interval, self.failures);
                self.due = now + wait;
                eprintln!(
                    "{}: {failure}; looking again in {} s",
                    self.region,
                    wait.as_secs()
                );
            }
        }
    }

    /// Takes whether the update of the story view of the region completed at `now`, when there
    /// was one. After updates of it that failed in a row, the story view waits as the region
    /// does after failed updates, while the region itself is looked at as [`Watched::after`]
    /// says: a story view that keeps failing never holds back the assets of its region.
    fn after_story(&mut self, completed: Option<bool>, interval: Duration, now: Instant) {
        match completed {
            None => {}
            Some(true) => {
                self.story_failures = 0;
                self.story_due = now;
            }
            Some(false) => {
                self.story_failures += 1;
                let wait = doubled(interval, self.story_failures);
                self.story_due = now + wait;
                eprintln!(
                    "{}-story: the update of the story view did not complete; trying again in {} s",
                    self.region,
                    wait.as_secs()
                );
            }
        }
    }
}

/// How long to wait after `failures` updates that failed in a row: `interval` doubled once for
/// each of them, up to a day.
fn doubled(interval: Duration, failures: u32) -> Duration {
    interval
        .saturating_mul(1 << failures.min(16))
        .min(LONGEST_WAIT)
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};
    use std::path::PathBuf;

    use super::*;

    /// The names of the entries of `directory`, sorted.
    fn names(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// A work directory as an update leaves it: the catalog, the indexes, the downloads, the
    /// store, a catalog set aside as damaged and the ledger.
    fn worked(name: &str) -> std::path::PathBuf {
        let work = std::env::temp_dir().join(format!("sekai-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&work);
        for directory in ["inputs/ab", "store/cd"] {
            fs::create_dir_all(work.join(directory)).unwrap();
            fs::write(work.join(directory).join("file"), b"bytes").unwrap();
        }
        for file in KEPT
            .into_iter()
            .chain(["catalog.redb.corrupt", "ledger.jsonl"])
        {
            fs::write(work.join(file), b"bytes").unwrap();
        }
        work
    }

    #[test]
    fn a_work_directory_keeps_only_the_catalog_and_the_indexes_of_its_layout() {
        let work = worked("watch-empty");
        // A directory that names no layout, as an earlier exporter left it, keeps nothing.
        empty(&work, false).unwrap();
        assert_eq!(names(&work), [LAYOUT_FILE]);

        let work = worked("watch-empty");
        fs::write(work.join(LAYOUT_FILE), LAYOUT).unwrap();
        empty(&work, false).unwrap();
        assert_eq!(names(&work), ["catalog.redb", "indexes.redb", LAYOUT_FILE]);
        empty(&work, false).unwrap();
        assert_eq!(names(&work), ["catalog.redb", "indexes.redb", LAYOUT_FILE]);

        // Another layout keeps nothing either.
        fs::write(work.join(LAYOUT_FILE), "0").unwrap();
        empty(&work, false).unwrap();
        assert_eq!(names(&work), [LAYOUT_FILE]);
        assert_eq!(fs::read(work.join(LAYOUT_FILE)).unwrap(), LAYOUT.as_bytes());
        fs::remove_dir_all(&work).unwrap();

        // A directory that is not there is made.
        empty(&work, false).unwrap();
        assert_eq!(names(&work), [LAYOUT_FILE]);
        fs::remove_dir_all(&work).unwrap();
    }

    #[test]
    fn a_work_directory_of_a_client_package_keeps_no_indexes() {
        let work = worked("watch-empty-client");
        fs::write(work.join(LAYOUT_FILE), CLIENT_LAYOUT).unwrap();
        // The indexes of a client package depend on the class layouts of the app, which can
        // change while its bundles do not.
        empty(&work, true).unwrap();
        assert_eq!(names(&work), ["catalog.redb", LAYOUT_FILE]);
        fs::write(work.join("indexes.redb"), b"bytes").unwrap();
        empty(&work, true).unwrap();
        assert_eq!(names(&work), ["catalog.redb", LAYOUT_FILE]);

        // An update of assets does not take what an update of a client package left, nor the
        // other way round.
        fs::write(work.join("indexes.redb"), b"bytes").unwrap();
        empty(&work, false).unwrap();
        assert_eq!(names(&work), [LAYOUT_FILE]);
        assert_eq!(fs::read(work.join(LAYOUT_FILE)).unwrap(), LAYOUT.as_bytes());
        for file in KEPT {
            fs::write(work.join(file), b"bytes").unwrap();
        }
        empty(&work, true).unwrap();
        assert_eq!(names(&work), [LAYOUT_FILE]);
        assert_eq!(
            fs::read(work.join(LAYOUT_FILE)).unwrap(),
            CLIENT_LAYOUT.as_bytes()
        );
        fs::remove_dir_all(&work).unwrap();
    }

    #[test]
    fn a_kept_name_that_is_a_directory_is_removed() {
        let work = worked("watch-empty-directory");
        fs::write(work.join(LAYOUT_FILE), LAYOUT).unwrap();
        fs::remove_file(work.join("indexes.redb")).unwrap();
        fs::create_dir(work.join("indexes.redb")).unwrap();
        empty(&work, false).unwrap();
        assert_eq!(names(&work), ["catalog.redb", LAYOUT_FILE]);
        fs::remove_dir_all(&work).unwrap();
    }

    fn failed_update() -> Result<(), Failure> {
        Err(Failure::Update("unreachable".to_owned()))
    }

    fn failed_look() -> Result<(), Failure> {
        Err(Failure::Look("no_version: HTTP 503".to_owned()))
    }

    #[test]
    fn a_region_whose_update_fails_waits_longer_each_time_up_to_a_day() {
        let mut watched = Watched::new("jp");
        let now = Instant::now();
        let minute = Duration::from_secs(60);
        let waits: Vec<Duration> = (0..12)
            .map(|_| {
                watched.after(failed_update(), minute, now);
                watched.due - now
            })
            .collect();
        assert_eq!(waits[..3], [minute * 2, minute * 4, minute * 8]);
        assert_eq!(waits[11], LONGEST_WAIT);

        watched.after(Ok(()), minute, now);
        assert_eq!((watched.failures, watched.due), (0, now));
    }

    #[test]
    fn a_region_whose_version_cannot_be_looked_up_is_looked_at_again_in_the_next_round() {
        let mut watched = Watched::new("jp");
        let now = Instant::now();
        let minute = Duration::from_secs(60);
        // A maintenance of hours does not push the next look back.
        for _ in 0..12 {
            watched.after(failed_look(), minute, now);
            assert_eq!((watched.failures, watched.due), (0, now));
        }

        // Lookups that fail between failed updates leave their count as it was, so the update
        // after them waits as long as it would have without them.
        watched.after(failed_update(), minute, now);
        watched.after(failed_update(), minute, now);
        assert_eq!(watched.due - now, minute * 4);
        watched.after(failed_look(), minute, now);
        assert_eq!((watched.failures, watched.due), (2, now));
        watched.after(failed_update(), minute, now);
        assert_eq!(watched.due - now, minute * 8);
    }

    /// A scratch directory holding the files of a `dir` region `local`, with the options and the
    /// configuration of a watch of it that works in `<scratch>/output`, a local site.
    struct Local {
        root: PathBuf,
        options: Options,
        config: String,
    }

    impl Local {
        fn new(name: &str, files: &[(&str, &[u8])]) -> Self {
            Self::with_story(name, files, None)
        }

        /// A scratch directory as [`Local::new`] gives it, whose region has the story view
        /// `story` when it is given.
        fn with_story(
            name: &str,
            files: &[(&str, &[u8])],
            story: Option<serde_json::Value>,
        ) -> Self {
            let root = std::env::temp_dir().join(format!("sekai-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let source = root.join("source");
            fs::create_dir_all(&source).unwrap();
            for (file, bytes) in files {
                fs::write(source.join(file), bytes).unwrap();
            }
            let mut config = serde_json::json!({
                "regions": { "local": { "kind": "dir", "directory": source } }
            });
            if let Some(story) = story {
                config["regions"]["local"]["story"] = story;
            }
            let output = root.join("output");
            let args: [&OsStr; 4] = [
                "local".as_ref(),
                output.as_os_str(),
                "--config".as_ref(),
                "unread".as_ref(),
            ];
            let options = super::super::parse(args.into_iter().map(OsString::from)).unwrap();
            Self {
                root,
                options,
                config: config.to_string(),
            }
        }

        fn keep(&self) -> Result<(), Failure> {
            self.keep_story(true).region
        }

        /// Keeps the region up to date, and its story view when `story_due`.
        fn keep_story(&self, story_due: bool) -> Kept {
            let site = Site::local(&self.options.output);
            keep(&self.options, "local", &self.config, &site, story_due)
        }
    }

    impl Drop for Local {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn a_story_view_that_fails_waits_on_its_own_and_leaves_the_region_due() {
        let mut watched = Watched::new("jp");
        let now = Instant::now();
        let minute = Duration::from_secs(60);
        for wait in [minute * 2, minute * 4, minute * 8] {
            watched.after(Ok(()), minute, now);
            watched.after_story(Some(false), minute, now);
            assert_eq!(watched.due, now);
            assert_eq!(watched.story_due - now, wait);
        }
        // A round without an update of the story view leaves its count as it was.
        watched.after_story(None, minute, now);
        assert_eq!(
            (watched.story_failures, watched.story_due - now),
            (3, minute * 8)
        );
        watched.after_story(Some(true), minute, now);
        assert_eq!((watched.story_failures, watched.story_due), (0, now));
    }

    /// A bundle of the fixtures of `sekai-unity`.
    fn fixture(name: &str) -> Vec<u8> {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sekai-unity/tests/fixtures");
        fs::read(fixtures.join("lzma").join(name)).unwrap()
    }

    #[test]
    fn a_story_view_that_fails_leaves_the_region_to_its_update() {
        let (data, scene) = (fixture("fixture_data"), fixture("fixture_scene"));
        let files: [(&str, &[u8]); 2] = [("data", &data), ("scene", &scene)];
        let story = serde_json::json!({ "only": ["data"] });
        let local = Local::with_story("watch-story", &files, Some(story));
        // A file where the pointers of the story view go keeps it from being published.
        let blocked = local.options.output.join("published/local/story");
        fs::create_dir_all(blocked.parent().unwrap()).unwrap();
        fs::write(&blocked, b"").unwrap();
        let kept = local.keep_story(true);
        assert!(kept.region.is_ok(), "{:?}", kept.region);
        assert_eq!(kept.story, Some(false));
        let canonical = local
            .options
            .output
            .join("published/local/canonical/current.json");
        assert!(canonical.exists());

        // While the story view is not due, only the region is looked at.
        fs::remove_file(&blocked).unwrap();
        let waiting = local.keep_story(false);
        assert!(waiting.region.is_ok(), "{:?}", waiting.region);
        assert_eq!(waiting.story, None);
        let updated = local.keep_story(true);
        assert!(updated.region.is_ok(), "{:?}", updated.region);
        assert_eq!(updated.story, Some(true));
        assert!(blocked.join("current.json").exists());
    }

    #[test]
    fn a_region_without_a_version_fails_to_be_looked_up() {
        // An empty `dir` region has no version, as a game in maintenance has none to give.
        let local = Local::new("watch-no-version", &[]);
        match local.keep() {
            Err(Failure::Look(failure)) => assert!(failure.contains("holds no files"), "{failure}"),
            kept => panic!("{kept:?}"),
        }
        assert!(!local.options.output.join("local.metrics.jsonl").exists());
    }

    #[test]
    fn a_region_whose_bundle_cannot_be_read_fails_to_be_updated() {
        let local = Local::new("watch-unreadable", &[("bundle", b"not a bundle")]);
        match local.keep() {
            Err(Failure::Update(failure)) => {
                assert_eq!(failure, "the update did not complete");
            }
            kept => panic!("{kept:?}"),
        }
        assert!(local.options.output.join("local.metrics.jsonl").exists());
    }
}
