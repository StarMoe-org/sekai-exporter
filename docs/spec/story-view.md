# Story view

[中文](story-view.zh-CN.md)

The `story` view publishes the assets of the bundles that hold the scenarios of a version, with the episodes built from them, before the other views of the version. Module: `update::story` in `sekai-exporter`. `sekai-exporter update` publishes it with the pointer `<region>/story` for a region whose configuration has a `story` entry ([Sources](../sources.md#region-configuration)). View version: 1.

## 1. Runtime

Readers that need the scenarios of a new version before its costumes, music videos and other heavy assets are converted, such as translation tools that import the text of a new card's episodes. Converting a large version can take more than an hour, while its scenarios are a few files: on 2026-12-11 the version 7.2.0 of `jp` added or changed 185,884 files of the canonical view, 27.18 GB; 93 of them, 0.04 GB, came from the bundles of the default selection below, and 125,820, 20.37 GB, from `live_pv/model/`.

## 2. Contents

The view has the layout of the canonical view, with the same paths:

- for every unit of the selected bundles, the files of its assets: `<name>.asset.json`, and `<name>.<extension>` or `<name>/<role>.<extension>`;
- the [episode](episode.md) assets built from those assets;
- the form listings, failures, path index, directory tree, version history and changes of a [publication](publication.md).

It has no storage view: the files of its assets in the paths of the [storage view](storage-view.md) are published with the other views of the version.

## 3. Sources

**Bundles.** The bundles whose names start with one of the prefixes the configuration names in `story.only`, with the bundles each of them depends on. Without `only`, the prefixes are those of the bundles in which the `episode` form looks for a scenario ([Episode](episode.md#3-sources)):

```
character/member/
character/member_scenario/
event_story/
scenario/actionset/
scenario/special/
scenario/tutorial_story
scenario/unitstory/
```

A list of prefixes that is empty, or holds an empty prefix, is an error of the configuration, since it would select every bundle.

**Units.** The units of the selected bundles are evaluated with every converter of the run, so an asset of the view has the document that the canonical view gives the same root. Their records are those of an update of the whole version: the update of the assets that follows takes them instead of fetching and converting these bundles again, as it takes the records of any earlier run ([Recorded units](../pipeline.md#streaming-evaluation)).

**Dependencies.** A selected bundle also depends on the bundles that hold the external files its serialized files name. The view knows which files a bundle holds from the catalog of the region, its own state, the state of the region's assets and the bundles it fetches, which are only the selected ones. When the bundle that holds such a file has a content the run does not know, as for a bundle of the region that changed in the same version, the dependency is missing from the window of the unit in the view: its assets can fail with `outside_dependencies`, and the update of the assets, which knows the dependency, evaluates the unit again.

**Episodes.** The `episode` converter builds the episodes from the game data tables and the assets of the view alone. An episode names its scenario as in the canonical view. Its references to assets outside the view, such as voices, Live2D models, backgrounds and effects, are [warnings](episode.md#warnings) such as `asset_missing` and `cue_not_found`. No other converter of tables runs.

**Names.** Assets are named by the [naming rules](../architecture.md#identity). An asset of the view that shares its name with an asset of a bundle outside the view keeps the name in this view, while the canonical view leaves both unnamed.

**State.** The view keeps a state of its own, `<region>-story`, with its last version under `versions/<region>-story.json`, apart from the state of the region's assets ([State of a region](../publishing.md#the-state-of-a-region)). Its version is named as the version of the region. The identity of its evaluation holds the part `story`, made from the view version and the prefixes, so other prefixes publish the view again and change nothing else.

**Order.** An update of a region with a story view updates the view first and then the assets, while the site is held once ([Story view](../publishing.md#the-story-view)). A failure of the view is printed and leaves the update of the assets to run.

## 4. Container

The [publication documents](publication.md) of the canonical layout at the site, with the pointer at `<region>/story/current.json` and `<region>/story/versions/<published version>.json`, in the layout of the canonical view of the site (`index` in a bucket).

## 5. Correctness

A scenario is a converted object of its bundle: when the window of its unit is the one of the update of the assets, it is the same object in both views. Readers take the `scenario` of an episode of the view and not its other references.

Tests update a region with a story view of some bundles and check that the view is published before the assets, that it holds the assets of those bundles, that the update of the assets takes their units from the records of the view without converting or downloading them, and that its views and the state of the region are those of an update without a story view. They also check a view whose dependency is not known yet, a view whose publication fails while the assets are published, a view with other prefixes, a watch of a bucket, and that `gc` keeps what the view refers to.

## 6. Version

| Version | Change |
|---|---|
| 1 | First version |
