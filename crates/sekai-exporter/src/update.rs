//! `sekai-exporter update`: the current version of a region, from its source to a publication.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime};

use sekai_catalog::db::{Catalog, CatalogDerivations, CostRow, IndexCache};
use sekai_catalog::store::parse_hex;
use sekai_catalog::{Key, LocalStore, MemoryHoldings, Objects, Store};
use sekai_convert::Converter;
use sekai_convert::tables::TableConverter;
use sekai_format::AssetDocument;
use sekai_format::identity::{RecordedVersion, VersionIdentity};
use sekai_format::publication;
use sekai_game::cdn::{self, BundleEntry, Kind, Region, Secrets, Source, Tables};
use sekai_pipeline::claims::Claims;
use sekai_pipeline::metrics::{NoRecorder, Recorder};
use sekai_pipeline::parallel;
use sekai_pipeline::records::{Earlier, Records};
use sekai_pipeline::reuse::{self, Reuse, UnitResult};
use sekai_pipeline::state::{
    BundleState, MemoryFiles, RegionState, Root, StateFiles, TableOutput, Written,
};
use sekai_pipeline::stream::{self, Entry, InBundle, Loose, Segment, Stream};
use sekai_pipeline::tables::{Built, TableStage};
use sekai_publish::patch::{self, Change, Edition, Lookup, Previous};
use sekai_publish::{Binding, Layout, Object, Publication};
use sekai_unity::{BoundedBlockCache, ClassLayouts, NoClasses};

use crate::bucket::Bucket;
use crate::budget;
use crate::export::{BLOCK_CACHE_BYTES, IGNORED, converters, report, write_ledger};
use crate::monitor::{self, Monitor};
use journal::Journal;

mod backed;
mod fetch;
mod files;
pub(crate) mod journal;
pub(crate) mod site;
mod story;
mod tables;
mod uploads;
mod views;
mod watch;

use backed::Backed;
use fetch::{Arriving, EarlierRun, Fetcher, declared_content, identify, in_opening_order};
use files::KnownIndexes;
use site::{Site, Stored};
use tables::{build_tables, story_table_converters, table_bindings, table_converters};
use uploads::Uploads;
use views::{Advance, Causes};

/// The size limit of the assets of a run: none.
const LIMIT: Option<u64> = None;

struct Options {
    /// The regions the run updates, one after another.
    regions: Vec<String>,
    output: PathBuf,
    config: PathBuf,
    secrets: Option<PathBuf>,
    only: Vec<String>,
    threads: usize,
    memory: Option<u64>,
    plain: bool,
    force: bool,
    /// Whether the bucket is checked against a listing of its store, trusting nothing else.
    verify: bool,
    /// Whether every asset built from tables is built again, whatever the state keeps of it.
    rebuild_tables: bool,
    /// Whether the views are published anew from the records, whatever the state keeps of them.
    republish: bool,
    /// Whether the version of the source is only compared with the last one recorded.
    check: bool,
    /// Whether the run publishes the client package of the region instead of its assets.
    client: bool,
    /// How often the regions are looked at again, when the run keeps them up to date.
    watch: Option<Duration>,
}

impl Options {
    /// The update of each region, in the order given.
    fn runs(&self) -> impl Iterator<Item = Run<'_>> {
        self.regions.iter().map(|region| Run {
            options: self,
            region,
            work: &self.output,
            scratch: false,
            story: None,
        })
    }
}

/// The update of one region with the options of the run.
struct Run<'o> {
    options: &'o Options,
    region: &'o str,
    /// The directory the update keeps its downloads, local store, catalog and ledger in.
    work: &'o Path,
    /// Whether `work` is removed after the update, so that no later run takes its downloads,
    /// which then leave it as soon as the evaluation is done with them.
    scratch: bool,
    /// The prefixes of the bundles of the story view, when the update publishes the story view
    /// of the region instead of its assets.
    story: Option<&'o [String]>,
}

impl<'o> Run<'o> {
    /// The update of the story view of the region of this update, whose bundles are those whose
    /// names start with one of `prefixes`, with the bundles they depend on. It works where this
    /// update does.
    fn of_story<'s>(&self, prefixes: &'s [String]) -> Run<'s>
    where
        'o: 's,
    {
        Run {
            options: self.options,
            region: self.region,
            work: self.work,
            scratch: self.scratch,
            story: Some(prefixes),
        }
    }

    /// The name the state of the region is kept under: the region, `<region>-client` for its
    /// client package or `<region>-story` for its story view, so that no two share a state.
    fn state_key(&self) -> String {
        if self.options.client {
            format!("{}-client", self.region)
        } else if self.story.is_some() {
            format!("{}-story", self.region)
        } else {
            self.region.to_owned()
        }
    }

    /// The name the catalog records the bundles of the update under: the region, whose bundles
    /// its assets and its story view share, or `<region>-client` for its client package.
    fn catalog_key(&self) -> String {
        if self.options.client {
            self.state_key()
        } else {
            self.region.to_owned()
        }
    }

    /// The targets the update publishes, the one in the canonical layout first.
    fn targets(&self) -> Vec<String> {
        let region = self.region;
        if self.options.client {
            vec![client_target(region)]
        } else if self.story.is_some() {
            vec![story_target(region)]
        } else {
            vec![canonical_target(region), storage_target(region)]
        }
    }

    /// The prefixes that select the bundles of the update: those of its story view, or those of
    /// `--only`. None select every bundle.
    fn only(&self) -> &'o [String] {
        self.story.unwrap_or(&self.options.only)
    }

    /// The converters that build the assets of the update from game data tables: for a story
    /// view, only the one of episodes.
    fn table_converters(&self) -> Vec<Box<dyn TableConverter>> {
        if self.story.is_some() {
            story_table_converters()
        } else {
            table_converters()
        }
    }

    /// The prefixes of the story view that an update of the assets of the region publishes
    /// first, as `region` configures it: none for a client package, a selection or the update
    /// of a story view itself.
    fn story_of(&self, region: &Region) -> Result<Option<Vec<String>>, String> {
        let options = self.options;
        if options.client || !options.only.is_empty() || self.story.is_some() {
            return Ok(None);
        }
        story::prefixes(self.region, region)
    }
}

fn parse(args: impl Iterator<Item = OsString>) -> Result<Options, lexopt::Error> {
    use lexopt::prelude::*;
    let mut parser = lexopt::Parser::from_args(args);
    let mut positional: Vec<OsString> = Vec::new();
    let mut config = None;
    let mut secrets = None;
    let mut only = Vec::new();
    let mut threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut memory = None;
    let mut plain = false;
    let mut force = false;
    let mut verify = false;
    let mut rebuild_tables = false;
    let mut republish = false;
    let mut check = false;
    let mut client = false;
    let mut watch = None;
    while let Some(arg) = parser.next()? {
        match arg {
            Long("config") => config = Some(PathBuf::from(parser.value()?)),
            Long("secrets") => secrets = Some(PathBuf::from(parser.value()?)),
            Long("only") => only.push(parser.value()?.string()?),
            Long("threads") => threads = parser.value()?.parse()?,
            Long("memory") => memory = Some(budget::parse_bytes(&parser.value()?.string()?)?),
            Long("plain") => plain = true,
            Long("force") => force = true,
            Long("verify") => verify = true,
            Long("rebuild-tables") => rebuild_tables = true,
            Long("republish") => republish = true,
            Long("check") => check = true,
            Long("client") => client = true,
            Long("watch") => watch = Some(budget::parse_duration(&parser.value()?.string()?)?),
            Value(v) => positional.push(v),
            _ => return Err(arg.unexpected()),
        }
    }
    let output = positional.pop().filter(|_| !positional.is_empty());
    let output = output.ok_or("expected <region>... and <output>")?;
    let regions = positional;
    if regions.len() > 1 && !only.is_empty() {
        return Err("--only selects the bundles of one region".into());
    }
    if verify && !only.is_empty() {
        return Err("--verify checks a bucket, and a selection is not sent to one".into());
    }
    if republish && !only.is_empty() {
        return Err("--republish publishes the views anew, and a selection has none yet".into());
    }
    let acts = [
        ("--force", force),
        ("--verify", verify),
        ("--rebuild-tables", rebuild_tables),
        ("--republish", republish),
        ("--only", !only.is_empty()),
    ];
    if let Some((flag, _)) = acts.into_iter().find(|(_, given)| check && *given) {
        return Err(format!("--check only compares the version, and {flag} acts on it").into());
    }
    let single_run = [("--check", check)].into_iter().chain(acts);
    if watch.is_some()
        && let Some((flag, _)) = single_run.into_iter().find(|(_, given)| *given)
    {
        return Err(format!("--watch cannot be combined with {flag}").into());
    }
    if client && rebuild_tables {
        return Err("--rebuild-tables builds tables, and a client package has none".into());
    }
    let regions = regions.into_iter().map(OsString::string);
    Ok(Options {
        regions: regions.collect::<Result<_, _>>()?,
        output: PathBuf::from(output),
        config: config.ok_or("--config is required")?,
        secrets,
        only,
        threads: threads.max(1),
        memory,
        plain,
        force,
        verify,
        rebuild_tables,
        republish,
        check,
        client,
        watch,
    })
}

pub(crate) fn run(args: impl Iterator<Item = OsString>) -> Result<bool, lexopt::Error> {
    let options = parse(args)?;
    if options.check {
        return check(&options);
    }
    if let Some(interval) = options.watch {
        return watch::watch(&options, interval);
    }
    std::fs::create_dir_all(&options.output)
        .map_err(|e| format!("{}: {e}", options.output.display()))?;
    Monitor::watch(&options.output.join("metrics.jsonl"), |monitor| {
        update(&options, monitor)
    })
    .map_err(|e| lexopt::Error::from(e.to_string()))?
}

/// The entries whose names start with one of `only`, with everything they depend on. Without
/// prefixes, every entry.
fn select(mut entries: Vec<Entry>, only: &[String]) -> Vec<Entry> {
    if let Some(selected) = selected(&entries, only) {
        entries.retain(|entry| selected.contains(&entry.name));
    }
    entries
}

/// The names of the entries whose names start with one of `only`, with everything they depend
/// on, or `None` without prefixes, which select every entry.
fn selected(entries: &[Entry], only: &[String]) -> Option<BTreeSet<String>> {
    if only.is_empty() {
        return None;
    }
    let by_name: BTreeMap<&str, &Entry> = entries.iter().map(|e| (e.name.as_str(), e)).collect();
    let mut pending: Vec<&str> = by_name
        .keys()
        .copied()
        .filter(|name| only.iter().any(|prefix| name.starts_with(prefix.as_str())))
        .collect();
    let mut selected = BTreeSet::new();
    while let Some(name) = pending.pop() {
        if selected.insert(name.to_owned())
            && let Some(entry) = by_name.get(name)
        {
            pending.extend(entry.dependencies.iter().map(String::as_str));
        }
    }
    Some(selected)
}

/// What a run evaluates.
enum Evaluating<'m> {
    /// The units of a manifest that lists the dependencies of its bundles, taking what earlier
    /// runs gave.
    Listed(Reuse<'m>),
    /// A manifest without dependencies. They are read from the bundles themselves, and then the
    /// entries whose names start with one of `only` are selected, with what they depend on, and
    /// every unit of them is evaluated.
    Read {
        manifest: Vec<Entry>,
        only: &'m [String],
    },
}

impl Evaluating<'_> {
    /// The entries whose bundles the evaluation needs.
    fn entries(&self) -> &[Entry] {
        match self {
            Evaluating::Listed(reuse) => reuse.rest(),
            Evaluating::Read { manifest, .. } => manifest,
        }
    }
}

/// What a run evaluated.
struct Evaluated {
    outcome: reuse::Outcome,
    /// How many bundles could not be fetched.
    failed: usize,
}

/// How many declared bytes of bundles a run whose downloads leave as they are evaluated fetches
/// beyond the furthest bundle the evaluation opened: the bundles of about two segments.
const FETCH_AHEAD: u64 = 2 << 30;

/// Fetches `entries` while `evaluating` runs, so the first segments convert while later bundles
/// are still on their way. When `discard`, each bundle leaves the input store once the
/// evaluation is done with it, and fetching runs at most [`FETCH_AHEAD`] ahead of the
/// evaluation, so the input store holds the bundles being evaluated and those about to be. Fails
/// if the store, the records or the catalog do.
fn fetch_and_evaluate(
    fetcher: &Fetcher<'_>,
    entries: &[BundleEntry],
    concurrency: usize,
    discard: bool,
    evaluating: Evaluating<'_>,
    stream: &Stream<'_>,
) -> Result<Evaluated, String> {
    let arriving = if discard {
        Arriving::discarding(fetcher.inputs, entries, FETCH_AHEAD)
    } else {
        Arriving::new(fetcher.inputs)
    };
    thread::scope(|scope| {
        let fetching = scope.spawn(|| {
            let _ending = arriving.ending();
            fetcher.fetch_all(entries, concurrency, &arriving)
        });
        let evaluate = || match evaluating {
            Evaluating::Listed(reuse) => reuse.evaluate(&arriving, stream),
            Evaluating::Read { mut manifest, only } => {
                let _span = stream.recorder.span("manifest", "dependencies", "");
                let threads = stream.options.threads;
                stream::with_dependencies(
                    &mut manifest,
                    &arriving,
                    stream.cache,
                    stream.indexes,
                    threads,
                )?;
                let selected = select(manifest, only);
                Reuse::refresh(&selected, stream)?.evaluate(&arriving, stream)
            }
        };
        let evaluation = arriving.evaluation();
        let evaluated = evaluate().map_err(|e| e.to_string());
        arriving.evaluated(evaluated.is_ok());
        drop(evaluation);
        let failed = fetching
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))?;
        Ok(Evaluated {
            outcome: evaluated?,
            failed,
        })
    })
}

/// The text of the configuration.
fn configuration(options: &Options) -> Result<String, String> {
    std::fs::read_to_string(&options.config)
        .map_err(|e| format!("{}: {e}", options.config.display()))
}

/// The region of `run` as the configuration `config` describes it.
fn region_of(run: &Run<'_>, config: &str) -> Result<Region, String> {
    Region::load(run.region, config).map_err(|e| e.to_string())
}

/// The tables of `region`, when its configuration names a source for them and the run publishes
/// its assets.
fn open_tables(options: &Options, region: &Region) -> Result<Option<Tables>, String> {
    let source = region.tables.as_ref().filter(|_| !options.client);
    source
        .map(|source| Tables::open(source, &region.network))
        .transpose()
        .map_err(|e| e.to_string())
}

/// What a run reads its bundles from, with the layouts they are read with.
pub(crate) struct Supply {
    pub(crate) source: Box<dyn Source>,
    /// The layouts of the engine classes and scripts that the bundles store without them.
    pub(crate) classes: Box<dyn ClassLayouts>,
    /// The objects that no container path names and that are assets all the same.
    pub(crate) loose: Loose<'static>,
}

/// The supply of `run`: the client package of `region` with `--client`, and otherwise its
/// distribution source, whose bundles carry their layouts.
fn open_source(run: &Run<'_>, region: Region, secrets: &Secrets) -> Result<Supply, String> {
    if run.options.client {
        let package = region
            .package
            .ok_or_else(|| format!("the region {} has no package", run.region))?;
        return crate::client::update_source(&package);
    }
    let source = cdn::open(region, secrets).map_err(|e| e.to_string())?;
    Ok(Supply {
        source,
        classes: Box::new(NoClasses),
        loose: Loose::default(),
    })
}

/// The converters of a run on `region`, with the secrets of `secrets`.
fn converters_of(region: &Region, secrets: &Secrets) -> Result<Vec<Box<dyn Converter>>, String> {
    let hca_key = secrets
        .hca_key(&region.secrets)
        .map_err(|e| e.to_string())?;
    Ok(converters(hca_key))
}

/// What the assets of a run with `converters`, the class layouts `classes` and the loose objects
/// `loose` follow from besides its inputs, by part: the identity of the evaluation of its units,
/// the form and version of each converter of `tables` when it builds assets from tables, and the
/// bundles of the story view of `story` when it publishes one.
fn evaluation_identity(
    converters: &[Box<dyn Converter>],
    classes: &dyn ClassLayouts,
    loose: Loose<'_>,
    tables: Option<&[Box<dyn TableConverter>]>,
    story: Option<&[String]>,
) -> BTreeMap<String, String> {
    let mut identity = reuse::evaluation_identity(converters, classes, LIMIT, loose);
    if let Some(tables) = tables {
        identity.extend(sekai_pipeline::tables::evaluation_identity(tables));
    }
    if let Some(prefixes) = story {
        identity.insert(story::PART.to_owned(), story::identity(prefixes));
    }
    identity
}

/// The current version of the region `name`, with the revision of its tables. What `source`
/// looks up may depend on the `previous` version.
fn current_identity(
    name: &str,
    source: &dyn Source,
    tables: Option<&Tables>,
    previous: Option<&VersionIdentity>,
    recorder: &dyn Recorder,
) -> Result<VersionIdentity, String> {
    let mut identity = {
        let _span = recorder.span("plan", "identity", name);
        source.identity(previous).map_err(|e| e.to_string())?
    };
    identity.tables = tables.map(|tables| tables.revision().to_owned());
    Ok(identity)
}

/// Prints for each region whether the content of its current version differs from the last one
/// recorded: in the bucket of the configuration when it names one, and otherwise in
/// `options.output`. Returns whether every one is unchanged. Nothing is downloaded or written.
fn check(options: &Options) -> Result<bool, lexopt::Error> {
    let config = configuration(options)?;
    let bucket = Bucket::open(&config, options.secrets.as_deref())?;
    let site = bucket
        .as_ref()
        .map_or_else(|| Site::local(&options.output), Site::Bucket);
    let mut unchanged = true;
    for run in options.runs() {
        unchanged &= check_region(&run, &config, &site)?;
    }
    Ok(unchanged)
}

/// Prints whether the current version of the region of `run` differs from the last one that
/// `site` recorded, and so for its story view when it has one, and returns whether both are
/// unchanged.
fn check_region(run: &Run<'_>, config: &str, site: &Site<'_>) -> Result<bool, lexopt::Error> {
    let prefixes = run.story_of(&region_of(run, config)?)?;
    let story = prefixes.as_deref().map(|prefixes| run.of_story(prefixes));
    let runs: Vec<&Run<'_>> = std::iter::once(run).chain(story.as_ref()).collect();
    let mut unchanged = true;
    for (run, looked) in runs.iter().zip(look_all(&runs, config, site)?) {
        let described = looked.change.as_deref().unwrap_or("unchanged");
        println!("{} {} {described}", run.state_key(), looked.version);
        unchanged &= looked.change.is_none();
    }
    Ok(unchanged)
}

/// The current version of a region, and what an update to it would change.
struct Looked {
    /// The name of the current version.
    version: String,
    /// What would change, as [`change`] describes it, or `None` when nothing would.
    change: Option<String>,
}

/// Looks up the current version of the region of `runs` once and compares it, for each of them,
/// with the last one that `site` recorded for it. The runs are updates of one region, and what
/// the source looks up may depend on the last version of the first. Nothing is downloaded or
/// written.
fn look_all(runs: &[&Run<'_>], config: &str, site: &Site<'_>) -> Result<Vec<Looked>, String> {
    let first = runs[0];
    let region = region_of(first, config)?;
    let previous = runs
        .iter()
        .map(|run| site::last_version(site.files(), &run.state_key()))
        .collect::<Result<Vec<_>, String>>()?;
    let tables = open_tables(first.options, &region)?;
    let secrets = Secrets::new(first.options.secrets.clone());
    let converters = converters_of(&region, &secrets)?;
    let Supply {
        source,
        classes,
        loose,
    } = open_source(first, region, &secrets)?;
    let identity = current_identity(
        &first.state_key(),
        source.as_ref(),
        tables.as_ref(),
        previous[0].as_ref().map(|recorded| &recorded.identity),
        &NoRecorder,
    )?;
    let looked = runs.iter().zip(&previous).map(|(run, previous)| {
        let table_converters = run.table_converters();
        let tables = tables.as_ref().map(|_| table_converters.as_slice());
        let recorded = RecordedVersion {
            identity: identity.clone(),
            evaluation: evaluation_identity(
                &converters,
                classes.as_ref(),
                loose,
                tables,
                run.story,
            ),
        };
        Ok(Looked {
            version: recorded.identity.name(),
            change: change(site, &run.targets(), previous.as_ref(), &recorded)?,
        })
    });
    looked.collect()
}

/// What a run that would record `current` would change at `site` after the run that recorded
/// `previous`, or `None` when the version has the same content, the evaluation the same identity
/// and every target of the run has a pointer that names documents of the current format.
fn change(
    site: &Site<'_>,
    targets: &[String],
    previous: Option<&RecordedVersion>,
    current: &RecordedVersion,
) -> Result<Option<String>, String> {
    let Some(previous) = previous else {
        return Ok(Some("changed".to_owned()));
    };
    if !previous.identity.same_content(&current.identity) {
        return Ok(Some(format!("changed from {}", previous.identity.name())));
    }
    if previous.evaluation.is_empty() {
        return Ok(Some(
            "changed: the last run recorded no evaluation".to_owned(),
        ));
    }
    let parts = previous.changed_parts(&current.evaluation);
    if !parts.is_empty() {
        let parts = parts.join(", ");
        return Ok(Some(format!("changed: the evaluation of {parts} differs")));
    }
    for target in targets {
        let current = site.current(target)?;
        // A pointer of an earlier format that names documents of the current one is followed by
        // a change, which gives the documents of a whole publication.
        if current.is_none_or(|pointer| pointer.version < publication::VERSION) {
            return Ok(Some(format!("changed: {target} is in an earlier format")));
        }
    }
    Ok(None)
}

/// What a run made of the current version.
#[derive(Debug)]
enum Outcome {
    /// Its content is that of the last version recorded, so nothing was done.
    Unchanged(VersionIdentity),
    /// Some bundles could not be read, so it was neither published nor recorded as a version.
    Incomplete,
    /// It was exported, published and recorded.
    Updated(VersionIdentity),
}

impl Outcome {
    /// Whether the run did all it set out to do.
    fn succeeded(&self) -> bool {
        self.version().is_some()
    }

    /// The version now recorded as the last one, unless the run is incomplete.
    fn version(&self) -> Option<&VersionIdentity> {
        match self {
            Self::Unchanged(identity) | Self::Updated(identity) => Some(identity),
            Self::Incomplete => None,
        }
    }
}

/// Updates the regions of `options` one after another at their site: the bucket of the
/// configuration when it names one, and otherwise the output directory. A selection runs on the
/// output directory alone. The regions share the store of the site, so what one region finds or
/// puts there the next one knows, and `--verify` lists the bucket once. A region with a story
/// view has it updated first, as [`update_story`] says. Returns whether every region, and every
/// story view, was brought to its current version.
fn update(options: &Options, monitor: &Monitor) -> Result<bool, lexopt::Error> {
    let config = configuration(options)?;
    let bucket = if options.only.is_empty() {
        Bucket::open(&config, options.secrets.as_deref())?
    } else {
        None
    };
    let site = bucket
        .as_ref()
        .map_or_else(|| Site::local(&options.output), Site::Bucket);
    let operation = format!("update {}", options.regions.join(" "));
    site.while_held(&operation, || {
        let held = holdings_before(options, &site, monitor)?;
        let requests = site.requests(options.threads);
        journal::journaled(&site, held, requests, |journal| {
            let mut succeeded = true;
            for run in options.runs() {
                let region = region_of(&run, &config)?;
                if let Some(prefixes) = run.story_of(&region)? {
                    let story = run.of_story(&prefixes);
                    succeeded &= update_story(&story, region.clone(), &site, journal, monitor);
                }
                succeeded &= export_version(&run, region, &site, journal, monitor)?.succeeded();
            }
            Ok(succeeded)
        })
    })?
}

/// Updates the story view of `story` as [`export_version`] does, and returns whether it is at
/// its current version. A failure is printed and goes no further: the update of the assets of
/// the region, which follows, does not depend on it.
fn update_story(
    story: &Run<'_>,
    region: Region,
    site: &Site<'_>,
    journal: &Journal<'_>,
    monitor: &Monitor,
) -> bool {
    match export_version(story, region, site, journal, monitor) {
        Ok(outcome) => outcome.succeeded(),
        Err(e) => {
            eprintln!("{}: {e}", story.state_key());
            false
        }
    }
}

/// Exports the current version of `region` as `run` says, and publishes it at `site`, whose
/// store holds what `journal` records.
///
/// The run starts from the [`Baseline`] the site keeps, evaluates only the units that changed,
/// patches the publications of both views and commits them as [`Context::commit`] says, so that
/// an interrupted run leaves the site as the last one did, or with objects and records that the
/// next run uses.
fn export_version(
    run: &Run<'_>,
    region: Region,
    site: &Site<'_>,
    journal: &Journal<'_>,
    monitor: &Monitor,
) -> Result<Outcome, lexopt::Error> {
    let options = run.options;
    let key = run.state_key();
    let opened = Opened::open(run, region)?;
    // A selection is not a version: it keeps no state and records nothing.
    let unkept = MemoryFiles::default();
    let selection = !options.only.is_empty();
    let files: &dyn StateFiles = if selection { &unkept } else { site.files() };
    let previous = site::last_version(site.files(), &key)?;
    if selection && previous.is_some() {
        return Err("--only needs an <output> that holds no complete run".into());
    }
    let recorded = RecordedVersion {
        identity: current_identity(
            &key,
            opened.source.as_ref(),
            opened.tables.as_ref(),
            previous.as_ref().map(|recorded| &recorded.identity),
            monitor,
        )?,
        evaluation: opened.evaluation_identity(),
    };
    if !(options.force || options.verify || options.republish)
        && change(site, &run.targets(), previous.as_ref(), &recorded)?.is_none()
    {
        println!("{key} {} unchanged", recorded.identity.name());
        return Ok(Outcome::Unchanged(recorded.identity));
    }
    journal
        .read_earlier()
        .map_err(|e| format!("journal: {e}"))?;

    let objects = Objects {
        local: &opened.store,
        held: journal,
        remote: site.remote(),
    };
    let requests = site.requests(options.threads);
    let records = Records::new(files, journal.held(), requests);
    let baseline = {
        let _span = monitor.span("plan", "baseline", &key);
        Baseline::read(
            files,
            site,
            &key,
            &run.targets(),
            &objects,
            requests,
            options.republish,
        )?
    };
    let Baseline {
        mut state,
        root,
        publications,
    } = baseline;
    // A story view knows the files of the bundles of its region from the state of the region's
    // assets too, so that its units have the windows, and so the keys, they have there.
    let region_bundles = match run.story {
        Some(_) => {
            let _span = monitor.span("plan", "region bundles", &key);
            let read = RegionState::read_bundles(files, run.region, requests);
            read.map_err(|e| format!("the state of {}: {e}", run.region))?
        }
        None => Vec::new(),
    };
    // The derivations go to the site as they are made, by an uploader that ends with this scope.
    let uploads = Uploads::new(site, &objects, &records, run.scratch);
    thread::scope(|scope| -> Result<Outcome, lexopt::Error> {
        let _uploader = uploads.run(scope);
        let backed = Backed {
            records: &records,
            catalog: &opened.catalog,
            uploads: &uploads,
            requests,
        };
        let identity = &recorded.identity;
        let known = (&state, region_bundles);
        let evaluation = opened.evaluate(run, identity, &objects, &backed, known, monitor)?;
        let Some(Evaluation { outcome, bundles }) = evaluation else {
            return Ok(Outcome::Incomplete);
        };
        let same_content = previous
            .as_ref()
            .is_some_and(|last| last.identity.same_content(&recorded.identity));
        let causes = Causes::new(&state.bundles, &bundles, &outcome.results, same_content);
        let rulings = state.advance(bundles, &outcome);

        let context = Context {
            run,
            site,
            files,
            store: &opened.store,
            objects: &objects,
            journal,
            backed: &backed,
            monitor,
            published_at: SystemTime::now(),
        };
        let advance = Advance {
            rulings: &rulings,
            state: &state,
            results: &outcome.results,
            records: &backed,
            causes: &causes,
        };
        let name = recorded.identity.name();
        let views = context.publish(&name, &publications, &advance, &opened)?;
        let committed =
            context.commit(&outcome.results, state, root.as_ref(), &views, &recorded)?;
        record_costs(opened.catalog.catalog(), monitor)?;
        print_summary(&key, &committed, &views, &outcome);
        Ok(Outcome::Updated(recorded.identity))
    })
}

/// What a run reads from: the source of the region and its tables, the directories of the output
/// and the converters.
struct Opened {
    source: Box<dyn Source>,
    /// The layouts of the engine classes and scripts of the bundles of the source.
    classes: Box<dyn ClassLayouts>,
    /// The objects that no container path names and that are assets all the same.
    loose: Loose<'static>,
    tables: Option<Tables>,
    /// The local store, which keeps the objects of the run and caches those of the site.
    store: LocalStore,
    /// The downloaded bundles.
    inputs: LocalStore,
    /// The catalog of the output directory, which caches downloads and backs the records.
    catalog: CatalogDerivations,
    earlier: Vec<EarlierRun>,
    converters: Vec<Box<dyn Converter>>,
    /// The converters that build assets from the tables, when there are tables.
    table_converters: Vec<Box<dyn TableConverter>>,
    /// The prefixes of the bundles of the story view, when the run publishes one.
    story: Option<Vec<String>>,
    /// Whether the manifest lists the dependencies of the bundles. A directory lists none; they
    /// are read from the bundles once they are fetched.
    listed: bool,
    /// How many bundles are fetched at once.
    concurrency: usize,
}

impl Opened {
    fn open(run: &Run<'_>, region: Region) -> Result<Self, lexopt::Error> {
        let options = run.options;
        let listed = region.kind != Kind::Dir;
        let concurrency = region.network.concurrency.unwrap_or(options.threads).max(1);
        let earlier = region
            .stores
            .iter()
            .map(|output| EarlierRun::open(output))
            .collect::<Result<Vec<_>, _>>()?;
        let secrets = Secrets::new(options.secrets.clone());
        let converters = converters_of(&region, &secrets)?;
        let tables = open_tables(options, &region)?;
        let Supply {
            source,
            classes,
            loose,
        } = open_source(run, region, &secrets)?;
        let directory = |name: &str| {
            LocalStore::open(run.work.join(name))
                .map_err(|e| format!("{}/{name}: {e}", run.work.display()))
        };
        let store = directory("store")?;
        let catalog = Catalog::open_or_rebuild(&run.work.join("catalog.redb"), &store)
            .map_err(|e| e.to_string())?
            .into_derivations();
        Ok(Self {
            source,
            classes,
            loose,
            tables,
            inputs: directory("inputs")?,
            store,
            catalog,
            earlier,
            converters,
            table_converters: run.table_converters(),
            story: run.story.map(<[String]>::to_vec),
            listed,
            concurrency,
        })
    }

    /// The identity of the evaluation of a run, as [`evaluation_identity`] gives it.
    fn evaluation_identity(&self) -> BTreeMap<String, String> {
        evaluation_identity(
            &self.converters,
            self.classes.as_ref(),
            self.loose,
            self.tables
                .as_ref()
                .map(|_| self.table_converters.as_slice()),
            self.story.as_deref(),
        )
    }

    /// Evaluates the units of the version `identity` that changed since the run that left the
    /// state of `known`, with the objects of `objects` and the records of `backed`. The bundles of
    /// `known`, those of the state of the region's assets for a story view, tell the files of the
    /// bundles that the state does not. Returns `None` when some bundles could not be fetched or
    /// read.
    fn evaluate(
        &self,
        run: &Run<'_>,
        identity: &VersionIdentity,
        objects: &Objects<'_>,
        backed: &Backed<'_>,
        known: (&RegionState, Vec<BundleState>),
        monitor: &Monitor,
    ) -> Result<Option<Evaluation>, lexopt::Error> {
        let (state, region_bundles) = known;
        let options = run.options;
        let key = run.state_key();
        // The story view and the assets of a region read the same bundles, which the catalog
        // records once under the region.
        let catalog_key = run.catalog_key();
        let all = {
            let _span = monitor.span("manifest", "manifest", &key);
            self.source.manifest(identity).map_err(|e| e.to_string())?
        };
        let mut manifest = manifest_entries(&all);
        let bundles = with_region_bundles(&state.bundles, region_bundles, &manifest);
        let fetcher = Fetcher {
            source: self.source.as_ref(),
            identity,
            inputs: &self.inputs,
            catalog: self.catalog.catalog(),
            bundles: &bundles,
            earlier: &self.earlier,
            region: &catalog_key,
            monitor,
            fetched: Mutex::default(),
            later: fetch::Later::new(&fetch::LATER, fetch::LATER_BUNDLES),
        };
        let cache = BoundedBlockCache::new(BLOCK_CACHE_BYTES);
        let indexes =
            IndexCache::open(&run.work.join("indexes.redb")).map_err(|e| e.to_string())?;
        // A manifest without dependencies has its bundles read as they are evaluated, so the
        // state learns nothing of their files.
        let bundles = if self.listed {
            let selected = selected(&manifest, run.only());
            let fetchable = |name: &str| selected.as_ref().is_none_or(|names| names.contains(name));
            let concurrency = self.concurrency;
            let bundles = fetcher.add_file_dependencies(
                &all,
                &mut manifest,
                fetchable,
                &cache,
                &indexes,
                concurrency,
            )?;
            manifest = select(manifest, run.only());
            identify(&fetcher, &all, &mut manifest, concurrency)?;
            bundles
        } else {
            Vec::new()
        };
        let storage = crate::storage::Fusion::new(&self.store, backed, monitor);
        // Only the assets of a region have a storage view, whose files fusion derives.
        let fusion: Option<&dyn sekai_pipeline::Fusion> = (!options.client).then_some(&storage);
        let stream = Stream {
            converters: &self.converters,
            naming: &InBundle,
            loose: self.loose,
            store: objects,
            derivations: backed,
            indexes: &indexes,
            cache: &cache,
            classes: self.classes.as_ref(),
            recorder: monitor,
            fusion,
            options: budget::options(options.threads, options.memory, options.plain),
            segment: Segment::default(),
            ledger: Some(IGNORED),
            limit: LIMIT,
        };
        let earlier = Earlier::new(state, backed);
        let known = KnownIndexes {
            fetcher: &fetcher,
            indexes: &indexes,
        };
        let evaluating = if self.listed {
            let reuse = if options.force {
                Reuse::refresh(&manifest, &stream)
            } else {
                Reuse::new(&manifest, &stream, &earlier, backed.requests, &known)
            };
            let reuse = reuse.map_err(|e| e.to_string())?;
            println!("units {} reused {}", manifest.len(), reuse.reused());
            Evaluating::Listed(reuse)
        } else {
            Evaluating::Read {
                manifest,
                only: run.only(),
            }
        };
        let entries = in_opening_order(&all, evaluating.entries());
        // A manifest without dependencies has every bundle opened before any is let go.
        let discard = run.scratch && self.listed;
        let evaluated = fetch_and_evaluate(
            &fetcher,
            &entries,
            self.concurrency,
            discard,
            evaluating,
            &stream,
        );
        let Evaluated { outcome, failed } = evaluated?;
        if failed > 0 || report(&outcome.streamed) > 0 {
            return Ok(None);
        }
        write_ledger(&outcome.streamed.ledgers, run.work, monitor)?;
        Ok(Some(Evaluation { outcome, bundles }))
    }
}

/// The entries of the manifest `all`, each with the content its source declares.
fn manifest_entries(all: &[BundleEntry]) -> Vec<Entry> {
    all.iter()
        .map(|entry| Entry {
            name: entry.name.clone(),
            size: entry.size,
            content: declared_content(&entry.declared),
            dependencies: entry.dependencies.clone(),
        })
        .collect()
}

/// The bundles of `state`, with those of `region` that it lacks, or that hold the content the
/// manifest `entries` declares where those of `state` do not, in name order: what an update
/// knows of the files of the bundles of its version.
fn with_region_bundles<'s>(
    state: &'s [BundleState],
    region: Vec<BundleState>,
    entries: &[Entry],
) -> Cow<'s, [BundleState]> {
    if region.is_empty() {
        return Cow::Borrowed(state);
    }
    let declared: HashMap<&str, &stream::Content> = entries
        .iter()
        .filter_map(|entry| Some((entry.name.as_str(), entry.content.as_ref()?)))
        .collect();
    let current =
        |bundle: &BundleState| declared.get(bundle.name.as_str()) == Some(&&bundle.content);
    let mut known: BTreeMap<String, BundleState> = region
        .into_iter()
        .map(|bundle| (bundle.name.clone(), bundle))
        .collect();
    for bundle in state {
        match known.get(&bundle.name) {
            Some(other) if current(other) && !current(bundle) => {}
            _ => {
                known.insert(bundle.name.clone(), bundle.clone());
            }
        }
    }
    Cow::Owned(known.into_values().collect())
}

/// What a complete evaluation of a version gave.
struct Evaluation {
    outcome: reuse::Outcome,
    /// What the bundles of the version hold and name, for those whose files the run knows.
    bundles: Vec<BundleState>,
}

/// What `site` is known to hold before the run: with `--verify`, the objects a listing of the
/// bucket finds, and else none until the run reads records or puts objects there.
fn holdings_before(
    options: &Options,
    site: &Site<'_>,
    monitor: &Monitor,
) -> Result<MemoryHoldings, lexopt::Error> {
    match site {
        Site::Bucket(bucket) if options.verify => {
            let held = bucket.holdings(monitor)?;
            println!("bucket holds {} objects", held.len());
            Ok(MemoryHoldings::listed(held))
        }
        _ => Ok(MemoryHoldings::default()),
    }
}

/// What a run starts from: the state that the last run of the region left, and the previous
/// publications of its views. When the state does not name the revisions those publications have,
/// or the run publishes the views anew, the run changes no publication and keeps only what the
/// state knows of bundles; the version histories of the views go on from those publications.
struct Baseline {
    state: RegionState,
    /// The root of the state, whose chunks a write keeps.
    root: Option<Root>,
    publications: Publications,
}

/// The publications of the targets of a run that it patches, by target. A target without one is
/// published anew.
#[derive(Default)]
struct Publications(BTreeMap<String, Previous>);

impl Publications {
    /// The publication of `target`, or none.
    fn of(&self, target: &str) -> &Previous {
        static NONE: Previous = Previous {
            pointer: None,
            index: None,
            paths: None,
            tree: None,
            last: None,
            anew: false,
        };
        self.0.get(target).unwrap_or(&NONE)
    }
}

impl Baseline {
    /// The baseline of the state `key` and of `targets`, from the state in `files` and the
    /// publications of `site`, whose documents are read from `store`, with up to `requests` reads
    /// at once. With `anew`, the views are published anew whatever the state names.
    fn read(
        files: &dyn StateFiles,
        site: &Site<'_>,
        key: &str,
        targets: &[String],
        store: &dyn Store,
        requests: usize,
        anew: bool,
    ) -> Result<Self, String> {
        let read = RegionState::read(files, key, requests);
        let read = read.map_err(|e| format!("the state of {key}: {e}"))?;
        let (state, root) = read.map_or_else(Default::default, |(state, root)| (state, Some(root)));
        let pointers = targets
            .iter()
            .map(|target| Ok((target, site.current(target)?)))
            .collect::<Result<Vec<_>, String>>()?;
        let agrees = pointers.iter().all(|(target, pointer)| {
            pointer.as_ref().map(|pointer| &pointer.revision) == state.published.get(*target)
        });
        if anew {
            println!("{key}: the views are published anew");
        } else if !agrees {
            println!("{key}: the state names other publications, so the views are published anew");
        }
        let kept = agrees && !anew;
        let state = if kept {
            state
        } else {
            RegionState {
                bundles: state.bundles,
                ..RegionState::default()
            }
        };
        // A view published anew changes no publication, but its version history goes on.
        let previous_of = if kept {
            Previous::read
        } else {
            Previous::after
        };
        let mut publications = BTreeMap::new();
        for (target, pointer) in pointers {
            if let Some(pointer) = pointer {
                let previous = previous_of(store, &pointer).map_err(|e| e.to_string())?;
                publications.insert(target.clone(), previous);
            }
        }
        Ok(Self {
            state,
            root,
            publications: Publications(publications),
        })
    }
}

fn canonical_target(region: &str) -> String {
    format!("{region}/canonical")
}

fn storage_target(region: &str) -> String {
    format!("{region}/storage")
}

fn client_target(region: &str) -> String {
    format!("{region}/client")
}

fn story_target(region: &str) -> String {
    format!("{region}/story")
}

/// The publications of a version and the assets it built from tables.
struct Views {
    /// The publication of each target, in the order of [`Options::targets`], so the one in the
    /// canonical layout comes first.
    published: Vec<(String, Publication)>,
    tables: Vec<Built>,
}

impl Views {
    /// The publication in the canonical layout.
    fn canonical(&self) -> &Publication {
        &self.published[0].1
    }

    /// The objects that the publications refer to.
    fn objects(&self) -> impl Iterator<Item = Object> + '_ {
        let publications = self.published.iter().map(|(_, publication)| publication);
        publications.flat_map(|publication| publication.objects.iter().cloned())
    }
}

/// What the steps of a run after its evaluation share.
struct Context<'a> {
    run: &'a Run<'a>,
    site: &'a Site<'a>,
    /// Where the state and the records are kept.
    files: &'a dyn StateFiles,
    /// The local store, where new objects are put.
    store: &'a LocalStore,
    objects: &'a Objects<'a>,
    /// What the site holds, with the uploads of the run.
    journal: &'a Journal<'a>,
    backed: &'a Backed<'a>,
    monitor: &'a Monitor,
    /// When the run publishes its views, which their version histories record.
    published_at: SystemTime,
}

/// What a commit wrote.
struct Committed {
    /// The state of the region after the run.
    state: RegionState,
    /// The objects of the run put at the site, as its derivations were made and then.
    stored: Stored,
    /// How many unit records.
    records: usize,
    /// The chunks of the state.
    chunks: Written,
}

impl Context<'_> {
    /// How many reads and writes of the site run at once.
    fn requests(&self) -> usize {
        self.site.requests(self.run.options.threads)
    }

    /// The publications of the version `name` that `advance` reaches, patched from the previous
    /// `publications`, with the converters of `opened`: the view of a client package, the story
    /// view of a region with its episodes, or the canonical and the storage view of the assets of
    /// a region with those built from tables.
    fn publish(
        &self,
        name: &str,
        publications: &Publications,
        advance: &Advance<'_>,
        opened: &Opened,
    ) -> Result<Views, String> {
        let region = self.run.region;
        let owners = advance.owners()?;
        if self.run.options.client {
            let target = client_target(region);
            let previous = publications.of(&target);
            let client = self.canonical("client", name, previous, advance, &owners, &[])?;
            return Ok(Views {
                published: vec![(target, client)],
                tables: Vec::new(),
            });
        }
        if self.run.story.is_some() {
            let target = story_target(region);
            let previous = publications.of(&target);
            let lookup = previous.lookup(self.objects);
            let tables = self.build_tables(opened, advance.state, &owners, &lookup)?;
            let story = self.canonical("story", name, previous, advance, &owners, &tables)?;
            return Ok(Views {
                published: vec![(target, story)],
                tables,
            });
        }
        let target = canonical_target(region);
        let previous = publications.of(&target);
        let lookup = previous.lookup(self.objects);
        let tables = self.build_tables(opened, advance.state, &owners, &lookup)?;
        let canonical = self.canonical("canonical", name, previous, advance, &owners, &tables)?;

        let (units, assets) = advance.storage_assets(&lookup, &owners)?;
        let storage = storage_target(region);
        let previous = publications.of(&storage);
        let change = crate::storage::change(
            &units,
            &assets,
            &previous.lookup(self.objects),
            self.objects,
            self.backed,
            self.requests(),
            self.monitor,
        )?;
        let storage_publication = self.apply("storage", name, Layout::Paths, previous, change)?;
        Ok(Views {
            published: vec![(target, canonical), (storage, storage_publication)],
            tables,
        })
    }

    /// The publication of `view` in the canonical layout as the version `name`: the assets that
    /// `advance` reaches, owned as `owners` say, with `tables`, patched from `previous`.
    fn canonical(
        &self,
        view: &str,
        name: &str,
        previous: &Previous,
        advance: &Advance<'_>,
        owners: &BTreeMap<String, Key>,
        tables: &[Built],
    ) -> Result<Publication, String> {
        let lookup = previous.lookup(self.objects);
        let (mut old, mut new) = advance.canonical_bindings(&lookup, owners)?;
        old.extend(table_bindings(&advance.state.tables)?);
        new.extend(tables.iter().map(|built| Binding {
            name: built.output.name.clone(),
            document: built.output.document.clone(),
        }));
        let change = {
            let _span = self.monitor.span("publish", "canonical change", "");
            let cause = advance.asset_cause();
            views::canonical_change(old, new, cause, self.objects, self.requests())?
        };
        self.apply(view, name, self.site.layout(), previous, change)
    }

    /// The assets that the converters of tables build, or keep from those the state lists unless
    /// `--rebuild-tables` is given, with the assets that the claims of `state` own as those of the
    /// version: their documents are those of `owners`, or else those of the previous publication
    /// `canonical`.
    fn build_tables(
        &self,
        opened: &Opened,
        state: &RegionState,
        owners: &BTreeMap<String, Key>,
        canonical: &Lookup<'_>,
    ) -> Result<Vec<Built>, String> {
        let Some(tables) = &opened.tables else {
            return Ok(Vec::new());
        };
        let document = |name: &str| match owners.get(name) {
            Some(document) => Ok(Some(document.clone())),
            None => canonical.document(name).map_err(io::Error::other),
        };
        let read = |name: &str| tables.read(name).map_err(io::Error::other);
        let stage = TableStage {
            converters: &opened.table_converters,
            read: &read,
            store: self.objects,
            recorder: self.monitor,
            threads: self.requests(),
            previous: if self.run.options.rebuild_tables {
                &[]
            } else {
                &state.tables
            },
        };
        let forms: Vec<&'static str> = opened.converters.iter().map(|c| c.name()).collect();
        build_tables(&stage, &state.claims, &forms, &document)
    }

    /// Applies `change` to the publication `previous` of `view`, as the version `name`.
    fn apply(
        &self,
        view: &str,
        name: &str,
        layout: Layout,
        previous: &Previous,
        change: Change,
    ) -> Result<Publication, String> {
        let _span = self.monitor.span("publish", view, "");
        let edition = Edition {
            view,
            version: name,
            layout,
            published_at: Some(self.published_at),
        };
        let target = format!("{}/{view}", self.run.region);
        let versions = self.site.versions(&target);
        let applied = patch::apply(
            self.objects,
            self.store,
            &edition,
            previous,
            change,
            &versions,
            self.requests(),
        );
        applied.map_err(|e| e.to_string())
    }

    /// Commits the version `identity` that `views` publish, in this order: waits until the
    /// uploads have recorded every output of the run, puts at the site every object of the views
    /// and of the records of `results` and writes its uploads to the journal, then writes the
    /// records of the files that put there and
    /// of the units, the state that `advanced` becomes with the views (the chunks that `root` does
    /// not name, and the root), the pointers of the views and `recorded`, as the last version.
    fn commit(
        &self,
        results: &[UnitResult],
        advanced: RegionState,
        root: Option<&Root>,
        views: &Views,
        recorded: &RecordedVersion,
    ) -> Result<Committed, String> {
        let requests = self.requests();
        let key = self.run.state_key();
        let records = self.backed.records;
        let results: Vec<&UnitResult> = results.iter().collect();
        let mut stored = {
            let _span = self.monitor.span("commit", "derivations", "");
            self.backed.uploads.finish()?
        };
        {
            let _span = self.monitor.span("commit", "objects", "");
            let mut referred = record_objects(records, &results, self.objects, requests)?;
            // The publications come last, so the media types they give are the ones stored.
            referred.extend(views.objects());
            stored += self.site.store(self.objects, referred)?;
            self.journal.keep().map_err(|e| format!("journal: {e}"))?;
        }
        let written = {
            let _span = self.monitor.span("commit", "records", "");
            self.backed.uploads.record_stored()?;
            records.write(&results)
        };
        let written = written.map_err(|e| format!("records: {e}"))?;

        let revisions = views
            .published
            .iter()
            .map(|(target, publication)| (target.clone(), publication.pointer.revision.clone()));
        let state = RegionState {
            version: recorded.identity.name(),
            published: revisions.collect(),
            tables: views.tables.iter().map(TableOutput::of).collect(),
            ..advanced
        };
        let chunks = {
            let _span = self.monitor.span("commit", "state", "");
            state.write(self.files, &key, root, requests)
        };
        let chunks = chunks.map_err(|e| format!("the state of {key}: {e}"))?;
        for (target, publication) in &views.published {
            self.site.make_current(target, &publication.pointer)?;
        }
        site::set_last_version(self.files, &key, recorded)?;
        Ok(Committed {
            state,
            stored,
            records: written,
            chunks,
        })
    }
}

/// Prints what the run of `region` published and committed: among others the names that several
/// assets claim, and the roots of the units it evaluated that are left unnamed.
fn print_summary(region: &str, committed: &Committed, views: &Views, outcome: &reuse::Outcome) {
    let state = &committed.state;
    let owned = state.claims.iter().filter_map(Claims::owner);
    let errors = owned.clone().filter(|owner| owner.failed).count();
    let unnamed = state.claims.iter().filter(|c| c.owner().is_none()).count();
    let evaluation = &outcome.streamed.evaluation;
    let unnamed_roots = evaluation.unnamed.len();
    println!(
        "{region} {} published revision {} assets {} errors {errors} unnamed {unnamed} \
         unnamed roots {unnamed_roots} evaluated {} kept {} converted {} reused {} uploaded {} \
         present {} records {} state chunks {} bytes {}",
        state.version,
        views.canonical().pointer.revision,
        owned.count() + views.tables.len(),
        outcome.results.len(),
        outcome.kept.len(),
        evaluation.converted,
        evaluation.reused,
        committed.stored.uploaded,
        committed.stored.present,
        committed.records,
        committed.chunks.chunks,
        committed.chunks.bytes,
    );
}

/// The objects that the records of `units` name, read from `objects` with up to `requests` reads
/// at once: the asset documents and their members.
fn record_objects(
    records: &Records<'_>,
    units: &[&UnitResult],
    objects: &Objects<'_>,
    requests: usize,
) -> Result<Vec<Object>, String> {
    let documents = records
        .documents(units)
        .map_err(|e| format!("records: {e}"))?;
    let named = parallel(documents.len(), requests, |i| {
        document_objects(objects, &documents[i])
    });
    let mut all = Vec::new();
    for (document, named) in documents.iter().zip(named) {
        all.extend(named.map_err(|e| format!("{document}: {e}"))?);
    }
    Ok(all)
}

/// The asset document `key` and its members, as objects of the store.
pub(crate) fn document_objects(objects: &Objects<'_>, key: &Key) -> io::Result<Vec<Object>> {
    let bytes = objects.read(key)?;
    let document = AssetDocument::from_bytes(&bytes).map_err(io::Error::other)?;
    let mut named = vec![Object {
        key: key.clone(),
        size: bytes.len() as u64,
        media_type: "application/json".to_owned(),
    }];
    for member in document.members {
        let sha256 = parse_hex(&member.sha256)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "a member has a bad hash"))?;
        named.push(Object {
            key: Key {
                sha256,
                extension: member.extension,
            },
            size: member.size,
            media_type: member.media_type,
        });
    }
    Ok(named)
}

/// Records what each stage of the run cost in the catalog of the output directory.
fn record_costs(catalog: &Catalog, monitor: &Monitor) -> Result<(), String> {
    let record = || -> io::Result<()> {
        let mut batch = catalog.write()?;
        for (subject, cost) in monitor::costs(monitor) {
            batch.put_cost(&CostRow {
                kind: cost.kind,
                subject,
                wall_us: cost.wall_us,
                cpu_us: cost.cpu_us,
                read: cost.read,
                written: cost.written,
                estimated_memory: cost.estimated_memory,
                decoded_memory: cost.decoded_memory,
            })?;
        }
        batch.commit()
    };
    record().map_err(|e| format!("catalog: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, dependencies: &[&str]) -> BundleEntry {
        BundleEntry {
            name: name.to_owned(),
            declared: "h".to_owned(),
            download_path: None,
            size: 1,
            dependencies: dependencies.iter().map(|d| (*d).to_owned()).collect(),
        }
    }

    fn names(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn a_selection_brings_its_dependencies() {
        let entries: Vec<Entry> = [
            entry("a/one", &["c/shared"]),
            entry("b/two", &[]),
            entry("c/shared", &["d/deep", "missing"]),
            entry("d/deep", &[]),
        ]
        .into_iter()
        .map(|entry| Entry {
            name: entry.name,
            size: entry.size,
            content: declared_content(&entry.declared),
            dependencies: entry.dependencies,
        })
        .collect();
        let selected = select(entries.clone(), &["a/".to_owned()]);
        assert_eq!(names(&selected), ["a/one", "c/shared", "d/deep"]);
        assert_eq!(select(entries, &[]).len(), 4);
    }

    fn options(args: &[&str]) -> Result<Options, lexopt::Error> {
        let args = ["jp", "out", "--config", "regions.json"].iter().chain(args);
        parse(args.map(OsString::from))
    }

    /// The state key and the targets of each region of `options`.
    fn runs(options: &Options) -> Vec<(String, Vec<String>)> {
        let runs = options.runs();
        runs.map(|run| (run.state_key(), run.targets())).collect()
    }

    #[test]
    fn a_client_run_keeps_its_own_state_and_publishes_one_target() {
        let assets = options(&[]).unwrap();
        let canonical = vec!["jp/canonical".to_owned(), "jp/storage".to_owned()];
        assert_eq!(runs(&assets), [("jp".to_owned(), canonical)]);
        let client = options(&["--client"]).unwrap();
        let client_targets = vec!["jp/client".to_owned()];
        assert_eq!(runs(&client), [("jp-client".to_owned(), client_targets)]);
        assert!(options(&["--client", "--check"]).is_ok());
        assert!(options(&["--client", "--rebuild-tables"]).is_err());
    }

    #[test]
    fn a_story_view_keeps_its_own_state_and_reads_the_catalog_of_its_region() {
        let assets = options(&[]).unwrap();
        let run = assets.runs().next().unwrap();
        let prefixes = vec!["a/".to_owned()];
        let story = run.of_story(&prefixes);
        assert_eq!(story.state_key(), "jp-story");
        assert_eq!(story.targets(), ["jp/story"]);
        assert_eq!(story.catalog_key(), "jp");
        assert_eq!(story.only(), ["a/"]);
        assert_eq!(run.catalog_key(), "jp");
        assert!(run.only().is_empty());
        let client = options(&["--client"]).unwrap();
        assert_eq!(client.runs().next().unwrap().catalog_key(), "jp-client");
    }

    #[test]
    fn only_an_update_of_the_assets_publishes_a_story_view_first() {
        let config = r#"{"regions": {"jp": {"kind": "dir", "directory": "d", "story": {}}}}"#;
        let region = Region::load("jp", config).unwrap();
        let first = |options: &Options| options.runs().next().unwrap().story_of(&region);
        let assets = options(&[]).unwrap();
        let chosen = first(&assets).unwrap().unwrap();
        assert_eq!(chosen, story::SCENARIO_BUNDLES);
        let run = assets.runs().next().unwrap();
        assert_eq!(run.of_story(&chosen).story_of(&region).unwrap(), None);
        for flags in [&["--client"][..], &["--only", "a/"]] {
            assert_eq!(first(&options(flags).unwrap()).unwrap(), None, "{flags:?}");
        }
    }

    #[test]
    fn the_evaluation_of_a_story_view_names_its_bundles_and_the_tables_of_episodes_alone() {
        let converters = converters(None);
        let identity = |tables: &[Box<dyn TableConverter>], story: Option<&[String]>| {
            let loose = Loose::default();
            evaluation_identity(&converters, &NoClasses, loose, Some(tables), story)
        };
        let tables = |identity: &BTreeMap<String, String>| -> Vec<String> {
            let parts = identity.keys().filter(|part| part.starts_with("table "));
            parts.cloned().collect()
        };
        let prefixes = vec!["a/".to_owned()];
        let story = identity(&story_table_converters(), Some(&prefixes));
        let assets = identity(&table_converters(), None);
        let story_tables = story_table_converters();
        let episodes = story_tables.iter().map(|c| format!("table {}", c.name()));
        assert_eq!(tables(&story), episodes.collect::<Vec<_>>());
        assert!(tables(&story).iter().all(|part| assets.contains_key(part)));
        assert_eq!(story[story::PART], story::identity(&prefixes));
        assert!(!assets.contains_key(story::PART));
        // The parts of the units are the same, so the records of one are the other's.
        assert_eq!(story["unit"], assets["unit"]);
    }

    #[test]
    fn a_watch_takes_an_interval_and_no_flag_of_a_single_run() {
        let watching = options(&["--watch", "1m"]).unwrap();
        assert_eq!(watching.watch, Some(Duration::from_secs(60)));
        assert!(options(&["--watch", "1m", "--client"]).is_ok());
        assert!(options(&["--watch", "soon"]).is_err());
        for flag in ["--check", "--force", "--verify", "--rebuild-tables"] {
            assert!(options(&["--watch", "1m", flag]).is_err(), "{flag}");
        }
        assert!(options(&["--watch", "1m", "--only", "a/"]).is_err());
    }

    #[test]
    fn several_regions_come_before_the_output_and_run_in_order() {
        let args = [
            "jp",
            "cn",
            "en",
            "out",
            "--config",
            "regions.json",
            "--verify",
        ];
        let options = parse(args.into_iter().map(OsString::from)).unwrap();
        assert_eq!(options.regions, ["jp", "cn", "en"]);
        assert_eq!(options.output, PathBuf::from("out"));
        let keys: Vec<String> = runs(&options).into_iter().map(|(key, _)| key).collect();
        assert_eq!(keys, ["jp", "cn", "en"]);

        let only = [
            "jp",
            "cn",
            "out",
            "--config",
            "regions.json",
            "--only",
            "a/",
        ];
        assert!(parse(only.into_iter().map(OsString::from)).is_err());
        let no_region = ["out", "--config", "regions.json"];
        assert!(parse(no_region.into_iter().map(OsString::from)).is_err());
    }
}
