// SPDX-License-Identifier: AGPL-3.0-only
//! Where a search of a folder looks: the folder's own tree, the cache, or
//! both.
//!
//! Ports `cacheRootsFor`, `cacheCovers` and the choice `runSearch` and
//! `renderSearchInfo` make in `v2.0.0:desktop/ui/app.js` (SRCH-003, SRCH-007,
//! SRCH-011).

use crate::location::{same_location, PC_URI};
use crate::search::{IndexRoot, RootOrigin, RootStatus};

/// The search scope the strip offers (`Search scope`, SRCH-011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchScope {
    /// The folder and its subfolders (`folder` in app.js).
    #[default]
    ThisFolder,
    /// Every indexed folder, wherever the tab is (`all`).
    AllCachedFolders,
}

impl SearchScope {
    /// Both scopes, in the order the strip lists them.
    pub const ALL: [SearchScope; 2] = [SearchScope::ThisFolder, SearchScope::AllCachedFolders];

    /// What the strip's scope list shows.
    pub fn label(self) -> &'static str {
        match self {
            SearchScope::ThisFolder => crate::i18n::gettext_static("This folder + subfolders"),
            SearchScope::AllCachedFolders => crate::i18n::gettext_static("All cached folders"),
        }
    }
}

/// Where a search of a folder looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchSource {
    /// No indexed folder covers, contains or sits under the folder: its
    /// listing is filtered (SRCH-003), then its tree is walked live
    /// (SRCH-035).
    CurrentFolder,
    /// As [`SearchSource::CurrentFolder`], for a folder on the network,
    /// whose tree is not walked.
    CurrentFolderOnly,
    /// Only folders inside it are indexed: the listing's matches, then
    /// the cached ones below it (SRCH-007).
    CurrentFolderAndCachedSubfolders,
    /// An indexed folder covers it, or the scope is every cached folder:
    /// the cache.
    Cache,
    /// The indexed roots on available local disks.
    LocalDisks,
}

impl SearchSource {
    /// Where a search of `folder` in `scope` looks, given the indexed
    /// folders `roots`.
    pub fn choose(roots: &[IndexRoot], folder: &str, scope: SearchScope) -> Self {
        if same_location(folder, PC_URI) {
            return SearchSource::LocalDisks;
        }
        if scope == SearchScope::AllCachedFolders {
            return SearchSource::Cache;
        }
        let mut related = related_roots(roots, folder).peekable();
        if related.peek().is_none() {
            return SearchSource::CurrentFolder;
        }
        if related.any(|root| {
            covers(root, folder)
                && (root.origin != RootOrigin::Disk
                    || root.status == RootStatus::Ready
                    || (root.status == RootStatus::Indexing && root.updated.is_some()))
        }) {
            SearchSource::Cache
        } else {
            SearchSource::CurrentFolderAndCachedSubfolders
        }
    }

    /// Whether the search asks the cache.
    pub const fn uses_cache(self) -> bool {
        !matches!(
            self,
            SearchSource::CurrentFolder | SearchSource::CurrentFolderOnly
        )
    }

    /// What the search strip says it searched.
    pub fn caption(self) -> &'static str {
        match self {
            SearchSource::CurrentFolder => crate::i18n::gettext_static("Current folder + subfolders"),
            SearchSource::CurrentFolderOnly => crate::i18n::gettext_static("Current folder only"),
            SearchSource::CurrentFolderAndCachedSubfolders => {
                crate::i18n::gettext_static("Current folder + cached subfolders")
            }
            SearchSource::Cache => crate::i18n::gettext_static("Cached names & paths"),
            SearchSource::LocalDisks => crate::i18n::gettext_static("Local disks"),
        }
    }
}

/// The enabled roots that cover, contain or sit under `folder`
/// (`cacheRootsFor`), in the status's order.
pub fn related_roots<'a>(
    roots: &'a [IndexRoot],
    folder: &'a str,
) -> impl Iterator<Item = &'a IndexRoot> {
    roots.iter().filter(move |root| {
        let is_related = covers(root, folder) || is_below(&root.uri, folder);
        root.is_enabled() && is_related
    })
}

/// Whether `root` is `folder` or holds it (`cacheCovers`).
fn covers(root: &IndexRoot, folder: &str) -> bool {
    same_location(folder, &root.uri) || is_below(folder, &root.uri)
}

/// Whether `uri` lies inside `folder`: it starts with the folder and a
/// slash, so `/data2` is not inside `/data`.
fn is_below(uri: &str, folder: &str) -> bool {
    let prefix = format!("{}/", folder.trim_end_matches('/'));
    uri.starts_with(&prefix)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::{Caching, HiddenItems, UpdateMode};

    fn enabled_root(uri: &str) -> IndexRoot {
        IndexRoot {
            uri: uri.to_owned(),
            label: String::new(),
            caching: Caching::Enabled,
            status: RootStatus::Ready,
            updated: Some(1_700_000_000),
            scanned: 17,
            error: None,
            generation: None,
            hidden_items: HiddenItems::Skip,
            update_mode: UpdateMode::LiveLocalEvents,
            watch_count: 3,
            watch_error: None,
            last_event: None,
            entry_count: 17,
            origin: RootOrigin::User,
        }
    }

    struct SourceCase {
        roots: &'static [&'static str],
        folder: &'static str,
        scope: SearchScope,
        source: SearchSource,
    }

    const SOURCE_CASES: [SourceCase; 6] = [
        SourceCase {
            roots: &[],
            folder: "file:///home/demo/Work",
            scope: SearchScope::ThisFolder,
            source: SearchSource::CurrentFolder,
        },
        SourceCase {
            roots: &["file:///home/demo/Work"],
            folder: "file:///home/demo/Work",
            scope: SearchScope::ThisFolder,
            source: SearchSource::Cache,
        },
        SourceCase {
            roots: &["file:///home/demo"],
            folder: "file:///home/demo/Work/2026",
            scope: SearchScope::ThisFolder,
            source: SearchSource::Cache,
        },
        SourceCase {
            roots: &["file:///home/demo/Work/2026"],
            folder: "file:///home/demo/Work",
            scope: SearchScope::ThisFolder,
            source: SearchSource::CurrentFolderAndCachedSubfolders,
        },
        SourceCase {
            roots: &["file:///home/demo/Work2"],
            folder: "file:///home/demo/Work",
            scope: SearchScope::ThisFolder,
            source: SearchSource::CurrentFolder,
        },
        SourceCase {
            roots: &[],
            folder: "file:///home/demo/Work",
            scope: SearchScope::AllCachedFolders,
            source: SearchSource::Cache,
        },
    ];

    /// parity: SRCH-003, SRCH-007, SRCH-011
    #[test]
    fn the_source_follows_the_indexed_folders_around_the_folder() {
        for case in SOURCE_CASES {
            let roots: Vec<IndexRoot> = case.roots.iter().map(|uri| enabled_root(uri)).collect();
            let source = SearchSource::choose(&roots, case.folder, case.scope);
            assert_eq!(source, case.source, "{} with {:?}", case.folder, case.roots);
        }
    }

    #[test]
    fn a_disabled_root_does_not_count() {
        let mut root = enabled_root("file:///home/demo/Work");
        root.caching = Caching::Disabled;
        let source = SearchSource::choose(&[root], "file:///home/demo/Work", SearchScope::ThisFolder);
        assert_eq!(source, SearchSource::CurrentFolder);
    }
}
