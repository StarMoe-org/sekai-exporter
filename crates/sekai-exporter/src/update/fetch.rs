//! Where the bundles of a run come from: the input store, earlier runs or the source.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, hash_map};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use sekai_catalog::db::{BundleRow, Catalog};
use sekai_catalog::store::{ObjectWriter, parse_hex};
use sekai_catalog::{Key, LocalStore};
use sekai_format::identity::VersionIdentity;
use sekai_game::cdn::{BundleEntry, Source, SourceError};
use sekai_game::obfuscation::Deobfuscating;
use sekai_game::sink::Sink;
use sekai_pipeline::metrics::Recorder;
use sekai_pipeline::state::BundleState;
use sekai_pipeline::stream::{self, Content, Entry, Inputs};
use sekai_pipeline::{BundleInput, parallel};
use sekai_unity::FileSource;

use crate::monitor::Monitor;

/// The extension of bundles in the input store.
pub(super) const INPUT_EXTENSION: &str = "bundle";
/// How many fetched bundles are recorded together.
const RECORD_BATCH: usize = 1024;

/// How long a bundle whose download failed in a way that trying again can change waits before
/// each further download, once the retries of its source are spent. A source retries within
/// seconds; these pauses outlast a connection or a host that stalls for minutes, so that one
/// bundle does not leave a whole version incomplete. The other downloads go on in the remaining
/// slots of the fetch meanwhile.
pub(super) const LATER: [Duration; 2] = [Duration::from_secs(30), Duration::from_secs(120)];

/// How many bundles of a run are downloaded again after the pauses of [`LATER`]. One stalled
/// connection costs a bundle or a few; when the source fails for every bundle, as when a proxy is
/// gone or the host answers 5xx to everything, the rest fail at once rather than each waiting
/// and asking the source again.
pub(super) const LATER_BUNDLES: usize = 16;

/// The pauses before a bundle whose download failed is downloaded again, and how many more
/// bundles of the run may be.
pub(super) struct Later<'p> {
    pauses: &'p [Duration],
    /// How many more bundles may be downloaded again.
    left: AtomicUsize,
    /// Whether a bundle found none left.
    spent: AtomicBool,
}

impl<'p> Later<'p> {
    /// Downloads of up to `bundles` bundles again after each of `pauses`.
    pub(super) fn new(pauses: &'p [Duration], bundles: usize) -> Self {
        Self {
            pauses,
            left: AtomicUsize::new(bundles),
            spent: AtomicBool::new(false),
        }
    }

    /// No download again.
    #[cfg(test)]
    pub(super) fn never() -> Self {
        Self::new(&[], 0)
    }

    /// The pauses before each further download of a bundle, when the run may download one more
    /// bundle again, which it then counts. Says so once when it may not.
    fn take(&self) -> Option<&'p [Duration]> {
        if self.pauses.is_empty() {
            return None;
        }
        let taken = self
            .left
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            });
        if taken.is_ok() {
            return Some(self.pauses);
        }
        if !self.spent.swap(true, Ordering::SeqCst) {
            eprintln!(
                "downloads failed again for {LATER_BUNDLES} bundles; the bundles that fail from now on fail at once"
            );
        }
        None
    }
}

/// The bytes of a bundle on their way into the input store.
struct Incoming<'s>(ObjectWriter<'s>);

impl Write for Incoming<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Sink for Incoming<'_> {
    fn reset(&mut self) -> io::Result<()> {
        self.0.reset()
    }
}

/// The bundles of a run in the input store, as they arrive. Opening one waits until it has been
/// fetched, so evaluation starts with the first bundles while later ones are still on their way.
pub(super) struct Arriving<'s> {
    inputs: &'s LocalStore,
    /// How fetching keeps pace with an evaluation whose bundles are discarded, when they are.
    pace: Option<Pace>,
    arrivals: Mutex<Arrivals>,
    changed: Condvar,
}

/// How fetching keeps pace with an evaluation that discards each bundle once it is done with it,
/// so that the input store holds the bundles being evaluated and those about to be, rather than
/// every bundle of the run.
struct Pace {
    /// The position of each bundle in the order of fetching, by name.
    positions: HashMap<String, usize>,
    /// The declared size of each bundle, by position.
    sizes: Vec<u64>,
    /// How many declared bytes of bundles fetching takes beyond the furthest bundle the
    /// evaluation opened.
    ahead: u64,
}

#[derive(Default)]
struct Arrivals {
    /// The key of each fetched bundle, or why it could not be fetched.
    fetched: HashMap<String, Result<Key, String>>,
    /// Whether fetching has ended. A bundle that has not arrived by then never does.
    ended: bool,
    /// For each key in the input store, how many of the bundles that arrived with it the
    /// evaluation is not done with. The file goes once none is left.
    holders: HashMap<Key, usize>,
    /// The bundles the evaluation is done with.
    released: HashSet<String>,
    /// The position of the furthest bundle the evaluation opened.
    opened: Option<usize>,
    /// The declared sizes of the bundles beyond `opened` that are fetched or on their way, by
    /// position.
    ahead: BTreeMap<usize, u64>,
    /// The sum of `ahead`.
    ahead_bytes: u64,
    /// Whether the evaluation has ended, and if so whether it succeeded.
    evaluated: Option<bool>,
    /// Whether fetching stopped because one of its jobs panicked.
    stopped: bool,
}

/// Why a bundle was not fetched: the evaluation failed, or fetching stopped, before fetching came
/// to it.
const ABANDONED: &str = "not fetched: the evaluation or fetching failed";

impl<'s> Arriving<'s> {
    pub(super) fn new(inputs: &'s LocalStore) -> Self {
        Self {
            inputs,
            pace: None,
            arrivals: Mutex::default(),
            changed: Condvar::new(),
        }
    }

    /// The bundles `entries`, fetched in their order into `inputs`, each removed from there once
    /// the evaluation is done with it. Fetching takes at most `ahead` declared bytes of bundles
    /// beyond the furthest bundle the evaluation opened, and always one bundle, and it takes
    /// every bundle up to that one.
    pub(super) fn discarding(inputs: &'s LocalStore, entries: &[BundleEntry], ahead: u64) -> Self {
        let positions = entries
            .iter()
            .enumerate()
            .map(|(position, entry)| (entry.name.clone(), position))
            .collect();
        let sizes = entries.iter().map(|entry| entry.size).collect();
        Self {
            pace: Some(Pace {
                positions,
                sizes,
                ahead,
            }),
            ..Self::new(inputs)
        }
    }

    fn lock(&self) -> MutexGuard<'_, Arrivals> {
        self.arrivals.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until fetching may take the bundle at `position`. Fails once the evaluation has
    /// failed or fetching stopped, which leaves the bundle unfetched.
    fn admit(&self, position: usize) -> Result<(), String> {
        let Some(pace) = &self.pace else {
            return Ok(());
        };
        let size = pace.sizes[position];
        let behind = |arrivals: &Arrivals| arrivals.opened.is_some_and(|opened| position <= opened);
        let mut arrivals = self.wait_until(|arrivals| {
            arrivals.evaluated.is_some()
                || arrivals.stopped
                || behind(arrivals)
                || arrivals.ahead.is_empty()
                || arrivals.ahead_bytes.saturating_add(size) <= pace.ahead
        });
        if arrivals.stopped {
            return Err(ABANDONED.to_owned());
        }
        match arrivals.evaluated {
            Some(false) => Err(ABANDONED.to_owned()),
            Some(true) => Ok(()),
            None => {
                if !behind(&arrivals) {
                    arrivals.ahead.insert(position, size);
                    arrivals.ahead_bytes += size;
                }
                Ok(())
            }
        }
    }

    /// Takes the bundle `name` as fetched. Returns false when its bytes left the input store
    /// after it was fetched, because the evaluation was done with a bundle of the same bytes; it
    /// has to be fetched again.
    fn arrive(&self, name: &str, fetched: Result<Key, String>) -> bool {
        let mut arrivals = self.lock();
        if let (Some(_), Ok(key)) = (&self.pace, &fetched) {
            if arrivals.evaluated.is_some() || arrivals.stopped {
                // Nothing opens a bundle after the evaluation.
                if !arrivals.holders.contains_key(key) {
                    self.discard(name, key);
                }
            } else if !self.inputs.contains(key) {
                return false;
            } else {
                *arrivals.holders.entry(key.clone()).or_default() += 1;
            }
        }
        arrivals.fetched.insert(name.to_owned(), fetched);
        drop(arrivals);
        self.changed.notify_all();
        true
    }

    /// Ends the evaluation, which `succeeded` or not: fetching no longer waits for it, and after
    /// a failure it fetches no more.
    pub(super) fn evaluated(&self, succeeded: bool) {
        self.lock().evaluated = Some(succeeded);
        self.changed.notify_all();
    }

    /// Takes the evaluation as failed if it panics before the returned guard is dropped, so that
    /// fetching does not wait for it.
    pub(super) fn evaluation(&self) -> Evaluation<'_, 's> {
        Evaluation(self)
    }

    /// Removes the bytes of the bundle `name` from the input store, and closes the handle the
    /// sources keep open for them, which would keep their space.
    fn discard(&self, name: &str, key: &Key) {
        if let Err(e) = self.inputs.remove(key) {
            eprintln!("{name}: the input store keeps it: {e}");
        }
        FileSource::close(&self.inputs.path(key));
    }

    /// Marks the end of fetching when dropped, however fetching ends.
    pub(super) fn ending(&self) -> Ending<'_, 's> {
        Ending(self)
    }

    fn wait_until(&self, done: impl Fn(&Arrivals) -> bool) -> MutexGuard<'_, Arrivals> {
        self.changed
            .wait_while(self.lock(), |arrivals| !done(arrivals))
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// Ends the evaluation of an [`Arriving`] as failed when dropped while its thread panics.
pub(super) struct Evaluation<'a, 's>(&'a Arriving<'s>);

impl Drop for Evaluation<'_, '_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.evaluated(false);
        }
    }
}

/// Ends the fetching of an [`Arriving`] when dropped.
pub(super) struct Ending<'a, 's>(&'a Arriving<'s>);

impl Drop for Ending<'_, '_> {
    fn drop(&mut self) {
        self.0.lock().ended = true;
        self.0.changed.notify_all();
    }
}

/// Fetching of the bundles of a run: when it may take each bundle, what it takes, and that one
/// of its jobs panicked.
trait Taking: Sync {
    /// Waits until fetching may take the bundle at `position`; fails when it is not to be taken.
    fn admit(&self, position: usize) -> Result<(), String>;

    /// Takes the bundle `name` as fetched; false when it has to be fetched again.
    fn arrived(&self, name: &str, fetched: &Result<Fetched, String>) -> bool;

    /// Tells that a job of fetching panicked.
    fn stop(&self);
}

/// Fetching that takes every bundle as it comes, and tells no one.
struct Unpaced;

impl Taking for Unpaced {
    fn admit(&self, _position: usize) -> Result<(), String> {
        Ok(())
    }

    fn arrived(&self, _name: &str, _fetched: &Result<Fetched, String>) -> bool {
        true
    }

    fn stop(&self) {}
}

impl Taking for Arriving<'_> {
    fn admit(&self, position: usize) -> Result<(), String> {
        Arriving::admit(self, position)
    }

    fn arrived(&self, name: &str, fetched: &Result<Fetched, String>) -> bool {
        self.arrive(name, fetched.clone().map(|(key, _)| key))
    }

    /// With pacing, the other jobs would wait for an evaluation that waits for the bundle of the
    /// job that panicked: fetching takes no more bundles, and opening one that has not arrived
    /// fails, so that the panic reaches the run.
    fn stop(&self) {
        if self.pace.is_none() {
            return;
        }
        let mut arrivals = self.lock();
        arrivals.stopped = true;
        arrivals.ended = true;
        drop(arrivals);
        self.changed.notify_all();
    }
}

/// Tells `taking` that a job of fetching panicked, when dropped while it panics.
struct StopOnPanic<'a>(&'a dyn Taking);

impl Drop for StopOnPanic<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.stop();
        }
    }
}

impl Inputs for Arriving<'_> {
    fn open(&self, name: &str) -> io::Result<BundleInput> {
        let position = self.pace.as_ref().and_then(|pace| pace.positions.get(name));
        let mut arrivals = self.lock();
        if let Some(&position) = position
            && arrivals.opened.is_none_or(|opened| position > opened)
        {
            arrivals.opened = Some(position);
            let beyond = arrivals.ahead.split_off(&(position + 1));
            let reached = std::mem::replace(&mut arrivals.ahead, beyond);
            arrivals.ahead_bytes -= reached.values().sum::<u64>();
            self.changed.notify_all();
        }
        drop(arrivals);
        let arrivals =
            self.wait_until(|arrivals| arrivals.ended || arrivals.fetched.contains_key(name));
        let key = match arrivals.fetched.get(name) {
            Some(Ok(key)) => key.clone(),
            Some(Err(e)) => return Err(io::Error::other(format!("{name}: {e}"))),
            None => {
                let message = format!("{name} was not fetched");
                return Err(io::Error::new(io::ErrorKind::NotFound, message));
            }
        };
        drop(arrivals);
        open_input(self.inputs, name, &key)
    }

    fn release(&self, name: &str) {
        if self.pace.is_none() {
            return;
        }
        let mut arrivals = self.lock();
        if !arrivals.released.insert(name.to_owned()) {
            return;
        }
        let Some(Ok(key)) = arrivals.fetched.get(name) else {
            return;
        };
        let key = key.clone();
        if let hash_map::Entry::Occupied(mut holders) = arrivals.holders.entry(key) {
            *holders.get_mut() -= 1;
            if *holders.get() == 0 {
                let (key, _) = holders.remove_entry();
                self.discard(name, &key);
            }
        }
    }
}

/// The bundle `name` that `inputs` hold under `key`.
pub(super) fn open_input(inputs: &LocalStore, name: &str, key: &Key) -> io::Result<BundleInput> {
    let source = FileSource::open(inputs.path(key)).map_err(io::Error::other)?;
    Ok(BundleInput {
        name: name.to_owned(),
        source: Arc::new(source),
        sha256: key.sha256,
    })
}

/// The bundles that another output directory holds.
pub(super) struct EarlierRun {
    catalog: Catalog,
    inputs: LocalStore,
}

impl EarlierRun {
    pub(super) fn open(output: &Path) -> Result<Self, String> {
        let database = output.join("catalog.redb");
        if !database.is_file() {
            return Err(format!("{}: no catalog", output.display()));
        }
        let store = LocalStore::open(output.join("store")).map_err(|e| e.to_string())?;
        Ok(Self {
            catalog: Catalog::open_or_rebuild(&database, &store).map_err(|e| e.to_string())?,
            inputs: LocalStore::open(output.join("inputs")).map_err(|e| e.to_string())?,
        })
    }
}

/// Copies the bundle from the first earlier run that holds it under the same declared hash.
fn from_earlier_runs(
    earlier: &[EarlierRun],
    region: &str,
    entry: &BundleEntry,
    inputs: &LocalStore,
) -> io::Result<Option<Key>> {
    for run in earlier {
        let Some(key) = already_stored(&run.catalog, region, entry, &run.inputs)? else {
            continue;
        };
        inputs.adopt(&key, &run.inputs.path(&key))?;
        return Ok(Some(key));
    }
    Ok(None)
}

/// The key of the bundle that an earlier run stored under the same declared hash.
fn already_stored(
    catalog: &Catalog,
    region: &str,
    entry: &BundleEntry,
    inputs: &LocalStore,
) -> io::Result<Option<Key>> {
    let Some(row) = catalog.bundle(region, &entry.name)? else {
        return Ok(None);
    };
    if entry.declared.is_empty() || row.declared != entry.declared {
        return Ok(None);
    }
    let key = parse_hex(&row.sha256).map(|sha256| Key {
        sha256,
        extension: INPUT_EXTENSION.to_owned(),
    });
    Ok(key.filter(|key| inputs.contains(key)))
}

/// Where the bundles of a run come from, and where they are recorded.
pub(super) struct Fetcher<'r> {
    pub(super) source: &'r dyn Source,
    pub(super) identity: &'r VersionIdentity,
    pub(super) inputs: &'r LocalStore,
    pub(super) catalog: &'r Catalog,
    /// The bundles of the last version of the region, in name order.
    pub(super) bundles: &'r [BundleState],
    pub(super) earlier: &'r [EarlierRun],
    pub(super) region: &'r str,
    pub(super) monitor: &'r Monitor,
    /// The key of each bundle this run has fetched, by name, so that none is fetched twice.
    pub(super) fetched: Mutex<HashMap<String, Key>>,
    /// The pauses before a bundle whose download failed is downloaded again, [`LATER`], for up
    /// to [`LATER_BUNDLES`] bundles of the run.
    pub(super) later: Later<'r>,
}

/// A bundle in the input store, and whether this run placed it there.
type Fetched = (Key, bool);

impl Fetcher<'_> {
    /// Fetches `entries` into the input store in their order, `concurrency` at a time, and tells
    /// `arriving` of each as it arrives. Returns how many bundles could not be fetched.
    pub(super) fn fetch_all(
        &self,
        entries: &[BundleEntry],
        concurrency: usize,
        arriving: &Arriving<'_>,
    ) -> Result<usize, String> {
        let results = self.fetch_each(entries, concurrency, arriving)?;
        let mut new = 0;
        let mut failed = 0;
        let mut abandoned = 0;
        for (entry, result) in entries.iter().zip(results) {
            match result {
                Ok((_, placed)) => new += usize::from(placed),
                Err(e) if e == ABANDONED => abandoned += 1,
                Err(e) => {
                    failed += 1;
                    eprintln!("{}: {e}", entry.name);
                }
            }
        }
        let mut summary = format!(
            "bundles {} fetched {new} reused {} failed {failed}",
            entries.len(),
            entries.len() - new - failed - abandoned
        );
        if abandoned > 0 {
            summary.push_str(&format!(" left after the evaluation failed {abandoned}"));
        }
        println!("{summary}");
        Ok(failed + abandoned)
    }

    /// Fetches `entries` into the input store, `concurrency` at a time, and returns the key of
    /// each bundle that could be fetched, by name. A bundle that cannot be fetched is left out;
    /// fetching it again reports why.
    pub(super) fn fetch_keys(
        &self,
        entries: &[BundleEntry],
        concurrency: usize,
    ) -> Result<HashMap<String, Key>, String> {
        let results = self.fetch_each(entries, concurrency, &Unpaced)?;
        let fetched = entries.iter().zip(results);
        let keys = fetched.filter_map(|(entry, result)| Some((entry.name.clone(), result.ok()?.0)));
        Ok(keys.collect())
    }

    /// Fetches `entries` into the input store in their order, `concurrency` at a time, each once
    /// `taking` admits it, and tells `taking` of each as it arrives. A bundle that `taking` does
    /// not take, because its bytes left the input store in the meantime, is fetched again. The
    /// bundles this run places are recorded in the catalog in batches. Returns what became of
    /// each entry; only a failure of the catalog fails the call.
    fn fetch_each(
        &self,
        entries: &[BundleEntry],
        concurrency: usize,
        taking: &dyn Taking,
    ) -> Result<Vec<Result<Fetched, String>>, String> {
        let rows = Mutex::new(Vec::new());
        let results = parallel(entries.len(), concurrency, |i| {
            let _stop = StopOnPanic(taking);
            let entry = &entries[i];
            if let Err(e) = taking.admit(i) {
                return Ok(Err(e));
            }
            let fetched = loop {
                let fetched = self.fetch(entry);
                if taking.arrived(&entry.name, &fetched) {
                    break fetched;
                }
                self.forget(&entry.name);
            };
            if let Ok((key, true)) = &fetched {
                self.place(&rows, entry, key)?;
            }
            Ok(fetched)
        });
        self.record(&rows.into_inner().unwrap_or_else(PoisonError::into_inner))?;
        results.into_iter().collect()
    }

    /// The key of `entry` in the input store, and whether this call placed it there: fetched
    /// earlier in this run, found in the catalog, linked from an earlier run, or downloaded.
    pub(super) fn fetch(&self, entry: &BundleEntry) -> Result<Fetched, String> {
        let fetched = || self.fetched.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(key) = fetched().get(&entry.name) {
            return Ok((key.clone(), false));
        }
        let (key, placed) = self.locate(entry)?;
        fetched().insert(entry.name.clone(), key.clone());
        Ok((key, placed))
    }

    /// Forgets that this run fetched the bundle `name`, whose bytes left the input store, so that
    /// it is fetched again.
    fn forget(&self, name: &str) {
        let mut fetched = self.fetched.lock().unwrap_or_else(PoisonError::into_inner);
        fetched.remove(name);
    }

    /// The key of `entry` in the input store, and whether this call placed it there: found in the
    /// catalog, linked from an earlier run, or downloaded.
    fn locate(&self, entry: &BundleEntry) -> Result<Fetched, String> {
        let error = |e: io::Error| e.to_string();
        if let Some(key) =
            already_stored(self.catalog, self.region, entry, self.inputs).map_err(error)?
        {
            return Ok((key, false));
        }
        if let Some(key) =
            from_earlier_runs(self.earlier, self.region, entry, self.inputs).map_err(error)?
        {
            return Ok((key, true));
        }
        self.download(entry).map(|key| (key, true))
    }

    /// Downloads `entry` into the input store, again after each pause of `later` while it fails
    /// in a way that trying again can change and the run may download it again.
    fn download(&self, entry: &BundleEntry) -> Result<Key, String> {
        let mut later: Option<std::slice::Iter<'_, Duration>> = None;
        loop {
            match self.download_once(entry) {
                Err(Download::Source(error)) if transient(&error) => {
                    if later.is_none() {
                        later = Some(self.later.take().unwrap_or_default().iter());
                    }
                    let Some(pause) = later.as_mut().and_then(Iterator::next) else {
                        return Err(error.to_string());
                    };
                    let seconds = pause.as_secs_f64();
                    eprintln!(
                        "{}: {error}; downloading it again in {seconds} s",
                        entry.name
                    );
                    std::thread::sleep(*pause);
                }
                Err(Download::Source(error)) => return Err(error.to_string()),
                Err(Download::Local(error)) => return Err(error),
                Ok(key) => return Ok(key),
            }
        }
    }

    fn download_once(&self, entry: &BundleEntry) -> Result<Key, Download> {
        let mut span = self.monitor.span("fetch", "bundle", &entry.name);
        let writer = self
            .inputs
            .writer(INPUT_EXTENSION)
            .map_err(|e| Download::Local(format!("input store: {e}")))?;
        let mut sink = Deobfuscating::new(Incoming(writer));
        let read = self
            .source
            .fetch(self.identity, entry, &mut sink)
            .map_err(Download::Source)?;
        let Incoming(writer) = sink.finish().map_err(|e| Download::Local(e.to_string()))?;
        let (key, size) = writer
            .finish()
            .map_err(|e| Download::Local(format!("input store: {e}")))?;
        span.bytes(read, size);
        Ok(key)
    }

    /// Adds the row of a bundle this run placed to `rows`, and records them once there are
    /// [`RECORD_BATCH`] of them. The row maps the declared hash to the SHA-256 of what
    /// [`Deobfuscating`] wrote, which a watch keeps across images; a change of those bytes needs
    /// a new layout of the kept files (`watch::LAYOUT`).
    fn place(
        &self,
        rows: &Mutex<Vec<(String, BundleRow)>>,
        entry: &BundleEntry,
        key: &Key,
    ) -> Result<(), String> {
        let row = BundleRow {
            declared: entry.declared.clone(),
            sha256: key.to_string()[..64].to_owned(),
        };
        let full = {
            let mut rows = rows.lock().unwrap_or_else(PoisonError::into_inner);
            rows.push((entry.name.clone(), row));
            (rows.len() >= RECORD_BATCH).then(|| std::mem::take(&mut *rows))
        };
        full.map_or(Ok(()), |full| self.record(&full))
    }

    fn record(&self, rows: &[(String, BundleRow)]) -> Result<(), String> {
        let write = || -> io::Result<()> {
            let mut batch = self.catalog.write()?;
            for (name, row) in rows {
                batch.put_bundle(self.region, name, row)?;
            }
            batch.commit()
        };
        write().map_err(|e| format!("catalog: {e}"))
    }
}

/// Why a download failed.
enum Download {
    /// The source failed.
    Source(SourceError),
    /// The input store or the bytes did.
    Local(String),
}

/// Whether downloading again later can change how a download failed: the connection failed,
/// stalled or was cut off, or the host answered that it could not serve the request now.
fn transient(error: &SourceError) -> bool {
    match error.code {
        "network" | "length" => true,
        "status" => error
            .status
            .is_some_and(|status| status == 408 || status == 429 || status >= 500),
        _ => false,
    }
}

/// The entries of `all` that `manifest` names, in the order an evaluation of `manifest` opens
/// them, and then the rest of them.
pub(super) fn in_opening_order(all: &[BundleEntry], manifest: &[Entry]) -> Vec<BundleEntry> {
    let rank: HashMap<&str, usize> = stream::opening_order(manifest)
        .into_iter()
        .enumerate()
        .map(|(rank, name)| (name, rank))
        .collect();
    let wanted: BTreeSet<&str> = manifest.iter().map(|entry| entry.name.as_str()).collect();
    let mut entries: Vec<BundleEntry> = all
        .iter()
        .filter(|entry| wanted.contains(entry.name.as_str()))
        .cloned()
        .collect();
    entries.sort_by_key(|entry| rank.get(entry.name.as_str()).copied().unwrap_or(usize::MAX));
    entries
}

/// What identifies the content of a bundle whose manifest entry declares the hash `declared`:
/// that hash, unless it is empty.
pub(super) fn declared_content(declared: &str) -> Option<Content> {
    (!declared.is_empty()).then(|| Content::Declared(declared.to_owned()))
}

/// Identifies the content of each entry of `manifest` that declares no hash by the bytes of its
/// bundle, which are fetched for that from the entries of `all`. An entry whose bundle cannot be
/// fetched stays unidentified.
pub(super) fn identify(
    fetcher: &Fetcher<'_>,
    all: &[BundleEntry],
    manifest: &mut [Entry],
    concurrency: usize,
) -> Result<(), String> {
    let undeclared: HashSet<&str> = manifest
        .iter()
        .filter(|entry| entry.content.is_none())
        .map(|entry| entry.name.as_str())
        .collect();
    if undeclared.is_empty() {
        return Ok(());
    }
    let entries: Vec<BundleEntry> = all
        .iter()
        .filter(|entry| undeclared.contains(entry.name.as_str()))
        .cloned()
        .collect();
    let keys = fetcher.fetch_keys(&entries, concurrency)?;
    println!(
        "bundles without a declared hash {} identified {}",
        entries.len(),
        keys.len()
    );
    for entry in manifest {
        if let Some(key) = keys.get(&entry.name) {
            entry.content = Some(Content::Bytes(key.clone()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    use sekai_game::cdn;
    use sekai_pipeline::NoBundleIndexes;
    use sekai_unity::BoundedBlockCache;

    use super::*;
    use crate::export::BLOCK_CACHE_BYTES;

    fn entry(name: &str, dependencies: &[&str]) -> BundleEntry {
        BundleEntry {
            name: name.to_owned(),
            declared: "h".to_owned(),
            download_path: None,
            size: 1,
            dependencies: dependencies.iter().map(|d| (*d).to_owned()).collect(),
        }
    }

    /// The manifest of `all`, as a run lists it before identifying any bundle.
    fn listed(all: &[BundleEntry]) -> Vec<Entry> {
        all.iter()
            .map(|entry| Entry {
                name: entry.name.clone(),
                size: entry.size,
                content: declared_content(&entry.declared),
                dependencies: entry.dependencies.clone(),
            })
            .collect()
    }

    fn identity() -> VersionIdentity {
        VersionIdentity {
            asset: sekai_format::identity::AssetIdentity::Nuverse {
                application_version: "1.0.0".to_owned(),
                value: "1".to_owned(),
            },
            client: sekai_format::identity::ClientIdentity {
                application_version: "1.0.0".to_owned(),
                application_hash: None,
                multiplayer_version: None,
            },
            tables: None,
        }
    }

    /// Bundles in memory, counting how often each is fetched.
    #[derive(Default)]
    struct Bundles {
        bytes: HashMap<String, Vec<u8>>,
        fetched: Mutex<HashMap<String, usize>>,
    }

    impl Source for Bundles {
        fn identity(
            &self,
            _previous: Option<&VersionIdentity>,
        ) -> Result<VersionIdentity, cdn::SourceError> {
            unreachable!("the tests name the version")
        }

        fn manifest(&self, _: &VersionIdentity) -> Result<Vec<BundleEntry>, cdn::SourceError> {
            unreachable!("the tests list the manifest")
        }

        fn fetch(
            &self,
            _: &VersionIdentity,
            entry: &BundleEntry,
            sink: &mut dyn Sink,
        ) -> Result<u64, cdn::SourceError> {
            *self
                .fetched
                .lock()
                .unwrap()
                .entry(entry.name.clone())
                .or_default() += 1;
            let bytes = self.bytes.get(&entry.name).ok_or(cdn::SourceError {
                code: "status",
                message: format!("{} is missing", entry.name),
                status: Some(404),
            })?;
            sink.write_all(bytes).unwrap();
            Ok(bytes.len() as u64)
        }
    }

    #[test]
    fn bundles_without_a_declared_hash_are_identified_by_their_bytes() {
        let root = std::env::temp_dir().join(format!("sekai-identify-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = LocalStore::open(root.join("store")).unwrap();
        let catalog = Catalog::open_or_rebuild(&root.join("catalog.redb"), &store).unwrap();
        let inputs = LocalStore::open(root.join("inputs")).unwrap();
        let source = Bundles {
            bytes: HashMap::from([("b/plain".to_owned(), b"UnityFS\0plain".to_vec())]),
            ..Bundles::default()
        };
        let identity = identity();
        let mut undeclared = entry("b/plain", &[]);
        undeclared.declared = String::new();
        let mut lost = entry("c/lost", &[]);
        lost.declared = String::new();
        let all = [entry("a/declared", &[]), undeclared, lost];
        let mut manifest = listed(&all);

        Monitor::watch(&root.join("metrics.jsonl"), |monitor| {
            let fetcher = Fetcher {
                source: &source,
                identity: &identity,
                inputs: &inputs,
                catalog: &catalog,
                bundles: &[],
                earlier: &[],
                region: "r",
                monitor,
                fetched: Mutex::default(),
                later: Later::never(),
            };
            identify(&fetcher, &all, &mut manifest, 2).unwrap();
            let key = Key::of(b"UnityFS\0plain", INPUT_EXTENSION);
            assert_eq!(manifest[0].content, declared_content("h"));
            assert_eq!(manifest[1].content, Some(Content::Bytes(key.clone())));
            assert_eq!(manifest[2].content, None);
            // The identified bundle is not fetched again; the lost one is tried again.
            assert_eq!(fetcher.fetch(&all[1]).unwrap(), (key, false));
            assert!(fetcher.fetch(&all[2]).is_err());
        })
        .unwrap();
        let fetched = source.fetched.into_inner().unwrap();
        assert_eq!(
            fetched,
            HashMap::from([("b/plain".to_owned(), 1), ("c/lost".to_owned(), 2)])
        );
        drop(catalog);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn bundles_depend_on_the_bundles_that_hold_the_files_they_name() {
        let root = std::env::temp_dir().join(format!("sekai-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = LocalStore::open(root.join("store")).unwrap();
        let catalog = Catalog::open_or_rebuild(&root.join("catalog.redb"), &store).unwrap();
        let inputs = LocalStore::open(root.join("inputs")).unwrap();
        // The two fixture bundles name each other's serialized file as an external file.
        let fixture = |name: &str| {
            let fixtures =
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../sekai-unity/tests/fixtures/lzma");
            std::fs::read(fixtures.join(name)).unwrap()
        };
        let source = Bundles {
            bytes: HashMap::from([
                ("data".to_owned(), fixture("fixture_data")),
                ("scene".to_owned(), fixture("fixture_scene")),
            ]),
            ..Bundles::default()
        };
        let identity = identity();
        let all = [
            entry("data", &[]),
            entry("scene", &["data"]),
            entry("unread", &[]),
        ];
        let cache = BoundedBlockCache::new(BLOCK_CACHE_BYTES);
        let dependencies = |manifest: &[Entry]| -> Vec<Vec<String>> {
            manifest.iter().map(|e| e.dependencies.clone()).collect()
        };

        Monitor::watch(&root.join("metrics.jsonl"), |monitor| {
            let fetcher = || Fetcher {
                source: &source,
                identity: &identity,
                inputs: &inputs,
                catalog: &catalog,
                bundles: &[],
                earlier: &[],
                region: "r",
                monitor,
                fetched: Mutex::default(),
                later: Later::never(),
            };
            // A run fetches and reads the bundles it may fetch; a listed dependency stays once.
            let mut first = listed(&all);
            let fetchable = |name: &str| name != "unread";
            fetcher()
                .add_file_dependencies(&all, &mut first, fetchable, &cache, &NoBundleIndexes, 2)
                .unwrap();
            assert_eq!(dependencies(&first), [vec!["scene"], vec!["data"], vec![]]);
            // A later run finds the files in the catalog and fetches nothing.
            let mut later = listed(&all);
            fetcher()
                .add_file_dependencies(&all, &mut later, |_| false, &cache, &NoBundleIndexes, 2)
                .unwrap();
            assert_eq!(later, first);
        })
        .unwrap();
        let fetched = source.fetched.into_inner().unwrap();
        assert_eq!(
            fetched,
            HashMap::from([("data".to_owned(), 1), ("scene".to_owned(), 1)])
        );
        drop(catalog);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_bundle_is_taken_from_an_earlier_run_with_the_same_declared_hash() {
        let root = std::env::temp_dir().join(format!("sekai-earlier-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let output = root.join("earlier");
        std::fs::create_dir_all(&output).unwrap();
        let store = LocalStore::open(output.join("store")).unwrap();
        let catalog = Catalog::open_or_rebuild(&output.join("catalog.redb"), &store).unwrap();
        let earlier_inputs = LocalStore::open(output.join("inputs")).unwrap();
        let key = earlier_inputs
            .put(b"bundle bytes", INPUT_EXTENSION)
            .unwrap();
        let mut batch = catalog.write().unwrap();
        let row = BundleRow {
            declared: "h".to_owned(),
            sha256: key.to_string()[..64].to_owned(),
        };
        batch.put_bundle("r", "a/one", &row).unwrap();
        batch.commit().unwrap();
        drop(catalog);

        let runs = [EarlierRun::open(&output).unwrap()];
        let inputs = LocalStore::open(root.join("inputs")).unwrap();
        let found = from_earlier_runs(&runs, "r", &entry("a/one", &[]), &inputs).unwrap();
        assert_eq!(found, Some(key.clone()));
        assert_eq!(inputs.read(&key).unwrap(), b"bundle bytes");

        let mut changed = entry("a/one", &[]);
        changed.declared = "other".to_owned();
        assert_eq!(
            from_earlier_runs(&runs, "r", &changed, &inputs).unwrap(),
            None
        );
        assert_eq!(
            from_earlier_runs(&runs, "r", &entry("a/two", &[]), &inputs).unwrap(),
            None
        );
        drop(runs);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// The bundle files in the input store `root`, without the downloads still on their way.
    fn stored_bundles(root: &Path) -> usize {
        fn walk(directory: &Path) -> usize {
            let Ok(entries) = std::fs::read_dir(directory) else {
                return 0;
            };
            entries
                .map(|entry| entry.unwrap().path())
                .map(|path| {
                    if path.is_dir() {
                        walk(&path)
                    } else {
                        usize::from(path.extension().is_some_and(|e| e == INPUT_EXTENSION))
                    }
                })
                .sum()
        }
        walk(root)
    }

    /// A scratch directory with a store, a catalog and an input store.
    struct Work {
        root: PathBuf,
        catalog: Catalog,
        inputs: LocalStore,
    }

    impl Work {
        fn new(name: &str) -> Self {
            // Tests run in parallel in one process, and some share a name.
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, Ordering::SeqCst);
            let root =
                std::env::temp_dir().join(format!("sekai-{name}-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let store = LocalStore::open(root.join("store")).unwrap();
            let catalog = Catalog::open_or_rebuild(&root.join("catalog.redb"), &store).unwrap();
            let inputs = LocalStore::open(root.join("inputs")).unwrap();
            Self {
                root,
                catalog,
                inputs,
            }
        }

        /// Runs `body` with a fetcher of `source` into the input store.
        fn with_fetcher(&self, source: &dyn Source, body: impl FnOnce(&Fetcher<'_>)) {
            self.with_patient_fetcher(source, Later::never(), body);
        }

        /// Runs `body` with a fetcher of `source` into the input store that downloads bundles
        /// again as `later` allows.
        fn with_patient_fetcher(
            &self,
            source: &dyn Source,
            later: Later<'_>,
            body: impl FnOnce(&Fetcher<'_>),
        ) {
            let identity = identity();
            Monitor::watch(&self.root.join("metrics.jsonl"), |monitor| {
                body(&Fetcher {
                    source,
                    identity: &identity,
                    inputs: &self.inputs,
                    catalog: &self.catalog,
                    bundles: &[],
                    earlier: &[],
                    region: "r",
                    monitor,
                    fetched: Mutex::default(),
                    later,
                });
            })
            .unwrap();
        }

        fn remove(self) {
            drop(self.catalog);
            std::fs::remove_dir_all(self.root).unwrap();
        }
    }

    fn sized(name: &str, size: u64) -> BundleEntry {
        BundleEntry {
            size,
            ..entry(name, &[])
        }
    }

    #[test]
    fn a_discarded_bundle_leaves_once_the_evaluation_is_done_with_every_bundle_of_its_bytes() {
        let work = Work::new("discard");
        let source = Bundles {
            bytes: HashMap::from([
                ("a".to_owned(), b"UnityFS\0shared".to_vec()),
                ("b".to_owned(), b"UnityFS\0shared".to_vec()),
                ("c".to_owned(), b"UnityFS\0own".to_vec()),
            ]),
            ..Bundles::default()
        };
        let entries = [sized("a", 1), sized("b", 1), sized("c", 1)];
        let shared = Key::of(b"UnityFS\0shared", INPUT_EXTENSION);
        let own = Key::of(b"UnityFS\0own", INPUT_EXTENSION);
        work.with_fetcher(&source, |fetcher| {
            let arriving = Arriving::discarding(&work.inputs, &entries, u64::MAX);
            assert_eq!(fetcher.fetch_all(&entries, 2, &arriving).unwrap(), 0);
            for entry in &entries {
                arriving.open(&entry.name).unwrap();
            }
            arriving.release("a");
            assert!(
                work.inputs.contains(&shared),
                "b still needs the bytes of a"
            );
            arriving.release("b");
            assert!(!work.inputs.contains(&shared));
            assert!(work.inputs.contains(&own));
            arriving.release("c");
            arriving.release("c");
            assert_eq!(stored_bundles(&work.root.join("inputs")), 0);

            // A bundle that arrives after the evaluation has ended is not kept, and one that
            // arrives without discarding stays.
            let later = [sized("c", 1)];
            let ended = Arriving::discarding(&work.inputs, &later, u64::MAX);
            ended.evaluated(true);
            fetcher.forget("c");
            assert_eq!(fetcher.fetch_all(&later, 1, &ended).unwrap(), 0);
            assert!(!work.inputs.contains(&own));
            fetcher.forget("c");
            let kept = Arriving::new(&work.inputs);
            assert_eq!(fetcher.fetch_all(&later, 1, &kept).unwrap(), 0);
            kept.open("c").unwrap();
            kept.release("c");
            assert!(work.inputs.contains(&own));
        });
        work.remove();
    }

    #[test]
    fn fetching_runs_ahead_of_the_evaluation_by_its_budget_and_takes_what_it_opens() {
        let work = Work::new("pace");
        // Each bundle declares 10 bytes, and fetching takes 15 beyond the evaluation: one bundle.
        let (names, entries, source) = twelve();
        let most = AtomicUsize::new(0);
        let watched = Watched {
            source: &source,
            inputs: &work.root.join("inputs"),
            most: &most,
        };
        work.with_fetcher(&watched, |fetcher| {
            let arriving = Arriving::discarding(&work.inputs, &entries, 15);
            thread::scope(|scope| {
                let fetching = scope.spawn(|| {
                    let _ending = arriving.ending();
                    fetcher.fetch_all(&entries, 3, &arriving)
                });
                let _evaluation = arriving.evaluation();
                // Each unit is one bundle, let go as soon as it is opened.
                for name in &names {
                    arriving.open(name).unwrap();
                    arriving.release(name);
                }
                arriving.evaluated(true);
                assert_eq!(fetching.join().unwrap().unwrap(), 0);
            });
        });
        // When a bundle is fetched, the store holds at most the bundle being evaluated and the
        // one fetched ahead.
        assert!(most.into_inner() <= 2);
        assert_eq!(stored_bundles(&work.root.join("inputs")), 0);
        let fetched = source.fetched.into_inner().unwrap();
        assert!(
            names.iter().all(|name| fetched.get(name) == Some(&1)),
            "{fetched:?}"
        );
        work.remove();
    }

    #[test]
    fn a_bundle_whose_bytes_left_before_it_arrived_is_fetched_again() {
        let work = Work::new("refetch");
        let source = Bundles {
            bytes: HashMap::from([("a".to_owned(), b"UnityFS\0bytes".to_vec())]),
            ..Bundles::default()
        };
        let key = Key::of(b"UnityFS\0bytes", INPUT_EXTENSION);
        let entries = [sized("a", 1)];
        work.with_fetcher(&source, |fetcher| {
            // The run fetched the bundle before, and its bytes have left the input store since.
            fetcher
                .fetched
                .lock()
                .unwrap()
                .insert("a".to_owned(), key.clone());
            let arriving = Arriving::discarding(&work.inputs, &entries, u64::MAX);
            assert_eq!(fetcher.fetch_all(&entries, 1, &arriving).unwrap(), 0);
            assert!(work.inputs.contains(&key));
            assert_eq!(arriving.open("a").unwrap().sha256, key.sha256);
        });
        assert_eq!(source.fetched.into_inner().unwrap()["a"], 1);
        work.remove();
    }

    /// Twelve bundles of 10 declared bytes each, from `b00` to `b11`, and a source of them.
    fn twelve() -> (Vec<String>, Vec<BundleEntry>, Bundles) {
        let names: Vec<String> = (0..12).map(|i| format!("b{i:02}")).collect();
        let source = Bundles {
            bytes: names
                .iter()
                .map(|name| (name.clone(), format!("UnityFS\0{name}").into_bytes()))
                .collect(),
            ..Bundles::default()
        };
        let entries = names.iter().map(|name| sized(name, 10)).collect();
        (names, entries, source)
    }

    #[test]
    fn nothing_more_is_fetched_once_the_evaluation_panicked() {
        let work = Work::new("abandoned");
        let (_, entries, source) = twelve();
        work.with_fetcher(&source, |fetcher| {
            let arriving = Arriving::discarding(&work.inputs, &entries, 15);
            thread::scope(|scope| {
                let fetching = scope.spawn(|| {
                    let _ending = arriving.ending();
                    fetcher.fetch_all(&entries, 3, &arriving)
                });
                let evaluating = scope.spawn(|| {
                    let _evaluation = arriving.evaluation();
                    arriving.open("b00").unwrap();
                    panic!("the evaluation fails");
                });
                assert!(evaluating.join().is_err());
                // b00 was opened, and at most b01 was fetched ahead of it.
                let failed = fetching.join().unwrap().unwrap();
                assert!(failed >= 10, "{failed}");
            });
        });
        assert!(source.fetched.into_inner().unwrap().len() <= 2);
        work.remove();
    }

    /// A source of `bundles` whose downloads fail with `error` until it has failed `failures`
    /// times.
    struct Flaky<'a> {
        bundles: &'a Bundles,
        error: fn() -> cdn::SourceError,
        failures: usize,
        failed: AtomicUsize,
    }

    impl Source for Flaky<'_> {
        fn identity(
            &self,
            previous: Option<&VersionIdentity>,
        ) -> Result<VersionIdentity, cdn::SourceError> {
            self.bundles.identity(previous)
        }

        fn manifest(
            &self,
            identity: &VersionIdentity,
        ) -> Result<Vec<BundleEntry>, cdn::SourceError> {
            self.bundles.manifest(identity)
        }

        fn fetch(
            &self,
            identity: &VersionIdentity,
            entry: &BundleEntry,
            sink: &mut dyn Sink,
        ) -> Result<u64, cdn::SourceError> {
            if self.failed.fetch_add(1, Ordering::SeqCst) < self.failures {
                sink.write_all(b"UnityFS\0a/").unwrap();
                return Err((self.error)());
            }
            self.bundles.fetch(identity, entry, sink)
        }
    }

    /// The bundle of [`flaky`].
    const BYTES: &[u8] = b"UnityFS\0a/one";

    fn stalled() -> cdn::SourceError {
        cdn::SourceError::new("network", "98304 bytes in 10 s")
    }

    /// What fetching one bundle from a source that fails `failures` times with `error` gives,
    /// with two pauses before further downloads, and how many downloads it made.
    fn flaky(error: fn() -> cdn::SourceError, failures: usize) -> (Result<Key, String>, usize) {
        let work = Work::new(&format!("flaky-{failures}"));
        let entry = sized("a/one", 5);
        let mut bundles = Bundles::default();
        bundles.bytes.insert(entry.name.clone(), BYTES.to_vec());
        let source = Flaky {
            bundles: &bundles,
            error,
            failures,
            failed: AtomicUsize::new(0),
        };
        let later = [Duration::from_millis(1); 2];
        let mut fetched = None;
        work.with_patient_fetcher(&source, Later::new(&later, 1), |fetcher| {
            fetched = Some(fetcher.fetch(&entry).map(|(key, _)| key));
        });
        let fetched = fetched.unwrap();
        if let Ok(key) = &fetched {
            assert_eq!(work.inputs.read(key).unwrap(), BYTES);
        }
        // A failed download leaves nothing in the input store.
        assert_eq!(stored_bundles(&work.root), usize::from(fetched.is_ok()));
        let downloads = source.failed.load(Ordering::SeqCst);
        work.remove();
        (fetched, downloads)
    }

    #[test]
    fn a_bundle_whose_download_stalls_is_downloaded_again_after_a_pause() {
        let (fetched, downloads) = flaky(stalled, 2);
        assert!(fetched.is_ok(), "{fetched:?}");
        assert_eq!(downloads, 3);

        let (fetched, downloads) = flaky(stalled, 3);
        assert_eq!(fetched.unwrap_err(), "network: 98304 bytes in 10 s");
        assert_eq!(downloads, 3);

        let unavailable = || cdn::SourceError {
            status: Some(503),
            ..cdn::SourceError::new("status", "HTTP 503")
        };
        assert_eq!(flaky(unavailable, 1).1, 2);
    }

    #[test]
    fn a_bundle_the_source_refuses_is_not_downloaded_again() {
        let missing = || cdn::SourceError {
            status: Some(404),
            ..cdn::SourceError::new("status", "HTTP 404")
        };
        let (fetched, downloads) = flaky(missing, 1);
        assert_eq!(fetched.unwrap_err(), "status: HTTP 404");
        assert_eq!(downloads, 1);
        assert_eq!(flaky(|| cdn::SourceError::new("decode", "bad"), 1).1, 1);
    }

    #[test]
    fn a_run_downloads_again_only_so_many_bundles_when_the_source_fails_for_all() {
        let work = Work::new("flaky-all");
        let mut bundles = Bundles::default();
        let entries: Vec<_> = (0..5).map(|n| sized(&format!("a/{n}"), 5)).collect();
        for entry in &entries {
            bundles.bytes.insert(entry.name.clone(), BYTES.to_vec());
        }
        let source = Flaky {
            bundles: &bundles,
            error: stalled,
            failures: usize::MAX,
            failed: AtomicUsize::new(0),
        };
        let later = [Duration::from_millis(1); 2];
        work.with_patient_fetcher(&source, Later::new(&later, 2), |fetcher| {
            for entry in &entries {
                assert!(fetcher.fetch(entry).is_err());
            }
        });
        // Each of the five once, and two of them twice more.
        assert_eq!(source.failed.load(Ordering::SeqCst), 5 + 2 * 2);
        work.remove();
    }

    /// A source of `bundles` that panics when it fetches `fatal`.
    struct Panicking<'a> {
        bundles: &'a Bundles,
        fatal: &'a str,
    }

    impl Source for Panicking<'_> {
        fn identity(
            &self,
            previous: Option<&VersionIdentity>,
        ) -> Result<VersionIdentity, cdn::SourceError> {
            self.bundles.identity(previous)
        }

        fn manifest(
            &self,
            identity: &VersionIdentity,
        ) -> Result<Vec<BundleEntry>, cdn::SourceError> {
            self.bundles.manifest(identity)
        }

        fn fetch(
            &self,
            identity: &VersionIdentity,
            entry: &BundleEntry,
            sink: &mut dyn Sink,
        ) -> Result<u64, cdn::SourceError> {
            assert_ne!(entry.name, self.fatal, "the source fails");
            self.bundles.fetch(identity, entry, sink)
        }
    }

    #[test]
    fn a_fetch_that_panics_stops_fetching_and_fails_the_bundles_not_yet_fetched() {
        let work = Work::new("stopped");
        let (names, entries, bundles) = twelve();
        let source = Panicking {
            bundles: &bundles,
            fatal: "b01",
        };
        work.with_fetcher(&source, |fetcher| {
            let arriving = Arriving::discarding(&work.inputs, &entries, 15);
            thread::scope(|scope| {
                let fetching = scope.spawn(|| {
                    let _ending = arriving.ending();
                    fetcher.fetch_all(&entries, 3, &arriving)
                });
                let opened: Vec<bool> = names
                    .iter()
                    .map(|name| {
                        let opened = arriving.open(name).is_ok();
                        arriving.release(name);
                        opened
                    })
                    .collect();
                arriving.evaluated(true);
                assert!(fetching.join().is_err(), "the panic reaches the run");
                // b00 may or may not have arrived before b01 failed.
                assert!(!opened[1]);
            });
        });
        // Fetching took no more than the budget allows beyond b01.
        assert!(bundles.fetched.into_inner().unwrap().len() <= 4);
        work.remove();
    }

    /// A source that notes the most bundle files the input store holds when a bundle is fetched.
    struct Watched<'a> {
        source: &'a Bundles,
        inputs: &'a Path,
        most: &'a AtomicUsize,
    }

    impl Source for Watched<'_> {
        fn identity(
            &self,
            previous: Option<&VersionIdentity>,
        ) -> Result<VersionIdentity, cdn::SourceError> {
            self.source.identity(previous)
        }

        fn manifest(
            &self,
            identity: &VersionIdentity,
        ) -> Result<Vec<BundleEntry>, cdn::SourceError> {
            self.source.manifest(identity)
        }

        fn fetch(
            &self,
            identity: &VersionIdentity,
            entry: &BundleEntry,
            sink: &mut dyn Sink,
        ) -> Result<u64, cdn::SourceError> {
            self.most
                .fetch_max(stored_bundles(self.inputs), Ordering::SeqCst);
            self.source.fetch(identity, entry, sink)
        }
    }
}
